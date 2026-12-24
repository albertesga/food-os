import { useQuery } from '@tanstack/react-query';
import { mealApi, mk } from '@/lib/meals';
import type { EntryView } from '@/lib/planner';
import type { RecipeSummary } from '@/lib/recipes';
import { RecipeImage } from '@/features/recipes/RecipeImage';
import { cn } from '@/lib/utils';

/** Imagen de una comida del plan: la de su receta, la foto del usuario o el plato dibujado. */
export function EntryImage({ entry, recipe, className, showCredit, eager, thumb }: {
  entry: EntryView; recipe: RecipeSummary | undefined; className?: string; showCredit?: boolean; eager?: boolean; thumb?: boolean;
}) {
  const meal = useQuery({ queryKey: mk.meal(entry.mealId, entry.versionNo), queryFn: () => mealApi.get(entry.mealId, entry.versionNo), enabled: entry.recipeId == null });
  if (recipe) return <RecipeImage photo={recipe.photo} plate={recipe.plate} format={recipe.format} className={className} showCredit={showCredit} eager={eager} thumb={thumb} />;
  if (meal.data?.image) return <img src={meal.data.image} alt={`Foto de ${entry.mealName}`} className={cn('object-cover', className)} />;
  if (meal.data) {
    const v = meal.data.version;
    const plate = v.snapshot.result.ingredients.map((i) => ({ name: i.food.name, role: i.role ?? 'other', grams: i.edibleAsWeighed }));
    return <RecipeImage photo={null} plate={plate} format={v.draft.format} className={className} thumb={thumb} />;
  }
  return <div className={cn('bg-line', className)} aria-hidden />;
}
