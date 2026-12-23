import { beforeEach, describe, expect, it } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { MealResult, Total } from '@/lib/engine';
import type { FoodSummary } from '@/lib/foodDb';
import type { MealDetail, MealDraft, MealEvaluation } from '@/lib/meals';
import { MealBuilderPage } from '@/features/meal-builder/MealBuilderPage';
import { PlateIllustration } from '@/features/meal-builder/plate/PlateIllustration';
import { lookFor } from '@/features/meal-builder/plate/look';
import { suggestRole } from '@/features/meal-builder/roles';
import { useBuilder } from '@/features/meal-builder/store';
import { completeState } from './fixtures';
import { setup } from './render';

const food = (id: string, name: string, foodGroup: string | null): FoodSummary => ({
  id, name, kind: 'generic', preparationState: 'roasted', basis: 'per_100g', brand: null, category: null, foodGroup,
  sourceId: 'usda-fdc-sr-legacy', sourceName: 'USDA SR Legacy', sourceType: 'official_analytical', verificationStatus: 'official',
  energyKcal: 165, protein: 31.02, carbohydrate: 0, fatTotal: 3.57, favorite: false, superseded: false,
});
const okVerdict = {
  allowed: true, allergyBlocked: false, blocks: [], warnings: [], level: 'neutral' as const, levelSource: null,
  availability: null, inPantry: false, dataStatus: 'reviewed' as const,
};
const chicken = food('usda-fdc-sr-legacy:171477', 'Chicken, broilers or fryers, breast, roasted', 'Poultry Products');
const broccoli = food('usda-fdc-sr-legacy:170379', 'Broccoli, raw', 'Vegetables and Vegetable Products');

const total = (code: string, value: number | null, unit = 'g'): Total => ({ code, unit, value, status: value == null ? 'missing' : 'complete', missingIn: [], traceIn: [] });

/** Motor simulado: valores fijos y reconocibles para comprobar que la UI muestra lo que llega por IPC. */
function fakeEval(d: MealDraft): MealEvaluation {
  const g = d.ingredients.map((i) => i.quantity.amount);
  const sum = g.reduce((a, b) => a + b, 0);
  const result: MealResult = {
    ingredients: d.ingredients.map((i, k) => ({
      position: k, food: { id: i.foodId, name: i.foodId, sourceId: 'usda-fdc-sr-legacy', sourceFoodId: null, preparationState: 'roasted', basis: 'per_100g' },
      quantity: i.quantity, entered: g[k], edibleAsWeighed: g[k], recordAmount: g[k], conversion: { kind: 'none' }, steps: [], role: i.role ?? null, allocation: [],
      nutrients: [{ code: 'energy_kcal', unit: 'kcal', value: 1234.5, status: 'known', retentionPct: null, retentionOrigin: null, retentionMissing: false }],
      warnings: [],
    })),
    servings: d.servings,
    total: [total('energy_kcal', 4321, 'kcal'), total('protein', 11.1), total('fiber', null)],
    perServing: [total('energy_kcal', 4321, 'kcal'), total('protein', 11.1), total('fiber', null)],
    energy: {
      convention: 'eu1169_annex14', factors: { carbohydrate: 4, protein: 4, fat: 9, fiber: 2, alcohol: 7 },
      protein: { grams: total('protein', 11.1), kcal: 44.4, pctOfMacroEnergy: 50 },
      carbohydrate: { grams: total('carbohydrate_total', 5), kcal: 20, pctOfMacroEnergy: 22.5 },
      fat: { grams: total('fat_total', 2.7), kcal: 24.3, pctOfMacroEnergy: 27.5 },
      carbBasis: [], denominatorKcal: 88.7, denominatorLabel: 'Energía de proteína + hidratos de carbono + grasa',
      declaredEnergyKcal: total('energy_kcal', 90, 'kcal'), differenceKcal: 1.3, explained: [], unexplainedKcal: null, notes: [],
    },
    plate: {
      measure: 'edible_weight_g', measureLabel: 'peso comestible', denominatorG: sum,
      groups: [{ role: 'vegetable', grams: 200, pct: 57.14, ingredients: [1] }], unclassifiedG: 0, unclassifiedPct: null,
      unclassifiedIngredients: [], excludedVolumeIngredients: [], notes: [],
    },
  };
  return {
    result,
    adjustable: d.ingredients.flatMap((i, k) => (i.locked ? [] : [k])),
    targets: {
      marginPct: d.marginPct, mandatoryTotal: d.targets.filter((t) => t.priority === 'mandatory').length, mandatoryWithin: 0, notes: [],
      deviations: d.targets.map((t) => ({ metric: t.metric, priority: t.priority, unit: 'g', target: t.value, actual: 11.1, partial: false, diff: 11.1 - t.value, diffKcal: (11.1 - t.value) * 4, diffPct: ((11.1 - t.value) / t.value) * 100, status: 'below' })),
    },
  };
}

