import type {
  ActivityLevel, Allergen, CookingMethod, DailyActivity, DietaryPattern, Equipment, Goal, MealType,
  PreferenceLevel, PrepTime, Severity, WeightGoal,
} from './types';

export const GOALS: Record<Goal, { label: string; hint: string; emoji: string }> = {
  fat_loss: { label: 'Perder grasa', hint: 'Reducir grasa corporal de forma sostenible', emoji: '🔥' },
  weight_maintenance: { label: 'Mantener peso', hint: 'Estabilidad del peso actual', emoji: '⚖️' },
  muscle_gain: { label: 'Ganar músculo', hint: 'Acompañar el entrenamiento de fuerza', emoji: '💪' },
  athletic_performance: { label: 'Rendimiento deportivo', hint: 'Energía para entrenar y competir', emoji: '🏃' },
  general_health: { label: 'Salud general', hint: 'Comer bien en el día a día', emoji: '🌿' },
  nutritional_quality: { label: 'Mejor calidad nutricional', hint: 'Más alimentos frescos y variados', emoji: '🥗' },
  dietary_consistency: { label: 'Más constancia', hint: 'Horarios y hábitos regulares', emoji: '📅' },
  meal_organization: { label: 'Organizar y preparar comidas', hint: 'Planificar y cocinar con menos esfuerzo', emoji: '🍱' },
};

export const ACTIVITY: Record<ActivityLevel, { label: string; hint: string }> = {
  sedentary_light: { label: 'Sedentaria o ligera', hint: 'Trabajo sentado y poco movimiento extra (PAL 1,40–1,69)' },
  active_moderate: { label: 'Activa o moderada', hint: 'Te mueves bastante o entrenas a menudo (PAL 1,70–1,99)' },
  vigorous: { label: 'Vigorosa o muy activa', hint: 'Trabajo físico o mucho deporte (PAL 2,00–2,40)' },
};

export const DAILY_ACTIVITY: Record<DailyActivity, string> = {
  mostly_sitting: 'Casi siempre sentado',
  mixed: 'Mixta',
  mostly_standing: 'Mucho de pie / caminando',
  physical_work: 'Trabajo físico',
};

export const WEIGHT_GOAL: Record<WeightGoal, { label: string; emoji: string }> = {
  lose: { label: 'Perder peso', emoji: '📉' },
  maintain: { label: 'Mantener', emoji: '➖' },
  gain: { label: 'Ganar peso', emoji: '📈' },
};

export const MEAL_TYPES: Record<MealType, string> = {
  breakfast: 'Desayuno',
  main_meal: 'Comida principal',
  dinner: 'Cena',
  snack: 'Snack',
  pre_workout: 'Pre-entreno',
  post_workout: 'Post-entreno',
  other: 'Otra',
};

export const CATEGORIES: Record<string, { label: string; emoji: string }> = {
  cereals_grains: { label: 'Cereales y granos', emoji: '🌾' },
  potatoes_tubers: { label: 'Patatas y tubérculos', emoji: '🥔' },
  legumes: { label: 'Legumbres', emoji: '🫘' },
  meat_poultry: { label: 'Carne y aves', emoji: '🍗' },
  fish_seafood: { label: 'Pescado y marisco', emoji: '🐟' },
  eggs: { label: 'Huevos', emoji: '🥚' },
  dairy: { label: 'Lácteos', emoji: '🧀' },
  plant_proteins: { label: 'Proteínas vegetales', emoji: '🌱' },
  vegetables: { label: 'Verduras', emoji: '🥦' },
  fruit: { label: 'Fruta', emoji: '🍎' },
  nuts_seeds: { label: 'Frutos secos y semillas', emoji: '🌰' },
  oils_fats: { label: 'Aceites y grasas', emoji: '🫒' },
  sauces_condiments: { label: 'Salsas y condimentos', emoji: '🥫' },
};

export const PREFERENCES: Record<PreferenceLevel, { label: string; emoji: string; className: string }> = {
  love: { label: 'Me encanta', emoji: '😍', className: 'bg-accent text-white' },
  like: { label: 'Me gusta', emoji: '🙂', className: 'bg-brand text-white' },
  neutral: { label: 'Neutral', emoji: '😐', className: 'bg-line text-ink' },
  dislike: { label: 'No me gusta', emoji: '🙁', className: 'bg-warn-soft text-warn' },
  exclude: { label: 'Excluir', emoji: '🚫', className: 'bg-ink text-white' },
};

