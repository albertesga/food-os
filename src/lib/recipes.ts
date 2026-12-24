// Biblioteca de recetas: tipos espejo de `db::recipes_repo` y cliente IPC.
// El frontend no calcula nutrición ni afinidad: las pide al backend.
import { invoke } from '@tauri-apps/api/core';
import type { CulinaryRole } from './engine';
import type { MealDetail, MealDraft, MealEvaluation, PlateFormat } from './meals';
import type { Allergen, Origin, PreferenceLevel } from './types';

export type RecipeKind = 'bowl' | 'salad' | 'warm_plate' | 'spoon' | 'wrap' | 'breakfast' | 'snack';
export type Difficulty = 'easy' | 'medium';
/** Marca del usuario sobre una receta; `null` = sin marcar. */
export type RecipePreference = 'favorite' | 'dislike';

export const RECIPE_KINDS: Record<RecipeKind, string> = {
  bowl: 'Bowls',
  salad: 'Ensaladas',
  warm_plate: 'Platos calientes',
  spoon: 'Cuchara y sopas',
  wrap: 'Wraps y bocadillos',
  breakfast: 'Desayunos',
  snack: 'Meriendas',
};

export interface FitIssue { ingredient: string; message: string }
export interface RecipeFit {
  suitable: boolean;
  affinityPct: number | null;
  blocks: FitIssue[];
  needsReview: FitIssue[];
  warnings: FitIssue[];
  raises: string[];
  lowers: string[];
}
export interface NutritionSummary {
  energyKcal: number | null;
  proteinG: number | null;
  carbohydrateG: number | null;
  fatG: number | null;
  fiberG: number | null;
}
export interface RecipePhoto {
  file: string;
  title: string;
  author: string;
  license: string;
  licenseUrl: string | null;
  sourceUrl: string;
}
/** Vídeo local de una técnica (ADR 0005), servido desde `public/recipe-videos/`. */
export interface RecipeVideo {
  id: string;
  title: string;
  file: string;
  poster: string;
  author: string;
  license: string;
  licenseUrl: string | null;
  sourceUrl: string;
}
export interface PlateBit { name: string; role: CulinaryRole; grams: number }
export interface RecipeSummary {
  id: string;
  name: string;
  kind: RecipeKind;
  format: PlateFormat;
  minutes: number;
  difficulty: Difficulty;
  tags: string[];
  ingredientNames: string[];
  plate: PlateBit[];
  fit: RecipeFit;
  perServing: NutritionSummary | null;
  missingSources: string[];
  photo: RecipePhoto | null;
  video: RecipeVideo | null;
  focusUses: string[];
  preference: RecipePreference | null;
}
export interface Recipe {
  id: string;
  name: string;
  kind: RecipeKind;
  format: PlateFormat;
  servings: number;
  minutes: number;
  difficulty: Difficulty;
  tags: string[];
  ingredients: { key: string; grams: number }[];
  steps: string[];
}
export interface RecipeIngredientView {
  position: number;
  key: string;
  name: string;
  grams: number;
  role: CulinaryRole;
  sourceId: string;
  fdcId: string;
  conceptId: string | null;
  foodId: string | null;
  sourceDescription: string | null;
  level: PreferenceLevel;
  allowed: boolean;
  substituted: boolean;
}
export interface RecipeAdaptation {
  position: number;
  fromName: string;
  toConceptId: string;
  toName: string;
  grams: number;
  toFoodId: string | null;
}
export interface RecipeDetail {
  recipe: Recipe;
  catalogVersion: string;
  ingredients: RecipeIngredientView[];
  fit: RecipeFit;
  evaluation: MealEvaluation | null;
  missingSources: string[];
  photo: RecipePhoto | null;
  video: RecipeVideo | null;
  adaptations: RecipeAdaptation[];
  focusUses: string[];
  preference: RecipePreference | null;
}
export interface Recommendation {
  recipe: RecipeSummary;
  coverage: number;
  score: number;
  adaptations: RecipeAdaptation[];
}
export interface FocusIngredient {
  conceptId: string;
  name: string;
  emoji: string | null;
  role: CulinaryRole | null;
  allowed: boolean;
}
export interface Substitution { position: number; foodId: string }
export interface SaveRecipeInput { recipeId: string; substitutions: Substitution[]; name?: string | null }

/** Semana de recetas: tipos espejo de `db::recipe_week_repo`. */
export interface RecipeWeekResult { weekStart: string; created: number; replaced: number; emptySlots: { date: string; slotPosition: number }[] }
export interface RecipeOption { recipe: RecipeSummary; servings: number; energyKcal: number | null }
export interface PlanRecipeInput { date: string; slotPosition: number; recipeId: string; servings?: number | null; replaceEntryId?: number | null }
export interface RecipeReviewItem {
  foodId: string;
  name: string;
  emoji: string | null;
  origin: Origin | null;
  allergens: Allergen[];
  /** `false`: depende de la marca o la app no tiene datos propios; el usuario debe comprobarlo. */
  fromCatalog: boolean;
  recipeCount: number;
}

export const MAX_FOCUS = 20;
export const MIN_FOCUS_HINT = 10;

export const recipeApi = {
  list: () => invoke<RecipeSummary[]>('list_recipes'),
  get: (id: string, substitutions: Substitution[]) => invoke<RecipeDetail>('get_recipe', { id, substitutions }),
  builderDraft: (id: string, substitutions: Substitution[]) => invoke<MealDraft>('recipe_builder_draft', { id, substitutions }),
  saveAsMeal: (input: SaveRecipeInput) => invoke<MealDetail>('save_recipe_as_meal', { input }),
  setPreference: (id: string, preference: RecipePreference | null) => invoke<void>('set_recipe_preference', { id, preference }),
  listFocus: () => invoke<FocusIngredient[]>('list_focus_ingredients'),
  setFocus: (conceptIds: string[]) => invoke<FocusIngredient[]>('set_focus_ingredients', { conceptIds }),
  planWeek: (date: string, replace: boolean, seed: number) =>
    invoke<RecipeWeekResult>('plan_recipe_week', { date, replace, seed }),
  options: (slotPosition: number) => invoke<RecipeOption[]>('list_recipe_options', { slotPosition }),
  plan: (input: PlanRecipeInput) => invoke<number>('plan_recipe', { input }),
  reviews: () => invoke<RecipeReviewItem[]>('list_recipe_reviews'),
  recommend: () => invoke<Recommendation[]>('recommend_recipes'),
};

export const rk = {
  all: ['recipes'] as const,
  list: ['recipes', 'list'] as const,
  detail: (id: string, subs: Substitution[]) => ['recipes', 'detail', id, subs] as const,
  focus: ['recipes', 'focus'] as const,
  recommend: ['recipes', 'recommend'] as const,
  options: (slot: number) => ['recipes', 'options', slot] as const,
  reviews: ['recipes', 'reviews'] as const,
};

/** Afinidad para mostrar (redondeo solo en presentación). */
export function affinityLabel(f: RecipeFit): string {
  if (f.blocks.length > 0) return 'No apta';
  return f.affinityPct == null ? '—' : `${Math.round(f.affinityPct)} %`;
}

/** Sitio de origen de una foto o un vídeo, para la atribución. */
export const mediaSite = (url: string) => (url.startsWith('https://www.flickr.com/') ? 'Flickr' : 'Wikimedia Commons');
