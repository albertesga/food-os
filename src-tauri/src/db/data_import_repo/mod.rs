//! Importación de datos personales con vista previa (Fase 10): comidas y registros de ingesta
//! (exportación JSON de FOOD OS o CSV), exportación de Apple Health y ficheros BODY OS.
//! Dos pasos: `parse_path` + `preview` (no escribe) y `commit` (una transacción). Nunca modifica,
//! anula ni borra registros existentes: los duplicados se omiten y los días que ya tienen datos
//! solo se añaden si el usuario los incluye explícitamente.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{meals_repo, planner_repo, repo, tracking_repo};
use crate::domain::builder::{BuilderIngredient, MealDraft, PlateFormat};
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::export::SCHEMA;
use crate::domain::interop::apple_health::HealthItem;
use crate::domain::interop::bodyos::{self, TrainingDay};
use crate::domain::interop::connectors::{APPLE_HEALTH, BODYOS};
use crate::domain::interop::{RowIssue, SuggestedActivity};
use crate::domain::tracking::body::MeasurementInput;
use crate::domain::tracking::intake::{IntakeSource, LogItem, ValueKind};
use crate::error::{AppError, AppResult};

/// Tamaño máximo de un fichero de datos personales (Apple Health puede ocupar varios GB).
pub const MAX_JSON_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_HEALTH_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_ISSUES: usize = 200;
const SAMPLE: usize = 20;
/// Diferencia relativa a partir de la cual se avisa de que los totales del fichero no coinciden
/// con lo recalculado (criterio FOOD OS).
const TOTALS_TOLERANCE: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataKind {
    Meals,
    Intake,
    AppleHealth,
    Bodyos,
}

impl DataKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DataKind::Meals => "meals",
            DataKind::Intake => "intake",
            DataKind::AppleHealth => "apple_health",
            DataKind::Bodyos => "bodyos",
        }
    }
    pub fn connector(self) -> Option<&'static str> {
        match self {
            DataKind::AppleHealth => Some(APPLE_HEALTH),
            DataKind::Bodyos => Some(BODYOS),
            _ => None,
        }
    }
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            DataKind::Meals | DataKind::Bodyos => &["json"],
            DataKind::Intake => &["json", "csv"],
            DataKind::AppleHealth => &["zip", "xml"],
        }
    }
}

#[derive(Debug, Clone)]
pub struct MealCand {
    pub row_ref: String,
    pub external_key: String,
    pub name: String,
    pub notes: Option<String>,
    pub draft: MealDraft,
}

#[derive(Debug, Clone)]
pub struct IntakeCand {
    pub row_ref: String,
    pub external_key: String,
    pub date: String,
    pub input: tracking_repo::LogInput,
    pub file_kcal: Option<f64>,
}

#[derive(Debug, Clone)]
pub enum Candidates {
    Meals(Vec<MealCand>),
    Intake(Vec<IntakeCand>),
    Health(Vec<HealthItem>),
    Training(Vec<TrainingDay>),
}

#[derive(Debug, Clone)]
pub struct Parsed {
    pub kind: DataKind,
    pub format: String,
    pub source: &'static str,
    pub records_read: u32,
    pub candidates: Candidates,
    pub errors: Vec<RowIssue>,
    pub warnings: Vec<RowIssue>,
    pub ignored: Vec<(String, u64)>,
    /// Errores no guardados por superar el tope (solo recuento).
    pub omitted_errors: u64,
}

fn issue(row: &str, field: Option<&str>, msg: impl Into<String>) -> RowIssue {
    RowIssue {
        row_ref: row.into(),
        field: field.map(str::to_string),
        message: msg.into(),
    }
}

fn file_err(msg: impl Into<String>) -> AppError {
    AppError::validation("file", msg)
}

/// Abre y comprueba el tamaño sobre el mismo handle (sin carrera ni «0» si falla `metadata`).
fn open_checked(path: &Path, max: u64, label: &str) -> AppResult<std::fs::File> {
    let f = std::fs::File::open(path).map_err(|_| file_err("No se pudo abrir el fichero."))?;
    let len = f
        .metadata()
        .map_err(|_| file_err("No se pudo leer el tamaño del fichero."))?
        .len();
    if len > max {
        return Err(file_err(format!(
            "El fichero supera el tamaño máximo ({label})."
        )));
    }
    Ok(f)
}

pub use crate::domain::interop::fnv;

// ── Resolución de alimentos y franjas ───────────────────────────────────────

fn resolve_food(
    conn: &Connection,
    food_id: Option<&str>,
    source_id: Option<&str>,
    source_food_id: Option<&str>,
) -> AppResult<Option<String>> {
    if let Some(id) = food_id.filter(|s| !s.is_empty()) {
        let ok: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM food WHERE id = ?1 AND kind <> 'concept')",
            [id],
            |r| r.get(0),
        )?;
        if ok {
            return Ok(Some(id.to_string()));
        }
    }
    if let (Some(s), Some(sf)) = (source_id, source_food_id.filter(|s| !s.is_empty())) {
        return Ok(conn
            .query_row(
                "SELECT id FROM food WHERE source_id = ?1 AND source_food_id = ?2 AND kind <> 'concept'
                 ORDER BY (superseded_by_food_id IS NULL) DESC, rowid DESC LIMIT 1",
                [s, sf],
                |r| r.get(0),
            )
            .optional()?);
    }
    Ok(None)
}

