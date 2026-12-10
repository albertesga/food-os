import { beforeEach, describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { MealResult, Total } from '@/lib/engine';
import type { FoodSummary } from '@/lib/foodDb';
import type { GenerationRequest, GenerationResult, OptimizationPreview, OptimizeRequest, Solution } from '@/lib/generator';
import type { MealDraft, MealEvaluation } from '@/lib/meals';
import { GeneratorPage } from '@/features/generator/GeneratorPage';
import { useGenerator } from '@/features/generator/store';
import { MealBuilderPage } from '@/features/meal-builder/MealBuilderPage';
import { useBuilder } from '@/features/meal-builder/store';
import { completeState } from './fixtures';
import { setup } from './render';

// Datos SINTÉTICOS: el optimizador y el motor están simulados; la UI solo debe mostrar lo que llega.
const food = (id: string, name: string): FoodSummary => ({
  id, name, kind: 'custom', preparationState: 'unspecified', basis: 'per_100g', brand: null, category: null, foodGroup: null,
  sourceId: 'user', sourceName: 'Usuario', sourceType: 'user_entered', verificationStatus: 'user_entered', energyKcal: 100, protein: 10, carbohydrate: 10, fatTotal: 1, favorite: false, superseded: false,
});
const okVerdict = { allowed: true, allergyBlocked: false, blocks: [], warnings: [], level: 'neutral' as const, levelSource: null, availability: null, inPantry: false, dataStatus: 'reviewed' as const };
const cereal = food('syn-hc', 'Sintético cereal');
const prot = food('syn-prot', 'Sintético proteína');

const total = (code: string, value: number | null, unit = 'g'): Total => ({ code, unit, value, status: value == null ? 'missing' : 'complete', missingIn: [], traceIn: [] });

function evalWith(d: MealDraft, kcal: number, protein: number): MealEvaluation {
  const result = {
    ingredients: [], servings: d.servings,
    total: [total('energy_kcal', kcal, 'kcal'), total('fiber', 4.2)],
    perServing: [total('energy_kcal', kcal, 'kcal'), total('fiber', 4.2)],
    energy: {
      convention: 'eu1169_annex14', factors: { carbohydrate: 4, protein: 4, fat: 9, fiber: 2, alcohol: 7 },
      protein: { grams: total('protein', protein), kcal: protein * 4, pctOfMacroEnergy: 30 },
      carbohydrate: { grams: total('carbohydrate_total', 60), kcal: 240, pctOfMacroEnergy: 50 },
      fat: { grams: total('fat_total', 12), kcal: 108, pctOfMacroEnergy: 20 },
      carbBasis: [], denominatorKcal: 500, denominatorLabel: '', declaredEnergyKcal: total('energy_kcal', kcal, 'kcal'), differenceKcal: 0, explained: [], unexplainedKcal: null, notes: [],
    },
    plate: { measure: 'edible_weight_g', measureLabel: 'peso comestible', denominatorG: 300, groups: [], unclassifiedG: 0, unclassifiedPct: null, unclassifiedIngredients: [], excludedVolumeIngredients: [], notes: [] },
  } as unknown as MealResult;
  return {
    result, adjustable: [],
    targets: { marginPct: 5, mandatoryTotal: 1, mandatoryWithin: 1, notes: [], deviations: [{ metric: 'energy_kcal', priority: 'mandatory', unit: 'kcal', target: 600, actual: kcal, partial: false, diff: kcal - 600, diffKcal: kcal - 600, diffPct: ((kcal - 600) / 6), status: 'within' }] },
  };
}

function solution(rank: number, grams: number): Solution {
  const draft: MealDraft = {
    format: 'plate', servings: 1, marginPct: 5, targets: [{ metric: 'energy_kcal', value: 600, priority: 'mandatory' }],
    ingredients: [
      { foodId: cereal.id, quantity: { amount: grams, unit: 'g', measuredAs: 'edible' }, role: 'carbohydrate', allocation: [], locked: false },
      { foodId: prot.id, quantity: { amount: 120, unit: 'g', measuredAs: 'edible' }, role: 'protein', allocation: [], locked: true },
    ],
  };
  return {
    rank, status: 'optimal', draft, evaluation: evalWith(draft, 598.7, 41.3), prepMinutes: null, prepPartial: false, cost: null, costPartial: false, score: rank,
    items: [
      { foodId: cereal.id, name: cereal.name, role: 'carbohydrate', grams, locked: false, prepMinutes: null, cost: null },
      { foodId: prot.id, name: prot.name, role: 'protein', grams: 120, locked: true, prepMinutes: null, cost: null },
    ],
  };
}

const ok = (): GenerationResult => ({
  status: 'optimal', solutions: [solution(1, 87.4), solution(2, 95)], conflicts: [], discarded: [{ foodId: 'x', name: 'Cacahuete', reasons: ['Contiene cacahuete (alergia)'] }],
  notes: ['Pesos, márgenes… criterio de FOOD OS'], solver: 'microlp (good_lp)', mode: 'balanced',
  weights: { energy: { below: 3, above: 3 }, protein: { below: 3, above: 2 }, carbohydrate: { below: 1.5, above: 1.5 }, fat: { below: 1.5, above: 1.5 }, fiber: { below: 1, above: 0.3 }, vegetables: { below: 1, above: 0.3 }, fruit: { below: 0.5, above: 0.3 }, preference: 0.1, ingredientCount: 0.02, prepTime: 0.002, cost: 0, excessQuantity: 0.05, availability: 0.03, variety: 0.03 },
});

function handler(result: () => GenerationResult, requests: GenerationRequest[] = []) {
  return (cmd: string, args: Record<string, unknown>): unknown => {
    switch (cmd) {
      case 'get_onboarding_state': return completeState;
      case 'search_preference_foods': return { items: [cereal, prot].map((f) => ({ ...f, verdict: okVerdict })), hasMore: false };
      case 'get_food': return { ...(args.id === cereal.id ? cereal : prot), portions: [], nutrients: [] };
      case 'generate_meals': requests.push(args.request as GenerationRequest); return result();
      default: return [];
    }
  };
}

describe('generador de comidas', () => {
  beforeEach(() => {
    useGenerator.getState().reset();
    useBuilder.getState().reset();
  });

  it('envía objetivos, ingredientes bloqueados y modo, y muestra las alternativas del motor', async () => {
    const reqs: GenerationRequest[] = [];
    let opened = false;
    setup(<GeneratorPage onOpenBuilder={() => { opened = true; }} />, handler(ok, reqs));
    const user = userEvent.setup();
    await user.type(screen.getByLabelText('Objetivo de Energía'), '600');
    await user.selectOptions(screen.getByLabelText('Nivel de Energía'), 'hard');
    await user.type(screen.getByLabelText('Buscar ingrediente'), 'sint');
    await user.click(await screen.findByRole('button', { name: `Elegir ${prot.name}` }));
    await user.click(screen.getByRole('button', { name: `Bloquear ${prot.name}` }));
    await user.click(screen.getByRole('radio', { name: 'Alta proteína' }));
    await user.click(screen.getByRole('button', { name: /Generar comidas/ }));
    await waitFor(() => expect(reqs).toHaveLength(1));
    expect(reqs[0]).toMatchObject({
      targets: [{ metric: 'energy_kcal', value: 600, level: 'hard' }],
      candidates: [{ foodId: prot.id, lockedG: 100 }],
      mode: 'high_protein',
      alternatives: 5,
    });
    const alt = await screen.findByRole('article', { name: 'Alternativa 1' });
    expect(within(alt).getByText('87 g')).toBeInTheDocument();
    expect(within(alt).getByText('599 kcal')).toBeInTheDocument();
    expect(screen.getByRole('article', { name: 'Alternativa 2' })).toBeInTheDocument();
    expect(screen.getByText(/Cacahuete: Contiene cacahuete/)).toBeInTheDocument();
    // Enviar al constructor: borrador con cantidades sin redondear y bloqueos.
    await user.click(within(alt).getByRole('button', { name: /Enviar al constructor/ }));
    await waitFor(() => expect(opened).toBe(true));
    const b = useBuilder.getState();
    expect(b.items.map((i) => [i.food.name, i.quantity.amount, i.locked])).toEqual([[cereal.name, 87.4, false], [prot.name, 120, true]]);
    expect(b.targets).toEqual([{ metric: 'energy_kcal', value: 600, priority: 'mandatory' }]);
    expect(b.saved).toBeNull();
  });

  it('explica por qué un objetivo es imposible y no muestra comidas', async () => {
    const infeasible = (): GenerationResult => ({
      ...ok(), status: 'infeasible', solutions: [],
      conflicts: [{ kind: 'target_min', message: 'Proteína: faltan 12,0 g para llegar al mínimo obligatorio (57,0 g) con el resto de restricciones.', metric: 'protein_g', slack: 12, unit: 'g' }],
    });
    setup(<GeneratorPage onOpenBuilder={() => {}} />, handler(infeasible));
    const user = userEvent.setup();
    await user.type(screen.getByLabelText('Objetivo de Proteína'), '60');
    await user.click(screen.getByRole('button', { name: /Generar comidas/ }));
    expect(await screen.findByText(/faltan 12,0 g/)).toBeInTheDocument();
    expect(screen.getByText('Imposible con estas restricciones')).toBeInTheDocument();
    expect(screen.queryByRole('article')).toBeNull();
  });
});

describe('optimizar esta comida', () => {
  beforeEach(() => useBuilder.getState().reset());

  function preview(req: OptimizeRequest): OptimizationPreview {
    const proposed: MealDraft = { ...req.draft, ingredients: req.draft.ingredients.map((i, k) => (k === 1 ? { ...i, quantity: { ...i.quantity, amount: 165.2 } } : i)) };
    return {
      status: 'optimal', before: evalWith(req.draft, 520, 30), after: evalWith(proposed, 560, 45.5), proposed, conflicts: [], notes: [], solver: 'microlp (good_lp)',
      changes: [
        { position: 0, foodId: cereal.id, name: cereal.name, previousFoodId: null, before: 80, after: 80, unit: 'g', locked: true, kind: 'unchanged' },
        { position: 1, foodId: prot.id, name: prot.name, previousFoodId: null, before: 100, after: 165.2, unit: 'g', locked: false, kind: 'increased' },
      ],
    };
  }

  function backend(reqs: OptimizeRequest[]) {
    return (cmd: string, args: Record<string, unknown>): unknown => {
      switch (cmd) {
        case 'get_onboarding_state': return completeState;
        case 'evaluate_meal': return evalWith(args.draft as MealDraft, 520, 30);
        case 'get_food_verdicts': return (args.foodIds as string[]).map((id) => ({ ...(id === cereal.id ? cereal : prot), verdict: okVerdict }));
        case 'search_preference_foods': return { items: [], hasMore: false };
        case 'optimize_meal': reqs.push(args.request as OptimizeRequest); return preview(args.request as OptimizeRequest);
        default: return [];
      }
    };
  }

  function seed() {
    const b = useBuilder.getState();
    b.addFood(cereal, { amount: 80, unit: 'g', measuredAs: 'edible' });
    b.addFood(prot, { amount: 100, unit: 'g', measuredAs: 'edible' });
    useBuilder.getState().toggleLock(useBuilder.getState().items[0].key);
  }

  it('muestra la vista previa y descartar no cambia nada', async () => {
    seed();
    const reqs: OptimizeRequest[] = [];
    setup(<MealBuilderPage />, backend(reqs));
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: /Optimizar esta comida/ }));
    const dialog = screen.getByRole('dialog', { name: 'Optimizar esta comida' });
    await user.click(within(dialog).getByRole('radio', { name: 'Aumentar proteína' }));
    await user.click(within(dialog).getByRole('button', { name: /Calcular propuesta/ }));
    await waitFor(() => expect(reqs).toHaveLength(1));
    expect(reqs[0].action).toEqual({ kind: 'increase_protein' });
    expect(reqs[0].draft.ingredients[0].locked).toBe(true);
    const prev = await within(dialog).findByRole('region', { name: 'Vista previa' });
    expect(within(prev).getByText('165 g')).toBeInTheDocument();
    expect(within(prev).getByText('45,5 g')).toBeInTheDocument();
    await user.click(within(prev).getByRole('button', { name: 'Descartar' }));
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(useBuilder.getState().items.map((i) => i.quantity.amount)).toEqual([80, 100]);
  });

  it('aplicar cambia solo lo propuesto y conserva los bloqueados', async () => {
    seed();
    const reqs: OptimizeRequest[] = [];
    setup(<MealBuilderPage />, backend(reqs));
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: /Optimizar esta comida/ }));
    const dialog = screen.getByRole('dialog');
    await user.click(within(dialog).getByRole('button', { name: /Calcular propuesta/ }));
    await user.click(await within(dialog).findByRole('button', { name: 'Aplicar' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const items = useBuilder.getState().items;
    expect(items.map((i) => [i.food.name, i.quantity.amount, i.locked])).toEqual([[cereal.name, 80, true], [prot.name, 165.2, false]]);
  });
});
