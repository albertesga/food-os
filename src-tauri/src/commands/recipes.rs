//! IPC de la biblioteca de recetas. Capa fina: delega en `db::recipes_repo`.
use tauri::State;

use super::{lock, AppState};
use crate::db::meals_repo::MealDetail;
use crate::db::recipes_repo::{
    self, FocusIngredient, RecipeDetail, RecipeSummary, Recommendation, SaveRecipeInput,
};
use crate::domain::builder::MealDraft;
use crate::domain::recipes::{RecipePreference, Substitution};
use crate::error::{AppError, AppResult};

const MAX_RECOMMENDATIONS: usize = 60;
const MAX_ID: usize = 120;

fn check_id(field: &str, id: &str) -> AppResult<()> {
    if id.is_empty() || id.len() > MAX_ID {
        return Err(AppError::validation(field, "Identificador no válido."));
    }
    Ok(())
}

fn check_subs(subs: &[Substitution]) -> AppResult<()> {
    if subs.len() > 30
        || subs
            .iter()
            .any(|s| s.food_id.is_empty() || s.food_id.len() > 200)
    {
        return Err(AppError::validation(
            "substitutions",
            "Sustituciones no válidas.",
        ));
    }
    Ok(())
}

#[tauri::command]
pub async fn list_recipes(state: State<'_, AppState>) -> AppResult<Vec<RecipeSummary>> {
    recipes_repo::list(&lock(&state)?.db)
}

#[tauri::command]
pub async fn get_recipe(
    state: State<'_, AppState>,
    id: String,
    substitutions: Option<Vec<Substitution>>,
) -> AppResult<RecipeDetail> {
    check_id("id", &id)?;
    let subs = substitutions.unwrap_or_default();
    check_subs(&subs)?;
    recipes_repo::detail(&lock(&state)?.db, &id, &subs)
}

#[tauri::command]
pub async fn recipe_builder_draft(
    state: State<'_, AppState>,
    id: String,
    substitutions: Option<Vec<Substitution>>,
) -> AppResult<MealDraft> {
    check_id("id", &id)?;
    let subs = substitutions.unwrap_or_default();
    check_subs(&subs)?;
    recipes_repo::builder_draft(&lock(&state)?.db, &id, &subs)
}

#[tauri::command]
pub async fn save_recipe_as_meal(
    state: State<'_, AppState>,
    input: SaveRecipeInput,
) -> AppResult<MealDetail> {
    check_id("recipeId", &input.recipe_id)?;
    check_subs(&input.substitutions)?;
    recipes_repo::save_as_meal(&mut lock(&state)?.db, input)
}

/// `preference`: `favorite`, `dislike` o nada para quitar la marca.
#[tauri::command]
pub async fn set_recipe_preference(
    state: State<'_, AppState>,
    id: String,
    preference: Option<RecipePreference>,
) -> AppResult<()> {
    check_id("id", &id)?;
    recipes_repo::set_preference(&lock(&state)?.db, &id, preference)
}

#[tauri::command]
pub async fn list_focus_ingredients(state: State<'_, AppState>) -> AppResult<Vec<FocusIngredient>> {
    recipes_repo::list_focus(&lock(&state)?.db)
}

#[tauri::command]
pub async fn set_focus_ingredients(
    state: State<'_, AppState>,
    concept_ids: Vec<String>,
) -> AppResult<Vec<FocusIngredient>> {
    if concept_ids.len() > crate::domain::recipes::advisor::MAX_FOCUS {
        return Err(AppError::validation(
            "conceptIds",
            "Máximo 20 ingredientes preferidos.",
        ));
    }
    for id in &concept_ids {
        check_id("conceptIds", id)?;
    }
    recipes_repo::set_focus(&mut lock(&state)?.db, &concept_ids)
}

#[tauri::command]
pub async fn recommend_recipes(state: State<'_, AppState>) -> AppResult<Vec<Recommendation>> {
    recipes_repo::recommend(&lock(&state)?.db, MAX_RECOMMENDATIONS)
}
