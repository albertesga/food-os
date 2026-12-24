// Planificador (Fase 7): tipos espejo de `domain::planner` / `db::planner_repo` y cliente IPC.
// El frontend no calcula nutrición: los totales y comparaciones llegan calculados del backend.
import { invoke } from '@tauri-apps/api/core';
import { z } from 'zod';
import type { CulinaryRole, Total } from './engine';
import type { NutrientValues } from './types';

export type Activity = 'strength' | 'padel' | 'running' | 'rest' | 'other_sport';
export type EntryStatus = 'planned' | 'skipped' | 'completed';
export type EntryOrigin = 'manual' | 'template' | 'generated' | 'copy';
export type TemplateKind = 'day' | 'week';
export type DayCategory = 'general' | 'workday' | 'training' | 'rest';
export type PlanMetric = 'energy_kcal' | 'protein_g' | 'carbs_g' | 'fat_g' | 'fiber_g' | 'vegetables_g' | 'fruit_g';
export type AllocationState = 'under' | 'ok' | 'over' | 'no_target' | 'unknown';

export interface DayActivity { activity: Activity; label?: string | null }
export interface GroupGrams { role: CulinaryRole; grams: number }
export interface EntryValues { metrics: Total[]; composition: GroupGrams[] }
export interface SlotDef { position: number; name: string; timeHhmm: string; targets: NutrientValues }
export interface TargetAdjustment { activity: Activity; energyDeltaKcal: number | null; carbsDeltaG: number | null }
export interface DayTargets { base: NutrientValues; target: NutrientValues; adjustment: TargetAdjustment | null }
export interface AllocationRow {
  metric: PlanMetric;
  unit: string;
  planned: Total;
  target: number | null;
  baseTarget: number | null;
  delta: number | null;
  pct: number | null;
  state: AllocationState;
  partial: boolean;
  servings: number | null;
}
export interface DayTotals {
  date: string;
  plannedCount: number;
  completedCount: number;
  skippedCount: number;
  rows: AllocationRow[];
  targets: DayTargets;
}
export interface EntryView {
  id: number;
  date: string;
  slotPosition: number;
  sortOrder: number;
  slotName: string;
  timeHhmm: string;
  mealId: number;
  mealName: string;
  /** Receta de la biblioteca de la que se guardó la comida, si la hay. */
  recipeId: string | null;
  mealVersionId: number;
  versionNo: number;
  latestVersionNo: number;
  servings: number;
  status: EntryStatus;
  origin: EntryOrigin;
  logId: number | null;
  values: EntryValues;
  blockedFoods: string[];
}
export interface DayView { date: string; weekday: number; activities: DayActivity[]; entries: EntryView[]; totals: DayTotals }
export interface SlotTargetRow { metric: PlanMetric; daily: number | null; slotsSum: number | null; unallocated: number | null; state: AllocationState }

export interface TrainingRule { activity: Activity; energyDeltaKcal?: number | null; carbsDeltaG?: number | null }
export interface VarietyRules {
  repeatFavorites: boolean;
  maxRepeatsPerWeek: number | null;
  minFoodGroupsPerDay: number | null;
  rotateProtein: boolean;
  rotateVegetables: boolean;
  rotateCarbBase: boolean;
}
export interface CategoryTemplates { general: number | null; workday: number | null; training: number | null; rest: number | null }
export interface PlannerSettings {
  tolerancePct: number;
  fruitServingG: number | null;
  variety: VarietyRules;
  trainingRules: TrainingRule[];
  categoryTemplates: CategoryTemplates;
}
export interface PlanView { from: string; to: string; slots: SlotDef[]; days: DayView[]; slotTargets: SlotTargetRow[]; settings: PlannerSettings }

export type VarietyWarning =
  | { kind: 'repeated'; mealId: number; mealName: string; count: number; max: number }
  | { kind: 'fewGroups'; day: number; groups: number; min: number }
  | { kind: 'rotation'; day: number; role: CulinaryRole; foodId: string; foodName: string };

export interface MetricAverage {
  metric: PlanMetric;
  unit: string;
  average: number | null;
  daysCounted: number;
  partial: boolean;
  daysUnder: number;
  daysOk: number;
  daysOver: number;
  daysWithoutTarget: number;
}
export interface RepeatedFood { foodId: string; name: string; days: number; entries: number }
export interface PrepEffort { distinctMeals: number; minutes: number; ingredientsWithMinutes: number; ingredientsTotal: number; partial: boolean }
export interface WeekSummary {
  days: DayTotals[];
  averages: MetricAverage[];
  daysWithoutPlan: number;
  plannedEntries: number;
  completedEntries: number;
  skippedEntries: number;
  repeatedFoods: RepeatedFood[];
  effort: PrepEffort;
  variety: VarietyWarning[];
  notes: string[];
}

