// Cliente IPC tipado. El frontend nunca calcula métricas nutricionales: las pide aquí.
import { invoke } from '@tauri-apps/api/core';
import type {
  AppError, CookingPreferences, DailyTargets, DailyTargetsVersion, EnergyDistribution, EnergyEstimate,
  FoodView, Goals, MacroProposal, MealInput, MealPlan, OnboardingState, PreferenceLevel, Profile, Restrictions,
} from './types';

export function isAppError(e: unknown): e is AppError {
  return typeof e === 'object' && e !== null && 'message' in e && 'kind' in e;
}
export function errorMessage(e: unknown): string {
  if (isAppError(e)) return e.message;
  if (e instanceof Error) return e.message;
  return String(e);
}

export const api = {
  getState: () => invoke<OnboardingState>('get_onboarding_state'),
  saveProfile: (profile: Profile) => invoke<Profile>('save_profile', { profile }),
  saveGoals: (goals: Goals) => invoke<Goals>('save_goals', { goals }),
  estimateEnergy: (adjustmentPct: number | null) => invoke<EnergyEstimate>('estimate_energy', { adjustmentPct }),
  proposeMacros: (energyKcal: number) => invoke<MacroProposal>('propose_macros', { energyKcal }),
  energyDistribution: (proteinG: number, carbsG: number, fatG: number, targetKcal: number | null) =>
    invoke<EnergyDistribution>('energy_distribution', { proteinG, carbsG, fatG, targetKcal }),
  saveDailyTargets: (targets: DailyTargets) => invoke<DailyTargetsVersion>('save_daily_targets', { targets }),
  previewMealPlan: (meals: MealInput[]) => invoke<MealPlan>('preview_meal_plan', { meals }),
  saveMealSchedule: (meals: MealInput[]) => invoke<MealPlan>('save_meal_schedule', { meals }),
  listFoods: () => invoke<FoodView[]>('list_foods'),
  setFoodPreferences: (foodIds: string[], level: PreferenceLevel) =>
    invoke<FoodView[]>('set_food_preferences', { foodIds, level }),
  saveRestrictions: (restrictions: Restrictions) => invoke<Restrictions>('save_restrictions', { restrictions }),
  saveCooking: (cooking: CookingPreferences) => invoke<CookingPreferences>('save_cooking_preferences', { cooking }),
  setStep: (step: number) => invoke<number>('set_onboarding_step', { step }),
  complete: () => invoke<OnboardingState>('complete_onboarding'),
};

export const qk = {
  state: ['onboarding-state'] as const,
  foods: ['foods'] as const,
};
