// Preferencias alimentarias (Fase 5): tipos espejo de `domain::preferences` / `db::preferences_repo`
// y cliente IPC. La regla de alimentos permitidos y las sustituciones se calculan en Rust.
import { invoke } from '@tauri-apps/api/core';
import type { QuantityUnit } from './engine';
import type { FoodSummary, SearchQuery } from './foodDb';
import type { MealDraft, TargetMetric } from './meals';
import type { Allergen, BlockKind, FoodStatus, Origin, PreferenceLevel, Restrictions } from './types';

export type SoftLevel = Exclude<PreferenceLevel, 'exclude'>;
export type PrepStyle = 'raw' | 'cooked' | 'grilled' | 'baked' | 'steamed' | 'boiled' | 'roasted' | 'cold' | 'warm';
export type RuleScope = 'food_preparation' | 'category' | 'food_group' | 'brand' | 'preparation';
export type ExclusionKind = 'medical' | 'religious_ethical' | 'personal' | 'temporary';
export type ExclusionScope = 'food' | 'category' | 'food_group' | 'brand' | 'preparation' | 'allergen' | 'origin';
export type Availability = 'always' | 'usually' | 'buy_when_needed' | 'unavailable';
export type DataStatus = 'catalog' | 'reviewed' | 'unverified';
export type Complexity = 'simple' | 'moderate' | 'elaborate';
export type Texture = 'crunchy' | 'crispy' | 'creamy' | 'soft' | 'smooth' | 'chewy' | 'juicy' | 'tender';
export type BlockedFilter = 'show' | 'hide' | 'only';
export type ListFilter = 'favorites' | 'preferred' | 'disliked' | 'excluded_foods' | 'pantry' | 'unavailable' | 'always' | 'reviewed';

export interface PreferenceRule { scope: RuleScope; value: string; qualifier?: string | null; level: SoftLevel }
export interface ExclusionRule { id?: number | null; kind: ExclusionKind; scope: ExclusionScope; value: string; note?: string | null; endsOn?: string | null }
export interface LevelSource { scope: string; value: string; qualifier?: string | null }
export interface Verdict extends FoodStatus {
  level: SoftLevel;
  levelSource: LevelSource | null;
  availability: Availability | null;
  inPantry: boolean;
  dataStatus: DataStatus;
}
export interface PreferenceFoodView extends FoodSummary { verdict: Verdict }
export interface PreferencePage { items: PreferenceFoodView[]; hasMore: boolean }
export interface PreferenceSearch extends SearchQuery { blocked?: BlockedFilter; rank?: boolean; list?: ListFilter | null }
export interface PantryItem { foodId: string; quantityG?: number | null; note?: string | null }
export interface PrepSettings { maxComplexity: Complexity | null; textures: Texture[] }
export interface PreferenceOverview {
  rules: PreferenceRule[];
  exclusions: ExclusionRule[];
  restrictions: Restrictions;
  pantry: PantryItem[];
  prep: PrepSettings;
  learningEnabled: boolean;
  pendingSuggestions: number;
  needsReview: boolean;
  today: string;
}
export interface ReviewHint { origin: Origin | null; allergens: Allergen[]; reasons: string[] }
export interface UserAttributes { pricePerKg: number | null; prepMinutes: number | null }
export interface SuggestionView {
  id: number;
  food: FoodSummary;
  currentLevel: SoftLevel;
  proposedLevel: SoftLevel;
  reason: string;
  evidence: number;
  createdAt: string;
}
export interface NutrientProfile { energyKcal: number; protein: number; carbohydrate: number; fat: number; fiber: number | null }
export interface ScoreBreakdown { similarity: number; preference: number; group: number; availability: number; price: number | null; prepTime: number | null; total: number }
export interface MetricDelta { metric: TargetMetric; before: number | null; after: number | null; diff: number | null }
export interface MacroPct { protein: number | null; carbohydrate: number | null; fat: number | null }
export interface Consequence { amount: number; unit: QuantityUnit; deltas: MetricDelta[]; macroPctBefore: MacroPct; macroPctAfter: MacroPct }
export interface SubstitutionView {
  food: FoodSummary;
  verdict: Verdict;
  score: ScoreBreakdown;
  profile: NutrientProfile;
  attributes: UserAttributes;
  sameAmount: Consequence;
  equalEnergy: Consequence | null;
}
export interface SubstitutionResult { original: FoodSummary; originalProfile: NutrientProfile | null; originalAmount: number; alternatives: SubstitutionView[] }
export type EventKind = 'food_removed' | 'food_replaced';

