// Motor de cálculo nutricional (Fase 3): tipos espejo de `domain::engine` y cliente IPC.
// El frontend no calcula: pide los resultados y solo redondea al mostrar.
import { invoke } from '@tauri-apps/api/core';
import type { Basis, PreparationState } from './foodDb';
import type { ActivityLevel, EnergyEstimate, MacroProposal, MealType, NutrientValues, Sex, TargetMethod, WeightGoal } from './types';

export type CulinaryRole =
  | 'carbohydrate' | 'protein' | 'vegetable' | 'fruit' | 'added_fat' | 'legume_mixed' | 'condiment' | 'other';
export type QuantityUnit = 'g' | 'kg' | 'mg' | 'ml' | 'portion';
export type MeasuredAs = 'edible' | 'as_purchased' | 'net_with_liquid';

export interface QuantityInput {
  amount: number;
  unit: QuantityUnit;
  portionLabel?: string | null;
  measuredAs?: MeasuredAs;
  labelNetG?: number | null;
  labelDrainedG?: number | null;
  weighedState?: PreparationState | null;
  userYieldPct?: number | null;
}
export interface RoleShare { role: CulinaryRole; pct: number }
export interface IngredientInput {
  foodId: string;
  quantity: QuantityInput;
  role?: CulinaryRole | null;
  allocation?: RoleShare[];
}
export interface MealCalcInput { ingredients: IngredientInput[]; servings?: number }

export type AmountStatus = 'known' | 'trace' | 'missing';
export interface Amount {
  code: string;
  unit: string;
  value: number | null;
  status: AmountStatus;
  retentionPct: number | null;
  retentionOrigin: string | null;
  retentionMissing: boolean;
}
export type TotalStatus = 'complete' | 'partial' | 'trace' | 'missing' | 'empty';
export interface Total {
  code: string;
  unit: string;
  value: number | null;
  status: TotalStatus;
  missingIn: number[];
  traceIn: number[];
}
export interface FoodRef {
  id: string;
  name: string;
  sourceId: string;
  sourceFoodId: string | null;
  preparationState: PreparationState;
  basis: Basis;
}
export type StepKind = 'unit' | 'portion' | 'edible_portion' | 'drained_weight' | 'cooking_yield';
export interface Step { kind: StepKind; factor: number; amountAfter: number; origin: string; note: string }
export type Conversion =
  | { kind: 'none' }
  | { kind: 'raw_record_weighed_cooked'; cookedState: PreparationState; yieldPct: number; origin: string }
  | { kind: 'cooked_record_weighed_raw'; yieldPct: number; origin: string };
export interface IngredientResult {
  position: number;
  food: FoodRef;
  quantity: QuantityInput;
  entered: number;
  edibleAsWeighed: number;
  recordAmount: number;
  conversion: Conversion;
  steps: Step[];
  role: CulinaryRole | null;
  allocation: RoleShare[];
  nutrients: Amount[];
  warnings: string[];
}
export type CarbBasis = 'available' | 'label' | 'total' | 'missing';
export interface MacroEnergy { grams: Total; kcal: number | null; pctOfMacroEnergy: number | null }
export interface EngineEnergyDistribution {
  convention: 'eu1169_annex14';
  factors: { carbohydrate: number; protein: number; fat: number; fiber: number; alcohol: number };
  protein: MacroEnergy;
  carbohydrate: MacroEnergy;
  fat: MacroEnergy;
  carbBasis: CarbBasis[];
  denominatorKcal: number;
  denominatorLabel: string;
  declaredEnergyKcal: Total;
  differenceKcal: number | null;
  explained: { code: string; grams: number; kcal: number }[];
  unexplainedKcal: number | null;
  notes: string[];
}
export interface GroupShare { role: CulinaryRole; grams: number; pct: number | null; ingredients: number[] }
export interface PlateComposition {
  measure: 'edible_weight_g';
  measureLabel: string;
  denominatorG: number;
  groups: GroupShare[];
  unclassifiedG: number;
  unclassifiedPct: number | null;
  unclassifiedIngredients: number[];
  excludedVolumeIngredients: number[];
  notes: string[];
}
export interface MealResult {
  ingredients: IngredientResult[];
  servings: number;
  total: Total[];
  perServing: Total[];
  energy: EngineEnergyDistribution;
  plate: PlateComposition;
}

export type SlotStatus = 'logged' | 'estimated' | 'planned' | 'not_logged';
export interface DaySlot { name: string; mealType: MealType; status: SlotStatus; meal?: MealCalcInput | null }
export interface NutrientTarget { code: string; target: number }
export interface DayRow {
  code: string;
  unit: string;
  target: number;
  consumed: Total;
  remaining: number | null;
  pctAchieved: number | null;
  provisional: boolean;
  estimated: number | null;
  planned: number | null;
}
export interface DaySummary {
  slots: { position: number; name: string; mealType: MealType; status: SlotStatus; meal: MealResult | null }[];
  complete: boolean;
  notLoggedSlots: number[];
  rows: DayRow[];
  logged: Total[];
  estimated: Total[];
  planned: Total[];
  notes: string[];
  unmappedTargets: string[];
}

export type DistributionMode = 'equal' | 'percentage' | 'fixed';
export interface MealSlotInput {
  name: string;
  mealType: MealType;
  pct?: number | null;
  fixed?: NutrientValues;
  manual?: NutrientValues;
}
export type ValueOrigin = 'equal' | 'percentage' | 'fixed' | 'manual' | 'unassigned';
export interface Discrepancy { field: string; daily: number; allocated: number; difference: number; kind: 'over' | 'under' }
export interface TargetDistribution {
  mode: DistributionMode;
  daily: NutrientValues;
  meals: { position: number; name: string; mealType: MealType; targets: NutrientValues; origins: ValueOrigin[] }[];
  allocated: NutrientValues;
  difference: NutrientValues;
  discrepancies: Discrepancy[];
  pctSum: number | null;
}

export interface TargetRecord {
  method: TargetMethod;
  equation: string;
  sources: string[];
  inputs: {
    sex: Sex | null;
    ageYears: number;
    weightKg: number;
    heightCm: number;
    activityLevel: ActivityLevel;
    pal: number;
    weightGoal: WeightGoal;
    adjustmentPct: number;
    strengthTraining: boolean;
    trainingDaysPerWeek: number;
  };
  assumptions: string[];
  uncertainty: string;
  estimate: EnergyEstimate;
  proposal: MacroProposal | null;
  targets: NutrientValues;
  overridden: string[];
  notes: string[];
}

export const engineApi = {
  calculateMeal: (meal: MealCalcInput) => invoke<MealResult>('calculate_meal', { meal }),
  summarizeDay: (slots: DaySlot[], targets: NutrientTarget[] | null = null) =>
    invoke<DaySummary>('summarize_day', { slots, targets }),
  distributeMealTargets: (mode: DistributionMode, meals: MealSlotInput[], daily: NutrientValues | null = null) =>
    invoke<TargetDistribution>('distribute_meal_targets', { mode, meals, daily }),
  generateTargets: (adjustmentPct: number | null = null, manual: NutrientValues | null = null) =>
    invoke<TargetRecord>('generate_targets', { adjustmentPct, manual }),
};
