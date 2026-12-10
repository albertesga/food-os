//! IPC de importación con vista previa, conectores y privacidad (Fase 10). Capa fina.
//! Los ficheros se eligen con el diálogo nativo desde Rust: la webview nunca envía rutas. Cada
//! vista previa devuelve un token de un solo uso que caduca a los 30 minutos y se invalida si el
//! fichero cambia (tamaño o fecha de modificación).
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::food_db::{extensions, source_allowed, start, Input, MAX_IMPORT_BYTES};
use super::{lock, AppState};
use crate::db::data_import_repo::{
    self as data, DataImportJob, DataKind, DataPreview, Decisions, Parsed, PreviewIssue,
};
use crate::db::foods_repo::{self, ConflictPolicy, FoodImportPreview, ImportSpec};
use crate::db::interop_repo::{self, ConnectorView, Suggestion};
use crate::domain::planner::DayActivity;
use crate::error::{AppError, AppResult};
use crate::import::{self, bundled, ImportFormat};

const TTL: Duration = Duration::from_secs(30 * 60);
const MAX_PREVIEWS: usize = 5;
/// Ficheros de alimentos grandes: la vista previa analiza solo los primeros registros.
const BIG_FILE: u64 = 50 * 1024 * 1024;
const BIG_FILE_RECORDS: u64 = 5_000;
const PREVIEW_DEADLINE: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    len: u64,
    modified: Option<SystemTime>,
}

fn stamp(p: &Path) -> AppResult<Stamp> {
    let m = std::fs::metadata(p)
        .map_err(|_| AppError::validation("file", "No se pudo leer el fichero."))?;
    Ok(Stamp {
        len: m.len(),
        modified: m.modified().ok(),
    })
}

enum Pending {
    Food {
        spec: ImportSpec,
        format: ImportFormat,
        input: FoodInput,
    },
    Data {
        parsed: Box<Parsed>,
        file_name: String,
        path: PathBuf,
        stamp: Stamp,
    },
}