export const prefApi = {
  overview: () => invoke<PreferenceOverview>('get_preference_overview'),
  search: (query: PreferenceSearch) => invoke<PreferencePage>('search_preference_foods', { query }),
  verdicts: (foodIds: string[]) => invoke<PreferenceFoodView[]>('get_food_verdicts', { foodIds }),
  setLevels: (foodIds: string[], level: PreferenceLevel) => invoke<void>('set_food_levels', { foodIds, level }),
  setRule: (rule: PreferenceRule) => invoke<PreferenceRule[]>('set_preference_rule', { rule }),
  deleteRule: (scope: RuleScope, value: string, qualifier: string | null) =>
    invoke<PreferenceRule[]>('delete_preference_rule', { scope, value, qualifier }),
  addExclusions: (rules: ExclusionRule[]) => invoke<ExclusionRule[]>('add_exclusions', { rules }),
  removeExclusion: (id: number) => invoke<ExclusionRule[]>('remove_exclusion', { id }),
  reviewHint: (foodId: string) => invoke<ReviewHint>('get_review_hint', { foodId }),
  review: (foodIds: string[], origin: Origin, allergens: Allergen[]) =>
    invoke<void>('review_food_restrictions', { review: { foodIds, origin, allergens } }),
  clearReview: (foodId: string) => invoke<void>('clear_food_review', { foodId }),
  setAvailability: (foodIds: string[], status: Availability | null) => invoke<void>('set_food_availability', { foodIds, status }),
  upsertPantry: (items: PantryItem[]) => invoke<void>('upsert_pantry_items', { items }),
  removePantry: (foodIds: string[]) => invoke<void>('remove_pantry_items', { foodIds }),
  attributes: (foodId: string) => invoke<UserAttributes>('get_food_attributes', { foodId }),
  setAttributes: (foodId: string, attributes: UserAttributes) => invoke<UserAttributes>('set_food_attributes', { foodId, attributes }),
  savePrep: (settings: PrepSettings) => invoke<PrepSettings>('save_prep_settings', { settings }),
  setLearning: (enabled: boolean) => invoke<boolean>('set_learning_enabled', { enabled }),
  clearLearning: () => invoke<void>('clear_learning_history'),
  recordEvent: (kind: EventKind, foodId: string, otherFoodId?: string) =>
    invoke<void>('record_preference_event', { event: { kind, foodId, otherFoodId: otherFoodId ?? null } }),
  suggestions: () => invoke<SuggestionView[]>('list_preference_suggestions'),
  decide: (id: number, accept: boolean) => invoke<void>('decide_preference_suggestion', { id, accept }),
  dislikeMeal: (id: number) => invoke<void>('mark_meal_disliked', { id }),
  substitutions: (draft: MealDraft, position: number, limit?: number) =>
    invoke<SubstitutionResult>('suggest_substitutions', { draft, position, limit: limit ?? null }),
};

export const pk = {
  all: ['prefs'] as const,
  overview: ['prefs', 'overview'] as const,
  search: (q: unknown) => ['prefs', 'search', q] as const,
  verdicts: (ids: string[]) => ['prefs', 'verdicts', ids] as const,
  suggestions: ['prefs', 'suggestions'] as const,
  hint: (id: string) => ['prefs', 'hint', id] as const,
  attributes: (id: string) => ['prefs', 'attributes', id] as const,
  subs: (q: unknown) => ['prefs', 'subs', q] as const,
};

export const LEVELS: SoftLevel[] = ['love', 'like', 'neutral', 'dislike'];

export const PREP_STYLES: Record<PrepStyle, string> = {
  raw: 'Crudo', cooked: 'Cocinado', grilled: 'A la plancha', baked: 'Horneado', steamed: 'Al vapor',
  boiled: 'Hervido', roasted: 'Asado', cold: 'Frío', warm: 'Templado',
};
/** Estilos que coinciden con el estado de preparación de un registro (los demás no tienen dato). */
export const STYLES_WITH_DATA: PrepStyle[] = ['raw', 'cooked', 'grilled', 'boiled', 'roasted'];

export const EXCLUSION_KINDS: Record<ExclusionKind, { label: string; hint: string }> = {
  medical: { label: 'Restricción médica', hint: 'Indicada por ti (p. ej., por tu médico). FOOD OS no diagnostica.' },
  religious_ethical: { label: 'Religiosa o ética', hint: 'Por creencias o valores.' },
  personal: { label: 'Exclusión personal', hint: 'No lo quieres en tus platos.' },
  temporary: { label: 'Temporal', hint: 'Hasta una fecha; después deja de aplicar sin borrarse.' },
};

export const EXCLUSION_SCOPES: Record<ExclusionScope, string> = {
  food: 'Alimento', category: 'Categoría', food_group: 'Grupo de la fuente', brand: 'Marca',
  preparation: 'Estilo de preparación', allergen: 'Alérgeno', origin: 'Origen',
};

export const RULE_SCOPES: Record<RuleScope, string> = {
  food_preparation: 'Alimento + preparación', category: 'Categoría', food_group: 'Grupo de la fuente', brand: 'Marca', preparation: 'Estilo de preparación',
};

export const ORIGINS: Record<Origin, string> = {
  plant: 'Vegetal', dairy: 'Lácteo', egg: 'Huevo', fish_seafood: 'Pescado o marisco', meat: 'Carne', other_animal: 'Otro origen animal',
};

export const AVAILABILITY: Record<Availability, { label: string; short: string }> = {
  always: { label: 'Siempre en casa', short: 'En casa' },
  usually: { label: 'Normalmente disponible', short: 'Normalmente' },
  buy_when_needed: { label: 'Comprar cuando haga falta', short: 'Comprar' },
  unavailable: { label: 'Temporalmente no disponible', short: 'No disponible' },
};

export const COMPLEXITY: Record<Complexity, string> = { simple: 'Simple', moderate: 'Moderada', elaborate: 'Elaborada' };

export const TEXTURES: Record<Texture, string> = {
  crunchy: 'Crujiente', crispy: 'Tostado', creamy: 'Cremoso', soft: 'Blando', smooth: 'Suave', chewy: 'Masticable', juicy: 'Jugoso', tender: 'Tierno',
};

export const BLOCK_KINDS: Record<BlockKind, string> = {
  allergy: 'Alergia', unverified_data: 'Sin revisar', intolerance: 'Intolerancia', medical: 'Médica', pattern: 'Patrón',
  religious_ethical: 'Religiosa/ética', exclusion: 'Personal', temporary: 'Temporal',
};

export const METRIC_LABELS: Record<string, { label: string; unit: string }> = {
  energy_kcal: { label: 'Energía', unit: 'kcal' },
  protein_g: { label: 'Proteína', unit: 'g' },
  carbohydrate_g: { label: 'HC', unit: 'g' },
  fat_g: { label: 'Grasa', unit: 'g' },
  fiber_g: { label: 'Fibra', unit: 'g' },
};
