// Seguimiento nutricional (Fase 9): tipos espejo de `domain::tracking` / `db::tracking_repo` y
// cliente IPC. El frontend no calcula nutrición: totales, medias y tendencias llegan del backend.
import { invoke } from '@tauri-apps/api/core';
import { z } from 'zod';
import type { CulinaryRole, QuantityInput, RoleShare, Total, TotalStatus } from './engine';
import type { PlanMetric } from './planner';

export type IntakeSource = 'plan' | 'saved_meal' | 'built' | 'food';
export type ValueKind = 'consumed' | 'estimated' | 'imported';
export type ItemChange = 'as_planned' | 'quantity' | 'substituted' | 'added' | 'removed' | 'none';
export type PlanState = 'completed' | 'skipped' | 'pending' | 'upcoming';
export type FoodGroup = 'vegetables' | 'fruit' | 'whole_grains' | 'legumes' | 'protein_sources' | 'added_fats';
export type Period = 'days7' | 'days30' | 'days90' | 'months6' | 'year1' | 'all';
export type MeasurementKind = 'weight' | 'waist' | 'hip' | 'chest' | 'arm' | 'thigh' | 'neck' | 'other';

export interface LogItem {
  foodId: string;
  quantity: QuantityInput;
  role?: CulinaryRole | null;
  allocation?: RoleShare[];
  locked?: boolean;
  plannedPosition?: number | null;
}
export interface PlannedItem { foodId: string; foodName: string; edible: number }
export interface LogDraft {
  source: IntakeSource;
  label: string;
  mealId: number | null;
  versionId: number | null;
  servings: number | null;
  planEntryId: number | null;
  date: string | null;
  slotPosition: number | null;
  slotName: string | null;
  timeHhmm: string | null;
  items: LogItem[];
  itemNames: string[];
  planned: PlannedItem[];
  intakeId: number | null;
  valueKind: ValueKind | null;
}
export interface LogInput {
  source: IntakeSource;
  valueKind: ValueKind;
  date?: string | null;
  timeHhmm?: string | null;
  slotPosition?: number | null;
  planEntryId?: number | null;
  mealId?: number | null;
  servings?: number | null;
  mealVersionId?: number | null;
  label?: string | null;
  items?: LogItem[] | null;
  note?: string | null;
  saveAsMeal?: string | null;
}

export interface ItemFact {
  foodId: string;
  foodName: string;
  role: CulinaryRole | null;
  edible: number;
  per100ml: boolean;
  wholeGrain: boolean | null;
  change: ItemChange;
  plannedPosition: number | null;
  plannedFoodId: string | null;
  plannedFoodName: string | null;
  plannedEdible: number | null;
}
export interface MetricRow {
  metric: PlanMetric;
  unit: string;
  target: number | null;
  consumed: Total;
  estimated: Total;
  imported: Total;
  registered: Total;
  planned: Total;
  pending: Total;
  pct: number | null;
  provisional: boolean;
}
export interface MacroRow { grams: Total; kcal: number | null; pct: number | null }
export interface MacroSplit { protein: MacroRow; carbohydrate: MacroRow; fat: MacroRow; denominatorKcal: number; complete: boolean }
export interface NamedFood { foodId: string; name: string }
export interface GroupTracking {
  measure: string;
  groups: { group: FoodGroup; grams: number }[];
  unclassifiedCarbG: number;
  unclassifiedCarbFoods: NamedFood[];
  volumeItems: number;
}
export interface MicroRow {
  code: string;
  unit: string;
  value: number | null;
  status: TotalStatus;
  itemsWithData: number;
  items: number;
  target: number | null;
  pct: number | null;
  pctLowerBound: boolean;
}
export interface PlanBrief { entryId: number; slotPosition: number; slotName: string; timeHhmm: string; mealName: string; state: PlanState; plannedKcal: number | null }
export interface IntakeBrief {
  id: number;
  timeHhmm: string;
  slotPosition: number | null;
  slotName: string | null;
  label: string;
  source: IntakeSource;
  valueKind: ValueKind;
  legacy: boolean;
  planEntryId: number | null;
  mealId: number | null;
  kcal: number | null;
  kcalStatus: TotalStatus;
  items: ItemFact[];
}
export interface DayReport {
  date: string;
  complete: boolean;
  openSlots: number[];
  rows: MetricRow[];
  macros: MacroSplit;
  groups: GroupTracking;
  micronutrients: MicroRow[];
  plan: PlanBrief[];
  entries: IntakeBrief[];
  hasEstimated: boolean;
}
export interface NoteView { id: number; entryId: number | null; text: string; createdAt: string }
export interface SlotBrief { position: number; name: string; timeHhmm: string }
export interface TrackingDay { report: DayReport; notes: NoteView[]; slots: SlotBrief[]; hasTargets: boolean }

