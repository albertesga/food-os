//! Seguimiento nutricional (Fase 9): registro de ingesta con instantánea inmutable, correcciones,
//! notas, día, analítica, plan vs real, medidas corporales y marca de cereal integral.
//! Los valores guardados nunca se recalculan con la base de alimentos actual.
use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use super::planner_repo::{self, PlanEntryRef};
use super::{meals_repo, repo};
use crate::domain::builder::{MealDraft, PlateFormat};
use crate::domain::composition::nutrients::{convert, Unit, NUTRIENTS};
use crate::domain::engine::meal::MealResult;
use crate::domain::engine::totals::TotalStatus;
use crate::domain::meals::NutrientValues;
use crate::domain::planner::dates;
use crate::domain::planner::totals::PlanMetric;
use crate::domain::planner::EntryStatus;
use crate::domain::tracking::analytics::{
    analytics, period_range, Analytics, DayPoint, LogPoint, MetricValue, Period, MAX_DAYS,
};
use crate::domain::tracking::body::{self, Measurement, MeasurementInput, MeasurementSeries};
use crate::domain::tracking::day::{
    day_report, DayInput, DayReport, IntakeFacts, MicroTarget, NamedFood, PlanFacts,
};
use crate::domain::tracking::intake::{
    check_items, check_servings, check_time, clean_text, diff_items, item_facts, stored_totals,
    IntakeSource, ItemChange, ItemFact, LogItem, PlannedItem, StoredTotal, ValueKind, MAX_LABEL,
    MAX_NOTE, MAX_REASON,
};
use crate::error::{AppError, AppResult};

/// Plan vs real: como el planificador, hasta 6 semanas por consulta.
pub const MAX_COMPARE_DAYS: i64 = planner_repo::MAX_RANGE_DAYS;
const BUILT_LABEL: &str = "Comida libre";

