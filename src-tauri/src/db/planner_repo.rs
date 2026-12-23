//! Planificador (Fase 7): plan editable, registro de consumido inmutable, etiquetas por día,
//! plantillas y ajustes. Los valores salen de la instantánea de cada versión (no se recalculan).
use std::collections::{BTreeMap, HashMap};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use super::{meals_repo, preferences_repo, repo};
use crate::domain::engine::meal::MealResult;
use crate::domain::meals::{allocate, NutrientValues};
use crate::domain::planner::dates;
use crate::domain::planner::generate::{
    generate_week, GenCandidate, GenDay, GenTemplateEntry, ProposedEntry, WeekPreview,
};
use crate::domain::planner::summary::{
    day_totals, week_summary, DayEntry, DayInput, DayTotals, WeekSummary,
};
use crate::domain::planner::totals::{
    entry_values, slot_target_rows, DayTargets, EntryValues, SlotTargetRow, VersionFacts,
};
use crate::domain::planner::variety::FactsById;
use crate::domain::planner::{
    adjusted_targets, applicable_rule, check_servings, check_slot, check_time, clean_activities,
    clean_template_name, DayActivity, DayCategory, EntryOrigin, EntryStatus, PlannerSettings,
    SlotDef, TemplateKind, MAX_ENTRIES_PER_SLOT, MAX_TEMPLATE_ENTRIES, MAX_WEEKS,
};
use crate::domain::preferences::model::PreferenceContext;
use crate::error::{AppError, AppResult};

/// Mes con semanas completas: hasta 6 semanas por consulta.
pub const MAX_RANGE_DAYS: i64 = 42;

// ── Ajustes ─────────────────────────────────────────────────────────────────

pub fn get_settings(conn: &Connection) -> AppResult<PlannerSettings> {
    let json: Option<String> = conn
        .query_row(
            "SELECT settings_json FROM planner_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    Ok(match json {
        Some(j) => serde_json::from_str(&j)?,
        None => PlannerSettings::default(),
    })
}

pub fn save_settings(conn: &Connection, s: PlannerSettings) -> AppResult<PlannerSettings> {
    s.validate()?;
    for id in s.category_templates.ids() {
        let kind = template_kind(conn, id)?;
        if kind != Some(TemplateKind::Day) {
            return Err(AppError::validation(
                "categoryTemplates",
                "Solo se pueden asignar plantillas de día existentes.",
            ));
        }
    }
    conn.execute(
        "INSERT INTO planner_settings (id, settings_json, updated_at) VALUES (1, ?1, ?2)
         ON CONFLICT (id) DO UPDATE SET settings_json = excluded.settings_json, updated_at = excluded.updated_at",
        params![serde_json::to_string(&s)?, repo::now(conn)?],
    )?;
    Ok(s)
}

// ── Franjas y objetivos ─────────────────────────────────────────────────────

/// Franjas del horario actual con su objetivo (reparto de la Fase 1 sobre el objetivo vigente).
pub fn slots(conn: &Connection) -> AppResult<Vec<SlotDef>> {
    let inputs = repo::get_meal_inputs(conn)?;
    let daily = repo::current_targets(conn)?.map(|t| t.targets.values);
    let targets: Vec<NutrientValues> = match allocate(inputs.clone(), daily.as_ref()) {
        Ok(plan) => plan.meals.into_iter().map(|m| m.targets).collect(),
        Err(_) => vec![NutrientValues::default(); inputs.len()],
    };
    Ok(inputs
        .into_iter()
        .zip(targets)
        .enumerate()
        .map(|(position, (i, targets))| SlotDef {
            position,
            name: i.name,
            time_hhmm: i.time_hhmm,
            targets,
        })
        .collect())
}

/// Objetivo diario vigente al terminar `date` (UTC aproximado); si no hay anterior, el primero.
pub fn daily_target_for(conn: &Connection, date: &str) -> AppResult<NutrientValues> {
    let q = |sql: &str| -> AppResult<Option<NutrientValues>> {
        Ok(conn
            .query_row(sql, [date], |r| {
                Ok(NutrientValues {
                    energy_kcal: r.get(0)?,
                    protein_g: r.get(1)?,
                    carbs_g: r.get(2)?,
                    fat_g: r.get(3)?,
                    fiber_g: r.get(4)?,
                    vegetables_g: r.get(5)?,
                    fruit_g: r.get(6)?,
                })
            })
            .optional()?)
    };
    let cols = "SELECT energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g FROM daily_nutrition_target";
    let row = match q(&format!(
        "{cols} WHERE created_at <= ?1 || 'T23:59:59.999Z' ORDER BY id DESC LIMIT 1"
    ))? {
        Some(v) => Some(v),
        None => q(&format!("{cols} WHERE ?1 IS NOT NULL ORDER BY id LIMIT 1"))?,
    };
    Ok(row.unwrap_or_default())
}

// ── Versiones ───────────────────────────────────────────────────────────────

/// Caché de instantáneas por versión durante una petición.
#[derive(Default)]
pub struct FactsCache(pub FactsById);

