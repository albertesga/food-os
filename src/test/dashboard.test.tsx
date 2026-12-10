import { describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { Total } from '@/lib/engine';
import type { Analytics, BodyView as BodyData, LogDraft, MetricRow, TrackingDay } from '@/lib/tracking';
import { DashboardPage } from '@/features/dashboard/DashboardPage';
import { setup } from './render';

// Datos SINTÉTICOS: el backend está simulado; la UI solo muestra lo que recibe.
const t = (value: number | null, status: Total['status'] = 'complete', unit = 'g'): Total => ({ code: 'x', unit, value, status, missingIn: [], traceIn: [] });
const metrics = ['energy_kcal', 'protein_g', 'carbs_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'] as const;

function row(k: number): MetricRow {
  const kcal = k === 0;
  return {
    metric: metrics[k], unit: kcal ? 'kcal' : 'g', target: kcal ? 2000 : k === 1 ? 140 : null,
    consumed: t(kcal ? 600 : 70), estimated: t(kcal ? 400 : 0), imported: t(0), registered: t(kcal ? 1000 : 70),
    planned: t(kcal ? 1500 : 90), pending: t(kcal ? 500 : 20), pct: kcal ? 50 : k === 1 ? 50 : null, provisional: true,
  };
}

const day: TrackingDay = {
  hasTargets: true,
  slots: [{ position: 0, name: 'Desayuno', timeHhmm: '08:00' }, { position: 1, name: 'Comida', timeHhmm: '14:00' }, { position: 2, name: 'Cena', timeHhmm: '21:00' }],
  notes: [],
  report: {
    date: '2026-12-10', complete: false, openSlots: [2], hasEstimated: true,
    rows: metrics.map((_, k) => row(k)),
    macros: { protein: { grams: t(70), kcal: 280, pct: 28 }, carbohydrate: { grams: t(120), kcal: 480, pct: 48 }, fat: { grams: t(26.7), kcal: 240, pct: 24 }, denominatorKcal: 1000, complete: true },
    groups: { measure: 'edible_weight_g', groups: [{ group: 'vegetables', grams: 200 }, { group: 'whole_grains', grams: 0 }], unclassifiedCarbG: 100, unclassifiedCarbFoods: [{ foodId: 'f-arroz', name: 'Arroz sintético' }], volumeItems: 0 },
    micronutrients: [
      { code: 'vitamin_d', unit: 'µg', value: 2, status: 'partial', itemsWithData: 1, items: 4, target: null, pct: null, pctLowerBound: true },
      { code: 'iodine', unit: 'µg', value: null, status: 'missing', itemsWithData: 0, items: 4, target: null, pct: null, pctLowerBound: false },
      { code: 'iron', unit: 'mg', value: 3, status: 'partial', itemsWithData: 3, items: 4, target: 8, pct: 37.5, pctLowerBound: true },
    ],
    plan: [
      { entryId: 1, slotPosition: 0, slotName: 'Desayuno', timeHhmm: '08:00', mealName: 'Avena sintética', state: 'completed', plannedKcal: 500 },
      { entryId: 2, slotPosition: 2, slotName: 'Cena', timeHhmm: '21:00', mealName: 'Bowl sintético', state: 'upcoming', plannedKcal: 500 },
    ],
    entries: [
      { id: 10, timeHhmm: '08:10', slotPosition: 0, slotName: 'Desayuno', label: 'Avena sintética', source: 'plan', valueKind: 'consumed', legacy: false, planEntryId: 1, mealId: 5, kcal: 600, kcalStatus: 'complete',
        items: [{ foodId: 'a', foodName: 'Pavo', role: 'protein', edible: 150, per100ml: false, wholeGrain: null, change: 'substituted', plannedPosition: 0, plannedFoodId: 'b', plannedFoodName: 'Pollo', plannedEdible: 150 }] },
      { id: 11, timeHhmm: '14:00', slotPosition: 1, slotName: 'Comida', label: 'Comida libre', source: 'built', valueKind: 'estimated', legacy: false, planEntryId: null, mealId: null, kcal: 400, kcalStatus: 'partial', items: [] },
    ],
  },
};

const draft: LogDraft = {
  source: 'plan', label: 'Bowl sintético', mealId: 7, versionId: 70, servings: 1, planEntryId: 2, date: '2026-12-10', slotPosition: 2, slotName: 'Cena', timeHhmm: '21:00',
  items: [{ foodId: 'f-arroz', quantity: { amount: 200, unit: 'g' }, plannedPosition: 0 }, { foodId: 'f-pollo', quantity: { amount: 150, unit: 'g' }, plannedPosition: 1 }],
  itemNames: ['Arroz sintético', 'Pollo sintético'],
  planned: [{ foodId: 'f-arroz', foodName: 'Arroz sintético', edible: 200 }, { foodId: 'f-pollo', foodName: 'Pollo sintético', edible: 150 }],
  intakeId: null, valueKind: null,
};

const analytics: Analytics = {
  period: 'days7', from: '2026-12-04', to: '2026-12-10', daysLogged: 4, daysIncomplete: 1, tolerancePct: 10,
  days: [{ date: '2026-12-10', hasLog: true, complete: true, hasEstimated: false, registered: metrics.map(() => ({ value: 1950, partial: false })), targets: metrics.map(() => 2000) }],
  weekly: [{ key: '2026-12-07', daysInRange: 7, daysLogged: 4, daysIncomplete: 1, averages: metrics.map(() => 2000), partial: metrics.map(() => false) }],
  monthly: [],
  trend: [{ date: '2026-12-10', energyKcal: 1950, energySma7: null, proteinG: 120, proteinSma7: null }],
  adherence: metrics.map((m, k) => ({ metric: m, daysEvaluated: k === 0 ? 4 : 0, daysWithin: k === 0 ? 2 : 0, daysUnder: k === 0 ? 1 : 0, daysOver: k === 0 ? 1 : 0, pctWithin: k === 0 ? 50 : null })),
  slotFrequency: [{ key: 'Comida', label: 'Comida', count: 3 }],
  favoriteMeals: [{ key: '5', label: 'Avena sintética', count: 3 }],
  variety: [{ weekStart: '2026-12-07', distinctFoods: 12 }],
};

const body: BodyData = {
  notice: 'El peso varía de un día a otro. La ingesta de un día no explica por sí sola una fluctuación concreta.',
  measurements: [{ id: 1, date: '2026-12-09', kind: 'weight', label: null, value: 80.2, unit: 'kg', note: null, createdAt: '2026-12-09T07:00:00Z', voided: false }],
  series: [{ kind: 'weight', label: null, unit: 'kg', points: [{ date: '2026-12-09', value: 80.2, sma7: null }] }],
};

function handler(cmd: string): unknown {
  switch (cmd) {
    case 'get_tracking_day': return day;
    case 'get_log_draft': return draft;
    case 'log_intake': return 99;
    case 'search_foods': return { items: [{ id: 'f-manzana', name: 'Manzana sintética', kind: 'generic', preparationState: 'raw', basis: 'per_100g', brand: null, category: null, foodGroup: null, sourceId: 'user', sourceName: 'Usuario', sourceType: 'user', verificationStatus: 'user_entered', energyKcal: 52, protein: 0.3 }], hasMore: false };
    case 'get_nutrition_analytics': return analytics;
    case 'list_body_measurements': return body;
    case 'add_body_measurement': return 2;
    case 'update_plan_entry': return null;
    default: return null;
  }
}

describe('Panel de nutrición', () => {
  it('separa consumido, estimado y planificado; marca datos incompletos sin puntuación única', async () => {
    setup(<DashboardPage />, handler);
    const energy = await screen.findByLabelText('Energía');
    expect(within(energy).getByText('1000 kcal')).toBeInTheDocument();
    expect(within(energy).getByText(/Pesado 600 kcal/)).toBeInTheDocument();
    expect(within(energy).getByText(/Estimado 400 kcal/)).toBeInTheDocument();
    expect(within(energy).getByText(/Planificado pendiente 500 kcal/)).toBeInTheDocument();
    expect(within(energy).getByText('Provisional')).toBeInTheDocument();
    expect(screen.getByText(/Día incompleto: 1 franja/)).toBeInTheDocument();
    // Fibra sin objetivo: sin porcentaje.
    expect(within(screen.getByLabelText('Fibra')).getByText('Sin objetivo')).toBeInTheDocument();
    // Micronutrientes: parcial como mínimo, sin dato nunca como 0, % como cota inferior.
    const micro = screen.getByLabelText('Micronutrientes');
    expect(within(micro).getByText('≥ 2 µg (parcial)')).toBeInTheDocument();
    expect(within(micro).getByText('1 de 4')).toBeInTheDocument();
    expect(within(micro).getByText('Sin dato')).toBeInTheDocument();
    expect(within(micro).getByText(/≥ 38 %/)).toBeInTheDocument();
    expect(screen.queryByText(/puntuación|score/i)).not.toBeInTheDocument();
    // Sustitución visible y grupos con integral sin clasificar.
    expect(screen.getByText('Pollo → Pavo')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Marcar «Arroz sintético» como integral/ })).toBeInTheDocument();
  });

  it('registra una comida del plan con cantidades ajustadas y refresca el panel', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<DashboardPage />, handler);
    const plan = await screen.findByLabelText('Plan del día');
    await user.click(within(plan).getByRole('button', { name: 'Registrar' }));
    const dialog = await screen.findByRole('dialog', { name: 'Registrar comida del plan' });
    const amount = await within(dialog).findByLabelText('Cantidad de Arroz sintético');
    await user.clear(amount);
    await user.type(amount, '150');
    await user.click(within(dialog).getByRole('radio', { name: 'Estimado (a ojo)' }));
    await user.click(within(dialog).getByRole('button', { name: 'Registrar' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'log_intake')).toBe(true));
    const input = calls.find((c) => c.cmd === 'log_intake')!.args.input as Record<string, unknown>;
    expect(input).toMatchObject({ source: 'plan', planEntryId: 2, valueKind: 'estimated', slotPosition: null });
    expect((input.items as { quantity: { amount: number }; plannedPosition: number }[])[0]).toMatchObject({ quantity: { amount: 150 }, plannedPosition: 0 });
    await waitFor(() => expect(calls.filter((c) => c.cmd === 'get_tracking_day').length).toBeGreaterThan(1));
  });

  it('añade un alimento suelto y omite una comida del plan', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<DashboardPage />, handler);
    await user.click(await screen.findByRole('button', { name: /Alimento$/ }));
    const dialog = await screen.findByRole('dialog', { name: 'Añadir alimento' });
    await user.type(within(dialog).getByPlaceholderText('Añadir alimento…'), 'manz');
    await user.click(await within(dialog).findByRole('button', { name: /Manzana sintética/ }));
    await user.click(within(dialog).getByRole('button', { name: 'Registrar' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'log_intake')).toBe(true));
    expect(calls.find((c) => c.cmd === 'log_intake')!.args.input).toMatchObject({ source: 'food', valueKind: 'consumed', items: [{ foodId: 'f-manzana', quantity: { amount: 100, unit: 'g' } }] });

    await user.click(within(screen.getByLabelText('Plan del día')).getByRole('button', { name: 'Omitir' }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'update_plan_entry')?.args).toEqual({ id: 2, update: { skipped: true } }));
  });

  it('historial con periodos y adherencia por objetivo', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<DashboardPage />, handler);
    await user.click(await screen.findByRole('radio', { name: 'Historial' }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'get_nutrition_analytics')?.args).toMatchObject({ period: 'days30' }));
    await user.click(screen.getByRole('radio', { name: '7 días' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'get_nutrition_analytics' && c.args.period === 'days7')).toBe(true));
    const adh = await screen.findByLabelText('Adherencia');
    expect(within(adh).getByText('2 de 4')).toBeInTheDocument();
    expect(within(adh).getByText('50 %')).toBeInTheDocument();
    expect(within(adh).getAllByText('Sin datos').length).toBeGreaterThan(0);
    expect(screen.getByText(/4 día\(s\) con registro/)).toBeInTheDocument();
  });

  it('medidas corporales: valida rango, guarda y muestra el aviso de fluctuaciones', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<DashboardPage />, handler);
    await user.click(await screen.findByRole('radio', { name: 'Medidas' }));
    expect(await screen.findByText(/no explica por sí sola/)).toBeInTheDocument();
    const value = screen.getByLabelText('Valor (kg)');
    await user.type(value, '900');
    await user.click(screen.getByRole('button', { name: 'Guardar medida' }));
    expect(await screen.findByText('Entre 30 y 300 kg.')).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === 'add_body_measurement')).toBe(false);
    await user.clear(value);
    await user.type(value, '80,4');
    await user.click(screen.getByRole('button', { name: 'Guardar medida' }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'add_body_measurement')?.args).toMatchObject({ measurement: { kind: 'weight', value: 80.4 } }));
  });
});
