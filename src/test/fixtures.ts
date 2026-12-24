import type { FoodView, MealPlan, OnboardingState, Profile } from '@/lib/types';
import type { RecipeDetail, RecipeFit, RecipeSummary } from '@/lib/recipes';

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

// Recetas SINTÉTICAS: el backend calcula nutrición y afinidad; la UI solo muestra lo que recibe.
export const recipeFit = (pct: number | null, blocks: RecipeFit['blocks'] = []): RecipeFit => ({
  suitable: blocks.length === 0, affinityPct: pct, blocks, needsReview: [], warnings: [], raises: [], lowers: [],
});
export const recipeSummary = (id: string, name: string, extra: Partial<RecipeSummary> = {}): RecipeSummary => ({
  id, name, kind: 'bowl', format: 'warm_bowl', minutes: 25, difficulty: 'easy', tags: ['test'], ingredientNames: ['Sintético A', 'Sintético B'],
  plate: [{ name: 'Patata', role: 'carbohydrate', grams: 150 }, { name: 'Pollo', role: 'protein', grams: 120 }], fit: recipeFit(50),
  perServing: { energyKcal: 512.4, proteinG: 40.2, carbohydrateG: 50, fatG: 12, fiberG: 6 }, missingSources: [], photo: null, video: null, focusUses: [], preference: null, ...extra,
});
/** Ficha sintética; con sustituciones, la patata pasa a quinoa. */
export const recipeDetail = (subs: unknown[] = []): RecipeDetail => ({
  recipe: {
    id: 'syn-chicken-bowl', name: 'Bowl sintético de pollo', kind: 'bowl', format: 'warm_bowl', servings: 1, minutes: 25, difficulty: 'easy', tags: ['test'],
    ingredients: [{ key: 'a', grams: 150 }, { key: 'b', grams: 120 }], steps: ['Pica la verdura.', 'Hornea 10-12 min.'],
  },
  catalogVersion: 'test',
  ingredients: [
    { position: 0, key: 'a', name: subs.length ? 'Quinoa' : 'Patata', grams: 150, role: 'carbohydrate', sourceId: 'usda-fdc-sr-legacy', fdcId: '1', conceptId: null, foodId: 'f1', sourceDescription: null, level: 'neutral', allowed: true, substituted: subs.length > 0 },
    { position: 1, key: 'b', name: 'Pechuga de pollo asada', grams: 120, role: 'protein', sourceId: 'usda-fdc-sr-legacy', fdcId: '2', conceptId: 'chicken-breast', foodId: 'f2', sourceDescription: null, level: 'love', allowed: true, substituted: false },
  ],
  fit: recipeFit(78.4), evaluation: null, missingSources: [], photo: null, video: null,
  adaptations: [{ position: 0, fromName: 'Patata', toConceptId: 'quinoa', toName: 'Quinoa', grams: 150, toFoodId: 'usda-fdc-sr-legacy:168917' }],
  focusUses: ['Pechuga de pollo'],
  preference: null,
});
