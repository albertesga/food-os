import type { MealInput, MealType, NutrientValues } from '@/lib/types';

export const MEAL_COUNTS = [2, 3, 4, 5] as const;
export type MealCount = (typeof MEAL_COUNTS)[number];

const NONE: NutrientValues = { energyKcal: null, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null };
type Row = [name: string, time: string, type: MealType, share: number];
/** Reparto de partida (criterio FOOD OS, editable en Más › Perfil y objetivos): suma 100 %. */
const SCHEDULE: Record<MealCount, Row[]> = {
  2: [['Comida', '14:00', 'main_meal', 55], ['Cena', '21:00', 'dinner', 45]],
  3: [['Desayuno', '08:30', 'breakfast', 25], ['Comida', '14:00', 'main_meal', 40], ['Cena', '21:00', 'dinner', 35]],
  4: [['Desayuno', '08:30', 'breakfast', 25], ['Comida', '14:00', 'main_meal', 35], ['Merienda', '17:30', 'snack', 10], ['Cena', '21:00', 'dinner', 30]],
  5: [['Desayuno', '08:00', 'breakfast', 20], ['Media mañana', '11:00', 'snack', 10], ['Comida', '14:00', 'main_meal', 35], ['Merienda', '17:30', 'snack', 10], ['Cena', '21:00', 'dinner', 25]],
};

export function mealSchedule(n: MealCount): MealInput[] {
  return SCHEDULE[n].map(([name, timeHhmm, mealType, energySharePct]) => ({ name, timeHhmm, mealType, energySharePct, manual: { ...NONE } }));
}
