//! Lista de la compra, despensa y precios (Fase 8). Las listas son instantáneas del plan: generarlas,
//! actualizarlas o editarlas nunca escribe en `plan_entry`. Movimientos de despensa y precios son
//! histórico (solo INSERT, triggers en 0007).
use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::calc_repo;
use super::preferences_repo::today;
use super::repo::now;
use crate::domain::composition::{enum_parse, Basis, PreparationState};
use crate::domain::engine::meal::MealResult;
use crate::domain::planner::dates;
use crate::domain::recipes::catalog;
use crate::domain::shopping::cost::{
    compare_metrics, cost_of, CostSum, MealCostComparison, Price, PricePer, PriceSource,
};
use crate::domain::shopping::export::{ExportLine, ExportList};
use crate::domain::shopping::{
    aggregate, purchase_use, remaining, to_display, DisplayUnit, FoodInfo, Measure, PantryStock,
    PurchaseUse, Remaining, ShoppingGroup, ShoppingLine, UseOrigin,
};
use crate::error::{AppError, AppResult};

/// Días máximos del alcance «plan entero» (12 semanas, como las repeticiones de la Fase 7).
pub const MAX_PLAN_DAYS: i64 = 84;
pub const MAX_ENTRY_IDS: usize = 500;
pub const MAX_ITEMS_PER_LIST: i64 = 1000;

// ── Alcance y entradas ──────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum PlanScope {
    Day {
        date: String,
    },
    /// Semana lunes–domingo que contiene `date`.
    Week {
        date: String,
    },
    Entries {
        ids: Vec<i64>,
    },
    /// Desde `from` (hoy si falta) durante 12 semanas.
    Plan {
        from: Option<String>,
    },
}

impl PlanScope {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Day { .. } => "day",
            Self::Week { .. } => "week",
            Self::Entries { .. } => "entries",
            Self::Plan { .. } => "plan",
        }
    }
}

/// Una entrada del plan con lo necesario para la compra.
#[derive(Debug, Clone)]
pub struct PlannedEntry {
    pub id: i64,
    pub date: String,
    pub slot_name: String,
    pub meal_id: i64,
    pub meal_name: String,
    pub version_id: i64,
    pub servings: f64,
    pub result: MealResult,
}

impl PlannedEntry {
    pub fn origin(&self) -> UseOrigin {
        UseOrigin {
            entry_id: self.id,
            date: self.date.clone(),
            slot_name: self.slot_name.clone(),
            meal_name: self.meal_name.clone(),
            factor: if self.result.servings > 0.0 {
                self.servings / self.result.servings
            } else {
                1.0
            },
        }
    }
}

/// Rango de fechas de un alcance (incluidas). `None` para entradas sueltas.
pub fn scope_range(conn: &Connection, s: &PlanScope) -> AppResult<Option<(String, String)>> {
    Ok(match s {
        PlanScope::Day { date } => {
            dates::parse("date", date)?;
            Some((date.clone(), date.clone()))
        }
        PlanScope::Week { date } => {
            let mon = dates::week_start(dates::parse("date", date)?);
            Some((dates::format(mon), dates::format(mon + 6)))
        }
        PlanScope::Plan { from } => {
            let from = match from {
                Some(f) => f.clone(),
                None => today(conn)?,
            };
            let d = dates::parse("from", &from)?;
            Some((from, dates::format(d + MAX_PLAN_DAYS - 1)))
        }
        PlanScope::Entries { .. } => None,
    })
}

const ENTRY_COLS: &str = "SELECT e.id, e.date, e.slot_name, e.meal_id, m.name, e.meal_version_id,
        e.servings, v.engine_result_json
     FROM plan_entry e JOIN meal m ON m.id = e.meal_id JOIN meal_version v ON v.id = e.meal_version_id
     WHERE e.status = 'planned'
       AND NOT EXISTS (SELECT 1 FROM meal_log l WHERE l.plan_entry_id = e.id
                       AND l.id NOT IN (SELECT log_id FROM meal_log_void))";

type EntryRow = (i64, String, String, i64, String, i64, f64, String);

fn map_entry(r: &rusqlite::Row) -> rusqlite::Result<EntryRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
        r.get(6)?,
        r.get(7)?,
    ))
}

/// Entradas planificadas (no omitidas ni completadas) del alcance, en orden de fecha y franja.
pub fn select_entries(conn: &Connection, s: &PlanScope) -> AppResult<Vec<PlannedEntry>> {
    let rows: Vec<EntryRow> = match (s, scope_range(conn, s)?) {
        (PlanScope::Entries { ids }, _) => {
            if ids.is_empty() || ids.len() > MAX_ENTRY_IDS {
                return Err(AppError::validation(
                    "ids",
                    format!("Elige entre 1 y {MAX_ENTRY_IDS} comidas del plan."),
                ));
            }
            let mut st = conn.prepare_cached(&format!("{ENTRY_COLS} AND e.id = ?1"))?;
            let mut out = Vec::new();
            for id in ids {
                if let Some(r) = st.query_row([id], map_entry).optional()? {
                    if !out.iter().any(|e: &EntryRow| e.0 == r.0) {
                        out.push(r);
                    }
                }
            }
            out.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
            out
        }
        (_, Some((from, to))) => conn
            .prepare(&format!(
                "{ENTRY_COLS} AND e.date BETWEEN ?1 AND ?2 ORDER BY e.date, e.slot_position, e.sort_order, e.id"
            ))?
            .query_map(params![from, to], map_entry)?
            .collect::<Result<_, _>>()?,
        (_, None) => vec![],
    };
    rows.into_iter()
        .map(|r| {
            Ok(PlannedEntry {
                id: r.0,
                date: r.1,
                slot_name: r.2,
                meal_id: r.3,
                meal_name: r.4,
                version_id: r.5,
                servings: r.6,
                result: serde_json::from_str(&r.7)?,
            })
        })
        .collect()
}

// ── Información de alimentos ────────────────────────────────────────────────

const UNCATEGORIZED: &str = "uncategorized";

pub fn load_food_info(conn: &Connection, id: &str) -> AppResult<FoodInfo> {
    let row = conn
        .prepare_cached(
            "SELECT f.id, COALESCE(f.display_name_es, f.name_es), f.concept_id, c.name_es, f.category, c.category, g.name,
                    f.preparation_state, f.basis, f.edible_portion_pct, p.group_code, p.preferred_unit,
                    a.prep_minutes
             FROM food f
             LEFT JOIN food c ON c.id = f.concept_id
             LEFT JOIN food_group g ON g.id = f.food_group_id
             LEFT JOIN shopping_food_pref p ON p.food_id = f.id
             LEFT JOIN food_user_attribute a ON a.food_id = f.id
             WHERE f.id = ?1",
        )?
        .query_row([id], |r| {
            let cat = |v: Option<String>| v.filter(|c| c != UNCATEGORIZED);
            let state: String = r.get(7)?;
            let basis: String = r.get(8)?;
            let group: Option<String> = r.get(10)?;
            let unit: Option<String> = r.get(11)?;
            let minutes: Option<i64> = r.get(12)?;
            Ok(FoodInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                concept_id: r.get(2)?,
                concept_name: r.get(3)?,
                category: cat(r.get(4)?),
                concept_category: cat(r.get(5)?),
                source_group: r.get(6)?,
                preparation_state: enum_parse(&state).unwrap_or(PreparationState::Unspecified),
                basis: if basis == "per_100ml" {
                    Basis::Per100ml
                } else {
                    Basis::Per100g
                },
                edible_portion_pct: r.get(9)?,
                yields: vec![],
                group_override: group.as_deref().and_then(ShoppingGroup::parse),
                preferred_unit: unit.as_deref().and_then(DisplayUnit::parse),
                prep_minutes: minutes.and_then(|m| u32::try_from(m).ok()),
            })
        })
        .optional()?
        .ok_or_else(|| AppError::validation("foodId", "Alimento no encontrado."))?;
    let yields = calc_repo::load_calc_food(conn, id)
        .map(|f| f.yields)
        .unwrap_or_default();
    Ok(FoodInfo { yields, ..row })
}

