//! IPC del planificador (Fase 7). Capa fina: delega en `db::planner_repo`.
use tauri::State;

use super::{lock, AppState};
use crate::db::planner_repo::{
    self, AddEntryInput, ApplyResult, ApplyTemplateInput, LogView, PlanView, TemplateInput,
    TemplateView, UpdateEntryInput,
};
use crate::domain::planner::generate::{ProposedEntry, WeekPreview};
use crate::domain::planner::summary::WeekSummary;
use crate::domain::planner::{DayActivity, DayCategory, PlannerSettings, TemplateKind};
use crate::error::AppResult;

#[tauri::command]
pub async fn get_plan(state: State<'_, AppState>, from: String, to: String) -> AppResult<PlanView> {
    planner_repo::get_plan(&lock(&state)?.db, &from, &to)
}

#[tauri::command]
pub async fn get_week_summary(state: State<'_, AppState>, date: String) -> AppResult<WeekSummary> {
    planner_repo::get_week_summary(&lock(&state)?.db, &date)
}

#[tauri::command]
pub async fn add_plan_entry(state: State<'_, AppState>, input: AddEntryInput) -> AppResult<i64> {
    planner_repo::add_entry(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn move_plan_entry(
    state: State<'_, AppState>,
    id: i64,
    date: String,
    slot_position: usize,
) -> AppResult<()> {
    planner_repo::move_entry(&mut lock(&state)?.db, id, &date, slot_position)
}

#[tauri::command]
pub async fn reorder_plan_slot(
    state: State<'_, AppState>,
    date: String,
    slot_position: usize,
    ids: Vec<i64>,
) -> AppResult<()> {
    planner_repo::reorder_slot(&mut lock(&state)?.db, &date, slot_position, &ids)
}

#[tauri::command]
pub async fn copy_plan_entry(
    state: State<'_, AppState>,
    id: i64,
    date: String,
    slot_position: Option<usize>,
) -> AppResult<i64> {
    planner_repo::copy_entry(&mut lock(&state)?.db, id, &date, slot_position)
}

#[tauri::command]
pub async fn duplicate_plan_entry(state: State<'_, AppState>, id: i64) -> AppResult<i64> {
    planner_repo::duplicate_entry(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn swap_plan_entries(state: State<'_, AppState>, a: i64, b: i64) -> AppResult<()> {
    planner_repo::swap_entries(&mut lock(&state)?.db, a, b)
}

#[tauri::command]
pub async fn update_plan_entry(
    state: State<'_, AppState>,
    id: i64,
    update: UpdateEntryInput,
) -> AppResult<()> {
    planner_repo::update_entry(&lock(&state)?.db, id, update)
}

#[tauri::command]
pub async fn remove_plan_entry(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    planner_repo::remove_entry(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn use_latest_meal_version(
    state: State<'_, AppState>,
    id: i64,
    all_from: Option<String>,
) -> AppResult<u32> {
    planner_repo::use_latest_version(&mut lock(&state)?.db, id, all_from)
}

#[tauri::command]
pub async fn complete_plan_entry(state: State<'_, AppState>, id: i64) -> AppResult<i64> {
    planner_repo::complete_entry(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn undo_plan_completion(
    state: State<'_, AppState>,
    id: i64,
    reason: Option<String>,
) -> AppResult<()> {
    planner_repo::undo_completion(&lock(&state)?.db, id, reason)
}

#[tauri::command]
pub async fn list_meal_log(
    state: State<'_, AppState>,
    from: String,
    to: String,
) -> AppResult<Vec<LogView>> {
    planner_repo::list_log(&lock(&state)?.db, &from, &to)
}

#[tauri::command]
pub async fn set_day_activities(
    state: State<'_, AppState>,
    date: String,
    activities: Vec<DayActivity>,
) -> AppResult<Vec<DayActivity>> {
    planner_repo::set_day_activities(&mut lock(&state)?.db, &date, activities)
}

#[tauri::command]
pub async fn get_planner_settings(state: State<'_, AppState>) -> AppResult<PlannerSettings> {
    planner_repo::get_settings(&lock(&state)?.db)
}

#[tauri::command]
pub async fn save_planner_settings(
    state: State<'_, AppState>,
    settings: PlannerSettings,
) -> AppResult<PlannerSettings> {
    planner_repo::save_settings(&lock(&state)?.db, settings)
}

#[tauri::command]
pub async fn list_plan_templates(state: State<'_, AppState>) -> AppResult<Vec<TemplateView>> {
    planner_repo::list_templates(&lock(&state)?.db)
}

#[tauri::command]
pub async fn save_plan_template(
    state: State<'_, AppState>,
    template: TemplateInput,
) -> AppResult<i64> {
    planner_repo::save_template(&mut lock(&state)?.db, template)
}

#[tauri::command]
pub async fn template_from_plan(
    state: State<'_, AppState>,
    name: String,
    kind: TemplateKind,
    category: Option<DayCategory>,
    date: String,
) -> AppResult<i64> {
    planner_repo::template_from_plan(&mut lock(&state)?.db, &name, kind, category, &date)
}

#[tauri::command]
pub async fn delete_plan_template(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    planner_repo::delete_template(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn apply_plan_template(
    state: State<'_, AppState>,
    input: ApplyTemplateInput,
) -> AppResult<ApplyResult> {
    planner_repo::apply_template(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn preview_week_plan(state: State<'_, AppState>, date: String) -> AppResult<WeekPreview> {
    planner_repo::preview_week(&lock(&state)?.db, &date)
}

#[tauri::command]
pub async fn apply_week_preview(
    state: State<'_, AppState>,
    entries: Vec<ProposedEntry>,
) -> AppResult<u32> {
    planner_repo::apply_preview(&mut lock(&state)?.db, entries)
}