/// Alimento por texto libre del CSV: ID, `fuente:ID de origen` o nombre exacto (único).
fn resolve_food_text(conn: &Connection, text: &str) -> AppResult<Option<String>> {
    if let Some(id) = resolve_food(conn, Some(text), None, None)? {
        return Ok(Some(id));
    }
    if let Some((s, sf)) = text.split_once(':') {
        if let Some(id) = resolve_food(conn, None, Some(s), Some(sf))? {
            return Ok(Some(id));
        }
    }
    let ids: Vec<String> = conn
        .prepare_cached(
            "SELECT id FROM food WHERE kind <> 'concept' AND superseded_by_food_id IS NULL
             AND (lower(name_es) = lower(?1) OR lower(display_name_es) = lower(?1)) LIMIT 2",
        )?
        .query_map([text.trim()], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok((ids.len() == 1).then(|| ids[0].clone()))
}

fn slot_position(slots: &[String], name: Option<&str>) -> Option<usize> {
    let n = name?.trim().to_lowercase();
    slots.iter().position(|s| s.to_lowercase() == n)
}

fn quantity(i: &Value) -> Result<QuantityInput, String> {
    let q = json!({
        "amount": i["amount"],
        "unit": i["unit"],
        "portionLabel": i["portion_label"],
        "measuredAs": if i["measured_as"].is_null() { json!("edible") } else { i["measured_as"].clone() },
        "weighedState": i["weighed_state"],
        "userYieldPct": i["user_yield_pct"],
        "labelNetG": i["label_net_g"],
        "labelDrainedG": i["label_drained_g"],
    });
    serde_json::from_value(q)
        .map_err(|_| "Cantidad, unidad o forma de pesar no válidas.".to_string())
}

fn ingredient(conn: &Connection, i: &Value) -> Result<BuilderIngredient, String> {
    let s = |k: &str| i[k].as_str();
    let food = resolve_food(conn, s("food_id"), s("source_id"), s("source_food_id"))
        .map_err(|_| "Error al buscar el alimento.".to_string())?
        .ok_or_else(|| {
            format!(
                "Alimento no encontrado en la base local: «{}».",
                s("food_name")
                    .or(s("food_id"))
                    .unwrap_or("?")
                    .chars()
                    .take(80)
                    .collect::<String>()
            )
        })?;
    Ok(BuilderIngredient {
        food_id: food,
        quantity: quantity(i)?,
        role: serde_json::from_value(i["role"].clone()).ok(),
        allocation: vec![],
        locked: false,
    })
}

// ── Lectura ─────────────────────────────────────────────────────────────────

fn read_envelope(path: &Path, dataset: &str) -> AppResult<Vec<Value>> {
    let f = open_checked(path, MAX_JSON_BYTES, "256 MiB")?;
    let v: Value = serde_json::from_reader(std::io::BufReader::new(f))
        .map_err(|e| file_err(format!("JSON no válido: {e}")))?;
    if v["schema"] != SCHEMA {
        return Err(file_err(format!(
            "No es una exportación de FOOD OS ({SCHEMA})."
        )));
    }
    if v["dataset"] != dataset {
        return Err(file_err(format!(
            "El fichero contiene «{}», no «{dataset}».",
            v["dataset"].as_str().unwrap_or("?")
        )));
    }
    match v.get("records") {
        Some(Value::Array(a)) => Ok(a.clone()),
        _ => Err(file_err("Falta la lista «records».")),
    }
}

fn parse_meals(conn: &Connection, path: &Path) -> AppResult<Parsed> {
    let recs = read_envelope(path, "meals")?;
    let mut out = Vec::new();
    let mut errors = Vec::new();
    for (k, r) in recs.iter().enumerate() {
        let row = format!("comida #{}", k + 1);
        let Some(v) = r["versions"].as_array().and_then(|vs| vs.last()) else {
            errors.push(issue(
                &row,
                Some("versions"),
                "La comida no tiene versiones.",
            ));
            continue;
        };
        let ings: Result<Vec<BuilderIngredient>, String> = v["ingredients"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| ingredient(conn, i))
            .collect();
        let ings = match ings {
            Ok(x) if !x.is_empty() => x,
            Ok(_) => {
                errors.push(issue(&row, Some("ingredients"), "Sin ingredientes."));
                continue;
            }
            Err(e) => {
                errors.push(issue(&row, Some("ingredients"), e));
                continue;
            }
        };
        let name = r["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            errors.push(issue(&row, Some("name"), "Falta el nombre."));
            continue;
        }
        let format: PlateFormat =
            serde_json::from_value(v["plate_format"].clone()).unwrap_or_default();
        out.push(MealCand {
            row_ref: row,
            external_key: format!(
                "{}|{}",
                r["meal_id"],
                v["created_at"].as_str().unwrap_or_default()
            ),
            name,
            notes: r["notes"].as_str().map(str::to_string),
            draft: MealDraft {
                format,
                servings: v["servings"].as_f64().unwrap_or(1.0),
                ingredients: ings,
                targets: vec![],
                margin_pct: v["target_margin_pct"].as_f64().unwrap_or(5.0),
            },
        });
    }
    Ok(Parsed {
        kind: DataKind::Meals,
        format: "foodos_json".into(),
        source: "foodos_export",
        records_read: recs.len() as u32,
        candidates: Candidates::Meals(out),
        errors,
        warnings: vec![],
        ignored: vec![],
        omitted_errors: 0,
    })
}

fn log_input(
    date: &str,
    time: &str,
    slot: Option<usize>,
    label: &str,
    items: Vec<BuilderIngredient>,
) -> tracking_repo::LogInput {
    tracking_repo::LogInput {
        source: IntakeSource::Built,
        value_kind: ValueKind::Imported,
        date: Some(date.into()),
        time_hhmm: Some(time.into()),
        slot_position: slot,
        plan_entry_id: None,
        meal_id: None,
        servings: None,
        meal_version_id: None,
        label: Some(label.chars().take(120).collect()),
        items: Some(
            items
                .into_iter()
                .map(|ingredient| LogItem {
                    ingredient,
                    planned_position: None,
                })
                .collect(),
        ),
        note: Some("Importado".into()),
        save_as_meal: None,
    }
}

fn valid_time(t: &str) -> bool {
    let b = t.as_bytes();
    t.len() == 5
        && b[2] == b':'
        && t[..2].parse::<u8>().is_ok_and(|h| h < 24)
        && t[3..].parse::<u8>().is_ok_and(|m| m < 60)
}

fn parse_intake_json(conn: &Connection, path: &Path, slots: &[String]) -> AppResult<Parsed> {
    let recs = read_envelope(path, "intake")?;
    let (mut out, mut errors, mut warnings) = (Vec::new(), Vec::new(), Vec::new());
    for (k, r) in recs.iter().enumerate() {
        let row = format!("registro #{}", k + 1);
        if !r["voided_at"].is_null() {
            warnings.push(issue(
                &row,
                Some("voided_at"),
                "Registro anulado en el origen: no se importa.",
            ));
            continue;
        }
        let date = r["date"].as_str().unwrap_or("");
        if crate::domain::planner::dates::parse("date", date).is_err() {
            errors.push(issue(&row, Some("date"), "Fecha no válida."));
            continue;
        }
        let time = r["time"].as_str().unwrap_or("12:00");
        if !valid_time(time) {
            errors.push(issue(&row, Some("time"), "Hora no válida (HH:MM)."));
            continue;
        }
        let items: Result<Vec<BuilderIngredient>, String> = r["items"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["change"] != "removed")
            .map(|i| ingredient(conn, i))
            .collect();
        let items = match items {
            Ok(x) if !x.is_empty() => x,
            Ok(_) => {
                errors.push(issue(&row, Some("items"), "Sin alimentos."));
                continue;
            }
            Err(e) => {
                errors.push(issue(&row, Some("items"), e));
                continue;
            }
        };
        let slot_name = r["slot_name"].as_str();
        let slot = slot_position(slots, slot_name);
        if slot_name.is_some() && slot.is_none() {
            warnings.push(issue(
                &row,
                Some("slot_name"),
                "Franja que no existe en tu horario: se importa sin franja.",
            ));
        }
        let file_kcal = r["totals"]
            .as_array()
            .and_then(|ts| ts.iter().find(|t| t["code"] == "energy_kcal"))
            .and_then(|t| t["value"].as_f64());
        out.push(IntakeCand {
            row_ref: row,
            external_key: format!(
                "{}|{}",
                r["entry_id"],
                r["logged_at"].as_str().unwrap_or_default()
            ),
            date: date.into(),
            input: log_input(
                date,
                time,
                slot,
                r["label"].as_str().unwrap_or("Registro importado"),
                items,
            ),
            file_kcal,
        });
    }
    Ok(Parsed {
        kind: DataKind::Intake,
        format: "foodos_json".into(),
        source: "foodos_export",
        records_read: recs.len() as u32,
        candidates: Candidates::Intake(out),
        errors,
        warnings,
        ignored: vec![],
        omitted_errors: 0,
    })
}

/// CSV de registros: plantilla simple (`date, time, slot, food, amount, unit, state`; una fila =
/// un registro) o el CSV de registros que exporta FOOD OS (`entry_id`… una fila por alimento).
fn parse_intake_csv(conn: &Connection, path: &Path, slots: &[String]) -> AppResult<Parsed> {
    let f = open_checked(path, MAX_JSON_BYTES, "256 MiB")?;
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(f);
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| file_err(format!("Cabecera CSV no válida: {e}")))?
        .iter()
        .map(|h| h.trim().trim_start_matches('\u{feff}').to_lowercase())
        .collect();
    let col = |k: &str| headers.iter().position(|h| h == k);
    let export = col("entry_id").is_some();
    let need: &[&str] = if export {
        &[
            "entry_id",
            "date",
            "time",
            "item_food_id",
            "item_amount",
            "item_unit",
        ]
    } else {
        &["date", "time", "food", "amount", "unit"]
    };
    for k in need {
        if col(k).is_none() {
            return Err(file_err(format!("Falta la columna obligatoria «{k}».")));
        }
    }
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    // Agrupa filas por registro (exportación) o una por fila (plantilla).
    let mut groups: BTreeMap<String, (String, Vec<csv::StringRecord>)> = BTreeMap::new();
    let mut read = 0_u32;
    for (i, rec) in rdr.records().enumerate() {
        let row = format!("fila {}", i + 2);
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                errors.push(issue(&row, None, format!("Fila CSV no válida: {e}")));
                continue;
            }
        };
        let key = if export {
            rec.get(col("entry_id").unwrap_or(0))
                .unwrap_or("")
                .to_string()
        } else {
            read += 1;
            format!("{:08}", i)
        };
        let e = groups.entry(key).or_insert_with(|| {
            if export {
                read += 1;
            }
            (row.clone(), Vec::new())
        });
        e.1.push(rec);
    }
    let get = |rec: &csv::StringRecord, k: &str| -> Option<String> {
        col(k)
            .and_then(|p| rec.get(p))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    let mut out = Vec::new();
    for (_, (row, recs)) in groups {
        let first = &recs[0];
        let date = get(first, "date").unwrap_or_default();
        if crate::domain::planner::dates::parse("date", &date).is_err() {
            errors.push(issue(&row, Some("date"), "Fecha no válida (AAAA-MM-DD)."));
            continue;
        }
        let time = get(first, "time").unwrap_or_else(|| "12:00".into());
        if !valid_time(&time) {
            errors.push(issue(&row, Some("time"), "Hora no válida (HH:MM)."));
            continue;
        }
        if export && get(first, "voided_at").is_some() {
            warnings.push(issue(
                &row,
                Some("voided_at"),
                "Registro anulado en el origen: no se importa.",
            ));
            continue;
        }
        let mut items = Vec::new();
        let mut failed = None;
        for rec in &recs {
            if export && get(rec, "item_change").as_deref() == Some("removed") {
                continue;
            }
            let (food, amount, unit, measured, state) = if export {
                let food = resolve_food(
                    conn,
                    get(rec, "item_food_id").as_deref(),
                    get(rec, "item_source_id").as_deref(),
                    get(rec, "item_source_food_id").as_deref(),
                )?;
                (
                    food,
                    get(rec, "item_amount"),
                    get(rec, "item_unit"),
                    get(rec, "item_measured_as"),
                    None,
                )
            } else {
                let text = get(rec, "food").unwrap_or_default();
                (
                    resolve_food_text(conn, &text)?,
                    get(rec, "amount"),
                    get(rec, "unit"),
                    None,
                    get(rec, "state"),
                )
            };
            let Some(food) = food else {
                failed = Some(issue(&row, Some("food"), "Alimento no encontrado en la base local (usa su ID, fuente:ID o nombre exacto)."));
                break;
            };
            let amount = amount.and_then(|a| crate::import::canonical::parse_number(&a));
            let q = json!({
                "amount": amount,
                "unit": unit,
                "measured_as": measured,
                "weighed_state": state,
            });
            match quantity(&q) {
                Ok(q) => items.push(BuilderIngredient {
                    food_id: food,
                    quantity: q,
                    role: None,
                    allocation: vec![],
                    locked: false,
                }),
                Err(e) => {
                    failed = Some(issue(&row, Some("amount"), e));
                    break;
                }
            }
        }
        if let Some(e) = failed {
            errors.push(e);
            continue;
        }
        if items.is_empty() {
            errors.push(issue(&row, None, "Sin alimentos."));
            continue;
        }
        let slot_name = get(first, if export { "slot_name" } else { "slot" });
        let slot = slot_position(slots, slot_name.as_deref());
        if slot_name.is_some() && slot.is_none() {
            warnings.push(issue(
                &row,
                Some("slot"),
                "Franja que no existe en tu horario: se importa sin franja.",
            ));
        }
        let label = get(first, "label").unwrap_or_else(|| "Registro importado".into());
        let key_src = recs
            .iter()
            .map(|r| r.iter().collect::<Vec<_>>().join("\u{1f}"))
            .collect::<Vec<_>>()
            .join("\u{1e}");
        out.push(IntakeCand {
            external_key: if export {
                format!(
                    "{}|{}",
                    get(first, "entry_id").unwrap_or_default(),
                    get(first, "logged_at").unwrap_or_default()
                )
            } else {
                fnv(&key_src)
            },
            file_kcal: if export {
                get(first, "total_energy_kcal").and_then(|v| v.parse().ok())
            } else {
                None
            },
            input: log_input(&date, &time, slot, &label, items),
            date,
            row_ref: row,
        });
    }
    Ok(Parsed {
        kind: DataKind::Intake,
        format: if export { "foodos_csv" } else { "intake_csv" }.into(),
        source: if export {
            "foodos_export"
        } else {
            "intake_csv"
        },
        records_read: read,
        candidates: Candidates::Intake(out),
        errors,
        warnings,
        ignored: vec![],
        omitted_errors: 0,
    })
}

