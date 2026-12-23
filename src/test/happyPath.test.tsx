import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '@/App';
import type { Total } from '@/lib/engine';
import { addDays, type DayView, type EntryView, type PlanView } from '@/lib/planner';
import type { RecipeReviewItem, RecipeSummary } from '@/lib/recipes';
import type { ItemView } from '@/lib/shopping';
import type { NutrientValues, OnboardingState } from '@/lib/types';
import { mealSchedule, MEAL_COUNTS } from '@/features/start/schedule';
import { parseInstructions, stepMinutes } from '@/features/cook/steps';
import { niceTicks } from '@/features/progress/ticks';
import { nextEntry, weekLabel, weeksToPlan } from '@/lib/week';
import { completeState, emptyState, recipeDetail, recipeSummary } from './fixtures';
import { setup } from './render';

// Recorrido principal con un backend SINTÉTICO: la UI solo muestra lo que recibe. Hoy es miércoles 16.
const TODAY = '2026-12-16';
const MONDAY = '2026-12-14';
beforeEach(() => { vi.useFakeTimers({ toFake: ['Date'] }); vi.setSystemTime(new Date(2026, 11, 16, 10, 0)); });
afterEach(() => { vi.useRealTimers(); });

const nv: NutrientValues = { energyKcal: null, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null };
const total = (value: number, unit = 'g'): Total => ({ code: 'x', unit, value, status: 'complete', missingIn: [], traceIn: [] });
const recipe = recipeSummary('syn-chicken-bowl', 'Bowl sintético de pollo');
const other = recipeSummary('syn-lentils', 'Lentejas sintéticas');

function entry(id: number, date: string, slot: number, r: RecipeSummary, extra: Partial<EntryView> = {}): EntryView {
  return {
    id, date, slotPosition: slot, sortOrder: 0, slotName: slot ? 'Cena' : 'Comida', timeHhmm: slot ? '21:00' : '14:00', mealId: id, recipeId: r.id, mealName: r.name,
    mealVersionId: id, versionNo: 1, latestVersionNo: 1, servings: 1.5, status: 'planned', origin: 'generated', logId: null,
    values: { metrics: [total(700, 'kcal'), total(45), total(60), total(20), total(8), total(150), total(0)], composition: [] }, blockedFoods: [], ...extra,
  };
}

interface World { entries: EntryView[]; listed: boolean; reviews: RecipeReviewItem[]; recipes: RecipeSummary[]; created: number; checked: number[]; state: OnboardingState }

function backend(over: Partial<World> = {}) {
  const w: World = { entries: [], listed: false, reviews: [], recipes: [recipe, other], created: 2, checked: [], state: completeState, ...over };
  const plan = (from: string): PlanView => ({
    from, to: addDays(from, 6), settings: null as never, slotTargets: [],
    slots: [{ position: 0, name: 'Comida', timeHhmm: '14:00', targets: nv }, { position: 1, name: 'Cena', timeHhmm: '21:00', targets: nv }],
    days: Array.from({ length: 7 }, (_, i): DayView => {
      const date = addDays(from, i);
      return { date, weekday: i, activities: [], entries: w.entries.filter((e) => e.date === date), totals: { date, plannedCount: 0, completedCount: 0, skippedCount: 0, rows: [], targets: null } } as unknown as DayView;
    }),
  });
  const item = (id: number, label: string): ItemView => ({
    id, foodId: `syn:${id}`, label: `${label}, nombre largo de la base`, shortName: label, emoji: null, group: 'vegetables', measure: 'raw_edible', requiredQty: 300, manualQty: null, freeUnit: null, uses: 1,
    useDetails: [], warnings: [], status: 'need', purchasedQty: null, checked: w.checked.includes(id), removed: false, origin: 'plan', notes: null, pantry: { kind: 'none' },
    remaining: { needed: 300, fromPantry: 0, toBuy: 300, pantryNotApplied: false }, preferredUnit: null, displayQty: 300, displayUnit: 'g', price: null, cost: null,
  });
  const handler = (cmd: string, a: Record<string, unknown>): unknown => {
    switch (cmd) {
      case 'get_onboarding_state': return w.state;
      case 'list_import_jobs': return [{ id: 1, status: 'completed' }];
      case 'list_recipes': return w.recipes;
      case 'list_recipe_reviews': return w.reviews;
      case 'review_food_restrictions': w.reviews = []; return null;
      case 'get_recipe': return recipeDetail();
      case 'get_plan': return plan(a.from as string);
      case 'plan_recipe_week':
        if (w.created > 0 && a.date === MONDAY) w.entries = [entry(1, TODAY, 0, recipe), entry(2, TODAY, 1, other)];
        return { weekStart: MONDAY, created: w.created, replaced: 0, emptySlots: [] };
      case 'list_recipe_options': return [{ recipe: other, servings: 2, energyKcal: 690 }];
      case 'plan_recipe': return 9;
      case 'list_shopping_lists': return w.listed ? [{ id: 5, name: 'Compra', scope: 'week', dateFrom: TODAY, dateTo: '2026-12-20', favorite: false, archived: false, items: 2, pending: 2 - w.checked.length, createdAt: '' }] : [];
      case 'generate_shopping_list': w.listed = true; return 5;
      case 'preview_shopping_refresh': return { listId: 5, entries: 2, added: [], changed: [], gone: [] };
      case 'get_shopping_list': return { id: 5, name: 'Compra', items: [item(1, 'Tomate'), item(2, 'Calabacín')], cost: { value: null } };
      case 'set_shopping_item_checked': w.checked = [a.id as number]; return null;
      case 'complete_plan_entry': w.entries = w.entries.map((e) => (e.id === a.id ? { ...e, status: 'completed' } : e)); return null;
      case 'estimate_energy': return { energyKcal: { low: 2000, high: 2200 } };
      case 'propose_macros': return { energyKcal: a.energyKcal, proteinG: 130, carbsG: 240, fatG: 70, fiberG: 30, warnings: [], sources: [] };
      case 'complete_onboarding': w.state = completeState; return null;
      default: return null;
    }
  };
  return { w, handler };
}
const names = (calls: { cmd: string }[]) => calls.map((c) => c.cmd);