function savedFrom(d: MealDraft, id: number, name: string, versionNo = 1): MealDetail {
  return {
    id, name, notes: null, instructions: null, duplicatedFromMealId: null, recipeId: null, createdAt: '', updatedAt: '', favorite: false, tags: [], image: null,
    version: { id: versionNo, versionNo, createdAt: '', draft: d, snapshot: fakeEval(d), groups: [] },
    versions: [{ id: versionNo, versionNo, createdAt: '', energyKcalPerServing: 4321 }],
  };
}

function backend() {
  const drafts: MealDraft[] = [];
  let saved: MealDraft | null = null;
  return {
    drafts,
    handler: (cmd: string, args: Record<string, unknown>): unknown => {
      switch (cmd) {
        case 'get_onboarding_state': return completeState;
        case 'search_foods': return { items: [chicken, broccoli], hasMore: false };
        case 'search_preference_foods': return { items: [chicken, broccoli].map((f) => ({ ...f, verdict: okVerdict })), hasMore: false };
        case 'get_food_verdicts': return (args.foodIds as string[]).map((id) => ({ ...(id === chicken.id ? chicken : broccoli), verdict: okVerdict }));
        case 'get_food': return { ...(args.id === chicken.id ? chicken : broccoli), portions: [], nutrients: [] };
        case 'evaluate_meal': drafts.push(args.draft as MealDraft); return fakeEval(args.draft as MealDraft);
        case 'save_meal': { const i = args.input as { name: string; draft: MealDraft; mealId: number | null }; saved = i.draft; return savedFrom(i.draft, i.mealId ?? 7, i.name, i.mealId ? 2 : 1); }
        case 'get_meal': return savedFrom(saved!, 7, 'Bowl de pollo');
        case 'duplicate_meal': return savedFrom(saved!, 8, 'Bowl de pollo (copia)');
        default: return [];
      }
    },
  };
}

const last = (drafts: MealDraft[]) => drafts[drafts.length - 1];

