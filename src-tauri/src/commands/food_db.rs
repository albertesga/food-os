//! Comandos IPC de la base de alimentos (Fase 2). Capa fina: deserializa, valida y delega en
//! `db::foods_repo`. Las importaciones corren en un hilo con su propia conexión SQLite para no
//! bloquear la UI; el progreso se consulta con `get_import_job`.
use std::path::PathBuf;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::{lock, AppState};
use crate::db::foods_repo::{
    self, ConflictPolicy, CustomFoodInput, FoodDetail, FoodGroupView, FoodSourceView, ImportIssue,
    ImportJob, ImportSpec, SearchPage, SearchQuery,
};
use crate::error::{AppError, AppResult};
use crate::import::{self, bundled, ImportFormat};

fn check_id(id: &str) -> AppResult<()> {
    if id.is_empty() || id.len() > 200 {
        return Err(AppError::validation("id", "Identificador no válido."));
    }
    Ok(())
}

#[tauri::command]
pub async fn list_food_sources(state: State<'_, AppState>) -> AppResult<Vec<FoodSourceView>> {
    foods_repo::list_sources(&lock(&state)?.db)
}

#[tauri::command]
pub async fn list_food_groups(state: State<'_, AppState>) -> AppResult<Vec<FoodGroupView>> {
    foods_repo::list_groups(&lock(&state)?.db)
}

#[tauri::command]
pub async fn search_foods(state: State<'_, AppState>, query: SearchQuery) -> AppResult<SearchPage> {
    if query.text.as_deref().is_some_and(|t| t.len() > 200) {
        return Err(AppError::validation("text", "Búsqueda demasiado larga."));
    }
    foods_repo::search(&lock(&state)?.db, &query)
}

#[tauri::command]
pub async fn get_food(state: State<'_, AppState>, id: String) -> AppResult<FoodDetail> {
    check_id(&id)?;
    foods_repo::get_food(&lock(&state)?.db, &id)
}

#[tauri::command]
pub async fn create_custom_food(
    state: State<'_, AppState>,
    input: CustomFoodInput,
) -> AppResult<FoodDetail> {
    foods_repo::create_custom(&mut lock(&state)?.db, input)
}

#[tauri::command]
pub async fn duplicate_food(state: State<'_, AppState>, id: String) -> AppResult<FoodDetail> {
    check_id(&id)?;
    foods_repo::duplicate(&mut lock(&state)?.db, &id)
}

#[tauri::command]
pub async fn correct_food(
    state: State<'_, AppState>,
    id: String,
    input: CustomFoodInput,
) -> AppResult<FoodDetail> {
    check_id(&id)?;
    foods_repo::correct(&mut lock(&state)?.db, &id, input)
}

#[tauri::command]
pub async fn set_food_favorite(
    state: State<'_, AppState>,
    id: String,
    favorite: bool,
) -> AppResult<bool> {
    check_id(&id)?;
    foods_repo::set_favorite(&lock(&state)?.db, &id, favorite)
}

#[tauri::command]
pub async fn link_food_to_concept(
    state: State<'_, AppState>,
    id: String,
    concept_id: Option<String>,
) -> AppResult<FoodDetail> {
    check_id(&id)?;
    foods_repo::link_concept(&lock(&state)?.db, &id, concept_id.as_deref())
}

#[tauri::command]
pub async fn list_bundled_datasets() -> AppResult<Vec<bundled::BundledDataset>> {
    Ok(bundled::DATASETS.to_vec())
}

#[tauri::command]
pub async fn get_import_job(state: State<'_, AppState>, id: i64) -> AppResult<ImportJob> {
    foods_repo::get_job(&lock(&state)?.db, id)
}

#[tauri::command]
pub async fn list_import_jobs(state: State<'_, AppState>) -> AppResult<Vec<ImportJob>> {
    foods_repo::list_jobs(&lock(&state)?.db)
}

