//! Exportación de datos (Fase 10): cada conjunto se recorre en streaming y se escribe en CSV o en
//! JSON (`foodos.export.v1`) con unidades, estado de preparación, estado del valor y procedencia.
//! Valores sin redondear; sin dato = vacío (CSV) o `null` (JSON), nunca 0.
use std::io::{Seek, Write};

use rusqlite::{params, Connection};
use serde_json::{json, Map, Value};

use super::{repo, reports_repo::APP_VERSION};
use crate::domain::composition::nutrients::NUTRIENTS;
use crate::domain::export::{json_head, Dataset, ExportFormat, JSON_TAIL};
use crate::domain::planner::dates;
use crate::error::{AppError, AppResult};

/// Máximo de días en planes y registros por exportación (la copia completa no tiene límite).
pub const MAX_RANGE_DAYS: i64 = 3660;

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub dataset: Dataset,
    pub format: ExportFormat,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

fn io(e: std::io::Error) -> AppError {
    AppError::validation("file", format!("No se pudo escribir el fichero: {e}"))
}

/// Rango validado; sin rango en un conjunto con fechas = todo.
pub fn range(req: &ExportRequest) -> AppResult<(String, String)> {
    match (&req.from, &req.to) {
        (Some(f), Some(t)) => {
            dates::range(f, t, MAX_RANGE_DAYS)?;
            Ok((f.clone(), t.clone()))
        }
        (None, None) => Ok(("0000-01-01".into(), "9999-12-31".into())),
        _ => Err(AppError::validation(
            "from",
            "Indica las dos fechas del rango.",
        )),
    }
}

type Emit<'a> = dyn FnMut(Value) -> AppResult<()> + 'a;

