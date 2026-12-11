// Base de alimentos (Fase 2): tipos espejo de los structs Rust, cliente IPC y etiquetas.
// El frontend no calcula valores nutricionales: solo muestra y redondea para presentar.
import { invoke } from '@tauri-apps/api/core';

export type FoodKind = 'concept' | 'generic' | 'branded' | 'custom';
export type PreparationState =
  | 'unspecified' | 'raw' | 'cooked' | 'boiled' | 'grilled' | 'roasted' | 'fried' | 'drained' | 'frozen' | 'dried' | 'as_sold';
export type Basis = 'per_100g' | 'per_100ml';
export type ValueStatus = 'reported' | 'calculated' | 'label' | 'trace' | 'below_detection' | 'not_available';
export type SourceType =
  | 'catalog' | 'official_generic_local' | 'official_analytical' | 'official_compiled' | 'manufacturer_label' | 'crowdsourced' | 'user_entered';
export type VerificationStatus = 'not_applicable' | 'official' | 'unverified' | 'user_entered' | 'user_verified';
export type ImportFormat = 'canonical_csv' | 'canonical_json' | 'usda_fdc_json' | 'off_csv' | 'off_jsonl' | 'off_product_json' | 'label_csv';
export type ConflictPolicy = 'skip' | 'new_version';

export interface NutritionFilter {
  highProtein?: boolean;
  highFiber?: boolean;
  lowSaturatedFat?: boolean;
  lowSugars?: boolean;
  energyMinKcal?: number | null;
  energyMaxKcal?: number | null;
  carbohydrateMinG?: number | null;
}

export interface SearchQuery {
  text?: string;
  kinds?: FoodKind[];
  category?: string | null;
  foodGroupId?: string | null;
  preparationState?: PreparationState | null;
  sourceId?: string | null;
  brand?: string | null;
  favoritesOnly?: boolean;
  includeSuperseded?: boolean;
  nutrition?: NutritionFilter;
  limit?: number;
  offset?: number;
}

export interface FoodSummary {
  id: string;
  name: string;
  kind: FoodKind;
  preparationState: PreparationState;
  basis: Basis;
  brand: string | null;
  category: string | null;
  foodGroup: string | null;
  sourceId: string;
  sourceName: string;
  sourceType: SourceType;
  verificationStatus: VerificationStatus;
  energyKcal: number | null;
  protein: number | null;
  carbohydrate: number | null;
  fatTotal: number | null;
  favorite: boolean;
  superseded: boolean;
  /** Alimento del catálogo vinculado (nombre en español). */
  conceptName?: string | null;
  /** Nombre original de la fuente cuando `name` es una traducción. */
  nameOriginal?: string | null;
}

export interface SearchPage { items: FoodSummary[]; hasMore: boolean }

export interface FoodSource {
  id: string;
  name: string;
  sourceType: SourceType;
  license: string;
  licenseUrl: string | null;
  attribution: string;
  redistribution: string;
  homepage: string | null;
  priority: number;
  foodCount: number;
}

export interface NutrientRow {
  code: string;
  name: string;
  unit: string;
  group: 'energy' | 'macro' | 'carbohydrate' | 'fat' | 'mineral' | 'vitamin' | 'other';
  value: number | null;
  status: ValueStatus | null;
  derivation: string | null;
}

export interface Portion { label: string; amount: number | null; unit: string | null; gramWeight: number }
export interface FoodRef { id: string; name: string }

export interface FoodDetail extends FoodSummary {
  scientificName: string | null;
  sourceFoodId: string | null;
  originalName: string | null;
  source: FoodSource;
  obtainedAt: string | null;
  sourceUpdatedAt: string | null;
  quality: string | null;
  confidence: 'high' | 'medium' | 'low' | null;
  ediblePortionPct: number | null;
  notes: string | null;
  importJobId: number | null;
  nutrients: NutrientRow[];
  portions: Portion[];
  aliases: string[];
  barcodes: string[];
  derivedFrom: FoodRef | null;
  supersededBy: FoodRef | null;
  concept: FoodRef | null;
}