fn parse_health(path: &Path) -> AppResult<Parsed> {
    let f = open_checked(path, MAX_HEALTH_BYTES, "8 GiB")?;
    let is_zip = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("zip"));
    let scan = if is_zip {
        crate::import::apple_health::scan_zip(std::io::BufReader::new(f))?
    } else {
        crate::import::apple_health::scan_xml(std::io::BufReader::with_capacity(1 << 16, f))?
    };
    Ok(Parsed {
        kind: DataKind::AppleHealth,
        format: if is_zip {
            "apple_health_zip"
        } else {
            "apple_health_xml"
        }
        .into(),
        source: "apple_health",
        records_read: scan.records_read,
        candidates: Candidates::Health(scan.items),
        errors: scan.errors,
        warnings: vec![],
        ignored: scan.ignored.into_iter().collect(),
        omitted_errors: scan.errors_omitted,
    })
}

fn parse_bodyos(path: &Path) -> AppResult<Parsed> {
    let f = open_checked(path, MAX_JSON_BYTES, "256 MiB")?;
    let v: Value = serde_json::from_reader(std::io::BufReader::new(f))
        .map_err(|e| file_err(format!("JSON no válido: {e}")))?;
    let p = bodyos::parse(&v).map_err(file_err)?;
    Ok(Parsed {
        kind: DataKind::Bodyos,
        format: bodyos::SCHEMA.into(),
        source: "bodyos",
        records_read: p.records_read,
        candidates: Candidates::Training(p.days),
        errors: p.errors,
        warnings: p.warnings,
        ignored: vec![],
        omitted_errors: 0,
    })
}