describe('primer arranque', () => {
  async function untilLastScreen(user: ReturnType<typeof userEvent.setup>, restrict?: () => Promise<void>) {
    await user.click(await screen.findByRole('radio', { name: /Mantenerme/ }));
    await user.click(screen.getByRole('button', { name: 'Siguiente' }));
    await user.type(screen.getByLabelText('Cómo te llamamos'), 'Ana');
    await user.type(screen.getByLabelText('Edad'), '40');
    await user.type(screen.getByLabelText('Altura (cm)'), '165');
    await user.type(screen.getByLabelText('Peso (kg)'), '61,5');
    await user.click(screen.getByRole('button', { name: 'Siguiente' }));
    await screen.findByRole('heading', { name: '¿Hay algo que no comas?' });
    await restrict?.();
    await user.click(screen.getByRole('button', { name: restrict ? 'Siguiente' : 'Como de todo' }));
    expect(await screen.findByText('2100 kcal')).toBeInTheDocument();
  }

  it('cuatro pantallas y sale con la semana creada', async () => {
    const { handler } = backend({ state: emptyState });
    const { calls } = setup(<App />, handler);
    const user = userEvent.setup();
    await untilLastScreen(user);
    await user.click(screen.getByRole('button', { name: 'Crear mi semana' }));
    expect(await screen.findByRole('heading', { name: 'Tu semana' })).toBeInTheDocument();
    expect(await screen.findByRole('button', { name: 'Bowl sintético de pollo, Comida' })).toBeInTheDocument();
    const saved = (cmd: string) => calls.find((c) => c.cmd === cmd)!.args;
    expect(saved('save_profile').profile).toMatchObject({ nickname: 'Ana', weightKg: 61.5, weightGoal: 'maintain', sex: null });
    expect(saved('save_daily_targets').targets).toMatchObject({ energyKcal: 2100, method: 'estimated' });
    expect((saved('save_meal_schedule').meals as unknown[]).length).toBe(3);
    // El perfil y los objetivos se guardan antes de generar, y el arranque se cierra al final.
    const order = names(calls);
    expect(order.indexOf('save_meal_schedule')).toBeLessThan(order.indexOf('plan_recipe_week'));
    expect(order.indexOf('plan_recipe_week')).toBeLessThan(order.indexOf('complete_onboarding'));
  });

  it('no acepta menores de edad', async () => {
    const { calls } = setup(<App />, backend({ state: emptyState }).handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('radio', { name: /Mantenerme/ }));
    await user.click(screen.getByRole('button', { name: 'Siguiente' }));
    await user.type(screen.getByLabelText('Edad'), '16');
    await user.click(screen.getByRole('button', { name: 'Siguiente' }));
    expect(await screen.findByText(/pensado para adultos/)).toBeInTheDocument();
    expect(names(calls)).not.toContain('save_profile');
  });

  it('con alergias pide confirmar ingredientes antes de crear nada', async () => {
    const reviews: RecipeReviewItem[] = [
      { foodId: 'f-yogur', name: 'Yogur', emoji: null, origin: 'dairy', allergens: ['milk'], fromCatalog: true, recipeCount: 9 },
      { foodId: 'f-arroz', name: 'Arroz', emoji: null, origin: 'plant', allergens: [], fromCatalog: true, recipeCount: 7 },
      { foodId: 'f-caldo', name: 'Caldo', emoji: null, origin: null, allergens: [], fromCatalog: false, recipeCount: 3 },
    ];
    const { handler } = backend({ state: emptyState, reviews });
    const { calls } = setup(<App />, handler);
    const user = userEvent.setup();
    await untilLastScreen(user, async () => { await user.click(screen.getByRole('checkbox', { name: /gluten/i })); });
    await user.click(screen.getByRole('button', { name: 'Crear mi semana' }));
    const sheet = await screen.findByRole('dialog', { name: 'Confirmar ingredientes' });
    expect(names(calls)).not.toContain('plan_recipe_week');
    // Lo que no tiene datos propios no se confirma solo.
    expect(within(sheet).getByRole('checkbox', { name: 'Confirmar Caldo' })).toBeDisabled();
    await user.click(within(sheet).getByRole('button', { name: 'He comprobado estos 2 ingredientes' }));
    await waitFor(() => expect(names(calls)).toContain('plan_recipe_week'));
    const confirmed = calls.filter((c) => c.cmd === 'review_food_restrictions').map((c) => JSON.stringify(c.args)).join();
    expect(confirmed).toContain('f-yogur');
    expect(confirmed).toContain('f-arroz');
    expect(confirmed).not.toContain('f-caldo');
  });
});