export interface NutrientInput { code: string; value: number | null; status?: ValueStatus | null }

export interface CustomFoodInput {
  name: string;
  preparationState: PreparationState;
  basis: Basis;
  brand: string | null;
  barcode: string | null;
  category: string | null;
  scientificName: string | null;
  aliases: string[];
  servingSize: number | null;
  servingLabel: string | null;
  nutrients: NutrientInput[];
  notes: string | null;
}

export interface ImportJob {
  id: number;
  sourceId: string;
  format: string;
  fileName: string;
  conflictPolicy: ConflictPolicy;
  status: 'running' | 'completed' | 'failed';
  startedAt: string;
  finishedAt: string | null;
  recordsRead: number;
  imported: number;
  skipped: number;
  errors: number;
  warnings: number;
  duplicates: number;
  conflicts: number;
  possibleDuplicates: number;
  missingNutrients: Record<string, number>;
  failure: string | null;
}

export type IssueKind = 'error' | 'warning' | 'duplicate' | 'conflict' | 'possible_duplicate';
export interface ImportIssue {
  rowRef: string;
  kind: IssueKind;
  field: string | null;
  message: string;
  sourceFoodId: string | null;
  foodId: string | null;
}

export interface BundledDataset {
  id: string;
  name: string;
  sourceId: string;
  fileName: string;
  release: string;
  records: number;
}

export interface FoodGroup { id: string; name: string; sourceId: string }

const SOURCE_SHORT: Record<string, string> = {
  'usda-fdc-foundation': 'Foundation', 'usda-fdc-sr-legacy': 'SR Legacy', 'usda-fdc-fndds': 'FNDDS',
  'usda-fdc-branded': 'Branded', off: 'Open Food Facts', bedca: 'BEDCA', user: 'propio',
};
/** Opciones de grupo para selectores: si dos fuentes comparten nombre, se distingue por la fuente. */
export function groupOptions(groups: FoodGroup[] | undefined): { id: string; label: string }[] {
  const list = groups ?? [];
  const count = new Map<string, number>();
  for (const g of list) count.set(g.name, (count.get(g.name) ?? 0) + 1);
  return list.map((g) => ({
    id: g.id,
    label: (count.get(g.name) ?? 0) > 1 ? `${g.name} · ${SOURCE_SHORT[g.sourceId] ?? g.sourceId}` : g.name,
  }));
}

export const foodApi = {
  sources: () => invoke<FoodSource[]>('list_food_sources'),
  groups: () => invoke<FoodGroup[]>('list_food_groups'),
  applyCatalogLinks: () => invoke<number>('apply_catalog_links'),
  search: (query: SearchQuery) => invoke<SearchPage>('search_foods', { query }),
  get: (id: string) => invoke<FoodDetail>('get_food', { id }),
  createCustom: (input: CustomFoodInput) => invoke<FoodDetail>('create_custom_food', { input }),
  duplicate: (id: string) => invoke<FoodDetail>('duplicate_food', { id }),
  correct: (id: string, input: CustomFoodInput) => invoke<FoodDetail>('correct_food', { id, input }),
  setFavorite: (id: string, favorite: boolean) => invoke<boolean>('set_food_favorite', { id, favorite }),
  linkConcept: (id: string, conceptId: string | null) => invoke<FoodDetail>('link_food_to_concept', { id, conceptId }),
  bundled: () => invoke<BundledDataset[]>('list_bundled_datasets'),
  job: (id: number) => invoke<ImportJob>('get_import_job', { id }),
  jobs: () => invoke<ImportJob[]>('list_import_jobs'),
  issues: (jobId: number, kind: IssueKind | null, offset = 0) =>
    invoke<ImportIssue[]>('list_import_issues', { jobId, kind, offset }),
};

export const PREP_STATES: Record<PreparationState, string> = {
  unspecified: 'Sin especificar',
  raw: 'Crudo',
  cooked: 'Cocinado',
  boiled: 'Hervido',
  grilled: 'A la plancha',
  roasted: 'Asado',
  fried: 'Frito',
  drained: 'Escurrido',
  frozen: 'Congelado',
  dried: 'Seco / deshidratado',
  as_sold: 'Tal como se vende',
};

