// Compra, despensa, costes y batch cooking (Fase 8): tipos espejo de `db::shopping_repo`,
// `db::prep_repo` y `domain::{shopping,prep}`, cliente IPC y validación de formularios con Zod.
// El frontend no calcula cantidades ni costes: llegan calculados del backend.
import { invoke } from '@tauri-apps/api/core';
import { z } from 'zod';

export type ShoppingGroup = 'vegetables' | 'fruit' | 'meat_poultry' | 'fish_seafood' | 'dairy' | 'grains' | 'legumes' | 'oils_fats' | 'other';
export const GROUPS: ShoppingGroup[] = ['vegetables', 'fruit', 'meat_poultry', 'fish_seafood', 'dairy', 'grains', 'legumes', 'oils_fats', 'other'];
export const GROUP_LABEL: Record<ShoppingGroup, string> = {
  vegetables: 'Verduras', fruit: 'Fruta', meat_poultry: 'Carne y aves', fish_seafood: 'Pescado y marisco', dairy: 'Lácteos',
  grains: 'Cereales', legumes: 'Legumbres', oils_fats: 'Aceites y grasas', other: 'Otros',
};
export type Measure = 'as_purchased' | 'raw_edible' | 'cooked_edible' | 'as_weighed' | 'ml' | 'free';
export const MEASURE_LABEL: Record<Measure, string> = {
  as_purchased: 'peso en compra', raw_edible: 'parte comestible', cooked_edible: 'cocinado', as_weighed: 'tal como se pesó', ml: 'volumen', free: 'unidad libre',
};
export const MEASURE_HINT: Record<Measure, string> = {
  as_purchased: 'Incluye la parte no comestible según el % comestible del registro.',
  raw_edible: 'Solo la parte comestible: el registro no da % de desperdicio, compra algo más si el alimento tiene piel o hueso.',
  cooked_edible: 'Peso cocinado: falta el rendimiento de cocción para pasarlo a crudo.',
  as_weighed: 'Tal como se pesó en la comida (p. ej. escurrido o peso neto de etiqueta).',
  ml: 'Volumen.',
  free: 'Unidad libre añadida a mano.',
};
export type DisplayUnit = 'g' | 'kg' | 'ml' | 'l';
export type ItemStatus = 'need' | 'available' | 'purchased' | 'used';
export const STATUS_LABEL: Record<ItemStatus, string> = { need: 'Por comprar', available: 'Ya disponible', purchased: 'Comprada', used: 'Usada' };
export type PantryStock = { kind: 'none' } | { kind: 'unknown' } | { kind: 'quantity'; qty: number };
export type PricePer = 'kg' | 'l';
export type PriceSource = 'price_history' | 'preferences';
export const PRICE_SOURCE_LABEL: Record<PriceSource, string> = { price_history: 'tu precio', preferences: 'precio de Preferencias' };

export type PlanScope =
  | { kind: 'day'; date: string }
  | { kind: 'week'; date: string }
  | { kind: 'entries'; ids: number[] }
  | { kind: 'plan'; from?: string | null };

export interface UseOrigin { entryId: number; date: string; slotName: string; mealName: string; factor: number }
export interface PurchaseStep { note: string; origin: string }
export interface PurchaseUse { origin: UseOrigin; measure: Measure; qty: number; steps: PurchaseStep[]; warning: string | null }
export interface Remaining { needed: number | null; fromPantry: number; toBuy: number | null; pantryNotApplied: boolean }
export interface PriceView { value: number; per: PricePer; currency: string; source: PriceSource; sourceNote: string | null; recordedOn: string | null }
export interface CostSum { value: number; priced: number; total: number; currency: string | null; mixedCurrency: boolean }

export interface ItemView {
  id: number;
  foodId: string | null;
  label: string;
  /** Nombre corto (receta o concepto) para la lista sencilla. */
  shortName: string | null;
  emoji: string | null;
  group: ShoppingGroup;
  measure: Measure;
  requiredQty: number | null;
  manualQty: number | null;
  freeUnit: string | null;
  uses: number;
  useDetails: PurchaseUse[];
  warnings: string[];
  status: ItemStatus;
  purchasedQty: number | null;
  checked: boolean;
  removed: boolean;
  origin: 'plan' | 'manual';
  notes: string | null;
  pantry: PantryStock;
  remaining: Remaining;
  preferredUnit: DisplayUnit | null;
  displayQty: number | null;
  displayUnit: string;
  price: PriceView | null;
  cost: number | null;
}
export interface ListView {
  id: number;
  name: string;
  scope: string;
  dateFrom: string | null;
  dateTo: string | null;
  favorite: boolean;
  archived: boolean;
  sourceListId: number | null;
  createdAt: string;
  updatedAt: string;
  sourceEntries: number;
  currency: string;
  items: ItemView[];
  cost: CostSum;
}
export interface ListSummary {
  id: number; name: string; scope: string; dateFrom: string | null; dateTo: string | null; favorite: boolean; archived: boolean;
  items: number; pending: number; createdAt: string;
}
export interface RefreshChange {
  itemId: number | null; foodId: string; label: string; measure: Measure; oldQty: number | null; newQty: number | null; oldUses: number; newUses: number;
}
export interface RefreshPreview { listId: number; entries: number; added: RefreshChange[]; changed: RefreshChange[]; gone: RefreshChange[] }
export interface ManualItemInput { foodId?: string | null; label?: string | null; qty?: number | null; measure?: Measure | null; freeUnit?: string | null; group?: ShoppingGroup | null }
export interface PriceInput { foodId: string; price: number; per: PricePer; currency?: string | null; sourceNote?: string | null; recordedOn?: string | null }
export interface PriceRow { id: number; foodId: string; price: number; per: PricePer; currency: string; sourceNote: string | null; recordedOn: string }
export interface PantryMovementView { id: number; foodId: string; foodName: string; deltaG: number; kind: 'purchase' | 'use' | 'adjust'; createdAt: string }
export interface EntryCost { entryId: number; slotName: string; mealName: string; cost: CostSum }
export interface DayCost { date: string; cost: CostSum; entries: EntryCost[] }
export interface PlanCost { from: string; to: string; days: DayCost[]; total: CostSum; currency: string }
export interface MealCostComparison {
  mealId: number; mealName: string; versionNo: number; cost: CostSum; perServing: number | null; per100Kcal: number | null; per10gProtein: number | null;
}
export type ExportFormat = 'markdown' | 'csv';