pub fn parse_path(conn: &Connection, kind: DataKind, path: &Path) -> AppResult<Parsed> {
    let slots: Vec<String> = planner_repo::slots(conn)?
        .into_iter()
        .map(|s| s.name)
        .collect();
    match kind {
        DataKind::Meals => parse_meals(conn, path),
        DataKind::Intake => {
            if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("csv"))
            {
                parse_intake_csv(conn, path, &slots)
            } else {
                parse_intake_json(conn, path, &slots)
            }
        }
        DataKind::AppleHealth => parse_health(path),
        DataKind::Bodyos => parse_bodyos(path),
    }
}

// ── Vista previa ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewIssue {
    pub kind: String,
    pub row_ref: String,
    pub field: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPreview {
    pub kind: DataKind,
    pub format: String,
    pub file_name: String,
    pub records_read: u32,
    /// Registros que se importarían con las decisiones por defecto.
    pub to_import: u32,
    pub duplicates: u32,
    pub errors: u32,
    pub warnings: u32,
    pub issues: Vec<PreviewIssue>,
    /// Días que ya tienen datos del mismo tipo: por defecto se omiten.
    pub conflict_days: Vec<String>,
    pub sample: Vec<Value>,
    pub ignored: Vec<(String, u64)>,
}

fn already_imported(conn: &Connection, source: &str, key: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM imported_record WHERE source = ?1 AND external_key = ?2)",
        [source, key],
        |r| r.get(0),
    )?)
}

