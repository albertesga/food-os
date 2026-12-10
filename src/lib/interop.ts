// Fase 10: informes, exportación, importación de datos personales, conectores y privacidad.
// Tipos espejo de `domain::reports`, `db::export_repo`, `db::data_import_repo` y `db::interop_repo`.
// El frontend no calcula: medias, desviaciones y tendencias llegan del backend.
import { invoke } from '@tauri-apps/api/core';
import { z } from 'zod';
import type { NutrientValues } from './types';
import type { Activity, DayActivity, PlanMetric } from './planner';
import type { FoodGroup } from './tracking';
import type { ConflictPolicy, ImportFormat, ImportIssue, ImportJob } from './foodDb';

// ── Informes ────────────────────────────────────────────────────────────────

export interface Summary { daysInRange: number; daysLogged: number; daysComplete: number; entries: number; consumed: number; estimated: number; imported: number }
export interface AverageRow { metric: PlanMetric; unit: string; value: number | null; partial: boolean; daysWithData: number; target: number | null }
export interface SlotRow { slot: string; daysLogged: number; daysSkipped: number; daysInRange: number; pctLogged: number }
export interface MealRank { mealId: number | null; name: string; count: number; favorite: boolean }
export interface IngredientRank { foodId: string; name: string; entries: number; grams: number; ml: number }
export interface Variety { distinctFoods: number; weekly: { weekStart: string; distinctFoods: number }[]; groups: { group: FoodGroup; grams: number }[]; groupsPresent: number; groupsTotal: number; measure: string }
export interface SeriesPoint { date: string; value: number; sma7: number | null }
export interface WeightSection { measurements: number; first: SeriesPoint | null; last: SeriesPoint | null; sma7Change: number | null; unit: string }
export interface TargetVersion { id: number; createdAt: string; method: string; values: NutrientValues }
export interface TargetSection { atStart: TargetVersion | null; changes: { version: TargetVersion; diff: (number | null)[] }[] }
export interface PlanActualRow { metric: PlanMetric; unit: string; planned: number | null; plannedPartial: boolean; registered: number | null; registeredPartial: boolean }
export interface PlanActualSummary { metrics: PlanActualRow[]; plannedMeals: number; consumed: number; skipped: number; pending: number; unplanned: number; ingredientChanges: number }
export interface Adherence { metric: PlanMetric; daysEvaluated: number; daysWithin: number; daysUnder: number; daysOver: number; pctWithin: number | null }

export interface MonthlyReport {
  month: string; from: string; to: string; generatedAt: string; appVersion: string;
  summary: Summary; averages: AverageRow[]; slotRegularity: SlotRow[]; topMeals: MealRank[]; topIngredients: IngredientRank[];
  variety: Variety; planVsActual: PlanActualSummary; adherence: Adherence[]; tolerancePct: number;
  weight: WeightSection | null; targets: TargetSection; notices: string[];
}

export type DeviationStatus = 'ok' | 'no_target' | 'no_data' | 'no_log';
export interface Deviation { metric: PlanMetric; registered: { value: number | null; partial: boolean }; target: number | null; diff: number | null; pct: number | null; status: DeviationStatus }
export interface WeeklyDay { date: string; hasLog: boolean; complete: boolean; provisional: boolean; entries: number; deviations: Deviation[]; missingSlots: string[] }
export interface WeeklyReport {
  weekStart: string; from: string; to: string; generatedAt: string; appVersion: string;
  summary: Summary; days: WeeklyDay[]; averages: AverageRow[]; daysWithoutLogs: string[]; topMeals: MealRank[];
  shopping: { listsCreated: number; items: number; itemsChecked: number };
  prep: { batches: number; grams: number; linkedMeals: number };
  tolerancePct: number; notices: string[];
}

export type ExportFormat = 'csv' | 'json' | 'pdf';
export type ReportKind = 'weekly' | 'monthly';
export type Dataset = 'foods' | 'custom_foods' | 'meals' | 'plans' | 'intake' | 'targets' | 'body_measurements';
export interface DatasetInfo { dataset: Dataset; label: string; healthData: boolean; dated: boolean }
export interface ExportInfo { datasets: DatasetInfo[]; intakeEntries: number; bodyMeasurements: number; healthNotice: string }
export interface ExportRequest { dataset: Dataset; format: Exclude<ExportFormat, 'pdf'>; from?: string | null; to?: string | null }
export interface ExportResult { fileName: string; records: number }
export interface BackupManifest { schema: string; generatedAt: string; appVersion: string; migrationVersion: number; counts: [string, number][] }