export interface MetricValue { value: number | null; partial: boolean }
export interface DayPoint { date: string; hasLog: boolean; complete: boolean; hasEstimated: boolean; registered: MetricValue[]; targets: (number | null)[] }
export interface BucketAverage { key: string; daysInRange: number; daysLogged: number; daysIncomplete: number; averages: (number | null)[]; partial: boolean[] }
export interface TrendPoint { date: string; energyKcal: number | null; energySma7: number | null; proteinG: number | null; proteinSma7: number | null }
export interface Adherence { metric: PlanMetric; daysEvaluated: number; daysWithin: number; daysUnder: number; daysOver: number; pctWithin: number | null }
export interface CountRow { key: string; label: string; count: number }
export interface Analytics {
  period: Period;
  from: string;
  to: string;
  days: DayPoint[];
  daysLogged: number;
  daysIncomplete: number;
  weekly: BucketAverage[];
  monthly: BucketAverage[];
  trend: TrendPoint[];
  adherence: Adherence[];
  tolerancePct: number;
  slotFrequency: CountRow[];
  favoriteMeals: CountRow[];
  variety: { weekStart: string; distinctFoods: number }[];
}

export interface CompareMetric { metric: PlanMetric; unit: string; planned: number | null; plannedPartial: boolean; registered: number | null; registeredPartial: boolean }
export interface MealCounts { planned: number; consumed: number; skipped: number; pending: number; unplanned: number }
export interface IngredientChangeRow {
  date: string;
  entryId: number;
  meal: string;
  change: ItemChange;
  plannedFood: string | null;
  actualFood: string | null;
  plannedG: number | null;
  actualG: number | null;
}
export interface PlanVsActual {
  from: string;
  to: string;
  days: { date: string; metrics: CompareMetric[]; meals: MealCounts }[];
  totals: CompareMetric[];
  meals: MealCounts;
  changes: IngredientChangeRow[];
}

export interface MeasurementInput { date: string; kind: MeasurementKind; label?: string | null; value: number; note?: string | null }
export interface Measurement { id: number; date: string; kind: MeasurementKind; label: string | null; value: number; unit: string; note: string | null; createdAt: string; voided: boolean }
export interface MeasurementSeries { kind: MeasurementKind; label: string | null; unit: string; points: { date: string; value: number; sma7: number | null }[] }
export interface BodyView { measurements: Measurement[]; series: MeasurementSeries[]; notice: string }

export const trackingApi = {
  day: (date: string, nowHhmm: string | null) => invoke<TrackingDay>('get_tracking_day', { date, nowHhmm }),
  draft: (request: { planEntryId?: number | null; mealId?: number | null; servings?: number | null }) =>
    invoke<LogDraft>('get_log_draft', { request }),
  intakeDraft: (id: number) => invoke<LogDraft>('get_intake_draft', { id }),
  log: (input: LogInput) => invoke<number>('log_intake', { input }),
  correct: (id: number, input: LogInput) => invoke<number>('correct_intake', { id, input }),
  void: (id: number, reason: string | null = null) => invoke<void>('void_intake', { id, reason }),
  addNote: (note: { entryId?: number | null; date?: string | null; text: string }) => invoke<number>('add_intake_note', { note }),
  analytics: (period: Period, today: string) => invoke<Analytics>('get_nutrition_analytics', { period, today }),
  planVsActual: (from: string, to: string) => invoke<PlanVsActual>('get_plan_vs_actual', { from, to }),
  addMeasurement: (measurement: MeasurementInput) => invoke<number>('add_body_measurement', { measurement }),
  voidMeasurement: (id: number) => invoke<void>('void_body_measurement', { id }),
  measurements: (period: Period, today: string) => invoke<BodyView>('list_body_measurements', { period, today }),
  setWholeGrain: (foodId: string, on: boolean) => invoke<void>('set_whole_grain', { foodId, on }),
  wholeGrain: () => invoke<NamedFood[]>('list_whole_grain'),
};