fn day_has_intake(conn: &Connection, date: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM intake_entry e WHERE e.date = ?1
                        AND NOT EXISTS (SELECT 1 FROM intake_void v WHERE v.entry_id = e.id))",
        [date],
        |r| r.get(0),
    )?)
}

fn day_has_manual_measure(conn: &Connection, date: &str, kind: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM body_measurement m WHERE m.date = ?1 AND m.kind = ?2
           AND NOT EXISTS (SELECT 1 FROM body_measurement_void v WHERE v.measurement_id = m.id)
           AND NOT EXISTS (SELECT 1 FROM imported_record r WHERE r.target_kind = 'body_measurement' AND r.target_id = m.id))",
        [date, kind],
        |r| r.get(0),
    )?)
}

/// Clave externa de un día de entrenos de Apple Health (todas las sesiones del día).
fn workout_day_key(items: &[&HealthItem]) -> String {
    let mut keys: Vec<String> = items.iter().map(|i| i.external_key()).collect();
    keys.sort();
    format!("workouts|{}|{}", items[0].date(), fnv(&keys.join(";")))
}

/// Unidades de lo que se va a escribir, con su decisión por defecto.
enum Unit<'a> {
    Meal(&'a MealCand),
    Intake(&'a IntakeCand),
    Measure(&'a HealthItem),
    WorkoutDay(String, Vec<&'a HealthItem>),
    Training(&'a TrainingDay),
}

impl Unit<'_> {
    fn key(&self) -> String {
        match self {
            Unit::Meal(m) => m.external_key.clone(),
            Unit::Intake(i) => i.external_key.clone(),
            Unit::Measure(h) => h.external_key(),
            Unit::WorkoutDay(_, items) => workout_day_key(items),
            Unit::Training(d) => format!(
                "{}|{}",
                d.date,
                fnv(&serde_json::to_string(d).unwrap_or_default())
            ),
        }
    }
    /// Fecha si el día puede chocar con datos existentes.
    fn conflict(&self, conn: &Connection) -> AppResult<Option<String>> {
        Ok(match self {
            Unit::Intake(i) => day_has_intake(conn, &i.date)?.then(|| i.date.clone()),
            Unit::Measure(HealthItem::Measurement { kind, date, .. }) => {
                day_has_manual_measure(conn, date, kind.as_str())?.then(|| date.clone())
            }
            _ => None,
        })
    }
    fn sample(&self) -> Value {
        match self {
            Unit::Meal(m) => {
                json!({"name": m.name, "servings": m.draft.servings, "ingredients": m.draft.ingredients.len()})
            }
            Unit::Intake(i) => {
                json!({"date": i.date, "time": i.input.time_hhmm, "label": i.input.label, "items": i.input.items.as_ref().map_or(0, Vec::len), "valueKind": "imported"})
            }
            Unit::Measure(HealthItem::Measurement {
                kind,
                date,
                value,
                source_name,
                ..
            }) => {
                json!({"date": date, "kind": kind, "value": value, "unit": kind.unit(), "source": source_name})
            }
            Unit::Measure(_) => Value::Null,
            Unit::WorkoutDay(date, items) => {
                json!({"date": date, "workouts": items.len(), "suggested": suggested_for(items)})
            }
            Unit::Training(d) => {
                json!({"date": d.date, "classification": d.classification, "suggested": d.activities, "planned": d.planned.len(), "completed": d.completed.len()})
            }
        }
    }
}

fn suggested_for(items: &[&HealthItem]) -> Vec<SuggestedActivity> {
    let set: BTreeSet<SuggestedActivity> = items
        .iter()
        .filter_map(|i| match i {
            HealthItem::Workout { activity, .. } => Some(activity.clone()),
            _ => None,
        })
        .collect();
    set.into_iter().collect()
}

fn units(p: &Parsed) -> Vec<Unit<'_>> {
    match &p.candidates {
        Candidates::Meals(v) => v.iter().map(Unit::Meal).collect(),
        Candidates::Intake(v) => v.iter().map(Unit::Intake).collect(),
        Candidates::Training(v) => v.iter().map(Unit::Training).collect(),
        Candidates::Health(v) => {
            let mut out: Vec<Unit> = v
                .iter()
                .filter(|h| matches!(h, HealthItem::Measurement { .. }))
                .map(Unit::Measure)
                .collect();
            let mut days: BTreeMap<String, Vec<&HealthItem>> = BTreeMap::new();
            for h in v.iter().filter(|h| matches!(h, HealthItem::Workout { .. })) {
                days.entry(h.date().to_string()).or_default().push(h);
            }
            out.extend(
                days.into_iter()
                    .map(|(d, items)| Unit::WorkoutDay(d, items)),
            );
            out
        }
    }
}

fn issues_of(p: &Parsed) -> Vec<PreviewIssue> {
    p.errors
        .iter()
        .map(|e| ("error", e))
        .chain(p.warnings.iter().map(|w| ("warning", w)))
        .take(MAX_ISSUES)
        .map(|(k, i)| PreviewIssue {
            kind: k.into(),
            row_ref: i.row_ref.clone(),
            field: i.field.clone(),
            message: i.message.clone(),
        })
        .collect()
}

pub fn preview(conn: &Connection, p: &Parsed, file_name: &str) -> AppResult<DataPreview> {
    if let Some(c) = p.kind.connector() {
        super::interop_repo::ensure_enabled(conn, c)?;
    }
    let mut issues = issues_of(p);
    // Recuentos reales aparte de la lista (que tiene tope).
    let mut n_err = p.errors.len() as u64 + p.omitted_errors;
    let mut n_warn = p.warnings.len() as u64;
    let mut note = |issues: &mut Vec<PreviewIssue>, i: PreviewIssue| {
        if i.kind == "error" {
            n_err += 1;
        } else {
            n_warn += 1;
        }
        if issues.len() < MAX_ISSUES {
            issues.push(i);
        }
    };
    let (mut to_import, mut dups) = (0, 0);
    let mut conflicts = BTreeSet::new();
    let mut sample = Vec::new();
    for u in units(p) {
        if already_imported(conn, p.source, &u.key())? {
            dups += 1;
            continue;
        }
        if let Some(d) = u.conflict(conn)? {
            conflicts.insert(d);
            continue;
        }
        // Registros: avisa si los totales del fichero no coinciden con lo recalculado.
        if let Unit::Intake(i) = &u {
            match tracking_repo::preview_totals(conn, i.input.clone()) {
                Ok(totals) => {
                    let now = totals
                        .iter()
                        .find(|t| t.code == "energy_kcal")
                        .and_then(|t| t.value);
                    if let (Some(f), Some(n)) = (i.file_kcal, now) {
                        if f > 0.0 && ((n - f) / f).abs() > TOTALS_TOLERANCE {
                            note(&mut issues, PreviewIssue {
                                kind: "warning".into(),
                                row_ref: i.row_ref.clone(),
                                field: Some("energy_kcal".into()),
                                message: "La energía recalculada con tu base local difiere más de un 1 % de la del fichero.".into(),
                            });
                        }
                    }
                }
                Err(e) => {
                    note(
                        &mut issues,
                        PreviewIssue {
                            kind: "error".into(),
                            row_ref: i.row_ref.clone(),
                            field: None,
                            message: e.to_string(),
                        },
                    );
                    continue;
                }
            }
        }
        if let Unit::Measure(HealthItem::Measurement { kind, value, .. }) = &u {
            let (lo, hi) = kind.range();
            if !(lo..=hi).contains(value) {
                note(
                    &mut issues,
                    PreviewIssue {
                        kind: "error".into(),
                        row_ref: u.key().split('|').nth(1).unwrap_or("").to_string(),
                        field: Some("value".into()),
                        message: format!(
                            "Fuera del rango admitido para {} ({lo}–{hi} {}).",
                            kind.as_str(),
                            kind.unit()
                        ),
                    },
                );
                continue;
            }
        }
        to_import += 1;
        if sample.len() < SAMPLE {
            sample.push(u.sample());
        }
    }
    Ok(DataPreview {
        kind: p.kind,
        format: p.format.clone(),
        file_name: file_name.into(),
        records_read: p.records_read,
        to_import,
        duplicates: dups,
        errors: n_err as u32,
        warnings: n_warn as u32,
        issues,
        conflict_days: conflicts.into_iter().collect(),
        sample,
        ignored: p.ignored.clone(),
    })
}

// ── Importar ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Decisions {
    /// Días con datos existentes que el usuario decide añadir igualmente.
    pub include_days: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataImportJob {
    pub id: i64,
    pub kind: String,
    pub connector_id: Option<String>,
    pub format: String,
    pub file_name: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: String,
    pub records_read: i64,
    pub imported: i64,
    pub skipped: i64,
    pub errors: i64,
    pub duplicates: i64,
    pub warnings: i64,
    pub failure: Option<String>,
}

fn provenance(
    tx: &Transaction,
    job: i64,
    kind: &str,
    id: i64,
    source: &str,
    key: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO imported_record (job_id, target_kind, target_id, source, external_key) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![job, kind, id, source, key],
    )?;
    Ok(())
}

fn add_issue(
    tx: &Transaction,
    job: i64,
    kind: &str,
    row: &str,
    field: Option<&str>,
    msg: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO data_import_issue (job_id, row_ref, kind, field, message) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![job, row, kind, field, msg],
    )?;
    Ok(())
}