enum FoodInput {
    File(PathBuf, Stamp),
    Bundled(&'static bundled::BundledDataset),
}

#[derive(Default)]
pub struct PreviewStore(Mutex<HashMap<String, (Instant, Pending)>>);

static SEQ: AtomicU64 = AtomicU64::new(1);

impl PreviewStore {
    fn put(&self, p: Pending) -> AppResult<String> {
        let mut m = self
            .0
            .lock()
            .map_err(|_| AppError::State("vista previa bloqueada".into()))?;
        m.retain(|_, (t, _)| t.elapsed() < TTL);
        while m.len() >= MAX_PREVIEWS {
            let Some(oldest) = m
                .iter()
                .min_by_key(|(_, (t, _))| *t)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            m.remove(&oldest);
        }
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let token = data::fnv(&format!("{nanos}:{}", SEQ.fetch_add(1, Ordering::Relaxed)));
        m.insert(token.clone(), (Instant::now(), p));
        Ok(token)
    }
    fn take(&self, token: &str) -> AppResult<Pending> {
        let mut m = self
            .0
            .lock()
            .map_err(|_| AppError::State("vista previa bloqueada".into()))?;
        match m.remove(token) {
            Some((t, p)) if t.elapsed() < TTL => Ok(p),
            _ => Err(AppError::validation(
                "token",
                "La vista previa ha caducado. Repítela.",
            )),
        }
    }
    fn clear(&self) {
        if let Ok(mut m) = self.0.lock() {
            m.clear();
        }
    }
}

fn changed() -> AppError {
    AppError::validation(
        "file",
        "El fichero ha cambiado desde la vista previa. Repite la vista previa.",
    )
}

fn pick(app: &AppHandle, title: &str, exts: &[&str]) -> AppResult<Option<PathBuf>> {
    let Some(picked) = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter("Datos", exts)
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    picked
        .into_path()
        .map(Some)
        .map_err(|_| AppError::validation("file", "Ruta de fichero no válida."))
}

fn name_of(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Conexión propia para análisis largos (no bloquea la UI); en tests, la principal.
fn side_conn(state: &State<'_, AppState>) -> AppResult<Option<super::AuxConn>> {
    let path = lock(state)?.db_path.clone();
    path.map(|p| super::open_aux(&p)).transpose()
}

// ── Alimentos ───────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodPreviewResult {
    pub token: String,
    pub file_name: String,
    pub source_id: String,
    pub format: ImportFormat,
    pub preview: FoodImportPreview,
}

fn food_preview(
    state: &State<'_, AppState>,
    spec: &ImportSpec,
    format: ImportFormat,
    input: &FoodInput,
) -> AppResult<FoodImportPreview> {
    let limit = match input {
        FoodInput::File(_, s) if s.len > BIG_FILE => Some(BIG_FILE_RECORDS),
        FoodInput::File(..) => None,
        FoodInput::Bundled(_) => Some(BIG_FILE_RECORDS),
    };
    let deadline = Instant::now() + PREVIEW_DEADLINE;
    let read = |sink: &mut import::Sink| match input {
        FoodInput::File(p, _) => {
            let f = std::fs::File::open(p)
                .map_err(|_| AppError::validation("file", "No se pudo abrir el fichero."))?;
            import::read(format, f, sink)
        }
        FoodInput::Bundled(d) => bundled::with_reader(d, |r| import::read(format, r, sink)),
    };
    match side_conn(state)? {
        Some(c) => foods_repo::preview_import(&c, spec, limit, deadline, read),
        None => foods_repo::preview_import(&lock(state)?.db, spec, limit, deadline, read),
    }
}

/// Elige un fichero de alimentos y lo analiza sin escribir. `None` si el usuario cancela.
#[tauri::command]
pub async fn preview_food_file(
    app: AppHandle,
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    source_id: String,
    format: ImportFormat,
    conflict_policy: ConflictPolicy,
) -> AppResult<Option<FoodPreviewResult>> {
    if !source_allowed(format, &source_id) {
        return Err(AppError::validation(
            "sourceId",
            "Esa fuente no corresponde al formato elegido.",
        ));
    }
    let Some(path) = pick(&app, "Elige el fichero de alimentos", extensions(format))? else {
        return Ok(None);
    };
    let st = stamp(&path)?;
    if st.len > MAX_IMPORT_BYTES {
        return Err(AppError::validation(
            "file",
            "El fichero supera el tamaño máximo (4 GiB).",
        ));
    }
    let spec = ImportSpec {
        source_id: source_id.clone(),
        format: format.label().into(),
        file_name: name_of(&path),
        conflict_policy,
        license_accepted: true,
    };
    let input = FoodInput::File(path, st);
    let preview = food_preview(&state, &spec, format, &input)?;
    let file_name = spec.file_name.clone();
    let token = store.put(Pending::Food {
        spec,
        format,
        input,
    })?;
    Ok(Some(FoodPreviewResult {
        token,
        file_name,
        source_id,
        format,
        preview,
    }))
}

#[tauri::command]
pub async fn preview_bundled_dataset(
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    dataset_id: String,
    conflict_policy: ConflictPolicy,
) -> AppResult<FoodPreviewResult> {
    let d = bundled::find(&dataset_id)?;
    let spec = ImportSpec {
        source_id: d.source_id.into(),
        format: ImportFormat::UsdaFdcJson.label().into(),
        file_name: d.file_name.into(),
        conflict_policy,
        license_accepted: true,
    };
    let input = FoodInput::Bundled(d);
    let preview = food_preview(&state, &spec, ImportFormat::UsdaFdcJson, &input)?;
    let token = store.put(Pending::Food {
        spec,
        format: ImportFormat::UsdaFdcJson,
        input,
    })?;
    Ok(FoodPreviewResult {
        token,
        file_name: d.file_name.into(),
        source_id: d.source_id.into(),
        format: ImportFormat::UsdaFdcJson,
        preview,
    })
}

/// Confirma una vista previa de alimentos: crea el trabajo y lo ejecuta en segundo plano.
#[tauri::command]
pub async fn confirm_food_import(
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    token: String,
    license_accepted: bool,
) -> AppResult<i64> {
    let Pending::Food {
        mut spec,
        format,
        input,
    } = store.take(&token)?
    else {
        return Err(AppError::validation(
            "token",
            "La vista previa no es de alimentos.",
        ));
    };
    spec.license_accepted = license_accepted;
    let input = match input {
        FoodInput::File(p, st) => {
            if stamp(&p)? != st {
                return Err(changed());
            }
            Input::File(p)
        }
        FoodInput::Bundled(d) => Input::Bundled(d),
    };
    start(&state, spec, format, input)
}

// ── Datos personales ────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPreviewResult {
    pub token: String,
    pub preview: DataPreview,
}

fn title(kind: DataKind) -> &'static str {
    match kind {
        DataKind::Meals => "Elige la exportación de comidas (JSON)",
        DataKind::Intake => "Elige el fichero de registros (JSON o CSV)",
        DataKind::AppleHealth => "Elige export.zip o export.xml de Apple Health",
        DataKind::Bodyos => "Elige el fichero de BODY OS (JSON)",
    }
}

