//! Preferencias alimentarias (Fase 5): reglas, exclusiones estrictas, revisión de alérgenos,
//! disponibilidad, despensa, preparación, aprendizaje y sustituciones. SQL parametrizado.
//! Los datos de salud (alergias, restricciones médicas) nunca se registran en logs.
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::calc_repo;
use super::foods_repo::{self, FoodSummary, SearchQuery};
use super::repo::{self, now};
use crate::domain::builder::{actual, MealDraft, TargetMetric};
use crate::domain::composition::{enum_parse, enum_str, Basis};
use crate::domain::engine::meal::{calculate_meal, MealResult};
use crate::domain::engine::quantity::{QuantityInput, QuantityUnit};
use crate::domain::foods::{Allergen, Origin, PreferenceLevel};
use crate::domain::preferences::hints::{review_hint, ReviewHint};
use crate::domain::preferences::learning::{
    self, EventKind, LearningInput, LearningRule, PreferenceEvent, REMOVAL_WINDOW_DAYS,
};
use crate::domain::preferences::substitution::{
    equal_energy_amount, rank_substitutes, NutrientProfile, ScoreBreakdown, SubstituteCandidate,
    UserAttributes,
};
use crate::domain::preferences::{
    check_level_allowed, evaluate, Availability, DataStatus, ExclusionRule, FoodFacts,
    PreferenceContext, PreferenceRule, PrepStyle, RuleScope, Verdict, MAX_VALUE_LEN,
};
use crate::domain::recipes::defs_for_source;
use crate::error::{AppError, AppResult};

pub const MAX_BULK: usize = 500;
const UNCATEGORIZED: &str = "uncategorized";
const MAX_CANDIDATES: usize = 400;

fn bulk_ids(ids: &[String]) -> AppResult<()> {
    if ids.is_empty() || ids.len() > MAX_BULK {
        return Err(AppError::validation(
            "foodIds",
            format!("Selecciona entre 1 y {MAX_BULK} alimentos."),
        ));
    }
    Ok(())
}

fn require_foods(conn: &Connection, ids: &[String]) -> AppResult<()> {
    for id in ids {
        if !repo::food_exists(conn, id)? {
            return Err(AppError::validation("foodIds", "Alimento desconocido."));
        }
    }
    Ok(())
}

fn parse<T: serde::de::DeserializeOwned>(s: String) -> rusqlite::Result<T> {
    enum_parse(&s).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Text,
            format!("valor no válido: {s}").into(),
        )
    })
}

pub fn today(conn: &Connection) -> AppResult<String> {
    Ok(conn.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0))?)
}

// ── Contexto ────────────────────────────────────────────────────────────────

pub fn list_rules(conn: &Connection) -> AppResult<Vec<PreferenceRule>> {
    let mut st = conn.prepare(
        "SELECT scope, scope_value, qualifier, level FROM preference_rule ORDER BY scope, scope_value, qualifier",
    )?;
    let rules = st
        .query_map([], |r| {
            let q: String = r.get(2)?;
            Ok(PreferenceRule {
                scope: parse(r.get(0)?)?,
                value: r.get(1)?,
                qualifier: (!q.is_empty()).then_some(q),
                level: parse(r.get(3)?)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rules)
}

pub fn list_exclusions(conn: &Connection) -> AppResult<Vec<ExclusionRule>> {
    let mut st = conn.prepare(
        "SELECT id, kind, scope, scope_value, note, ends_on FROM exclusion_rule ORDER BY id",
    )?;
    let v = st
        .query_map([], |r| {
            Ok(ExclusionRule {
                id: r.get(0)?,
                kind: parse(r.get(1)?)?,
                scope: parse(r.get(2)?)?,
                value: r.get(3)?,
                note: r.get(4)?,
                ends_on: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn load_context(conn: &Connection) -> AppResult<PreferenceContext> {
    let mut food_levels: HashMap<String, PreferenceLevel> = HashMap::new();
    let mut st = conn.prepare("SELECT food_id, level FROM food_preference")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, parse(r.get(1)?)?)))? {
        let (id, l) = row?;
        food_levels.insert(id, l);
    }
    let mut availability = HashMap::new();
    let mut st = conn.prepare("SELECT food_id, status FROM food_availability")?;
    for row in st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, parse::<Availability>(r.get(1)?)?))
    })? {
        let (id, a) = row?;
        availability.insert(id, a);
    }
    let pantry: HashSet<String> = conn
        .prepare("SELECT food_id FROM pantry_item")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(PreferenceContext {
        restrictions: repo::get_restrictions(conn)?,
        exclusions: list_exclusions(conn)?,
        food_levels,
        rules: list_rules(conn)?,
        availability,
        pantry,
        today: today(conn)?,
    })
}

fn allergens_of(conn: &Connection, id: &str) -> AppResult<Vec<Allergen>> {
    let v: Vec<String> = conn
        .prepare_cached("SELECT allergen FROM food_allergen WHERE food_id = ?1")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(v.iter().filter_map(|a| Allergen::parse(a)).collect())
}

/// Datos de evaluación de un alimento: alérgenos efectivos = propios ∪ concepto ∪ revisión.
pub fn food_facts(conn: &Connection, id: &str) -> AppResult<FoodFacts> {
    type Row = (
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
        Option<String>,
    );
    let row: Row = conn
        .prepare_cached(
            "SELECT COALESCE(f.display_name_es, f.name_es), f.kind, f.concept_id, f.category, f.food_group_id, f.brand, f.preparation_state,
                    f.origin, c.origin, rv.origin, rv.allergens_json, f.source_id, f.source_food_id
             FROM food f LEFT JOIN food c ON c.id = f.concept_id
             LEFT JOIN food_restriction_review rv ON rv.food_id = f.id WHERE f.id = ?1",
        )?
        .query_row([id], |r| {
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
            ))
        })
        .optional()?
        .ok_or_else(|| AppError::validation("foodId", "Alimento desconocido."))?;
    let (
        name,
        kind,
        concept_id,
        category,
        group,
        brand,
        state,
        own_origin,
        c_origin,
        rv_origin,
        rv_json,
        source_id,
        source_food_id,
    ) = row;
    // Lo que el recetario sabe del registro que cita vale en toda la app, no solo en la receta.
    let defs = match &source_food_id {
        Some(fdc) if kind != "concept" => defs_for_source(&source_id, fdc)?,
        _ => &[],
    };
    let mut allergens = allergens_of(conn, id)?;
    let mut related: Vec<String> = Vec::new();
    let mut def_origin: Option<Origin> = None;
    for d in defs {
        allergens.extend(&d.allergens);
        related.extend(d.related_concept_ids.iter().cloned());
        def_origin = def_origin.or(d.origin);
        if let Some(c) = &d.concept_id {
            allergens.extend(allergens_of(conn, c)?);
            related.push(c.clone());
            if def_origin.is_none() {
                def_origin = concept_origin(conn, c)?;
            }
        }
    }
    related.sort();
    related.dedup();
    if let Some(c) = &concept_id {
        allergens.extend(allergens_of(conn, c)?);
    }
    if let Some(j) = &rv_json {
        let names: Vec<String> = serde_json::from_str(j).unwrap_or_default();
        allergens.extend(names.iter().filter_map(|a| Allergen::parse(a)));
    }
    allergens.sort_by_key(|a| a.as_str());
    allergens.dedup();
    let origin = rv_origin
        .as_deref()
        .or((own_origin != "unknown").then_some(own_origin.as_str()))
        .or(c_origin.as_deref())
        .and_then(enum_parse::<Origin>)
        .or(def_origin);
    let data_status = if kind == "concept" {
        DataStatus::Catalog
    } else if rv_origin.is_some() {
        DataStatus::Reviewed
    } else {
        DataStatus::Unverified
    };
    Ok(FoodFacts {
        id: id.to_string(),
        name,
        concept_id,
        related,
        category: (category != UNCATEGORIZED).then_some(category),
        food_group_id: group,
        brand,
        preparation_state: state,
        allergens,
        origin,
        data_status,
    })
}