impl FactsCache {
    pub fn get(&mut self, conn: &Connection, version_id: i64) -> AppResult<&VersionFacts> {
        if let std::collections::btree_map::Entry::Vacant(slot) = self.0.entry(version_id) {
            let (meal_id, vno, name, json): (i64, i64, String, String) = conn.query_row(
                "SELECT v.meal_id, v.version_no, m.name, v.engine_result_json
                 FROM meal_version v JOIN meal m ON m.id = v.meal_id WHERE v.id = ?1",
                [version_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
            let result: MealResult = serde_json::from_str(&json)?;
            slot.insert(VersionFacts::from_result(
                meal_id, version_id, vno, &name, &result,
            ));
        }
        Ok(&self.0[&version_id])
    }
}

pub(crate) fn latest_version(conn: &Connection, meal_id: i64) -> AppResult<(i64, i64)> {
    conn.query_row(
        "SELECT id, version_no FROM meal_version WHERE meal_id = ?1 ORDER BY version_no DESC LIMIT 1",
        [meal_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()?
    .ok_or_else(|| AppError::validation("mealId", "Comida no encontrada."))
}

/// Permisos de alimentos (Fase 5) con caché.
pub struct Allowance {
    ctx: PreferenceContext,
    cache: HashMap<String, Option<String>>,
}

impl Allowance {
    pub fn load(conn: &Connection) -> AppResult<Self> {
        Ok(Allowance {
            ctx: preferences_repo::load_context(conn)?,
            cache: HashMap::new(),
        })
    }
    /// `Some(nombre)` si el alimento está bloqueado.
    fn blocked(
        &mut self,
        conn: &Connection,
        food_id: &str,
        name: &str,
    ) -> AppResult<Option<String>> {
        if let Some(v) = self.cache.get(food_id) {
            return Ok(v.clone());
        }
        let v = preferences_repo::verdict(conn, &self.ctx, food_id)?;
        let out = (!v.allowed).then(|| name.to_string());
        self.cache.insert(food_id.to_string(), out.clone());
        Ok(out)
    }
    pub fn blocked_foods(&mut self, conn: &Connection, f: &VersionFacts) -> AppResult<Vec<String>> {
        let mut out = Vec::new();
        for i in &f.ingredients {
            if let Some(n) = self.blocked(conn, &i.food_id, &i.name)? {
                if !out.contains(&n) {
                    out.push(n);
                }
            }
        }
        Ok(out)
    }
}

/// Comprueba la versión que se va a planificar, no la receta de la que salió.
pub(crate) fn ensure_version_allowed_id(conn: &Connection, version_id: i64) -> AppResult<()> {
    ensure_version_allowed(conn, FactsCache::default().get(conn, version_id)?)
}

fn ensure_version_allowed(conn: &Connection, facts: &VersionFacts) -> AppResult<()> {
    let ids: Vec<&str> = facts
        .ingredients
        .iter()
        .map(|i| i.food_id.as_str())
        .collect();
    preferences_repo::ensure_allowed(conn, &ids)
}

// ── Lectura del plan ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    pub id: i64,
    pub date: String,
    pub slot_position: usize,
    pub sort_order: i64,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_id: i64,
    pub meal_name: String,
    /// Receta de la biblioteca de la que se guardó la comida, si la hay (para su foto y vídeo).
    pub recipe_id: Option<String>,
    pub meal_version_id: i64,
    pub version_no: i64,
    pub latest_version_no: i64,
    pub servings: f64,
    pub status: EntryStatus,
    pub origin: EntryOrigin,
    pub log_id: Option<i64>,
    pub values: EntryValues,
    /// Alimentos de la comida que ahora están bloqueados (Fase 5). Se avisa; no se quita en silencio.
    pub blocked_foods: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayView {
    pub date: String,
    pub weekday: i64,
    pub activities: Vec<DayActivity>,
    pub entries: Vec<EntryView>,
    pub totals: DayTotals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub from: String,
    pub to: String,
    pub slots: Vec<SlotDef>,
    pub days: Vec<DayView>,
    /// Suma de objetivos por franja frente al objetivo diario vigente.
    pub slot_targets: Vec<SlotTargetRow>,
    pub settings: PlannerSettings,
}

struct EntryRow {
    id: i64,
    date: String,
    slot_position: i64,
    sort_order: i64,
    slot_name: String,
    time_hhmm: String,
    meal_id: i64,
    version_id: i64,
    servings: f64,
    status: String,
    origin: String,
    log_id: Option<i64>,
}

const ENTRY_SELECT: &str =
    "SELECT e.id, e.date, e.slot_position, e.sort_order, e.slot_name, e.time_hhmm,
        e.meal_id, e.meal_version_id, e.servings, e.status, e.origin,
        (SELECT l.id FROM meal_log l WHERE l.plan_entry_id = e.id
           AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id)
         ORDER BY l.id DESC LIMIT 1)
 FROM plan_entry e";

fn map_entry(r: &rusqlite::Row) -> rusqlite::Result<EntryRow> {
    Ok(EntryRow {
        id: r.get(0)?,
        date: r.get(1)?,
        slot_position: r.get(2)?,
        sort_order: r.get(3)?,
        slot_name: r.get(4)?,
        time_hhmm: r.get(5)?,
        meal_id: r.get(6)?,
        version_id: r.get(7)?,
        servings: r.get(8)?,
        status: r.get(9)?,
        origin: r.get(10)?,
        log_id: r.get(11)?,
    })
}

fn entry_rows(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<EntryRow>> {
    Ok(conn
        .prepare_cached(&format!(
            "{ENTRY_SELECT} WHERE e.date BETWEEN ?1 AND ?2 ORDER BY e.date, e.slot_position, e.sort_order, e.id"
        ))?
        .query_map([from, to], map_entry)?
        .collect::<Result<_, _>>()?)
}

fn entry_row(conn: &Connection, id: i64) -> AppResult<EntryRow> {
    conn.query_row(&format!("{ENTRY_SELECT} WHERE e.id = ?1"), [id], map_entry)
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Entrada no encontrada."))
}

/// Datos de una entrada para registrarla (Fase 9).
#[derive(Debug, Clone)]
pub struct PlanEntryRef {
    pub id: i64,
    pub date: String,
    pub slot_position: usize,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_id: i64,
    pub version_id: i64,
    pub servings: f64,
    pub skipped: bool,
    /// Registro de consumido vigente (no anulado), si lo hay.
    pub log_id: Option<i64>,
}

pub fn entry_ref(conn: &Connection, id: i64) -> AppResult<PlanEntryRef> {
    let r = entry_row(conn, id)?;
    Ok(PlanEntryRef {
        id: r.id,
        date: r.date,
        slot_position: r.slot_position as usize,
        slot_name: r.slot_name,
        time_hhmm: r.time_hhmm,
        meal_id: r.meal_id,
        version_id: r.version_id,
        servings: r.servings,
        skipped: r.status == "skipped",
        log_id: r.log_id,
    })
}

fn status_of(r: &EntryRow) -> EntryStatus {
    if r.log_id.is_some() {
        EntryStatus::Completed
    } else if r.status == "skipped" {
        EntryStatus::Skipped
    } else {
        EntryStatus::Planned
    }
}

fn origin_of(s: &str) -> EntryOrigin {
    match s {
        "template" => EntryOrigin::Template,
        "generated" => EntryOrigin::Generated,
        "copy" => EntryOrigin::Copy,
        _ => EntryOrigin::Manual,
    }
}

pub fn activities(
    conn: &Connection,
    from: &str,
    to: &str,
) -> AppResult<BTreeMap<String, Vec<DayActivity>>> {
    let mut out: BTreeMap<String, Vec<DayActivity>> = BTreeMap::new();
    let mut st = conn.prepare_cached(
        "SELECT date, activity, label FROM plan_day_activity WHERE date BETWEEN ?1 AND ?2 ORDER BY date, activity",
    )?;
    let rows = st.query_map([from, to], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    })?;
    for row in rows {
        let (date, a, label) = row?;
        if let Some(activity) = crate::domain::planner::Activity::parse(&a) {
            out.entry(date)
                .or_default()
                .push(DayActivity { activity, label });
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|a| a.activity);
    }
    Ok(out)
}

fn day_targets(
    conn: &Connection,
    settings: &PlannerSettings,
    date: &str,
    acts: &[DayActivity],
) -> AppResult<DayTargets> {
    let base = daily_target_for(conn, date)?;
    let adjustment = applicable_rule(&settings.training_rules, acts);
    Ok(DayTargets {
        target: adjusted_targets(&base, adjustment.as_ref()),
        base,
        adjustment,
    })
}

struct Loaded {
    dates: Vec<String>,
    acts: BTreeMap<String, Vec<DayActivity>>,
    rows: Vec<EntryRow>,
    cache: FactsCache,
    latest: HashMap<i64, i64>,
    settings: PlannerSettings,
}

fn load(conn: &Connection, from: &str, to: &str) -> AppResult<Loaded> {
    let dates = dates::range(from, to, MAX_RANGE_DAYS)?;
    let rows = entry_rows(conn, from, to)?;
    let mut cache = FactsCache::default();
    let mut latest = HashMap::new();
    for r in &rows {
        cache.get(conn, r.version_id)?;
        if let std::collections::hash_map::Entry::Vacant(v) = latest.entry(r.meal_id) {
            v.insert(latest_version(conn, r.meal_id)?.1);
        }
    }
    Ok(Loaded {
        dates,
        acts: activities(conn, from, to)?,
        rows,
        cache,
        latest,
        settings: get_settings(conn)?,
    })
}

fn day_inputs(conn: &Connection, l: &Loaded) -> AppResult<Vec<DayInput>> {
    l.dates
        .iter()
        .map(|d| {
            let acts = l.acts.get(d).cloned().unwrap_or_default();
            Ok(DayInput {
                date: d.clone(),
                entries: l
                    .rows
                    .iter()
                    .filter(|r| &r.date == d)
                    .map(|r| DayEntry {
                        meal_id: r.meal_id,
                        version_id: r.version_id,
                        servings: r.servings,
                        status: status_of(r),
                    })
                    .collect(),
                targets: day_targets(conn, &l.settings, d, &acts)?,
            })
        })
        .collect()
}

pub fn get_plan(conn: &Connection, from: &str, to: &str) -> AppResult<PlanView> {
    let mut l = load(conn, from, to)?;
    let inputs = day_inputs(conn, &l)?;
    let mut allow = Allowance::load(conn)?;
    let slots = slots(conn)?;
    let daily = repo::current_targets(conn)?
        .map(|t| t.targets.values)
        .unwrap_or_default();
    let slot_targets = slot_target_rows(
        &daily,
        &slots.iter().map(|s| s.targets.clone()).collect::<Vec<_>>(),
        l.settings.tolerance_pct,
    );
    let mut days = Vec::new();
    for (d, input) in l.dates.iter().zip(&inputs) {
        let mut entries = Vec::new();
        for r in l.rows.iter().filter(|r| &r.date == d) {
            let f = l.cache.get(conn, r.version_id)?.clone();
            entries.push(EntryView {
                id: r.id,
                date: r.date.clone(),
                slot_position: r.slot_position as usize,
                sort_order: r.sort_order,
                slot_name: r.slot_name.clone(),
                time_hhmm: r.time_hhmm.clone(),
                meal_id: r.meal_id,
                meal_name: f.meal_name.clone(),
                recipe_id: meals_repo::recipe_id_of(conn, r.meal_id)?,
                meal_version_id: r.version_id,
                version_no: f.version_no,
                latest_version_no: l.latest[&r.meal_id],
                servings: r.servings,
                status: status_of(r),
                origin: origin_of(&r.origin),
                log_id: r.log_id,
                values: entry_values(&f, r.servings),
                blocked_foods: allow.blocked_foods(conn, &f)?,
            });
        }
        days.push(DayView {
            date: d.clone(),
            weekday: dates::weekday(dates::parse("date", d)?),
            activities: l.acts.get(d).cloned().unwrap_or_default(),
            entries,
            totals: day_totals(
                input,
                &l.cache.0,
                l.settings.tolerance_pct,
                l.settings.fruit_serving_g,
            ),
        });
    }
    Ok(PlanView {
        from: from.into(),
        to: to.into(),
        slots,
        days,
        slot_targets,
        settings: l.settings,
    })
}

fn prep_minutes(conn: &Connection) -> AppResult<BTreeMap<String, f64>> {
    Ok(conn
        .prepare_cached(
            "SELECT food_id, prep_minutes FROM food_user_attribute WHERE prep_minutes IS NOT NULL",
        )?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))?
        .collect::<Result<_, _>>()?)
}

/// Resumen de la semana que empieza el lunes de `date`.
pub fn get_week_summary(conn: &Connection, date: &str) -> AppResult<WeekSummary> {
    let start = dates::week_start(dates::parse("date", date)?);
    let (from, to) = (dates::format(start), dates::format(start + 6));
    let l = load(conn, &from, &to)?;
    let inputs = day_inputs(conn, &l)?;
    Ok(week_summary(
        &inputs,
        &l.cache.0,
        &prep_minutes(conn)?,
        l.settings.tolerance_pct,
        l.settings.fruit_serving_g,
        &l.settings.variety,
    ))
}

// ── Edición de entradas ─────────────────────────────────────────────────────

fn require_editable(r: &EntryRow) -> AppResult<()> {
    if r.log_id.is_some() {
        return Err(AppError::validation(
            "id",
            "Esta comida ya está completada: deshaz la compleción para editarla.",
        ));
    }
    Ok(())
}

pub(crate) fn slot_def(slots: &[SlotDef], pos: usize) -> AppResult<&SlotDef> {
    check_slot("slotPosition", pos, slots.len())?;
    Ok(&slots[pos])
}

fn next_order(tx: &Connection, date: &str, pos: usize) -> AppResult<i64> {
    let (n, max): (i64, Option<i64>) = tx.query_row(
        "SELECT COUNT(*), MAX(sort_order) FROM plan_entry WHERE date = ?1 AND slot_position = ?2",
        params![date, pos as i64],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if n as usize >= MAX_ENTRIES_PER_SLOT {
        return Err(AppError::validation(
            "slotPosition",
            format!("Máximo {MAX_ENTRIES_PER_SLOT} comidas por franja."),
        ));
    }
    Ok(max.map_or(0, |m| m + 1))
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn insert_entry(
    tx: &Connection,
    date: &str,
    slot: &SlotDef,
    time: Option<&str>,
    meal_id: i64,
    version_id: i64,
    servings: f64,
    origin: EntryOrigin,
    sort_order: Option<i64>,
    at: &str,
) -> AppResult<i64> {
    let order = match sort_order {
        Some(o) => {
            next_order(tx, date, slot.position)?;
            o
        }
        None => next_order(tx, date, slot.position)?,
    };
    tx.execute(
        "INSERT INTO plan_entry (date, slot_position, sort_order, slot_name, time_hhmm, meal_id, meal_version_id,
                                 servings, status, origin, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'planned', ?9, ?10, ?10)",
        params![
            date,
            slot.position as i64,
            order,
            slot.name,
            time.unwrap_or(&slot.time_hhmm),
            meal_id,
            version_id,
            servings,
            origin.as_str(),
            at
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddEntryInput {
    pub date: String,
    pub slot_position: usize,
    pub meal_id: i64,
    #[serde(default)]
    pub servings: Option<f64>,
    #[serde(default)]
    pub time_hhmm: Option<String>,
}

/// Asigna una comida guardada a una franja, fijando su última versión.
pub fn add_entry(conn: &mut Connection, input: AddEntryInput) -> AppResult<i64> {
    dates::parse("date", &input.date)?;
    let servings = check_servings("servings", input.servings.unwrap_or(1.0))?;
    if let Some(t) = &input.time_hhmm {
        check_time("timeHhmm", t)?;
    }
    let slots = slots(conn)?;
    let slot = slot_def(&slots, input.slot_position)?.clone();
    let (vid, _) = latest_version(conn, input.meal_id)?;
    let facts = FactsCache::default().get(conn, vid)?.clone();
    ensure_version_allowed(conn, &facts)?;
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let id = insert_entry(
        &tx,
        &input.date,
        &slot,
        input.time_hhmm.as_deref(),
        input.meal_id,
        vid,
        servings,
        EntryOrigin::Manual,
        None,
        &at,
    )?;
    tx.commit()?;
    Ok(id)
}

/// Mueve a otra fecha/franja (hora de la franja destino). Al final de la franja salvo `sort_order`.
pub fn move_entry(
    conn: &mut Connection,
    id: i64,
    date: &str,
    slot_position: usize,
) -> AppResult<()> {
    dates::parse("date", date)?;
    let r = entry_row(conn, id)?;
    require_editable(&r)?;
    let slots = slots(conn)?;
    let slot = slot_def(&slots, slot_position)?.clone();
    if r.date == date && r.slot_position as usize == slot_position {
        return Ok(());
    }
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let order = next_order(&tx, date, slot_position)?;
    tx.execute(
        "UPDATE plan_entry SET date = ?2, slot_position = ?3, sort_order = ?4, slot_name = ?5, time_hhmm = ?6, updated_at = ?7
         WHERE id = ?1",
        params![id, date, slot_position as i64, order, slot.name, slot.time_hhmm, at],
    )?;
    tx.commit()?;
    Ok(())
}

/// Nuevo orden de las entradas de una franja (todas sus entradas, en el orden deseado).
pub fn reorder_slot(
    conn: &mut Connection,
    date: &str,
    slot_position: usize,
    ids: &[i64],
) -> AppResult<()> {
    dates::parse("date", date)?;
    check_slot(
        "slotPosition",
        slot_position,
        crate::domain::planner::MAX_SLOTS,
    )?;
    if ids.len() > MAX_ENTRIES_PER_SLOT {
        return Err(AppError::validation("ids", "Demasiadas entradas."));
    }
    let current: Vec<i64> = conn
        .prepare_cached(
            "SELECT id FROM plan_entry WHERE date = ?1 AND slot_position = ?2 ORDER BY id",
        )?
        .query_map(params![date, slot_position as i64], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let mut sorted = ids.to_vec();
    sorted.sort_unstable();
    if sorted != current {
        return Err(AppError::validation(
            "ids",
            "La lista no coincide con las entradas de la franja.",
        ));
    }
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    for (k, id) in ids.iter().enumerate() {
        let r = entry_row(&tx, *id)?;
        if r.sort_order == k as i64 {
            continue;
        }
        require_editable(&r)?;
        tx.execute(
            "UPDATE plan_entry SET sort_order = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, k as i64, at],
        )?;
    }
    tx.commit()?;
    Ok(())
}

/// Copia a otra fecha (y franja; por defecto la misma). Misma versión y raciones.
pub fn copy_entry(
    conn: &mut Connection,
    id: i64,
    date: &str,
    slot_position: Option<usize>,
) -> AppResult<i64> {
    dates::parse("date", date)?;
    let r = entry_row(conn, id)?;
    let slots = slots(conn)?;
    let pos = slot_position.unwrap_or(r.slot_position as usize);
    let slot = slot_def(&slots, pos)?.clone();
    let facts = FactsCache::default().get(conn, r.version_id)?.clone();
    ensure_version_allowed(conn, &facts)?;
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let time = (pos == r.slot_position as usize).then_some(r.time_hhmm.as_str());
    let new_id = insert_entry(
        &tx,
        date,
        &slot,
        time,
        r.meal_id,
        r.version_id,
        r.servings,
        EntryOrigin::Copy,
        None,
        &at,
    )?;
    tx.commit()?;
    Ok(new_id)
}

/// Duplica en la misma franja.
pub fn duplicate_entry(conn: &mut Connection, id: i64) -> AppResult<i64> {
    let r = entry_row(conn, id)?;
    copy_entry(conn, id, &r.date.clone(), Some(r.slot_position as usize))
}

/// Intercambia fecha, franja, hora y orden de dos entradas.
pub fn swap_entries(conn: &mut Connection, a: i64, b: i64) -> AppResult<()> {
    if a == b {
        return Err(AppError::validation("b", "Elige dos entradas distintas."));
    }
    let (ra, rb) = (entry_row(conn, a)?, entry_row(conn, b)?);
    require_editable(&ra)?;
    require_editable(&rb)?;
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let set = |tx: &Transaction, id: i64, r: &EntryRow| -> AppResult<()> {
        tx.execute(
            "UPDATE plan_entry SET date = ?2, slot_position = ?3, sort_order = ?4, slot_name = ?5, time_hhmm = ?6, updated_at = ?7
             WHERE id = ?1",
            params![id, r.date, r.slot_position, r.sort_order, r.slot_name, r.time_hhmm, at],
        )?;
        Ok(())
    };
    set(&tx, a, &rb)?;
    set(&tx, b, &ra)?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateEntryInput {
    #[serde(default)]
    pub servings: Option<f64>,
    #[serde(default)]
    pub time_hhmm: Option<String>,
    #[serde(default)]
    pub skipped: Option<bool>,
}

pub fn update_entry(conn: &Connection, id: i64, u: UpdateEntryInput) -> AppResult<()> {
    let r = entry_row(conn, id)?;
    require_editable(&r)?;
    let servings = match u.servings {
        Some(s) => check_servings("servings", s)?,
        None => r.servings,
    };
    let time = match u.time_hhmm {
        Some(t) => {
            check_time("timeHhmm", &t)?;
            t
        }
        None => r.time_hhmm,
    };
    let status = match u.skipped {
        Some(true) => "skipped",
        Some(false) => "planned",
        None => r.status.as_str(),
    };
    conn.execute(
        "UPDATE plan_entry SET servings = ?2, time_hhmm = ?3, status = ?4, updated_at = ?5 WHERE id = ?1",
        params![id, servings, time, status, repo::now(conn)?],
    )?;
    Ok(())
}

pub fn remove_entry(conn: &Connection, id: i64) -> AppResult<()> {
    let r = entry_row(conn, id)?;
    require_editable(&r)?;
    conn.execute("DELETE FROM plan_entry WHERE id = ?1", [id])?;
    Ok(())
}

/// Pasa a la última versión de la comida: una entrada, o todas las planificadas de esa comida desde
/// `from_date`. Las completadas nunca cambian. Devuelve cuántas se actualizaron.
pub fn use_latest_version(
    conn: &mut Connection,
    id: i64,
    all_from: Option<String>,
) -> AppResult<u32> {
    let r = entry_row(conn, id)?;
    let (vid, _) = latest_version(conn, r.meal_id)?;
    let facts = FactsCache::default().get(conn, vid)?.clone();
    ensure_version_allowed(conn, &facts)?;
    let at = repo::now(conn)?;
    let ids: Vec<i64> = match all_from {
        Some(from) => {
            dates::parse("from", &from)?;
            conn.prepare(&format!(
                "{ENTRY_SELECT} WHERE e.meal_id = ?1 AND e.date >= ?2 AND e.meal_version_id <> ?3"
            ))?
            .query_map(params![r.meal_id, from, vid], map_entry)?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|e| e.log_id.is_none())
            .map(|e| e.id)
            .collect()
        }
        None => {
            require_editable(&r)?;
            if r.version_id == vid {
                vec![]
            } else {
                vec![id]
            }
        }
    };
    let tx = conn.transaction()?;
    for e in &ids {
        tx.execute(
            "UPDATE plan_entry SET meal_version_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![e, vid, at],
        )?;
    }
    tx.commit()?;
    Ok(ids.len() as u32)
}

// ── Completar (registro de consumido) ──────────────────────────────────────

/// Crea el registro inmutable de consumido con la versión y raciones de la entrada y su registro
/// de ingesta (Fase 9) tal como estaba planificado. Devuelve el id de `meal_log`.
pub fn complete_entry(conn: &mut Connection, id: i64) -> AppResult<i64> {
    let (_, log) = super::tracking_repo::log_plan_as_planned(conn, id)?;
    Ok(log)
}

/// Deshace: añade una anulación; el registro original se conserva.
pub fn undo_completion(conn: &Connection, id: i64, reason: Option<String>) -> AppResult<()> {
    let r = entry_row(conn, id)?;
    let Some(log) = r.log_id else {
        return Err(AppError::validation("id", "No está completada."));
    };
    let reason = reason
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if reason.as_ref().is_some_and(|s| s.chars().count() > 200) {
        return Err(AppError::validation("reason", "Máximo 200 caracteres."));
    }
    let tx = conn.unchecked_transaction()?;
    super::tracking_repo::void_by_meal_log(&tx, log, reason.as_deref())?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogView {
    pub id: i64,
    pub date: String,
    pub slot_name: String,
    pub time_hhmm: String,
    pub meal_id: i64,
    pub meal_name: String,
    pub version_no: i64,
    pub servings: f64,
    pub plan_entry_id: Option<i64>,
    pub logged_at: String,
    pub voided_at: Option<String>,
    pub values: EntryValues,
}

/// Histórico de consumido (incluye anulados, marcados).
pub fn list_log(conn: &Connection, from: &str, to: &str) -> AppResult<Vec<LogView>> {
    dates::range(from, to, 366)?;
    type Row = (
        i64,
        String,
        String,
        String,
        i64,
        i64,
        f64,
        Option<i64>,
        String,
        Option<String>,
    );
    let rows: Vec<Row> = conn
        .prepare_cached(
            "SELECT l.id, l.date, l.slot_name, l.time_hhmm, l.meal_id, l.meal_version_id, l.servings, l.plan_entry_id,
                    l.logged_at, x.voided_at
             FROM meal_log l LEFT JOIN meal_log_void x ON x.log_id = l.id
             WHERE l.date BETWEEN ?1 AND ?2 ORDER BY l.date, l.time_hhmm, l.id",
        )?
        .query_map([from, to], |r| {
            Ok((
                r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?,
                r.get(9)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    let mut cache = FactsCache::default();
    rows.into_iter()
        .map(
            |(id, date, slot_name, time_hhmm, meal_id, vid, servings, pe, at, voided)| {
                let f = cache.get(conn, vid)?;
                Ok(LogView {
                    id,
                    date,
                    slot_name,
                    time_hhmm,
                    meal_id,
                    meal_name: f.meal_name.clone(),
                    version_no: f.version_no,
                    servings,
                    plan_entry_id: pe,
                    logged_at: at,
                    voided_at: voided,
                    values: entry_values(f, servings),
                })
            },
        )
        .collect()
}

// ── Etiquetas por día ───────────────────────────────────────────────────────

pub fn set_day_activities(
    conn: &mut Connection,
    date: &str,
    list: Vec<DayActivity>,
) -> AppResult<Vec<DayActivity>> {
    dates::parse("date", date)?;
    let list = clean_activities(list)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM plan_day_activity WHERE date = ?1", [date])?;
    for a in &list {
        tx.execute(
            "INSERT INTO plan_day_activity (date, activity, label) VALUES (?1, ?2, ?3)",
            params![date, a.activity.as_str(), a.label],
        )?;
    }
    tx.commit()?;
    Ok(list)
}

// ── Plantillas ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateEntryInput {
    #[serde(default)]
    pub day_offset: u8,
    pub slot_position: usize,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub time_hhmm: Option<String>,
    pub meal_id: i64,
    pub servings: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInput {
    #[serde(default)]
    pub id: Option<i64>,
    pub name: String,
    pub kind: TemplateKind,
    #[serde(default)]
    pub category: Option<DayCategory>,
    pub entries: Vec<TemplateEntryInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateEntryView {
    #[serde(flatten)]
    pub entry: TemplateEntryInput,
    pub meal_name: String,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateView {
    pub id: i64,
    pub name: String,
    pub kind: TemplateKind,
    pub category: Option<DayCategory>,
    pub updated_at: String,
    pub entries: Vec<TemplateEntryView>,
}

fn kind_str(k: TemplateKind) -> &'static str {
    match k {
        TemplateKind::Day => "day",
        TemplateKind::Week => "week",
    }
}

fn template_kind(conn: &Connection, id: i64) -> AppResult<Option<TemplateKind>> {
    Ok(conn
        .query_row("SELECT kind FROM plan_template WHERE id = ?1", [id], |r| {
            r.get::<_, String>(0)
        })
        .optional()?
        .map(|k| {
            if k == "week" {
                TemplateKind::Week
            } else {
                TemplateKind::Day
            }
        }))
}

fn template_entries(conn: &Connection, id: i64) -> AppResult<Vec<TemplateEntryInput>> {
    Ok(conn
        .prepare_cached(
            "SELECT day_offset, slot_position, sort_order, time_hhmm, meal_id, servings
             FROM plan_template_entry WHERE template_id = ?1 ORDER BY day_offset, slot_position, sort_order, position",
        )?
        .query_map([id], |r| {
            Ok(TemplateEntryInput {
                day_offset: r.get(0)?,
                slot_position: r.get::<_, i64>(1)? as usize,
                sort_order: r.get(2)?,
                time_hhmm: r.get(3)?,
                meal_id: r.get(4)?,
                servings: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

pub fn list_templates(conn: &Connection) -> AppResult<Vec<TemplateView>> {
    let rows: Vec<(i64, String, String, Option<String>, String)> = conn
        .prepare_cached("SELECT id, name, kind, category, updated_at FROM plan_template ORDER BY kind, name, id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    let mut cache = FactsCache::default();
    rows.into_iter()
        .map(|(id, name, kind, category, updated_at)| {
            let entries = template_entries(conn, id)?
                .into_iter()
                .map(|e| {
                    let (vid, _) = latest_version(conn, e.meal_id)?;
                    let f = cache.get(conn, vid)?;
                    Ok(TemplateEntryView {
                        meal_name: f.meal_name.clone(),
                        energy_kcal: f
                            .metric(crate::domain::planner::totals::PlanMetric::EnergyKcal)
                            .value
                            .map(|v| v * e.servings),
                        entry: e,
                    })
                })
                .collect::<AppResult<Vec<_>>>()?;
            Ok(TemplateView {
                id,
                name,
                kind: if kind == "week" {
                    TemplateKind::Week
                } else {
                    TemplateKind::Day
                },
                category: category.as_deref().and_then(DayCategory::parse),
                updated_at,
                entries,
            })
        })
        .collect()
}

pub fn save_template(conn: &mut Connection, t: TemplateInput) -> AppResult<i64> {
    let name = clean_template_name(&t.name)?;
    let category = match (t.kind, t.category) {
        (TemplateKind::Day, None) => Some(DayCategory::General),
        (TemplateKind::Day, c) => c,
        (TemplateKind::Week, _) => None,
    };
    if t.entries.len() > MAX_TEMPLATE_ENTRIES {
        return Err(AppError::validation("entries", "Demasiadas entradas."));
    }
    for (i, e) in t.entries.iter().enumerate() {
        let max_day = if t.kind == TemplateKind::Day { 0 } else { 6 };
        if e.day_offset > max_day {
            return Err(AppError::validation(
                format!("entries.{i}.dayOffset"),
                "Día no válido.",
            ));
        }
        if e.slot_position >= crate::domain::planner::MAX_SLOTS {
            return Err(AppError::validation(
                format!("entries.{i}.slotPosition"),
                "Franja no válida.",
            ));
        }
        check_servings(&format!("entries.{i}.servings"), e.servings)?;
        if let Some(h) = &e.time_hhmm {
            check_time(&format!("entries.{i}.timeHhmm"), h)?;
        }
        latest_version(conn, e.meal_id)?;
    }
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let id = match t.id {
        Some(id) => {
            let n = tx.execute(
                "UPDATE plan_template SET name = ?2, kind = ?3, category = ?4, updated_at = ?5 WHERE id = ?1",
                params![id, name, kind_str(t.kind), category.map(|c| c.as_str()), at],
            )?;
            if n == 0 {
                return Err(AppError::validation("id", "Plantilla no encontrada."));
            }
            tx.execute(
                "DELETE FROM plan_template_entry WHERE template_id = ?1",
                [id],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO plan_template (name, kind, category, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, kind_str(t.kind), category.map(|c| c.as_str()), at],
            )?;
            tx.last_insert_rowid()
        }
    };
    for (k, e) in t.entries.iter().enumerate() {
        tx.execute(
            "INSERT INTO plan_template_entry (template_id, position, day_offset, slot_position, sort_order, time_hhmm, meal_id, servings)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![id, k as i64, e.day_offset, e.slot_position as i64, e.sort_order, e.time_hhmm, e.meal_id, e.servings],
        )?;
    }
    tx.commit()?;
    if t.kind == TemplateKind::Week {
        // Una plantilla de semana no puede quedar asignada a un tipo de día.
        let mut s = get_settings(conn)?;
        let c = &mut s.category_templates;
        let before = c.clone();
        for slot in [&mut c.general, &mut c.workday, &mut c.training, &mut c.rest] {
            if *slot == Some(id) {
                *slot = None;
            }
        }
        if *c != before {
            save_settings(conn, s)?;
        }
    }
    Ok(id)
}

/// Plantilla desde el plan: un día (`kind = day`) o la semana que empieza el lunes de `date`.
/// Toma las entradas no omitidas.
pub fn template_from_plan(
    conn: &mut Connection,
    name: &str,
    kind: TemplateKind,
    category: Option<DayCategory>,
    date: &str,
) -> AppResult<i64> {
    let d = dates::parse("date", date)?;
    let (from, len) = match kind {
        TemplateKind::Day => (d, 1),
        TemplateKind::Week => (dates::week_start(d), 7),
    };
    let rows = entry_rows(conn, &dates::format(from), &dates::format(from + len - 1))?;
    let entries: Vec<TemplateEntryInput> = rows
        .iter()
        .filter(|r| status_of(r) != EntryStatus::Skipped)
        .map(|r| {
            Ok(TemplateEntryInput {
                day_offset: (dates::parse("date", &r.date)? - from) as u8,
                slot_position: r.slot_position as usize,
                sort_order: r.sort_order,
                time_hhmm: Some(r.time_hhmm.clone()),
                meal_id: r.meal_id,
                servings: r.servings,
            })
        })
        .collect::<AppResult<_>>()?;
    if entries.is_empty() {
        return Err(AppError::validation(
            "date",
            "No hay comidas planificadas para guardar.",
        ));
    }
    save_template(
        conn,
        TemplateInput {
            id: None,
            name: name.into(),
            kind,
            category,
            entries,
        },
    )
}

pub fn delete_template(conn: &mut Connection, id: i64) -> AppResult<()> {
    let mut s = get_settings(conn)?;
    let c = &mut s.category_templates;
    for slot in [&mut c.general, &mut c.workday, &mut c.training, &mut c.rest] {
        if *slot == Some(id) {
            *slot = None;
        }
    }
    let tx = conn.transaction()?;
    tx.execute(
        "DELETE FROM plan_template_entry WHERE template_id = ?1",
        [id],
    )?;
    let n = tx.execute("DELETE FROM plan_template WHERE id = ?1", [id])?;
    if n == 0 {
        return Err(AppError::validation("id", "Plantilla no encontrada."));
    }
    tx.commit()?;
    save_settings(conn, s)?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyTemplateInput {
    pub template_id: i64,
    /// Día (plantilla de día) o cualquier día de la primera semana (plantilla de semana: su lunes).
    pub start_date: String,
    #[serde(default = "one")]
    pub weeks: u32,
    /// Solo plantillas de día: días de la semana (0 = lunes) para el «día recurrente».
    #[serde(default)]
    pub weekdays: Option<Vec<u8>>,
    /// Reemplazar entradas planificadas u omitidas de las franjas afectadas (nunca completadas).
    #[serde(default)]
    pub replace: bool,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResult {
    pub created: u32,
    pub replaced: u32,
    pub warnings: Vec<String>,
}

pub fn apply_template(conn: &mut Connection, a: ApplyTemplateInput) -> AppResult<ApplyResult> {
    if !(1..=MAX_WEEKS).contains(&a.weeks) {
        return Err(AppError::validation(
            "weeks",
            format!("Entre 1 y {MAX_WEEKS} semanas."),
        ));
    }
    let kind = template_kind(conn, a.template_id)?
        .ok_or_else(|| AppError::validation("templateId", "Plantilla no encontrada."))?;
    let start = dates::parse("startDate", &a.start_date)?;
    let entries = template_entries(conn, a.template_id)?;
    // Fechas destino y desplazamiento de la plantilla que corresponde a cada una.
    let mut targets: Vec<(i64, u8)> = Vec::new();
    match kind {
        TemplateKind::Week => {
            let monday = dates::week_start(start);
            for w in 0..a.weeks as i64 {
                for off in 0..7u8 {
                    targets.push((monday + w * 7 + off as i64, off));
                }
            }
        }
        TemplateKind::Day => match &a.weekdays {
            None => {
                if a.weeks != 1 {
                    return Err(AppError::validation(
                        "weekdays",
                        "Elige los días de la semana para repetir.",
                    ));
                }
                targets.push((start, 0));
            }
            Some(wd) => {
                if wd.is_empty() || wd.len() > 7 || wd.iter().any(|d| *d > 6) {
                    return Err(AppError::validation(
                        "weekdays",
                        "Días de la semana no válidos.",
                    ));
                }
                let monday = dates::week_start(start);
                for w in 0..a.weeks as i64 {
                    for d in wd {
                        let day = monday + w * 7 + *d as i64;
                        if day >= start {
                            targets.push((day, 0));
                        }
                    }
                }
                targets.sort_unstable();
                targets.dedup();
            }
        },
    }
    let slots = slots(conn)?;
    let mut allow = Allowance::load(conn)?;
    let mut cache = FactsCache::default();
    let mut latest: HashMap<i64, i64> = HashMap::new();
    let mut warnings = Vec::new();
    for e in &entries {
        if let std::collections::hash_map::Entry::Vacant(v) = latest.entry(e.meal_id) {
            let (vid, _) = latest_version(conn, e.meal_id)?;
            let f = cache.get(conn, vid)?.clone();
            let blocked = allow.blocked_foods(conn, &f)?;
            if !blocked.is_empty() {
                warnings.push(format!(
                    "«{}» no se aplica: contiene {} (excluido o alergia).",
                    f.meal_name,
                    blocked.join(", ")
                ));
                v.insert(-1);
            } else {
                v.insert(vid);
            }
        }
        if e.slot_position >= slots.len() {
            warnings.push(format!(
                "Una entrada usa la franja {} que ya no existe en tu horario; se omite.",
                e.slot_position + 1
            ));
        }
    }
    warnings.dedup();
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let (mut created, mut replaced) = (0u32, 0u32);
    for (day, off) in targets {
        let date = dates::format(day);
        let day_entries: Vec<&TemplateEntryInput> =
            entries.iter().filter(|e| e.day_offset == off).collect();
        let mut touched: Vec<usize> = day_entries.iter().map(|e| e.slot_position).collect();
        touched.sort_unstable();
        touched.dedup();
        let mut skip_slots = Vec::new();
        for pos in touched {
            if pos >= slots.len() {
                continue;
            }
            let existing = entry_rows(&tx, &date, &date)?
                .into_iter()
                .filter(|r| r.slot_position as usize == pos)
                .collect::<Vec<_>>();
            if existing.is_empty() {
                continue;
            }
            if !a.replace || existing.iter().any(|r| r.log_id.is_some()) {
                if a.replace {
                    warnings.push(format!(
                        "{date}: «{}» tiene una comida completada; no se reemplaza.",
                        slots[pos].name
                    ));
                }
                skip_slots.push(pos);
                continue;
            }
            for r in existing {
                tx.execute("DELETE FROM plan_entry WHERE id = ?1", [r.id])?;
                replaced += 1;
            }
        }
        for e in day_entries {
            let vid = latest[&e.meal_id];
            if vid < 0 || e.slot_position >= slots.len() || skip_slots.contains(&e.slot_position) {
                continue;
            }
            insert_entry(
                &tx,
                &date,
                &slots[e.slot_position],
                e.time_hhmm.as_deref(),
                e.meal_id,
                vid,
                e.servings,
                EntryOrigin::Template,
                None,
                &at,
            )?;
            created += 1;
        }
    }
    tx.commit()?;
    Ok(ApplyResult {
        created,
        replaced,
        warnings,
    })
}

// ── Generar semana ──────────────────────────────────────────────────────────

/// Vista previa para la semana que empieza el lunes de `date`. No escribe nada.
pub fn preview_week(conn: &Connection, date: &str) -> AppResult<WeekPreview> {
    let start = dates::week_start(dates::parse("date", date)?);
    let (from, to) = (dates::format(start), dates::format(start + 6));
    let rows = entry_rows(conn, &from, &to)?;
    let acts = activities(conn, &from, &to)?;
    let days: Vec<GenDay> = (0..7)
        .map(|k| {
            let d = dates::format(start + k);
            let mine: Vec<&EntryRow> = rows.iter().filter(|r| r.date == d).collect();
            let mut occupied: Vec<usize> = mine.iter().map(|r| r.slot_position as usize).collect();
            occupied.sort_unstable();
            occupied.dedup();
            GenDay {
                weekday: k,
                activities: acts.get(&d).cloned().unwrap_or_default(),
                occupied,
                existing: mine
                    .iter()
                    .filter(|r| status_of(r) != EntryStatus::Skipped)
                    .map(|r| (r.meal_id, r.version_id))
                    .collect(),
                date: d,
            }
        })
        .collect();
    let settings = get_settings(conn)?;
    let meals: Vec<(i64, bool)> = conn
        .prepare_cached(
            "SELECT m.id, EXISTS (SELECT 1 FROM meal_favorite f WHERE f.meal_id = m.id) FROM meal m ORDER BY m.id",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut cache = FactsCache::default();
    let mut allow = Allowance::load(conn)?;
    let mut candidates = Vec::new();
    for (meal_id, favorite) in meals {
        let (vid, _) = latest_version(conn, meal_id)?;
        let facts = cache.get(conn, vid)?.clone();
        let allowed = allow.blocked_foods(conn, &facts)?.is_empty();
        candidates.push(GenCandidate {
            facts,
            favorite,
            allowed,
        });
    }
    let mut templates = BTreeMap::new();
    for tid in settings.category_templates.ids() {
        if template_kind(conn, tid)? == Some(TemplateKind::Day) {
            templates.insert(
                tid,
                template_entries(conn, tid)?
                    .into_iter()
                    .map(|e| GenTemplateEntry {
                        day_offset: e.day_offset,
                        slot_position: e.slot_position,
                        sort_order: e.sort_order,
                        time_hhmm: e.time_hhmm,
                        meal_id: e.meal_id,
                        servings: e.servings,
                    })
                    .collect(),
            );
        }
    }
    Ok(generate_week(
        &days,
        &slots(conn)?,
        &candidates,
        &templates,
        &settings,
    ))
}

/// Escribe una vista previa aceptada. Rechaza todo si alguna franja ya no está vacía.
pub fn apply_preview(conn: &mut Connection, entries: Vec<ProposedEntry>) -> AppResult<u32> {
    if entries.len() > 7 * crate::domain::planner::MAX_SLOTS * MAX_ENTRIES_PER_SLOT {
        return Err(AppError::validation("entries", "Demasiadas entradas."));
    }
    let slots = slots(conn)?;
    let mut cache = FactsCache::default();
    let mut checked: Vec<(String, usize)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        dates::parse(&format!("entries.{i}.date"), &e.date)?;
        slot_def(&slots, e.slot_position)?;
        check_servings(&format!("entries.{i}.servings"), e.servings)?;
        check_time(&format!("entries.{i}.timeHhmm"), &e.time_hhmm)?;
        let owner: Option<i64> = conn
            .query_row(
                "SELECT meal_id FROM meal_version WHERE id = ?1",
                [e.meal_version_id],
                |r| r.get(0),
            )
            .optional()?;
        if owner != Some(e.meal_id) {
            return Err(AppError::validation(
                format!("entries.{i}.mealVersionId"),
                "Versión no válida.",
            ));
        }
        let f = cache.get(conn, e.meal_version_id)?.clone();
        ensure_version_allowed(conn, &f)?;
        let key = (e.date.clone(), e.slot_position);
        if !checked.contains(&key) {
            let busy: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM plan_entry WHERE date = ?1 AND slot_position = ?2)",
                params![e.date, e.slot_position as i64],
                |r| r.get(0),
            )?;
            if busy {
                return Err(AppError::validation(
                    "entries",
                    "El plan ha cambiado desde la vista previa: vuelve a generarla.",
                ));
            }
            checked.push(key);
        }
    }
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    for e in &entries {
        let origin = if e.origin == EntryOrigin::Template {
            EntryOrigin::Template
        } else {
            EntryOrigin::Generated
        };
        insert_entry(
            &tx,
            &e.date,
            &slots[e.slot_position],
            Some(&e.time_hhmm),
            e.meal_id,
            e.meal_version_id,
            e.servings,
            origin,
            None,
            &at,
        )?;
    }
    tx.commit()?;
    Ok(entries.len() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
    use crate::db::meals_repo::{save_meal, SaveMealInput};
    use crate::db::open_in_memory;
    use crate::domain::builder::{BuilderIngredient, MealDraft, PlateFormat};
    use crate::domain::engine::food::CulinaryRole;
    use crate::domain::engine::quantity::QuantityInput;
    use crate::domain::meals::{MealInput, MealType};
    use crate::domain::nutrition::{DailyTargets, TargetMethod};
    use crate::domain::planner::totals::{AllocationState, PlanMetric};
    use crate::domain::planner::{Activity, TrainingRule};
    use crate::import::{self, ImportFormat};

    /// Valores reales de USDA SR Legacy (FDC 171477 pollo asado, 170379 brócoli crudo), por 100 g.
    const CSV: &str = "source_food_id,name,preparation_state,energy_kcal,protein,carbohydrate_total,fiber,fat_total\n\
        171477,\"Chicken, broilers or fryers, breast, meat only, cooked, roasted\",roasted,165,31.02,0,0,3.57\n\
        170379,\"Broccoli, raw\",raw,34,2.82,6.64,2.6,0.37\n";
    const CHICKEN: &str = "usda-fdc-sr-legacy:171477";
    const BROCCOLI: &str = "usda-fdc-sr-legacy:170379";
    const MON: &str = "2026-12-14";
    const TUE: &str = "2026-12-15";

    fn setup() -> Connection {
        let mut c = open_in_memory();
        let job = create_job(
            &c,
            &ImportSpec {
                source_id: "usda-fdc-sr-legacy".into(),
                format: "canonical_csv".into(),
                file_name: "ref.csv".into(),
                conflict_policy: ConflictPolicy::Skip,
                license_accepted: true,
            },
        )
        .unwrap();
        run_import(&c, job, ConflictPolicy::Skip, |sink| {
            import::read(ImportFormat::CanonicalCsv, CSV.as_bytes(), sink)
        })
        .unwrap();
        let daily = NutrientValues {
            energy_kcal: Some(2000.0),
            protein_g: Some(140.0),
            carbs_g: Some(250.0),
            ..Default::default()
        };
        let meals = ["Desayuno", "Comida", "Cena"]
            .iter()
            .enumerate()
            .map(|(k, n)| MealInput {
                name: (*n).into(),
                time_hhmm: format!("{:02}:00", 8 + k * 6),
                meal_type: MealType::Other,
                energy_share_pct: Some(if k == 1 { 40.0 } else { 30.0 }),
                manual: NutrientValues::default(),
            })
            .collect();
        let plan = allocate(meals, Some(&daily)).unwrap();
        let tx = c.transaction().unwrap();
        repo::insert_targets(
            &tx,
            &DailyTargets {
                values: daily,
                micronutrients: vec![],
                method: TargetMethod::Manual,
                estimate: None,
            },
        )
        .unwrap();
        repo::save_meals(&tx, &plan).unwrap();
        tx.commit().unwrap();
        c
    }

    fn ing(id: &str, g: f64, role: CulinaryRole) -> BuilderIngredient {
        BuilderIngredient {
            food_id: id.into(),
            quantity: QuantityInput::grams(g),
            role: Some(role),
            allocation: vec![],
            locked: false,
        }
    }

    fn meal(
        c: &mut Connection,
        id: Option<i64>,
        name: &str,
        chicken_g: f64,
        broccoli: bool,
    ) -> i64 {
        let mut ingredients = vec![ing(CHICKEN, chicken_g, CulinaryRole::Protein)];
        if broccoli {
            ingredients.push(ing(BROCCOLI, 200.0, CulinaryRole::Vegetable));
        }
        save_meal(
            c,
            SaveMealInput {
                meal_id: id,
                name: name.into(),
                draft: MealDraft {
                    format: PlateFormat::Plate,
                    servings: 1.0,
                    ingredients,
                    targets: vec![],
                    margin_pct: 5.0,
                },
                notes: None,
                instructions: None,
                tags: vec![],
            },
        )
        .unwrap()
        .id
    }

    fn add(c: &mut Connection, date: &str, slot: usize, meal_id: i64) -> i64 {
        add_entry(
            c,
            AddEntryInput {
                date: date.into(),
                slot_position: slot,
                meal_id,
                servings: None,
                time_hhmm: None,
            },
        )
        .unwrap()
    }

    fn kcal(v: &EntryValues) -> f64 {
        v.metrics[PlanMetric::EnergyKcal as usize].value.unwrap()
    }

    #[test]
    fn asignar_mover_intercambiar_copiar() {
        let mut c = setup();
        let a = meal(&mut c, None, "Pollo", 200.0, false); // 330 kcal
        let b = meal(&mut c, None, "Pollo y brócoli", 150.0, true);
        let ea = add(&mut c, MON, 1, a);
        let eb = add(&mut c, TUE, 2, b);
        let p = get_plan(&c, MON, TUE).unwrap();
        assert_eq!(p.slots.len(), 3);
        let e = &p.days[0].entries[0];
        assert_eq!(
            (e.slot_name.as_str(), e.time_hhmm.as_str()),
            ("Comida", "14:00")
        );
        assert!((kcal(&e.values) - 330.0).abs() < 1e-6);
        move_entry(&mut c, ea, TUE, 0).unwrap();
        let r = entry_row(&c, ea).unwrap();
        assert_eq!(
            (r.date.as_str(), r.slot_position, r.time_hhmm.as_str()),
            (TUE, 0, "08:00")
        );
        swap_entries(&mut c, ea, eb).unwrap();
        assert_eq!(entry_row(&c, ea).unwrap().slot_position, 2);
        assert_eq!(entry_row(&c, eb).unwrap().slot_position, 0);
        let copy = copy_entry(&mut c, ea, MON, None).unwrap();
        let dup = duplicate_entry(&mut c, copy).unwrap();
        let p = get_plan(&c, MON, MON).unwrap();
        assert_eq!(p.days[0].entries.len(), 2);
        reorder_slot(&mut c, MON, 2, &[dup, copy]).unwrap();
        assert_eq!(entry_row(&c, dup).unwrap().sort_order, 0);
        update_entry(
            &c,
            dup,
            UpdateEntryInput {
                servings: Some(2.0),
                time_hhmm: None,
                skipped: None,
            },
        )
        .unwrap();
        let p = get_plan(&c, MON, MON).unwrap();
        assert!((p.days[0].totals.rows[0].planned.value.unwrap() - 990.0).abs() < 1e-6);
        remove_entry(&c, dup).unwrap();
        assert!(add_entry(
            &mut c,
            AddEntryInput {
                date: MON.into(),
                slot_position: 3,
                meal_id: a,
                servings: None,
                time_hhmm: None
            }
        )
        .is_err());
    }

    #[test]
    fn completada_bloqueada_y_registro_inmutable() {
        let mut c = setup();
        let a = meal(&mut c, None, "Pollo", 200.0, false);
        let e = add(&mut c, MON, 1, a);
        let log = complete_entry(&mut c, e).unwrap();
        let p = get_plan(&c, MON, MON).unwrap();
        assert_eq!(p.days[0].entries[0].status, EntryStatus::Completed);
        assert!(move_entry(&mut c, e, TUE, 1).is_err());
        assert!(remove_entry(&c, e).is_err());
        // La BD también lo impide.
        assert!(c
            .execute("UPDATE plan_entry SET servings = 3 WHERE id = ?1", [e])
            .is_err());
        assert!(c
            .execute("DELETE FROM plan_entry WHERE id = ?1", [e])
            .is_err());
        assert!(c
            .execute("DELETE FROM meal_log WHERE id = ?1", [log])
            .is_err());
        assert!(c
            .execute("UPDATE meal_log SET servings = 3 WHERE id = ?1", [log])
            .is_err());
        undo_completion(&c, e, Some("me equivoqué".into())).unwrap();
        assert!(c
            .execute("DELETE FROM meal_log_void WHERE log_id = ?1", [log])
            .is_err());
        let logs = list_log(&c, MON, MON).unwrap();
        assert_eq!(logs.len(), 1);
        assert!(logs[0].voided_at.is_some());
        move_entry(&mut c, e, TUE, 1).unwrap();
        assert_eq!(
            get_plan(&c, TUE, TUE).unwrap().days[0].entries[0].status,
            EntryStatus::Planned
        );
    }

    #[test]
    fn editar_comida_no_cambia_completadas() {
        let mut c = setup();
        let a = meal(&mut c, None, "Pollo", 200.0, false);
        let done = add(&mut c, MON, 1, a);
        let planned = add(&mut c, TUE, 1, a);
        complete_entry(&mut c, done).unwrap();
        meal(&mut c, Some(a), "Pollo", 100.0, false); // versión 2
        let p = get_plan(&c, MON, TUE).unwrap();
        let (d, f) = (&p.days[0].entries[0], &p.days[1].entries[0]);
        assert_eq!((d.version_no, d.latest_version_no), (1, 2));
        assert!((kcal(&d.values) - 330.0).abs() < 1e-6);
        assert_eq!(f.version_no, 1);
        let n = use_latest_version(&mut c, planned, Some(MON.into())).unwrap();
        assert_eq!(n, 1);
        let p = get_plan(&c, MON, TUE).unwrap();
        assert_eq!(p.days[0].entries[0].version_no, 1);
        assert_eq!(p.days[1].entries[0].version_no, 2);
        assert!((kcal(&p.days[1].entries[0].values) - 165.0).abs() < 1e-6);
        assert!((kcal(&list_log(&c, MON, MON).unwrap()[0].values) - 330.0).abs() < 1e-6);
    }

    #[test]
    fn reparto_y_regla_de_entrenamiento() {
        let mut c = setup();
        let a = meal(&mut c, None, "Pollo", 200.0, false);
        add(&mut c, MON, 1, a);
        set_day_activities(
            &mut c,
            MON,
            vec![DayActivity {
                activity: Activity::Strength,
                label: None,
            }],
        )
        .unwrap();
        // Sin regla: el objetivo no cambia.
        let p = get_plan(&c, MON, MON).unwrap();
        let carbs = &p.days[0].totals.rows[PlanMetric::CarbsG as usize];
        assert_eq!(carbs.target, Some(250.0));
        assert_eq!(p.days[0].totals.rows[0].state, AllocationState::Under);
        assert_eq!(p.slot_targets[0].unallocated, Some(0.0));
        let mut s = get_settings(&c).unwrap();
        s.training_rules = vec![TrainingRule {
            activity: Activity::Strength,
            energy_delta_kcal: None,
            carbs_delta_g: Some(40.0),
        }];
        save_settings(&c, s).unwrap();
        let p = get_plan(&c, MON, MON).unwrap();
        let carbs = &p.days[0].totals.rows[PlanMetric::CarbsG as usize];
        assert_eq!(
            (carbs.target, carbs.base_target),
            (Some(290.0), Some(250.0))
        );
        // El objetivo guardado de la Fase 1 sigue igual.
        assert_eq!(
            repo::current_targets(&c)
                .unwrap()
                .unwrap()
                .targets
                .values
                .carbs_g,
            Some(250.0)
        );
    }

    #[test]
    fn plantillas_y_dia_recurrente() {
        let mut c = setup();
        let a = meal(&mut c, None, "Pollo", 200.0, false);
        let b = meal(&mut c, None, "Pollo y brócoli", 150.0, true);
        add(&mut c, MON, 0, a);
        add(&mut c, MON, 1, b);
        let day = template_from_plan(
            &mut c,
            "Laborable",
            TemplateKind::Day,
            Some(DayCategory::Workday),
            MON,
        )
        .unwrap();
        let r = apply_template(
            &mut c,
            ApplyTemplateInput {
                template_id: day,
                start_date: TUE.into(),
                weeks: 2,
                weekdays: Some(vec![0, 1, 2, 3, 4]),
                replace: false,
            },
        )
        .unwrap();
        // Desde el martes: 4 días la primera semana + 5 la segunda; el lunes ya no se toca.
        assert_eq!(r.created, 18);
        let week = template_from_plan(&mut c, "Semana", TemplateKind::Week, None, MON).unwrap();
        let t = list_templates(&c).unwrap();
        assert_eq!(t.iter().find(|x| x.id == week).unwrap().entries.len(), 10);
        // Completada intacta al reemplazar.
        let next_mon = "2026-12-21";
        let first = get_plan(&c, next_mon, next_mon).unwrap().days[0].entries[0].id;
        complete_entry(&mut c, first).unwrap();
        let r = apply_template(
            &mut c,
            ApplyTemplateInput {
                template_id: week,
                start_date: next_mon.into(),
                weeks: 1,
                weekdays: None,
                replace: true,
            },
        )
        .unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("completada")));
        let p = get_plan(&c, next_mon, next_mon).unwrap();
        assert!(p.days[0]
            .entries
            .iter()
            .any(|e| e.id == first && e.status == EntryStatus::Completed));
        delete_template(&mut c, day).unwrap();
        assert_eq!(list_templates(&c).unwrap().len(), 1);
    }

    #[test]
    fn generar_semana_excluye_bloqueados_y_es_determinista() {
        let mut c = setup();
        meal(&mut c, None, "Pollo", 200.0, false);
        let b = meal(&mut c, None, "Pollo y brócoli", 150.0, true);
        c.execute(
            "INSERT INTO exclusion_rule (kind, scope, scope_value, created_at) VALUES ('personal', 'food', ?1, '2026-12-10')",
            [BROCCOLI],
        )
        .unwrap();
        let p1 = preview_week(&c, TUE).unwrap();
        let p2 = preview_week(&c, TUE).unwrap();
        assert_eq!(p1, p2);
        assert_eq!(p1.entries.len(), 21);
        assert!(p1.entries.iter().all(|e| e.meal_id != b));
        assert_eq!(apply_preview(&mut c, p1.entries.clone()).unwrap(), 21);
        // El plan cambió: aplicar otra vez se rechaza.
        assert!(apply_preview(&mut c, p1.entries).is_err());
        let s = get_week_summary(&c, MON).unwrap();
        assert_eq!(s.planned_entries, 21);
        assert_eq!(s.effort.distinct_meals, 1);
        assert!(s.notes[0].contains("no compensa"));
        // No se puede asignar a mano una comida con un alimento excluido.
        assert!(add_entry(
            &mut c,
            AddEntryInput {
                date: MON.into(),
                slot_position: 0,
                meal_id: b,
                servings: None,
                time_hhmm: None
            }
        )
        .is_err());
    }
}