#[tauri::command]
pub async fn preview_data_import(
    app: AppHandle,
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    kind: DataKind,
) -> AppResult<Option<DataPreviewResult>> {
    if let Some(c) = kind.connector() {
        interop_repo::ensure_enabled(&lock(&state)?.db, c)?;
    }
    let Some(path) = pick(&app, title(kind), kind.extensions())? else {
        return Ok(None);
    };
    let st = stamp(&path)?;
    let file_name = name_of(&path);
    let side = side_conn(&state)?;
    let parsed = {
        let g;
        let conn = match &side {
            Some(c) => c,
            None => {
                g = lock(&state)?;
                &g.db
            }
        };
        match data::parse_path(conn, kind, &path) {
            Ok(p) => p,
            Err(e) => {
                data::record_failure(conn, kind, &file_name, st.len, &e.to_string())?;
                return Err(e);
            }
        }
    };
    let preview = {
        let g;
        let conn = match &side {
            Some(c) => c,
            None => {
                g = lock(&state)?;
                &g.db
            }
        };
        data::preview(conn, &parsed, &file_name)?
    };
    let token = store.put(Pending::Data {
        parsed: Box::new(parsed),
        file_name,
        path,
        stamp: st,
    })?;
    Ok(Some(DataPreviewResult { token, preview }))
}

#[tauri::command]
pub async fn confirm_data_import(
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    token: String,
    decisions: Decisions,
) -> AppResult<DataImportJob> {
    let Pending::Data {
        parsed,
        file_name,
        path,
        stamp: st,
    } = store.take(&token)?
    else {
        return Err(AppError::validation(
            "token",
            "La vista previa no es de datos personales.",
        ));
    };
    if stamp(&path)? != st {
        return Err(changed());
    }
    let mut g = lock(&state)?;
    data::commit(&mut g.db, &parsed, &file_name, st.len, &decisions)
}

#[tauri::command]
pub async fn list_data_import_jobs(state: State<'_, AppState>) -> AppResult<Vec<DataImportJob>> {
    data::list_jobs(&lock(&state)?.db)
}

#[tauri::command]
pub async fn list_data_import_issues(
    state: State<'_, AppState>,
    job_id: i64,
) -> AppResult<Vec<PreviewIssue>> {
    data::list_issues(&lock(&state)?.db, job_id)
}

// ── Conectores y sugerencias ────────────────────────────────────────────────

#[tauri::command]
pub async fn list_connectors(state: State<'_, AppState>) -> AppResult<Vec<ConnectorView>> {
    interop_repo::list_connectors(&lock(&state)?.db)
}

#[tauri::command]
pub async fn grant_connector(
    state: State<'_, AppState>,
    connector_id: String,
) -> AppResult<ConnectorView> {
    interop_repo::grant(&mut lock(&state)?.db, &connector_id)
}

#[tauri::command]
pub async fn revoke_connector(
    state: State<'_, AppState>,
    connector_id: String,
    void_data: bool,
) -> AppResult<ConnectorView> {
    interop_repo::revoke(&mut lock(&state)?.db, &connector_id, void_data)
}

#[tauri::command]
pub async fn list_training_suggestions(
    state: State<'_, AppState>,
    from: String,
    to: String,
    pending_only: bool,
) -> AppResult<Vec<Suggestion>> {
    crate::domain::planner::dates::parse("from", &from)?;
    crate::domain::planner::dates::parse("to", &to)?;
    interop_repo::list_suggestions(&lock(&state)?.db, &from, &to, pending_only)
}

#[tauri::command]
pub async fn apply_training_suggestion(
    state: State<'_, AppState>,
    id: i64,
) -> AppResult<Vec<DayActivity>> {
    interop_repo::apply_suggestion(&mut lock(&state)?.db, id)
}

#[tauri::command]
pub async fn dismiss_training_suggestion(state: State<'_, AppState>, id: i64) -> AppResult<()> {
    interop_repo::dismiss_suggestion(&lock(&state)?.db, id)
}

// ── Privacidad ──────────────────────────────────────────────────────────────

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyInfo {
    pub db_path: Option<String>,
    pub network_access: bool,
    pub intake_entries: i64,
    pub body_measurements: i64,
    pub enabled_connectors: Vec<String>,
}

#[tauri::command]
pub async fn get_privacy_info(state: State<'_, AppState>) -> AppResult<PrivacyInfo> {
    let g = lock(&state)?;
    let (intake, body) = crate::db::export_repo::health_counts(&g.db)?;
    let enabled_connectors = interop_repo::list_connectors(&g.db)?
        .into_iter()
        .filter(|c| c.enabled)
        .map(|c| c.def.id.to_string())
        .collect();
    Ok(PrivacyInfo {
        db_path: g.db_path.as_ref().map(|p| p.display().to_string()),
        network_access: false,
        intake_entries: intake,
        body_measurements: body,
        enabled_connectors,
    })
}

pub const DELETE_WORD: &str = "BORRAR";