#[derive(Default)]
pub struct InfoCache(pub BTreeMap<String, FoodInfo>);

impl InfoCache {
    pub fn get(&mut self, conn: &Connection, id: &str) -> AppResult<&FoodInfo> {
        if !self.0.contains_key(id) {
            let f = load_food_info(conn, id)?;
            self.0.insert(id.to_string(), f);
        }
        Ok(&self.0[id])
    }
}

/// Usos de compra de un conjunto de entradas.
pub fn entry_uses(
    conn: &Connection,
    entries: &[PlannedEntry],
    cache: &mut InfoCache,
) -> AppResult<Vec<(String, PurchaseUse)>> {
    let mut out = Vec::new();
    for e in entries {
        let origin = e.origin();
        for ing in &e.result.ingredients {
            let info = cache.get(conn, &ing.food.id)?;
            out.push((info.id.clone(), purchase_use(info, ing, origin.clone())));
        }
    }
    Ok(out)
}

pub fn compute_lines(
    conn: &Connection,
    entries: &[PlannedEntry],
) -> AppResult<(Vec<ShoppingLine>, InfoCache)> {
    let mut cache = InfoCache::default();
    let uses = entry_uses(conn, entries, &mut cache)?;
    let lines = aggregate(uses.into_iter().map(|(id, u)| (&cache.0[&id], u)).collect());
    Ok((lines, cache))
}

// ── Precios ─────────────────────────────────────────────────────────────────

pub fn currency(conn: &Connection) -> AppResult<String> {
    Ok(conn.query_row(
        "SELECT currency FROM shopping_settings WHERE id = 1",
        [],
        |r| r.get(0),
    )?)
}

pub fn set_currency(conn: &Connection, c: &str) -> AppResult<String> {
    let c = c.trim();
    if c.is_empty() || c.chars().count() > 8 {
        return Err(AppError::validation(
            "currency",
            "La moneda debe tener entre 1 y 8 caracteres.",
        ));
    }
    conn.execute(
        "UPDATE shopping_settings SET currency = ?1 WHERE id = 1",
        [c],
    )?;
    Ok(c.to_string())
}

