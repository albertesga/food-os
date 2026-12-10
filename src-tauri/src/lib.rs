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
            commands::get_preference_overview,
            commands::search_preference_foods,
            commands::get_food_verdicts,
            commands::set_food_levels,
            commands::set_preference_rule,
            commands::delete_preference_rule,
            commands::add_exclusions,
            commands::remove_exclusion,
            commands::get_review_hint,
            commands::review_food_restrictions,
            commands::clear_food_review,
            commands::set_food_availability,
            commands::upsert_pantry_items,
            commands::remove_pantry_items,
            commands::get_food_attributes,
            commands::set_food_attributes,
            commands::save_prep_settings,
            commands::set_learning_enabled,
            commands::clear_learning_history,
            commands::record_preference_event,
            commands::list_preference_suggestions,
            commands::decide_preference_suggestion,
            commands::mark_meal_disliked,
            commands::suggest_substitutions,
            commands::generate_meals,
            commands::optimize_meal,
            commands::get_plan,
            commands::get_week_summary,
            commands::add_plan_entry,
            commands::move_plan_entry,
            commands::reorder_plan_slot,
            commands::copy_plan_entry,
            commands::duplicate_plan_entry,
            commands::swap_plan_entries,
            commands::update_plan_entry,
            commands::remove_plan_entry,
            commands::use_latest_meal_version,
            commands::complete_plan_entry,
            commands::undo_plan_completion,
            commands::list_meal_log,
            commands::set_day_activities,
            commands::get_planner_settings,
            commands::save_planner_settings,
            commands::generate_shopping_list,
            commands::list_shopping_lists,
            commands::get_shopping_list,
            commands::add_shopping_item,
            commands::set_shopping_item_qty,
            commands::set_shopping_item_checked,
            commands::set_shopping_item_removed,
            commands::set_shopping_item_status,
            commands::rename_shopping_list,
            commands::set_shopping_list_flags,
            commands::copy_shopping_list,
            commands::preview_shopping_refresh,
            commands::apply_shopping_refresh,
            commands::shopping_list_text,
            commands::export_shopping_list,
            commands::add_food_price,
            commands::list_food_prices,
            commands::get_shopping_currency,
            commands::set_shopping_currency,
            commands::set_food_shopping_pref,
            commands::list_pantry_movements,
            commands::get_plan_cost,
            commands::compare_meal_costs,
            commands::get_batch_plan,
            commands::record_prep_batch,
            commands::list_prep_batches,
            commands::add_prep_batch_event,
            commands::get_food_safety_guide,
            commands::list_plan_templates,
            commands::save_plan_template,
            commands::template_from_plan,
            commands::delete_plan_template,
            commands::apply_plan_template,
            commands::preview_week_plan,
            commands::apply_week_preview,
            commands::get_tracking_day,
            commands::get_log_draft,
            commands::get_intake_draft,
            commands::log_intake,
            commands::correct_intake,
            commands::void_intake,
            commands::add_intake_note,
            commands::get_nutrition_analytics,
            commands::get_plan_vs_actual,
            commands::add_body_measurement,
            commands::void_body_measurement,
            commands::list_body_measurements,
            commands::set_whole_grain,
            commands::list_whole_grain,
        ])
        .run(tauri::generate_context!())
        .expect("error al iniciar FOOD OS");
}
