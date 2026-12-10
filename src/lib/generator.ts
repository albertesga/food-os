// Generador de comidas por optimización (Fase 6): tipos espejo de `domain::generator` y cliente IPC.
// El frontend no calcula cantidades ni nutrientes: los pide al optimizador y al motor en Rust.
import { invoke } from '@tauri-apps/api/core';
import type { CulinaryRole, QuantityUnit } from './engine';
import type { MealDraft, MealEvaluation, PlateFormat, TargetMetric } from './meals';

export type Level = 'hard' | 'preferred' | 'optional';
export type Mode = 'balanced' | 'high_protein' | 'high_fiber' | 'budget' | 'min_ingredients' | 'pantry' | 'custom';
export type GenStatus = 'optimal' | 'feasible' | 'infeasible' | 'unreliable';

export interface GenTarget { metric: TargetMetric; value: number; level: Level }
export interface MetricWeight { below: number; above: number }
export interface Weights {
  energy: MetricWeight;
  protein: MetricWeight;
  carbohydrate: MetricWeight;
  fat: MetricWeight;
  fiber: MetricWeight;
  vegetables: MetricWeight;
  fruit: MetricWeight;
  preference: number;
  ingredientCount: number;
  prepTime: number;
  cost: number;
  excessQuantity: number;
  availability: number;
  variety: number;
}
export interface CandidateInput {
  foodId: string;
  minG?: number | null;
  maxG?: number | null;
  lockedG?: number | null;
  preferred?: boolean;
  role?: CulinaryRole | null;
}
export interface LimitWithLevel { value: number; level: Level }
export interface GenerationRequest {
  targets: GenTarget[];
  candidates: CandidateInput[];
  excluded: string[];
  maxIngredients?: number | null;
  structure: CulinaryRole[];
  maxPrepMinutes?: LimitWithLevel | null;
  maxCost?: LimitWithLevel | null;
  format: PlateFormat;
  mode: Mode;
  weights?: Weights | null;
  marginPct: number;
  alternatives: number;
  minDifference: number;
}
export interface Conflict {
  kind: string;
  message: string;
  metric?: TargetMetric | null;
  foodId?: string | null;
  slack?: number | null;
  unit?: string | null;
}
export interface Discarded { foodId: string; name: string; reasons: string[] }
export interface SolutionItem {
  foodId: string;
  name: string;
  role: CulinaryRole | null;
  grams: number;
  locked: boolean;
  prepMinutes: number | null;
  cost: number | null;
}
export interface Solution {
  rank: number;
  status: GenStatus;
  items: SolutionItem[];
  draft: MealDraft;
  evaluation: MealEvaluation;
  prepMinutes: number | null;
  prepPartial: boolean;
  cost: number | null;
  costPartial: boolean;
  score: number;
}
export interface GenerationResult {
  status: GenStatus;
  solutions: Solution[];
  conflicts: Conflict[];
  discarded: Discarded[];
  notes: string[];
  solver: string;
  mode: Mode;
  weights: Weights;
}

export type OptimizeAction =
  | { kind: 'rebalance' }
  | { kind: 'reduce'; position: number }
  | { kind: 'increase'; position: number }
  | { kind: 'replace'; position: number; foodId: string }
  | { kind: 'add_fiber' }
  | { kind: 'increase_protein' }
  | { kind: 'reduce_energy' }
  | { kind: 'set_macros'; proteinPct: number; carbohydratePct: number; fatPct: number };
export interface OptimizeRequest { draft: MealDraft; action: OptimizeAction; value?: number | null; extraFoodIds?: string[] }
export type ChangeKind = 'unchanged' | 'increased' | 'reduced' | 'replaced' | 'added';
export interface QuantityChange {
  position: number;
  foodId: string;
  name: string;
  previousFoodId: string | null;
  before: number | null;
  after: number;
  unit: QuantityUnit;
  locked: boolean;
  kind: ChangeKind;
}
export interface OptimizationPreview {
  status: GenStatus;
  before: MealEvaluation;
  after: MealEvaluation | null;
  proposed: MealDraft | null;
  changes: QuantityChange[];
  conflicts: Conflict[];
  notes: string[];
  solver: string;
}

export const genApi = {
  generate: (request: GenerationRequest) => invoke<GenerationResult>('generate_meals', { request }),
  optimize: (request: OptimizeRequest) => invoke<OptimizationPreview>('optimize_meal', { request }),
};

export const LEVELS: Record<Level, string> = { hard: 'Obligatorio', preferred: 'Preferido', optional: 'Opcional' };
export const MODES: Record<Mode, { label: string; hint: string }> = {
  balanced: { label: 'Equilibrado', hint: 'Minimiza la desviación global (por criterio de FOOD OS, energía y proteína pesan más).' },
  high_protein: { label: 'Alta proteína', hint: 'Prioriza llegar a la proteína respetando energía y grasa.' },
  high_fiber: { label: 'Alta fibra', hint: 'Prioriza la fibra respetando el resto de objetivos.' },
  budget: { label: 'Presupuesto', hint: 'Minimiza el coste con los precios que hayas introducido.' },
  min_ingredients: { label: 'Mínimo de ingredientes', hint: 'Simplifica preparación y compra.' },
  pantry: { label: 'Usar despensa', hint: 'Prioriza lo que tienes en casa.' },
  custom: { label: 'Personalizado', hint: 'Tú eliges los pesos.' },
};
export const STATUS: Record<GenStatus, string> = {
  optimal: 'Óptima',
  feasible: 'Factible (sin optimalidad probada)',
  infeasible: 'Imposible con estas restricciones',
  unreliable: 'Sin solución fiable',
};
export const CHANGE: Record<ChangeKind, string> = {
  unchanged: 'Igual',
  increased: 'Sube',
  reduced: 'Baja',
  replaced: 'Sustituido',
  added: 'Añadido',
};
