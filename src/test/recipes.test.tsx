import { describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useNav } from '@/lib/nav';
import { mediaSite, type FocusIngredient, type Recommendation } from '@/lib/recipes';
import { RecipeDetail } from '@/features/recipes/RecipeDetail';
import { RecipesPage } from '@/features/recipes/RecipesPage';
import { banana, recipeDetail, recipeFit, recipeSummary, walnuts } from './fixtures';
import { setup } from './render';

const chickenBowl = recipeSummary('syn-chicken-bowl', 'Bowl sintético de pollo', { fit: recipeFit(78.4) });
const video = { id: 'syn', title: 'Técnica sintética', file: 'syn.mp4', poster: 'syn.jpg', author: 'Autora', license: 'CC BY 4.0', licenseUrl: null, sourceUrl: 'https://commons.wikimedia.org/wiki/File:Syn.webm' };
const omelette = recipeSummary('syn-omelette', 'Tortilla sintética', { minutes: 10, fit: recipeFit(20), kind: 'warm_plate', video });
const salmonBowl = recipeSummary('syn-salmon-bowl', 'Bowl sintético de salmón', { fit: recipeFit(null, [{ ingredient: 'Salmón', message: 'Contiene pescado (alergia)' }]) });

describe('recetas', () => {
  it('ordena por afinidad y oculta las no aptas hasta que se piden', async () => {
    setup(<RecipesPage />, (cmd) => (cmd === 'list_recipes' ? [salmonBowl, omelette, chickenBowl] : null));
    const user = userEvent.setup();
    const shelf = within(await screen.findByRole('region', { name: 'Para ti' })).getAllByRole('button', { name: /sintétic/ });
    expect(shelf[0]).toHaveAccessibleName(/pollo.*afinidad 78 %/);
    expect(screen.queryByRole('button', { name: /salmón/ })).not.toBeInTheDocument();
    expect(screen.getByText(/1 receta que no encaja /)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Mostrarlas' }));
    expect(screen.getByRole('button', { name: /salmón.*no apta/ })).toBeInTheDocument();
    expect(screen.getByText('No apta')).toBeInTheDocument();
  });

  it('busca sin tildes y filtra por tiempo y por vídeo', async () => {
    setup(<RecipesPage />, (cmd) => (cmd === 'list_recipes' ? [omelette, chickenBowl] : null));
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText('Buscar recetas'), 'bowl sintetico');
    expect(within(screen.getByRole('region', { name: 'Resultados' })).getAllByRole('button')).toHaveLength(1);
    expect(screen.getByText('Bowl sintético de pollo')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Con vídeo', pressed: false }));
    expect(screen.getByText(/Nada con esos filtros/)).toBeInTheDocument();
    await user.clear(screen.getByLabelText('Buscar recetas'));
    expect(within(screen.getByRole('region', { name: 'Resultados' })).getAllByRole('button')).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: /^Tortilla sintética/ }));
    expect(useNav.getState().recipe).toEqual({ id: 'syn-omelette' });
  });

  it('la ficha aplica una adaptación solo al pulsarla', async () => {
    const { calls } = setup(<RecipeDetail open={{ id: chickenBowl.id }} onClose={() => {}} />, (cmd, args) => (cmd === 'get_recipe' ? recipeDetail(args.substitutions as unknown[]) : null));
    const user = userEvent.setup();
    const sheet = await screen.findByRole('dialog', { name: 'Bowl sintético de pollo' });
    expect(within(sheet).getByRole('region', { name: 'Preparación' })).toHaveTextContent('Pica la verdura.');
    expect(within(sheet).getByRole('region', { name: 'Ingredientes' })).toHaveTextContent('Patata');
    expect(calls.filter((c) => c.cmd === 'get_recipe').every((c) => (c.args.substitutions as unknown[]).length === 0)).toBe(true);
    await user.click(within(sheet).getByText(/Adáptala con tus ingredientes/));
    await user.click(within(sheet).getByRole('button', { name: 'Aplicar' }));
    await waitFor(() => expect(within(sheet).getByRole('region', { name: 'Ingredientes' })).toHaveTextContent('Quinoa (sustituido)'));
    expect(calls.filter((c) => c.cmd === 'get_recipe').at(-1)?.args.substitutions).toEqual([{ position: 0, foodId: 'usda-fdc-sr-legacy:168917' }]);
  });

  it('la foto y el vídeo llevan su atribución con el sitio de origen', () => {
    expect(mediaSite('https://www.flickr.com/photos/x/1')).toBe('Flickr');
    expect(mediaSite('https://commons.wikimedia.org/wiki/File:X.jpg')).toBe('Wikimedia Commons');
  });
});

describe('con lo que tengo', () => {
  it('añade ingredientes y muestra recomendaciones', async () => {
    let focus: FocusIngredient[] = [];
    const rec: Recommendation = { recipe: { ...chickenBowl, focusUses: ['Plátano'] }, coverage: 0.42, score: 0.6, adaptations: [] };
    const { calls } = setup(<RecipesPage />, (cmd, args) => {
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
    await user.click(await screen.findByRole('tab', { name: 'Con lo que tengo' }));
    await user.click(await screen.findByRole('button', { name: new RegExp(banana.name) }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'set_focus_ingredients')).toBe(true));
    expect(await screen.findByText(/menos de 10 ingredientes/)).toBeInTheDocument();
    expect(await screen.findByText(/42 % con tus ingredientes/)).toBeInTheDocument();
    expect(screen.getByText('Usa: Plátano')).toBeInTheDocument();

  });
});