describe('constructor de platos', () => {
  beforeEach(() => useBuilder.getState().reset());

  it('añade ingredientes, muestra los valores del motor y recalcula al cambiar la cantidad', async () => {
    const b = backend();
    setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${chicken.name}` }));
    await waitFor(() => expect(last(b.drafts)?.ingredients).toHaveLength(1));
    expect(last(b.drafts).ingredients[0]).toMatchObject({ foodId: chicken.id, quantity: { amount: 100, unit: 'g' }, role: 'protein', locked: false });
    // Totales tal cual llegan del motor (la UI no calcula).
    expect(await screen.findByText('4321')).toBeInTheDocument();
    const qty = screen.getByLabelText(`Cantidad de ${chicken.name}`);
    await user.clear(qty);
    await user.type(qty, '150');
    await waitFor(() => expect(last(b.drafts).ingredients[0].quantity.amount).toBe(150));
  });

  it('bloquea un ingrediente: no se puede editar ni quitar y se envía bloqueado', async () => {
    const b = backend();
    setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${chicken.name}` }));
    await user.click(await screen.findByRole('button', { name: `Bloquear ${chicken.name}` }));
    expect(screen.getByLabelText(`Cantidad de ${chicken.name}`)).toBeDisabled();
    expect(screen.getByRole('button', { name: `Quitar ${chicken.name}` })).toBeDisabled();
    await waitFor(() => expect(last(b.drafts).ingredients[0].locked).toBe(true));
    useBuilder.getState().setQuantity(useBuilder.getState().items[0].key, { amount: 999 });
    expect(useBuilder.getState().items[0].quantity.amount).toBe(100);
  });

  it('cambiar de formato solo cambia la presentación', async () => {
    const b = backend();
    setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${broccoli.name}` }));
    await waitFor(() => expect(b.drafts.length).toBeGreaterThan(0));
    const before = last(b.drafts);
    await user.click(screen.getByRole('radio', { name: 'Wrap' }));
    await waitFor(() => expect(last(b.drafts).format).toBe('wrap'));
    expect({ ...last(b.drafts), format: before.format }).toEqual(before);
    expect(screen.getByRole('img', { name: /Wrap con Broccoli/ })).toBeInTheDocument();
  });

  it('muestra las dos visualizaciones por separado con su medida', async () => {
    const b = backend();
    setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${broccoli.name}` }));
    const macros = await screen.findByRole('region', { name: 'Distribución de macronutrientes' });
    const comp = screen.getByRole('region', { name: 'Composición del plato' });
    expect(within(macros).getByText('50 %')).toBeInTheDocument();
    expect(within(comp).getByText(/peso comestible total/)).toBeInTheDocument();
    expect(within(comp).getByText(/No es % de superficie/)).toBeInTheDocument();
    expect(within(comp).getByText('57,1 %')).toBeInTheDocument();
  });

  it('objetivos: obligatorio/preferencia, precarga del plan y feedback neutro', async () => {
    const b = backend();
    setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${chicken.name}` }));
    const targets = await screen.findByRole('region', { name: 'Objetivos de la comida' });
    await user.selectOptions(within(targets).getByRole('combobox'), '0');
    await waitFor(() => expect(last(b.drafts).targets).toEqual([{ metric: 'energy_kcal', value: 800, priority: 'preference' }]));
    await user.type(within(targets).getByLabelText('Objetivo de proteína'), '60');
    await user.click((await within(targets).findAllByRole('button', { name: 'Preferencia' }))[1]);
    await waitFor(() => expect(last(b.drafts).targets.find((t) => t.metric === 'protein_g')?.priority).toBe('mandatory'));
    expect(await within(targets).findAllByText('Por debajo')).not.toHaveLength(0);
    expect(within(targets).getByText(/Obligatorios dentro del margen/)).toBeInTheDocument();
    expect(targets.innerHTML).not.toMatch(/text-danger|bg-danger|text-green|bg-green/);
  });

  it('guarda, crea versión y duplica', async () => {
    const b = backend();
    const { calls } = setup(<MealBuilderPage />, b.handler);
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: `Añadir ${chicken.name}` }));
    await user.type(screen.getByLabelText('Nombre de la comida'), 'Bowl de pollo');
    await user.click(screen.getByRole('button', { name: /Guardar comida/ }));
    await screen.findByText('Comida guardada.');
    const save = calls.find((c) => c.cmd === 'save_meal')!.args.input as { name: string; mealId: number | null; draft: MealDraft };
    expect(save).toMatchObject({ name: 'Bowl de pollo', mealId: null });
    expect(save.draft.ingredients[0].foodId).toBe(chicken.id);
    await user.click(screen.getByRole('button', { name: /Guardar versión/ }));
    await screen.findByText(/versión 2/);
    expect((calls.filter((c) => c.cmd === 'save_meal')[1].args.input as { mealId: number }).mealId).toBe(7);
    await user.click(screen.getByRole('button', { name: /Duplicar/ }));
    await screen.findByText(/Duplicada como «Bowl de pollo \(copia\)»/);
    expect(calls.some((c) => c.cmd === 'duplicate_meal' && c.args.id === 7)).toBe(true);
  });
});

describe('biblioteca', () => {
  beforeEach(() => useBuilder.getState().reset());
  it('avisa mientras hay una importación de alimentos en curso', async () => {
    setup(<MealBuilderPage />, (cmd) => {
      if (cmd === 'get_onboarding_state') return completeState;
      if (cmd === 'list_import_jobs') return [{ id: 1, sourceId: 'usda-fdc-sr-legacy', status: 'running' }];
      if (cmd === 'search_foods') return { items: [], hasMore: false };
      return [];
    });
    expect(await screen.findByText(/Importando la base de alimentos USDA/)).toBeInTheDocument();
  });
});

describe('ilustración y roles', () => {
  const items = [
    { key: 'a', foodId: 'x:1', name: 'Rice, white, cooked', role: 'carbohydrate' as const, grams: 160 },
    { key: 'b', foodId: 'x:2', name: 'Tomato, raw', role: 'vegetable' as const, grams: 100 },
  ];

  it('es determinista y cambia al añadir un ingrediente', () => {
    const a = render(<PlateIllustration items={items} format="plate" />).container.innerHTML;
    const b = render(<PlateIllustration items={items} format="plate" />).container.innerHTML;
    const strip = (s: string) => s.replace(/plate-[a-z0-9-]+/gi, 'ID');
    expect(strip(a)).toEqual(strip(b));
    const c = render(<PlateIllustration items={[...items, { key: 'c', foodId: 'x:3', name: 'Olive oil', role: 'added_fat', grams: 10 }]} format="plate" />).container.innerHTML;
    expect(strip(c)).not.toEqual(strip(a));
  });

  it('cada formato tiene su contenedor y una descripción accesible', () => {
    for (const f of ['salad', 'bowl', 'plate', 'warm_bowl', 'cold_plate', 'wrap', 'sandwich', 'smoothie', 'custom'] as const) {
      const { getByRole, unmount } = render(<PlateIllustration items={items} format={f} />);
      expect(getByRole('img').getAttribute('aria-label')).toMatch(/Rice, white, cooked 160 g/);
      unmount();
    }
  });

  it('sugiere rol por nombre, categoría o grupo de la fuente', () => {
    expect(suggestRole({ name: 'Potatoes, boiled', category: null, foodGroup: 'Vegetables and Vegetable Products' })).toBe('carbohydrate');
    expect(suggestRole({ name: 'Broccoli, raw', category: null, foodGroup: 'Vegetables and Vegetable Products' })).toBe('vegetable');
    expect(suggestRole({ name: 'Garbanzos', category: 'legumes', foodGroup: null })).toBe('legume_mixed');
    expect(suggestRole({ name: 'Algo raro', category: null, foodGroup: null })).toBeNull();
    expect(lookFor('Tomatoes, red, ripe, raw', 'vegetable', 'k').texture).toBe('rounds');
    expect(lookFor('Eggplant, raw', 'vegetable', 'k').texture).toBe('cubes');
    expect(lookFor('Butter, salted', 'added_fat', 'k').texture).toBe('cubes');
  });
});