fn concept_origin(conn: &Connection, id: &str) -> AppResult<Option<Origin>> {
    let o: Option<String> = conn
        .prepare_cached("SELECT origin FROM food WHERE id = ?1")?
        .query_row([id], |r| r.get(0))
        .optional()?;
    Ok(o.as_deref().and_then(enum_parse::<Origin>))
}

pub fn verdict(conn: &Connection, ctx: &PreferenceContext, id: &str) -> AppResult<Verdict> {
    Ok(evaluate(&food_facts(conn, id)?, ctx))
}

/// Comprueba que ningún alimento esté bloqueado por alergia para un nivel Favorito/Preferido/Neutral.
pub fn check_levels_allowed(
    conn: &Connection,
    ids: &[String],
    level: PreferenceLevel,
) -> AppResult<()> {
    let ctx = load_context(conn)?;
    for id in ids {
        let f = food_facts(conn, id)?;
        check_level_allowed(&f, &evaluate(&f, &ctx), level)?;
    }
    Ok(())
}

// ── Vistas ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceFoodView {
    #[serde(flatten)]
    pub food: FoodSummary,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockedFilter {
    /// Todos (bloqueados incluidos).
    #[default]
    Show,
    Hide,
    Only,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListFilter {
    Favorites,
    Preferred,
    Disliked,
    ExcludedFoods,
    Pantry,
    Unavailable,
    Always,
    Reviewed,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PreferenceSearch {
    #[serde(flatten)]
    pub search: SearchQuery,
    pub blocked: BlockedFilter,
    /// Ordena la página por preferencia y disponibilidad (constructor).
    pub rank: bool,
    /// Lista directa por estado guardado (ignora el texto).
    pub list: Option<ListFilter>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencePage {
    pub items: Vec<PreferenceFoodView>,
    pub has_more: bool,
}

fn view(conn: &Connection, ctx: &PreferenceContext, id: &str) -> AppResult<PreferenceFoodView> {
    Ok(PreferenceFoodView {
        food: foods_repo::summary(conn, id)?,
        verdict: verdict(conn, ctx, id)?,
    })
}

fn listed_ids(conn: &Connection, f: ListFilter) -> AppResult<Vec<String>> {
    let sql = match f {
        ListFilter::Favorites => "SELECT food_id FROM food_preference WHERE level = 'love'",
        ListFilter::Preferred => "SELECT food_id FROM food_preference WHERE level = 'like'",
        ListFilter::Disliked => "SELECT food_id FROM food_preference WHERE level = 'dislike'",
        ListFilter::ExcludedFoods => {
            "SELECT DISTINCT scope_value FROM exclusion_rule WHERE scope = 'food'
             UNION SELECT food_id FROM food_allergy WHERE food_id IS NOT NULL"
        }
        ListFilter::Pantry => "SELECT food_id FROM pantry_item",
        ListFilter::Unavailable => {
            "SELECT food_id FROM food_availability WHERE status = 'unavailable'"
        }
        ListFilter::Always => "SELECT food_id FROM food_availability WHERE status = 'always'",
        ListFilter::Reviewed => "SELECT food_id FROM food_restriction_review",
    };
    let mut ids: Vec<String> = conn
        .prepare(sql)?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.retain(|id| repo::food_exists(conn, id).unwrap_or(false));
    ids.sort();
    Ok(ids)
}

/// Búsqueda con el veredicto de preferencias de cada resultado. Con `blocked = hide/only` se
/// filtra en Rust y se piden más páginas hasta llenar el límite (máx. 10 páginas).
pub fn search(conn: &Connection, q: &PreferenceSearch) -> AppResult<PreferencePage> {
    let ctx = load_context(conn)?;
    let limit = q.search.limit.unwrap_or(50).clamp(1, 200) as usize;
    if let Some(f) = q.list {
        let ids = listed_ids(conn, f)?;
        let start = (q.search.offset as usize).min(ids.len());
        let end = (start + limit).min(ids.len());
        let items = ids[start..end]
            .iter()
            .map(|id| view(conn, &ctx, id))
            .collect::<AppResult<Vec<_>>>()?;
        return Ok(PreferencePage {
            items,
            has_more: end < ids.len(),
        });
    }
    let mut sq = q.search.clone();
    let mut items = Vec::new();
    let mut has_more;
    let mut pages = 0;
    loop {
        let page = foods_repo::search(conn, &sq)?;
        has_more = page.has_more;
        for s in page.items {
            let v = verdict(conn, &ctx, &s.id)?;
            let keep = match q.blocked {
                BlockedFilter::Show => true,
                BlockedFilter::Hide => v.allowed,
                BlockedFilter::Only => !v.allowed,
            };
            if keep && items.len() < limit {
                items.push(PreferenceFoodView {
                    food: s,
                    verdict: v,
                });
            }
        }
        pages += 1;
        if q.blocked == BlockedFilter::Show || items.len() >= limit || !has_more || pages >= 10 {
            break;
        }
        sq.offset += sq.limit.unwrap_or(50).clamp(1, 200);
    }
    if q.rank {
        use crate::domain::preferences::ranking::{availability_score, level_score};
        let score = |v: &Verdict| {
            (v.allowed as u8 as f64) * 10.0
                + 0.6 * level_score(v.level)
                + 0.4 * availability_score(v)
        };
        items.sort_by(|a, b| score(&b.verdict).total_cmp(&score(&a.verdict)));
    }
    Ok(PreferencePage { items, has_more })
}

pub fn verdicts(conn: &Connection, ids: &[String]) -> AppResult<Vec<PreferenceFoodView>> {
    if ids.len() > MAX_BULK {
        return Err(AppError::validation("foodIds", "Demasiados alimentos."));
    }
    let ctx = load_context(conn)?;
    ids.iter().map(|id| view(conn, &ctx, id)).collect()
}

/// Rechaza un plato con algún ingrediente bloqueado por una exclusión estricta.
pub fn ensure_allowed(conn: &Connection, food_ids: &[&str]) -> AppResult<()> {
    let ctx = load_context(conn)?;
    for (k, id) in food_ids.iter().enumerate() {
        let f = food_facts(conn, id)?;
        let v = evaluate(&f, &ctx);
        if !v.allowed {
            let why = v
                .blocks
                .iter()
                .map(|b| b.message.as_str())
                .collect::<Vec<_>>()
                .join("; ");
            return Err(AppError::validation(
                format!("ingredients.{k}.foodId"),
                format!("«{}» no está permitido: {why}.", f.name),
            ));
        }
    }
    Ok(())
}

// ── Edición ─────────────────────────────────────────────────────────────────

/// Nivel para varios alimentos en una operación atómica. «Excluido» crea exclusiones personales.
pub fn set_food_levels(
    conn: &mut Connection,
    ids: &[String],
    level: PreferenceLevel,
) -> AppResult<()> {
    bulk_ids(ids)?;
    require_foods(conn, ids)?;
    check_levels_allowed(conn, ids, level)?;
    let tx = conn.transaction()?;
    for id in ids {
        repo::set_preference(&tx, id, level)?;
    }
    tx.commit()?;
    Ok(())
}

fn clean_rule(mut r: PreferenceRule) -> AppResult<PreferenceRule> {
    r.value = r.value.trim().to_string();
    if r.value.is_empty() || r.value.chars().count() > MAX_VALUE_LEN {
        return Err(AppError::validation(
            "value",
            "Valor de la regla no válido.",
        ));
    }
    if r.level == PreferenceLevel::Exclude {
        return Err(AppError::validation(
            "level",
            "Para excluir usa una exclusión estricta.",
        ));
    }
    match r.scope {
        RuleScope::FoodPreparation => {
            let q = r.qualifier.as_deref().unwrap_or("");
            if enum_parse::<crate::domain::composition::PreparationState>(q).is_none() {
                return Err(AppError::validation(
                    "qualifier",
                    "Indica el estado de preparación.",
                ));
            }
        }
        RuleScope::Preparation => {
            if enum_parse::<PrepStyle>(&r.value).is_none() {
                return Err(AppError::validation(
                    "value",
                    "Estilo de preparación desconocido.",
                ));
            }
            r.qualifier = None;
        }
        _ => r.qualifier = None,
    }
    Ok(r)
}

pub fn set_rule(conn: &Connection, rule: PreferenceRule) -> AppResult<Vec<PreferenceRule>> {
    let r = clean_rule(rule)?;
    if r.scope == RuleScope::FoodPreparation {
        require_foods(conn, std::slice::from_ref(&r.value))?;
    }
    conn.execute(
        "INSERT INTO preference_rule (scope, scope_value, qualifier, level, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT (scope, scope_value, qualifier) DO UPDATE SET level = excluded.level, updated_at = excluded.updated_at",
        params![
            enum_str(r.scope),
            r.value,
            r.qualifier.unwrap_or_default(),
            enum_str(r.level),
            now(conn)?
        ],
    )?;
    list_rules(conn)
}

pub fn delete_rule(
    conn: &Connection,
    scope: RuleScope,
    value: &str,
    qualifier: Option<&str>,
) -> AppResult<Vec<PreferenceRule>> {
    conn.execute(
        "DELETE FROM preference_rule WHERE scope = ?1 AND scope_value = ?2 AND qualifier = ?3",
        params![enum_str(scope), value, qualifier.unwrap_or("")],
    )?;
    list_rules(conn)
}

/// Añade exclusiones estrictas en una operación atómica (edición masiva).
pub fn add_exclusions(
    conn: &mut Connection,
    rules: Vec<ExclusionRule>,
) -> AppResult<Vec<ExclusionRule>> {
    if rules.is_empty() || rules.len() > MAX_BULK {
        return Err(AppError::validation(
            "exclusions",
            format!("Entre 1 y {MAX_BULK} exclusiones."),
        ));
    }
    let rules = rules
        .into_iter()
        .map(ExclusionRule::validated)
        .collect::<AppResult<Vec<_>>>()?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for r in &rules {
        if r.scope == crate::domain::preferences::ExclusionScope::Food
            && !repo::food_exists(&tx, &r.value)?
        {
            return Err(AppError::validation("value", "Alimento desconocido."));
        }
        tx.execute(
            "INSERT INTO exclusion_rule (kind, scope, scope_value, note, ends_on, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (kind, scope, scope_value) DO UPDATE SET note = excluded.note, ends_on = excluded.ends_on",
            params![enum_str(r.kind), enum_str(r.scope), r.value, r.note, r.ends_on, at],
        )?;
        if r.scope == crate::domain::preferences::ExclusionScope::Food {
            // Una exclusión estricta deja sin sentido Favorito/Preferido: se retira esa preferencia.
            tx.execute(
                "DELETE FROM food_preference WHERE food_id = ?1 AND level IN ('love', 'like')",
                [&r.value],
            )?;
        }
    }
    tx.commit()?;
    list_exclusions(conn)
}

/// Quitar una exclusión estricta es siempre una acción manual del usuario.
pub fn remove_exclusion(conn: &Connection, id: i64) -> AppResult<Vec<ExclusionRule>> {
    conn.execute("DELETE FROM exclusion_rule WHERE id = ?1", [id])?;
    list_exclusions(conn)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestrictionReview {
    pub food_ids: Vec<String>,
    pub origin: Origin,
    pub allergens: Vec<Allergen>,
}

pub fn review_foods(conn: &mut Connection, r: RestrictionReview) -> AppResult<()> {
    bulk_ids(&r.food_ids)?;
    require_foods(conn, &r.food_ids)?;
    let mut allergens: Vec<String> = r.allergens.iter().map(|a| a.as_str()).collect();
    allergens.sort();
    allergens.dedup();
    let json = serde_json::to_string(&allergens).map_err(|e| AppError::State(e.to_string()))?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for id in &r.food_ids {
        tx.execute(
            "INSERT INTO food_restriction_review (food_id, origin, allergens_json, reviewed_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (food_id) DO UPDATE SET origin = excluded.origin, allergens_json = excluded.allergens_json, reviewed_at = excluded.reviewed_at",
            params![id, enum_str(r.origin), json, at],
        )?;
    }
    tx.commit()?;
    Ok(())
}

pub fn clear_review(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute(
        "DELETE FROM food_restriction_review WHERE food_id = ?1",
        [id],
    )?;
    Ok(())
}

/// Nombre (en inglés) del grupo de la fuente, usado para proponer alérgenos probables.
pub fn group_name_of(conn: &Connection, id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT g.name FROM food f JOIN food_group g ON g.id = f.food_group_id WHERE f.id = ?1",
        )?
        .query_row([id], |r| r.get(0))
        .optional()?)
}

pub fn get_review_hint(conn: &Connection, id: &str) -> AppResult<ReviewHint> {
    let (concept, group): (Option<String>, Option<String>) = conn
        .query_row(
            "SELECT f.concept_id, g.name FROM food f LEFT JOIN food_group g ON g.id = f.food_group_id WHERE f.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("foodId", "Alimento desconocido."))?;
    let concept_data = match &concept {
        Some(c) => {
            let (name, origin): (String, String) =
                conn.query_row("SELECT name_es, origin FROM food WHERE id = ?1", [c], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })?;
            enum_parse::<Origin>(&origin)
                .map(|o| (name, o, allergens_of(conn, c).unwrap_or_default()))
        }
        None => None,
    };
    Ok(review_hint(
        concept_data
            .as_ref()
            .map(|(n, o, a)| (n.as_str(), *o, a.as_slice())),
        group.as_deref(),
    ))
}

pub fn set_availability(
    conn: &mut Connection,
    ids: &[String],
    status: Option<Availability>,
) -> AppResult<()> {
    bulk_ids(ids)?;
    require_foods(conn, ids)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for id in ids {
        match status {
            Some(s) => tx.execute(
                "INSERT INTO food_availability (food_id, status, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (food_id) DO UPDATE SET status = excluded.status, updated_at = excluded.updated_at",
                params![id, enum_str(s), at],
            )?,
            None => tx.execute("DELETE FROM food_availability WHERE food_id = ?1", [id])?,
        };
    }
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PantryItem {
    pub food_id: String,
    #[serde(default)]
    pub quantity_g: Option<f64>,
    #[serde(default)]
    pub note: Option<String>,
}

pub fn upsert_pantry(conn: &mut Connection, items: Vec<PantryItem>) -> AppResult<()> {
    let ids: Vec<String> = items.iter().map(|i| i.food_id.clone()).collect();
    bulk_ids(&ids)?;
    require_foods(conn, &ids)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for i in items {
        if i.quantity_g.is_some_and(|q| !q.is_finite() || q <= 0.0) {
            return Err(AppError::validation(
                "quantityG",
                "La cantidad debe ser mayor que 0.",
            ));
        }
        let note = i
            .note
            .map(|n| n.trim().chars().take(200).collect::<String>())
            .filter(|n| !n.is_empty());
        let old: Option<f64> = tx
            .query_row(
                "SELECT quantity_g FROM pantry_item WHERE food_id = ?1",
                [&i.food_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        tx.execute(
            "INSERT INTO pantry_item (food_id, quantity_g, note, added_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (food_id) DO UPDATE SET quantity_g = excluded.quantity_g, note = excluded.note",
            params![i.food_id, i.quantity_g, note, at],
        )?;
        // Historial de despensa (Fase 8): un ajuste manual de cantidad queda anotado.
        let delta = i.quantity_g.unwrap_or(0.0) - old.unwrap_or(0.0);
        if delta.abs() > 1e-9 && (i.quantity_g.is_some() || old.is_some()) {
            tx.execute(
                "INSERT INTO pantry_movement (food_id, delta_g, kind, created_at) VALUES (?1, ?2, 'adjust', ?3)",
                params![i.food_id, delta, at],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

pub fn remove_pantry(conn: &mut Connection, ids: &[String]) -> AppResult<()> {
    bulk_ids(ids)?;
    let tx = conn.transaction()?;
    for id in ids {
        tx.execute("DELETE FROM pantry_item WHERE food_id = ?1", [id])?;
    }
    tx.commit()?;
    Ok(())
}

pub fn list_pantry(conn: &Connection) -> AppResult<Vec<PantryItem>> {
    let v = conn
        .prepare(
            "SELECT food_id, quantity_g, note FROM pantry_item ORDER BY added_at DESC, food_id",
        )?
        .query_map([], |r| {
            Ok(PantryItem {
                food_id: r.get(0)?,
                quantity_g: r.get(1)?,
                note: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn get_attributes(conn: &Connection, id: &str) -> AppResult<UserAttributes> {
    Ok(conn
        .prepare_cached(
            "SELECT price_per_kg, prep_minutes FROM food_user_attribute WHERE food_id = ?1",
        )?
        .query_row([id], |r| {
            Ok(UserAttributes {
                price_per_kg: r.get(0)?,
                prep_minutes: r.get(1)?,
            })
        })
        .optional()?
        .unwrap_or_default())
}

pub fn set_attributes(conn: &Connection, id: &str, a: UserAttributes) -> AppResult<UserAttributes> {
    require_foods(conn, &[id.to_string()])?;
    if a.price_per_kg
        .is_some_and(|p| !p.is_finite() || p <= 0.0 || p > 10_000.0)
    {
        return Err(AppError::validation("pricePerKg", "Precio no válido."));
    }
    if a.prep_minutes.is_some_and(|m| m > 600) {
        return Err(AppError::validation(
            "prepMinutes",
            "Tiempo entre 0 y 600 min.",
        ));
    }
    if a.price_per_kg.is_none() && a.prep_minutes.is_none() {
        conn.execute("DELETE FROM food_user_attribute WHERE food_id = ?1", [id])?;
    } else {
        conn.execute(
            "INSERT INTO food_user_attribute (food_id, price_per_kg, prep_minutes, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (food_id) DO UPDATE SET price_per_kg = excluded.price_per_kg, prep_minutes = excluded.prep_minutes, updated_at = excluded.updated_at",
            params![id, a.price_per_kg, a.prep_minutes, now(conn)?],
        )?;
    }
    get_attributes(conn, id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Complexity {
    Simple,
    Moderate,
    Elaborate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Texture {
    Crunchy,
    Crispy,
    Creamy,
    Soft,
    Smooth,
    Chewy,
    Juicy,
    Tender,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepSettings {
    pub max_complexity: Option<Complexity>,
    pub textures: Vec<Texture>,
}

pub fn get_prep_settings(conn: &Connection) -> AppResult<PrepSettings> {
    let row: Option<(Option<String>, String)> = conn
        .query_row(
            "SELECT max_complexity, textures_json FROM prep_settings WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(match row {
        Some((c, t)) => PrepSettings {
            max_complexity: c.as_deref().and_then(enum_parse),
            textures: serde_json::from_str(&t).unwrap_or_default(),
        },
        None => PrepSettings {
            max_complexity: None,
            textures: vec![],
        },
    })
}

pub fn save_prep_settings(conn: &Connection, mut s: PrepSettings) -> AppResult<PrepSettings> {
    s.textures.sort();
    s.textures.dedup();
    let json = serde_json::to_string(&s.textures).map_err(|e| AppError::State(e.to_string()))?;
    conn.execute(
        "INSERT INTO prep_settings (id, max_complexity, textures_json, updated_at) VALUES (1, ?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET max_complexity = excluded.max_complexity, textures_json = excluded.textures_json, updated_at = excluded.updated_at",
        params![s.max_complexity.map(enum_str), json, now(conn)?],
    )?;
    get_prep_settings(conn)
}

// ── Resumen del gestor ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceOverview {
    pub rules: Vec<PreferenceRule>,
    pub exclusions: Vec<ExclusionRule>,
    pub restrictions: crate::domain::foods::Restrictions,
    pub pantry: Vec<PantryItem>,
    pub prep: PrepSettings,
    pub learning_enabled: bool,
    pub pending_suggestions: i64,
    /// ¿Hay restricciones que exigen revisar los registros importados (opción A)?
    pub needs_review: bool,
    pub today: String,
}

pub fn overview(conn: &Connection) -> AppResult<PreferenceOverview> {
    let ctx = load_context(conn)?;
    Ok(PreferenceOverview {
        needs_review: crate::domain::preferences::needs_verified_data(&ctx),
        rules: ctx.rules,
        exclusions: ctx.exclusions,
        restrictions: ctx.restrictions,
        pantry: list_pantry(conn)?,
        prep: get_prep_settings(conn)?,
        learning_enabled: learning_enabled(conn)?,
        pending_suggestions: conn.query_row(
            "SELECT COUNT(*) FROM preference_suggestion WHERE status = 'pending'",
            [],
            |r| r.get(0),
        )?,
        today: ctx.today,
    })
}

// ── Aprendizaje ─────────────────────────────────────────────────────────────

pub fn learning_enabled(conn: &Connection) -> AppResult<bool> {
    Ok(conn
        .query_row(
            "SELECT enabled FROM learning_settings WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(true))
}

pub fn set_learning_enabled(conn: &Connection, enabled: bool) -> AppResult<bool> {
    conn.execute(
        "INSERT INTO learning_settings (id, enabled) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled",
        [enabled],
    )?;
    learning_enabled(conn)
}

/// Borra el historial de acciones y las sugerencias pendientes (las preferencias no cambian).
pub fn clear_learning(conn: &mut Connection) -> AppResult<()> {
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM preference_event", [])?;
    tx.execute(
        "DELETE FROM preference_suggestion WHERE status = 'pending'",
        [],
    )?;
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    pub kind: EventKind,
    pub food_id: String,
    #[serde(default)]
    pub other_food_id: Option<String>,
}

fn insert_event(
    tx: &Transaction,
    kind: EventKind,
    food: Option<&str>,
    other: Option<&str>,
    meal: Option<i64>,
    at: &str,
) -> AppResult<()> {
    tx.execute(
        "INSERT INTO preference_event (kind, food_id, other_food_id, meal_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![enum_str(kind), food, other, meal, at],
    )?;
    Ok(())
}

/// Acción del constructor (quitar o sustituir un alimento). No hace nada si el aprendizaje está
/// desactivado.
pub fn record_event(conn: &mut Connection, e: EventInput) -> AppResult<()> {
    if !matches!(e.kind, EventKind::FoodRemoved | EventKind::FoodReplaced) {
        return Err(AppError::validation("kind", "Acción no admitida."));
    }
    if !learning_enabled(conn)? {
        return Ok(());
    }
    let mut ids = vec![e.food_id.clone()];
    ids.extend(e.other_food_id.clone());
    require_foods(conn, &ids)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    insert_event(
        &tx,
        e.kind,
        Some(&e.food_id),
        e.other_food_id.as_deref(),
        None,
        &at,
    )?;
    tx.commit()?;
    refresh_suggestions(conn)
}

/// Comida guardada, repetida o marcada «no me gustó»: un evento por alimento distinto.
pub fn record_meal_event(conn: &mut Connection, kind: EventKind, meal_id: i64) -> AppResult<()> {
    if !learning_enabled(conn)? {
        return Ok(());
    }
    let foods: Vec<String> = conn
        .prepare(
            "SELECT DISTINCT i.food_id FROM meal_ingredient i
             WHERE i.version_id = (SELECT MAX(id) FROM meal_version WHERE meal_id = ?1)",
        )?
        .query_map([meal_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for f in &foods {
        insert_event(&tx, kind, Some(f), None, Some(meal_id), &at)?;
    }
    tx.commit()?;
    refresh_suggestions(conn)
}

fn refresh_suggestions(conn: &mut Connection) -> AppResult<()> {
    let events: Vec<PreferenceEvent> = conn
        .prepare("SELECT kind, food_id, other_food_id, meal_id, created_at FROM preference_event ORDER BY id")?
        .query_map([], |r| {
            Ok(PreferenceEvent {
                kind: parse(r.get(0)?)?,
                food_id: r.get(1)?,
                other_food_id: r.get(2)?,
                meal_id: r.get(3)?,
                created_at: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let since: String = conn.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now', ?1)",
        [format!("-{REMOVAL_WINDOW_DAYS} days")],
        |r| r.get(0),
    )?;
    let ctx = load_context(conn)?;
    let mut ids: HashSet<String> = HashSet::new();
    for e in &events {
        ids.extend(e.food_id.clone());
        ids.extend(e.other_food_id.clone());
    }
    let mut blocked = HashSet::new();
    let mut current = HashMap::new();
    for id in &ids {
        let v = verdict(conn, &ctx, id)?;
        if !v.allowed {
            blocked.insert(id.clone());
        }
        current.insert(id.clone(), v.level);
    }
    let already: HashSet<(String, LearningRule)> = conn
        .prepare("SELECT food_id, rule FROM preference_suggestion")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, parse(r.get(1)?)?)))?
        .collect::<Result<_, _>>()?;
    let drafts = learning::suggest(&LearningInput {
        events: &events,
        removal_since: &since,
        current: &current,
        strictly_blocked: &blocked,
        already: &already,
    });
    let at = now(conn)?;
    let tx = conn.transaction()?;
    for d in drafts {
        tx.execute(
            "INSERT OR IGNORE INTO preference_suggestion (food_id, proposed_level, rule, reason, evidence, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![d.food_id, enum_str(d.proposed_level), enum_str(d.rule), d.reason, d.evidence as i64, at],
        )?;
    }
    tx.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionView {
    pub id: i64,
    pub food: FoodSummary,
    pub current_level: PreferenceLevel,
    pub proposed_level: PreferenceLevel,
    pub reason: String,
    pub evidence: i64,
    pub created_at: String,
}

pub fn list_suggestions(conn: &Connection) -> AppResult<Vec<SuggestionView>> {
    let ctx = load_context(conn)?;
    let rows: Vec<(i64, String, String, String, i64, String)> = conn
        .prepare(
            "SELECT id, food_id, proposed_level, reason, evidence, created_at FROM preference_suggestion
             WHERE status = 'pending' ORDER BY id",
        )?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, food_id, level, reason, evidence, created_at)| {
            Ok(SuggestionView {
                id,
                current_level: verdict(conn, &ctx, &food_id)?.level,
                food: foods_repo::summary(conn, &food_id)?,
                proposed_level: enum_parse(&level).unwrap_or(PreferenceLevel::Neutral),
                reason,
                evidence,
                created_at,
            })
        })
        .collect()
}

/// Aceptar aplica la preferencia propuesta (con las mismas comprobaciones que a mano).
pub fn decide_suggestion(conn: &mut Connection, id: i64, accept: bool) -> AppResult<()> {
    let (food_id, level): (String, String) = conn
        .query_row(
            "SELECT food_id, proposed_level FROM preference_suggestion WHERE id = ?1 AND status = 'pending'",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Sugerencia no encontrada."))?;
    let level: PreferenceLevel = enum_parse(&level).unwrap_or(PreferenceLevel::Neutral);
    if accept {
        check_levels_allowed(conn, std::slice::from_ref(&food_id), level)?;
    }
    let at = now(conn)?;
    let tx = conn.transaction()?;
    if accept {
        repo::set_preference(&tx, &food_id, level)?;
    }
    tx.execute(
        "UPDATE preference_suggestion SET status = ?2, decided_at = ?3 WHERE id = ?1",
        params![id, if accept { "accepted" } else { "rejected" }, at],
    )?;
    tx.commit()?;
    Ok(())
}

// ── Sustituciones ───────────────────────────────────────────────────────────

const PROFILE_SQL: &str = "
  SELECT f.id, ne.value, np.value, COALESCE(nca.value, ncl.value, nct.value), nfa.value, nfi.value, f.basis
  FROM food f
  JOIN food_nutrient ne ON ne.food_id = f.id AND ne.nutrient_code = 'energy_kcal' AND ne.value IS NOT NULL
  JOIN food_nutrient np ON np.food_id = f.id AND np.nutrient_code = 'protein' AND np.value IS NOT NULL
  JOIN food_nutrient nfa ON nfa.food_id = f.id AND nfa.nutrient_code = 'fat_total' AND nfa.value IS NOT NULL
  LEFT JOIN food_nutrient nca ON nca.food_id = f.id AND nca.nutrient_code = 'carbohydrate_available'
  LEFT JOIN food_nutrient ncl ON ncl.food_id = f.id AND ncl.nutrient_code = 'carbohydrate_label'
  LEFT JOIN food_nutrient nct ON nct.food_id = f.id AND nct.nutrient_code = 'carbohydrate_total'
  LEFT JOIN food_nutrient nfi ON nfi.food_id = f.id AND nfi.nutrient_code = 'fiber'";

type ProfileRow = (String, NutrientProfile, Basis);

fn profile_row(r: &rusqlite::Row) -> rusqlite::Result<Option<ProfileRow>> {
    let carb: Option<f64> = r.get(3)?;
    let basis: String = r.get(6)?;
    Ok(carb.map(|c| {
        (
            r.get::<_, String>(0).unwrap_or_default(),
            NutrientProfile {
                energy_kcal: r.get(1).unwrap_or(0.0),
                protein: r.get(2).unwrap_or(0.0),
                carbohydrate: c,
                fat: r.get(4).unwrap_or(0.0),
                fiber: r.get(5).unwrap_or(None),
            },
            enum_parse(&basis).unwrap_or(Basis::Per100g),
        )
    }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricDelta {
    pub metric: TargetMetric,
    pub before: Option<f64>,
    pub after: Option<f64>,
    pub diff: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroPct {
    pub protein: Option<f64>,
    pub carbohydrate: Option<f64>,
    pub fat: Option<f64>,
}

fn macro_pct(r: &MealResult) -> MacroPct {
    MacroPct {
        protein: r.energy.protein.pct_of_macro_energy,
        carbohydrate: r.energy.carbohydrate.pct_of_macro_energy,
        fat: r.energy.fat.pct_of_macro_energy,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Consequence {
    /// Cantidad del sustituto (g o ml de porción comestible del registro sustituto).
    pub amount: f64,
    pub unit: QuantityUnit,
    /// Diferencias por ración del plato (después − antes), calculadas por el motor.
    pub deltas: Vec<MetricDelta>,
    pub macro_pct_before: MacroPct,
    pub macro_pct_after: MacroPct,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubstitutionView {
    pub food: FoodSummary,
    pub verdict: Verdict,
    pub score: ScoreBreakdown,
    pub profile: NutrientProfile,
    pub attributes: UserAttributes,
    pub same_amount: Consequence,
    pub equal_energy: Option<Consequence>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubstitutionResult {
    pub original: FoodSummary,
    pub original_profile: Option<NutrientProfile>,
    /// Cantidad comestible tal como se pesó del ingrediente original.
    pub original_amount: f64,
    pub alternatives: Vec<SubstitutionView>,
}

const METRICS: [TargetMetric; 5] = [
    TargetMetric::EnergyKcal,
    TargetMetric::ProteinG,
    TargetMetric::CarbohydrateG,
    TargetMetric::FatG,
    TargetMetric::FiberG,
];

fn consequence(
    conn: &Connection,
    draft: &MealDraft,
    before: &MealResult,
    position: usize,
    food_id: &str,
    amount: f64,
    basis: Basis,
) -> AppResult<Consequence> {
    let mut d = draft.clone();
    let unit = if basis == Basis::Per100ml {
        QuantityUnit::Ml
    } else {
        QuantityUnit::G
    };
    let ing = &mut d.ingredients[position];
    ing.food_id = food_id.to_string();
    ing.quantity = QuantityInput {
        unit,
        ..QuantityInput::grams(amount)
    };
    ing.locked = false;
    let input = d.calc_input();
    let foods = calc_repo::load_index(conn, input.ingredients.iter().map(|i| i.food_id.as_str()))?;
    let after = calculate_meal(&input, &foods)?;
    let deltas = METRICS
        .iter()
        .map(|m| {
            let (b, _) = actual(before, *m);
            let (a, _) = actual(&after, *m);
            MetricDelta {
                metric: *m,
                before: b,
                after: a,
                diff: a.zip(b).map(|(a, b)| a - b),
            }
        })
        .collect();
    Ok(Consequence {
        amount,
        unit,
        deltas,
        macro_pct_before: macro_pct(before),
        macro_pct_after: macro_pct(&after),
    })
}

/// Alternativas para el ingrediente `position` del borrador, con consecuencias calculadas por el
/// motor. No modifica el borrador: aplicar es una acción explícita del usuario.
pub fn suggest_substitutions(
    conn: &Connection,
    draft: &MealDraft,
    position: usize,
    limit: usize,
) -> AppResult<SubstitutionResult> {
    draft.validate()?;
    let ing = draft
        .ingredients
        .get(position)
        .ok_or_else(|| AppError::validation("position", "Ingrediente no encontrado."))?;
    let input = draft.calc_input();
    let index = calc_repo::load_index(conn, input.ingredients.iter().map(|i| i.food_id.as_str()))?;
    let before = calculate_meal(&input, &index)?;
    let orig_res = &before.ingredients[position];
    let original_amount = orig_res.edible_as_weighed;
    let original_kcal = orig_res.value("energy_kcal");
    let orig_id = ing.food_id.as_str();
    let original_profile = conn
        .prepare_cached(&format!("{PROFILE_SQL} WHERE f.id = ?1"))?
        .query_row([orig_id], profile_row)
        .optional()?
        .flatten()
        .map(|(_, p, _)| p);
    let Some(orig_profile) = original_profile else {
        return Ok(SubstitutionResult {
            original: foods_repo::summary(conn, orig_id)?,
            original_profile: None,
            original_amount,
            alternatives: vec![],
        });
    };
    let facts = food_facts(conn, orig_id)?;
    let cat = facts.category.clone().unwrap_or_default();
    let group = facts.food_group_id.clone().unwrap_or_default();
    let sql = format!(
        "{PROFILE_SQL}
         WHERE f.kind <> 'concept' AND f.superseded_by_food_id IS NULL AND f.id <> ?1
           AND COALESCE(nca.value, ncl.value, nct.value) IS NOT NULL
           AND (f.food_group_id = ?2 OR (f.category = ?3 AND ?3 <> '')
                OR f.id IN (SELECT food_id FROM food_preference WHERE level IN ('love', 'like'))
                OR f.id IN (SELECT food_id FROM pantry_item)
                OR f.id IN (SELECT food_id FROM food_availability WHERE status IN ('always', 'usually'))
                OR (abs(np.value - ?4) <= 8 AND abs(COALESCE(nca.value, ncl.value, nct.value) - ?5) <= 12
                    AND abs(nfa.value - ?6) <= 8))
         ORDER BY abs(np.value - ?4) + abs(COALESCE(nca.value, ncl.value, nct.value) - ?5)
                  + abs(nfa.value - ?6) + abs(ne.value - ?7) / 10.0
         LIMIT {MAX_CANDIDATES}"
    );
    let rows: Vec<ProfileRow> = conn
        .prepare(&sql)?
        .query_map(
            params_from_iter([
                rusqlite::types::Value::Text(orig_id.to_string()),
                rusqlite::types::Value::Text(group),
                rusqlite::types::Value::Text(cat),
                rusqlite::types::Value::Real(orig_profile.protein),
                rusqlite::types::Value::Real(orig_profile.carbohydrate),
                rusqlite::types::Value::Real(orig_profile.fat),
                rusqlite::types::Value::Real(orig_profile.energy_kcal),
            ]),
            profile_row,
        )?
        .filter_map(|r| r.transpose())
        .collect::<Result<_, _>>()?;
    let ctx = load_context(conn)?;
    let mut bases: HashMap<String, Basis> = HashMap::new();
    let mut candidates = Vec::with_capacity(rows.len());
    for (id, profile, basis) in rows {
        bases.insert(id.clone(), basis);
        candidates.push(SubstituteCandidate {
            facts: food_facts(conn, &id)?,
            profile,
            attrs: get_attributes(conn, &id)?,
        });
    }
    let original = SubstituteCandidate {
        facts,
        profile: orig_profile,
        attrs: get_attributes(conn, orig_id)?,
    };
    let ranked = rank_substitutes(&original, candidates, &ctx, limit.clamp(1, 30));
    let mut alternatives = Vec::new();
    for r in ranked {
        let id = r.candidate.facts.id.clone();
        let basis = bases.get(&id).copied().unwrap_or(Basis::Per100g);
        let Ok(same_amount) =
            consequence(conn, draft, &before, position, &id, original_amount, basis)
        else {
            continue;
        };
        let equal_energy = original_kcal
            .and_then(|k| equal_energy_amount(k, &r.candidate.profile))
            .and_then(|g| consequence(conn, draft, &before, position, &id, g, basis).ok());
        alternatives.push(SubstitutionView {
            food: foods_repo::summary(conn, &id)?,
            verdict: r.verdict,
            score: r.score,
            profile: r.candidate.profile,
            attributes: r.candidate.attrs,
            same_amount,
            equal_energy,
        });
    }
    Ok(SubstitutionResult {
        original: foods_repo::summary(conn, orig_id)?,
        original_profile: Some(orig_profile),
        original_amount,
        alternatives,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
    use crate::db::open_in_memory;
    use crate::domain::builder::{BuilderIngredient, PlateFormat};
    use crate::domain::foods::{BlockKind, DietaryPattern, Restrictions};
    use crate::domain::preferences::{ExclusionKind, ExclusionScope};
    use crate::import::{self, ImportFormat};

    /// Valores reales de USDA SR Legacy, por 100 g.
    const CSV: &str = "source_food_id,name,preparation_state,energy_kcal,protein,carbohydrate_total,fiber,fat_total,food_group\n\
        171477,\"Chicken, broilers or fryers, breast, meat only, cooked, roasted\",roasted,165,31.02,0,0,3.57,Poultry Products\n\
        175159,\"Fish, tuna, light, canned in water, drained solids\",drained,116,25.51,0,0,0.82,Finfish and Shellfish Products\n\
        172475,\"Tofu, firm, prepared with calcium sulfate and magnesium chloride (nigari)\",unspecified,76,8.19,1.88,0.3,4.78,Legumes and Legume Products\n\
        170379,\"Broccoli, raw\",raw,34,2.82,6.64,2.6,0.37,Vegetables and Vegetable Products\n\
        173430,\"Cheese, cheddar\",unspecified,403,24.9,1.28,0,33.14,Dairy and Egg Products\n";
    const CHICKEN: &str = "usda-fdc-sr-legacy:171477";
    const TUNA: &str = "usda-fdc-sr-legacy:175159";
    const BROCCOLI: &str = "usda-fdc-sr-legacy:170379";
    const CHEDDAR: &str = "usda-fdc-sr-legacy:173430";

    fn setup() -> Connection {
        let c = open_in_memory();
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
        let j = run_import(&c, job, ConflictPolicy::Skip, |sink| {
            import::read(ImportFormat::CanonicalCsv, CSV.as_bytes(), sink)
        })
        .unwrap();
        assert_eq!(j.imported, 5, "{j:?}");
        c
    }

    fn draft(items: &[(&str, f64)]) -> MealDraft {
        MealDraft {
            format: PlateFormat::Plate,
            servings: 1.0,
            ingredients: items
                .iter()
                .map(|(id, g)| BuilderIngredient {
                    food_id: id.to_string(),
                    quantity: QuantityInput::grams(*g),
                    role: None,
                    allocation: vec![],
                    locked: false,
                })
                .collect(),
            targets: vec![],
            margin_pct: 5.0,
        }
    }

    fn allergy(c: &mut Connection, a: Allergen) {
        let mut r = Restrictions::default();
        r.allergies.allergens = vec![a];
        crate::commands::handlers::save_restrictions(c, r).unwrap();
    }

    #[test]
    fn sin_revisar_bloqueado_con_alergia_y_revision_lo_permite() {
        let mut c = setup();
        let ctx = load_context(&c).unwrap();
        assert!(verdict(&c, &ctx, CHEDDAR).unwrap().allowed);
        allergy(&mut c, Allergen::Milk);
        let ctx = load_context(&c).unwrap();
        let v = verdict(&c, &ctx, BROCCOLI).unwrap();
        assert!(!v.allowed && v.blocks[0].kind == BlockKind::UnverifiedData);
        review_foods(
            &mut c,
            RestrictionReview {
                food_ids: vec![BROCCOLI.into(), CHEDDAR.into()],
                origin: Origin::Plant,
                allergens: vec![],
            },
        )
        .unwrap();
        review_foods(
            &mut c,
            RestrictionReview {
                food_ids: vec![CHEDDAR.into()],
                origin: Origin::Dairy,
                allergens: vec![Allergen::Milk],
            },
        )
        .unwrap();
        let ctx = load_context(&c).unwrap();
        assert!(verdict(&c, &ctx, BROCCOLI).unwrap().allowed);
        let v = verdict(&c, &ctx, CHEDDAR).unwrap();
        assert!(!v.allowed && v.blocks[0].kind == BlockKind::Allergy);
    }

    #[test]
    fn propuesta_de_revision_por_grupo() {
        let c = setup();
        let h = get_review_hint(&c, CHEDDAR).unwrap();
        assert_eq!(h.origin, Some(Origin::Dairy));
        assert!(h.allergens.contains(&Allergen::Milk));
    }

    #[test]
    fn guardar_con_ingrediente_excluido_falla() {
        let mut c = setup();
        add_exclusions(
            &mut c,
            vec![ExclusionRule {
                id: None,
                kind: ExclusionKind::Medical,
                scope: ExclusionScope::Food,
                value: TUNA.into(),
                note: Some("Mercurio".into()),
                ends_on: None,
            }],
        )
        .unwrap();
        let err = ensure_allowed(&c, &[CHICKEN, TUNA]).unwrap_err();
        assert!(err.to_string().contains("no está permitido"), "{err}");
        let res = crate::db::meals_repo::save_meal(
            &mut c,
            crate::db::meals_repo::SaveMealInput {
                meal_id: None,
                name: "Atún".into(),
                draft: draft(&[(TUNA, 100.0)]),
                notes: None,
                instructions: None,
                tags: vec![],
            },
        );
        assert!(res.is_err());
    }

    #[test]
    fn edicion_masiva_atomica_con_alergia() {
        let mut c = setup();
        allergy(&mut c, Allergen::TreeNuts);
        let err = set_food_levels(
            &mut c,
            &["walnuts".into(), "almonds".into(), "white-rice".into()],
            PreferenceLevel::Love,
        );
        assert!(err.is_err());
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM food_preference", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
        set_food_levels(&mut c, &["white-rice".into()], PreferenceLevel::Love).unwrap();
        let page = search(
            &c,
            &PreferenceSearch {
                list: Some(ListFilter::Favorites),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(page.items.len(), 1);
        assert!(page.items[0].food.favorite);
    }

    #[test]
    fn sustituciones_con_consecuencias_del_motor() {
        let mut c = setup();
        upsert_pantry(
            &mut c,
            vec![PantryItem {
                food_id: TUNA.into(),
                quantity_g: Some(240.0),
                note: None,
            }],
        )
        .unwrap();
        let d = draft(&[(CHICKEN, 150.0), (BROCCOLI, 200.0)]);
        let r = suggest_substitutions(&c, &d, 0, 10).unwrap();
        assert!((r.original_amount - 150.0).abs() < 1e-9);
        let tuna = r
            .alternatives
            .iter()
            .find(|a| a.food.id == TUNA)
            .expect("atún propuesto");
        assert!(tuna.verdict.in_pantry);
        assert_eq!(tuna.score.availability, 1.0);
        // Mismos gramos: Δ proteína = (25,51 − 31,02) × 1,5.
        let dp = tuna
            .same_amount
            .deltas
            .iter()
            .find(|d| d.metric == TargetMetric::ProteinG)
            .unwrap();
        assert!((dp.diff.unwrap() - (25.51 - 31.02) * 1.5).abs() < 1e-6);
        // Igual energía: 150 g × 165 / 116.
        let eq = tuna.equal_energy.as_ref().unwrap();
        assert!((eq.amount - 150.0 * 165.0 / 116.0).abs() < 1e-6);
        let de = eq
            .deltas
            .iter()
            .find(|d| d.metric == TargetMetric::EnergyKcal)
            .unwrap();
        assert!(de.diff.unwrap().abs() < 1e-6);
        // El brócoli no es más parecido al pollo que el atún.
        let pos = |id: &str| r.alternatives.iter().position(|a| a.food.id == id);
        assert!(pos(TUNA) < pos(BROCCOLI).or(Some(usize::MAX)));
    }

    #[test]
    fn sustituciones_respetan_exclusiones() {
        let mut c = setup();
        let mut r = Restrictions::default();
        r.pattern.pattern = DietaryPattern::Pescatarian;
        crate::commands::handlers::save_restrictions(&mut c, r).unwrap();
        // Sin revisar: con patrón, nada importado es candidato.
        let d = draft(&[(CHICKEN, 150.0)]);
        assert!(suggest_substitutions(&c, &d, 0, 10)
            .unwrap()
            .alternatives
            .is_empty());
        review_foods(
            &mut c,
            RestrictionReview {
                food_ids: vec![TUNA.into()],
                origin: Origin::FishSeafood,
                allergens: vec![Allergen::Fish],
            },
        )
        .unwrap();
        let ids: Vec<String> = suggest_substitutions(&c, &d, 0, 10)
            .unwrap()
            .alternatives
            .into_iter()
            .map(|a| a.food.id)
            .collect();
        // Solo el atún (revisado y compatible); el pollo es carne y el resto sigue sin revisar.
        assert_eq!(ids, vec![TUNA.to_string()]);
    }

    #[test]
    fn aprendizaje_sugiere_y_se_puede_desactivar() {
        let mut c = setup();
        for _ in 0..3 {
            record_event(
                &mut c,
                EventInput {
                    kind: EventKind::FoodRemoved,
                    food_id: BROCCOLI.into(),
                    other_food_id: None,
                },
            )
            .unwrap();
        }
        let s = list_suggestions(&c).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].proposed_level, PreferenceLevel::Dislike);
        // Nada cambia hasta aceptar.
        let ctx = load_context(&c).unwrap();
        assert_eq!(
            verdict(&c, &ctx, BROCCOLI).unwrap().level,
            PreferenceLevel::Neutral
        );
        decide_suggestion(&mut c, s[0].id, true).unwrap();
        let ctx = load_context(&c).unwrap();
        assert_eq!(
            verdict(&c, &ctx, BROCCOLI).unwrap().level,
            PreferenceLevel::Dislike
        );
        set_learning_enabled(&c, false).unwrap();
        record_event(
            &mut c,
            EventInput {
                kind: EventKind::FoodRemoved,
                food_id: TUNA.into(),
                other_food_id: None,
            },
        )
        .unwrap();
        let n: i64 = c
            .query_row(
                "SELECT COUNT(*) FROM preference_event WHERE food_id = ?1",
                [TUNA],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM exclusion_rule", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn busqueda_oculta_bloqueados() {
        let mut c = setup();
        let group: String = c
            .query_row(
                "SELECT food_group_id FROM food WHERE id = ?1",
                [CHEDDAR],
                |r| r.get(0),
            )
            .unwrap();
        add_exclusions(
            &mut c,
            vec![ExclusionRule {
                id: None,
                kind: ExclusionKind::Temporary,
                scope: ExclusionScope::FoodGroup,
                value: group,
                note: None,
                ends_on: Some("2999-01-01".into()),
            }],
        )
        .unwrap();
        let q = |blocked| PreferenceSearch {
            search: SearchQuery {
                text: Some("cheese".into()),
                ..Default::default()
            },
            blocked,
            ..Default::default()
        };
        assert_eq!(search(&c, &q(BlockedFilter::Show)).unwrap().items.len(), 1);
        assert!(search(&c, &q(BlockedFilter::Hide))
            .unwrap()
            .items
            .is_empty());
        assert_eq!(search(&c, &q(BlockedFilter::Only)).unwrap().items.len(), 1);
    }
}
