import type { FoodView } from './types';
import { normalize } from './utils';

/** Filtro de la UI: búsqueda sin tildes ni mayúsculas y categoría opcional. */
export function filterFoods(foods: FoodView[], query: string, category: string | null): FoodView[] {
  const q = normalize(query);
  return foods.filter((f) => (!category || f.category === category) && (!q || normalize(f.name).includes(q)));
}
