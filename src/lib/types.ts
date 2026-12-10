// Tipos espejo de los structs Rust (serde camelCase / snake_case en enums).
import type { LengthUnit, MassUnit } from './units';

export type Sex = 'female' | 'male';
export type ActivityLevel = 'sedentary_light' | 'active_moderate' | 'vigorous';
export type DailyActivity = 'mostly_sitting' | 'mixed' | 'mostly_standing' | 'physical_work';
export type WeightGoal = 'lose' | 'maintain' | 'gain';
export type Goal =
  | 'fat_loss' | 'weight_maintenance' | 'muscle_gain' | 'athletic_performance'
  | 'general_health' | 'nutritional_quality' | 'dietary_consistency' | 'meal_organization';

export interface Profile {
  nickname: string;
  ageYears: number;
  sex: Sex | null;
  heightCm: number;
  weightKg: number;
  targetWeightKg: number | null;
  waistCm: number | null;
  activityLevel: ActivityLevel;
  occupation: string | null;
  dailyActivity: DailyActivity;
  trainingDaysPerWeek: number;
  strengthTraining: boolean;
  weightGoal: WeightGoal;
  massUnit: MassUnit;
  lengthUnit: LengthUnit;
}

export interface Goals { primary: Goal; secondary: Goal[] }

export interface NutrientValues {
  energyKcal: number | null;
  proteinG: number | null;
  carbsG: number | null;
  fatG: number | null;
  fiberG: number | null;
  vegetablesG: number | null;
  fruitG: number | null;
}
export const NUTRIENT_KEYS = ['energyKcal', 'proteinG', 'carbsG', 'fatG', 'fiberG', 'vegetablesG', 'fruitG'] as const;
export type NutrientKey = (typeof NUTRIENT_KEYS)[number];

export interface Micronutrient { nutrient: string; amount: number; unit: string }
export type TargetMethod = 'manual' | 'estimated';
export interface DailyTargets extends NutrientValues {
  micronutrients: Micronutrient[];
  method: TargetMethod;
  estimate: unknown | null;
}
export interface DailyTargetsVersion extends DailyTargets { id: number; createdAt: string }

export interface Range { low: number; high: number }
export interface EnergyEstimate {
  isEstimate: true;
  sexKnown: boolean;
  bmrKcal: Range;
  pal: number;
  tdeeKcal: Range;
  adjustment: { kind: 'none' | 'deficit' | 'surplus'; pct: number; defaultPct: number; maxPct: number };
  energyKcal: Range;
  limitedToBmr: boolean;
  method: string;
  sources: string[];
}
export interface MacroProposal {
  energyKcal: number;
  proteinG: number;
  proteinGPerKg: number;
  proteinSource: string;
  fatG: number;
  fatPctEnergy: number;
  carbsG: number;
  fiberG: number;
  fruitAndVegetablesMinG: number;
  warnings: string[];
  sources: string[];
}
export interface MacroEnergy { grams: number; kcal: number; pctEnergy: number | null }
export interface EnergyDistribution {
  protein: MacroEnergy;
  carbs: MacroEnergy;
  fat: MacroEnergy;
  macrosKcal: number;
  targetKcal: number | null;
  diffKcal: number | null;
}

export type MealType = 'breakfast' | 'main_meal' | 'dinner' | 'snack' | 'pre_workout' | 'post_workout' | 'other';
export interface MealInput {
  name: string;
  timeHhmm: string;
  mealType: MealType;
  energySharePct: number | null;
  manual: NutrientValues;
}
export interface MealComputed extends MealInput { position: number; targets: NutrientValues }
export interface MealPlan { meals: MealComputed[]; allocatedSharePct: number; unallocated: NutrientValues }

export type Allergen =
  | 'gluten_cereals' | 'crustaceans' | 'eggs' | 'fish' | 'peanuts' | 'soybeans' | 'milk'
  | 'tree_nuts' | 'celery' | 'mustard' | 'sesame' | 'sulphites' | 'lupin' | 'molluscs';
export type Origin = 'plant' | 'dairy' | 'egg' | 'fish_seafood' | 'meat' | 'other_animal';
export type PreferenceLevel = 'love' | 'like' | 'neutral' | 'dislike' | 'exclude';
export type DietaryPattern = 'omnivore' | 'vegetarian' | 'vegan' | 'pescatarian' | 'other';
export type Severity = 'mild' | 'moderate' | 'severe';

export interface Intolerance { allergen: Allergen | null; foodId: string | null; label: string | null; severity: Severity; strict?: boolean }
export interface Restrictions {
  allergies: { allergens: Allergen[]; foodIds: string[] };
  intolerances: Intolerance[];
  pattern: { pattern: DietaryPattern; customLabel: string | null };
}

export type BlockKind =
  | 'allergy' | 'unverified_data' | 'intolerance' | 'medical' | 'pattern' | 'religious_ethical' | 'exclusion' | 'temporary';
export interface FoodStatus {
  allowed: boolean;
  allergyBlocked: boolean;
  blocks: { kind: BlockKind; message: string }[];
  warnings: { severity: Severity; message: string }[];
}
export interface FoodView {
  id: string;
  name: string;
  category: string;
  culinaryRole: string;
  origin: Origin;
  emoji: string;
  allergens: Allergen[];
  preference: PreferenceLevel;
  status: FoodStatus;
}

export type PrepTime = 'no_cooking' | 'under10' | 'from10_to20' | 'from20_to40' | 'over40';
export type CookingMethod = 'raw' | 'grill' | 'oven' | 'boil' | 'steam' | 'saute' | 'air_fryer' | 'microwave' | 'stew' | 'pressure_cook' | 'slow_cook' | 'fry';
export type Equipment = 'hob' | 'oven' | 'microwave' | 'air_fryer' | 'grill_pan' | 'blender' | 'food_processor' | 'pressure_cooker' | 'slow_cooker' | 'steamer' | 'kitchen_scale' | 'meal_prep_containers';
export interface CookingPreferences {
  maxPrepTime: PrepTime;
  methods: CookingMethod[];
  batchCooking: 'no' | 'sometimes' | 'yes';
  temperature: 'cold' | 'hot' | 'both';
  equipment: Equipment[];
  budget: 'tight' | 'medium' | 'flexible';
  ingredientsPerMeal: number;
  repeatMealsOk: boolean;
}

export interface OnboardingState {
  step: number;
  completedAt: string | null;
  profile: Profile | null;
  goals: Goals | null;
  targets: DailyTargetsVersion | null;
  targetVersions: number;
  mealPlan: MealPlan | null;
  restrictions: Restrictions;
  cooking: CookingPreferences | null;
  preferences: Record<string, PreferenceLevel>;
}

export interface AppError { kind: 'validation' | 'internal'; field: string | null; message: string }