/// Precio vigente: último del historial; si no hay, el precio/kg de Preferencias (Fase 5).
pub fn current_price(conn: &Connection, food_id: &str) -> AppResult<Option<Price>> {
    let last = conn
        .prepare_cached(
            "SELECT price, per, currency, source_note, recorded_on FROM food_price
             WHERE food_id = ?1 ORDER BY id DESC LIMIT 1",
        )?
        .query_row([food_id], |r| {
            let per: String = r.get(1)?;
            Ok(Price {
                value: r.get(0)?,
                per: if per == "l" {
                    PricePer::L
                } else {
                    PricePer::Kg
                },
                currency: r.get(2)?,
                source: PriceSource::PriceHistory,
                source_note: r.get(3)?,
                recorded_on: r.get(4)?,
            })
        })
        .optional()?;
    if last.is_some() {
        return Ok(last);
    }
    let pref: Option<(f64, String)> = conn
        .prepare_cached(
            "SELECT price_per_kg, substr(updated_at, 1, 10) FROM food_user_attribute
             WHERE food_id = ?1 AND price_per_kg IS NOT NULL",
        )?
        .query_row([food_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(match pref {
        Some((v, d)) => Some(Price {
            value: v,
            per: PricePer::Kg,
            currency: currency(conn)?,
            source: PriceSource::Preferences,
            source_note: None,
            recorded_on: Some(d),
        }),
        None => None,
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceInput {
    pub food_id: String,
    pub price: f64,
    pub per: PricePer,
    pub currency: Option<String>,
    pub source_note: Option<String>,
    pub recorded_on: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceRow {
    pub id: i64,
    pub food_id: String,
    pub price: f64,
    pub per: PricePer,
    pub currency: String,
    pub source_note: Option<String>,
    pub recorded_on: String,
}

fn food_exists(conn: &Connection, id: &str) -> AppResult<()> {
    let ok: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM food WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(AppError::validation("foodId", "Alimento no encontrado."))
    }
}

fn clean(s: Option<String>, max: usize) -> Option<String> {
    s.map(|n| n.trim().chars().take(max).collect::<String>())
        .filter(|n| !n.is_empty())
}

pub fn add_price(conn: &Connection, p: PriceInput) -> AppResult<i64> {
    food_exists(conn, &p.food_id)?;
    if !p.price.is_finite() || p.price <= 0.0 || p.price > 100_000.0 {
        return Err(AppError::validation(
            "price",
            "El precio debe ser mayor que 0 y como máximo 100 000.",
        ));
    }
    let date = match p.recorded_on {
        Some(d) => {
            dates::parse("recordedOn", &d)?;
            d
        }
        None => today(conn)?,
    };
    let cur = match clean(p.currency, 8) {
        Some(c) => c,
        None => currency(conn)?,
    };
    conn.execute(
        "INSERT INTO food_price (food_id, price, per, currency, source_note, recorded_on, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            p.food_id,
            p.price,
            if p.per == PricePer::L { "l" } else { "kg" },
            cur,
            clean(p.source_note, 120),
            date,
            now(conn)?
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn list_prices(conn: &Connection, food_id: Option<&str>) -> AppResult<Vec<PriceRow>> {
    let mut st = conn.prepare(
        "SELECT id, food_id, price, per, currency, source_note, recorded_on FROM food_price
         WHERE ?1 IS NULL OR food_id = ?1 ORDER BY id DESC LIMIT 500",
    )?;
    let rows = st
        .query_map([food_id], |r| {
            let per: String = r.get(3)?;
            Ok(PriceRow {
                id: r.get(0)?,
                food_id: r.get(1)?,
                price: r.get(2)?,
                per: if per == "l" {
                    PricePer::L
                } else {
                    PricePer::Kg
                },
                currency: r.get(4)?,
                source_note: r.get(5)?,
                recorded_on: r.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

#[derive(Default)]
struct PriceCache(HashMap<String, Option<Price>>);

impl PriceCache {
    fn get(&mut self, conn: &Connection, id: &str) -> AppResult<Option<&Price>> {
        if !self.0.contains_key(id) {
            let p = current_price(conn, id)?;
            self.0.insert(id.to_string(), p);
        }
        Ok(self.0[id].as_ref())
    }
}

// ── Preferencias por alimento ───────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodShoppingPref {
    pub food_id: String,
    pub group: Option<ShoppingGroup>,
    pub preferred_unit: Option<DisplayUnit>,
}

pub fn set_food_pref(conn: &Connection, p: FoodShoppingPref) -> AppResult<()> {
    food_exists(conn, &p.food_id)?;
    if p.group.is_none() && p.preferred_unit.is_none() {
        conn.execute(
            "DELETE FROM shopping_food_pref WHERE food_id = ?1",
            [&p.food_id],
        )?;
        return Ok(());
    }
    conn.execute(
        "INSERT INTO shopping_food_pref (food_id, group_code, preferred_unit, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (food_id) DO UPDATE SET group_code = excluded.group_code,
           preferred_unit = excluded.preferred_unit, updated_at = excluded.updated_at",
        params![
            p.food_id,
            p.group.map(|g| g.code()),
            p.preferred_unit.map(|u| u.code()),
            now(conn)?
        ],
    )?;
    // Las líneas abiertas toman el grupo nuevo.
    if let Some(g) = p.group {
        conn.execute(
            "UPDATE shopping_list_item SET group_code = ?2 WHERE food_id = ?1",
            params![p.food_id, g.code()],
        )?;
    }
    Ok(())
}

// ── Despensa ────────────────────────────────────────────────────────────────

/// Stock del alimento: el propio registro o, si no está, su concepto del catálogo.
pub fn pantry_stock(conn: &Connection, food_id: &str) -> AppResult<(PantryStock, Option<String>)> {
    let row: Option<(String, Option<f64>)> = conn
        .prepare_cached(
            "SELECT p.food_id, p.quantity_g FROM pantry_item p
             WHERE p.food_id = ?1
                OR p.food_id = (SELECT concept_id FROM food WHERE id = ?1)
             ORDER BY p.food_id = ?1 DESC LIMIT 1",
        )?
        .query_row([food_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(match row {
        None => (PantryStock::None, None),
        Some((id, None)) => (PantryStock::Unknown, Some(id)),
        Some((id, Some(q))) => (PantryStock::Quantity(q), Some(id)),
    })
}

/// Cambia el stock en `delta_g` y lo anota en el historial. Nunca baja de 0; sin fila, crea una.
pub fn move_pantry(
    conn: &Connection,
    food_id: &str,
    delta_g: f64,
    kind: &str,
    list_item_id: Option<i64>,
) -> AppResult<()> {
    if delta_g == 0.0 || !delta_g.is_finite() {
        return Ok(());
    }
    let at = now(conn)?;
    let (stock, row_id) = pantry_stock(conn, food_id)?;
    let target = row_id.unwrap_or_else(|| food_id.to_string());
    let (old, new) = match stock {
        PantryStock::Quantity(q) => (q, (q + delta_g).max(0.0)),
        _ => (0.0, delta_g.max(0.0)),
    };
    let applied = new - old;
    if new > 0.0 {
        conn.execute(
            "INSERT INTO pantry_item (food_id, quantity_g, note, added_at) VALUES (?1, ?2, NULL, ?3)
             ON CONFLICT (food_id) DO UPDATE SET quantity_g = excluded.quantity_g",
            params![target, new, at],
        )?;
    } else {
        conn.execute(
            "UPDATE pantry_item SET quantity_g = NULL WHERE food_id = ?1",
            [&target],
        )?;
    }
    if applied != 0.0 {
        conn.execute(
            "INSERT INTO pantry_movement (food_id, delta_g, kind, list_item_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![target, applied, kind, list_item_id, at],
        )?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PantryMovementView {
    pub id: i64,
    pub food_id: String,
    pub food_name: String,
    pub delta_g: f64,
    pub kind: String,
    pub created_at: String,
}

pub fn list_movements(conn: &Connection, limit: u32) -> AppResult<Vec<PantryMovementView>> {
    let rows = conn
        .prepare(
            "SELECT m.id, m.food_id, COALESCE(f.display_name_es, f.name_es), m.delta_g, m.kind, m.created_at
             FROM pantry_movement m JOIN food f ON f.id = m.food_id ORDER BY m.id DESC LIMIT ?1",
        )?
        .query_map([limit.min(1000)], |r| {
            Ok(PantryMovementView {
                id: r.get(0)?,
                food_id: r.get(1)?,
                food_name: r.get(2)?,
                delta_g: r.get(3)?,
                kind: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

// ── Listas ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerateInput {
    pub scope: PlanScope,
    pub name: Option<String>,
}

fn default_name(scope: &PlanScope, range: &Option<(String, String)>) -> String {
    match (scope, range) {
        (PlanScope::Day { .. }, Some((a, _))) => format!("Compra del {a}"),
        (PlanScope::Week { .. }, Some((a, b))) => format!("Compra semana {a} → {b}"),
        (PlanScope::Plan { .. }, Some((a, b))) => format!("Compra del plan {a} → {b}"),
        _ => "Compra de comidas elegidas".into(),
    }
}

fn insert_plan_lines(
    conn: &Connection,
    list_id: i64,
    lines: &[ShoppingLine],
    at: &str,
    first_sort: i64,
) -> AppResult<()> {
    let mut st = conn.prepare_cached(
        "INSERT INTO shopping_list_item (list_id, food_id, label, group_code, measure, required_qty,
           uses, uses_json, warnings_json, origin, sort_order, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'plan', ?10, ?11)",
    )?;
    for (i, l) in lines.iter().enumerate() {
        st.execute(params![
            list_id,
            l.food_id,
            l.label.chars().take(120).collect::<String>(),
            l.group.code(),
            l.measure.code(),
            l.qty,
            l.uses.len() as i64,
            serde_json::to_string(&l.uses)?,
            serde_json::to_string(&l.warnings)?,
            first_sort + i as i64,
            at
        ])?;
    }
    Ok(())
}

fn insert_sources(conn: &Connection, list_id: i64, entries: &[PlannedEntry]) -> AppResult<()> {
    conn.execute(
        "DELETE FROM shopping_list_source WHERE list_id = ?1",
        [list_id],
    )?;
    let mut st = conn.prepare_cached(
        "INSERT INTO shopping_list_source (list_id, plan_entry_id, meal_version_id, servings)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for e in entries {
        st.execute(params![list_id, e.id, e.version_id, e.servings])?;
    }
    Ok(())
}

pub fn generate_list(conn: &mut Connection, input: GenerateInput) -> AppResult<i64> {
    let range = scope_range(conn, &input.scope)?;
    let entries = select_entries(conn, &input.scope)?;
    if entries.is_empty() {
        return Err(AppError::validation(
            "scope",
            "No hay comidas planificadas pendientes en ese alcance: nada que comprar.",
        ));
    }
    let (lines, _) = compute_lines(conn, &entries)?;
    let name = clean(input.name, 80).unwrap_or_else(|| default_name(&input.scope, &range));
    let at = now(conn)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO shopping_list (name, scope, date_from, date_to, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![
            name,
            input.scope.code(),
            range.as_ref().map(|r| &r.0),
            range.as_ref().map(|r| &r.1),
            at
        ],
    )?;
    let id = tx.last_insert_rowid();
    insert_sources(&tx, id, &entries)?;
    insert_plan_lines(&tx, id, &lines, &at, 0)?;
    tx.commit()?;
    Ok(id)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListSummary {
    pub id: i64,
    pub name: String,
    pub scope: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    pub items: i64,
    pub pending: i64,
    pub created_at: String,
}

pub fn list_lists(conn: &Connection) -> AppResult<Vec<ListSummary>> {
    let rows = conn
        .prepare(
            "SELECT l.id, l.name, l.scope, l.date_from, l.date_to, l.favorite, l.archived,
                    (SELECT COUNT(*) FROM shopping_list_item i WHERE i.list_id = l.id AND i.removed = 0),
                    (SELECT COUNT(*) FROM shopping_list_item i WHERE i.list_id = l.id AND i.removed = 0
                       AND i.checked = 0 AND i.status = 'need'),
                    l.created_at
             FROM shopping_list l ORDER BY l.archived, l.favorite DESC, l.id DESC LIMIT 200",
        )?
        .query_map([], |r| {
            Ok(ListSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                scope: r.get(2)?,
                date_from: r.get(3)?,
                date_to: r.get(4)?,
                favorite: r.get(5)?,
                archived: r.get(6)?,
                items: r.get(7)?,
                pending: r.get(8)?,
                created_at: r.get(9)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    Need,
    Available,
    Purchased,
    Used,
}

impl ItemStatus {
    fn code(self) -> &'static str {
        match self {
            Self::Need => "need",
            Self::Available => "available",
            Self::Purchased => "purchased",
            Self::Used => "used",
        }
    }
    fn parse(s: &str) -> Self {
        match s {
            "available" => Self::Available,
            "purchased" => Self::Purchased,
            "used" => Self::Used,
            _ => Self::Need,
        }
    }
    pub fn label_es(self) -> &'static str {
        match self {
            Self::Need => "por comprar",
            Self::Available => "disponible",
            Self::Purchased => "comprada",
            Self::Used => "usada",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceView {
    pub value: f64,
    pub per: PricePer,
    pub currency: String,
    pub source: PriceSource,
    pub source_note: Option<String>,
    pub recorded_on: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub id: i64,
    pub food_id: Option<String>,
    pub label: String,
    /// Nombre corto para la lista sencilla: el de la receta o el del concepto del catálogo.
    pub short_name: Option<String>,
    pub emoji: Option<String>,
    pub group: ShoppingGroup,
    pub measure: Measure,
    pub required_qty: Option<f64>,
    pub manual_qty: Option<f64>,
    pub free_unit: Option<String>,
    pub uses: u32,
    pub use_details: Vec<PurchaseUse>,
    pub warnings: Vec<String>,
    pub status: ItemStatus,
    pub purchased_qty: Option<f64>,
    pub checked: bool,
    pub removed: bool,
    pub origin: String,
    pub notes: Option<String>,
    pub pantry: PantryStock,
    pub remaining: Remaining,
    pub preferred_unit: Option<DisplayUnit>,
    /// Cantidad por comprar en la unidad de presentación.
    pub display_qty: Option<f64>,
    pub display_unit: String,
    pub price: Option<PriceView>,
    /// Coste estimado de lo que queda por comprar.
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListView {
    pub id: i64,
    pub name: String,
    pub scope: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub favorite: bool,
    pub archived: bool,
    pub source_list_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
    pub source_entries: i64,
    pub currency: String,
    pub items: Vec<ItemView>,
    /// Coste estimado de lo pendiente (solo líneas visibles).
    pub cost: CostSum,
}

pub fn get_list(conn: &Connection, id: i64) -> AppResult<ListView> {
    let mut v = conn
        .query_row(
            "SELECT id, name, scope, date_from, date_to, favorite, archived, source_list_id, created_at,
                    updated_at, (SELECT COUNT(*) FROM shopping_list_source s WHERE s.list_id = l.id)
             FROM shopping_list l WHERE id = ?1",
            [id],
            |r| {
                Ok(ListView {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    scope: r.get(2)?,
                    date_from: r.get(3)?,
                    date_to: r.get(4)?,
                    favorite: r.get(5)?,
                    archived: r.get(6)?,
                    source_list_id: r.get(7)?,
                    created_at: r.get(8)?,
                    updated_at: r.get(9)?,
                    source_entries: r.get(10)?,
                    currency: String::new(),
                    items: vec![],
                    cost: CostSum::default(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("listId", "Lista no encontrada."))?;
    v.currency = currency(conn)?;
    type Row = (
        i64,
        Option<String>,
        String,
        String,
        String,
        Option<f64>,
        i64,
        String,
        String,
        Option<f64>,
        Option<String>,
        String,
        Option<f64>,
        bool,
        bool,
        String,
        Option<String>,
    );
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT i.id, i.food_id, i.label, i.group_code, i.measure, i.required_qty, i.uses, i.uses_json,
                    i.warnings_json, i.manual_qty, i.free_unit, i.status, i.purchased_qty, i.checked,
                    i.removed, i.origin, i.notes
             FROM shopping_list_item i WHERE i.list_id = ?1 ORDER BY i.sort_order, i.id",
        )?
        .query_map([id], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
                r.get(9)?,
                r.get(10)?,
                r.get(11)?,
                r.get(12)?,
                r.get(13)?,
                r.get(14)?,
                r.get(15)?,
                r.get(16)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut prices = PriceCache::default();
    let mut units: HashMap<String, Option<DisplayUnit>> = HashMap::new();
    for row in rows {
        let measure = Measure::parse(&row.4).unwrap_or(Measure::Free);
        let status = ItemStatus::parse(&row.11);
        let (pantry, price, pref) = match &row.1 {
            Some(fid) => {
                let pref = match units.get(fid) {
                    Some(u) => *u,
                    None => {
                        let u: Option<String> = conn
                            .prepare_cached(
                                "SELECT preferred_unit FROM shopping_food_pref WHERE food_id = ?1",
                            )?
                            .query_row([fid], |r| r.get(0))
                            .optional()?
                            .flatten();
                        let u = u.as_deref().and_then(DisplayUnit::parse);
                        units.insert(fid.clone(), u);
                        u
                    }
                };
                (
                    pantry_stock(conn, fid)?.0,
                    prices.get(conn, fid)?.cloned(),
                    pref,
                )
            }
            None => (PantryStock::None, None, None),
        };
        let needed = row.9.or(row.5);
        let purchased = if status == ItemStatus::Purchased || status == ItemStatus::Used {
            row.12.or(needed)
        } else {
            None
        };
        let rem = if status == ItemStatus::Available {
            Remaining {
                needed,
                from_pantry: needed.unwrap_or(0.0),
                to_buy: needed.map(|_| 0.0),
                pantry_not_applied: false,
            }
        } else {
            remaining(needed, measure, pantry, purchased)
        };
        let (display_qty, display_unit) = match (rem.to_buy, measure) {
            (_, Measure::Free) => (rem.to_buy, row.10.clone().unwrap_or_default()),
            (Some(q), m) => {
                let (d, u) = to_display(q, m, pref);
                (Some(d), u.to_string())
            }
            (None, m) => (None, m.base_unit().to_string()),
        };
        let cost = rem.to_buy.and_then(|q| cost_of(measure, q, price.as_ref()));
        let (short_name, emoji) = match &row.1 {
            Some(fid) => short_name(conn, fid)?,
            None => (None, None),
        };
        let item = ItemView {
            id: row.0,
            food_id: row.1,
            label: row.2,
            short_name,
            emoji,
            group: ShoppingGroup::parse(&row.3).unwrap_or(ShoppingGroup::Other),
            measure,
            required_qty: row.5,
            manual_qty: row.9,
            free_unit: row.10,
            uses: u32::try_from(row.6).unwrap_or(0),
            use_details: serde_json::from_str(&row.7).unwrap_or_default(),
            warnings: serde_json::from_str(&row.8).unwrap_or_default(),
            status,
            purchased_qty: row.12,
            checked: row.13,
            removed: row.14,
            origin: row.15,
            notes: row.16,
            pantry,
            remaining: rem,
            preferred_unit: pref,
            display_qty,
            display_unit,
            price: price.map(|p| PriceView {
                value: p.value,
                per: p.per,
                currency: p.currency.clone(),
                source: p.source,
                source_note: p.source_note.clone(),
                recorded_on: p.recorded_on.clone(),
            }),
            cost,
        };
        if !item.removed && item.remaining.to_buy.is_some_and(|q| q > 0.0) {
            v.cost
                .add(item.cost, item.price.as_ref().map(|p| p.currency.as_str()));
        }
        v.items.push(item);
    }
    v.items.sort_by(|a, b| {
        (a.group, a.label.to_lowercase(), a.id).cmp(&(b.group, b.label.to_lowercase(), b.id))
    });
    Ok(v)
}

/// Nombre corto y emoji de un registro importado. El registro completo sigue en `label`.
fn short_name(conn: &Connection, food_id: &str) -> AppResult<(Option<String>, Option<String>)> {
    let Some((source, fdc, concept, emoji)) = conn
        .prepare_cached(
            "SELECT f.source_id, f.source_food_id, c.name_es, c.emoji
             FROM food f LEFT JOIN food c ON c.id = f.concept_id WHERE f.id = ?1",
        )?
        .query_row([food_id], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })
        .optional()?
    else {
        return Ok((None, None));
    };
    let in_recipes = catalog()?
        .ingredients
        .values()
        .filter(|d| Some(&d.source_id) == source.as_ref() && Some(&d.fdc_id) == fdc.as_ref())
        .min_by(|a, b| a.key.cmp(&b.key));
    let emoji = match (emoji, in_recipes.and_then(|d| d.concept_id.as_ref())) {
        (Some(e), _) => Some(e),
        (None, Some(c)) => conn
            .prepare_cached("SELECT emoji FROM food WHERE id = ?1")?
            .query_row([c], |r| r.get(0))
            .optional()?
            .flatten(),
        _ => None,
    };
    Ok((in_recipes.map(|d| d.name_es.clone()).or(concept), emoji))
}

fn list_exists(conn: &Connection, id: i64) -> AppResult<()> {
    let ok: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM shopping_list WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if ok {
        Ok(())
    } else {
        Err(AppError::validation("listId", "Lista no encontrada."))
    }
}

fn touch(conn: &Connection, list_id: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE shopping_list SET updated_at = ?2 WHERE id = ?1",
        params![list_id, now(conn)?],
    )?;
    Ok(())
}

fn item_list(conn: &Connection, item_id: i64) -> AppResult<i64> {
    conn.query_row(
        "SELECT list_id FROM shopping_list_item WHERE id = ?1",
        [item_id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| AppError::validation("itemId", "Producto no encontrado."))
}

fn valid_qty(field: &str, q: Option<f64>) -> AppResult<Option<f64>> {
    match q {
        Some(v) if !v.is_finite() || !(0.0..=1_000_000.0).contains(&v) => Err(
            AppError::validation(field, "La cantidad debe estar entre 0 y 1 000 000."),
        ),
        _ => Ok(q),
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualItemInput {
    pub food_id: Option<String>,
    pub label: Option<String>,
    /// En g (o ml si `measure` es `ml`), o en `free_unit` si es libre.
    pub qty: Option<f64>,
    pub measure: Option<Measure>,
    pub free_unit: Option<String>,
    pub group: Option<ShoppingGroup>,
}

pub fn add_manual_item(conn: &Connection, list_id: i64, m: ManualItemInput) -> AppResult<i64> {
    list_exists(conn, list_id)?;
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM shopping_list_item WHERE list_id = ?1",
        [list_id],
        |r| r.get(0),
    )?;
    if n >= MAX_ITEMS_PER_LIST {
        return Err(AppError::validation(
            "listId",
            "La lista tiene demasiados productos.",
        ));
    }
    let qty = valid_qty("qty", m.qty)?;
    let (label, group, measure) = match &m.food_id {
        Some(fid) => {
            let info = load_food_info(conn, fid)?;
            let measure = match m.measure {
                Some(
                    x @ (Measure::RawEdible | Measure::AsPurchased | Measure::Ml | Measure::Free),
                ) => x,
                _ if info.basis == Basis::Per100ml => Measure::Ml,
                _ => Measure::AsPurchased,
            };
            (
                clean(m.label, 120).unwrap_or(info.name.clone()),
                m.group
                    .unwrap_or_else(|| crate::domain::shopping::group_for(&info)),
                measure,
            )
        }
        None => (
            clean(m.label, 120)
                .ok_or_else(|| AppError::validation("label", "Escribe el nombre del producto."))?,
            m.group.unwrap_or(ShoppingGroup::Other),
            match m.measure {
                Some(x @ (Measure::AsPurchased | Measure::Ml)) => x,
                _ => Measure::Free,
            },
        ),
    };
    let free_unit = if measure == Measure::Free {
        clean(m.free_unit, 20)
    } else {
        None
    };
    conn.execute(
        "INSERT INTO shopping_list_item (list_id, food_id, label, group_code, measure, manual_qty,
           free_unit, origin, sort_order, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'manual', ?8, ?9)",
        params![
            list_id,
            m.food_id,
            label,
            group.code(),
            measure.code(),
            qty,
            free_unit,
            n,
            now(conn)?
        ],
    )?;
    let id = conn.last_insert_rowid();
    touch(conn, list_id)?;
    Ok(id)
}

/// Fija la cantidad (o `None` para volver a la calculada).
pub fn set_item_qty(conn: &Connection, item_id: i64, qty: Option<f64>) -> AppResult<()> {
    let list = item_list(conn, item_id)?;
    let qty = valid_qty("qty", qty)?;
    conn.execute(
        "UPDATE shopping_list_item SET manual_qty = ?2, updated_at = ?3 WHERE id = ?1",
        params![item_id, qty, now(conn)?],
    )?;
    touch(conn, list)
}

pub fn set_item_checked(conn: &Connection, item_id: i64, checked: bool) -> AppResult<()> {
    let list = item_list(conn, item_id)?;
    conn.execute(
        "UPDATE shopping_list_item SET checked = ?2, updated_at = ?3 WHERE id = ?1",
        params![item_id, checked, now(conn)?],
    )?;
    touch(conn, list)
}

pub fn set_item_removed(conn: &Connection, item_id: i64, removed: bool) -> AppResult<()> {
    let list = item_list(conn, item_id)?;
    conn.execute(
        "UPDATE shopping_list_item SET removed = ?2, updated_at = ?3 WHERE id = ?1",
        params![item_id, removed, now(conn)?],
    )?;
    touch(conn, list)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusInput {
    pub status: ItemStatus,
    /// Cantidad comprada o usada (g/ml). Por defecto, la pendiente.
    pub qty: Option<f64>,
    /// Comprada → sumar a la despensa; usada → restar de la despensa.
    #[serde(default)]
    pub update_pantry: bool,
}

pub fn set_item_status(conn: &mut Connection, item_id: i64, s: StatusInput) -> AppResult<()> {
    let list = item_list(conn, item_id)?;
    let qty = valid_qty("qty", s.qty)?;
    let view = get_list(conn, list)?;
    let item = view
        .items
        .iter()
        .find(|i| i.id == item_id)
        .ok_or_else(|| AppError::validation("itemId", "Producto no encontrado."))?;
    let tx = conn.transaction()?;
    let amount = match s.status {
        ItemStatus::Purchased => qty.or(item.remaining.to_buy),
        ItemStatus::Used => qty.or(item.remaining.needed),
        _ => None,
    };
    tx.execute(
        "UPDATE shopping_list_item SET status = ?2, purchased_qty = ?3,
           checked = CASE WHEN ?2 IN ('purchased', 'available', 'used') THEN 1 ELSE 0 END,
           updated_at = ?4 WHERE id = ?1",
        params![
            item_id,
            s.status.code(),
            if s.status == ItemStatus::Purchased {
                amount
            } else {
                item.purchased_qty
            },
            now(&tx)?
        ],
    )?;
    if s.update_pantry && item.measure.pantry_comparable() {
        if let (Some(fid), Some(a)) = (&item.food_id, amount.filter(|a| *a > 0.0)) {
            match s.status {
                ItemStatus::Purchased => move_pantry(&tx, fid, a, "purchase", Some(item_id))?,
                ItemStatus::Used => move_pantry(&tx, fid, -a, "use", Some(item_id))?,
                _ => {}
            }
        }
    }
    touch(&tx, list)?;
    tx.commit()?;
    Ok(())
}

pub fn rename_list(conn: &Connection, id: i64, name: &str) -> AppResult<()> {
    list_exists(conn, id)?;
    let name = clean(Some(name.to_string()), 80)
        .ok_or_else(|| AppError::validation("name", "Escribe un nombre."))?;
    conn.execute(
        "UPDATE shopping_list SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    touch(conn, id)
}

pub fn set_list_flags(
    conn: &Connection,
    id: i64,
    favorite: Option<bool>,
    archived: Option<bool>,
) -> AppResult<()> {
    list_exists(conn, id)?;
    if let Some(f) = favorite {
        conn.execute(
            "UPDATE shopping_list SET favorite = ?2 WHERE id = ?1",
            params![id, f],
        )?;
    }
    if let Some(a) = archived {
        conn.execute(
            "UPDATE shopping_list SET archived = ?2 WHERE id = ?1",
            params![id, a],
        )?;
    }
    touch(conn, id)
}

/// Lista nueva a partir de otra (p. ej. una favorita): todas las líneas visibles pasan como manuales
/// con la cantidad que contaba, sin marcar. La original no cambia.
pub fn create_from_list(
    conn: &mut Connection,
    source_id: i64,
    name: Option<String>,
) -> AppResult<i64> {
    let src = get_list(conn, source_id)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO shopping_list (name, scope, source_list_id, created_at, updated_at)
         VALUES (?1, 'manual', ?2, ?3, ?3)",
        params![
            clean(name, 80)
                .unwrap_or_else(|| format!("{} (copia)", src.name).chars().take(80).collect()),
            source_id,
            at
        ],
    )?;
    let id = tx.last_insert_rowid();
    let mut st = tx.prepare(
        "INSERT INTO shopping_list_item (list_id, food_id, label, group_code, measure, manual_qty,
           free_unit, warnings_json, origin, notes, sort_order, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'manual', ?9, ?10, ?11)",
    )?;
    for (k, i) in src.items.iter().filter(|i| !i.removed).enumerate() {
        st.execute(params![
            id,
            i.food_id,
            i.label,
            i.group.code(),
            i.measure.code(),
            i.manual_qty.or(i.required_qty),
            i.free_unit,
            serde_json::to_string(&i.warnings)?,
            i.notes,
            k as i64,
            at
        ])?;
    }
    drop(st);
    tx.commit()?;
    Ok(id)
}

// ── Actualizar desde el plan ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshChange {
    pub item_id: Option<i64>,
    pub food_id: String,
    pub label: String,
    pub measure: Measure,
    pub old_qty: Option<f64>,
    pub new_qty: Option<f64>,
    pub old_uses: u32,
    pub new_uses: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshPreview {
    pub list_id: i64,
    pub entries: usize,
    pub added: Vec<RefreshChange>,
    pub changed: Vec<RefreshChange>,
    /// Ya no están en el plan: quedan con cantidad calculada 0 (no se borran).
    pub gone: Vec<RefreshChange>,
}

fn list_scope(conn: &Connection, id: i64) -> AppResult<PlanScope> {
    let (scope, from): (String, Option<String>) = conn.query_row(
        "SELECT scope, date_from FROM shopping_list WHERE id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(match (scope.as_str(), from) {
        ("day", Some(d)) => PlanScope::Day { date: d },
        ("week", Some(d)) => PlanScope::Week { date: d },
        ("plan", Some(d)) => PlanScope::Plan { from: Some(d) },
        ("entries", _) => {
            let ids: Vec<i64> = conn
                .prepare("SELECT plan_entry_id FROM shopping_list_source WHERE list_id = ?1")?
                .query_map([id], |r| r.get(0))?
                .collect::<Result<_, _>>()?;
            PlanScope::Entries { ids }
        }
        _ => {
            return Err(AppError::validation(
                "listId",
                "Esta lista no viene del plan: no se puede actualizar desde él.",
            ))
        }
    })
}

fn refresh_compute(
    conn: &Connection,
    list_id: i64,
) -> AppResult<(RefreshPreview, Vec<PlannedEntry>, Vec<ShoppingLine>)> {
    list_exists(conn, list_id)?;
    let scope = list_scope(conn, list_id)?;
    let entries = match &scope {
        PlanScope::Entries { ids } if ids.is_empty() => vec![],
        s => select_entries(conn, s)?,
    };
    let (lines, _) = compute_lines(conn, &entries)?;
    let current: Vec<(i64, String, String, String, Option<f64>, i64)> = conn
        .prepare(
            "SELECT id, food_id, label, measure, required_qty, uses FROM shopping_list_item
             WHERE list_id = ?1 AND origin = 'plan' AND food_id IS NOT NULL",
        )?
        .query_map([list_id], |r| {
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
    let mut p = RefreshPreview {
        list_id,
        entries: entries.len(),
        added: vec![],
        changed: vec![],
        gone: vec![],
    };
    for l in &lines {
        let ch = |item_id, old_qty, old_uses| RefreshChange {
            item_id,
            food_id: l.food_id.clone(),
            label: l.label.clone(),
            measure: l.measure,
            old_qty,
            new_qty: Some(l.qty),
            old_uses,
            new_uses: l.uses.len() as u32,
        };
        match current
            .iter()
            .find(|c| c.1 == l.food_id && c.3 == l.measure.code())
        {
            None => p.added.push(ch(None, None, 0)),
            Some(c) => {
                let same =
                    c.4.is_some_and(|q| (q - l.qty).abs() < 1e-6) && c.5 as usize == l.uses.len();
                if !same {
                    p.changed.push(ch(Some(c.0), c.4, c.5 as u32));
                }
            }
        }
    }
    for c in &current {
        if !lines
            .iter()
            .any(|l| l.food_id == c.1 && l.measure.code() == c.3)
            && c.5 > 0
        {
            p.gone.push(RefreshChange {
                item_id: Some(c.0),
                food_id: c.1.clone(),
                label: c.2.clone(),
                measure: Measure::parse(&c.3).unwrap_or(Measure::Free),
                old_qty: c.4,
                new_qty: Some(0.0),
                old_uses: c.5 as u32,
                new_uses: 0,
            });
        }
    }
    Ok((p, entries, lines))
}

pub fn refresh_preview(conn: &Connection, list_id: i64) -> AppResult<RefreshPreview> {
    Ok(refresh_compute(conn, list_id)?.0)
}

/// Aplica la actualización: cantidades calculadas y usos nuevos; conserva manuales, cantidades
/// fijadas, estados y marcas. El plan no cambia.
pub fn apply_refresh(conn: &mut Connection, list_id: i64) -> AppResult<RefreshPreview> {
    let (p, entries, lines) = refresh_compute(conn, list_id)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    let next: i64 = tx.query_row(
        "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM shopping_list_item WHERE list_id = ?1",
        [list_id],
        |r| r.get(0),
    )?;
    let mut new_lines = Vec::new();
    for l in &lines {
        let uses_json = serde_json::to_string(&l.uses)?;
        let warnings = serde_json::to_string(&l.warnings)?;
        let n = tx.execute(
            "UPDATE shopping_list_item SET required_qty = ?3, uses = ?4, uses_json = ?5,
               warnings_json = ?6, updated_at = ?7
             WHERE list_id = ?1 AND origin = 'plan' AND food_id = ?2 AND measure = ?8",
            params![
                list_id,
                l.food_id,
                l.qty,
                l.uses.len() as i64,
                uses_json,
                warnings,
                at,
                l.measure.code()
            ],
        )?;
        if n == 0 {
            new_lines.push(l.clone());
        }
    }
    for g in &p.gone {
        tx.execute(
            "UPDATE shopping_list_item SET required_qty = 0, uses = 0, uses_json = '[]', updated_at = ?2
             WHERE id = ?1",
            params![g.item_id, at],
        )?;
    }
    if !new_lines.is_empty() {
        insert_plan_lines(&tx, list_id, &new_lines, &at, next)?;
    }
    insert_sources(&tx, list_id, &entries)?;
    touch(&tx, list_id)?;
    tx.commit()?;
    Ok(p)
}

// ── Exportación ─────────────────────────────────────────────────────────────

pub fn export_data(conn: &Connection, list_id: i64) -> AppResult<ExportList> {
    let v = get_list(conn, list_id)?;
    let lines = v
        .items
        .iter()
        .filter(|i| !i.removed)
        .map(|i| ExportLine {
            group: i.group,
            label: i.label.clone(),
            qty: i.display_qty,
            unit: i.display_unit.clone(),
            measure: i.measure.label_es().into(),
            uses: i.uses,
            status: i.status.label_es().into(),
            checked: i.checked,
            cost: i.cost,
        })
        .collect();
    let subtitle = match (&v.date_from, &v.date_to) {
        (Some(a), Some(b)) if a == b => Some(a.clone()),
        (Some(a), Some(b)) => Some(format!("{a} → {b}")),
        _ => None,
    };
    let cost_note = (v.cost.priced > 0).then(|| {
        let mut s = String::from(
            "Costes estimados con los precios que has introducido; no son precios reales de tienda.",
        );
        if v.cost.partial() {
            s.push_str(&format!(
                " Parcial: {} de {} productos con precio.",
                v.cost.priced, v.cost.total
            ));
        }
        s
    });
    Ok(ExportList {
        name: v.name,
        subtitle,
        currency: Some(v.currency),
        lines,
        cost_note,
    })
}

// ── Costes del plan y comparación ───────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryCost {
    pub entry_id: i64,
    pub slot_name: String,
    pub meal_name: String,
    pub cost: CostSum,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayCost {
    pub date: String,
    pub cost: CostSum,
    pub entries: Vec<EntryCost>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCost {
    pub from: String,
    pub to: String,
    pub days: Vec<DayCost>,
    pub total: CostSum,
    pub currency: String,
}

pub fn plan_cost(conn: &Connection, scope: PlanScope) -> AppResult<PlanCost> {
    let range = scope_range(conn, &scope)?;
    let entries = select_entries(conn, &scope)?;
    let mut cache = InfoCache::default();
    let mut prices = PriceCache::default();
    let mut days: BTreeMap<String, DayCost> = BTreeMap::new();
    let mut total = CostSum::default();
    for e in &entries {
        let uses = entry_uses(conn, std::slice::from_ref(e), &mut cache)?;
        let mut c = CostSum::default();
        for (fid, u) in &uses {
            let p = prices.get(conn, fid)?;
            c.add(cost_of(u.measure, u.qty, p), p.map(|p| p.currency.as_str()));
        }
        total.merge(&c);
        let d = days.entry(e.date.clone()).or_insert_with(|| DayCost {
            date: e.date.clone(),
            cost: CostSum::default(),
            entries: vec![],
        });
        d.cost.merge(&c);
        d.entries.push(EntryCost {
            entry_id: e.id,
            slot_name: e.slot_name.clone(),
            meal_name: e.meal_name.clone(),
            cost: c,
        });
    }
    let (from, to) = range.unwrap_or_else(|| {
        (
            entries.first().map(|e| e.date.clone()).unwrap_or_default(),
            entries.last().map(|e| e.date.clone()).unwrap_or_default(),
        )
    });
    Ok(PlanCost {
        from,
        to,
        days: days.into_values().collect(),
        total,
        currency: currency(conn)?,
    })
}

pub fn compare_meals(conn: &Connection, meal_ids: &[i64]) -> AppResult<Vec<MealCostComparison>> {
    if meal_ids.is_empty() || meal_ids.len() > 10 {
        return Err(AppError::validation(
            "mealIds",
            "Elige entre 1 y 10 comidas.",
        ));
    }
    let mut cache = InfoCache::default();
    let mut prices = PriceCache::default();
    let mut out = Vec::new();
    for id in meal_ids {
        let (name, vno, json): (String, i64, String) = conn
            .query_row(
                "SELECT m.name, v.version_no, v.engine_result_json FROM meal m
                 JOIN meal_version v ON v.meal_id = m.id WHERE m.id = ?1
                 ORDER BY v.version_no DESC LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::validation("mealIds", "Comida no encontrada."))?;
        let result: MealResult = serde_json::from_str(&json)?;
        let mut cost = CostSum::default();
        for ing in &result.ingredients {
            let info = cache.get(conn, &ing.food.id)?.clone();
            let u = purchase_use(
                &info,
                ing,
                UseOrigin {
                    entry_id: 0,
                    date: String::new(),
                    slot_name: String::new(),
                    meal_name: name.clone(),
                    factor: 1.0,
                },
            );
            let p = prices.get(conn, &info.id)?;
            cost.add(cost_of(u.measure, u.qty, p), p.map(|p| p.currency.as_str()));
        }
        let known = |code: &str| {
            result
                .total
                .iter()
                .find(|t| t.code == code && t.is_complete())
                .and_then(|t| t.value)
        };
        let (ps, k, p) = compare_metrics(
            &cost,
            result.servings,
            known("energy_kcal"),
            known("protein"),
        );
        out.push(MealCostComparison {
            meal_id: *id,
            meal_name: name,
            version_no: vno,
            cost,
            per_serving: ps,
            per_100_kcal: k,
            per_10g_protein: p,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::planner_repo;
    use crate::db::preferences_repo::{upsert_pantry, PantryItem};
    use crate::db::test_support::*;

    fn line<'a>(v: &'a ListView, food: &str) -> &'a ItemView {
        v.items
            .iter()
            .find(|i| i.food_id.as_deref() == Some(food))
            .unwrap()
    }

    fn plan_snapshot(c: &Connection) -> Vec<(i64, String, i64, f64, String)> {
        c.prepare(
            "SELECT id, date, meal_version_id, servings, updated_at FROM plan_entry ORDER BY id",
        )
        .unwrap()
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    #[test]
    fn pollo_semana_agrega_y_respeta_estados() {
        let mut c = setup();
        let m1 = meal(&mut c, "Pollo 150", 1.0, vec![ing(POLLO, 150.0, None)]);
        let m2 = meal(&mut c, "Pollo 180", 1.0, vec![ing(POLLO, 180.0, None)]);
        let m3 = meal(
            &mut c,
            "Pollo y arroz",
            2.0,
            vec![
                ing(POLLO, 240.0, None),
                ing(ARROZ, 400.0, Some(PreparationState::Boiled)),
                ing(BROCOLI, 160.0, None),
            ],
        );
        plan(&mut c, MON, 1, m1, None);
        plan(&mut c, TUE, 1, m2, None);
        plan(&mut c, FRI, 1, m3, Some(1.0));
        // Omitida y completada no cuentan.
        let skip = plan(&mut c, TUE, 2, m1, None);
        planner_repo::update_entry(
            &c,
            skip,
            planner_repo::UpdateEntryInput {
                servings: None,
                time_hhmm: None,
                skipped: Some(true),
            },
        )
        .unwrap();
        let done = plan(&mut c, MON, 2, m1, None);
        planner_repo::complete_entry(&mut c, done).unwrap();
        let before = plan_snapshot(&c);

        let id = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Week { date: TUE.into() },
                name: None,
            },
        )
        .unwrap();
        assert_eq!(plan_snapshot(&c), before, "el plan no cambia");
        let v = get_list(&c, id).unwrap();
        assert_eq!(v.source_entries, 3);
        assert_eq!(v.date_from.as_deref(), Some(MON));
        let p = line(&v, POLLO);
        assert_eq!(p.measure, Measure::RawEdible);
        assert!(
            (p.required_qty.unwrap() - 450.0).abs() < 1e-9,
            "150 + 180 + 240/2"
        );
        assert_eq!(p.uses, 3);
        assert_eq!(p.group, ShoppingGroup::MeatPoultry);
        let a = line(&v, ARROZ);
        assert!(
            (a.required_qty.unwrap() - 80.0).abs() < 1e-9,
            "400/2 cocido ÷ 2,5"
        );
        assert_eq!(a.group, ShoppingGroup::Grains);
        let b = line(&v, BROCOLI);
        assert_eq!(b.measure, Measure::AsPurchased);
        assert!(
            (b.required_qty.unwrap() - 100.0).abs() < 1e-9,
            "80 g / 80 %"
        );
        assert_eq!(b.group, ShoppingGroup::Vegetables, "grupo de la fuente");
    }

    #[test]
    fn sin_entradas_no_crea_lista() {
        let mut c = setup();
        let e = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Day { date: MON.into() },
                name: None,
            },
        );
        assert!(e.is_err());
        assert!(list_lists(&c).unwrap().is_empty());
    }

    #[test]
    fn despensa_comprada_usada_y_movimientos_inmutables() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 1.0, vec![ing(POLLO, 450.0, None)]);
        plan(&mut c, MON, 1, m, None);
        upsert_pantry(
            &mut c,
            vec![PantryItem {
                food_id: POLLO.into(),
                quantity_g: Some(200.0),
                note: None,
            }],
        )
        .unwrap();
        let id = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Entries { ids: vec![1] },
                name: Some("Prueba".into()),
            },
        )
        .unwrap();
        let v = get_list(&c, id).unwrap();
        let p = line(&v, POLLO);
        assert_eq!(p.remaining.to_buy, Some(250.0));
        let item = p.id;
        set_item_status(
            &mut c,
            item,
            StatusInput {
                status: ItemStatus::Purchased,
                qty: None,
                update_pantry: true,
            },
        )
        .unwrap();
        let stock: f64 = c
            .query_row(
                "SELECT quantity_g FROM pantry_item WHERE food_id = ?1",
                [POLLO],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(stock, 450.0);
        let v = get_list(&c, id).unwrap();
        assert_eq!(line(&v, POLLO).remaining.to_buy, Some(0.0));
        set_item_status(
            &mut c,
            item,
            StatusInput {
                status: ItemStatus::Used,
                qty: Some(450.0),
                update_pantry: true,
            },
        )
        .unwrap();
        let mv = list_movements(&c, 10).unwrap();
        assert_eq!(mv.len(), 3, "ajuste manual + compra + uso");
        assert_eq!(mv[2].kind, "adjust");
        assert_eq!((mv[0].kind.as_str(), mv[0].delta_g), ("use", -450.0));
        assert!(c.execute("DELETE FROM pantry_movement", []).is_err());
        assert!(c
            .execute("UPDATE pantry_movement SET delta_g = 1", [])
            .is_err());
        // El plan sigue con sus 450 g.
        let v = get_list(&c, id).unwrap();
        assert_eq!(line(&v, POLLO).required_qty, Some(450.0));
    }

    #[test]
    fn edicion_favorita_y_actualizar_desde_el_plan() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 1.0, vec![ing(POLLO, 150.0, None)]);
        plan(&mut c, MON, 1, m, None);
        let id = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Week { date: MON.into() },
                name: None,
            },
        )
        .unwrap();
        let pollo = line(&get_list(&c, id).unwrap(), POLLO).id;
        set_item_qty(&c, pollo, Some(500.0)).unwrap();
        let manual = add_manual_item(
            &c,
            id,
            ManualItemInput {
                food_id: None,
                label: Some("Papel de cocina".into()),
                qty: Some(2.0),
                measure: None,
                free_unit: Some("rollos".into()),
                group: None,
            },
        )
        .unwrap();
        set_item_removed(&c, manual, true).unwrap();
        set_item_removed(&c, manual, false).unwrap();
        let v = get_list(&c, id).unwrap();
        let p = line(&v, POLLO);
        assert_eq!((p.manual_qty, p.required_qty), (Some(500.0), Some(150.0)));
        let paper = v.items.iter().find(|i| i.id == manual).unwrap();
        assert_eq!(
            (paper.display_qty, paper.display_unit.as_str()),
            (Some(2.0), "rollos")
        );

        // Plan cambia: vista previa sin escribir, luego aplicar conserva la cantidad fijada.
        let m2 = meal(&mut c, "Arroz", 1.0, vec![ing(ARROZ, 70.0, None)]);
        plan(&mut c, TUE, 1, m2, None);
        let pv = refresh_preview(&c, id).unwrap();
        assert_eq!(pv.added.len(), 1);
        assert_eq!(get_list(&c, id).unwrap().items.len(), 2);
        apply_refresh(&mut c, id).unwrap();
        let v = get_list(&c, id).unwrap();
        assert_eq!(v.items.len(), 3);
        assert_eq!(line(&v, POLLO).manual_qty, Some(500.0));
        assert_eq!(v.source_entries, 2);

        set_list_flags(&c, id, Some(true), None).unwrap();
        let copy = create_from_list(&mut c, id, None).unwrap();
        let cv = get_list(&c, copy).unwrap();
        assert_eq!(cv.items.len(), 3);
        assert!(cv.items.iter().all(|i| i.origin == "manual" && !i.checked));
        assert_eq!(line(&cv, POLLO).manual_qty, Some(500.0));
        assert!(get_list(&c, id).unwrap().favorite);
    }

    #[test]
    fn costes_parciales_precio_historial_y_export() {
        let mut c = setup();
        let m = meal(
            &mut c,
            "Pollo y arroz",
            1.0,
            vec![ing(POLLO, 450.0, None), ing(ARROZ, 70.0, None)],
        );
        plan(&mut c, MON, 1, m, None);
        add_price(
            &c,
            PriceInput {
                food_id: POLLO.into(),
                price: 7.0,
                per: PricePer::Kg,
                currency: None,
                source_note: Some("Mercado".into()),
                recorded_on: Some("2026-12-01".into()),
            },
        )
        .unwrap();
        add_price(
            &c,
            PriceInput {
                food_id: POLLO.into(),
                price: 8.0,
                per: PricePer::Kg,
                currency: None,
                source_note: None,
                recorded_on: None,
            },
        )
        .unwrap();
        assert_eq!(list_prices(&c, Some(POLLO)).unwrap().len(), 2);
        assert!(c.execute("UPDATE food_price SET price = 1", []).is_err());
        let id = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Day { date: MON.into() },
                name: None,
            },
        )
        .unwrap();
        let v = get_list(&c, id).unwrap();
        assert!((line(&v, POLLO).cost.unwrap() - 3.6).abs() < 1e-9);
        assert_eq!((v.cost.priced, v.cost.total), (1, 2));

        let pc = plan_cost(&c, PlanScope::Week { date: MON.into() }).unwrap();
        assert_eq!(pc.days.len(), 1);
        assert!(pc.total.partial());

        // Precio de Preferencias (Fase 5) como respaldo, con su origen.
        c.execute(
            "INSERT INTO food_user_attribute (food_id, price_per_kg, updated_at) VALUES (?1, 2.0, '2026-12-10T00:00:00Z')",
            [ARROZ],
        )
        .unwrap();
        let cmp = compare_meals(&c, &[m]).unwrap();
        assert!(!cmp[0].cost.partial());
        assert!((cmp[0].cost.value - (3.6 + 0.14)).abs() < 1e-9);
        assert!(cmp[0].per_100_kcal.is_some());
        assert_eq!(
            current_price(&c, ARROZ).unwrap().unwrap().source,
            PriceSource::Preferences
        );

        let ex = export_data(&c, id).unwrap();
        let csv = crate::domain::shopping::export::to_csv(&ex);
        assert!(csv.contains("Pollo crudo,450,g,parte comestible,1,por comprar,no,3.6,€"));
        assert!(ex.cost_note.unwrap().contains("estimad"));
    }

    #[test]
    fn preferencia_de_grupo_y_unidad() {
        let mut c = setup();
        let m = meal(&mut c, "Pollo", 1.0, vec![ing(POLLO, 1500.0, None)]);
        plan(&mut c, MON, 1, m, None);
        set_food_pref(
            &c,
            FoodShoppingPref {
                food_id: POLLO.into(),
                group: Some(ShoppingGroup::Other),
                preferred_unit: Some(DisplayUnit::Kg),
            },
        )
        .unwrap();
        let id = generate_list(
            &mut c,
            GenerateInput {
                scope: PlanScope::Plan {
                    from: Some(MON.into()),
                },
                name: None,
            },
        )
        .unwrap();
        let v = get_list(&c, id).unwrap();
        let p = line(&v, POLLO);
        assert_eq!(p.group, ShoppingGroup::Other);
        assert_eq!((p.display_qty, p.display_unit.as_str()), (Some(1.5), "kg"));
        assert_eq!(p.required_qty, Some(1500.0));
    }
}