#[tauri::command]
pub async fn list_import_issues(
    state: State<'_, AppState>,
    job_id: i64,
    kind: Option<String>,
    offset: Option<u32>,
) -> AppResult<Vec<ImportIssue>> {
    foods_repo::list_issues(
        &lock(&state)?.db,
        job_id,
        kind.as_deref(),
        200,
        offset.unwrap_or(0),
    )
}

const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn fail_job(path: &std::path::Path, job: i64, msg: &str) {
    if let Ok(c) = rusqlite::Connection::open(path) {
        let _ = c.execute(
            "UPDATE food_import_job SET status = 'failed', failure = ?1 WHERE id = ?2 AND status = 'running'",
            rusqlite::params![msg, job],
        );
    }
}

enum Input {
    File(PathBuf),
    Bundled(&'static bundled::BundledDataset),
}

/// Crea el trabajo y lo ejecuta en segundo plano con otra conexión a la misma BD.
fn start(
    state: &State<'_, AppState>,
    spec: ImportSpec,
    format: ImportFormat,
    input: Input,
) -> AppResult<i64> {
    let (job, path) = {
        let g = lock(state)?;
        let path = g
            .db_path
            .clone()
            .ok_or_else(|| AppError::State("BD sin fichero".into()))?;
        let running: i64 = g.db.query_row(
            "SELECT COUNT(*) FROM food_import_job WHERE status = 'running'",
            [],
            |r| r.get(0),
        )?;
        if running > 0 {
            return Err(AppError::validation(
                "import",
                "Ya hay una importación en curso. Espera a que termine.",
            ));
        }
        if let Input::File(p) = &input {
            let len = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            if len > MAX_IMPORT_BYTES {
                return Err(AppError::validation(
                    "file",
                    "El fichero supera el tamaño máximo (4 GiB).",
                ));
            }
        }
        (foods_repo::create_job(&g.db, &spec)?, path)
    };
    let policy = spec.conflict_policy;
    std::thread::spawn(move || {
        let Ok(conn) = crate::db::open(&path) else {
            fail_job(&path, job, "No se pudo abrir la base de datos.");
            return;
        };
        let read = |sink: &mut import::Sink| match &input {
            Input::File(p) => {
                let f = std::fs::File::open(p)
                    .map_err(|_| AppError::validation("file", "No se pudo abrir el fichero."))?;
                import::read(format, f, sink)
            }
            Input::Bundled(d) => bundled::with_reader(d, |r| import::read(format, r, sink)),
        };
        if let Err(e) = foods_repo::run_import(&conn, job, policy, read) {
            let _ = conn.execute(
                "UPDATE food_import_job SET status = 'failed', failure = ?1, finished_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?2 AND status = 'running'",
                rusqlite::params![e.to_string(), job],
            );
        }
    });
    Ok(job)
}

fn source_allowed(format: ImportFormat, source_id: &str) -> bool {
    match format {
        ImportFormat::UsdaFdcJson => source_id.starts_with("usda-fdc-"),
        ImportFormat::OffCsv | ImportFormat::OffJsonl => source_id == "off",
        // Un fichero propio no puede etiquetarse con la procedencia de una fuente oficial.
        ImportFormat::CanonicalCsv | ImportFormat::CanonicalJson => {
            !matches!(source_id, "foodos-catalog" | "off") && !source_id.starts_with("usda-fdc-")
        }
    }
}

/// Abre el diálogo nativo desde Rust (la webview nunca envía rutas) e importa el fichero.
/// Devuelve `None` si el usuario cancela.
#[tauri::command]
pub async fn import_food_file(
    app: AppHandle,
    state: State<'_, AppState>,
    source_id: String,
    format: ImportFormat,
    conflict_policy: ConflictPolicy,
    license_accepted: bool,
) -> AppResult<Option<i64>> {
    if !source_allowed(format, &source_id) {
        return Err(AppError::validation(
            "sourceId",
            "Esa fuente no corresponde al formato elegido.",
        ));
    }
    let exts: &[&str] = match format {
        ImportFormat::CanonicalCsv | ImportFormat::OffCsv => &["csv", "tsv", "txt"],
        ImportFormat::CanonicalJson | ImportFormat::OffJsonl => &["json", "jsonl"],
        ImportFormat::UsdaFdcJson => &["json"],
    };
    let Some(picked) = app
        .dialog()
        .file()
        .set_title("Elige el fichero a importar")
        .add_filter("Datos", exts)
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|_| AppError::validation("file", "Ruta de fichero no válida."))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let spec = ImportSpec {
        source_id,
        format: format.label().into(),
        file_name,
        conflict_policy,
        license_accepted,
    };
    start(&state, spec, format, Input::File(path)).map(Some)
}

