//! Capa IPC fina: obtiene la conexión, delega en `handlers` y devuelve `Result<T, AppError>`.
pub mod handlers;

use rusqlite::Connection;
use std::sync::{Mutex, MutexGuard};
use tauri::State;

use crate::db::repo::DailyTargetsVersion;
use crate::domain::cooking::CookingPreferences;
use crate::domain::foods::{PreferenceLevel, Restrictions};
use crate::domain::meals::{MealInput, MealPlan};
use crate::domain::nutrition::{DailyTargets, EnergyDistribution, EnergyEstimate, MacroProposal};
use crate::domain::profile::{Goals, Profile};
use crate::error::{AppError, AppResult};
use handlers::{FoodView, OnboardingState};

pub struct AppStateInner {
    pub db: Connection,
}
pub type AppState = Mutex<AppStateInner>;

fn lock<'a>(s: &'a State<'_, AppState>) -> AppResult<MutexGuard<'a, AppStateInner>> {
    s.lock()
        .map_err(|_| AppError::State("estado bloqueado".into()))
}

#[tauri::command]
pub fn get_onboarding_state(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    handlers::get_state(&lock(&state)?.db)
}

#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, profile: Profile) -> AppResult<Profile> {
    handlers::save_profile(&lock(&state)?.db, profile)
}

#[tauri::command]
pub fn save_goals(state: State<'_, AppState>, goals: Goals) -> AppResult<Goals> {
    handlers::save_goals(&mut lock(&state)?.db, goals)
}

#[tauri::command]
pub fn estimate_energy(
    state: State<'_, AppState>,
    adjustment_pct: Option<f64>,
) -> AppResult<EnergyEstimate> {
    handlers::estimate_energy(&lock(&state)?.db, adjustment_pct)
}

#[tauri::command]
pub fn propose_macros(state: State<'_, AppState>, energy_kcal: f64) -> AppResult<MacroProposal> {
    handlers::propose_macros(&lock(&state)?.db, energy_kcal)
}

#[tauri::command]
pub fn energy_distribution(
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    target_kcal: Option<f64>,
) -> AppResult<EnergyDistribution> {
    handlers::energy_distribution(protein_g, carbs_g, fat_g, target_kcal)
}

#[tauri::command]
pub fn save_daily_targets(
    state: State<'_, AppState>,
    targets: DailyTargets,
) -> AppResult<DailyTargetsVersion> {
    handlers::save_daily_targets(&mut lock(&state)?.db, targets)
}

#[tauri::command]
pub fn preview_meal_plan(state: State<'_, AppState>, meals: Vec<MealInput>) -> AppResult<MealPlan> {
    handlers::preview_meal_plan(&lock(&state)?.db, meals)
}

#[tauri::command]
pub fn save_meal_schedule(
    state: State<'_, AppState>,
    meals: Vec<MealInput>,
) -> AppResult<MealPlan> {
    handlers::save_meal_schedule(&mut lock(&state)?.db, meals)
}

#[tauri::command]
pub fn list_foods(state: State<'_, AppState>) -> AppResult<Vec<FoodView>> {
    handlers::list_foods(&lock(&state)?.db)
}

#[tauri::command]
pub fn set_food_preferences(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
    level: PreferenceLevel,
) -> AppResult<Vec<FoodView>> {
    handlers::set_food_preferences(&mut lock(&state)?.db, food_ids, level)
}

#[tauri::command]
pub fn save_restrictions(
    state: State<'_, AppState>,
    restrictions: Restrictions,
) -> AppResult<Restrictions> {
    handlers::save_restrictions(&mut lock(&state)?.db, restrictions)
}

#[tauri::command]
pub fn save_cooking_preferences(
    state: State<'_, AppState>,
    cooking: CookingPreferences,
) -> AppResult<CookingPreferences> {
    handlers::save_cooking(&mut lock(&state)?.db, cooking)
}

#[tauri::command]
pub fn set_onboarding_step(state: State<'_, AppState>, step: u32) -> AppResult<u32> {
    handlers::set_step(&lock(&state)?.db, step)
}

#[tauri::command]
pub fn complete_onboarding(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    handlers::complete_onboarding(&lock(&state)?.db)
}