describe('hoy y semana', () => {
  it('sin plan, un botón crea la semana y lleva a ella', async () => {
    const { calls } = setup(<App />, backend().handler);
    const user = userEvent.setup();
    expect(await screen.findByRole('heading', { name: '¿Qué comemos esta semana?' })).toBeInTheDocument();
    await user.click(await screen.findByRole('button', { name: 'Crear mi semana' }));
    expect(await screen.findByRole('heading', { name: 'Tu semana' })).toBeInTheDocument();
    expect(calls.find((c) => c.cmd === 'plan_recipe_week')!.args).toMatchObject({ date: MONDAY, today: TODAY, replace: false });
  });

  it('si no cabe ninguna receta lo dice, sin fingir que ha funcionado', async () => {
    setup(<App />, backend({ created: 0 }).handler);
    await userEvent.setup().click(await screen.findByRole('button', { name: 'Crear mi semana' }));
    expect(await screen.findByText(/No hay más recetas que encajen/)).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '¿Qué comemos esta semana?' })).toBeInTheDocument();
  });

  it('cambia una comida desde su ficha y ajusta la cantidad a la vista', async () => {
    const { calls } = setup(<App />, backend({ entries: [entry(1, TODAY, 0, recipe)] }).handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Semana' }));
    await user.click(await screen.findByRole('button', { name: 'Bowl sintético de pollo, Comida' }));
    const sheet = screen.getByRole('dialog', { name: 'Bowl sintético de pollo' });
    expect(within(sheet).getByText('1,5 raciones')).toBeInTheDocument();
    await user.click(within(sheet).getByRole('button', { name: 'Más raciones' }));
    await waitFor(() => expect(JSON.stringify(calls.find((c) => c.cmd === 'update_plan_entry')?.args)).toContain('"servings":2'));
    await user.click(within(sheet).getByRole('button', { name: 'Cambiar' }));
    await user.click(await within(sheet).findByRole('button', { name: /Lentejas sintéticas.*2 raciones/ }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'plan_recipe')?.args.input).toEqual({ date: TODAY, slotPosition: 0, recipeId: 'syn-lentils', replaceEntryId: 1 }));
  });

  it('«Más» reúne las herramientas avanzadas y deja volver', async () => {
    setup(<App />, backend().handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Más' }));
    await user.click(screen.getByRole('button', { name: /Constructor de platos/ }));
    const nav = screen.getByRole('navigation', { name: 'Navegación principal' });
    expect(within(nav).getAllByRole('button').map((b) => b.textContent)).toEqual(['Hoy', 'Recetas', 'Semana', 'Compra', 'Progreso', 'Más']);
    expect(within(nav).getByRole('button', { name: 'Más' })).toHaveAttribute('aria-current', 'page');
  });
});