// ── Batch cooking y seguridad ──────────────────────────────────────────────
export type PrepMethod = 'boiled' | 'roasted' | 'grilled' | 'fried' | 'cooked' | 'sauce' | 'unspecified';
export const METHOD_LABEL: Record<PrepMethod, string> = {
  boiled: 'Hervido', roasted: 'Asado / horno', grilled: 'A la plancha / parrilla', fried: 'Frito', cooked: 'Cocinado', sauce: 'Salsas y aliños', unspecified: 'Cocinar (método sin indicar)',
};
export type Storage = 'fridge' | 'freezer' | 'pantry' | 'other';
export const STORAGE_LABEL: Record<Storage, string> = { fridge: 'Nevera', freezer: 'Congelador', pantry: 'Despensa', other: 'Otro' };
export interface BatchUse { origin: UseOrigin; cookedG: number | null; rawG: number | null }
export interface BatchTask {
  key: string; foodId: string; label: string; category: string | null; method: PrepMethod; cookedG: number | null; rawG: number | null;
  rawPartial: boolean; cookedPartial: boolean; minutes: number | null; uses: BatchUse[]; guidanceId: string | null;
}
export interface MethodGroup { method: PrepMethod; tasks: BatchTask[]; minutes: number; withoutMinutes: number }
export interface BatchPlan { entries: number; groups: MethodGroup[] }
export interface BatchMealRef { planEntryId: number | null; mealId: number | null; label: string }
export interface BatchInput {
  foodId: string | null; label: string; method: PrepMethod; preparedOn: string; quantityG: number; storage: Storage;
  expiresOn: string | null; guidanceId: string | null; notes: string | null; meals: BatchMealRef[];
}
export type BatchEventKind = 'consumed' | 'discarded' | 'note';
export interface BatchEvent { id: number; kind: BatchEventKind; note: string | null; createdAt: string }
export interface BatchView extends Omit<BatchInput, 'meals'> { id: number; createdAt: string; meals: BatchMealRef[]; events: BatchEvent[]; active: boolean }
export interface SafetySource { id: string; name: string; publisher: string; url: string; retrievedOn: string }
export interface GuidanceEntry { id: string; titleEs: string; categories: string[]; fridge: string | null; freezer: string | null; handling: string[]; sourceId: string }
export interface SafetyGuide {
  version: string; note: string; sources: SafetySource[];
  conditions: { fridge: string; freezer: string; sourceIds: string[] };
  general: { text: string; sourceId: string }[];
  entries: GuidanceEntry[];
}

