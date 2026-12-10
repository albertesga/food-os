//! IPC del seguimiento nutricional (Fase 9). Capa fina: delega en `db::tracking_repo`.
use tauri::State;

use super::{lock, AppState};
use crate::db::tracking_repo::{
    self, BodyView, DraftRequest, LogDraft, LogInput, NoteInput, PlanVsActual, TrackingDay,
};
use crate::domain::tracking::analytics::{Analytics, Period};
use crate::domain::tracking::body::MeasurementInput;
use crate::domain::tracking::day::NamedFood;
use crate::error::AppResult;

#[tauri::command]
pub async fn get_tracking_day(
    state: State<'_, AppState>,
    date: String,
    now_hhmm: Option<String>,
) -> AppResult<TrackingDay> {
    tracking_repo::get_day(&lock(&state)?.db, &date, now_hhmm)
}

#[tauri::command]
pub async fn get_log_draft(
    state: State<'_, AppState>,
    request: DraftRequest,
) -> AppResult<LogDraft> {
    tracking_repo::get_log_draft(&lock(&state)?.db, request)
}

#[tauri::command]
pub async fn get_intake_draft(state: State<'_, AppState>, id: i64) -> AppResult<LogDraft> {
    tracking_repo::get_intake_draft(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn log_intake(state: State<'_, AppState>, input: LogInput) -> AppResult<i64> {
    tracking_repo::log_intake(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn correct_intake(
    state: State<'_, AppState>,
    id: i64,
    input: LogInput,
) -> AppResult<i64> {
    tracking_repo::correct_intake(&mut lock(&state)?.db, id, input)
}

#[tauri::command]
pub async fn void_intake(
    state: State<'_, AppState>,
    id: i64,
    reason: Option<String>,
) -> AppResult<()> {
    tracking_repo::void_intake(&mut lock(&state)?.db, id, reason)
}

#[tauri::command]
pub async fn add_intake_note(state: State<'_, AppState>, note: NoteInput) -> AppResult<i64> {
    tracking_repo::add_note(&lock(&state)?.db, note)
}

#[tauri::command]
pub async fn get_nutrition_analytics(
    state: State<'_, AppState>,
    period: Period,
    today: String,
) -> AppResult<Analytics> {
    tracking_repo::get_analytics(&lock(&state)?.db, period, &today)
}

#[tauri::command]
pub async fn get_plan_vs_actual(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<PlanVsActual> {
    tracking_repo::plan_vs_actual(&lock(&state)?.db, &from, &to)
}

#[tauri::command]
pub async fn add_body_measurement(
    state: State<'_, AppState>,
    measurement: MeasurementInput,
) -> AppResult<i64> {
    tracking_repo::add_measurement(&lock(&state)?.db, measurement)
}

#[tauri::command]
pub async fn void_body_measurement(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    tracking_repo::void_measurement(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn list_body_measurements(
    state: State<'_, AppState>,
    period: Period,
    today: String,
) -> AppResult<BodyView> {
    tracking_repo::list_measurements(&lock(&state)?.db, period, &today)
}

#[tauri::command]
pub async fn set_whole_grain(
    state: State<'_, AppState>,
    food_id: String,
    on: bool,
) -> AppResult<()> {
    tracking_repo::set_whole_grain(&lock(&state)?.db, &food_id, on)
}

#[tauri::command]
pub async fn list_whole_grain(state: State<'_, AppState>) -> AppResult<Vec<NamedFood>> {
    tracking_repo::list_whole_grain(&lock(&state)?.db)
}
