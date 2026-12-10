// Utilidades compartidas por el generador y «Optimizar esta comida». Solo leen y redondean lo que
// devuelve el motor en Rust.
import type { QueryClient } from '@tanstack/react-query';
import { foodApi } from '@/lib/foodDb';
import type { MealEvaluation } from '@/lib/meals';
import { fk } from '@/features/food-db/queries';
import type { DraftItem } from '@/features/meal-builder/store';

export interface MealNumbers { kcal: number | null; protein: number | null; carbohydrate: number | null; fat: number | null; fiber: number | null }

/** Valores por ración tal como los calcula el motor (sin redondear). */
export function numbersOf(ev: MealEvaluation | null | undefined): MealNumbers {
  if (!ev) return { kcal: null, protein: null, carbohydrate: null, fat: null, fiber: null };
  const r = ev.result;
  const per = (code: string) => r.perServing.find((t) => t.code === code);
  const val = (t: { value: number | null; status: string } | undefined) => (t && t.status !== 'missing' ? t.value : null);
  const macro = (g: { value: number | null; status: string }) => (g.status !== 'missing' && g.value != null ? g.value / r.servings : null);
  return {
    kcal: val(per('energy_kcal')),
    protein: macro(r.energy.protein.grams),
    carbohydrate: macro(r.energy.carbohydrate.grams),
    fat: macro(r.energy.fat.grams),
    fiber: val(per('fiber')),
  };
}

export const fmt = (v: number | null | undefined, digits = 0) =>
  v == null ? 'sin dato' : v.toLocaleString('es-ES', { maximumFractionDigits: digits, minimumFractionDigits: digits });

export const NUMBER_ROWS: [keyof MealNumbers, string, string, number][] = [
  ['kcal', 'Energía', 'kcal', 0],
  ['protein', 'Proteína', 'g', 1],
  ['carbohydrate', 'Hidratos', 'g', 1],
  ['fat', 'Grasa', 'g', 1],
  ['fiber', 'Fibra', 'g', 1],
];

/** Ficha de cada alimento para cargarlo en el constructor. */
export async function loadFoods(qc: QueryClient, ids: string[]): Promise<Record<string, DraftItem['food']>> {
  const out: Record<string, DraftItem['food']> = {};
  for (const id of [...new Set(ids)]) {
    try {
      const d = await qc.fetchQuery({ queryKey: fk.food(id), queryFn: () => foodApi.get(id) });
      out[id] = d;
    } catch {
      // Sin ficha: el constructor muestra el id.
    }
  }
  return out;
}
