import { useMemo } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { plannerApi, plk } from '@/lib/planner';
import { recipeApi, rk, type RecipePreference, type RecipeSummary, type Substitution } from '@/lib/recipes';
import { shk } from '@/lib/shopping';
import { tk } from '@/lib/tracking';
import { mk } from '@/lib/meals';

/** Recetas por ID (la lista llega ya calculada y cacheada del backend). */
export function useRecipes() {
  const q = useQuery({ queryKey: rk.list, queryFn: recipeApi.list });
  const byId = useMemo(() => new Map<string, RecipeSummary>((q.data ?? []).map((r) => [r.id, r])), [q.data]);
  return { ...q, byId };
}

/** Marca una receta como preferida o descartada (`null` quita la marca). */
export function useRecipePreference(id: string) {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (preference: RecipePreference | null) => recipeApi.setPreference(id, preference),
    onSuccess: () => qc.invalidateQueries({ queryKey: rk.all }),
  });
}

/** Tras cambiar el plan o registrar una comida: refresca plan, seguimiento, compra y comidas. */
export function useRefreshPlan() {
  const qc = useQueryClient();
  return () => Promise.all([plk.all, tk.all, shk.all, mk.all].map((queryKey) => qc.invalidateQueries({ queryKey })));
}

/** Añade una receta al plan. Con sustituciones aceptadas, guarda antes la versión adaptada como comida. */
export async function addToPlan(x: { recipeId: string; substitutions?: Substitution[]; date: string; slotPosition: number; servings: number }): Promise<number> {
  const { recipeId, substitutions = [], date, slotPosition, servings } = x;
  if (substitutions.length === 0) return recipeApi.plan({ date, slotPosition, recipeId, servings });
  const meal = await recipeApi.saveAsMeal({ recipeId, substitutions });
  return plannerApi.add({ date, slotPosition, mealId: meal.id, servings });
}