fn unique_meal_name(tx: &Transaction, name: &str) -> AppResult<String> {
    let exists = |n: &str| -> AppResult<bool> {
        Ok(tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM meal WHERE name = ?1)",
            [n],
            |r| r.get(0),
        )?)
    };
    if !exists(name)? {
        return Ok(name.into());
    }
    let base: String = name.chars().take(105).collect();
    let mut cand = format!("{base} (importada)");
    let mut k = 2;
    while exists(&cand)? {
        cand = format!("{base} (importada {k})");
        k += 1;
    }
    Ok(cand)
}

/// Importa en una sola transacción. Si algo falla, no queda nada escrito salvo el trabajo fallido.
pub fn commit(
    conn: &mut Connection,
    p: &Parsed,
    file_name: &str,
    file_size: u64,
    decisions: &Decisions,
) -> AppResult<DataImportJob> {
    if let Some(c) = p.kind.connector() {
        super::interop_repo::ensure_enabled(conn, c)?;
    }
    let started = repo::now(conn)?;
    let include: BTreeSet<&str> = decisions.include_days.iter().map(String::as_str).collect();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO data_import_job (kind, connector_id, format, file_name, file_size, status, started_at, finished_at, records_read)
         VALUES (?1, ?2, ?3, ?4, ?5, 'completed', ?6, ?6, ?7)",
        params![p.kind.as_str(), p.kind.connector(), p.format, file_name.chars().take(255).collect::<String>(), file_size as i64, started, p.records_read],
    )?;
    let job = tx.last_insert_rowid();
    let (mut imported, mut skipped, mut dups) = (0_i64, 0_i64, 0_i64);
    let mut errors = p.errors.len() as i64 + p.omitted_errors as i64;
    let mut warnings = p.warnings.len() as i64;
    for i in p.errors.iter() {
        add_issue(
            &tx,
            job,
            "error",
            &i.row_ref,
            i.field.as_deref(),
            &i.message,
        )?;
    }
    for i in p.warnings.iter() {
        add_issue(
            &tx,
            job,
            "warning",
            &i.row_ref,
            i.field.as_deref(),
            &i.message,
        )?;
    }
    let now = repo::now(&tx)?;
    let all = units(p);
    // Conflictos con el estado anterior a la importación (no con lo que se va añadiendo).
    let mut before = Vec::with_capacity(all.len());
    for u in &all {
        before.push(u.conflict(&tx)?);
    }
    for (u, conflict) in all.into_iter().zip(before) {
        let key = u.key();
        if already_imported(&tx, p.source, &key)? {
            dups += 1;
            add_issue(&tx, job, "duplicate", &key, None, "Ya importado: se omite.")?;
            continue;
        }
        if let Some(d) = conflict {
            if !include.contains(d.as_str()) {
                skipped += 1;
                add_issue(
                    &tx,
                    job,
                    "skipped",
                    &d,
                    None,
                    "El día ya tenía datos: omitido por decisión.",
                )?;
                continue;
            }
        }
        let res: AppResult<(String, i64)> = (|| match &u {
            Unit::Meal(m) => {
                let name = unique_meal_name(&tx, &m.name)?;
                Ok((
                    "meal".into(),
                    meals_repo::create_meal_in_tx(&tx, &name, &m.draft, m.notes.clone())?,
                ))
            }
            Unit::Intake(i) => {
                let (id, totals) = tracking_repo::log_in_tx(&tx, i.input.clone())?;
                let now_kcal = totals
                    .iter()
                    .find(|t| t.code == "energy_kcal")
                    .and_then(|t| t.value);
                if let (Some(f), Some(n)) = (i.file_kcal, now_kcal) {
                    if f > 0.0 && ((n - f) / f).abs() > TOTALS_TOLERANCE {
                        warnings += 1;
                        add_issue(
                            &tx,
                            job,
                            "warning",
                            &i.row_ref,
                            Some("energy_kcal"),
                            "La energía recalculada difiere más de un 1 % de la del fichero.",
                        )?;
                    }
                }
                Ok(("intake_entry".into(), id))
            }
            Unit::Measure(HealthItem::Measurement {
                kind,
                date,
                value,
                source_name,
                ..
            }) => {
                let id = tracking_repo::add_measurement(
                    &tx,
                    MeasurementInput {
                        date: date.clone(),
                        kind: *kind,
                        label: None,
                        value: *value,
                        note: Some(format!(
                            "Apple Health · {}",
                            source_name.chars().take(80).collect::<String>()
                        )),
                    },
                )?;
                Ok(("body_measurement".into(), id))
            }
            Unit::Measure(_) => Err(AppError::validation("type", "Tipo no admitido.")),
            Unit::WorkoutDay(date, items) => {
                let detail: Vec<Value> = items
                    .iter()
                    .map(|h| serde_json::to_value(h).unwrap_or(Value::Null))
                    .collect();
                tx.execute(
                    "INSERT INTO training_suggestion (connector_id, date, classification, activities_json, detail_json, created_at)
                     VALUES (?1, ?2, NULL, ?3, ?4, ?5)",
                    params![APPLE_HEALTH, date, serde_json::to_string(&suggested_for(items))?, serde_json::to_string(&json!({"workouts": detail}))?, now],
                )?;
                Ok(("training_suggestion".into(), tx.last_insert_rowid()))
            }
            Unit::Training(d) => {
                tx.execute(
                    "INSERT INTO training_suggestion (connector_id, date, classification, activities_json, detail_json, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![BODYOS, d.date, d.classification.map(|c| c.as_str()), serde_json::to_string(&d.activities)?, serde_json::to_string(&json!({"planned": d.planned, "completed": d.completed}))?, now],
                )?;
                Ok(("training_suggestion".into(), tx.last_insert_rowid()))
            }
        })();
        match res {
            Ok((kind, id)) => {
                provenance(&tx, job, &kind, id, p.source, &key)?;
                imported += 1;
            }
            Err(AppError::Validation { field, message }) => {
                errors += 1;
                let row = match &u {
                    Unit::Meal(m) => m.row_ref.clone(),
                    Unit::Intake(i) => i.row_ref.clone(),
                    other => other.key().split('|').nth(1).unwrap_or("").to_string(),
                };
                add_issue(&tx, job, "error", &row, Some(&field), &message)?;
            }
            Err(e) => return Err(e),
        }
    }
    tx.execute(
        "UPDATE data_import_job SET imported = ?2, skipped = ?3, errors = ?4, duplicates = ?5, warnings = ?6, finished_at = ?7 WHERE id = ?1",
        params![job, imported, skipped, errors, dups, warnings, repo::now(&tx)?],
    )?;
    if let Some(c) = p.kind.connector() {
        tx.execute(
            "UPDATE connector_state SET last_import_at = ?2, last_error = NULL WHERE connector_id = ?1",
            params![c, now],
        )?;
    }
    tx.commit()?;
    get_job(conn, job)
}

