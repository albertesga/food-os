import { create } from 'zustand';
import type { CulinaryRole, QuantityInput } from '@/lib/engine';
import type { FoodSummary, PreparationState } from '@/lib/foodDb';
import type { MealDetail, MealDraft, MealTarget, PlateFormat, TargetMetric, TargetPriority } from '@/lib/meals';
import { suggestRole } from './roles';

/** Ingrediente del borrador + datos de presentación del registro (nombre, categoría…). */
export interface DraftItem {
  key: string;
  food: Pick<FoodSummary, 'id' | 'name' | 'preparationState' | 'basis' | 'category' | 'foodGroup' | 'sourceName'>;
  quantity: QuantityInput;
  role: CulinaryRole | null;
  /** El rol lo propuso FOOD OS a partir de la categoría o grupo de la fuente (el usuario puede cambiarlo). */
  roleSuggested: boolean;
  locked: boolean;
}

interface Saved { id: number; versionNo: number; name: string }

interface BuilderState {
  items: DraftItem[];
  format: PlateFormat;
  servings: number;
  targets: MealTarget[];
  marginPct: number;
  name: string;
  notes: string;
  instructions: string;
  tags: string[];
  saved: Saved | null;
  addFood: (food: DraftItem['food'], quantity?: QuantityInput) => void;
  remove: (key: string) => void;
  /** Sustituye el alimento de un ingrediente con la cantidad que elija el usuario. */
  replace: (key: string, food: DraftItem['food'], quantity: QuantityInput) => void;
  setQuantity: (key: string, q: Partial<QuantityInput>) => void;
  setRole: (key: string, role: CulinaryRole | null) => void;
  toggleLock: (key: string) => void;
  setFormat: (f: PlateFormat) => void;
  setServings: (n: number) => void;
  setTarget: (metric: TargetMetric, value: number | null, priority?: TargetPriority) => void;
  setTargets: (t: MealTarget[]) => void;
  setMargin: (m: number) => void;
  setMeta: (m: Partial<Pick<BuilderState, 'name' | 'notes' | 'instructions' | 'tags'>>) => void;
  loadMeal: (m: MealDetail, foods: Record<string, DraftItem['food']>) => void;
  markSaved: (m: MealDetail) => void;
  /** Nuevo borrador desde el generador (comida nueva, sin guardar). */
  loadDraft: (d: MealDraft, foods: Record<string, DraftItem['food']>) => void;
  /** Aplica una propuesta de «Optimizar esta comida» confirmada por el usuario (conserva nombre y versión). */
  applyProposal: (d: MealDraft, foods: Record<string, DraftItem['food']>) => void;
  reset: () => void;
}

let seq = 0;
const newKey = () => `i${++seq}`;

const placeholder = (id: string): DraftItem['food'] => ({ id, name: id, preparationState: 'unspecified' as PreparationState, basis: 'per_100g', category: null, foodGroup: null, sourceName: '' });

const itemsFrom = (d: MealDraft, foods: Record<string, DraftItem['food']>, keys: string[] = []): DraftItem[] =>
  d.ingredients.map((i, k) => ({
    key: keys[k] ?? newKey(),
    food: foods[i.foodId] ?? placeholder(i.foodId),
    quantity: i.quantity,
    role: i.role ?? null,
    roleSuggested: false,
    locked: i.locked,
  }));

const initial = {
  items: [] as DraftItem[],
  format: 'bowl' as PlateFormat,
  servings: 1,
  targets: [] as MealTarget[],
  marginPct: 5,
  name: '',
  notes: '',
  instructions: '',
  tags: [] as string[],
  saved: null as Saved | null,
};

export const grams = (amount: number): QuantityInput => ({ amount, unit: 'g', measuredAs: 'edible' });

export const useBuilder = create<BuilderState>()((set) => ({
  ...initial,
  addFood: (food, quantity = grams(100)) =>
    set((s) => {
      const role = suggestRole(food);
      return { items: [...s.items, { key: newKey(), food, quantity, role, roleSuggested: role != null, locked: false }] };
    }),
  remove: (key) => set((s) => ({ items: s.items.filter((i) => i.key !== key || i.locked) })),
  replace: (key, food, quantity) =>
    set((s) => ({ items: s.items.map((i) => (i.key === key && !i.locked ? { ...i, food, quantity } : i)) })),
  setQuantity: (key, q) =>
    set((s) => ({ items: s.items.map((i) => (i.key === key && !i.locked ? { ...i, quantity: { ...i.quantity, ...q } } : i)) })),
  setRole: (key, role) => set((s) => ({ items: s.items.map((i) => (i.key === key ? { ...i, role, roleSuggested: false } : i)) })),
  toggleLock: (key) => set((s) => ({ items: s.items.map((i) => (i.key === key ? { ...i, locked: !i.locked } : i)) })),
  setFormat: (format) => set({ format }),
  setServings: (servings) => set({ servings }),
  setTarget: (metric, value, priority) =>
    set((s) => {
      const prev = s.targets.find((t) => t.metric === metric);
      const rest = s.targets.filter((t) => t.metric !== metric);
      if (value == null || !(value > 0)) return { targets: rest };
      return { targets: [...rest, { metric, value, priority: priority ?? prev?.priority ?? 'preference' }] };
    }),
  setTargets: (targets) => set({ targets }),
  setMargin: (marginPct) => set({ marginPct }),
  setMeta: (m) => set(m),
  loadMeal: (m, foods) =>
    set({
      ...initial,
      items: m.version.draft.ingredients.map((i) => ({
        key: newKey(),
        food: foods[i.foodId] ?? { id: i.foodId, name: i.foodId, preparationState: 'unspecified' as PreparationState, basis: 'per_100g', category: null, foodGroup: null, sourceName: '' },
        quantity: i.quantity,
        role: i.role ?? null,
        roleSuggested: false,
        locked: i.locked,
      })),
      format: m.version.draft.format,
      servings: m.version.draft.servings,
      targets: m.version.draft.targets,
      marginPct: m.version.draft.marginPct,
      name: m.name,
      notes: m.notes ?? '',
      instructions: m.instructions ?? '',
      tags: m.tags,
      saved: { id: m.id, versionNo: m.version.versionNo, name: m.name },
    }),
  markSaved: (m) => set({ saved: { id: m.id, versionNo: m.version.versionNo, name: m.name }, name: m.name, tags: m.tags }),
  loadDraft: (d, foods) =>
    set({ ...initial, items: itemsFrom(d, foods), format: d.format, servings: d.servings, targets: d.targets, marginPct: d.marginPct }),
  applyProposal: (d, foods) =>
    set((s) => {
      // Conserva la clave de cada ingrediente que sigue siendo el mismo alimento en la misma posición.
      const keys = d.ingredients.map((i, k) => (s.items[k]?.food.id === i.foodId ? s.items[k].key : newKey()));
      const known = Object.fromEntries(s.items.map((i) => [i.food.id, i.food]));
      return { items: itemsFrom(d, { ...known, ...foods }, keys), targets: d.targets };
    }),
  reset: () => set(initial),
}));

/** Borrador tal como lo recibe el backend. */
export function toDraft(s: Pick<BuilderState, 'items' | 'format' | 'servings' | 'targets' | 'marginPct'>): MealDraft {
  return {
    format: s.format,
    servings: s.servings,
    marginPct: s.marginPct,
    targets: [...s.targets].sort((a, b) => a.metric.localeCompare(b.metric)),
    ingredients: s.items.map((i) => ({ foodId: i.food.id, quantity: i.quantity, role: i.role, allocation: [], locked: i.locked })),
  };
}