export interface TemplateEntryInput {
  dayOffset: number;
  slotPosition: number;
  sortOrder?: number;
  timeHhmm?: string | null;
  mealId: number;
  servings: number;
}
export interface TemplateView {
  id: number;
  name: string;
  kind: TemplateKind;
  category: DayCategory | null;
  updatedAt: string;
  entries: (TemplateEntryInput & { mealName: string; energyKcal: number | null })[];
}
export interface ApplyTemplateInput { templateId: number; startDate: string; weeks?: number; weekdays?: number[] | null; replace?: boolean }
export interface ApplyResult { created: number; replaced: number; warnings: string[] }

export interface ProposedEntry {
  date: string;
  slotPosition: number;
  sortOrder: number;
  slotName: string;
  timeHhmm: string;
  mealId: number;
  mealVersionId: number;
  mealName: string;
  servings: number;
  origin: EntryOrigin;
  templateId: number | null;
  energyKcal: number | null;
  proteinG: number | null;
}
export interface EmptySlot { date: string; slotPosition: number; slotName: string; targets: NutrientValues }
export interface WeekPreview { entries: ProposedEntry[]; empty: EmptySlot[]; dayCategories: DayCategory[]; warnings: string[]; variety: VarietyWarning[] }

export interface LogView {
  id: number;
  date: string;
  slotName: string;
  timeHhmm: string;
  mealId: number;
  mealName: string;
  versionNo: number;
  servings: number;
  planEntryId: number | null;
  loggedAt: string;
  voidedAt: string | null;
  values: EntryValues;
}

export const plannerApi = {
  plan: (from: string, to: string) => invoke<PlanView>('get_plan', { from, to }),
  weekSummary: (date: string) => invoke<WeekSummary>('get_week_summary', { date }),
  add: (input: { date: string; slotPosition: number; mealId: number; servings?: number | null; timeHhmm?: string | null }) =>
    invoke<number>('add_plan_entry', { input }),
  move: (id: number, date: string, slotPosition: number) => invoke<void>('move_plan_entry', { id, date, slotPosition }),
  reorder: (date: string, slotPosition: number, ids: number[]) => invoke<void>('reorder_plan_slot', { date, slotPosition, ids }),
  copy: (id: number, date: string, slotPosition: number | null = null) => invoke<number>('copy_plan_entry', { id, date, slotPosition }),
  duplicate: (id: number) => invoke<number>('duplicate_plan_entry', { id }),
  swap: (a: number, b: number) => invoke<void>('swap_plan_entries', { a, b }),
  update: (id: number, update: { servings?: number; timeHhmm?: string; skipped?: boolean }) => invoke<void>('update_plan_entry', { id, update }),
  remove: (id: number) => invoke<void>('remove_plan_entry', { id }),
  useLatest: (id: number, allFrom: string | null = null) => invoke<number>('use_latest_meal_version', { id, allFrom }),
  complete: (id: number) => invoke<number>('complete_plan_entry', { id }),
  undo: (id: number, reason: string | null = null) => invoke<void>('undo_plan_completion', { id, reason }),
  log: (from: string, to: string) => invoke<LogView[]>('list_meal_log', { from, to }),
  setActivities: (date: string, activities: DayActivity[]) => invoke<DayActivity[]>('set_day_activities', { date, activities }),
  settings: () => invoke<PlannerSettings>('get_planner_settings'),
  saveSettings: (settings: PlannerSettings) => invoke<PlannerSettings>('save_planner_settings', { settings }),
  templates: () => invoke<TemplateView[]>('list_plan_templates'),
  saveTemplate: (template: { id?: number | null; name: string; kind: TemplateKind; category?: DayCategory | null; entries: TemplateEntryInput[] }) =>
    invoke<number>('save_plan_template', { template }),
  templateFromPlan: (name: string, kind: TemplateKind, category: DayCategory | null, date: string) =>
    invoke<number>('template_from_plan', { name, kind, category, date }),
  deleteTemplate: (id: number) => invoke<void>('delete_plan_template', { id }),
  applyTemplate: (input: ApplyTemplateInput) => invoke<ApplyResult>('apply_plan_template', { input }),
  previewWeek: (date: string) => invoke<WeekPreview>('preview_week_plan', { date }),
  applyPreview: (entries: ProposedEntry[]) => invoke<number>('apply_week_preview', { entries }),
};

