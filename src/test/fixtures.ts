import type { FoodView, MealPlan, OnboardingState, Profile } from '@/lib/types';

export const profile: Profile = {
  nickname: 'Tito', ageYears: 35, sex: null, heightCm: 178, weightKg: 82, targetWeightKg: null, waistCm: null,
  activityLevel: 'active_moderate', occupation: null, dailyActivity: 'mixed', trainingDaysPerWeek: 3,
  strengthTraining: true, weightGoal: 'maintain', massUnit: 'kg', lengthUnit: 'cm',
};

export const emptyState: OnboardingState = {
  step: 0, completedAt: null, profile: null, goals: null, targets: null, targetVersions: 0, mealPlan: null,
  restrictions: { allergies: { allergens: [], foodIds: [] }, intolerances: [], pattern: { pattern: 'omnivore', customLabel: null } },
  cooking: null, preferences: {},
};

const nv = (energyKcal: number | null = null) => ({ energyKcal, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null });

export const mealPlan: MealPlan = {
  meals: [
    { position: 0, name: 'Comida principal', timeHhmm: '13:00', mealType: 'main_meal', energySharePct: 40, manual: nv(), targets: nv(800) },
    { position: 1, name: 'Cena', timeHhmm: '19:00', mealType: 'dinner', energySharePct: 30, manual: nv(), targets: nv(600) },
  ],
  allocatedSharePct: 70,
  unallocated: nv(600),
};

export const completeState: OnboardingState = {
  ...emptyState,
  step: 7,
  completedAt: '2026-12-10T08:00:00Z',
  profile,
  goals: { primary: 'general_health', secondary: [] },
  targets: { id: 1, createdAt: '2026-12-10T08:00:00Z', energyKcal: 2000, proteinG: 140, carbsG: 220, fatG: 70, fiberG: 25, vegetablesG: 250, fruitG: 150, micronutrients: [], method: 'manual', estimate: null },
  targetVersions: 1,
  mealPlan,
  cooking: { maxPrepTime: 'from10_to20', methods: ['grill'], batchCooking: 'yes', temperature: 'both', equipment: ['air_fryer'], budget: 'medium', ingredientsPerMeal: 5, repeatMealsOk: true },
};

export const walnuts: FoodView = {
  id: 'walnuts', name: 'Nueces', category: 'nuts_seeds', culinaryRole: 'added_fat', origin: 'plant', emoji: '🌰',
  allergens: ['tree_nuts'], preference: 'neutral',
  status: { allowed: false, allergyBlocked: true, blocks: [{ kind: 'allergy', message: 'Contiene frutos de cáscara (alergia)' }], warnings: [] },
};
export const banana: FoodView = {
  id: 'banana', name: 'Plátano', category: 'fruit', culinaryRole: 'fruit', origin: 'plant', emoji: '🍌',
  allergens: [], preference: 'love', status: { allowed: true, allergyBlocked: false, blocks: [], warnings: [] },
};
