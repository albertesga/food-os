//! IPC de la semana de recetas. Capa fina: delega en `db::recipe_week_repo`.
use tauri::State;

use super::{lock, AppState};
use crate::db::preferences_repo;
use crate::db::recipe_week_repo::{
    self, PlanRecipeInput, RecipeOption, RecipeReviewItem, RecipeWeekResult,
};
use crate::error::AppResult;

/// Máximo de recetas propuestas para una franja.
const MAX_OPTIONS: usize = 24;

#[tauri::command]
pub async fn plan_recipe_week(
    state: State<'_, AppState>,
    date: String,
    replace: bool,
    seed: u32,
) -> AppResult<RecipeWeekResult> {
    let db = &mut lock(&state)?.db;
    // «Hoy» lo decide el backend: limita qué entradas se pueden sustituir.
    let today = preferences_repo::today(db)?;
    recipe_week_repo::plan_recipe_week(db, &date, &today, replace, u64::from(seed))
}

#[tauri::command]
pub async fn list_recipe_options(
    state: State<'_, AppState>,
    slot_position: usize,
) -> AppResult<Vec<RecipeOption>> {
    recipe_week_repo::recipe_options(&lock(&state)?.db, slot_position, MAX_OPTIONS)
}

#[tauri::command]
pub async fn plan_recipe(state: State<'_, AppState>, input: PlanRecipeInput) -> AppResult<i64> {
    recipe_week_repo::plan_recipe(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn list_recipe_reviews(state: State<'_, AppState>) -> AppResult<Vec<RecipeReviewItem>> {
    recipe_week_repo::list_recipe_reviews(&lock(&state)?.db)
}