fn strings(conn: &Connection, sql: &str, id: &str) -> AppResult<Vec<String>> {
    Ok(conn
        .prepare_cached(sql)?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn foods(conn: &Connection, custom_only: bool, emit: &mut Emit) -> AppResult<()> {
    let sql = format!(
        "SELECT f.id, f.name_es, f.source_food_id, f.preparation_state, f.basis, f.brand,
                f.subcategory_id, f.food_group_id, f.scientific_name, f.edible_portion_pct, f.notes,
                f.kind, f.source_id, s.name, s.license, s.attribution, f.import_job_id, f.obtained_at,
                f.created_at, f.verification_status, f.quality, f.confidence,
                f.derived_from_food_id, f.superseded_by_food_id, f.source_name, f.display_name_es
         FROM food f JOIN food_source s ON s.id = f.source_id
         WHERE f.kind <> 'concept' {}
         ORDER BY f.id",
        if custom_only { "AND f.source_id = 'user'" } else { "" }
    );
    let mut st = conn.prepare(&sql)?;
    let mut rows = st.query([])?;
    let mut nut = conn.prepare_cached(
        "SELECT n.nutrient_code, n.value, n.status, n.derivation, d.unit
         FROM food_nutrient n JOIN nutrient_definition d ON d.code = n.nutrient_code
         WHERE n.food_id = ?1 ORDER BY n.nutrient_code",
    )?;
    let mut por = conn.prepare_cached(
        "SELECT label, amount, unit, gram_weight, source_id FROM food_portion WHERE food_id = ?1 ORDER BY id",
    )?;
    while let Some(r) = rows.next()? {
        let id: String = r.get(0)?;
        let mut nutrients = Map::new();
        let it = nut.query_map([&id], |n| {
            Ok((
                n.get::<_, String>(0)?,
                n.get::<_, Option<f64>>(1)?,
                n.get::<_, String>(2)?,
                n.get::<_, Option<String>>(3)?,
                n.get::<_, String>(4)?,
            ))
        })?;
        for x in it {
            let (code, value, status, derivation, unit) = x?;
            nutrients.insert(
                code,
                json!({"value": value, "unit": unit, "status": status, "derivation": derivation}),
            );
        }
        let portions: Vec<Value> = por
            .query_map([&id], |p| {
                Ok(json!({
                    "label": p.get::<_, String>(0)?,
                    "amount": p.get::<_, Option<f64>>(1)?,
                    "unit": p.get::<_, Option<String>>(2)?,
                    "gram_weight": p.get::<_, f64>(3)?,
                    "source_id": p.get::<_, String>(4)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        let first_portion = portions.first().cloned();
        emit(json!({
            "food_id": id,
            "name": r.get::<_, String>(1)?,
            // Nombre en español para mostrar (traducción curada); `name` es el original de la fuente.
            "display_name_es": r.get::<_, Option<String>>(25)?,
            "source_food_id": r.get::<_, Option<String>>(2)?,
            "preparation_state": r.get::<_, String>(3)?,
            "basis": r.get::<_, String>(4)?,
            "brand": r.get::<_, Option<String>>(5)?,
            "category": r.get::<_, Option<String>>(6)?,
            "food_group": r.get::<_, Option<String>>(7)?,
            "scientific_name": r.get::<_, Option<String>>(8)?,
            "edible_portion_pct": r.get::<_, Option<f64>>(9)?,
            "notes": r.get::<_, Option<String>>(10)?,
            "barcode": strings(conn, "SELECT barcode FROM food_barcode WHERE food_id = ?1 ORDER BY barcode", &id)?,
            "aliases": strings(conn, "SELECT alias FROM food_alias WHERE food_id = ?1 ORDER BY alias", &id)?,
            "portion_label": first_portion.as_ref().map(|p| p["label"].clone()),
            "portion_grams": first_portion.as_ref().map(|p| p["gram_weight"].clone()),
            "portions": portions,
            "nutrients": nutrients,
            "provenance": {
                "kind": r.get::<_, String>(11)?,
                "source_id": r.get::<_, String>(12)?,
                "source": r.get::<_, String>(13)?,
                "license": r.get::<_, String>(14)?,
                "attribution": r.get::<_, String>(15)?,
                "import_job_id": r.get::<_, Option<i64>>(16)?,
                "obtained_at": r.get::<_, Option<String>>(17)?,
                "created_at": r.get::<_, Option<String>>(18)?,
                "verification_status": r.get::<_, String>(19)?,
                "quality": r.get::<_, Option<String>>(20)?,
                "confidence": r.get::<_, Option<String>>(21)?,
                "derived_from_food_id": r.get::<_, Option<String>>(22)?,
                "superseded_by_food_id": r.get::<_, Option<String>>(23)?,
                "source_name": r.get::<_, Option<String>>(24)?,
            },
        }))?;
    }
    Ok(())
}

fn meals(conn: &Connection, emit: &mut Emit) -> AppResult<()> {
    let mut st = conn.prepare(
        "SELECT m.id, m.name, m.notes, m.instructions, m.created_at, m.updated_at,
                EXISTS (SELECT 1 FROM meal_favorite f WHERE f.meal_id = m.id)
         FROM meal m ORDER BY m.id",
    )?;
    let mut vst = conn.prepare_cached(
        "SELECT id, version_no, plate_format, servings, target_margin_pct, created_at
         FROM meal_version WHERE meal_id = ?1 ORDER BY version_no",
    )?;
    let mut ist = conn.prepare_cached(
        "SELECT i.position, i.food_id, COALESCE(f.display_name_es, f.name_es), f.source_id, f.source_food_id,
                f.preparation_state, f.basis, i.role, q.amount, q.unit, q.portion_label, q.measured_as,
                q.weighed_state, q.edible_amount, i.locked, q.user_yield_pct, q.label_net_g, q.label_drained_g,
                f.name_es
         FROM meal_ingredient i
         JOIN meal_ingredient_quantity q ON q.version_id = i.version_id AND q.position = i.position
         JOIN food f ON f.id = i.food_id
         WHERE i.version_id = ?1 ORDER BY i.position",
    )?;
    let mut nst = conn.prepare_cached(
        "SELECT nutrient_code, unit, value, status FROM meal_nutrient_snapshot
         WHERE version_id = ?1 AND scope = 'total' ORDER BY nutrient_code",
    )?;
    let mut tags =
        conn.prepare_cached("SELECT tag FROM meal_tag WHERE meal_id = ?1 ORDER BY tag")?;
    type MealRow = (
        i64,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
        bool,
    );
    let ms: Vec<MealRow> = st
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    for (id, name, notes, instructions, created, updated, fav) in ms {
        let versions: Vec<(i64, i64, String, f64, f64, String)> = vst
            .query_map([id], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<Result<_, _>>()?;
        let mut vs = Vec::new();
        for (vid, no, format, servings, margin, vcreated) in versions {
            let ingredients: Vec<Value> = ist
                .query_map([vid], |r| {
                    Ok(json!({
                        "position": r.get::<_, i64>(0)?,
                        "food_id": r.get::<_, String>(1)?,
                        "food_name": r.get::<_, String>(2)?,
                        "food_name_original": r.get::<_, String>(18)?,
                        "source_id": r.get::<_, String>(3)?,
                        "source_food_id": r.get::<_, Option<String>>(4)?,
                        "preparation_state": r.get::<_, String>(5)?,
                        "basis": r.get::<_, String>(6)?,
                        "role": r.get::<_, Option<String>>(7)?,
                        "amount": r.get::<_, f64>(8)?,
                        "unit": r.get::<_, String>(9)?,
                        "portion_label": r.get::<_, Option<String>>(10)?,
                        "measured_as": r.get::<_, String>(11)?,
                        "weighed_state": r.get::<_, Option<String>>(12)?,
                        "edible_amount": r.get::<_, f64>(13)?,
                        "locked": r.get::<_, bool>(14)?,
                        "user_yield_pct": r.get::<_, Option<f64>>(15)?,
                        "label_net_g": r.get::<_, Option<f64>>(16)?,
                        "label_drained_g": r.get::<_, Option<f64>>(17)?,
                    }))
                })?
                .collect::<Result<_, _>>()?;
            let totals: Vec<Value> = nst
                .query_map([vid], |r| {
                    Ok(json!({
                        "code": r.get::<_, String>(0)?,
                        "unit": r.get::<_, String>(1)?,
                        "value": r.get::<_, Option<f64>>(2)?,
                        "status": r.get::<_, String>(3)?,
                    }))
                })?
                .collect::<Result<_, _>>()?;
            vs.push(json!({
                "version_id": vid, "version_no": no, "plate_format": format, "servings": servings,
                "target_margin_pct": margin, "created_at": vcreated,
                "ingredients": ingredients, "totals": totals,
            }));
        }
        let t: Vec<String> = tags
            .query_map([id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        emit(json!({
            "meal_id": id, "name": name, "notes": notes, "instructions": instructions,
            "created_at": created, "updated_at": updated, "favorite": fav, "tags": t,
            "versions": vs,
        }))?;
    }
    Ok(())
}

fn plans(conn: &Connection, from: &str, to: &str, emit: &mut Emit) -> AppResult<()> {
    let mut st = conn.prepare(
        "SELECT p.id, p.date, p.slot_position, p.slot_name, p.time_hhmm, p.meal_id, m.name,
                p.meal_version_id, p.servings, p.status, p.origin, p.created_at, p.updated_at,
                (SELECT l.id FROM meal_log l WHERE l.plan_entry_id = p.id
                   AND NOT EXISTS (SELECT 1 FROM meal_log_void v WHERE v.log_id = l.id)
                 ORDER BY l.id DESC LIMIT 1)
         FROM plan_entry p JOIN meal m ON m.id = p.meal_id
         WHERE p.date BETWEEN ?1 AND ?2 ORDER BY p.date, p.slot_position, p.sort_order",
    )?;
    let mut rows = st.query([from, to])?;
    while let Some(r) = rows.next()? {
        let log: Option<i64> = r.get(13)?;
        let status: String = r.get(9)?;
        emit(json!({
            "plan_entry_id": r.get::<_, i64>(0)?,
            "date": r.get::<_, String>(1)?,
            "slot_position": r.get::<_, i64>(2)?,
            "slot_name": r.get::<_, String>(3)?,
            "time": r.get::<_, String>(4)?,
            "meal_id": r.get::<_, i64>(5)?,
            "meal_name": r.get::<_, String>(6)?,
            "meal_version_id": r.get::<_, i64>(7)?,
            "servings": r.get::<_, f64>(8)?,
            "status": if log.is_some() { "completed".to_string() } else { status },
            "origin": r.get::<_, String>(10)?,
            "created_at": r.get::<_, String>(11)?,
            "updated_at": r.get::<_, String>(12)?,
            "meal_log_id": log,
        }))?;
    }
    Ok(())
}

fn intake(conn: &Connection, from: &str, to: &str, emit: &mut Emit) -> AppResult<()> {
    let mut st = conn.prepare(
        "SELECT e.id, e.date, e.time_hhmm, e.slot_position, e.slot_name, e.source, e.value_kind,
                e.label, e.meal_id, e.meal_version_id, e.servings, e.plan_entry_id, e.meal_log_id,
                e.replaces_id, e.logged_at, v.voided_at, v.reason,
                ir.job_id, ir.source, ir.external_key
         FROM intake_entry e
         LEFT JOIN intake_void v ON v.entry_id = e.id
         LEFT JOIN imported_record ir ON ir.target_kind = 'intake_entry' AND ir.target_id = e.id
         WHERE e.date BETWEEN ?1 AND ?2 ORDER BY e.date, e.time_hhmm, e.id",
    )?;
    let mut ist = conn.prepare_cached(
        "SELECT position, food_id, food_name, source_id, source_food_id, preparation_state, role,
                amount, unit, measured_as, edible_amount, per_100ml, whole_grain, change,
                planned_food_id, planned_food_name, planned_edible_amount
         FROM intake_item WHERE entry_id = ?1 ORDER BY position",
    )?;
    let mut nst = conn.prepare_cached(
        "SELECT code, unit, value, status, items_with_data, items FROM intake_nutrient
         WHERE entry_id = ?1 ORDER BY code",
    )?;
    let mut rows = st.query([from, to])?;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        let items: Vec<Value> = ist
            .query_map([id], |i| {
                Ok(json!({
                    "position": i.get::<_, i64>(0)?,
                    "food_id": i.get::<_, String>(1)?,
                    "food_name": i.get::<_, String>(2)?,
                    "source_id": i.get::<_, String>(3)?,
                    "source_food_id": i.get::<_, Option<String>>(4)?,
                    "preparation_state": i.get::<_, String>(5)?,
                    "role": i.get::<_, Option<String>>(6)?,
                    "amount": i.get::<_, f64>(7)?,
                    "unit": i.get::<_, String>(8)?,
                    "measured_as": i.get::<_, String>(9)?,
                    "edible_amount": i.get::<_, f64>(10)?,
                    "edible_unit": if i.get::<_, bool>(11)? { "ml" } else { "g" },
                    "whole_grain": i.get::<_, Option<bool>>(12)?,
                    "change": i.get::<_, String>(13)?,
                    "planned_food_id": i.get::<_, Option<String>>(14)?,
                    "planned_food_name": i.get::<_, Option<String>>(15)?,
                    "planned_edible_amount": i.get::<_, Option<f64>>(16)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        let totals: Vec<Value> = nst
            .query_map([id], |n| {
                Ok(json!({
                    "code": n.get::<_, String>(0)?,
                    "unit": n.get::<_, String>(1)?,
                    "value": n.get::<_, Option<f64>>(2)?,
                    "status": n.get::<_, String>(3)?,
                    "items_with_data": n.get::<_, i64>(4)?,
                    "items": n.get::<_, i64>(5)?,
                }))
            })?
            .collect::<Result<_, _>>()?;
        let job: Option<i64> = r.get(17)?;
        emit(json!({
            "entry_id": id,
            "date": r.get::<_, String>(1)?,
            "time": r.get::<_, String>(2)?,
            "slot_position": r.get::<_, Option<i64>>(3)?,
            "slot_name": r.get::<_, Option<String>>(4)?,
            "source": r.get::<_, String>(5)?,
            "value_kind": r.get::<_, String>(6)?,
            "label": r.get::<_, String>(7)?,
            "meal_id": r.get::<_, Option<i64>>(8)?,
            "meal_version_id": r.get::<_, Option<i64>>(9)?,
            "servings": r.get::<_, Option<f64>>(10)?,
            "plan_entry_id": r.get::<_, Option<i64>>(11)?,
            "meal_log_id": r.get::<_, Option<i64>>(12)?,
            "replaces_id": r.get::<_, Option<i64>>(13)?,
            "logged_at": r.get::<_, String>(14)?,
            "voided_at": r.get::<_, Option<String>>(15)?,
            "void_reason": r.get::<_, Option<String>>(16)?,
            "import": job.map(|j| -> AppResult<Value> { Ok(json!({
                "job_id": j,
                "source": r.get::<_, String>(18)?,
                "external_key": r.get::<_, String>(19)?,
            })) }).transpose()?,
            "items": items,
            "totals": totals,
        }))?;
    }
    Ok(())
}

fn targets(conn: &Connection, emit: &mut Emit) -> AppResult<()> {
    let mut st = conn.prepare(
        "SELECT id, created_at, method, energy_kcal, protein_g, carbs_g, fat_g, fiber_g,
                vegetables_g, fruit_g, estimate_json
         FROM daily_nutrition_target ORDER BY id",
    )?;
    let mut mst = conn.prepare_cached(
        "SELECT nutrient, amount, unit FROM micronutrient_target WHERE target_id = ?1 ORDER BY nutrient",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let id: i64 = r.get(0)?;
        let micros: Vec<Value> = mst
            .query_map([id], |m| {
                Ok(json!({"nutrient": m.get::<_, String>(0)?, "amount": m.get::<_, f64>(1)?, "unit": m.get::<_, String>(2)?}))
            })?
            .collect::<Result<_, _>>()?;
        let estimate: Option<String> = r.get(10)?;
        emit(json!({
            "target_id": id,
            "created_at": r.get::<_, String>(1)?,
            "method": r.get::<_, String>(2)?,
            "energy_kcal": r.get::<_, f64>(3)?,
            "protein_g": r.get::<_, Option<f64>>(4)?,
            "carbs_g": r.get::<_, Option<f64>>(5)?,
            "fat_g": r.get::<_, Option<f64>>(6)?,
            "fiber_g": r.get::<_, Option<f64>>(7)?,
            "vegetables_g": r.get::<_, Option<f64>>(8)?,
            "fruit_g": r.get::<_, Option<f64>>(9)?,
            "micronutrients": micros,
            "estimate": estimate.and_then(|s| serde_json::from_str::<Value>(&s).ok()),
        }))?;
    }
    Ok(())
}

fn body(conn: &Connection, emit: &mut Emit) -> AppResult<()> {
    let mut st = conn.prepare(
        "SELECT m.id, m.date, m.kind, m.label, m.value, m.unit, m.note, m.created_at, v.voided_at,
                ir.job_id, ir.source, ir.external_key
         FROM body_measurement m
         LEFT JOIN body_measurement_void v ON v.measurement_id = m.id
         LEFT JOIN imported_record ir ON ir.target_kind = 'body_measurement' AND ir.target_id = m.id
         ORDER BY m.date, m.id",
    )?;
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let job: Option<i64> = r.get(9)?;
        emit(json!({
            "measurement_id": r.get::<_, i64>(0)?,
            "date": r.get::<_, String>(1)?,
            "kind": r.get::<_, String>(2)?,
            "label": r.get::<_, Option<String>>(3)?,
            "value": r.get::<_, f64>(4)?,
            "unit": r.get::<_, String>(5)?,
            "note": r.get::<_, Option<String>>(6)?,
            "created_at": r.get::<_, String>(7)?,
            "voided_at": r.get::<_, Option<String>>(8)?,
            "import": job.map(|j| -> AppResult<Value> { Ok(json!({
                "job_id": j, "source": r.get::<_, String>(10)?, "external_key": r.get::<_, String>(11)?,
            })) }).transpose()?,
        }))?;
    }
    Ok(())
}

/// Recorre los registros de un conjunto.
pub fn for_each(
    conn: &Connection,
    dataset: Dataset,
    from: &str,
    to: &str,
    emit: &mut Emit,
) -> AppResult<()> {
    match dataset {
        Dataset::Foods => foods(conn, false, emit),
        Dataset::CustomFoods => foods(conn, true, emit),
        Dataset::Meals => meals(conn, emit),
        Dataset::Plans => plans(conn, from, to, emit),
        Dataset::Intake => intake(conn, from, to, emit),
        Dataset::Targets => targets(conn, emit),
        Dataset::BodyMeasurements => body(conn, emit),
    }
}

// ── CSV ─────────────────────────────────────────────────────────────────────

fn cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) if a.iter().all(|x| x.is_string()) => a
            .iter()
            .filter_map(|x| x.as_str())
            .collect::<Vec<_>>()
            .join("|"),
        other => other.to_string(),
    }
}

/// Columnas «ruta» → cabecera. `item.` = elemento de la lista que se despliega.
struct CsvSpec {
    explode: Option<&'static str>,
    cols: &'static [&'static str],
}

fn csv_spec(d: Dataset) -> CsvSpec {
    match d {
        Dataset::Foods | Dataset::CustomFoods => CsvSpec {
            explode: None,
            cols: &[],
        },
        Dataset::Meals => CsvSpec {
            explode: Some("ingredients"),
            cols: &[
                "meal_id",
                "name",
                "favorite",
                "version.version_id",
                "version.version_no",
                "version.servings",
                "version.created_at",
                "item.position",
                "item.food_id",
                "item.food_name",
                "item.food_name_original",
                "item.source_id",
                "item.source_food_id",
                "item.preparation_state",
                "item.basis",
                "item.role",
                "item.amount",
                "item.unit",
                "item.measured_as",
                "item.weighed_state",
                "item.edible_amount",
            ],
        },
        Dataset::Plans => CsvSpec {
            explode: None,
            cols: &[
                "plan_entry_id",
                "date",
                "slot_position",
                "slot_name",
                "time",
                "meal_id",
                "meal_name",
                "meal_version_id",
                "servings",
                "status",
                "origin",
                "meal_log_id",
                "created_at",
                "updated_at",
            ],
        },
        Dataset::Intake => CsvSpec {
            explode: Some("items"),
            cols: &[
                "entry_id",
                "date",
                "time",
                "slot_name",
                "value_kind",
                "source",
                "label",
                "meal_id",
                "meal_version_id",
                "servings",
                "replaces_id",
                "logged_at",
                "voided_at",
                "import.source",
                "item.position",
                "item.food_id",
                "item.food_name",
                "item.source_id",
                "item.source_food_id",
                "item.preparation_state",
                "item.amount",
                "item.unit",
                "item.measured_as",
                "item.edible_amount",
                "item.edible_unit",
                "item.change",
                "total.energy_kcal",
                "total.protein",
                "total.carbohydrate",
                "total.fat_total",
                "total.fiber",
            ],
        },
        Dataset::Targets => CsvSpec {
            explode: None,
            cols: &[
                "target_id",
                "created_at",
                "method",
                "energy_kcal",
                "protein_g",
                "carbs_g",
                "fat_g",
                "fiber_g",
                "vegetables_g",
                "fruit_g",
                "micronutrients",
            ],
        },
        Dataset::BodyMeasurements => CsvSpec {
            explode: None,
            cols: &[
                "measurement_id",
                "date",
                "kind",
                "label",
                "value",
                "unit",
                "note",
                "created_at",
                "voided_at",
                "import.source",
                "import.external_key",
            ],
        },
    }
}

fn lookup(rec: &Value, item: Option<&Value>, version: Option<&Value>, path: &str) -> String {
    if let Some(k) = path.strip_prefix("item.") {
        return item.map(|i| cell(&i[k])).unwrap_or_default();
    }
    if let Some(k) = path.strip_prefix("version.") {
        return version.map(|v| cell(&v[k])).unwrap_or_default();
    }
    if let Some(code) = path.strip_prefix("total.") {
        return rec["totals"]
            .as_array()
            .and_then(|ts| ts.iter().find(|t| t["code"] == code))
            .map(|t| cell(&t["value"]))
            .unwrap_or_default();
    }
    match path.split_once('.') {
        Some((a, b)) => cell(&rec[a][b]),
        None => cell(&rec[path]),
    }
}

fn header(path: &str) -> String {
    path.replace('.', "_")
}

/// Columnas de la plantilla canónica (reimportable) + procedencia (el importador las ignora).
fn food_headers() -> Vec<String> {
    let mut h: Vec<String> = [
        "source_food_id",
        "name",
        "preparation_state",
        "basis",
        "brand",
        "barcode",
        "category",
        "food_group",
        "scientific_name",
        "aliases",
        "edible_portion_pct",
        "portion_label",
        "portion_grams",
        "notes",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    h.extend(
        crate::import::canonical::PROVENANCE_COLUMNS
            .iter()
            .map(|s| s.to_string()),
    );
    h.extend(
        NUTRIENTS
            .iter()
            .map(|n| format!("{}[{}]", n.code, n.unit.as_str())),
    );
    h
}

fn food_row(rec: &Value) -> Vec<String> {
    let mut row: Vec<String> = [
        "source_food_id",
        "name",
        "preparation_state",
        "basis",
        "brand",
        "barcode",
        "category",
        "food_group",
        "scientific_name",
        "aliases",
        "edible_portion_pct",
        "portion_label",
        "portion_grams",
        "notes",
    ]
    .iter()
    .map(|k| cell(&rec[*k]))
    .collect();
    for col in crate::import::canonical::PROVENANCE_COLUMNS {
        row.push(match *col {
            "food_id" => cell(&rec["food_id"]),
            k => cell(&rec["provenance"][k]),
        });
    }
    for n in NUTRIENTS {
        let v = &rec["nutrients"][n.code];
        row.push(match v["status"].as_str() {
            None => String::new(),
            Some("trace") => "tr".into(),
            Some("below_detection") => "<".into(),
            Some("not_available") => String::new(),
            Some(_) => cell(&v["value"]),
        });
    }
    row
}

fn csv_rows(d: Dataset, rec: &Value) -> Vec<Vec<String>> {
    if matches!(d, Dataset::Foods | Dataset::CustomFoods) {
        return vec![food_row(rec)];
    }
    let spec = csv_spec(d);
    let one = |item: Option<&Value>, version: Option<&Value>| -> Vec<String> {
        spec.cols
            .iter()
            .map(|p| lookup(rec, item, version, p))
            .collect()
    };
    match spec.explode {
        None => vec![one(None, None)],
        Some("ingredients") => {
            let mut out = Vec::new();
            for v in rec["versions"].as_array().into_iter().flatten() {
                for i in v["ingredients"].as_array().into_iter().flatten() {
                    out.push(one(Some(i), Some(v)));
                }
            }
            out
        }
        Some(key) => {
            let items: Vec<&Value> = rec[key].as_array().into_iter().flatten().collect();
            if items.is_empty() {
                vec![one(None, None)]
            } else {
                items.into_iter().map(|i| one(Some(i), None)).collect()
            }
        }
    }
}

fn csv_header(d: Dataset) -> Vec<String> {
    if matches!(d, Dataset::Foods | Dataset::CustomFoods) {
        return food_headers();
    }
    csv_spec(d).cols.iter().map(|c| header(c)).collect()
}

/// Escribe un conjunto en `w`. Devuelve el nº de registros.
pub fn write_dataset(
    conn: &Connection,
    d: Dataset,
    format: ExportFormat,
    from: &str,
    to: &str,
    w: &mut dyn Write,
) -> AppResult<u64> {
    let mut n = 0_u64;
    match format {
        ExportFormat::Json => {
            let generated = repo::now(conn)?;
            let meta = if d.dated() && from != "0000-01-01" {
                json!({"from": from, "to": to})
            } else {
                json!({})
            };
            w.write_all(json_head(d.key(), &generated, APP_VERSION, meta).as_bytes())
                .map_err(io)?;
            for_each(conn, d, from, to, &mut |rec| {
                if n > 0 {
                    w.write_all(b",").map_err(io)?;
                }
                w.write_all(b"\n").map_err(io)?;
                serde_json::to_writer(&mut *w, &rec)
                    .map_err(|e| AppError::validation("file", e.to_string()))?;
                n += 1;
                Ok(())
            })?;
            w.write_all(b"\n").map_err(io)?;
            w.write_all(JSON_TAIL.as_bytes()).map_err(io)?;
        }
        ExportFormat::Csv => {
            let mut cw = csv::Writer::from_writer(w);
            cw.write_record(csv_header(d))
                .map_err(|e| AppError::validation("file", e.to_string()))?;
            for_each(conn, d, from, to, &mut |rec| {
                for row in csv_rows(d, &rec) {
                    cw.write_record(&row)
                        .map_err(|e| AppError::validation("file", e.to_string()))?;
                }
                n += 1;
                Ok(())
            })?;
            cw.flush().map_err(io)?;
        }
        ExportFormat::Pdf => {
            return Err(AppError::validation(
                "format",
                "El PDF solo está disponible para informes.",
            ))
        }
    }
    Ok(n)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupManifest {
    pub schema: String,
    pub generated_at: String,
    pub app_version: String,
    pub migration_version: i64,
    pub counts: Vec<(String, u64)>,
}

/// Copia completa: un JSON por conjunto + `manifest.json`, en un ZIP.
pub fn write_backup(conn: &Connection, w: impl Write + Seek) -> AppResult<BackupManifest> {
    use zip::write::SimpleFileOptions;
    let zerr = |e: zip::result::ZipError| AppError::validation("file", e.to_string());
    // Instantánea coherente: todo se lee dentro de una misma transacción de lectura.
    let snapshot = conn.unchecked_transaction()?;
    let conn: &Connection = &snapshot;
    let mut zip = zip::ZipWriter::new(w);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut counts = Vec::new();
    for d in Dataset::ALL {
        if d == Dataset::CustomFoods {
            continue; // incluidos en la base de alimentos
        }
        zip.start_file(format!("{}.json", d.key()), opts)
            .map_err(zerr)?;
        let n = write_dataset(
            conn,
            d,
            ExportFormat::Json,
            "0000-01-01",
            "9999-12-31",
            &mut zip,
        )?;
        counts.push((d.key().to_string(), n));
    }
    let migration: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let manifest = BackupManifest {
        schema: crate::domain::export::SCHEMA.into(),
        generated_at: repo::now(conn)?,
        app_version: APP_VERSION.into(),
        migration_version: migration,
        counts,
    };
    zip.start_file("manifest.json", opts).map_err(zerr)?;
    serde_json::to_writer_pretty(&mut zip, &manifest)
        .map_err(|e| AppError::validation("file", e.to_string()))?;
    zip.finish().map_err(zerr)?;
    Ok(manifest)
}

/// Nº de registros de salud por conjunto (aviso previo a exportar).
pub fn health_counts(conn: &Connection) -> AppResult<(i64, i64)> {
    let intake: i64 = conn.query_row("SELECT COUNT(*) FROM intake_entry", [], |r| r.get(0))?;
    let body: i64 = conn.query_row("SELECT COUNT(*) FROM body_measurement", params![], |r| {
        r.get(0)
    })?;
    Ok((intake, body))
}

#[cfg(test)]
mod tests;
