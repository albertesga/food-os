//! IPC de la compra y la despensa (Fase 8). Capa fina: delega en `db::shopping_repo`.
//! Exportar abre el diálogo nativo desde Rust (la webview nunca envía rutas) y escribe el fichero
//! elegido por el usuario; no requiere capabilities nuevas.
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::{lock, AppState};
use crate::db::shopping_repo::{
    self, FoodShoppingPref, GenerateInput, ListSummary, ListView, ManualItemInput,
    PantryMovementView, PlanCost, PlanScope, PriceInput, PriceRow, RefreshPreview, StatusInput,
};
use crate::domain::shopping::cost::MealCostComparison;
use crate::domain::shopping::export::{render, ExportFormat};
use crate::error::{AppError, AppResult};

#[tauri::command]
pub async fn generate_shopping_list(
    state: State<'_, AppState>,
    input: GenerateInput,
) -> AppResult<i64> {
    shopping_repo::generate_list(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn list_shopping_lists(state: State<'_, AppState>) -> AppResult<Vec<ListSummary>> {
    shopping_repo::list_lists(&lock(&state)?.db)
}

#[tauri::command]
pub async fn get_shopping_list(state: State<'_, AppState>, id: i64) -> AppResult<ListView> {
    shopping_repo::get_list(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn add_shopping_item(
    state: State<'_, AppState>,
    list_id: i64,
    item: ManualItemInput,
) -> AppResult<i64> {
    shopping_repo::add_manual_item(&lock(&state)?.db, list_id, item)
}

#[tauri::command]
pub async fn set_shopping_item_qty(
    state: State<'_, AppState>,
    id: i64,
    qty: Option<f64>,
) -> AppResult<()> {
    shopping_repo::set_item_qty(&lock(&state)?.db, id, qty)
}

#[tauri::command]
pub async fn set_shopping_item_checked(
    state: State<'_, AppState>,
    id: i64,
    checked: bool,
) -> AppResult<()> {
    shopping_repo::set_item_checked(&lock(&state)?.db, id, checked)
}

#[tauri::command]
pub async fn set_shopping_item_removed(
    state: State<'_, AppState>,
    id: i64,
    removed: bool,
) -> AppResult<()> {
    shopping_repo::set_item_removed(&lock(&state)?.db, id, removed)
}

#[tauri::command]
pub async fn set_shopping_item_status(
    state: State<'_, AppState>,
    id: i64,
    input: StatusInput,
) -> AppResult<()> {
    shopping_repo::set_item_status(&mut lock(&state)?.db, id, input)
}

#[tauri::command]
pub async fn rename_shopping_list(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> AppResult<()> {
    shopping_repo::rename_list(&lock(&state)?.db, id, &name)
}

#[tauri::command]
pub async fn set_shopping_list_flags(
    state: State<'_, AppState>,
    id: i64,
    favorite: Option<bool>,
    archived: Option<bool>,
) -> AppResult<()> {
    shopping_repo::set_list_flags(&lock(&state)?.db, id, favorite, archived)
}

#[tauri::command]
pub async fn copy_shopping_list(
    state: State<'_, AppState>,
    id: i64,
    name: Option<String>,
) -> AppResult<i64> {
    shopping_repo::create_from_list(&mut lock(&state)?.db, id, name)
}

#[tauri::command]
pub async fn preview_shopping_refresh(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<RefreshPreview> {
    shopping_repo::refresh_preview(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn apply_shopping_refresh(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<RefreshPreview> {
    shopping_repo::apply_refresh(&mut lock(&state)?.db, id)
}

/// Texto de la lista para copiar al portapapeles (lo copia la webview).
#[tauri::command]
pub async fn shopping_list_text(
    state: State<'_, AppState>,
    id: i64,
    format: ExportFormat,
) -> AppResult<String> {
    let data = shopping_repo::export_data(&lock(&state)?.db, id)?;
    Ok(render(&data, format))
}

/// Exporta a Markdown o CSV en la ruta que el usuario elija. `None` si cancela.
#[tauri::command]
pub async fn export_shopping_list(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    format: ExportFormat,
) -> AppResult<Option<String>> {
    // El texto se genera antes de abrir el diálogo para no retener el bloqueo de la BD.
    let data = shopping_repo::export_data(&lock(&state)?.db, id)?;
    let text = render(&data, format);
    let ext = format.extension();
    let stem: String = data
        .name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(60)
        .collect();
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Exportar lista de la compra")
        .set_file_name(format!(
            "{}.{ext}",
            if stem.is_empty() { "lista" } else { &stem }
        ))
        .add_filter(if ext == "csv" { "CSV" } else { "Markdown" }, &[ext])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_| AppError::validation("file", "Ruta de fichero no válida."))?;
    std::fs::write(&path, text)
        .map_err(|e| AppError::validation("file", format!("No se pudo guardar el fichero: {e}")))?;
    Ok(Some(
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    ))
}

#[tauri::command]
pub async fn add_food_price(state: State<'_, AppState>, input: PriceInput) -> AppResult<i64> {
    shopping_repo::add_price(&lock(&state)?.db, input)
}

#[tauri::command]
pub async fn list_food_prices(
    state: State<'_, AppState>,
    food_id: Option<String>,
) -> AppResult<Vec<PriceRow>> {
    shopping_repo::list_prices(&lock(&state)?.db, food_id.as_deref())
}

#[tauri::command]
pub async fn get_shopping_currency(state: State<'_, AppState>) -> AppResult<String> {
    shopping_repo::currency(&lock(&state)?.db)
}

#[tauri::command]
pub async fn set_shopping_currency(
    state: State<'_, AppState>,
    currency: String,
) -> AppResult<String> {
    shopping_repo::set_currency(&lock(&state)?.db, &currency)
}

#[tauri::command]
pub async fn set_food_shopping_pref(
    state: State<'_, AppState>,
    pref: FoodShoppingPref,
) -> AppResult<()> {
    shopping_repo::set_food_pref(&lock(&state)?.db, pref)
}

#[tauri::command]
pub async fn list_pantry_movements(
    state: State<'_, AppState>,
    limit: Option<u32>,
) -> AppResult<Vec<PantryMovementView>> {
    shopping_repo::list_movements(&lock(&state)?.db, limit.unwrap_or(100))
}

#[tauri::command]
pub async fn get_plan_cost(state: State<'_, AppState>, scope: PlanScope) -> AppResult<PlanCost> {
    shopping_repo::plan_cost(&lock(&state)?.db, scope)
}

#[tauri::command]
pub async fn compare_meal_costs(
    state: State<'_, AppState>,
    meal_ids: Vec<i64>,
) -> AppResult<Vec<MealCostComparison>> {
    shopping_repo::compare_meals(&lock(&state)?.db, &meal_ids)
}
