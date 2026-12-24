//! Comandos IPC de la base de alimentos (Fase 2). Capa fina: deserializa, valida y delega en
//! `db::foods_repo`. Las importaciones corren en un hilo con su propia conexión SQLite para no
//! bloquear la UI; el progreso se consulta con `get_import_job`.
use std::path::PathBuf;
use tauri::State;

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

/// Aplica el mapeo curado catálogo → USDA (por FDC ID) a los registros sin vínculo. Acción
/// explícita del usuario para bases importadas antes de que existiera el mapeo.
#[tauri::command]
pub async fn apply_catalog_links(state: State<'_, AppState>) -> AppResult<usize> {
    crate::db::catalog_links::apply(&lock(&state)?.db, None)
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

pub(crate) const MAX_IMPORT_BYTES: u64 = 4 * 1024 * 1024 * 1024;

fn fail_job(path: &std::path::Path, job: i64, msg: &str) {
    if let Ok(c) = rusqlite::Connection::open(path) {
        let _ = c.execute(
            "UPDATE food_import_job SET status = 'failed', failure = ?1 WHERE id = ?2 AND status = 'running'",
            rusqlite::params![msg, job],
        );
    }
}

pub(crate) enum Input {
    File(PathBuf),
    Bundled(&'static bundled::BundledDataset),
}

/// Crea el trabajo y lo ejecuta en segundo plano con otra conexión a la misma BD.
pub(crate) fn start(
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
        let Ok(conn) = super::open_aux(&path) else {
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

pub(crate) fn extensions(format: ImportFormat) -> &'static [&'static str] {
    match format {
        ImportFormat::CanonicalCsv | ImportFormat::OffCsv | ImportFormat::LabelCsv => {
            &["csv", "tsv", "txt"]
        }
        ImportFormat::CanonicalJson | ImportFormat::OffJsonl => &["json", "jsonl"],
        ImportFormat::UsdaFdcJson | ImportFormat::OffProductJson => &["json"],
    }
}

pub(crate) fn source_allowed(format: ImportFormat, source_id: &str) -> bool {
    match format {
        ImportFormat::UsdaFdcJson => source_id.starts_with("usda-fdc-"),
        ImportFormat::OffCsv | ImportFormat::OffJsonl | ImportFormat::OffProductJson => {
            source_id == "off"
        }
        // Etiquetas propias: siempre «Introducido por el usuario».
        ImportFormat::LabelCsv => source_id == "user",
        // Un fichero propio no puede etiquetarse con la procedencia de una fuente oficial.
        ImportFormat::CanonicalCsv | ImportFormat::CanonicalJson => {
            !matches!(source_id, "foodos-catalog" | "off") && !source_id.starts_with("usda-fdc-")
        }
    }
}

/// Datasets que se importan solos en el primer arranque (CC0). FNDDS queda para importar a mano.
pub const FIRST_RUN: [&str; 2] = ["usda-foundation-2026-10", "usda-sr-legacy-2018-04"];

/// Importa `datasets` uno tras otro en el primer arranque (base sin trabajos de importación) o,
/// si un trabajo automático quedó interrumpido porque la app se cerró, reanuda los que no se
/// completaron (omitiendo duplicados). No reintenta otros fallos. Devuelve los trabajos creados.
pub fn first_run_import(conn: &rusqlite::Connection, datasets: &[&str]) -> AppResult<Vec<i64>> {
    let pending = pending_first_run(conn, datasets)?;
    let datasets: Vec<&str> = datasets
        .iter()
        .copied()
        .filter(|d| pending.contains(d))
        .collect();
    // Se registran todos antes de empezar: mientras quede alguno pendiente hay un trabajo en curso y
    // la interfaz sabe que los datos aún no están completos (también entre un dataset y el siguiente).
    let mut jobs = Vec::new();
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
        jobs.push((d, job));
    }
    let mut failure = None;
    for (d, job) in &jobs {
        let (d, job) = (*d, *job);
        let read = |sink: &mut import::Sink| {
            bundled::with_reader(d, |r| import::read(ImportFormat::UsdaFdcJson, r, sink))
        };
        if let Err(e) = foods_repo::run_import(conn, job, ConflictPolicy::Skip, read) {
            let _ = conn.execute(
                "UPDATE food_import_job SET status = 'failed', failure = ?1, finished_at = strftime('%Y-%m-%dT%H:%M:%SZ','now') WHERE id = ?2 AND status = 'running'",
                rusqlite::params![e.to_string(), job],
            );
        }
        // Un fallo al vincular no debe dejar los demás trabajos sin ejecutar («en curso» para siempre).
        if let Err(e) = link_imported(conn, d.file_name) {
            failure.get_or_insert(e);
        }
    }
    match failure {
        Some(e) => Err(e),
        None => Ok(jobs.into_iter().map(|(_, job)| job).collect()),
    }
}

/// Aplica el mapeo curado a lo importado de `file`, incluido lo que dejó un trabajo interrumpido.
fn link_imported(conn: &rusqlite::Connection, file: &str) -> AppResult<()> {
    let jobs: Vec<i64> = conn
        .prepare("SELECT id FROM food_import_job WHERE file_name = ?1")?
        .query_map([file], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    crate::db::catalog_links::apply(conn, Some(&jobs))?;
    Ok(())
}

/// Último estado de los trabajos de un fichero incluido: (completado alguna vez, último fallo).
fn job_state(conn: &rusqlite::Connection, file: &str) -> AppResult<(bool, Option<Option<String>>)> {
    let done: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM food_import_job WHERE file_name = ?1 AND status = 'completed')",
        [file],
        |r| r.get(0),
    )?;
    let last: Option<Option<String>> = conn
        .query_row(
            "SELECT failure FROM food_import_job WHERE file_name = ?1 AND status = 'failed' ORDER BY id DESC LIMIT 1",
            [file],
            |r| r.get(0),
        )
        .map(Some)
        .or_else(|e| match e {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            e => Err(e),
        })?;
    Ok((done, last))
}

/// Datasets de `datasets` que tocan importar ahora (ver `first_run_import`).
fn pending_first_run<'a>(
    conn: &rusqlite::Connection,
    datasets: &[&'a str],
) -> AppResult<Vec<&'a str>> {
    let jobs: i64 = conn.query_row("SELECT COUNT(*) FROM food_import_job", [], |r| r.get(0))?;
    if jobs == 0 {
        return Ok(datasets.to_vec());
    }
    let mut states = Vec::new();
    for id in datasets {
        states.push((*id, job_state(conn, bundled::find(id)?.file_name)?));
    }
    let interrupted =
        |f: &Option<Option<String>>| matches!(f, Some(Some(m)) if m == foods_repo::INTERRUPTED);
    if !states
        .iter()
        .any(|(_, (done, last))| !done && interrupted(last))
    {
        return Ok(vec![]);
    }
    Ok(states
        .into_iter()
        // Sin completar y sin un fallo real (que no se reintenta solo).
        .filter(|(_, (done, last))| !done && (last.is_none() || interrupted(last)))
        .map(|(id, _)| id)
        .collect())
}