/// Registra un trabajo fallido (fichero ilegible…) sin tocar ningún otro dato.
pub fn record_failure(
    conn: &Connection,
    kind: DataKind,
    file_name: &str,
    file_size: u64,
    message: &str,
) -> AppResult<()> {
    let at = repo::now(conn)?;
    let msg: String = message.chars().take(300).collect();
    conn.execute(
        "INSERT INTO data_import_job (kind, connector_id, format, file_name, file_size, status, started_at, finished_at, failure)
         VALUES (?1, ?2, '', ?3, ?4, 'failed', ?5, ?5, ?6)",
        params![kind.as_str(), kind.connector(), file_name.chars().take(255).collect::<String>(), file_size as i64, at, msg],
    )?;
    if let Some(c) = kind.connector() {
        conn.execute(
            "UPDATE connector_state SET last_error = ?2 WHERE connector_id = ?1",
            params![c, msg],
        )?;
    }
    Ok(())
}

const JOB_COLS: &str = "id, kind, connector_id, format, file_name, status, started_at, finished_at, records_read, imported, skipped, errors, duplicates, warnings, failure";

fn job_row(r: &rusqlite::Row) -> rusqlite::Result<DataImportJob> {
    Ok(DataImportJob {
        id: r.get(0)?,
        kind: r.get(1)?,
        connector_id: r.get(2)?,
        format: r.get(3)?,
        file_name: r.get(4)?,
        status: r.get(5)?,
        started_at: r.get(6)?,
        finished_at: r.get(7)?,
        records_read: r.get(8)?,
        imported: r.get(9)?,
        skipped: r.get(10)?,
        errors: r.get(11)?,
        duplicates: r.get(12)?,
        warnings: r.get(13)?,
        failure: r.get(14)?,
    })
}

