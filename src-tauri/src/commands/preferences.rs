//! IPC de preferencias alimentarias (Fase 5). Capa fina: delega en `db::preferences_repo`, que usa
//! `domain::preferences` y el motor de la Fase 3.
use tauri::State;

use super::{lock, AppState};
use crate::db::meals_repo;
use crate::db::preferences_repo::{
    self as repo, EventInput, PantryItem, PreferenceFoodView, PreferenceOverview, PreferencePage,
    PreferenceSearch, PrepSettings, RestrictionReview, SubstitutionResult, SuggestionView,
};
use crate::domain::builder::MealDraft;
use crate::domain::foods::PreferenceLevel;
use crate::domain::preferences::hints::ReviewHint;
use crate::domain::preferences::substitution::UserAttributes;
use crate::domain::preferences::{Availability, ExclusionRule, PreferenceRule, RuleScope};
use crate::error::AppResult;

#[tauri::command]
pub async fn get_preference_overview(state: State<'_, AppState>) -> AppResult<PreferenceOverview> {
    repo::overview(&lock(&state)?.db)
}

#[tauri::command]
pub async fn search_preference_foods(
    state: State<'_, AppState>,
    query: PreferenceSearch,
) -> AppResult<PreferencePage> {
    repo::search(&lock(&state)?.db, &query)
}

#[tauri::command]
pub async fn get_food_verdicts(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
) -> AppResult<Vec<PreferenceFoodView>> {
    repo::verdicts(&lock(&state)?.db, &food_ids)
}

#[tauri::command]
pub async fn set_food_levels(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
    level: PreferenceLevel,
) -> AppResult<()> {
    repo::set_food_levels(&mut lock(&state)?.db, &food_ids, level)
}

#[tauri::command]
pub async fn set_preference_rule(
    state: State<'_, AppState>,
    rule: PreferenceRule,
) -> AppResult<Vec<PreferenceRule>> {
    repo::set_rule(&lock(&state)?.db, rule)
}

#[tauri::command]
pub async fn delete_preference_rule(
    state: State<'_, AppState>,
    scope: RuleScope,
    value: String,
    qualifier: Option<String>,
) -> AppResult<Vec<PreferenceRule>> {
    repo::delete_rule(&lock(&state)?.db, scope, &value, qualifier.as_deref())
}

#[tauri::command]
pub async fn add_exclusions(
    state: State<'_, AppState>,
    rules: Vec<ExclusionRule>,
) -> AppResult<Vec<ExclusionRule>> {
    repo::add_exclusions(&mut lock(&state)?.db, rules)
}

#[tauri::command]
pub async fn remove_exclusion(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Vec<ExclusionRule>> {
    repo::remove_exclusion(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn get_review_hint(state: State<'_, AppState>, food_id: String) -> AppResult<ReviewHint> {
    repo::get_review_hint(&lock(&state)?.db, &food_id)
}

#[tauri::command]
pub async fn review_food_restrictions(
    state: State<'_, AppState>,
    review: RestrictionReview,
) -> AppResult<()> {
    repo::review_foods(&mut lock(&state)?.db, review)
}

#[tauri::command]
pub async fn clear_food_review(state: State<'_, AppState>, food_id: String) -> AppResult<()> {
    repo::clear_review(&lock(&state)?.db, &food_id)
}

#[tauri::command]
pub async fn set_food_availability(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
    status: Option<Availability>,
) -> AppResult<()> {
    repo::set_availability(&mut lock(&state)?.db, &food_ids, status)
}

#[tauri::command]
pub async fn upsert_pantry_items(
    state: State<'_, AppState>,
    items: Vec<PantryItem>,
) -> AppResult<()> {
    repo::upsert_pantry(&mut lock(&state)?.db, items)
}

#[tauri::command]
pub async fn remove_pantry_items(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
) -> AppResult<()> {
    repo::remove_pantry(&mut lock(&state)?.db, &food_ids)
}

#[tauri::command]
pub async fn get_food_attributes(
    state: State<'_, AppState>,
    food_id: String,
) -> AppResult<UserAttributes> {
    repo::get_attributes(&lock(&state)?.db, &food_id)
}

#[tauri::command]
pub async fn set_food_attributes(
    state: State<'_, AppState>,
    food_id: String,
    attributes: UserAttributes,
) -> AppResult<UserAttributes> {
    repo::set_attributes(&lock(&state)?.db, &food_id, attributes)
}

#[tauri::command]
pub async fn save_prep_settings(
    state: State<'_, AppState>,
    settings: PrepSettings,
) -> AppResult<PrepSettings> {
    repo::save_prep_settings(&lock(&state)?.db, settings)
}

#[tauri::command]
pub async fn set_learning_enabled(state: State<'_, AppState>, enabled: bool) -> AppResult<bool> {
    repo::set_learning_enabled(&lock(&state)?.db, enabled)
}

#[tauri::command]
pub async fn clear_learning_history(state: State<'_, AppState>) -> AppResult<()> {
    repo::clear_learning(&mut lock(&state)?.db)
}

#[tauri::command]
pub async fn record_preference_event(
    state: State<'_, AppState>,
    event: EventInput,
) -> AppResult<()> {
    repo::record_event(&mut lock(&state)?.db, event)
}

#[tauri::command]
pub async fn list_preference_suggestions(
    state: State<'_, AppState>,
) -> AppResult<Vec<SuggestionView>> {
    repo::list_suggestions(&lock(&state)?.db)
}

#[tauri::command]
pub async fn decide_preference_suggestion(
    state: State<'_, AppState>,
    id: i64,
    accept: bool,
) -> AppResult<()> {
    repo::decide_suggestion(&mut lock(&state)?.db, id, accept)
}

#[tauri::command]
pub async fn mark_meal_disliked(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    meals_repo::mark_disliked(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn suggest_substitutions(
    state: State<'_, AppState>,
    draft: MealDraft,
    position: usize,
    limit: Option<usize>,
) -> AppResult<SubstitutionResult> {
    repo::suggest_substitutions(&lock(&state)?.db, &draft, position, limit.unwrap_or(12))
}