fn enum_str<T: Serialize>(t: &T) -> String {
    serde_json::to_value(t)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

// ── Borrador de registro ────────────────────────────────────────────────────

/// Referencia (plan o comida guardada) escalada a las raciones registradas.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogDraft {
    pub source: IntakeSource,
    pub label: String,
    pub meal_id: Option<i64>,
    pub version_id: Option<i64>,
    pub servings: Option<f64>,
    pub plan_entry_id: Option<i64>,
    pub date: Option<String>,
    pub slot_position: Option<usize>,
    pub slot_name: Option<String>,
    pub time_hhmm: Option<String>,
    /// Ingredientes editables, con `plannedPosition` = su posición de referencia.
    pub items: Vec<LogItem>,
    /// Nombre de cada ingrediente de `items` (misma posición).
    pub item_names: Vec<String>,
    pub planned: Vec<PlannedItem>,
    /// Solo al corregir: registro de origen y su tipo de valor.
    pub intake_id: Option<i64>,
    pub value_kind: Option<ValueKind>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DraftRequest {
    #[serde(default)]
    pub plan_entry_id: Option<i64>,
    #[serde(default)]
    pub meal_id: Option<i64>,
    #[serde(default)]
    pub servings: Option<f64>,
}

struct Reference {
    label: String,
    meal_id: i64,
    version_id: i64,
    servings: f64,
    items: Vec<LogItem>,
    planned: Vec<PlannedItem>,
}

fn version_reference(
    conn: &Connection,
    meal_id: i64,
    version_id: i64,
    servings: f64,
) -> AppResult<Reference> {
    let label: String = conn
        .query_row("SELECT name FROM meal WHERE id = ?1", [meal_id], |r| {
            r.get(0)
        })
        .optional()?
        .ok_or_else(|| AppError::validation("mealId", "Comida no encontrada."))?;
    let (draft, json) = meals_repo::load_draft(conn, version_id)?;
    let result: MealResult = serde_json::from_str(&json)?;
    let factor = servings
        / if draft.servings > 0.0 {
            draft.servings
        } else {
            1.0
        };
    let items = draft
        .ingredients
        .into_iter()
        .enumerate()
        .map(|(k, mut i)| {
            i.quantity.amount *= factor;
            i.locked = false;
            LogItem {
                ingredient: i,
                planned_position: Some(k),
            }
        })
        .collect();
    let planned = result
        .ingredients
        .iter()
        .map(|i| PlannedItem {
            food_id: i.food.id.clone(),
            food_name: i.food.name.clone(),
            edible: i.edible_as_weighed * factor,
        })
        .collect();
    Ok(Reference {
        label,
        meal_id,
        version_id,
        servings,
        items,
        planned,
    })
}

fn latest_version(conn: &Connection, meal_id: i64) -> AppResult<i64> {
    conn.query_row(
        "SELECT id FROM meal_version WHERE meal_id = ?1 ORDER BY version_no DESC LIMIT 1",
        [meal_id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::validation("mealId", "Comida no encontrada."))
}

pub fn get_log_draft(conn: &Connection, req: DraftRequest) -> AppResult<LogDraft> {
    if let Some(pid) = req.plan_entry_id {
        let e = planner_repo::entry_ref(conn, pid)?;
        let r = version_reference(conn, e.meal_id, e.version_id, e.servings)?;
        return Ok(LogDraft {
            source: IntakeSource::Plan,
            label: r.label,
            meal_id: Some(r.meal_id),
            version_id: Some(r.version_id),
            servings: Some(r.servings),
            plan_entry_id: Some(pid),
            date: Some(e.date),
            slot_position: Some(e.slot_position),
            slot_name: Some(e.slot_name),
            time_hhmm: Some(e.time_hhmm),
            item_names: r.planned.iter().map(|p| p.food_name.clone()).collect(),
            items: r.items,
            planned: r.planned,
            intake_id: None,
            value_kind: None,
        });
    }
    let Some(meal_id) = req.meal_id else {
        return Err(AppError::validation(
            "mealId",
            "Indica una entrada del plan o una comida guardada.",
        ));
    };
    let servings = req.servings.unwrap_or(1.0);
    check_servings(servings)?;
    let r = version_reference(conn, meal_id, latest_version(conn, meal_id)?, servings)?;
    Ok(LogDraft {
        source: IntakeSource::SavedMeal,
        label: r.label,
        meal_id: Some(r.meal_id),
        version_id: Some(r.version_id),
        servings: Some(r.servings),
        plan_entry_id: None,
        date: None,
        slot_position: None,
        slot_name: None,
        time_hhmm: None,
        item_names: r.planned.iter().map(|p| p.food_name.clone()).collect(),
        items: r.items,
        planned: r.planned,
        intake_id: None,
        value_kind: None,
    })
}

/// Borrador para corregir un registro: sus ingredientes tal como se introdujeron (resultado del
/// motor guardado) enlazados a la referencia.
pub fn get_intake_draft(conn: &Connection, id: i64) -> AppResult<LogDraft> {
    type Row = (
        String,
        String,
        Option<i64>,
        Option<String>,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
        Option<f64>,
        Option<i64>,
        String,
    );
    let row: Row = conn
        .query_row(
            "SELECT date, time_hhmm, slot_position, slot_name, source, value_kind, label, meal_id, meal_version_id,
                    servings, plan_entry_id, engine_result_json FROM intake_entry WHERE id = ?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?,
                    r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Registro no encontrado."))?;
    let (date, time, slot, slot_name, source, kind, label, meal_id, vid, servings, pe, json) = row;
    let result: MealResult = serde_json::from_str(&json)?;
    let links: Vec<Option<usize>> = conn
        .prepare_cached(
            "SELECT planned_position FROM intake_item WHERE entry_id = ?1 AND change <> 'removed' ORDER BY position",
        )?
        .query_map([id], |r| r.get::<_, Option<i64>>(0))?
        .map(|x| x.map(|p| p.map(|p| p as usize)))
        .collect::<Result<_, _>>()?;
    let planned = match (meal_id, vid, servings) {
        (Some(m), Some(v), Some(s)) => version_reference(conn, m, v, s)?.planned,
        _ => vec![],
    };
    Ok(LogDraft {
        source: IntakeSource::parse(&source).unwrap_or(IntakeSource::Built),
        label,
        meal_id,
        version_id: vid,
        servings,
        plan_entry_id: pe,
        date: Some(date),
        slot_position: slot.map(|s| s as usize),
        slot_name,
        time_hhmm: Some(time),
        item_names: result
            .ingredients
            .iter()
            .map(|i| i.food.name.clone())
            .collect(),
        items: result
            .ingredients
            .into_iter()
            .enumerate()
            .map(|(k, i)| LogItem {
                ingredient: crate::domain::builder::BuilderIngredient {
                    food_id: i.food.id,
                    quantity: i.quantity,
                    role: i.role,
                    allocation: i.allocation,
                    locked: false,
                },
                planned_position: links.get(k).copied().flatten(),
            })
            .collect(),
        planned,
        intake_id: Some(id),
        value_kind: ValueKind::parse(&kind),
    })
}

// ── Registrar ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogInput {
    pub source: IntakeSource,
    pub value_kind: ValueKind,
    /// Ignorada para entradas del plan (se usa la fecha de la entrada).
    #[serde(default)]
    pub date: Option<String>,
    #[serde(default)]
    pub time_hhmm: Option<String>,
    #[serde(default)]
    pub slot_position: Option<usize>,
    #[serde(default)]
    pub plan_entry_id: Option<i64>,
    #[serde(default)]
    pub meal_id: Option<i64>,
    #[serde(default)]
    pub servings: Option<f64>,
    /// Comida guardada: versión concreta (al corregir); por defecto, la última.
    #[serde(default)]
    pub meal_version_id: Option<i64>,
    /// Solo comidas construidas.
    #[serde(default)]
    pub label: Option<String>,
    /// `None` = tal como la referencia (plan o comida guardada).
    #[serde(default)]
    pub items: Option<Vec<LogItem>>,
    #[serde(default)]
    pub note: Option<String>,
    /// Guarda también la comida construida con este nombre (Fase 4).
    #[serde(default)]
    pub save_as_meal: Option<String>,
}

struct Prepared {
    date: String,
    time_hhmm: String,
    slot_position: Option<usize>,
    slot_name: Option<String>,
    source: IntakeSource,
    value_kind: ValueKind,
    label: String,
    meal_id: Option<i64>,
    version_id: Option<i64>,
    servings: Option<f64>,
    plan: Option<PlanEntryRef>,
    result: MealResult,
    items: Vec<ItemFact>,
    totals: Vec<StoredTotal>,
    note: Option<String>,
    draft: MealDraft,
}

fn whole_grain_marks(conn: &Connection, ids: &[String]) -> AppResult<Vec<Option<bool>>> {
    let mut st = conn.prepare_cached(
        "SELECT EXISTS (SELECT 1 FROM food_whole_grain w
                        WHERE w.food_id = ?1 OR w.food_id = (SELECT concept_id FROM food WHERE id = ?1))",
    )?;
    ids.iter()
        .map(|id| {
            let on: bool = st.query_row([id], |r| r.get(0))?;
            Ok(on.then_some(true))
        })
        .collect()
}

/// Valida y calcula (solo lectura). `replacing_log` = `meal_log` del registro que se corrige.
fn prepare(conn: &Connection, input: LogInput, replacing_log: Option<i64>) -> AppResult<Prepared> {
    let slots = planner_repo::slots(conn)?;
    let note = clean_text("note", input.note, MAX_NOTE)?;
    let mut reference: Option<Reference> = None;
    let mut plan: Option<PlanEntryRef> = None;
    let (date, mut slot_position) = match input.source {
        IntakeSource::Plan => {
            let pid = input
                .plan_entry_id
                .ok_or_else(|| AppError::validation("planEntryId", "Falta la entrada del plan."))?;
            let e = planner_repo::entry_ref(conn, pid)?;
            if e.log_id.is_some() && e.log_id != replacing_log {
                return Err(AppError::validation(
                    "planEntryId",
                    "Esta entrada ya está registrada: corrige su registro.",
                ));
            }
            reference = Some(version_reference(
                conn,
                e.meal_id,
                e.version_id,
                e.servings,
            )?);
            let out = (e.date.clone(), Some(e.slot_position));
            plan = Some(e);
            out
        }
        source => {
            if input.plan_entry_id.is_some() {
                return Err(AppError::validation(
                    "planEntryId",
                    "Solo los registros del plan llevan entrada del plan.",
                ));
            }
            let date = input
                .date
                .clone()
                .ok_or_else(|| AppError::validation("date", "Falta la fecha."))?;
            dates::parse("date", &date)?;
            if source == IntakeSource::SavedMeal {
                let meal_id = input
                    .meal_id
                    .ok_or_else(|| AppError::validation("mealId", "Falta la comida."))?;
                let servings = input.servings.unwrap_or(1.0);
                check_servings(servings)?;
                let vid = match input.meal_version_id {
                    Some(v) => {
                        let ok: bool = conn.query_row(
                            "SELECT EXISTS (SELECT 1 FROM meal_version WHERE id = ?1 AND meal_id = ?2)",
                            params![v, meal_id],
                            |r| r.get(0),
                        )?;
                        if !ok {
                            return Err(AppError::validation(
                                "mealVersionId",
                                "La versión no pertenece a la comida.",
                            ));
                        }
                        v
                    }
                    None => latest_version(conn, meal_id)?,
                };
                reference = Some(version_reference(conn, meal_id, vid, servings)?);
            }
            (date, input.slot_position)
        }
    };
    if plan.is_none() {
        slot_position = input.slot_position;
    }
    if let Some(s) = slot_position {
        if s >= slots.len() {
            return Err(AppError::validation(
                "slotPosition",
                "La franja no existe en el horario.",
            ));
        }
    }
    let slot_name = match &plan {
        Some(e) => Some(e.slot_name.clone()),
        None => slot_position.map(|s| slots[s].name.clone()),
    };
    let time_hhmm = match (&input.time_hhmm, &plan, slot_position) {
        (Some(t), ..) => t.clone(),
        (None, Some(e), _) => e.time_hhmm.clone(),
        (None, None, Some(s)) => slots[s].time_hhmm.clone(),
        _ => return Err(AppError::validation("timeHhmm", "Falta la hora.")),
    };
    check_time("timeHhmm", &time_hhmm)?;

    let items: Vec<LogItem> = match (input.items, &reference) {
        (Some(i), _) => i,
        (None, Some(r)) => r.items.clone(),
        (None, None) => vec![],
    };
    check_items(&items)?;
    if input.source == IntakeSource::Food && items.len() != 1 {
        return Err(AppError::validation(
            "items",
            "Un alimento suelto lleva un solo alimento.",
        ));
    }
    let draft = MealDraft {
        format: PlateFormat::Custom,
        servings: 1.0,
        ingredients: items.iter().map(|i| i.ingredient.clone()).collect(),
        targets: vec![],
        margin_pct: crate::domain::builder::model::DEFAULT_MARGIN_PCT,
    };
    let result = meals_repo::evaluate(conn, &draft)?.result;
    let ids: Vec<String> = result
        .ingredients
        .iter()
        .map(|i| i.food.id.clone())
        .collect();
    let facts = item_facts(&result, 1.0, &whole_grain_marks(conn, &ids)?);
    let items_out = match &reference {
        Some(r) => {
            let links: Vec<Option<usize>> = items.iter().map(|i| i.planned_position).collect();
            diff_items(facts, &links, &r.planned)?
        }
        None => facts,
    };
    let label = match input.source {
        IntakeSource::Plan | IntakeSource::SavedMeal => reference
            .as_ref()
            .map(|r| r.label.clone())
            .unwrap_or_default(),
        IntakeSource::Food => result.ingredients[0].food.name.clone(),
        IntakeSource::Built => {
            clean_text("label", input.label, MAX_LABEL)?.unwrap_or_else(|| BUILT_LABEL.into())
        }
    };
    let label: String = label.chars().take(MAX_LABEL).collect();
    Ok(Prepared {
        totals: stored_totals(&result, 1.0),
        date,
        time_hhmm,
        slot_position,
        slot_name,
        source: input.source,
        value_kind: input.value_kind,
        label,
        meal_id: reference.as_ref().map(|r| r.meal_id),
        version_id: reference.as_ref().map(|r| r.version_id),
        servings: reference.as_ref().map(|r| r.servings),
        plan,
        result,
        items: items_out,
        note,
        draft,
    })
}

/// Escribe el registro (y su `meal_log` si viene del plan). Devuelve (registro, meal_log).
fn insert(tx: &Transaction, p: &Prepared, replaces: Option<i64>) -> AppResult<(i64, Option<i64>)> {
    let at = repo::now(tx)?;
    let mut log_id = None;
    if let Some(e) = &p.plan {
        if e.skipped {
            tx.execute(
                "UPDATE plan_entry SET status = 'planned', updated_at = ?2 WHERE id = ?1",
                params![e.id, at],
            )?;
        }
        tx.execute(
            "INSERT INTO meal_log (date, slot_position, slot_name, time_hhmm, meal_id, meal_version_id, servings, plan_entry_id, logged_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![e.date, e.slot_position as i64, e.slot_name, e.time_hhmm, e.meal_id, e.version_id, e.servings, e.id, at],
        )?;
        log_id = Some(tx.last_insert_rowid());
    }
    tx.execute(
        "INSERT INTO intake_entry (date, time_hhmm, slot_position, slot_name, source, value_kind, label, meal_id,
                                   meal_version_id, servings, plan_entry_id, meal_log_id, replaces_id, engine_result_json, logged_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            p.date,
            p.time_hhmm,
            p.slot_position.map(|s| s as i64),
            p.slot_name,
            p.source.as_str(),
            p.value_kind.as_str(),
            p.label,
            p.meal_id,
            p.version_id,
            p.servings,
            p.plan.as_ref().map(|e| e.id),
            log_id,
            replaces,
            serde_json::to_string(&p.result)?,
            at
        ],
    )?;
    let id = tx.last_insert_rowid();
    {
        let mut st = tx.prepare_cached(
            "INSERT INTO intake_item (entry_id, position, food_id, food_name, source_id, source_food_id, preparation_state,
                                      role, amount, unit, measured_as, edible_amount, per_100ml, whole_grain, change,
                                      planned_position, planned_food_id, planned_food_name, planned_edible_amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)",
        )?;
        for (k, f) in p.items.iter().enumerate() {
            let ing = p
                .result
                .ingredients
                .get(k)
                .filter(|_| f.change != ItemChange::Removed);
            let (source_id, source_food_id, prep, amount, unit, measured) = match ing {
                Some(i) => (
                    i.food.source_id.clone(),
                    i.food.source_food_id.clone(),
                    enum_str(&i.food.preparation_state),
                    i.quantity.amount,
                    enum_str(&i.quantity.unit),
                    enum_str(&i.quantity.measured_as),
                ),
                None => (
                    String::new(),
                    None,
                    "unspecified".into(),
                    0.0,
                    "g".into(),
                    "edible".into(),
                ),
            };
            st.execute(params![
                id,
                k as i64,
                f.food_id,
                f.food_name,
                source_id,
                source_food_id,
                prep,
                f.role.map(|r| enum_str(&r)),
                amount,
                unit,
                measured,
                f.edible,
                f.per_100ml,
                f.whole_grain,
                f.change.as_str(),
                f.planned_position.map(|p| p as i64),
                f.planned_food_id,
                f.planned_food_name,
                f.planned_edible
            ])?;
        }
    }
    {
        let mut st = tx.prepare_cached(
            "INSERT INTO intake_nutrient (entry_id, code, unit, value, status, items_with_data, items)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for t in &p.totals {
            st.execute(params![
                id,
                t.code,
                t.unit,
                t.value,
                enum_str(&t.status),
                t.items_with_data,
                t.items
            ])?;
        }
    }
    if let Some(n) = &p.note {
        tx.execute(
            "INSERT INTO intake_note (entry_id, date, text, created_at) VALUES (?1, NULL, ?2, ?3)",
            params![id, n, at],
        )?;
    }
    Ok((id, log_id))
}

