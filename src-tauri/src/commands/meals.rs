//! IPC del constructor de platos y de las comidas guardadas (Fase 4). Capa fina: delega en
//! `db::meals_repo`, que usa el motor (`domain::engine`) y `domain::builder`.
use tauri::State;

use super::{lock, AppState};
use crate::db::foods_repo::FoodSummary;
use crate::db::meals_repo::{self, MealDetail, MealQuery, MealSummary, SaveMealInput};
use crate::domain::builder::{MealDraft, MealEvaluation};
use crate::error::AppResult;

#[tauri::command]
pub async fn evaluate_meal(
    state: State<'_, AppState>,
    draft: MealDraft,
) -> AppResult<MealEvaluation> {
    meals_repo::evaluate(&lock(&state)?.db, &draft)
}

#[tauri::command]
pub async fn save_meal(state: State<'_, AppState>, input: SaveMealInput) -> AppResult<MealDetail> {
    meals_repo::save_meal(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn list_meals(
    state: State<'_, AppState>,
    query: Option<MealQuery>,
) -> AppResult<Vec<MealSummary>> {
    meals_repo::list_meals(&lock(&state)?.db, &query.unwrap_or_default())
}

#[tauri::command]
pub async fn list_meal_tags(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    meals_repo::list_all_tags(&lock(&state)?.db)
}

#[tauri::command]
pub async fn get_meal(
    state: State<'_, AppState>,
    id: i64,
    version: Option<i64>,
) -> AppResult<MealDetail> {
    meals_repo::get_meal(&lock(&state)?.db, id, version)
}

#[tauri::command]
pub async fn duplicate_meal(state: State<'_, AppState>, id: i64) -> AppResult<MealDetail> {
    meals_repo::duplicate_meal(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn rename_meal(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> AppResult<MealDetail> {
    meals_repo::rename_meal(&lock(&state)?.db, id, &name)
}

#[tauri::command]
pub async fn update_meal_details(
    state: State<'_, AppState>,
    id: i64,
    notes: Option<String>,
    instructions: Option<String>,
) -> AppResult<MealDetail> {
    meals_repo::update_details(&lock(&state)?.db, id, notes, instructions)
}

#[tauri::command]
pub async fn set_meal_favorite(
    state: State<'_, AppState>,
    id: i64,
    favorite: bool,
) -> AppResult<bool> {
    meals_repo::set_favorite(&lock(&state)?.db, id, favorite)
}

#[tauri::command]
pub async fn set_meal_tags(
    state: State<'_, AppState>,
    id: i64,
    tags: Vec<String>,
) -> AppResult<Vec<String>> {
    meals_repo::set_tags(&mut lock(&state)?.db, id, &tags)
}

#[tauri::command]
pub async fn set_meal_image(
    state: State<'_, AppState>,
    id: i64,
    image: Option<String>,
) -> AppResult<bool> {
    meals_repo::set_image(&lock(&state)?.db, id, image.as_deref())
}

#[tauri::command]
pub async fn list_recent_foods(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> AppResult<Vec<FoodSummary>> {
    meals_repo::recent_foods(&lock(&state)?.db, limit.unwrap_or(30))
}
