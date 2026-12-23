import { beforeEach, describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { Total } from '@/lib/engine';
import type { MealSummary } from '@/lib/meals';
import type { NutrientValues } from '@/lib/types';
import type { AllocationRow, DayView, EntryView, PlannerSettings, PlanView, WeekPreview, WeekSummary } from '@/lib/planner';
import { PlannerPage } from '@/features/planner/PlannerPage';
import { usePlanner } from '@/features/planner/store';
import { setup } from './render';

// Datos SINTÉTICOS: el backend está simulado; la UI solo muestra lo que recibe.
const MON = '2026-12-14';
const nv = (v: Partial<NutrientValues>): NutrientValues => ({ energyKcal: null, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null, ...v });
const total = (value: number | null, unit = 'g'): Total => ({ code: 'x', unit, value, status: value == null ? 'missing' : 'complete', missingIn: [], traceIn: [] });
const metrics = (kcal: number, p: number) => [total(kcal, 'kcal'), total(p), total(60), total(15), total(null), total(120), total(0)];

const settings: PlannerSettings = {
  tolerancePct: 10,
  fruitServingG: null,
  variety: { repeatFavorites: true, maxRepeatsPerWeek: null, minFoodGroupsPerDay: null, rotateProtein: false, rotateVegetables: false, rotateCarbBase: false },
  trainingRules: [],
  categoryTemplates: { general: null, workday: null, training: null, rest: null },
};

function entry(id: number, date: string, slot: number, name: string, status: EntryView['status'], kcal: number): EntryView {
  return {
    id, date, slotPosition: slot, sortOrder: 0, slotName: slot === 0 ? 'Desayuno' : 'Comida', timeHhmm: slot === 0 ? '08:00' : '14:00',
    mealId: id, recipeId: null, mealName: name, mealVersionId: id * 10, versionNo: 1, latestVersionNo: status === 'planned' ? 2 : 1, servings: 1, status,
    origin: 'manual', logId: status === 'completed' ? 99 : null, values: { metrics: metrics(kcal, 30), composition: [{ role: 'protein', grams: 150 }] }, blockedFoods: [],
  };
}

const row = (planned: number, target: number | null, state: AllocationRow['state']): AllocationRow => ({
  metric: 'energy_kcal', unit: 'kcal', planned: total(planned, 'kcal'), target, baseTarget: target, delta: target == null ? null : planned - target, pct: null, state, partial: false, servings: null,
});

function day(date: string, entries: EntryView[], kcal: number): DayView {
  const metricsOrder = ['energy_kcal', 'protein_g', 'carbs_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'] as const;
  return {
    date, weekday: 0, activities: [], entries,
    totals: {
      date, plannedCount: entries.filter((e) => e.status === 'planned').length, completedCount: entries.filter((e) => e.status === 'completed').length, skippedCount: 0,
      rows: metricsOrder.map((m, k) => ({ ...row(k === 0 ? kcal : 30, k === 0 ? 2000 : null, k === 0 ? (kcal < 1800 ? 'under' : 'ok') : 'no_target'), metric: m })),
      targets: { base: nv({ energyKcal: 2000 }), target: nv({ energyKcal: 2000 }), adjustment: null },
    },
  };
}

function weekPlan(): PlanView {
  const days = Array.from({ length: 7 }, (_, k) => {
    const date = `2026-12-${14 + k}`;
    if (k === 0) return day(date, [entry(1, date, 0, 'Avena sintética', 'completed', 450), entry(2, date, 1, 'Bowl sintético', 'planned', 700)], 1150);
    return day(date, [], 0);
  });
  return {
    from: MON, to: '2026-12-20', settings,
    slots: [
      { position: 0, name: 'Desayuno', timeHhmm: '08:00', targets: nv({ energyKcal: 500 }) },
      { position: 1, name: 'Comida', timeHhmm: '14:00', targets: nv({ energyKcal: 800, proteinG: 45 }) },
    ],
    days,
    slotTargets: [{ metric: 'energy_kcal', daily: 2000, slotsSum: 1300, unallocated: 700, state: 'under' }],
  };
}

const meals: MealSummary[] = [
  { id: 7, recipeId: null, name: 'Ensalada sintética', format: 'salad', servings: 1, versionNo: 1, ingredientCount: 3, energyKcalPerServing: 520, proteinGPerServing: 35, favorite: true, tags: [], hasImage: false, updatedAt: '2026-12-10' },
];

const summary: WeekSummary = {
  days: weekPlan().days.map((d) => d.totals), averages: weekPlan().days[0].totals.rows.map((r) => ({ metric: r.metric, unit: r.unit, average: 1150, daysCounted: 1, partial: false, daysUnder: 1, daysOk: 0, daysOver: 0, daysWithoutTarget: 0 })),
  daysWithoutPlan: 6, plannedEntries: 1, completedEntries: 1, skippedEntries: 0, repeatedFoods: [{ foodId: 'syn', name: 'Pollo sintético', days: 2, entries: 3 }],
  effort: { distinctMeals: 2, minutes: 25, ingredientsWithMinutes: 2, ingredientsTotal: 4, partial: true }, variety: [],
  notes: ['La media semanal no compensa todos los desequilibrios diarios: revisa también cada día.', 'Estimación.'],
};

const preview: WeekPreview = {
  entries: [{ date: '2026-12-15', slotPosition: 0, sortOrder: 0, slotName: 'Desayuno', timeHhmm: '08:00', mealId: 7, mealVersionId: 70, mealName: 'Ensalada sintética', servings: 1, origin: 'generated', templateId: null, energyKcal: 520, proteinG: 35 }],
  empty: [], dayCategories: [], warnings: [], variety: [],
};

function handler(cmd: string): unknown {
  switch (cmd) {
    case 'get_plan': return weekPlan();
    case 'list_meals': return meals;
    case 'get_week_summary': return summary;
    case 'get_planner_settings': return settings;
    case 'save_planner_settings': return settings;
    case 'list_plan_templates': return [];
    case 'preview_week_plan': return preview;
    case 'apply_week_preview': return 1;
    case 'add_plan_entry': case 'complete_plan_entry': return 5;
    default: return null;
  }
}

describe('Planificador', () => {
  beforeEach(() => {
    usePlanner.getState().reset();
    usePlanner.getState().set({ date: MON, view: 'week' });
  });

  it('muestra la semana con estado, valores y comparación con objetivos', async () => {
    setup(<PlannerPage />, handler);
    const done = await screen.findByTestId('entry-1');
    expect(within(done).getByText('Avena sintética')).toBeInTheDocument();
    expect(within(done).getByText(/Completada/)).toBeInTheDocument();
    expect(within(done).getByText(/450 kcal/)).toBeInTheDocument();
    // Completada: sin arrastre ni «Quitar»; solo deshacer.
    expect(within(done).queryByLabelText('Quitar')).toBeNull();
    expect(within(done).getByLabelText('Deshacer completada')).toBeInTheDocument();
    expect(screen.getAllByText('Falta').length).toBeGreaterThan(0);
    expect(screen.getByText(/sin asignar 700/)).toBeInTheDocument();
    // Entrada planificada con versión nueva: actualización explícita.
    expect(within(screen.getByTestId('entry-2')).getByText(/Hay versión nueva/)).toBeInTheDocument();
  });

  it('completa una entrada y asigna una comida con clic', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<PlannerPage />, handler);
    const planned = await screen.findByTestId('entry-2');
    await user.click(within(planned).getByLabelText('Marcar completada'));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'complete_plan_entry')?.args).toEqual({ id: 2 }));
    await user.click(await screen.findByRole('button', { name: /^Ensalada sintética/ }));
    const slot = screen.getByTestId('slot-2026-12-15-1');
    await user.click(within(slot).getByLabelText('Añadir a Comida'));
    await waitFor(() =>
      expect(calls.find((c) => c.cmd === 'add_plan_entry')?.args).toEqual({ input: { date: '2026-12-15', slotPosition: 1, mealId: 7 } }),
    );
  });

  it('intercambia dos entradas', async () => {
    const user = userEvent.setup();
    const p = weekPlan();
    p.days[1].entries = [entry(3, '2026-12-15', 0, 'Tostada sintética', 'planned', 300)];
    const { calls } = setup(<PlannerPage />, (cmd) => (cmd === 'get_plan' ? p : handler(cmd)));
    await user.click(within(await screen.findByTestId('entry-2')).getByLabelText('Intercambiar'));
    await user.click(within(screen.getByTestId('entry-3')).getByLabelText('Intercambiar con la elegida'));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'swap_plan_entries')?.args).toEqual({ a: 2, b: 3 }));
  });

  it('resumen semanal con aviso de que la media no compensa', async () => {
    const user = userEvent.setup();
    setup(<PlannerPage />, handler);
    await user.click(await screen.findByRole('tab', { name: 'Resumen' }));
    expect(await screen.findByText(/no compensa todos los desequilibrios/)).toBeInTheDocument();
    expect(screen.getByText(/parcial: 2 de 4 ingredientes/)).toBeInTheDocument();
    expect(screen.getByText(/Pollo sintético: 2 días, 3 comidas/)).toBeInTheDocument();
  });

  it('genera la semana con vista previa y aplica solo al confirmar', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<PlannerPage />, handler);
    await user.click(await screen.findByRole('tab', { name: 'Plantillas' }));
    await user.click(screen.getByRole('button', { name: 'Ver propuesta' }));
    expect(await screen.findByText(/Ensalada sintética \(520 kcal\)/)).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === 'apply_week_preview')).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Aplicar' }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'apply_week_preview')?.args).toEqual({ entries: preview.entries }));
  });

  it('guarda una regla de entrenamiento solo si el usuario la escribe', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<PlannerPage />, handler);
    await user.click(await screen.findByRole('tab', { name: 'Ajustes' }));
    await user.type(await screen.findByLabelText('Δ g HC Fuerza'), '40');
    await user.click(screen.getByRole('button', { name: 'Guardar ajustes' }));
    await waitFor(() => {
      const s = calls.find((c) => c.cmd === 'save_planner_settings')?.args.settings as PlannerSettings;
      expect(s.trainingRules).toEqual([{ activity: 'strength', energyDeltaKcal: null, carbsDeltaG: 40 }]);
    });
  });
});