export const shoppingApi = {
  generate: (scope: PlanScope, name: string | null = null) => invoke<number>('generate_shopping_list', { input: { scope, name } }),
  lists: () => invoke<ListSummary[]>('list_shopping_lists'),
  get: (id: number) => invoke<ListView>('get_shopping_list', { id }),
  addItem: (listId: number, item: ManualItemInput) => invoke<number>('add_shopping_item', { listId, item }),
  setQty: (id: number, qty: number | null) => invoke<void>('set_shopping_item_qty', { id, qty }),
  setChecked: (id: number, checked: boolean) => invoke<void>('set_shopping_item_checked', { id, checked }),
  setRemoved: (id: number, removed: boolean) => invoke<void>('set_shopping_item_removed', { id, removed }),
  setStatus: (id: number, status: ItemStatus, qty: number | null, updatePantry: boolean) =>
    invoke<void>('set_shopping_item_status', { id, input: { status, qty, updatePantry } }),
  rename: (id: number, name: string) => invoke<void>('rename_shopping_list', { id, name }),
  setFlags: (id: number, flags: { favorite?: boolean; archived?: boolean }) =>
    invoke<void>('set_shopping_list_flags', { id, favorite: flags.favorite ?? null, archived: flags.archived ?? null }),
  copy: (id: number, name: string | null = null) => invoke<number>('copy_shopping_list', { id, name }),
  previewRefresh: (id: number) => invoke<RefreshPreview>('preview_shopping_refresh', { id }),
  applyRefresh: (id: number) => invoke<RefreshPreview>('apply_shopping_refresh', { id }),
  text: (id: number, format: ExportFormat) => invoke<string>('shopping_list_text', { id, format }),
  exportFile: (id: number, format: ExportFormat) => invoke<string | null>('export_shopping_list', { id, format }),
  addPrice: (input: PriceInput) => invoke<number>('add_food_price', { input }),
  prices: (foodId: string | null = null) => invoke<PriceRow[]>('list_food_prices', { foodId }),
  currency: () => invoke<string>('get_shopping_currency'),
  setCurrency: (currency: string) => invoke<string>('set_shopping_currency', { currency }),
  setFoodPref: (foodId: string, group: ShoppingGroup | null, preferredUnit: DisplayUnit | null) =>
    invoke<void>('set_food_shopping_pref', { pref: { foodId, group, preferredUnit } }),
  movements: (limit = 100) => invoke<PantryMovementView[]>('list_pantry_movements', { limit }),
  planCost: (scope: PlanScope) => invoke<PlanCost>('get_plan_cost', { scope }),
  compareMeals: (mealIds: number[]) => invoke<MealCostComparison[]>('compare_meal_costs', { mealIds }),
};

export const prepApi = {
  plan: (scope: PlanScope) => invoke<BatchPlan>('get_batch_plan', { scope }),
  record: (input: BatchInput) => invoke<number>('record_prep_batch', { input }),
  batches: (includeClosed: boolean) => invoke<BatchView[]>('list_prep_batches', { includeClosed }),
  addEvent: (batchId: number, kind: BatchEventKind, note: string | null = null) => invoke<number>('add_prep_batch_event', { batchId, kind, note }),
  guide: () => invoke<SafetyGuide>('get_food_safety_guide'),
};

export const shk = {
  all: ['shopping'] as const,
  lists: ['shopping', 'lists'] as const,
  list: (id: number) => ['shopping', 'list', id] as const,
  movements: ['shopping', 'movements'] as const,
  prices: (foodId: string | null) => ['shopping', 'prices', foodId] as const,
  planCost: (key: string) => ['shopping', 'plan-cost', key] as const,
  compare: (ids: number[]) => ['shopping', 'compare', ...ids] as const,
  prep: ['prep'] as const,
  batchPlan: (key: string) => ['prep', 'plan', key] as const,
  batches: (all: boolean) => ['prep', 'batches', all] as const,
  guide: ['prep', 'guide'] as const,
};

// ── Formularios ────────────────────────────────────────────────────────────
const isoDay = z.string().regex(/^\d{4}-\d{2}-\d{2}$/, 'Fecha AAAA-MM-DD.');
export const manualItemSchema = z.object({
  label: z.string().trim().min(1, 'Escribe el nombre del producto.').max(120),
  qty: z.number().min(0).max(1_000_000).nullable(),
  freeUnit: z.string().trim().max(20).nullable(),
  group: z.enum(GROUPS as [ShoppingGroup, ...ShoppingGroup[]]),
});
export const priceSchema = z.object({
  price: z.number({ message: 'Introduce un precio.' }).positive('El precio debe ser mayor que 0.').max(100_000),
  per: z.enum(['kg', 'l']),
  sourceNote: z.string().trim().max(120).nullable(),
});
export const batchSchema = z
  .object({
    label: z.string().trim().min(1, 'Escribe qué has preparado.').max(120),
    preparedOn: isoDay,
    quantityG: z.number({ message: 'Introduce la cantidad.' }).positive('La cantidad debe ser mayor que 0.').max(100_000),
    expiresOn: isoDay.nullable(),
  })
  .refine((b) => b.expiresOn == null || b.expiresOn >= b.preparedOn, { message: 'La caducidad no puede ser anterior a la preparación.', path: ['expiresOn'] });

/** Número para mostrar con coma decimal (solo presentación). */
export function qtyText(v: number | null | undefined, unit: string, digits = 1): string {
  if (v == null || !Number.isFinite(v)) return '—';
  const r = Math.round(v * 10 ** digits) / 10 ** digits;
  return `${r.toLocaleString('es-ES', { maximumFractionDigits: digits })}${unit ? ` ${unit}` : ''}`;
}
export function money(v: number, currency: string | null): string {
  return `${v.toLocaleString('es-ES', { minimumFractionDigits: 2, maximumFractionDigits: 2 })} ${currency ?? ''}`.trim();
}
export function costText(c: CostSum): string {
  if (c.total === 0) return 'Sin productos que valorar';
  if (c.priced === 0) return 'Sin precios';
  const base = `≈ ${money(c.value, c.currency)} (estimación)`;
  const flags = [c.priced < c.total ? `parcial: ${c.priced} de ${c.total} con precio` : null, c.mixedCurrency ? 'varias monedas' : null].filter(Boolean);
  return flags.length ? `${base} · ${flags.join(' · ')}` : base;
}
