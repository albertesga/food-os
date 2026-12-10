//! IPC de informes y exportación (Fase 10). Capa fina: delega en `db::reports_repo` y
//! `db::export_repo`. Los diálogos de guardar se abren desde Rust (sin permisos de webview) y la
//! exportación usa una conexión propia para no bloquear la UI mientras escribe.
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use super::{lock, AppState};
use crate::db::export_repo::{self, BackupManifest, ExportRequest};
use crate::db::reports_repo;
use crate::domain::export::{pdf, report, Dataset, ExportFormat};
use crate::domain::reports::{MonthlyReport, WeeklyReport};
use crate::error::{AppError, AppResult};

#[tauri::command]
pub async fn get_monthly_report(
    state: State<'_, AppState>,
    month: String,
) -> AppResult<MonthlyReport> {
    reports_repo::monthly(&lock(&state)?.db, &month)
}

#[tauri::command]
pub async fn get_weekly_report(
    state: State<'_, AppState>,
    date: String,
) -> AppResult<WeeklyReport> {
    reports_repo::weekly(&lock(&state)?.db, &date)
}

pub(crate) fn sanitize(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    if s.is_empty() {
        "foodos".into()
    } else {
        s
    }
}

pub(crate) fn pick_save(
    app: &AppHandle,
    title: &str,
    file_name: &str,
    ext: &str,
) -> AppResult<Option<PathBuf>> {
    let Some(picked) = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(file_name)
        .add_filter(ext.to_uppercase(), &[ext])
        .blocking_save_file()
    else {
        return Ok(None);
    };
    picked
        .into_path()
        .map(Some)
        .map_err(|_| AppError::validation("file", "Ruta de fichero no válida."))
}

fn write_file(path: &PathBuf, bytes: &[u8]) -> AppResult<()> {
    std::fs::write(path, bytes)
        .map_err(|e| AppError::validation("file", format!("No se pudo guardar el fichero: {e}")))
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReportKind {
    Weekly,
    Monthly,
}

/// Genera el informe y lo guarda en el formato pedido. `key` = mes (AAAA-MM) o un día de la semana.
#[tauri::command]
pub async fn export_report(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: ReportKind,
    key: String,
    format: ExportFormat,
) -> AppResult<Option<String>> {
    let (stem, bytes) = {
        let g = lock(&state)?;
        match kind {
            ReportKind::Monthly => {
                let r = reports_repo::monthly(&g.db, &key)?;
                let b = match format {
                    ExportFormat::Pdf => pdf::render(&report::monthly_doc(&r), &r.generated_at),
                    ExportFormat::Csv => report::monthly_csv(&r),
                    ExportFormat::Json => serde_json::to_vec_pretty(&serde_json::json!({
                        "schema": crate::domain::export::SCHEMA, "dataset": "monthly_report", "report": r,
                    }))?,
                };
                (format!("informe-mensual-{}", r.month), b)
            }
            ReportKind::Weekly => {
                let r = reports_repo::weekly(&g.db, &key)?;
                let b = match format {
                    ExportFormat::Pdf => pdf::render(&report::weekly_doc(&r), &r.generated_at),
                    ExportFormat::Csv => report::weekly_csv(&r),
                    ExportFormat::Json => serde_json::to_vec_pretty(&serde_json::json!({
                        "schema": crate::domain::export::SCHEMA, "dataset": "weekly_report", "report": r,
                    }))?,
                };
                (format!("informe-semanal-{}", r.from), b)
            }
        }
    };
    let ext = format.extension();
    let Some(path) = pick_save(
        &app,
        "Exportar informe",
        &format!("{}.{ext}", sanitize(&stem)),
        ext,
    )?
    else {
        return Ok(None);
    };
    write_file(&path, &bytes)?;
    Ok(Some(file_name(&path)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub file_name: String,
    pub records: u64,
}

/// Conexión para exportar: propia si la BD está en fichero (no bloquea la UI).
fn export_conn(state: &State<'_, AppState>) -> AppResult<Option<rusqlite::Connection>> {
    let path = lock(state)?.db_path.clone();
    match path {
        Some(p) => Ok(Some(crate::db::open(&p)?)),
        None => Ok(None),
    }
}

#[tauri::command]
pub async fn export_dataset(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ExportRequest,
) -> AppResult<Option<ExportResult>> {
    let (from, to) = export_repo::range(&request)?;
    let ext = request.format.extension();
    let stem = if request.dataset.dated() && request.from.is_some() {
        format!("foodos-{}-{from}-{to}", request.dataset.key())
    } else {
        format!("foodos-{}", request.dataset.key())
    };
    let Some(path) = pick_save(
        &app,
        &format!("Exportar {}", request.dataset.label().to_lowercase()),
        &format!("{}.{ext}", sanitize(&stem)),
        ext,
    )?
    else {
        return Ok(None);
    };
    let f = std::fs::File::create(&path)
        .map_err(|e| AppError::validation("file", format!("No se pudo crear el fichero: {e}")))?;
    let mut w = std::io::BufWriter::new(f);
    let res = match export_conn(&state)? {
        Some(c) => {
            export_repo::write_dataset(&c, request.dataset, request.format, &from, &to, &mut w)
        }
        None => export_repo::write_dataset(
            &lock(&state)?.db,
            request.dataset,
            request.format,
            &from,
            &to,
            &mut w,
        ),
    };
    let res = res.and_then(|n| {
        std::io::Write::flush(&mut w).map_err(|e| AppError::validation("file", e.to_string()))?;
        Ok(n)
    });
    match res {
        Ok(records) => Ok(Some(ExportResult {
            file_name: file_name(&path),
            records,
        })),
        Err(e) => {
            drop(w);
            let _ = std::fs::remove_file(&path);
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn export_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<Option<BackupManifest>> {
    let Some(path) = pick_save(
        &app,
        "Copia completa de mis datos",
        "foodos-copia-completa.zip",
        "zip",
    )?
    else {
        return Ok(None);
    };
    let f = std::fs::File::create(&path)
        .map_err(|e| AppError::validation("file", format!("No se pudo crear el fichero: {e}")))?;
    let res = match export_conn(&state)? {
        Some(c) => export_repo::write_backup(&c, f),
        None => export_repo::write_backup(&lock(&state)?.db, f),
    };
    if res.is_err() {
        let _ = std::fs::remove_file(&path);
    }
    res.map(Some)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatasetInfo {
    pub dataset: Dataset,
    pub label: String,
    pub health_data: bool,
    pub dated: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportInfo {
    pub datasets: Vec<DatasetInfo>,
    pub intake_entries: i64,
    pub body_measurements: i64,
    pub health_notice: String,
}

pub const HEALTH_NOTICE: &str = "El fichero contendrá datos de salud (registros de lo que comes, objetivos o medidas corporales) sin cifrar. Guárdalo en un lugar seguro y no lo compartas sin pensarlo.";

#[tauri::command]
pub async fn get_export_info(state: State<'_, AppState>) -> AppResult<ExportInfo> {
    let (intake, body) = export_repo::health_counts(&lock(&state)?.db)?;
    Ok(ExportInfo {
        datasets: Dataset::ALL
            .iter()
            .map(|d| DatasetInfo {
                dataset: *d,
                label: d.label().into(),
                health_data: d.health_data(),
                dated: d.dated(),
            })
            .collect(),
        intake_entries: intake,
        body_measurements: body,
        health_notice: HEALTH_NOTICE.into(),
    })
}