// ── Importación ─────────────────────────────────────────────────────────────

export interface PreviewFood { name: string; preparationState: string; basis: string; brand: string | null; sourceFoodId: string | null; nutrients: [string, number | null, string, string][] }
export interface FoodImportPreview { counts: ImportJob; issues: ImportIssue[]; sample: PreviewFood[]; partial: boolean; recordsLimit: number | null }
export interface FoodPreviewResult { token: string; fileName: string; sourceId: string; format: ImportFormat; preview: FoodImportPreview }

export type DataKind = 'meals' | 'intake' | 'apple_health' | 'bodyos';
export interface PreviewIssue { kind: 'error' | 'warning' | 'duplicate' | 'skipped'; rowRef: string; field: string | null; message: string }
export interface DataPreview {
  kind: DataKind; format: string; fileName: string; recordsRead: number; toImport: number; duplicates: number;
  errors: number; warnings: number; issues: PreviewIssue[]; conflictDays: string[]; sample: Record<string, unknown>[]; ignored: [string, number][];
}
export interface DataPreviewResult { token: string; preview: DataPreview }
export interface DataImportJob {
  id: number; kind: DataKind; connectorId: string | null; format: string; fileName: string; status: 'completed' | 'failed';
  startedAt: string; finishedAt: string; recordsRead: number; imported: number; skipped: number; errors: number; duplicates: number; warnings: number; failure: string | null;
}

// ── Conectores y privacidad ─────────────────────────────────────────────────

export interface ConsentEvent { action: 'grant' | 'revoke'; fields: string[]; purpose: string; voidedData: boolean; at: string }
export interface ConnectorView {
  id: string; name: string; kind: 'file'; source: string; authentication: string; permissions: string[]; fields: string[]; neverImports: string[];
  destination: string; provenanceLabel: string; purpose: string; instructions: string[]; notes: string[]; fileExtensions: string[];
  enabled: boolean; lastImportAt: string | null; lastError: string | null; importedRecords: number; pendingSuggestions: number; consent: ConsentEvent[];
}
export interface SuggestedActivity { activity: Activity; label: string | null }
export interface Suggestion {
  id: number; connectorId: string; date: string; classification: 'rest' | 'low' | 'moderate' | 'high' | null;
  activities: SuggestedActivity[]; detail: Record<string, unknown>; createdAt: string; decision: 'applied' | 'dismissed' | 'revoked' | null; current: DayActivity[];
}
export interface PrivacyInfo { dbPath: string | null; networkAccess: boolean; intakeEntries: number; bodyMeasurements: number; enabledConnectors: string[] }

export const interopApi = {
  monthly: (month: string) => invoke<MonthlyReport>('get_monthly_report', { month }),
  weekly: (date: string) => invoke<WeeklyReport>('get_weekly_report', { date }),
  exportReport: (kind: ReportKind, key: string, format: ExportFormat) => invoke<string | null>('export_report', { kind, key, format }),
  exportInfo: () => invoke<ExportInfo>('get_export_info'),
  exportDataset: (request: ExportRequest) => invoke<ExportResult | null>('export_dataset', { request }),
  exportBackup: () => invoke<BackupManifest | null>('export_backup'),

  previewFoodFile: (sourceId: string, format: ImportFormat, conflictPolicy: ConflictPolicy) =>
    invoke<FoodPreviewResult | null>('preview_food_file', { sourceId, format, conflictPolicy }),
  previewBundled: (datasetId: string, conflictPolicy: ConflictPolicy) => invoke<FoodPreviewResult>('preview_bundled_dataset', { datasetId, conflictPolicy }),
  confirmFoodImport: (token: string, licenseAccepted: boolean) => invoke<number>('confirm_food_import', { token, licenseAccepted }),

  previewData: (kind: DataKind) => invoke<DataPreviewResult | null>('preview_data_import', { kind }),
  confirmData: (token: string, includeDays: string[]) => invoke<DataImportJob>('confirm_data_import', { token, decisions: { includeDays } }),
  dataJobs: () => invoke<DataImportJob[]>('list_data_import_jobs'),
  dataIssues: (jobId: number) => invoke<PreviewIssue[]>('list_data_import_issues', { jobId }),

  connectors: () => invoke<ConnectorView[]>('list_connectors'),
  grant: (connectorId: string) => invoke<ConnectorView>('grant_connector', { connectorId }),
  revoke: (connectorId: string, voidData: boolean) => invoke<ConnectorView>('revoke_connector', { connectorId, voidData }),
  suggestions: (from: string, to: string, pendingOnly: boolean) => invoke<Suggestion[]>('list_training_suggestions', { from, to, pendingOnly }),
  applySuggestion: (id: number) => invoke<DayActivity[]>('apply_training_suggestion', { id }),
  dismissSuggestion: (id: number) => invoke<null>('dismiss_training_suggestion', { id }),

  privacy: () => invoke<PrivacyInfo>('get_privacy_info'),
  deleteAll: (confirmation: string) => invoke<null>('delete_all_data', { confirmation }),
};