export const ALLERGENS: Record<Allergen, { label: string; emoji: string }> = {
  gluten_cereals: { label: 'Cereales con gluten', emoji: '🌾' },
  crustaceans: { label: 'Crustáceos', emoji: '🦐' },
  eggs: { label: 'Huevo', emoji: '🥚' },
  fish: { label: 'Pescado', emoji: '🐟' },
  peanuts: { label: 'Cacahuetes', emoji: '🥜' },
  soybeans: { label: 'Soja', emoji: '🫘' },
  milk: { label: 'Leche (incl. lactosa)', emoji: '🥛' },
  tree_nuts: { label: 'Frutos de cáscara', emoji: '🌰' },
  celery: { label: 'Apio', emoji: '🥬' },
  mustard: { label: 'Mostaza', emoji: '🟡' },
  sesame: { label: 'Sésamo', emoji: '⚪' },
  sulphites: { label: 'Sulfitos', emoji: '🍷' },
  lupin: { label: 'Altramuces', emoji: '🌼' },
  molluscs: { label: 'Moluscos', emoji: '🦪' },
};

export const PATTERNS: Record<DietaryPattern, { label: string; hint: string; emoji: string }> = {
  omnivore: { label: 'Omnívoro', hint: 'Sin exclusiones por patrón', emoji: '🍽️' },
  vegetarian: { label: 'Vegetariano', hint: 'Sin carne ni pescado', emoji: '🥚' },
  vegan: { label: 'Vegano', hint: 'Sin productos de origen animal', emoji: '🌱' },
  pescatarian: { label: 'Pescetariano', hint: 'Sin carne; con pescado', emoji: '🐟' },
  other: { label: 'Otro', hint: 'Descríbelo tú', emoji: '✏️' },
};

export const SEVERITY: Record<Severity, string> = { mild: 'Leve', moderate: 'Moderada', severe: 'Grave' };

export const PREP_TIME: Record<PrepTime, { label: string; emoji: string }> = {
  no_cooking: { label: 'Sin cocinar', emoji: '🥪' },
  under10: { label: 'Menos de 10 min', emoji: '⚡' },
  from10_to20: { label: '10–20 min', emoji: '⏱️' },
  from20_to40: { label: '20–40 min', emoji: '🍳' },
  over40: { label: 'Más de 40 min', emoji: '🍲' },
};

export const METHODS: Record<CookingMethod, string> = {
  raw: 'En crudo', grill: 'Plancha / parrilla', oven: 'Horno', boil: 'Hervido', steam: 'Vapor', saute: 'Salteado',
  air_fryer: 'Airfryer', microwave: 'Microondas', stew: 'Guiso', pressure_cook: 'Olla exprés', slow_cook: 'Cocción lenta', fry: 'Fritura',
};

export const EQUIPMENT: Record<Equipment, string> = {
  hob: 'Fuegos / vitro', oven: 'Horno', microwave: 'Microondas', air_fryer: 'Airfryer', grill_pan: 'Plancha',
  blender: 'Batidora', food_processor: 'Robot de cocina', pressure_cooker: 'Olla exprés', slow_cooker: 'Olla lenta',
  steamer: 'Vaporera', kitchen_scale: 'Báscula de cocina', meal_prep_containers: 'Táperes',
};

export const SOURCES: Record<string, string> = {
  MSJ1990: 'Mifflin et al., Am J Clin Nutr 1990',
  JAG2017: 'Jäger et al., posicionamiento ISSN sobre proteína, 2017',
  FAO2004: 'FAO/OMS/UNU, Human energy requirements, 2004',
  MOR2018: 'Morton et al., Br J Sports Med 2018',
  EFSA2012: 'EFSA, valores de referencia de proteína, 2012',
  EFSA2010: 'EFSA, valores de referencia de HC, fibra y grasa, 2010',
  WHO2026: 'OMS, Healthy diet (nota descriptiva), 2026',
  'EU1169-XIV': 'Reglamento (UE) 1169/2011, anexo XIV',
  'EU1169-II': 'Reglamento (UE) 1169/2011, anexo II',
};
