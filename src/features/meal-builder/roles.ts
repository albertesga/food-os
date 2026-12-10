// Rol culinario SUGERIDO al añadir un alimento sin rol en su registro (los importados de USDA no lo
// traen). Es una clasificación de presentación, editable por el usuario; no afecta a los nutrientes.
import type { CulinaryRole } from '@/lib/engine';
import type { FoodSummary } from '@/lib/foodDb';
import { normalize } from '@/lib/utils';

/** Categorías de FOOD OS (food_category). */
const BY_CATEGORY: Record<string, CulinaryRole> = {
  cereals_grains: 'carbohydrate',
  potatoes_tubers: 'carbohydrate',
  legumes: 'legume_mixed',
  meat_poultry: 'protein',
  fish_seafood: 'protein',
  eggs: 'protein',
  plant_proteins: 'protein',
  vegetables: 'vegetable',
  fruit: 'fruit',
  oils_fats: 'added_fat',
  sauces_condiments: 'condiment',
};

/** Palabras del nombre que deciden antes que el grupo (p. ej., la patata está en «Vegetables» en USDA). */
const BY_NAME: [RegExp, CulinaryRole][] = [
  [/\b(potato|patata|sweet potato|boniato|rice|arroz|pasta|spaghetti|macaroni|noodle|bread|pan |quinoa|couscous|oat|avena|bulgur|tortilla)/, 'carbohydrate'],
  [/\b(olive oil|aceite|butter|mantequilla|oil,)/, 'added_fat'],
];

/** Grupos de la fuente (USDA SR Legacy / Foundation). */
const BY_GROUP: [RegExp, CulinaryRole][] = [
  [/legume/, 'legume_mixed'],
  [/vegetable/, 'vegetable'],
  [/fruit/, 'fruit'],
  [/poultry|beef|pork|lamb|veal|game|finfish|shellfish|sausage|egg/, 'protein'],
  [/cereal|grain|pasta|baked/, 'carbohydrate'],
  [/fats and oils/, 'added_fat'],
  [/spice|herb|sauce|gravies/, 'condiment'],
  [/meals|entree|side dish|fast food|restaurant/, 'legume_mixed'],
];

export function suggestRole(food: Pick<FoodSummary, 'name' | 'category' | 'foodGroup'>): CulinaryRole | null {
  const name = ` ${normalize(food.name)}`;
  for (const [re, role] of BY_NAME) if (re.test(name)) return role;
  if (food.category && BY_CATEGORY[food.category]) return BY_CATEGORY[food.category];
  const group = normalize(food.foodGroup ?? '');
  if (group) for (const [re, role] of BY_GROUP) if (re.test(group)) return role;
  return null;
}