pub fn log_intake(conn: &mut Connection, input: LogInput) -> AppResult<i64> {
    let save_as = clean_text(
        "saveAsMeal",
        input.save_as_meal.clone(),
        meals_repo::MAX_NAME,
    )?;
    let p = prepare(conn, input, None)?;
    // Comida guardada y registro en una sola transacción: o se guardan los dos o ninguno.
    let tx = conn.transaction()?;
    let mut saved = None;
    if let Some(name) = save_as {
        if !matches!(p.source, IntakeSource::Built | IntakeSource::Food) {
            return Err(AppError::validation(
                "saveAsMeal",
                "Solo se guardan como comida las construidas o los alimentos sueltos.",
            ));
        }
        saved = Some(meals_repo::write_meal(
            &tx,
            meals_repo::SaveMealInput {
                meal_id: None,
                name,
                draft: p.draft.clone(),
                notes: None,
                instructions: None,
                tags: vec![],
            },
        )?);
    }
    let (id, _) = insert(&tx, &p, None)?;
    tx.commit()?;
    if let Some(meal) = saved {
        let _ = meals_repo::after_meal_saved(conn, meal);
    }
    Ok(id)
}

/// Completar desde el planificador (Fase 7): registro tal como se planificó.
/// Fase 10 (importación): calcula el registro como lo haría `log_intake`, sin escribir nada.
pub(crate) fn preview_totals(conn: &Connection, input: LogInput) -> AppResult<Vec<StoredTotal>> {
    Ok(prepare(conn, input, None)?.totals)
}

/// Fase 10 (importación): registra dentro de una transacción ajena (para enlazar la procedencia en
/// la misma transacción). Sin «guardar como comida».
pub(crate) fn log_in_tx(tx: &Transaction, input: LogInput) -> AppResult<(i64, Vec<StoredTotal>)> {
    if input.save_as_meal.is_some() {
        return Err(AppError::validation(
            "saveAsMeal",
            "No disponible al importar.",
        ));
    }
    let p = prepare(tx, input, None)?;
    let (id, _) = insert(tx, &p, None)?;
    Ok((id, p.totals))
}

pub fn log_plan_as_planned(conn: &mut Connection, plan_entry_id: i64) -> AppResult<(i64, i64)> {
    let p = prepare(
        conn,
        LogInput {
            source: IntakeSource::Plan,
            value_kind: ValueKind::Consumed,
            date: None,
            time_hhmm: None,
            slot_position: None,
            plan_entry_id: Some(plan_entry_id),
            meal_id: None,
            servings: None,
            meal_version_id: None,
            label: None,
            items: None,
            note: None,
            save_as_meal: None,
        },
        None,
    )?;
    let tx = conn.transaction()?;
    let (id, log) = insert(&tx, &p, None)?;
    tx.commit()?;
    Ok((id, log.unwrap_or_default()))
}

struct Existing {
    source: String,
    plan_entry_id: Option<i64>,
    meal_log_id: Option<i64>,
    voided: bool,
}

