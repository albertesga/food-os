pub mod commands;
pub mod db;
pub mod domain;
pub mod error;

use std::sync::Mutex;
use tauri::Manager;

use commands::{AppState, AppStateInner};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // La BD vive en el directorio de datos de la app; solo local, nunca se envía.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let db = db::open(&dir.join("food-os.sqlite3"))?;
            app.manage::<AppState>(Mutex::new(AppStateInner { db }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_onboarding_state,
            commands::save_profile,
            commands::save_goals,
            commands::estimate_energy,
            commands::propose_macros,
            commands::energy_distribution,
            commands::save_daily_targets,
            commands::preview_meal_plan,
            commands::save_meal_schedule,
            commands::list_foods,
            commands::set_food_preferences,
            commands::save_restrictions,
            commands::save_cooking_preferences,
            commands::set_onboarding_step,
            commands::complete_onboarding,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar FOOD OS");
}
