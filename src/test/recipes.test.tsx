import { describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { FocusIngredient, RecipeDetail, RecipeFit, RecipeSummary, Recommendation } from '@/lib/recipes';
import { RecipesPage } from '@/features/recipes/RecipesPage';
import { walnuts, banana } from './fixtures';
import { setup } from './render';

// Datos SINTÉTICOS: el backend (motor, afinidad, asesor) está simulado; la UI solo muestra lo que llega.
const fit = (pct: number | null, blocks: RecipeFit['blocks'] = []): RecipeFit => ({
  suitable: blocks.length === 0, affinityPct: pct, blocks, needsReview: [], warnings: [], raises: pct && pct > 50 ? ['Pechuga de pollo asada'] : [], lowers: [],
});
const summary = (id: string, name: string, f: RecipeFit, extra: Partial<RecipeSummary> = {}): RecipeSummary => ({
  id, name, kind: 'bowl', format: 'warm_bowl', minutes: 25, difficulty: 'easy', tags: ['test'], ingredientNames: ['Sintético A', 'Sintético B'],
  roles: [{ role: 'carbohydrate', grams: 150 }, { role: 'protein', grams: 120 }], fit: f,
  perServing: { energyKcal: 512.4, proteinG: 40.2, carbohydrateG: 50, fatG: 12, fiberG: 6 }, missingSources: [], photo: null, focusUses: [], ...extra,
});
const chickenBowl = summary('syn-chicken-bowl', 'Bowl sintético de pollo', fit(78.4));
const salmonBowl = summary('syn-salmon-bowl', 'Bowl sintético de salmón', fit(null, [{ ingredient: 'Salmón', message: 'Contiene pescado (alergia)' }]));

const detail = (subs: unknown[]): RecipeDetail => ({
  recipe: { id: chickenBowl.id, name: chickenBowl.name, kind: 'bowl', format: 'warm_bowl', servings: 1, minutes: 25, difficulty: 'easy', tags: ['test'], ingredients: [{ key: 'a', grams: 150 }, { key: 'b', grams: 120 }], steps: ['Paso uno sintético.', 'Paso dos sintético.'] },
  catalogVersion: 'test',
  ingredients: [
    { position: 0, key: 'a', name: subs.length ? 'Quinoa' : 'Patata', grams: 150, role: 'carbohydrate', sourceId: 'usda-fdc-sr-legacy', fdcId: '1', conceptId: null, foodId: 'f1', sourceDescription: null, level: 'neutral', allowed: true, substituted: subs.length > 0 },
    { position: 1, key: 'b', name: 'Pechuga de pollo asada', grams: 120, role: 'protein', sourceId: 'usda-fdc-sr-legacy', fdcId: '2', conceptId: 'chicken-breast', foodId: 'f2', sourceDescription: null, level: 'love', allowed: true, substituted: false },
  ],
  fit: chickenBowl.fit, evaluation: null, missingSources: [], photo: null,
  adaptations: [{ position: 0, fromName: 'Patata', toConceptId: 'quinoa', toName: 'Quinoa', grams: 150, toFoodId: 'usda-fdc-sr-legacy:168917' }],
  focusUses: ['Pechuga de pollo'],
});

describe('biblioteca de recetas', () => {
  it('muestra afinidad, marca las no aptas y las oculta con «Solo aptas»', async () => {
    setup(<RecipesPage onOpenBuilder={() => {}} onOpenPlanner={() => {}} />, (cmd) => (cmd === 'list_recipes' ? [salmonBowl, chickenBowl] : null));
    const user = userEvent.setup();
    expect(await screen.findByText('Bowl sintético de pollo')).toBeInTheDocument();
    expect(screen.getByText('Afinidad 78 %')).toBeInTheDocument();
    expect(screen.getByText('No apta')).toBeInTheDocument();
    // Orden por afinidad: la apta primero.
    const cards = screen.getAllByRole('button', { name: /Bowl sintético/ });
    expect(cards[0]).toHaveAccessibleName(/pollo/);
    await user.click(screen.getByLabelText('Solo aptas'));
    expect(screen.queryByText('Bowl sintético de salmón')).not.toBeInTheDocument();
    // Ilustración (sin foto) rotulada como tal.
    expect(screen.getAllByText('Ilustración').length).toBeGreaterThan(0);
  });

  it('aplica una adaptación solo al pulsarla', async () => {
    const { calls } = setup(<RecipesPage onOpenBuilder={() => {}} onOpenPlanner={() => {}} />, (cmd, args) => {
      if (cmd === 'list_recipes') return [chickenBowl];
      if (cmd === 'get_recipe') return detail(args.substitutions as unknown[]);
      if (cmd === 'save_recipe_as_meal') return { id: 9 };
      return null;
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole('button', { name: /Bowl sintético de pollo/ }));
    const panel = await screen.findByRole('complementary', { name: 'Receta seleccionada' });
    expect(await within(panel).findByText('Paso uno sintético.')).toBeInTheDocument();
    expect(within(panel).getByRole('region', { name: 'Ingredientes' })).toHaveTextContent('Patata');
    expect(calls.filter((c) => c.cmd === 'get_recipe').every((c) => (c.args.substitutions as unknown[]).length === 0)).toBe(true);
    await user.click(within(panel).getByRole('button', { name: 'Aplicar' }));
    await waitFor(() => expect(within(panel).getByRole('region', { name: 'Ingredientes' })).toHaveTextContent('Quinoa (sustituido)'));
    expect(calls.at(-1)?.args.substitutions).toEqual([{ position: 0, foodId: 'usda-fdc-sr-legacy:168917' }]);
  });
});

describe('qué preparo', () => {
  it('añade ingredientes preferidos y muestra recomendaciones', async () => {
    let focus: FocusIngredient[] = [];
    const rec: Recommendation = { recipe: { ...chickenBowl, focusUses: ['Plátano'] }, coverage: 0.42, score: 0.6, adaptations: [] };
    const { calls } = setup(<RecipesPage onOpenBuilder={() => {}} onOpenPlanner={() => {}} />, (cmd, args) => {
      if (cmd === 'list_recipes') return [chickenBowl];
      if (cmd === 'list_focus_ingredients') return focus;
      if (cmd === 'list_foods') return [walnuts, banana];
      if (cmd === 'set_focus_ingredients') {
        focus = (args.conceptIds as string[]).map((id) => ({ conceptId: id, name: id === walnuts.id ? walnuts.name : banana.name, emoji: null, role: 'added_fat', allowed: true }));
        return focus;
      }
      if (cmd === 'recommend_recipes') return [rec];
      return null;
    });
    const user = userEvent.setup();
    await user.click(await screen.findByRole('tab', { name: 'Qué preparo' }));
    await user.click(await screen.findByRole('button', { name: new RegExp(banana.name) }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'set_focus_ingredients')).toBe(true));
    expect(await screen.findByText(/menos de 10 ingredientes/)).toBeInTheDocument();
    expect(await screen.findByText(/42 % de la receta con tus ingredientes/)).toBeInTheDocument();
    expect(screen.getByText('Usa: Plátano')).toBeInTheDocument();
  });
});
