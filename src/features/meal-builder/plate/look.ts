// Apariencia procedimental de un ingrediente: color y textura a partir del nombre, la categoría y el
// rol. Determinista (sin aleatoriedad global). Solo presentación.
import type { CulinaryRole } from '@/lib/engine';
import { normalize } from '@/lib/utils';

export type Texture =
  | 'grains' | 'pasta' | 'cubes' | 'slices' | 'florets' | 'leaves' | 'rounds' | 'egg' | 'beans' | 'wedges' | 'drizzle' | 'sprinkle' | 'chunks';

export interface Look { color: string; accent: string; texture: Texture }

/** [patrón del nombre normalizado, color, textura]. Inglés (USDA) y español. */
const KEYWORDS: [RegExp, string, Texture][] = [
  [/sweet potato|boniato/, '#e08a3c', 'cubes'],
  [/potato|patata/, '#e6c77e', 'cubes'],
  [/\brice\b|arroz/, '#f3ead3', 'grains'],
  [/quinoa|couscous|cuscus|bulgur/, '#e9dcbc', 'grains'],
  [/\boat|avena/, '#dcc59b', 'grains'],
  [/pasta|spaghetti|macaroni|noodle|fideo|espagueti|macarron/, '#f0d48a', 'pasta'],
  [/bread|\bpan\b|tortilla|pita/, '#d39a58', 'slices'],
  [/salmon/, '#f08a64', 'slices'],
  [/tuna|atun/, '#c4706a', 'slices'],
  [/chicken|pollo|turkey|pavo/, '#e9c49b', 'slices'],
  [/beef|ternera|vaca|steak|lamb|cordero/, '#8d4b36', 'slices'],
  [/pork|cerdo|ham\b|jamon/, '#dc9c86', 'slices'],
  [/shrimp|prawn|gamba|langostino/, '#f39c7a', 'wedges'],
  [/fish|pescado|merluza|\bcod\b|bacalao|hake|tilapia/, '#f1e9dd', 'slices'],
  [/eggplant|berenjena/, '#5b3a5e', 'cubes'],
  [/\begg|huevo/, '#fffaf0', 'egg'],
  [/tofu|tempeh/, '#f1e6c9', 'cubes'],
  [/cheese|queso/, '#f2cf73', 'cubes'],
  [/yogurt|yogur|milk|leche|kefir/, '#f7f3ea', 'chunks'],
  [/broccoli|brocoli|cauliflower|coliflor/, '#3f7d3a', 'florets'],
  [/spinach|espinaca|lettuce|lechuga|kale|arugula|rucula|cabbage|\bcol\b|chard|acelga|canonigo|mesclun|greens/, '#5f9b3e', 'leaves'],
  [/tomato|tomate/, '#d8452f', 'rounds'],
  [/cucumber|pepino/, '#8fbf5a', 'rounds'],
  [/zucchini|calabacin/, '#6f9a46', 'rounds'],
  [/carrot|zanahoria/, '#ee8a2a', 'rounds'],
  [/\bsalt\b|\bsal\b|pepper, black|pimienta|spice|especia|herb|hierba|oregano|perejil|parsley|basil|albahaca/, '#6d7a3a', 'sprinkle'],
  [/red pepper|pimiento rojo|peppers, sweet, red/, '#cc3b2b', 'wedges'],
  [/pepper|pimiento/, '#4f9a3a', 'wedges'],
  [/avocado|aguacate/, '#9bb64a', 'wedges'],
  [/\bcorn\b|maiz/, '#f2c94c', 'beans'],
  [/\bpeas?\b|guisante/, '#7fb34a', 'beans'],
  [/onion|cebolla/, '#d9b8d8', 'wedges'],
  [/mushroom|champinon|seta/, '#b9a189', 'wedges'],
  [/pumpkin|calabaza|squash/, '#e98b2f', 'cubes'],
  [/beet|remolacha/, '#8e2a4a', 'cubes'],
  [/chickpea|garbanzo/, '#d9b26f', 'beans'],
  [/lentil|lenteja/, '#a8703f', 'beans'],
  [/black bean|frijol negro/, '#33292c', 'beans'],
  [/bean|alubia|judia|frijol|edamame/, '#8a3f32', 'beans'],
  [/banana|platano/, '#f5d76e', 'rounds'],
  [/strawberr|fresa|raspberr|frambuesa/, '#d63c4a', 'beans'],
  [/blueberr|arandano/, '#4a4e8f', 'beans'],
  [/apple|manzana/, '#d04a3f', 'wedges'],
  [/orange|naranja|mandarin/, '#f39a2b', 'wedges'],
  [/mango|papaya|melon|pineapple|pina/, '#f5b335', 'cubes'],
  [/kiwi/, '#8db43c', 'rounds'],
  [/grape|uva/, '#7a3f6e', 'beans'],
  [/olive oil|aceite de oliva/, '#c9b037', 'drizzle'],
  [/\boil\b|aceite/, '#e3c54f', 'drizzle'],
  [/butter|mantequilla/, '#f3d77a', 'cubes'],
  [/almond|almendra|walnut|nuez|nueces|hazelnut|avellana|cashew|anacardo|peanut|cacahuete|pistach/, '#b07a4a', 'beans'],
  [/seed|semilla|sesame|sesamo|chia|lino|flax/, '#5a4a3a', 'sprinkle'],
  [/olive|aceituna/, '#5d6b2f', 'beans'],
  [/sauce|salsa|dressing|aliño|vinegar|vinagre|mustard|mostaza|honey|miel/, '#a0522d', 'drizzle'],
];

const BY_ROLE: Record<CulinaryRole | 'none', Look> = {
  carbohydrate: { color: '#e9cf8f', accent: '#c9a65c', texture: 'grains' },
  protein: { color: '#d08c63', accent: '#a5643f', texture: 'slices' },
  vegetable: { color: '#5e9b4c', accent: '#3d6f31', texture: 'chunks' },
  fruit: { color: '#e2694b', accent: '#b44a32', texture: 'wedges' },
  added_fat: { color: '#d8bd45', accent: '#b39a2a', texture: 'drizzle' },
  legume_mixed: { color: '#b7864e', accent: '#8b6234', texture: 'beans' },
  condiment: { color: '#a7623a', accent: '#7d4626', texture: 'sprinkle' },
  other: { color: '#b9b2a5', accent: '#8f887c', texture: 'chunks' },
  none: { color: '#c9c3b8', accent: '#9d968b', texture: 'chunks' },
};

export function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

/** PRNG mulberry32: misma semilla → misma secuencia. */
export function rng(seed: number): () => number {
  let a = seed || 1;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function shade(hex: string, f: number): string {
  const n = parseInt(hex.slice(1), 16);
  const ch = (v: number) => Math.max(0, Math.min(255, Math.round(f < 0 ? v * (1 + f) : v + (255 - v) * f)));
  const r = ch((n >> 16) & 255), g = ch((n >> 8) & 255), b = ch(n & 255);
  return `#${((r << 16) | (g << 8) | b).toString(16).padStart(6, '0')}`;
}

export function lookFor(name: string, role: CulinaryRole | null, seed: string): Look {
  const n = normalize(name);
  const hit = KEYWORDS.find(([re]) => re.test(n));
  if (hit) return { color: hit[1], accent: shade(hit[1], -0.28), texture: hit[2] };
  const base = BY_ROLE[role ?? 'none'];
  // Variación de tono determinista para distinguir ingredientes del mismo rol.
  const f = ((hash(seed) % 7) - 3) * 0.05;
  const color = shade(base.color, f);
  return { color, accent: shade(color, -0.28), texture: base.texture };
}

export { shade };
