pub mod commands;
pub mod db;
pub mod domain;
pub mod error;
pub mod import;

use std::sync::Mutex;
use tauri::Manager;

use commands::{AppState, AppStateInner};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Solo se usa su API de Rust (el backend abre el diálogo); sin permisos para la webview.
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // La BD vive en el directorio de datos de la app; solo local, nunca se envía.
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let path = dir.join("food-os.sqlite3");
            let db = db::open(&path)?;
            db::foods_repo::fail_stale_jobs(&db)?;
            // Primer arranque: importa los alimentos USDA incluidos (CC0) en segundo plano.
            commands::spawn_first_run_import(path.clone());
            app.manage::<AppState>(Mutex::new(AppStateInner {
                db,
                db_path: Some(path),
            }));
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
            commands::list_food_sources,
            commands::list_food_groups,
            commands::search_foods,
            commands::get_food,
            commands::create_custom_food,
            commands::duplicate_food,
            commands::correct_food,
            commands::set_food_favorite,
            commands::link_food_to_concept,
            commands::list_bundled_datasets,
            commands::get_import_job,
            commands::list_import_jobs,
            commands::list_import_issues,
            commands::import_food_file,
            commands::import_bundled_dataset,
            commands::calculate_meal,
            commands::summarize_day,
            commands::distribute_meal_targets,
            commands::generate_targets,
            commands::evaluate_meal,
            commands::save_meal,
            commands::list_meals,
            commands::list_meal_tags,
            commands::get_meal,
            commands::duplicate_meal,
            commands::rename_meal,
            commands::update_meal_details,
            commands::set_meal_favorite,
            commands::set_meal_tags,
            commands::set_meal_image,
            commands::list_recent_foods,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar FOOD OS");
}