export const ik = {
  all: ['interop'] as const,
  monthly: (m: string) => ['interop', 'monthly', m] as const,
  weekly: (d: string) => ['interop', 'weekly', d] as const,
  exportInfo: ['interop', 'export-info'] as const,
  jobs: ['interop', 'jobs'] as const,
  issues: (id: number) => ['interop', 'issues', id] as const,
  connectors: ['interop', 'connectors'] as const,
  suggestions: (from: string, to: string) => ['interop', 'suggestions', from, to] as const,
  privacy: ['interop', 'privacy'] as const,
};

// Validación de formularios (el backend vuelve a validar).
export const monthSchema = z.string().regex(/^\d{4}-(0[1-9]|1[0-2])$/, 'Mes AAAA-MM');
export const dateSchema = z.string().regex(/^\d{4}-\d{2}-\d{2}$/, 'Fecha AAAA-MM-DD');
export const rangeSchema = z
  .object({ from: dateSchema.nullable(), to: dateSchema.nullable() })
  .refine((r) => !r.from || !r.to || r.from <= r.to, { message: 'La fecha inicial debe ser anterior a la final.', path: ['to'] });
export const DELETE_WORD = 'BORRAR';

export const DATA_KIND: Record<DataKind, { label: string; hint: string; connector: string | null }> = {
  meals: { label: 'Comidas (exportación FOOD OS)', hint: 'JSON «comidas» exportado por FOOD OS. Se crean comidas nuevas; nunca se modifican las existentes.', connector: null },
  intake: { label: 'Registros de ingesta', hint: 'JSON o CSV exportado por FOOD OS, o CSV con columnas date, time, slot, food, amount, unit, state. Los valores se recalculan con tu base local.', connector: null },
  apple_health: { label: 'Apple Health (export.zip / export.xml)', hint: 'Solo peso y cintura; los entrenos llegan como sugerencias de etiqueta de día.', connector: 'apple_health_export' },
  bodyos: { label: 'BODY OS (bodyos.training.v1)', hint: 'Entrenos planificados y realizados: solo sugieren la etiqueta del día.', connector: 'bodyos_file' },
};
export const ISSUE_LABEL: Record<PreviewIssue['kind'], string> = { error: 'Error', warning: 'Aviso', duplicate: 'Duplicado', skipped: 'Omitido' };
export const CLASSIFICATION_LABEL: Record<NonNullable<Suggestion['classification']>, string> = { rest: 'Descanso', low: 'Baja', moderate: 'Moderada', high: 'Alta' };
export const DEVIATION_LABEL: Record<DeviationStatus, string> = { ok: '', no_target: 'Sin objetivo', no_data: 'Sin dato', no_log: 'Sin registro' };

/** Lunes de la semana de `iso` (fecha local AAAA-MM-DD). Solo navegación de UI. */
export function mondayOf(iso: string): string {
  const d = new Date(`${iso}T12:00:00`);
  const wd = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - wd);
  return d.toISOString().slice(0, 10);
}
export function shiftDays(iso: string, n: number): string {
  const d = new Date(`${iso}T12:00:00`);
  d.setDate(d.getDate() + n);
  return d.toISOString().slice(0, 10);
}
export function shiftMonth(month: string, n: number): string {
  const [y, m] = month.split('-').map(Number);
  const t = y * 12 + (m - 1) + n;
  return `${Math.floor(t / 12)}-${String((t % 12) + 1).padStart(2, '0')}`;
}
