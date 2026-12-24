// Constructor de platos y comidas guardadas (Fase 4): tipos espejo de `domain::builder` /
// `db::meals_repo` y cliente IPC. El frontend no calcula nutrición: la pide al motor.
import { invoke } from '@tauri-apps/api/core';
import type { CulinaryRole, MealResult, QuantityInput, RoleShare } from './engine';
import type { FoodSummary } from './foodDb';

export type PlateFormat = 'salad' | 'bowl' | 'plate' | 'warm_bowl' | 'cold_plate' | 'wrap' | 'sandwich' | 'smoothie' | 'custom';
export type TargetMetric = 'energy_kcal' | 'protein_g' | 'carbohydrate_g' | 'fat_g' | 'fiber_g' | 'vegetables_g' | 'fruit_g';
export type TargetPriority = 'mandatory' | 'preference';
export type DeviationStatus = 'below' | 'within' | 'above' | 'no_data';

export interface BuilderIngredient {
  foodId: string;
  quantity: QuantityInput;
  role?: CulinaryRole | null;
  allocation?: RoleShare[];
  locked: boolean;
}
export interface MealTarget { metric: TargetMetric; value: number; priority: TargetPriority }
export interface MealDraft {
  format: PlateFormat;
  servings: number;
  ingredients: BuilderIngredient[];
  targets: MealTarget[];
  marginPct: number;
}
export interface TargetDeviation {
  metric: TargetMetric;
  priority: TargetPriority;
  unit: string;
  target: number;
  actual: number | null;
  partial: boolean;
  diff: number | null;
  diffKcal: number | null;
  diffPct: number | null;
  status: DeviationStatus;
}
export interface TargetEvaluation {
  marginPct: number;
  deviations: TargetDeviation[];
  mandatoryTotal: number;
  mandatoryWithin: number;
  notes: string[];
}
export interface MealEvaluation { result: MealResult; targets: TargetEvaluation; adjustable: number[] }

export interface GroupSnapshotRow { role: CulinaryRole | 'unclassified'; grams: number; pct: number | null }
export interface VersionSummary { id: number; versionNo: number; createdAt: string; energyKcalPerServing: number | null }
export interface MealDetail {
  id: number;
  name: string;
  notes: string | null;
  instructions: string | null;
  duplicatedFromMealId: number | null;
  createdAt: string;
  updatedAt: string;
  favorite: boolean;
  tags: string[];
  image: string | null;
  recipeId: string | null;
  version: { id: number; versionNo: number; createdAt: string; draft: MealDraft; snapshot: MealEvaluation; groups: GroupSnapshotRow[] };
  versions: VersionSummary[];
}
export interface MealSummary {
  id: number;
  name: string;
  format: PlateFormat;
  servings: number;
  versionNo: number;
  ingredientCount: number;
  energyKcalPerServing: number | null;
  proteinGPerServing: number | null;
  favorite: boolean;
  tags: string[];
  hasImage: boolean;
  recipeId: string | null;
  updatedAt: string;
}
export interface MealQuery { text?: string | null; tag?: string | null; favoritesOnly?: boolean }
export interface SaveMealInput {
  mealId?: number | null;
  name: string;
  draft: MealDraft;
  notes?: string | null;
  instructions?: string | null;
  tags: string[];
}

export const mealApi = {
  evaluate: (draft: MealDraft) => invoke<MealEvaluation>('evaluate_meal', { draft }),
  save: (input: SaveMealInput) => invoke<MealDetail>('save_meal', { input }),
  list: (query: MealQuery = {}) => invoke<MealSummary[]>('list_meals', { query }),
  tags: () => invoke<string[]>('list_meal_tags'),
  get: (id: number, version: number | null = null) => invoke<MealDetail>('get_meal', { id, version }),
  duplicate: (id: number) => invoke<MealDetail>('duplicate_meal', { id }),
  rename: (id: number, name: string) => invoke<MealDetail>('rename_meal', { id, name }),
  updateDetails: (id: number, notes: string | null, instructions: string | null) =>
    invoke<MealDetail>('update_meal_details', { id, notes, instructions }),
  setFavorite: (id: number, favorite: boolean) => invoke<boolean>('set_meal_favorite', { id, favorite }),
  setTags: (id: number, tags: string[]) => invoke<string[]>('set_meal_tags', { id, tags }),
  setImage: (id: number, image: string | null) => invoke<boolean>('set_meal_image', { id, image }),
  recentFoods: (limit = 30) => invoke<FoodSummary[]>('list_recent_foods', { limit }),
};

export const mk = {
  all: ['meals'] as const,
  list: (q: MealQuery) => ['meals', 'list', q] as const,
  tags: ['meals', 'tags'] as const,
  meal: (id: number, v: number | null) => ['meals', 'meal', id, v] as const,
  recent: ['meals', 'recent'] as const,
  evaluate: (d: MealDraft) => ['meals', 'evaluate', d] as const,
};

export const PLATE_FORMATS: Record<PlateFormat, string> = {
  bowl: 'Bowl',
  warm_bowl: 'Bowl caliente',
  plate: 'Plato',
  cold_plate: 'Plato frío',
  salad: 'Ensalada',
  wrap: 'Wrap',
  sandwich: 'Sándwich',
  smoothie: 'Batido',
  custom: 'Libre',
};

export const ROLES: Record<CulinaryRole | 'unclassified', string> = {
  carbohydrate: 'Base de hidratos',
  protein: 'Proteico',
  vegetable: 'Verdura',
  fruit: 'Fruta',
  added_fat: 'Grasa añadida',
  legume_mixed: 'Legumbres y mixtos',
  condiment: 'Condimento',
  other: 'Otros',
  unclassified: 'Sin clasificar',
};

export const ROLE_ORDER: CulinaryRole[] = ['carbohydrate', 'protein', 'vegetable', 'legume_mixed', 'fruit', 'added_fat', 'condiment', 'other'];

export const METRICS: Record<TargetMetric, { label: string; unit: string }> = {
  energy_kcal: { label: 'Energía', unit: 'kcal' },
  protein_g: { label: 'Proteína', unit: 'g' },
  carbohydrate_g: { label: 'Hidratos', unit: 'g' },
  fat_g: { label: 'Grasa', unit: 'g' },
  fiber_g: { label: 'Fibra', unit: 'g' },
  vegetables_g: { label: 'Verdura', unit: 'g' },
  fruit_g: { label: 'Fruta', unit: 'g' },
};

export const DEVIATION: Record<DeviationStatus, string> = {
  below: 'Por debajo',
  within: 'Dentro del margen',
  above: 'Por encima',
  no_data: 'Sin dato',
};
