import { beforeEach, describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { FoodSummary } from '@/lib/foodDb';
import type { MealDraft } from '@/lib/meals';
import type { PreferenceFoodView, PreferenceOverview, SubstitutionResult, Verdict } from '@/lib/preferences';
import { FoodLibrary } from '@/features/meal-builder/FoodLibrary';
import { SubstitutePanel } from '@/features/meal-builder/SubstitutePanel';
import { grams, useBuilder } from '@/features/meal-builder/store';
import { PreferencesPage } from '@/features/preferences/PreferencesPage';
import { setup } from './render';

const summary = (id: string, name: string): FoodSummary => ({
  id, name, kind: 'generic', preparationState: 'roasted', basis: 'per_100g', brand: null, category: null, foodGroup: 'Poultry Products',
  sourceId: 'usda-fdc-sr-legacy', sourceName: 'USDA SR Legacy', sourceType: 'official_analytical', verificationStatus: 'official',
  energyKcal: 165, protein: 31, carbohydrate: 0, fatTotal: 3.6, favorite: false, superseded: false,
});
const ok: Verdict = { allowed: true, allergyBlocked: false, blocks: [], warnings: [], level: 'neutral', levelSource: null, availability: null, inPantry: false, dataStatus: 'reviewed' };
const blockedEgg: Verdict = { ...ok, allowed: false, allergyBlocked: true, blocks: [{ kind: 'allergy', message: 'Contiene huevo (alergia)' }] };
const chicken: PreferenceFoodView = { ...summary('usda:chicken', 'Chicken, roasted'), verdict: ok };
const egg: PreferenceFoodView = { ...summary('usda:egg', 'Egg, whole, cooked'), verdict: blockedEgg };
const tuna: PreferenceFoodView = { ...summary('usda:tuna', 'Tuna, canned'), verdict: { ...ok, inPantry: true } };

const overview: PreferenceOverview = {
  rules: [], exclusions: [], pantry: [], prep: { maxComplexity: null, textures: [] }, learningEnabled: true, pendingSuggestions: 0,
  needsReview: true, today: '2026-12-10',
  restrictions: { allergies: { allergens: ['eggs'], foodIds: [] }, intolerances: [], pattern: { pattern: 'omnivore', customLabel: null } },
};

describe('biblioteca del constructor', () => {
  it('oculta los bloqueados por defecto y, al mostrarlos, no deja añadirlos', async () => {
    const added: string[] = [];
    const { calls } = setup(<FoodLibrary onAdd={(f) => added.push(f.id)} />, (cmd, args) => {
      if (cmd === 'search_preference_foods') {
        const q = args.query as { blocked: string; rank: boolean };
        return { items: q.blocked === 'hide' ? [chicken] : [chicken, egg], hasMore: false };
      }
      return [];
    });
    const user = userEvent.setup();
    expect(await screen.findByText('Chicken, roasted')).toBeInTheDocument();
    expect(screen.queryByText('Egg, whole, cooked')).toBeNull();
    const q = calls.find((c) => c.cmd === 'search_preference_foods')!.args.query as { rank: boolean; blocked: string };
    expect(q).toMatchObject({ rank: true, blocked: 'hide' });
    await user.click(screen.getByRole('button', { name: 'Filtros' }));
    await user.click(screen.getByRole('checkbox', { name: /Mostrar alimentos bloqueados/ }));
    expect(await screen.findByText('Egg, whole, cooked')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Egg, whole, cooked no permitido' })).toBeDisabled();
    expect(screen.getByText(/Contiene huevo/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Añadir Chicken, roasted' }));
    expect(added).toEqual([chicken.id]);
  });
});

describe('sustituciones', () => {
  beforeEach(() => useBuilder.getState().reset());

  it('muestra puntuación y consecuencias y aplica la cantidad elegida', async () => {
    useBuilder.getState().addFood(chicken, grams(150));
    const item = useBuilder.getState().items[0];
    const draft: MealDraft = { format: 'plate', servings: 1, marginPct: 5, targets: [], ingredients: [{ foodId: chicken.id, quantity: grams(150), locked: false }] };
    const result: SubstitutionResult = {
      original: chicken, originalAmount: 150,
      originalProfile: { energyKcal: 165, protein: 31, carbohydrate: 0, fat: 3.6, fiber: 0 },
      alternatives: [{
        food: tuna, verdict: tuna.verdict,
        score: { similarity: 0.62, preference: 0.5, group: 0, availability: 1, price: null, prepTime: null, total: 0.6 },
        profile: { energyKcal: 116, protein: 25.5, carbohydrate: 0, fat: 0.8, fiber: 0 },
        attributes: { pricePerKg: null, prepMinutes: null },
        sameAmount: {
          amount: 150, unit: 'g', macroPctBefore: { protein: 78, carbohydrate: 0, fat: 22 }, macroPctAfter: { protein: 93, carbohydrate: 0, fat: 7 },
          deltas: [{ metric: 'energy_kcal', before: 247.5, after: 174, diff: -73.5 }, { metric: 'protein_g', before: 46.5, after: 38.3, diff: -8.3 }],
        },
        equalEnergy: {
          amount: 213.4, unit: 'g', macroPctBefore: { protein: 78, carbohydrate: 0, fat: 22 }, macroPctAfter: { protein: 93, carbohydrate: 0, fat: 7 },
          deltas: [{ metric: 'energy_kcal', before: 247.5, after: 247.5, diff: 0 }],
        },
      }],
    };
    const { calls } = setup(<SubstitutePanel item={item} draft={draft} position={0} onClose={() => {}} />, (cmd) => (cmd === 'suggest_substitutions' ? result : null));
    const user = userEvent.setup();
    const panel = await screen.findByRole('region', { name: 'Alternativas a Chicken, roasted' });
    expect(await within(panel).findByText('Tuna, canned')).toBeInTheDocument();
    expect(within(panel).getByText(/similitud nutricional 62 %/)).toBeInTheDocument();
    expect(within(panel).getByText(/precio sin dato/)).toBeInTheDocument();
    expect(within(panel).getByText(/Energía −74 kcal/)).toBeInTheDocument();
    expect(within(panel).getByText(/En la despensa/)).toBeInTheDocument();
    // Nada cambia hasta elegir.
    expect(useBuilder.getState().items[0].food.id).toBe(chicken.id);
    await user.click(within(panel).getByRole('button', { name: /misma energía/ }));
    expect(useBuilder.getState().items[0]).toMatchObject({ food: { id: tuna.id }, quantity: { amount: 213.4, unit: 'g' } });
    await waitFor(() => expect(calls.find((c) => c.cmd === 'record_preference_event')?.args.event).toMatchObject({ kind: 'food_replaced', foodId: chicken.id, otherFoodId: tuna.id }));
  });
});

describe('gestor de preferencias', () => {
  it('edición masiva: el error de alergia del backend se muestra y avisa de la revisión pendiente', async () => {
    const { calls } = setup(<PreferencesPage />, (cmd) => {
      switch (cmd) {
        case 'get_preference_overview': return overview;
        case 'search_preference_foods': return { items: [chicken, egg], hasMore: false };
        case 'set_food_levels': throw { kind: 'validation', field: 'food.usda:egg', message: 'Egg, whole, cooked: Contiene huevo (alergia). No se puede marcar como preferido.' };
        default: return [];
      }
    });
    const user = userEvent.setup();
    expect(await screen.findByText(/registros importados sin revisar quedan bloqueados/)).toBeInTheDocument();
    await user.click(await screen.findByRole('checkbox', { name: 'Seleccionar Chicken, roasted' }));
    await user.click(screen.getByRole('checkbox', { name: 'Seleccionar Egg, whole, cooked' }));
    await user.click(screen.getByRole('button', { name: /Favorito/ }));
    expect(await screen.findByText(/No se puede marcar como preferido/)).toBeInTheDocument();
    expect(calls.find((c) => c.cmd === 'set_food_levels')?.args).toEqual({ foodIds: [chicken.id, egg.id], level: 'love' });
  });

  it('una exclusión temporal exige fecha de fin', async () => {
    const { calls } = setup(<PreferencesPage />, (cmd) => {
      if (cmd === 'get_preference_overview') return overview;
      if (cmd === 'add_exclusions') return [];
      return [];
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole('tab', { name: /Exclusiones/ }));
    const form = screen.getByLabelText('Nueva exclusión');
    await user.selectOptions(within(form).getByLabelText('Tipo'), 'temporary');
    await user.selectOptions(within(form).getByLabelText('Se aplica a'), 'origin');
    await user.selectOptions(within(form).getByLabelText('Valor'), 'meat');
    const add = within(form).getByRole('button', { name: 'Añadir' });
    expect(add).toBeDisabled();
    await user.type(within(form).getByLabelText('Hasta'), '2026-12-20');
    await user.click(add);
    await waitFor(() => expect(calls.find((c) => c.cmd === 'add_exclusions')?.args.rules).toEqual([
      { kind: 'temporary', scope: 'origin', value: 'meat', note: null, endsOn: '2026-12-20' },
    ]));
  });
});
