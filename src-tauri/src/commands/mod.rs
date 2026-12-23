//! Capa IPC fina: obtiene la conexión, delega en `handlers` y devuelve `Result<T, AppError>`.
//! Comandos `async`: Tauri los ejecuta fuera del hilo principal, así SQLite no bloquea la UI.
//! El `Mutex` es de std porque el guard nunca cruza un `.await`.
pub mod engine;
pub mod food_db;
pub mod generator;
pub mod handlers;
pub mod interop;
pub mod meals;
pub mod planner;
pub mod preferences;
pub mod prep;
pub mod recipe_week;
pub mod recipes;
pub mod reports;
pub mod shopping;
pub mod tracking;

pub use engine::*;
pub use food_db::*;
pub use generator::*;
pub use interop::*;
pub use meals::*;
pub use planner::*;
pub use preferences::*;
pub use prep::*;
pub use recipe_week::*;
pub use recipes::*;
pub use reports::*;
pub use shopping::*;
pub use tracking::*;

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
    /// Fichero de la BD, para abrir conexiones adicionales (importaciones en segundo plano).
    pub db_path: Option<std::path::PathBuf>,
}
pub type AppState = Mutex<AppStateInner>;

/// Conexiones auxiliares abiertas (vistas previas, exportaciones, importaciones en segundo plano).
/// El borrado total se niega mientras haya alguna y ninguna se abre durante el borrado.
static AUX_OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static WIPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) struct AuxConn(Connection);

impl std::ops::Deref for AuxConn {
    type Target = Connection;
    fn deref(&self) -> &Connection {
        &self.0
    }
}

impl Drop for AuxConn {
    fn drop(&mut self) {
        AUX_OPEN.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

pub(crate) fn open_aux(path: &std::path::Path) -> AppResult<AuxConn> {
    use std::sync::atomic::Ordering;
    AUX_OPEN.fetch_add(1, Ordering::SeqCst);
    if WIPING.load(Ordering::SeqCst) {
        AUX_OPEN.fetch_sub(1, Ordering::SeqCst);
        return Err(AppError::State("Se están borrando los datos.".into()));
    }
    match crate::db::open(path) {
        Ok(c) => Ok(AuxConn(c)),
        Err(e) => {
            AUX_OPEN.fetch_sub(1, Ordering::SeqCst);
            Err(e)
        }
    }
}

/// Marca el inicio del borrado si no hay conexiones auxiliares; el guard lo desmarca.
pub(crate) struct WipeGuard;
impl Drop for WipeGuard {
    fn drop(&mut self) {
        WIPING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}
pub(crate) fn begin_wipe() -> AppResult<WipeGuard> {
    use std::sync::atomic::Ordering;
    if WIPING.swap(true, Ordering::SeqCst) {
        return Err(AppError::State("Ya se están borrando los datos.".into()));
    }
    let g = WipeGuard;
    if AUX_OPEN.load(Ordering::SeqCst) > 0 {
        return Err(AppError::validation(
            "busy",
            "Hay una importación, vista previa o exportación en curso. Espera a que termine.",
        ));
    }
    Ok(g)
}

pub(crate) fn lock<'a>(s: &'a State<'_, AppState>) -> AppResult<MutexGuard<'a, AppStateInner>> {
    s.lock()
        .map_err(|_| AppError::State("estado bloqueado".into()))
}

#[tauri::command]
pub async fn get_onboarding_state(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    handlers::get_state(&lock(&state)?.db)
}

#[tauri::command]
pub async fn save_profile(state: State<'_, AppState>, profile: Profile) -> AppResult<Profile> {
    handlers::save_profile(&lock(&state)?.db, profile)
}

#[tauri::command]
pub async fn save_goals(state: State<'_, AppState>, goals: Goals) -> AppResult<Goals> {
    handlers::save_goals(&mut lock(&state)?.db, goals)
}

#[tauri::command]
pub async fn estimate_energy(
    state: State<'_, AppState>,
    adjustment_pct: Option<f64>,
) -> AppResult<EnergyEstimate> {
    handlers::estimate_energy(&lock(&state)?.db, adjustment_pct)
}

#[tauri::command]
pub async fn propose_macros(
    state: State<'_, AppState>,
    energy_kcal: f64,
) -> AppResult<MacroProposal> {
    handlers::propose_macros(&lock(&state)?.db, energy_kcal)
}

#[tauri::command]
pub async fn energy_distribution(
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    target_kcal: Option<f64>,
) -> AppResult<EnergyDistribution> {
    handlers::energy_distribution(protein_g, carbs_g, fat_g, target_kcal)
}

#[tauri::command]
pub async fn save_daily_targets(
    state: State<'_, AppState>,
    targets: DailyTargets,
) -> AppResult<DailyTargetsVersion> {
    handlers::save_daily_targets(&mut lock(&state)?.db, targets)
}

#[tauri::command]
pub async fn preview_meal_plan(
    state: State<'_, AppState>,
    meals: Vec<MealInput>,
) -> AppResult<MealPlan> {
    handlers::preview_meal_plan(&lock(&state)?.db, meals)
}

#[tauri::command]
pub async fn save_meal_schedule(
    state: State<'_, AppState>,
    meals: Vec<MealInput>,
) -> AppResult<MealPlan> {
    handlers::save_meal_schedule(&mut lock(&state)?.db, meals)
}

#[tauri::command]
pub async fn list_foods(state: State<'_, AppState>) -> AppResult<Vec<FoodView>> {
    handlers::list_foods(&lock(&state)?.db)
}

#[tauri::command]
pub async fn set_food_preferences(
    state: State<'_, AppState>,
    food_ids: Vec<String>,
    level: PreferenceLevel,
) -> AppResult<Vec<FoodView>> {
    handlers::set_food_preferences(&mut lock(&state)?.db, food_ids, level)
}

#[tauri::command]
pub async fn save_restrictions(
    state: State<'_, AppState>,
    restrictions: Restrictions,
) -> AppResult<Restrictions> {
    handlers::save_restrictions(&mut lock(&state)?.db, restrictions)
}

#[tauri::command]
pub async fn save_cooking_preferences(
    state: State<'_, AppState>,
    cooking: CookingPreferences,
) -> AppResult<CookingPreferences> {
    handlers::save_cooking(&mut lock(&state)?.db, cooking)
}

#[tauri::command]
pub async fn set_onboarding_step(state: State<'_, AppState>, step: u32) -> AppResult<u32> {
    handlers::set_step(&lock(&state)?.db, step)
}

#[tauri::command]
pub async fn complete_onboarding(state: State<'_, AppState>) -> AppResult<OnboardingState> {
    handlers::complete_onboarding(&lock(&state)?.db)
}