export const KINDS: Record<FoodKind, string> = {
  concept: 'Catálogo',
  generic: 'Genérico',
  branded: 'Producto comercial',
  custom: 'Personalizado',
};

export const SOURCE_TYPES: Record<SourceType, string> = {
  catalog: 'Catálogo',
  official_generic_local: 'Oficial genérica local',
  official_analytical: 'Oficial analítica',
  official_compiled: 'Oficial compilada',
  manufacturer_label: 'Etiqueta del fabricante',
  crowdsourced: 'Colaborativa',
  user_entered: 'Introducido por ti',
};

export const VALUE_STATUS: Record<ValueStatus, string> = {
  reported: 'Dato de la fuente',
  calculated: 'Calculado',
  label: 'Etiqueta',
  trace: 'Trazas',
  below_detection: 'Bajo el límite de detección',
  not_available: 'Sin dato',
};

export const CONFIDENCE: Record<'high' | 'medium' | 'low', string> = { high: 'Alta', medium: 'Media', low: 'Baja' };

export const FORMATS: Record<ImportFormat, { label: string; hint: string }> = {
  canonical_csv: { label: 'Plantilla FOOD OS (CSV)', hint: 'Columnas name, preparation_state y un código por nutriente (ver docs/data-sources.md).' },
  canonical_json: { label: 'Plantilla FOOD OS (JSON / JSONL)', hint: 'Array de objetos o un objeto por línea.' },
  usda_fdc_json: { label: 'USDA FoodData Central (JSON)', hint: 'Fichero JSON descargado de fdc.nal.usda.gov (descomprimido).' },
  off_csv: { label: 'Open Food Facts (CSV)', hint: 'Exportación CSV separada por tabuladores.' },
  off_jsonl: { label: 'Open Food Facts (JSONL)', hint: 'Exportación JSONL, un producto por línea.' },
  off_product_json: { label: 'Open Food Facts (producto JSON)', hint: 'JSON de un producto (API v2 de Open Food Facts) guardado en un fichero.' },
  label_csv: { label: 'Etiquetas propias (CSV)', hint: 'Una fila por etiqueta: serving_g o serving_ml, serving_label y nutrientes por ración; se convierten a por 100.' },
};

/** Fuentes que admite cada formato (el backend lo valida igualmente). */
export function sourcesFor(format: ImportFormat, sources: FoodSource[]): FoodSource[] {
  if (format === 'usda_fdc_json') return sources.filter((s) => s.id.startsWith('usda-fdc-'));
  if (format === 'off_csv' || format === 'off_jsonl' || format === 'off_product_json') return sources.filter((s) => s.id === 'off');
  if (format === 'label_csv') return sources.filter((s) => s.id === 'user');
  return sources.filter((s) => s.id !== 'foodos-catalog');
}

export const ISSUE_KINDS: Record<IssueKind, string> = {
  error: 'Errores de validación',
  warning: 'Avisos',
  duplicate: 'Duplicados',
  conflict: 'Conflictos',
  possible_duplicate: 'Posibles duplicados',
};

/** Redondeo solo de presentación. `null` = sin dato (nunca 0). */
export function fmt(v: number | null | undefined, digits = 1): string {
  if (v === null || v === undefined) return '—';
  const r = Math.abs(v) >= 100 ? Math.round(v) : Number(v.toFixed(digits));
  return r.toLocaleString('es-ES', { maximumFractionDigits: digits });
}

export function basisLabel(b: Basis): string {
  return b === 'per_100ml' ? 'por 100 ml' : 'por 100 g';
}

/** Nutrientes que se piden en el formulario de alimento personalizado (el resto es opcional). */
export const FORM_MAIN = ['energy_kcal', 'energy_kj', 'protein', 'carbohydrate_available', 'carbohydrate_total', 'sugars', 'fiber', 'fat_total', 'fat_saturated', 'fat_monounsaturated', 'fat_polyunsaturated', 'salt', 'sodium'];