describe('compra', () => {
  it('prepara la lista de la semana y marca productos con su nombre corto', async () => {
    const { calls } = setup(<App />, backend({ entries: [entry(1, TODAY, 0, recipe)] }).handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: 'Compra' }));
    await user.click(await screen.findByRole('button', { name: 'Preparar la lista' }));
    expect(await screen.findByText('0 de 2 en el carro')).toBeInTheDocument();
    await user.click(screen.getByRole('checkbox', { name: 'Tomate' }));
    expect(await screen.findByText('1 de 2 en el carro')).toBeInTheDocument();
    expect(JSON.stringify(calls.find((c) => c.cmd === 'generate_shopping_list')!.args)).toContain('"kind":"week"');
  });
});

describe('cocinar', () => {
  it('ingredientes, pasos con temporizador y registro al terminar', async () => {
    const { calls } = setup(<App />, backend({ entries: [entry(1, TODAY, 0, recipe)] }).handler);
    const user = userEvent.setup();
    const hero = await screen.findByRole('region', { name: 'Próxima comida' });
    await user.click(within(hero).getByRole('button', { name: 'Cocinar' }));
    const cook = await screen.findByRole('dialog', { name: 'Cocinar Bowl sintético de pollo' });
    // 1,5 raciones: las cantidades de la receta se escalan a lo planificado.
    expect(await within(cook).findByText('225 g')).toBeInTheDocument();
    await user.click(within(cook).getByRole('button', { name: 'Empezar a cocinar' }));
    expect(within(cook).getByText('Pica la verdura.')).toBeInTheDocument();
    expect(within(cook).queryByRole('timer')).not.toBeInTheDocument();
    await user.keyboard('{ArrowRight}');
    expect(within(cook).getByRole('timer')).toHaveTextContent('12:00');
    await user.click(within(cook).getByRole('button', { name: 'Empezar' }));
    act(() => { vi.setSystemTime(new Date(2026, 11, 16, 10, 13)); });
    expect(await within(cook).findByText('¡Tiempo!')).toBeInTheDocument();
    await user.click(within(cook).getByRole('button', { name: 'Terminado' }));
    expect(names(calls)).not.toContain('complete_plan_entry');
    await user.click(within(cook).getByRole('button', { name: 'Me lo he comido' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(calls.filter((c) => c.cmd === 'complete_plan_entry')).toHaveLength(1);
    expect(await screen.findByText('Todo registrado por hoy')).toBeInTheDocument();
  });
});

describe('ayudas de presentación', () => {
  it('lee los minutos de un paso sin confundirlos con otras cifras', () => {
    expect(stepMinutes('Hornea 10-12 min a 200 °C.')).toBe(12);
    expect(stepMinutes('Cuece 8 minutos')).toBe(8);
    expect(stepMinutes('Saltea 5 min.')).toBe(5);
    expect(stepMinutes('Precalienta el horno a 200 °C.')).toBeNull();
    expect(parseInstructions('1. Corta.\n2) Sirve.\n\n')).toEqual(['Corta.', 'Sirve.']);
  });

  it('semanas y próxima comida', () => {
    expect(weeksToPlan('2026-12-16')).toEqual(['2026-12-14']);
    expect(weeksToPlan('2026-12-19')).toEqual(['2026-12-14', '2026-12-21']);
    expect(weekLabel('2026-12-28')).toBe('28 de diciembre al 3 de enero');
    const day = { entries: [entry(1, TODAY, 0, recipe), entry(2, TODAY, 1, other)] } as DayView;
    expect(nextEntry(day, '10:00')?.id).toBe(1);
    expect(nextEntry(day, '15:20')?.id).toBe(1);
    expect(nextEntry(day, '16:00')?.id).toBe(2);
    expect(nextEntry({ ...day, entries: [entry(1, TODAY, 0, recipe)] }, '23:00')?.id).toBe(1);
  });

  it('el reparto de comidas de partida suma 100 %', () => {
    for (const n of MEAL_COUNTS) expect(mealSchedule(n).reduce((s, m) => s + (m.energySharePct ?? 0), 0)).toBe(100);
  });

  it('el eje de las gráficas usa cifras redondas y cubre el máximo', () => {
    expect(niceTicks(1950)).toEqual([0, 500, 1000, 1500, 2000]);
    expect(niceTicks(0)).toEqual([0, 1]);
  });
});