/// Lanza `first_run_import` en segundo plano con su propia conexión.
pub fn spawn_first_run_import(path: PathBuf) {
    std::thread::spawn(move || {
        if let Ok(conn) = super::open_aux(&path) {
            let _ = first_run_import(&conn, &FIRST_RUN);
        }
    });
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
        assert!(pending_first_run(&c, &FIRST_RUN).unwrap().is_empty());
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

    #[test]
    fn primer_arranque_interrumpido_se_reanuda() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        // Simula un cierre a mitad: el trabajo seguía en curso y SR Legacy ni empezó.
        c.execute(
            "UPDATE food_import_job SET status = 'running' WHERE id = ?1",
            [jobs[0]],
        )
        .unwrap();
        foods_repo::fail_stale_jobs(&c).unwrap();
        let before: i64 = c
            .query_row("SELECT COUNT(*) FROM food", [], |r| r.get(0))
            .unwrap();
        let again = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        assert_eq!(again.len(), 1);
        let job = foods_repo::get_job(&c, again[0]).unwrap();
        assert_eq!(job.status, "completed", "{job:?}");
        assert_eq!(job.imported, 0, "omite duplicados: {job:?}");
        let after: i64 = c
            .query_row("SELECT COUNT(*) FROM food", [], |r| r.get(0))
            .unwrap();
        assert_eq!(before, after);
        // Ya completado: no se vuelve a lanzar.
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
    }

    #[test]
    fn el_primer_arranque_vincula_el_catalogo_por_fdc_id() {
        let c = open_in_memory();
        first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        // FDC 2646170 «Chicken, breast, boneless, skinless, raw» → «Pechuga de pollo».
        let concept: Option<String> = c
            .query_row(
                "SELECT concept_id FROM food WHERE source_id = 'usda-fdc-foundation' AND source_food_id = '2646170'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(concept.as_deref(), Some("chicken-breast"));
        // Búsqueda en español por el nombre del concepto.
        let page = foods_repo::search(
            &c,
            &SearchQuery {
                text: Some("pechuga pollo".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(page
            .items
            .iter()
            .any(|i| i.id == "usda-fdc-foundation:2646170"));
        // Favorito del onboarding (concepto) → aparece en «Favoritos».
        c.execute(
            "INSERT INTO food_preference (food_id, level, updated_at) VALUES ('chicken-breast', 'love', '2026-12-10T00:00:00Z')",
            [],
        )
        .unwrap();
        let favs = foods_repo::search(
            &c,
            &SearchQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(favs
            .items
            .iter()
            .any(|i| i.id == "usda-fdc-foundation:2646170"));
        // Un vínculo deshecho por el usuario no se rehace solo.
        foods_repo::link_concept(&c, "usda-fdc-foundation:2646170", None).unwrap();
        crate::db::catalog_links::apply(&c, Some(&[])).unwrap();
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
        let after: Option<String> = c
            .query_row(
                "SELECT concept_id FROM food WHERE id = 'usda-fdc-foundation:2646170'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after, None);
    }

    #[test]
    fn un_fallo_real_no_se_reintenta() {
        let c = open_in_memory();
        let jobs = first_run_import(&c, &["usda-foundation-2026-10"]).unwrap();
        c.execute(
            "UPDATE food_import_job SET status = 'failed', failure = 'fichero dañado' WHERE id = ?1",
            [jobs[0]],
        )
        .unwrap();
        assert!(first_run_import(&c, &["usda-foundation-2026-10"])
            .unwrap()
            .is_empty());
    }
}