export const plk = {
  all: ['planner'] as const,
  plan: (from: string, to: string) => ['planner', 'plan', from, to] as const,
  summary: (date: string) => ['planner', 'summary', date] as const,
  templates: ['planner', 'templates'] as const,
  settings: ['planner', 'settings'] as const,
};

// Validación de los ajustes en el formulario (el backend vuelve a validar).
const optNum = (min: number, max: number) => z.number().min(min).max(max).nullable();
export const settingsSchema = z.object({
  tolerancePct: z.number().min(0).max(50),
  fruitServingG: optNum(1, 1000),
  variety: z.object({
    repeatFavorites: z.boolean(),
    maxRepeatsPerWeek: optNum(1, 84),
    minFoodGroupsPerDay: optNum(1, 6),
    rotateProtein: z.boolean(),
    rotateVegetables: z.boolean(),
    rotateCarbBase: z.boolean(),
  }),
  trainingRules: z.array(
    z.object({
      activity: z.enum(['strength', 'padel', 'running', 'rest', 'other_sport']),
      energyDeltaKcal: optNum(-1000, 1000).optional(),
      carbsDeltaG: optNum(-1000, 1000).optional(),
    }),
  ),
  categoryTemplates: z.object({
    general: z.number().nullable(),
    workday: z.number().nullable(),
    training: z.number().nullable(),
    rest: z.number().nullable(),
  }),
});

export const ACTIVITIES: Record<Activity, string> = {
  strength: 'Fuerza',
  padel: 'Pádel',
  running: 'Carrera',
  rest: 'Descanso',
  other_sport: 'Otro deporte',
};
export const CATEGORIES: Record<DayCategory, string> = {
  general: 'General',
  workday: 'Laborable',
  training: 'Entrenamiento',
  rest: 'Descanso',
};
export const STATUS: Record<EntryStatus, string> = { planned: 'Planificada', skipped: 'Omitida', completed: 'Completada' };
export const PLAN_METRICS: Record<PlanMetric, { label: string; unit: string }> = {
  energy_kcal: { label: 'Energía', unit: 'kcal' },
  protein_g: { label: 'Proteína', unit: 'g' },
  carbs_g: { label: 'Hidratos', unit: 'g' },
  fat_g: { label: 'Grasa', unit: 'g' },
  fiber_g: { label: 'Fibra', unit: 'g' },
  vegetables_g: { label: 'Verdura', unit: 'g' },
  fruit_g: { label: 'Fruta', unit: 'g' },
};
export const METRIC_ORDER: PlanMetric[] = ['energy_kcal', 'protein_g', 'carbs_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'];
export const STATE_LABEL: Record<AllocationState, string> = {
  under: 'Falta',
  ok: 'En rango',
  over: 'Exceso',
  no_target: 'Sin objetivo',
  unknown: 'Sin dato',
};
export const WEEKDAYS = ['Lun', 'Mar', 'Mié', 'Jue', 'Vie', 'Sáb', 'Dom'];

// ── Fechas de calendario (solo presentación y navegación; formato YYYY-MM-DD local) ──
export function isoDate(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}
export function parseIso(s: string): Date {
  const [y, m, d] = s.split('-').map(Number);
  return new Date(y, m - 1, d);
}
export function addDays(s: string, n: number): string {
  const d = parseIso(s);
  d.setDate(d.getDate() + n);
  return isoDate(d);
}
/** Lunes de la semana (ISO). */
export function weekStart(s: string): string {
  const d = parseIso(s);
  return addDays(s, -((d.getDay() + 6) % 7));
}
export function monthGrid(s: string): { from: string; to: string } {
  const d = parseIso(s);
  const first = isoDate(new Date(d.getFullYear(), d.getMonth(), 1));
  const last = isoDate(new Date(d.getFullYear(), d.getMonth() + 1, 0));
  return { from: weekStart(first), to: addDays(weekStart(last), 6) };
}
export function dayLabel(s: string): string {
  return parseIso(s).toLocaleDateString('es-ES', { weekday: 'short', day: 'numeric', month: 'short' });
}
export function metricValue(v: EntryValues, m: PlanMetric): number | null {
  return v.metrics[METRIC_ORDER.indexOf(m)]?.value ?? null;
}