/// Datasets que se importan solos en el primer arranque (CC0). FNDDS queda para importar a mano.
pub const FIRST_RUN: [&str; 2] = ["usda-foundation-2026-10", "usda-sr-legacy-2018-04"];

/// Importa `datasets` uno tras otro si la base no tiene ningún trabajo de importación (primer
/// arranque). Devuelve los trabajos creados; vacío si no tocaba. No reintenta fallos.
pub fn first_run_import(conn: &rusqlite::Connection, datasets: &[&str]) -> AppResult<Vec<i64>> {
    let jobs: i64 = conn.query_row("SELECT COUNT(*) FROM food_import_job", [], |r| r.get(0))?;
    if jobs > 0 {
        return Ok(vec![]);
    }
    let mut created = Vec::new();
    for id in datasets {
        let d = bundled::find(id)?;
        let job = foods_repo::create_job(
            conn,
            &ImportSpec {
                source_id: d.source_id.into(),
                format: ImportFormat::UsdaFdcJson.label().into(),
                file_name: d.file_name.into(),
                conflict_policy: ConflictPolicy::Skip,
                // Dominio público (CC0): no hay condiciones que aceptar.
                license_accepted: true,
            },
        )?;
        created.push(job);
        let read = |sink: &mut import::Sink| {
            bundled::with_reader(d, |r| import::read(ImportFormat::UsdaFdcJson, r, sink))
        };
        if let Err(e) = foods_repo::run_import(conn, job, ConflictPolicy::Skip, read) {
            let _ = conn.execute(
                "UPDATE food_import_job SET status = 'failed', failure = ?1, finished_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?2 AND status = 'running'",
                rusqlite::params![e.to_string(), job],
            );
        }
    }
    Ok(created)
}

/// Lanza `first_run_import` en segundo plano con su propia conexión.
pub fn spawn_first_run_import(path: PathBuf) {
    std::thread::spawn(move || {
        if let Ok(conn) = crate::db::open(&path) {
            let _ = first_run_import(&conn, &FIRST_RUN);
        }
    });
}

#[tauri::command]
pub async fn import_bundled_dataset(
    state: State<'_, AppState>,
    dataset_id: String,
    conflict_policy: ConflictPolicy,
    license_accepted: bool,
) -> AppResult<i64> {
    let d = bundled::find(&dataset_id)?;
    let spec = ImportSpec {
        source_id: d.source_id.into(),
        format: ImportFormat::UsdaFdcJson.label().into(),
        file_name: d.file_name.into(),
        conflict_policy,
        license_accepted,
    };
    start(&state, spec, ImportFormat::UsdaFdcJson, Input::Bundled(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn primer_arranque_importa_una_sola_vez() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        assert_eq!(jobs.len(), 1);
        let job = foods_repo::get_job(&c, jobs[0]).unwrap();
        assert_eq!(job.status, "completed", "{job:?}");
        assert!(job.imported > 300, "{job:?}");
        let page = foods_repo::search(
            &c,
            &SearchQuery {
                text: Some("broccoli".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(!page.items.is_empty());
        // Arranques posteriores: no se repite.
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
        assert_eq!(
            FIRST_RUN
                .iter()
                .map(|id| bundled::find(id).is_ok())
                .filter(|x| *x)
                .count(),
            2
        );
    }
}