export const tk = {
  all: ['tracking'] as const,
  day: (date: string) => ['tracking', 'day', date] as const,
  analytics: (period: Period, today: string) => ['tracking', 'analytics', period, today] as const,
  compare: (from: string, to: string) => ['tracking', 'compare', from, to] as const,
  body: (period: Period, today: string) => ['tracking', 'body', period, today] as const,
};

// Validación de formularios (el backend vuelve a validar).
export const measurementSchema = z
  .object({
    date: z.string().regex(/^\d{4}-\d{2}-\d{2}$/),
    kind: z.enum(['weight', 'waist', 'hip', 'chest', 'arm', 'thigh', 'neck', 'other']),
    label: z.string().trim().max(40).nullable().optional(),
    value: z.number().positive(),
    note: z.string().max(500).nullable().optional(),
  })
  .superRefine((m, ctx) => {
    const [lo, hi] = m.kind === 'weight' ? [30, 300] : m.kind === 'waist' ? [40, 200] : [10, 300];
    if (m.value < lo || m.value > hi) ctx.addIssue({ code: 'custom', path: ['value'], message: `Entre ${lo} y ${hi} ${m.kind === 'weight' ? 'kg' : 'cm'}.` });
    if (m.kind === 'other' && !m.label) ctx.addIssue({ code: 'custom', path: ['label'], message: 'Indica qué medida es.' });
  });
export const timeSchema = z.string().regex(/^([01]\d|2[0-3]):[0-5]\d$/, 'Hora HH:MM');

export const SOURCE_LABEL: Record<IntakeSource, string> = { plan: 'Del plan', saved_meal: 'Comida guardada', built: 'Construida', food: 'Alimento' };
export const VALUE_KIND_LABEL: Record<ValueKind, string> = { consumed: 'Consumido (pesado)', estimated: 'Estimado', imported: 'Importado' };
export const CHANGE_LABEL: Record<ItemChange, string> = {
  as_planned: 'Como en el plan',
  quantity: 'Cantidad cambiada',
  substituted: 'Sustituido',
  added: 'Añadido',
  removed: 'Quitado',
  none: '',
};
export const PLAN_STATE_LABEL: Record<PlanState, string> = { completed: 'Registrada', skipped: 'Omitida', pending: 'Sin registrar', upcoming: 'Próxima' };
export const GROUP_LABEL: Record<FoodGroup, string> = {
  vegetables: 'Verdura',
  fruit: 'Fruta',
  whole_grains: 'Cereales integrales',
  legumes: 'Legumbres / mixtos',
  protein_sources: 'Fuentes de proteína',
  added_fats: 'Grasas añadidas',
};
export const PERIOD_LABEL: Record<Period, string> = { days7: '7 días', days30: '30 días', days90: '90 días', months6: '6 meses', year1: '1 año', all: 'Todo' };
export const MEASUREMENT_LABEL: Record<MeasurementKind, string> = {
  weight: 'Peso',
  waist: 'Cintura',
  hip: 'Cadera',
  chest: 'Pecho',
  arm: 'Brazo',
  thigh: 'Muslo',
  neck: 'Cuello',
  other: 'Otra medida',
};
export const MICRO_LABEL: Record<string, string> = {
  fiber: 'Fibra',
  calcium: 'Calcio',
  iron: 'Hierro',
  magnesium: 'Magnesio',
  potassium: 'Potasio',
  zinc: 'Zinc',
  selenium: 'Selenio',
  iodine: 'Yodo',
  vitamin_a: 'Vitamina A',
  vitamin_c: 'Vitamina C',
  vitamin_d: 'Vitamina D',
  vitamin_e: 'Vitamina E',
  vitamin_k: 'Vitamina K',
  thiamin: 'B1 (tiamina)',
  riboflavin: 'B2 (riboflavina)',
  niacin: 'B3 (niacina)',
  pantothenic_acid: 'B5 (ác. pantoténico)',
  vitamin_b6: 'B6',
  biotin: 'B8 (biotina)',
  folate: 'B9 (folato)',
  vitamin_b12: 'B12',
};

/** Hora local actual HH:MM (solo para marcar comidas «próximas»). */
export function nowHhmm(d = new Date()): string {
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
}
