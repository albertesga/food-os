//! IPC de batch cooking y seguridad alimentaria (Fase 8). Capa fina: delega en `db::prep_repo`.
use tauri::State;

use super::{lock, AppState};
use crate::db::prep_repo::{self, BatchEventKind, BatchInput, BatchPlan, BatchView};
use crate::db::shopping_repo::PlanScope;
use crate::domain::prep::{guide, SafetyGuide};
use crate::error::AppResult;

#[tauri::command]
pub async fn get_batch_plan(state: State<'_, AppState>, scope: PlanScope) -> AppResult<BatchPlan> {
    prep_repo::batch_plan(&lock(&state)?.db, scope)
}

#[tauri::command]
pub async fn record_prep_batch(state: State<'_, AppState>, input: BatchInput) -> AppResult<i64> {
    prep_repo::record_batch(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn list_prep_batches(
    state: State<'_, AppState>,
    include_closed: bool,
) -> AppResult<Vec<BatchView>> {
    prep_repo::list_batches(&lock(&state)?.db, include_closed)
}

#[tauri::command]
pub async fn add_prep_batch_event(
    state: State<'_, AppState>,
    batch_id: i64,
    kind: BatchEventKind,
    note: Option<String>,
) -> AppResult<i64> {
    prep_repo::add_event(&lock(&state)?.db, batch_id, kind, note)
}

/// Fichas oficiales de conservación incluidas en la app (sin red).
#[tauri::command]
pub async fn get_food_safety_guide() -> AppResult<SafetyGuide> {
    Ok(guide().clone())
}