pub fn get_job(conn: &Connection, id: i64) -> AppResult<DataImportJob> {
    conn.query_row(
        &format!("SELECT {JOB_COLS} FROM data_import_job WHERE id = ?1"),
        [id],
        job_row,
    )
    .optional()?
    .ok_or_else(|| AppError::validation("jobId", "Importación no encontrada."))
}

pub fn list_jobs(conn: &Connection) -> AppResult<Vec<DataImportJob>> {
    Ok(conn
        .prepare(&format!(
            "SELECT {JOB_COLS} FROM data_import_job ORDER BY id DESC LIMIT 100"
        ))?
        .query_map([], job_row)?
        .collect::<Result<_, _>>()?)
}

pub fn list_issues(conn: &Connection, job: i64) -> AppResult<Vec<PreviewIssue>> {
    Ok(conn
        .prepare("SELECT kind, row_ref, field, message FROM data_import_issue WHERE job_id = ?1 ORDER BY id LIMIT 500")?
        .query_map([job], |r| {
            Ok(PreviewIssue { kind: r.get(0)?, row_ref: r.get(1)?, field: r.get(2)?, message: r.get(3)? })
        })?
        .collect::<Result<_, _>>()?)
}

/// Procedencia de un registro importado (para la ficha del registro).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    pub source: String,
    pub external_key: String,
    pub job: DataImportJob,
}

pub fn provenance_of(
    conn: &Connection,
    target_kind: &str,
    id: i64,
) -> AppResult<Option<Provenance>> {
    let row: Option<(i64, String, String)> = conn
        .query_row(
            "SELECT job_id, source, external_key FROM imported_record WHERE target_kind = ?1 AND target_id = ?2",
            params![target_kind, id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    row.map(|(job, source, external_key)| {
        Ok(Provenance {
            source,
            external_key,
            job: get_job(conn, job)?,
        })
    })
    .transpose()
}

#[cfg(test)]
mod tests;