/// Borra TODOS los datos: elimina el fichero de la BD (y sus `-wal`/`-shm`), crea uno nuevo vacío y
/// relanza la importación de primer arranque. Exige escribir «BORRAR». No hay borrado parcial de
/// históricos (son inmutables).
#[tauri::command]
pub async fn delete_all_data(
    state: State<'_, AppState>,
    store: State<'_, PreviewStore>,
    confirmation: String,
) -> AppResult<()> {
    if confirmation.trim() != DELETE_WORD {
        return Err(AppError::validation(
            "confirmation",
            format!("Escribe {DELETE_WORD} para confirmar."),
        ));
    }
    let wiping = super::begin_wipe()?;
    let mut g = lock(&state)?;
    store.clear();
    let path = wipe(&mut g)?;
    drop(g);
    drop(wiping);
    super::spawn_first_run_import(path);
    Ok(())
}

/// Comprueba la confirmación de estado, cierra la BD, borra sus ficheros y abre una nueva vacía.
pub(crate) fn wipe(g: &mut super::AppStateInner) -> AppResult<PathBuf> {
    let running: i64 = g.db.query_row(
        "SELECT COUNT(*) FROM food_import_job WHERE status = 'running'",
        [],
        |r| r.get(0),
    )?;
    if running > 0 {
        return Err(AppError::validation(
            "import",
            "Hay una importación en curso. Espera a que termine.",
        ));
    }
    let Some(path) = g.db_path.clone() else {
        return Err(AppError::State("BD sin fichero".into()));
    };
    // Cierra la conexión antes de borrar el fichero.
    let old = std::mem::replace(&mut g.db, rusqlite::Connection::open_in_memory()?);
    old.close().map_err(|(_, e)| AppError::Db(e))?;
    let removed = remove_db_files(&path);
    // Pase lo que pase, la app vuelve a trabajar sobre el fichero (nunca en memoria).
    match crate::db::open(&path) {
        Ok(db) => g.db = db,
        Err(e) => {
            g.db_path = None;
            return Err(AppError::State(format!(
                "No se pudo reabrir la base de datos; reinicia la app: {e}"
            )));
        }
    }
    removed?;
    Ok(path)
}

/// Borra primero los ficheros auxiliares (WAL con posibles datos) y después el principal, y
/// comprueba que no queda ninguno.
fn remove_db_files(path: &Path) -> AppResult<()> {
    let with = |suffix: &str| {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        PathBuf::from(p)
    };
    for suffix in ["-wal", "-shm", "-journal", ""] {
        let p = with(suffix);
        if p.exists() {
            std::fs::remove_file(&p)
                .map_err(|e| AppError::State(format!("No se pudo borrar la base de datos: {e}")))?;
        }
    }
    if ["-wal", "-shm", "-journal", ""]
        .iter()
        .any(|s| with(s).exists())
    {
        return Err(AppError::State(
            "No se pudo borrar la base de datos por completo.".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borrar_todo_deja_una_bd_nueva_y_vacia() {
        let path = std::env::temp_dir().join(format!("foodos-wipe-{}.sqlite3", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let db = crate::db::open(&path).unwrap();
        db.execute(
            "INSERT INTO connector_state (connector_id, enabled, updated_at) VALUES ('bodyos_file', 1, 'x')",
            [],
        )
        .unwrap();
        let mut g = super::super::AppStateInner {
            db,
            db_path: Some(path.clone()),
        };
        wipe(&mut g).unwrap();
        let n: i64 =
            g.db.query_row("SELECT COUNT(*) FROM connector_state", [], |r| r.get(0))
                .unwrap();
        assert_eq!(n, 0);
        assert!(path.exists());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn tokens_caducan_y_son_de_un_solo_uso() {
        let s = PreviewStore::default();
        let t = s
            .put(Pending::Food {
                spec: ImportSpec {
                    source_id: "user".into(),
                    format: "canonical_csv".into(),
                    file_name: "x".into(),
                    conflict_policy: ConflictPolicy::Skip,
                    license_accepted: true,
                },
                format: ImportFormat::CanonicalCsv,
                input: FoodInput::Bundled(&bundled::DATASETS[0]),
            })
            .unwrap();
        assert!(s.take(&t).is_ok());
        assert!(s.take(&t).is_err());
        for _ in 0..8 {
            s.put(Pending::Food {
                spec: ImportSpec {
                    source_id: "user".into(),
                    format: "canonical_csv".into(),
                    file_name: "x".into(),
                    conflict_policy: ConflictPolicy::Skip,
                    license_accepted: true,
                },
                format: ImportFormat::CanonicalCsv,
                input: FoodInput::Bundled(&bundled::DATASETS[0]),
            })
            .unwrap();
        }
        assert_eq!(s.0.lock().unwrap().len(), MAX_PREVIEWS);
    }
}