fn existing(conn: &Connection, id: i64) -> AppResult<Existing> {
    conn.query_row(
        "SELECT e.plan_entry_id, e.meal_log_id, EXISTS (SELECT 1 FROM intake_void v WHERE v.entry_id = e.id), e.source
         FROM intake_entry e WHERE e.id = ?1",
        [id],
        |r| {
            Ok(Existing {
                plan_entry_id: r.get(0)?,
                meal_log_id: r.get(1)?,
                voided: r.get(2)?,
                source: r.get(3)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::validation("id", "Registro no encontrado."))
}

fn void_in(tx: &Transaction, id: i64, log: Option<i64>, reason: Option<&str>) -> AppResult<()> {
    let at = repo::now(tx)?;
    tx.execute(
        "INSERT INTO intake_void (entry_id, voided_at, reason) VALUES (?1, ?2, ?3)",
        params![id, at, reason],
    )?;
    if let Some(l) = log {
        tx.execute(
            "INSERT OR IGNORE INTO meal_log_void (log_id, voided_at, reason) VALUES (?1, ?2, ?3)",
            params![l, at, reason],
        )?;
    }
    Ok(())
}

/// Corrige un registro: lo anula y crea otro que lo referencia (mismo origen).
pub fn correct_intake(conn: &mut Connection, id: i64, input: LogInput) -> AppResult<i64> {
    let ex = existing(conn, id)?;
    if ex.voided {
        return Err(AppError::validation("id", "El registro ya está anulado."));
    }
    if input.source.as_str() != ex.source {
        return Err(AppError::validation(
            "source",
            "La corrección debe mantener el origen del registro.",
        ));
    }
    if input.plan_entry_id != ex.plan_entry_id {
        return Err(AppError::validation(
            "planEntryId",
            "La corrección debe mantener la entrada del plan.",
        ));
    }
    let p = prepare(conn, input, ex.meal_log_id)?;
    let tx = conn.transaction()?;
    void_in(&tx, id, ex.meal_log_id, Some("Corregido"))?;
    let (new_id, _) = insert(&tx, &p, Some(id))?;
    tx.commit()?;
    Ok(new_id)
}

pub fn void_intake(conn: &mut Connection, id: i64, reason: Option<String>) -> AppResult<()> {
    let reason = clean_text("reason", reason, MAX_REASON)?;
    let ex = existing(conn, id)?;
    if ex.voided {
        return Err(AppError::validation("id", "El registro ya está anulado."));
    }
    let tx = conn.transaction()?;
    void_in(&tx, id, ex.meal_log_id, reason.as_deref())?;
    tx.commit()?;
    Ok(())
}

/// Deshacer desde el planificador: anula el `meal_log` y el registro de ingesta enlazado.
pub fn void_by_meal_log(tx: &Transaction, log: i64, reason: Option<&str>) -> AppResult<()> {
    let linked: Option<i64> = tx
        .query_row(
            "SELECT e.id FROM intake_entry e WHERE e.meal_log_id = ?1
               AND NOT EXISTS (SELECT 1 FROM intake_void v WHERE v.entry_id = e.id)",
            [log],
            |r| r.get(0),
        )
        .optional()?;
    match linked {
        Some(id) => void_in(tx, id, Some(log), reason),
        None => {
            tx.execute(
                "INSERT INTO meal_log_void (log_id, voided_at, reason) VALUES (?1, ?2, ?3)",
                params![log, repo::now(tx)?, reason],
            )?;
            Ok(())
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    #[serde(default)]
    pub entry_id: Option<i64>,
    #[serde(default)]
    pub date: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteView {
    pub id: i64,
    pub entry_id: Option<i64>,
    pub text: String,
    pub created_at: String,
}

pub fn add_note(conn: &Connection, n: NoteInput) -> AppResult<i64> {
    let text = clean_text("text", Some(n.text), MAX_NOTE)?
        .ok_or_else(|| AppError::validation("text", "La nota está vacía."))?;
    match (n.entry_id, &n.date) {
        (Some(e), None) => {
            existing(conn, e)?;
        }
        (None, Some(d)) => {
            dates::parse("date", d)?;
        }
        _ => {
            return Err(AppError::validation(
                "entryId",
                "La nota va en un registro o en un día.",
            ))
        }
    }
    conn.execute(
        "INSERT INTO intake_note (entry_id, date, text, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![n.entry_id, n.date, text, repo::now(conn)?],
    )?;
    Ok(conn.last_insert_rowid())
}

fn notes_for_day(conn: &Connection, date: &str) -> AppResult<Vec<NoteView>> {
    Ok(conn
        .prepare_cached(
            "SELECT n.id, n.entry_id, n.text, n.created_at FROM intake_note n
             LEFT JOIN intake_entry e ON e.id = n.entry_id
             WHERE n.date = ?1 OR e.date = ?1 ORDER BY n.id",
        )?
        .query_map([date], |r| {
            Ok(NoteView {
                id: r.get(0)?,
                entry_id: r.get(1)?,
                text: r.get(2)?,
                created_at: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

// ── Lectura de registros ────────────────────────────────────────────────────

fn parse_or<T: serde::de::DeserializeOwned>(s: &str, d: T) -> T {
    crate::domain::composition::enum_parse(s).unwrap_or(d)
}

/// Registros vigentes del rango, en orden de fecha y hora. Incluye los `meal_log` de la Fase 7 sin
/// registro de ingesta (id negativo, `legacy`), con los valores de su versión.
pub fn load_intake(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<IntakeFacts>> {
    type Row = (
        i64,
        String,
        String,
        Option<i64>,
        Option<String>,
        String,
        String,
        String,
        Option<i64>,
        Option<i64>,
    );
    let rows: Vec<Row> = conn
        .prepare_cached(
            "SELECT e.id, e.date, e.time_hhmm, e.slot_position, e.slot_name, e.source, e.value_kind, e.label,
                    e.meal_id, e.plan_entry_id
             FROM intake_entry e
             WHERE e.date BETWEEN ?1 AND ?2 AND NOT EXISTS (SELECT 1 FROM intake_void v WHERE v.entry_id = e.id)
             ORDER BY e.date, e.time_hhmm, e.id",
        )?
        .query_map([from, to], |r| {
            Ok((
                r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?,
                r.get(8)?, r.get(9)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut totals: HashMap<i64, Vec<StoredTotal>> = HashMap::new();
    {
        let mut st = conn.prepare_cached(
            "SELECT n.entry_id, n.code, n.unit, n.value, n.status, n.items_with_data, n.items
             FROM intake_nutrient n JOIN intake_entry e ON e.id = n.entry_id
             WHERE e.date BETWEEN ?1 AND ?2",
        )?;
        let it = st.query_map([from, to], |r| {
            let status: String = r.get(4)?;
            Ok((
                r.get::<_, i64>(0)?,
                StoredTotal {
                    code: r.get(1)?,
                    unit: r.get(2)?,
                    value: r.get(3)?,
                    status: parse_or(&status, TotalStatus::Missing),
                    items_with_data: r.get(5)?,
                    items: r.get(6)?,
                },
            ))
        })?;
        for x in it {
            let (id, t) = x?;
            totals.entry(id).or_default().push(t);
        }
    }
    let mut items: HashMap<i64, Vec<ItemFact>> = HashMap::new();
    {
        let mut st = conn.prepare_cached(
            // Los nombres guardados no se reescriben (histórico); si coinciden con el original de la
            // fuente y hay traducción para mostrar, se muestra en español.
            "SELECT i.entry_id, i.food_id,
                    COALESCE((SELECT f.display_name_es FROM food f WHERE f.id = i.food_id AND f.name_es = i.food_name), i.food_name),
                    i.role, i.edible_amount, i.per_100ml, i.whole_grain, i.change,
                    i.planned_food_id,
                    COALESCE((SELECT f.display_name_es FROM food f WHERE f.id = i.planned_food_id AND f.name_es = i.planned_food_name),
                             i.planned_food_name),
                    i.planned_edible_amount, i.planned_position
             FROM intake_item i JOIN intake_entry e ON e.id = i.entry_id
             WHERE e.date BETWEEN ?1 AND ?2 ORDER BY i.entry_id, i.position",
        )?;
        let it = st.query_map([from, to], |r| {
            let role: Option<String> = r.get(3)?;
            let change: String = r.get(7)?;
            Ok((
                r.get::<_, i64>(0)?,
                ItemFact {
                    food_id: r.get(1)?,
                    food_name: r.get(2)?,
                    role: role.and_then(|s| crate::domain::engine::food::CulinaryRole::parse(&s)),
                    edible: r.get(4)?,
                    per_100ml: r.get(5)?,
                    whole_grain: r.get(6)?,
                    change: ItemChange::parse(&change).unwrap_or(ItemChange::None),
                    planned_position: r.get::<_, Option<i64>>(11)?.map(|p| p as usize),
                    planned_food_id: r.get(8)?,
                    planned_food_name: r.get(9)?,
                    planned_edible: r.get(10)?,
                },
            ))
        })?;
        for x in it {
            let (id, f) = x?;
            items.entry(id).or_default().push(f);
        }
    }
    let mut out: Vec<IntakeFacts> = rows
        .into_iter()
        .map(
            |(id, date, time, slot, slot_name, source, kind, label, meal_id, plan_entry_id)| {
                IntakeFacts {
                    id,
                    date,
                    time_hhmm: time,
                    slot_position: slot.map(|s| s as usize),
                    slot_name,
                    source: IntakeSource::parse(&source).unwrap_or(IntakeSource::Built),
                    value_kind: ValueKind::parse(&kind).unwrap_or(ValueKind::Consumed),
                    label,
                    meal_id,
                    plan_entry_id,
                    legacy: false,
                    totals: totals.remove(&id).unwrap_or_default(),
                    items: items.remove(&id).unwrap_or_default(),
                }
            },
        )
        .collect();

    // Registros de la Fase 7 anteriores a la Fase 9.
    type Legacy = (
        i64,
        String,
        i64,
        String,
        String,
        i64,
        i64,
        f64,
        Option<i64>,
        String,
    );
    let legacy: Vec<Legacy> = conn
        .prepare_cached(
            "SELECT l.id, l.date, l.slot_position, l.slot_name, l.time_hhmm, l.meal_id, l.meal_version_id, l.servings,
                    l.plan_entry_id, m.name
             FROM meal_log l JOIN meal m ON m.id = l.meal_id
             WHERE l.date BETWEEN ?1 AND ?2
               AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id)
               AND NOT EXISTS (SELECT 1 FROM intake_entry e WHERE e.meal_log_id = l.id)",
        )?
        .query_map([from, to], |r| {
            Ok((
                r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?,
                r.get(8)?, r.get(9)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut results: HashMap<i64, MealResult> = HashMap::new();
    for (id, date, slot, slot_name, time, meal_id, vid, servings, pe, name) in legacy {
        if let std::collections::hash_map::Entry::Vacant(e) = results.entry(vid) {
            let json: String = conn.query_row(
                "SELECT engine_result_json FROM meal_version WHERE id = ?1",
                [vid],
                |r| r.get(0),
            )?;
            e.insert(serde_json::from_str(&json)?);
        }
        let r = &results[&vid];
        let factor = servings / if r.servings > 0.0 { r.servings } else { 1.0 };
        out.push(IntakeFacts {
            id: -id,
            date,
            time_hhmm: time,
            slot_position: Some(slot as usize),
            slot_name: Some(slot_name),
            source: IntakeSource::Plan,
            value_kind: ValueKind::Consumed,
            label: name,
            meal_id: Some(meal_id),
            plan_entry_id: pe,
            legacy: true,
            totals: stored_totals(r, factor),
            items: item_facts(r, factor, &[]),
        });
    }
    out.sort_by(|a, b| {
        (a.date.as_str(), a.time_hhmm.as_str(), a.id).cmp(&(
            b.date.as_str(),
            b.time_hhmm.as_str(),
            b.id,
        ))
    });
    Ok(out)
}

// ── Objetivos ───────────────────────────────────────────────────────────────

/// Versiones del objetivo diario (id, created_at, valores) en orden de id.
pub(crate) fn target_versions(conn: &Connection) -> AppResult<Vec<(i64, String, NutrientValues)>> {
    Ok(conn
        .prepare_cached(
            "SELECT id, created_at, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g
             FROM daily_nutrition_target ORDER BY id",
        )?
        .query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                NutrientValues {
                    energy_kcal: r.get(2)?,
                    protein_g: r.get(3)?,
                    carbs_g: r.get(4)?,
                    fat_g: r.get(5)?,
                    fiber_g: r.get(6)?,
                    vegetables_g: r.get(7)?,
                    fruit_g: r.get(8)?,
                },
            ))
        })?
        .collect::<Result<_, _>>()?)
}

/// Versión vigente al terminar `date` (mismo criterio que el planificador); si no hay, la primera.
fn version_for<'a>(
    versions: &'a [(i64, String, NutrientValues)],
    date: &str,
) -> Option<&'a (i64, String, NutrientValues)> {
    let end = format!("{date}T23:59:59.999Z");
    versions
        .iter()
        .rev()
        .find(|v| v.1.as_str() <= end.as_str())
        .or(versions.first())
}

fn norm(s: &str) -> String {
    s.trim().to_lowercase()
}

/// Objetivos de micronutrientes del usuario (texto libre de la Fase 1) que se pueden asociar sin
/// ambigüedad a un código de `nutrient_definition` y convertir a su unidad.
fn micro_targets(conn: &Connection, target_id: Option<i64>) -> AppResult<Vec<MicroTarget>> {
    let Some(tid) = target_id else {
        return Ok(vec![]);
    };
    let defs: Vec<(String, String)> = conn
        .prepare_cached("SELECT code, name_es FROM nutrient_definition")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let rows: Vec<(String, f64, String)> = conn
        .prepare_cached(
            "SELECT nutrient, amount, unit FROM micronutrient_target WHERE target_id = ?1",
        )?
        .query_map([tid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for (name, amount, unit) in rows {
        let n = norm(&name);
        let hit = defs.iter().find(|(code, es)| {
            let es = norm(es);
            n == *code
                || n == es
                || es.starts_with(&format!("{n} ("))
                || n.replace(' ', "_") == *code
        });
        let Some((code, _)) = hit else { continue };
        let Some(def) = NUTRIENTS.iter().find(|d| d.code == code) else {
            continue;
        };
        let Some(v) = Unit::parse(&unit).and_then(|u| convert(amount, u, def.unit)) else {
            continue;
        };
        out.push(MicroTarget {
            code: code.clone(),
            amount: v,
        });
    }
    Ok(out)
}

// ── Día ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotBrief {
    pub position: usize,
    pub name: String,
    pub time_hhmm: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingDay {
    pub report: DayReport,
    pub notes: Vec<NoteView>,
    pub slots: Vec<SlotBrief>,
    /// Hay objetivo diario configurado.
    pub has_targets: bool,
}

fn plan_facts(
    conn: &Connection,
    from: &str,
    to: &str,
) -> AppResult<BTreeMap<String, Vec<PlanFacts>>> {
    let plan = planner_repo::get_plan(conn, from, to)?;
    Ok(plan
        .days
        .into_iter()
        .map(|d| {
            let facts = d
                .entries
                .into_iter()
                .map(|e| PlanFacts {
                    entry_id: e.id,
                    slot_position: e.slot_position,
                    slot_name: e.slot_name,
                    time_hhmm: e.time_hhmm,
                    meal_name: e.meal_name,
                    status: e.status,
                    metrics: e.values.metrics,
                })
                .collect();
            (d.date, facts)
        })
        .collect())
}

pub fn get_day(conn: &Connection, date: &str, now_hhmm: Option<String>) -> AppResult<TrackingDay> {
    dates::parse("date", date)?;
    if let Some(t) = &now_hhmm {
        check_time("nowHhmm", t)?;
    }
    let slots = planner_repo::slots(conn)?;
    let intake = load_intake(conn, date, date)?;
    let plan = plan_facts(conn, date, date)?
        .remove(date)
        .unwrap_or_default();
    let versions = target_versions(conn)?;
    let v = version_for(&versions, date);
    let targets = v.map(|v| v.2.clone()).unwrap_or_default();
    let micro = micro_targets(conn, v.map(|v| v.0))?;
    let report = day_report(DayInput {
        date,
        slots: slots.len(),
        intake: &intake,
        plan: &plan,
        targets: &targets,
        micro_targets: &micro,
        now_hhmm: now_hhmm.as_deref(),
    });
    Ok(TrackingDay {
        report,
        notes: notes_for_day(conn, date)?,
        slots: slots
            .into_iter()
            .map(|s| SlotBrief {
                position: s.position,
                name: s.name,
                time_hhmm: s.time_hhmm,
            })
            .collect(),
        has_targets: v.is_some(),
    })
}

// ── Analítica ───────────────────────────────────────────────────────────────

fn first_date(conn: &Connection) -> AppResult<Option<String>> {
    Ok(conn.query_row(
        "SELECT MIN(d) FROM (SELECT MIN(date) AS d FROM intake_entry UNION ALL SELECT MIN(date) FROM meal_log)",
        [],
        |r| r.get(0),
    )?)
}

pub fn get_analytics(conn: &Connection, period: Period, today: &str) -> AppResult<Analytics> {
    let (from, to) = period_range(period, today, first_date(conn)?.as_deref())?;
    let r = range_data(conn, &from, &to)?;
    let tolerance = planner_repo::get_settings(conn)?.tolerance_pct;
    Ok(analytics(period, &from, &to, r.days, &r.logs, tolerance))
}

/// Datos por día de un rango (Fases 9 y 10): puntos diarios, registros vigentes y omitidas.
pub struct RangeData {
    pub days: Vec<DayPoint>,
    pub logs: Vec<LogPoint>,
    pub intake: Vec<IntakeFacts>,
    /// (fecha, posición de franja) omitidas en el plan.
    pub skipped: Vec<(String, usize)>,
}

pub fn range_data(conn: &Connection, from: &str, to: &str) -> AppResult<RangeData> {
    let (from, to) = (from.to_string(), to.to_string());
    let all = dates::range(&from, &to, MAX_DAYS)?;
    let n_slots = planner_repo::slots(conn)?.len();
    let mut by_day: BTreeMap<String, Vec<IntakeFacts>> = BTreeMap::new();
    for f in load_intake(conn, &from, &to)? {
        by_day.entry(f.date.clone()).or_default().push(f);
    }
    let mut skipped: HashMap<String, Vec<usize>> = HashMap::new();
    {
        let mut st = conn.prepare_cached(
            "SELECT date, slot_position FROM plan_entry WHERE status = 'skipped' AND date BETWEEN ?1 AND ?2",
        )?;
        let it = st.query_map([&from, &to], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        for x in it {
            let (d, s) = x?;
            skipped.entry(d).or_default().push(s as usize);
        }
    }
    let versions = target_versions(conn)?;
    let mut logs: Vec<LogPoint> = Vec::new();
    let days: Vec<DayPoint> = all
        .iter()
        .map(|date| {
            let facts = by_day.get(date).map(Vec::as_slice).unwrap_or(&[]);
            let sk = skipped.get(date).map(Vec::as_slice).unwrap_or(&[]);
            let complete = (0..n_slots)
                .all(|s| facts.iter().any(|f| f.slot_position == Some(s)) || sk.contains(&s));
            for f in facts {
                logs.push(LogPoint {
                    date: date.clone(),
                    slot_name: f.slot_name.clone(),
                    meal_id: f.meal_id,
                    meal_name: f.meal_id.map(|_| f.label.clone()),
                    food_ids: f
                        .items
                        .iter()
                        .filter(|i| i.change != ItemChange::Removed)
                        .map(|i| i.food_id.clone())
                        .collect(),
                });
            }
            let report_rows = crate::domain::tracking::day::day_report(DayInput {
                date,
                slots: 0,
                intake: facts,
                plan: &[],
                targets: &NutrientValues::default(),
                micro_targets: &[],
                now_hhmm: None,
            })
            .rows;
            let targets = version_for(&versions, date)
                .map(|v| v.2.clone())
                .unwrap_or_default();
            DayPoint {
                date: date.clone(),
                has_log: !facts.is_empty(),
                complete,
                has_estimated: facts.iter().any(|f| f.value_kind == ValueKind::Estimated),
                registered: report_rows
                    .iter()
                    .map(|r| MetricValue {
                        value: r.registered.value,
                        partial: !matches!(
                            r.registered.status,
                            TotalStatus::Complete | TotalStatus::Empty
                        ),
                    })
                    .collect(),
                targets: PlanMetric::ALL.iter().map(|m| m.of(&targets)).collect(),
            }
        })
        .collect();
    let mut skipped_list: Vec<(String, usize)> = skipped
        .into_iter()
        .flat_map(|(d, v)| v.into_iter().map(move |s| (d.clone(), s)))
        .collect();
    skipped_list.sort();
    Ok(RangeData {
        days,
        logs,
        intake: by_day.into_values().flatten().collect(),
        skipped: skipped_list,
    })
}

// ── Plan vs real ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareMetric {
    pub metric: PlanMetric,
    pub unit: String,
    pub planned: Option<f64>,
    pub planned_partial: bool,
    pub registered: Option<f64>,
    pub registered_partial: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MealCounts {
    pub planned: u32,
    pub consumed: u32,
    pub skipped: u32,
    pub pending: u32,
    pub unplanned: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientChangeRow {
    pub date: String,
    pub entry_id: i64,
    pub meal: String,
    pub change: ItemChange,
    pub planned_food: Option<String>,
    pub actual_food: Option<String>,
    pub planned_g: Option<f64>,
    pub actual_g: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareDay {
    pub date: String,
    pub metrics: Vec<CompareMetric>,
    pub meals: MealCounts,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanVsActual {
    pub from: String,
    pub to: String,
    pub days: Vec<CompareDay>,
    pub totals: Vec<CompareMetric>,
    pub meals: MealCounts,
    pub changes: Vec<IngredientChangeRow>,
}

pub fn plan_vs_actual(conn: &Connection, from: &str, to: &str) -> AppResult<PlanVsActual> {
    let all = dates::range(from, to, MAX_COMPARE_DAYS)?;
    let mut plans = plan_facts(conn, from, to)?;
    let mut by_day: BTreeMap<String, Vec<IntakeFacts>> = BTreeMap::new();
    for f in load_intake(conn, from, to)? {
        by_day.entry(f.date.clone()).or_default().push(f);
    }
    let mut days = Vec::new();
    let mut changes = Vec::new();
    let mut total = MealCounts::default();
    let mut sums: Vec<(f64, bool, f64, bool)> =
        vec![(0.0, false, 0.0, false); PlanMetric::ALL.len()];
    for date in &all {
        let plan = plans.remove(date).unwrap_or_default();
        let intake = by_day.remove(date).unwrap_or_default();
        let r = day_report(DayInput {
            date,
            slots: 0,
            intake: &intake,
            plan: &plan,
            targets: &NutrientValues::default(),
            micro_targets: &[],
            now_hhmm: None,
        });
        let partial = |s: TotalStatus| !matches!(s, TotalStatus::Complete | TotalStatus::Empty);
        let metrics: Vec<CompareMetric> = r
            .rows
            .iter()
            .map(|row| CompareMetric {
                metric: row.metric,
                unit: row.unit.clone(),
                planned: row.planned.value,
                planned_partial: partial(row.planned.status),
                registered: row.registered.value,
                registered_partial: partial(row.registered.status),
            })
            .collect();
        for (k, m) in metrics.iter().enumerate() {
            let s = &mut sums[k];
            s.0 += m.planned.unwrap_or(0.0);
            s.1 |= m.planned_partial || m.planned.is_none();
            s.2 += m.registered.unwrap_or(0.0);
            s.3 |= m.registered_partial || m.registered.is_none();
        }
        let mc = MealCounts {
            planned: plan.len() as u32,
            consumed: plan
                .iter()
                .filter(|p| p.status == EntryStatus::Completed)
                .count() as u32,
            skipped: plan
                .iter()
                .filter(|p| p.status == EntryStatus::Skipped)
                .count() as u32,
            pending: plan
                .iter()
                .filter(|p| p.status == EntryStatus::Planned)
                .count() as u32,
            unplanned: intake.iter().filter(|f| f.plan_entry_id.is_none()).count() as u32,
        };
        total.planned += mc.planned;
        total.consumed += mc.consumed;
        total.skipped += mc.skipped;
        total.pending += mc.pending;
        total.unplanned += mc.unplanned;
        for f in intake.iter().filter(|f| f.plan_entry_id.is_some()) {
            for i in f
                .items
                .iter()
                .filter(|i| !matches!(i.change, ItemChange::AsPlanned | ItemChange::None))
            {
                changes.push(IngredientChangeRow {
                    date: date.clone(),
                    entry_id: f.id,
                    meal: f.label.clone(),
                    change: i.change,
                    planned_food: i.planned_food_name.clone(),
                    actual_food: (i.change != ItemChange::Removed).then(|| i.food_name.clone()),
                    planned_g: i.planned_edible,
                    actual_g: (i.change != ItemChange::Removed).then_some(i.edible),
                });
            }
        }
        days.push(CompareDay {
            date: date.clone(),
            metrics,
            meals: mc,
        });
    }
    Ok(PlanVsActual {
        from: from.into(),
        to: to.into(),
        totals: PlanMetric::ALL
            .iter()
            .zip(sums)
            .map(|(m, s)| CompareMetric {
                metric: *m,
                unit: m.unit().into(),
                planned: Some(s.0),
                planned_partial: s.1,
                registered: Some(s.2),
                registered_partial: s.3,
            })
            .collect(),
        days,
        meals: total,
        changes,
    })
}

// ── Medidas corporales ──────────────────────────────────────────────────────

pub fn add_measurement(conn: &Connection, m: MeasurementInput) -> AppResult<i64> {
    dates::parse("date", &m.date)?;
    let (label, note) = body::validate(&m)?;
    conn.execute(
        "INSERT INTO body_measurement (date, kind, label, value, unit, note, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![m.date, m.kind.as_str(), label, m.value, m.kind.unit(), note, repo::now(conn)?],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn void_measurement(conn: &Connection, id: i64) -> AppResult<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM body_measurement WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::validation("id", "Medida no encontrada."));
    }
    conn.execute(
        "INSERT OR IGNORE INTO body_measurement_void (measurement_id, voided_at) VALUES (?1, ?2)",
        params![id, repo::now(conn)?],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BodyView {
    pub measurements: Vec<Measurement>,
    pub series: Vec<MeasurementSeries>,
    pub notice: String,
}

pub fn list_measurements(conn: &Connection, period: Period, today: &str) -> AppResult<BodyView> {
    let first: Option<String> =
        conn.query_row("SELECT MIN(date) FROM body_measurement", [], |r| r.get(0))?;
    let (from, to) = period_range(period, today, first.as_deref())?;
    let ms = load_measurements(conn, &from, &to)?;
    let mut asc = ms.clone();
    asc.reverse();
    Ok(BodyView {
        series: body::series(&asc),
        measurements: ms,
        notice: body::FLUCTUATION_NOTICE.into(),
    })
}

/// Medidas del rango (incluidas anuladas, marcadas), de la más reciente a la más antigua.
pub fn load_measurements(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<Measurement>> {
    let ms: Vec<Measurement> = conn
        .prepare_cached(
            "SELECT m.id, m.date, m.kind, m.label, m.value, m.unit, m.note, m.created_at,
                    EXISTS (SELECT 1 FROM body_measurement_void v WHERE v.measurement_id = m.id)
             FROM body_measurement m WHERE m.date BETWEEN ?1 AND ?2 ORDER BY m.date DESC, m.id DESC",
        )?
        .query_map([from, to], |r| {
            let kind: String = r.get(2)?;
            Ok(Measurement {
                id: r.get(0)?,
                date: r.get(1)?,
                kind: body::MeasurementKind::parse(&kind).unwrap_or(body::MeasurementKind::Other),
                label: r.get(3)?,
                value: r.get(4)?,
                unit: r.get(5)?,
                note: r.get(6)?,
                created_at: r.get(7)?,
                voided: r.get(8)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(ms)
}

// ── Cereal integral ─────────────────────────────────────────────────────────

pub fn set_whole_grain(conn: &Connection, food_id: &str, on: bool) -> AppResult<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM food WHERE id = ?1)",
        [food_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::validation("foodId", "No existe el alimento."));
    }
    if on {
        conn.execute(
            "INSERT OR IGNORE INTO food_whole_grain (food_id, set_by, created_at) VALUES (?1, 'user', ?2)",
            params![food_id, repo::now(conn)?],
        )?;
    } else {
        conn.execute("DELETE FROM food_whole_grain WHERE food_id = ?1", [food_id])?;
    }
    Ok(())
}

pub fn list_whole_grain(conn: &Connection) -> AppResult<Vec<NamedFood>> {
    Ok(conn
        .prepare_cached(
            "SELECT w.food_id, COALESCE(f.display_name_es, f.name_es) FROM food_whole_grain w JOIN food f ON f.id = w.food_id
             ORDER BY COALESCE(f.display_name_es, f.name_es)",
        )?
        .query_map([], |r| {
            Ok(NamedFood {
                food_id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::planner_repo::{
        complete_entry, get_plan, undo_completion, update_entry, UpdateEntryInput,
    };
    use crate::db::test_support::{ing, meal, plan, setup, ARROZ, BROCOLI, MON, POLLO};
    use crate::domain::builder::BuilderIngredient;
    use crate::domain::composition::PreparationState;
    use crate::domain::engine::food::CulinaryRole;
    use crate::domain::engine::quantity::QuantityInput;
    use crate::domain::tracking::body::MeasurementKind;

    fn item(id: &str, g: f64, planned: Option<usize>) -> LogItem {
        LogItem {
            ingredient: BuilderIngredient {
                food_id: id.into(),
                quantity: QuantityInput::grams(g),
                role: None,
                allocation: vec![],
                locked: false,
            },
            planned_position: planned,
        }
    }

    fn food_input(date: &str, id: &str, g: f64, kind: ValueKind, slot: Option<usize>) -> LogInput {
        LogInput {
            source: IntakeSource::Food,
            value_kind: kind,
            date: Some(date.into()),
            time_hhmm: Some("10:30".into()),
            slot_position: slot,
            plan_entry_id: None,
            meal_id: None,
            servings: None,
            meal_version_id: None,
            label: None,
            items: Some(vec![item(id, g, None)]),
            note: None,
            save_as_meal: None,
        }
    }

    fn kcal(f: &IntakeFacts) -> f64 {
        f.total("energy_kcal").unwrap().value.unwrap()
    }

    #[test]
    fn alimento_suelto_con_instantanea_e_inmutable() {
        let mut c = setup();
        // Pollo crudo de prueba: 120 kcal/100 g → 150 g = 180 kcal.
        let id = log_intake(
            &mut c,
            food_input(MON, POLLO, 150.0, ValueKind::Consumed, Some(1)),
        )
        .unwrap();
        let f = load_intake(&c, MON, MON).unwrap();
        assert_eq!(f.len(), 1);
        assert!((kcal(&f[0]) - 180.0).abs() < 1e-9);
        assert_eq!(f[0].label, "Pollo crudo");
        assert_eq!(f[0].slot_name.as_deref(), Some("Comida"));
        let (src, prep): (String, String) = c
            .query_row(
                "SELECT source_id, preparation_state FROM intake_item WHERE entry_id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!((src.as_str(), prep.as_str()), ("user", "raw"));
        for sql in [
            "UPDATE intake_entry SET date = '2026-01-01' WHERE id = ?1",
            "DELETE FROM intake_entry WHERE id = ?1",
            "UPDATE intake_item SET amount = 1 WHERE entry_id = ?1",
            "DELETE FROM intake_nutrient WHERE entry_id = ?1",
            "INSERT INTO intake_item (entry_id, position, food_id, food_name, source_id, preparation_state, amount, unit, measured_as, edible_amount, change) VALUES (?1, 9, 'x', 'x', 'x', 'raw', 1, 'g', 'edible', 1, 'none')",
        ] {
            assert!(c.execute(sql, [id]).is_err(), "{sql}");
        }
        // Un cambio posterior en la base de alimentos no reescribe el histórico: la instantánea
        // guardada (resultado del motor y totales) es la que se lee.
        c.execute(
            "INSERT INTO food_nutrient (food_id, nutrient_code, value, unit, status) SELECT ?1, 'iron', 1, 'mg', 'measured'",
            [POLLO],
        )
        .ok();
        let again = load_intake(&c, MON, MON).unwrap();
        assert!((kcal(&again[0]) - 180.0).abs() < 1e-9);
        assert_eq!(
            again[0].total("iron").unwrap().value,
            f[0].total("iron").unwrap().value
        );
    }

    #[test]
    fn plan_ajustado_con_sustitucion_y_meal_log() {
        let mut c = setup();
        let m = meal(
            &mut c,
            "Pollo con arroz",
            1.0,
            vec![ing(POLLO, 150.0, None), ing(ARROZ, 80.0, None)],
        );
        let e = plan(&mut c, MON, 1, m, None);
        let d = get_log_draft(
            &c,
            DraftRequest {
                plan_entry_id: Some(e),
                meal_id: None,
                servings: None,
            },
        )
        .unwrap();
        assert_eq!(d.items.len(), 2);
        // Pollo → brócoli (sustituido), arroz 80 → 60 g, sin cambios en otros.
        let items = vec![item(BROCOLI, 150.0, Some(0)), item(ARROZ, 60.0, Some(1))];
        let id = log_intake(
            &mut c,
            LogInput {
                source: IntakeSource::Plan,
                value_kind: ValueKind::Consumed,
                date: None,
                time_hhmm: None,
                slot_position: None,
                plan_entry_id: Some(e),
                meal_id: None,
                servings: None,
                meal_version_id: None,
                label: None,
                items: Some(items),
                note: Some("Sin pollo en casa".into()),
                save_as_meal: None,
            },
        )
        .unwrap();
        let f = &load_intake(&c, MON, MON).unwrap()[0];
        assert_eq!(f.items[0].change, ItemChange::Substituted);
        assert_eq!(f.items[0].planned_food_id.as_deref(), Some(POLLO));
        assert_eq!(f.items[1].change, ItemChange::Quantity);
        assert_eq!(f.items[1].planned_edible, Some(80.0));
        // La entrada queda completada (meal_log de la Fase 7 enlazado).
        let p = get_plan(&c, MON, MON).unwrap();
        assert_eq!(p.days[0].entries[0].status, EntryStatus::Completed);
        assert!(log_intake(
            &mut c,
            LogInput {
                source: IntakeSource::Plan,
                value_kind: ValueKind::Consumed,
                date: None,
                time_hhmm: None,
                slot_position: None,
                plan_entry_id: Some(e),
                meal_id: None,
                servings: None,
                meal_version_id: None,
                label: None,
                items: None,
                note: None,
                save_as_meal: None
            }
        )
        .is_err());
        let pva = plan_vs_actual(&c, MON, MON).unwrap();
        assert_eq!(pva.meals.consumed, 1);
        assert_eq!(pva.changes.len(), 2);
        assert_eq!(pva.changes[0].planned_food.as_deref(), Some("Pollo crudo"));
        assert_eq!(pva.changes[0].actual_food.as_deref(), Some("Brócoli"));
        let day = get_day(&c, MON, None).unwrap();
        assert_eq!(day.notes.len(), 1);
        assert_eq!(day.report.entries[0].id, id);
    }

    #[test]
    fn completar_y_deshacer_desde_el_planificador() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 2.0, vec![ing(POLLO, 300.0, None)]);
        let e = plan(&mut c, MON, 0, m, Some(1.0));
        complete_entry(&mut c, e).unwrap();
        let f = load_intake(&c, MON, MON).unwrap();
        assert_eq!(f.len(), 1);
        assert!(!f[0].legacy);
        // 1 de 2 raciones de 300 g: 150 g × 1,2 kcal/g.
        assert!((kcal(&f[0]) - 180.0).abs() < 1e-9);
        assert!(f[0].items.iter().all(|i| i.change == ItemChange::AsPlanned));
        undo_completion(&c, e, None).unwrap();
        assert!(load_intake(&c, MON, MON).unwrap().is_empty());
        let voids: i64 = c
            .query_row("SELECT COUNT(*) FROM intake_void", [], |r| r.get(0))
            .unwrap();
        assert_eq!(voids, 1);
        // Puede volver a registrarse.
        complete_entry(&mut c, e).unwrap();
        assert_eq!(load_intake(&c, MON, MON).unwrap().len(), 1);
    }

    #[test]
    fn registros_de_la_fase_7_se_leen_de_la_version() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 1.0, vec![ing(POLLO, 100.0, None)]);
        let e = plan(&mut c, MON, 0, m, Some(2.0));
        c.execute(
            "INSERT INTO meal_log (date, slot_position, slot_name, time_hhmm, meal_id, meal_version_id, servings, plan_entry_id, logged_at)
             SELECT date, slot_position, slot_name, time_hhmm, meal_id, meal_version_id, servings, id, '2026-12-01T00:00:00Z' FROM plan_entry WHERE id = ?1",
            [e],
        )
        .unwrap();
        let f = load_intake(&c, MON, MON).unwrap();
        assert_eq!(f.len(), 1);
        assert!(f[0].legacy && f[0].id < 0);
        assert!((kcal(&f[0]) - 240.0).abs() < 1e-9);
    }

    #[test]
    fn corregir_anula_y_referencia() {
        let mut c = setup();
        let id = log_intake(
            &mut c,
            food_input(MON, POLLO, 150.0, ValueKind::Consumed, None),
        )
        .unwrap();
        let new_id = correct_intake(
            &mut c,
            id,
            food_input(MON, POLLO, 100.0, ValueKind::Estimated, None),
        )
        .unwrap();
        let f = load_intake(&c, MON, MON).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, new_id);
        assert_eq!(f[0].value_kind, ValueKind::Estimated);
        assert!((kcal(&f[0]) - 120.0).abs() < 1e-9);
        let rep: Option<i64> = c
            .query_row(
                "SELECT replaces_id FROM intake_entry WHERE id = ?1",
                [new_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rep, Some(id));
        let total: i64 = c
            .query_row("SELECT COUNT(*) FROM intake_entry", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 2);
        assert!(correct_intake(
            &mut c,
            id,
            food_input(MON, POLLO, 50.0, ValueKind::Consumed, None)
        )
        .is_err());
        let mut other = food_input(MON, POLLO, 50.0, ValueKind::Consumed, None);
        other.source = IntakeSource::Built;
        assert!(
            correct_intake(&mut c, new_id, other).is_err(),
            "no se cambia el origen"
        );
        // Los totales quedan sellados: no se añaden códigos a un registro anterior.
        assert!(c
            .execute(
                "INSERT INTO intake_nutrient (entry_id, code, unit, value, status, items_with_data, items) VALUES (?1, 'zzz', 'g', 1, 'complete', 1, 1)",
                [id]
            )
            .is_err());
        void_intake(&mut c, new_id, Some("duplicado".into())).unwrap();
        assert!(load_intake(&c, MON, MON).unwrap().is_empty());
    }

    #[test]
    fn dia_separa_tipos_y_omitidas() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 1.0, vec![ing(POLLO, 100.0, None)]);
        let cena = plan(&mut c, MON, 2, m, None);
        update_entry(
            &c,
            cena,
            UpdateEntryInput {
                servings: None,
                time_hhmm: None,
                skipped: Some(true),
            },
        )
        .unwrap();
        let comida = plan(&mut c, MON, 1, m, None);
        log_intake(
            &mut c,
            food_input(MON, POLLO, 100.0, ValueKind::Consumed, Some(0)),
        )
        .unwrap();
        log_intake(
            &mut c,
            food_input(MON, ARROZ, 50.0, ValueKind::Estimated, Some(1)),
        )
        .unwrap();
        let d = get_day(&c, MON, Some("12:00".into())).unwrap().report;
        let e = &d.rows[0];
        assert!((e.consumed.value.unwrap() - 120.0).abs() < 1e-9);
        assert!((e.estimated.value.unwrap() - 180.0).abs() < 1e-9);
        // La comida planificada sin registrar no cuenta como consumida.
        assert!((e.pending.value.unwrap() - 120.0).abs() < 1e-9);
        assert!(d.complete, "desayuno y comida registrados, cena omitida");
        assert!(d.plan.iter().any(|p| p.entry_id == comida));
    }

    #[test]
    fn construida_y_guardada_como_comida() {
        let mut c = setup();
        let mut input = food_input(MON, POLLO, 100.0, ValueKind::Consumed, None);
        input.source = IntakeSource::Built;
        input.items = Some(vec![item(POLLO, 100.0, None), item(BROCOLI, 100.0, None)]);
        input.save_as_meal = Some("Pollo y brócoli".into());
        log_intake(&mut c, input).unwrap();
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM meal WHERE name = 'Pollo y brócoli'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        assert_eq!(load_intake(&c, MON, MON).unwrap()[0].label, "Comida libre");
        // Un alimento suelto lleva un solo alimento.
        let mut bad = food_input(MON, POLLO, 100.0, ValueKind::Consumed, None);
        bad.items = Some(vec![item(POLLO, 1.0, None), item(ARROZ, 1.0, None)]);
        assert!(log_intake(&mut c, bad).is_err());
    }

    #[test]
    fn guardar_como_comida_es_atomico() {
        let mut c = setup();
        // Fuerza un fallo al escribir el registro, después de validar.
        c.execute_batch(
            "CREATE TEMP TRIGGER falla BEFORE INSERT ON intake_entry BEGIN SELECT RAISE(ABORT, 'fallo'); END;",
        )
        .unwrap();
        let mut input = food_input(MON, POLLO, 100.0, ValueKind::Consumed, None);
        input.source = IntakeSource::Built;
        input.items = Some(vec![item(POLLO, 100.0, None), item(BROCOLI, 100.0, None)]);
        input.save_as_meal = Some("Pollo y brócoli".into());
        assert!(log_intake(&mut c, input).is_err());
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM meal", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "la comida no se guarda si falla el registro");
    }

    #[test]
    fn integral_se_copia_al_registrar() {
        let mut c = setup();
        set_whole_grain(&c, ARROZ, true).unwrap();
        let mut input = food_input(MON, ARROZ, 80.0, ValueKind::Consumed, None);
        input.items.as_mut().unwrap()[0].ingredient.role = Some(CulinaryRole::Carbohydrate);
        input.items.as_mut().unwrap()[0]
            .ingredient
            .quantity
            .weighed_state = Some(PreparationState::Raw);
        log_intake(&mut c, input).unwrap();
        set_whole_grain(&c, ARROZ, false).unwrap();
        let d = get_day(&c, MON, None).unwrap().report;
        let wg = d
            .groups
            .groups
            .iter()
            .find(|g| g.group == crate::domain::tracking::day::FoodGroup::WholeGrains)
            .unwrap();
        assert_eq!(wg.grams, 80.0);
        assert!(list_whole_grain(&c)
            .unwrap()
            .iter()
            .all(|f| f.food_id != ARROZ));
    }

    #[test]
    fn analitica_y_medidas() {
        let mut c = setup();
        log_intake(
            &mut c,
            food_input("2026-12-08", POLLO, 100.0, ValueKind::Consumed, None),
        )
        .unwrap();
        log_intake(
            &mut c,
            food_input("2026-12-10", POLLO, 200.0, ValueKind::Consumed, None),
        )
        .unwrap();
        let a = get_analytics(&c, Period::Days7, "2026-12-10").unwrap();
        assert_eq!(a.days.len(), 7);
        assert_eq!(a.days_logged, 2);
        assert_eq!(a.variety[0].distinct_foods, 1);
        let all = get_analytics(&c, Period::All, "2026-12-10").unwrap();
        assert_eq!(all.from, "2026-12-08");

        let w = |d: &str, v: f64| MeasurementInput {
            date: d.into(),
            kind: MeasurementKind::Weight,
            label: None,
            value: v,
            note: None,
        };
        let id = add_measurement(&c, w("2026-12-09", 80.0)).unwrap();
        add_measurement(&c, w("2026-12-10", 80.4)).unwrap();
        assert!(add_measurement(&c, w("2026-12-10", 900.0)).is_err());
        void_measurement(&c, id).unwrap();
        assert!(c
            .execute("DELETE FROM body_measurement WHERE id = ?1", [id])
            .is_err());
        let b = list_measurements(&c, Period::Days30, "2026-12-10").unwrap();
        assert_eq!(b.measurements.len(), 2);
        assert_eq!(b.series[0].points.len(), 1);
        assert!(!b.notice.is_empty());
    }

    #[test]
    fn corregir_un_registro_del_plan_mantiene_las_diferencias() {
        let mut c = setup();
        let m = meal(
            &mut c,
            "Pollo con arroz",
            1.0,
            vec![ing(POLLO, 150.0, None), ing(ARROZ, 80.0, None)],
        );
        let e = plan(&mut c, MON, 1, m, None);
        complete_entry(&mut c, e).unwrap();
        let id = load_intake(&c, MON, MON).unwrap()[0].id;
        let d = get_intake_draft(&c, id).unwrap();
        assert_eq!(d.source, IntakeSource::Plan);
        assert_eq!(d.items[1].planned_position, Some(1));
        let mut items = d.items.clone();
        items[1].ingredient.quantity.amount = 40.0;
        items.remove(0);
        let new_id = correct_intake(
            &mut c,
            id,
            LogInput {
                source: IntakeSource::Plan,
                value_kind: ValueKind::Consumed,
                date: None,
                time_hhmm: None,
                slot_position: None,
                plan_entry_id: Some(e),
                meal_id: None,
                servings: None,
                meal_version_id: None,
                label: None,
                items: Some(items),
                note: None,
                save_as_meal: None,
            },
        )
        .unwrap();
        let f = load_intake(&c, MON, MON).unwrap();
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, new_id);
        assert_eq!(f[0].items[0].change, ItemChange::Quantity);
        assert_eq!(f[0].items[1].change, ItemChange::Removed);
        // La entrada sigue completada con un meal_log nuevo; el anterior queda anulado.
        let p = get_plan(&c, MON, MON).unwrap();
        assert_eq!(p.days[0].entries[0].status, EntryStatus::Completed);
        let voided: i64 = c
            .query_row("SELECT COUNT(*) FROM meal_log_void", [], |r| r.get(0))
            .unwrap();
        assert_eq!(voided, 1);
    }
}
