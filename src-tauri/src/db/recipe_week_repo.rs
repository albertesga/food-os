//! Semana de recetas (cambio simplify-happy-path): crea y rehace la semana con un botón, cambia la
//! receta de una franja y prepara la revisión de alérgenos de los ingredientes del recetario.
//!
//! No calcula nutrición: usa `recipes_repo` (motor de la Fase 3) y guarda entradas normales del
//! planificador de la Fase 7 sobre comidas guardadas de la Fase 4.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::planner_repo;
use super::preferences_repo::{food_facts, group_name_of, load_context};
use super::recipes_repo::{self, RecipeSummary, SaveRecipeInput};
use super::repo;
use crate::domain::cooking::PrepTime;
use crate::domain::engine::CulinaryRole;
use crate::domain::foods::BlockKind;
use crate::domain::foods::{Allergen, Origin};
use crate::domain::meals::MealType;
use crate::domain::planner::recipe_week::{
    self, plan_week, servings_for, RecipeCandidate, WeekDay, WeekRules, WeekSlot,
};
use crate::domain::planner::{check_servings, dates, EntryOrigin};
use crate::domain::preferences::hints::review_hint;
use crate::domain::preferences::{evaluate, needs_verified_data, DataStatus, FoodFacts};
use crate::domain::recipes::{catalog, Catalog, RecipePreference};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmptySlot {
    pub date: String,
    pub slot_position: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeWeekResult {
    pub week_start: String,
    pub created: usize,
    /// Entradas generadas que se han sustituido por la propuesta nueva.
    pub replaced: usize,
    /// Franjas sin ninguna receta apta.
    pub empty_slots: Vec<EmptySlot>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeOption {
    pub recipe: RecipeSummary,
    /// Raciones que mejor encajan con el objetivo de la franja.
    pub servings: f64,
    pub energy_kcal: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanRecipeInput {
    pub date: String,
    pub slot_position: usize,
    pub recipe_id: String,
    /// Raciones; sin valor, las que encajan con la franja.
    #[serde(default)]
    pub servings: Option<f64>,
    /// Entrada (no registrada) que se sustituye.
    #[serde(default)]
    pub replace_entry_id: Option<i64>,
}

/// Ingrediente del recetario pendiente de que el usuario confirme origen y alérgenos (Fase 5,
/// opción A). Los datos son una propuesta: nada se da por revisado hasta que el usuario confirma.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeReviewItem {
    pub food_id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub origin: Option<Origin>,
    pub allergens: Vec<Allergen>,
    /// `true` si el origen y los alérgenos son los del propio ingrediente en la app. `false`: solo
    /// hay indicios del grupo (o nada) y el usuario debe rellenarlo.
    pub from_catalog: bool,
    pub recipe_count: usize,
}

fn max_minutes(p: PrepTime) -> Option<u32> {
    match p {
        PrepTime::NoCooking | PrepTime::Under10 => Some(10),
        PrepTime::From10To20 => Some(20),
        PrepTime::From20To40 => Some(40),
        PrepTime::Over40 => None,
    }
}

/// Franjas del horario con su tipo y objetivo.
fn week_slots(conn: &Connection) -> AppResult<Vec<WeekSlot>> {
    let types: Vec<MealType> = repo::get_meal_inputs(conn)?
        .into_iter()
        .map(|m| m.meal_type)
        .collect();
    let slots = planner_repo::slots(conn)?;
    if slots.is_empty() {
        return Err(AppError::validation(
            "slots",
            "Configura antes cuántas comidas haces al día.",
        ));
    }
    Ok(slots
        .into_iter()
        .zip(types)
        .map(|(s, meal_type)| WeekSlot {
            position: s.position,
            meal_type,
            targets: s.targets,
        })
        .collect())
}

fn main_protein(c: &Catalog, id: &str) -> AppResult<Option<String>> {
    Ok(c.recipe(id)?
        .ingredients
        .iter()
        .filter(|i| {
            matches!(
                c.def(&i.key).role,
                CulinaryRole::Protein | CulinaryRole::LegumeMixed
            )
        })
        .max_by(|a, b| a.grams.total_cmp(&b.grams))
        .map(|i| i.key.clone()))
}

/// Aptas, sin ingredientes por revisar y con valores calculados.
fn usable(r: &RecipeSummary) -> bool {
    r.fit.suitable && r.fit.needs_review.is_empty() && r.per_serving.is_some()
}

/// El usuario no la quiere ver entre las propuestas.
fn disliked(r: &RecipeSummary) -> bool {
    r.preference == Some(RecipePreference::Dislike)
}

fn candidate(c: &Catalog, r: &RecipeSummary) -> AppResult<RecipeCandidate> {
    let n = r.per_serving.as_ref();
    Ok(RecipeCandidate {
        id: r.id.clone(),
        kind: r.kind,
        minutes: r.minutes,
        energy_kcal: n.and_then(|n| n.energy_kcal),
        protein_g: n.and_then(|n| n.protein_g),
        affinity_pct: r.fit.affinity_pct.unwrap_or(0.0),
        main_protein: main_protein(c, &r.id)?,
        has_photo: r.photo.is_some(),
        favorite: r.preference == Some(RecipePreference::Favorite),
    })
}

fn candidates(conn: &Connection) -> AppResult<Vec<RecipeCandidate>> {
    let c = catalog()?;
    let all = recipes_repo::list(conn)?;
    let out = all
        .iter()
        .filter(|r| usable(r) && !disliked(r))
        .map(|r| candidate(c, r))
        .collect::<AppResult<Vec<_>>>()?;
    if !out.is_empty() {
        return Ok(out);
    }
    let message = if all.iter().any(|r| !r.missing_sources.is_empty()) {
        "Los datos de los alimentos aún se están preparando. Prueba en un momento."
    } else if all
        .iter()
        .any(|r| r.fit.blocks.is_empty() && !r.fit.needs_review.is_empty())
    {
        "Confirma antes los alérgenos de los ingredientes para poder proponerte recetas."
    } else if all.iter().any(usable) {
        "Has descartado todas las recetas que encajan. Recupera alguna en Recetas."
    } else {
        "Ninguna receta encaja con tus restricciones."
    };
    Err(AppError::validation("recipes", message))
}

/// Comida guardada de una receta: reutiliza la que ya existe si nadie la ha tocado.
fn ensure_meal(conn: &mut Connection, recipe_id: &str) -> AppResult<i64> {
    let existing: Option<i64> = conn
        .query_row(
            "SELECT o.meal_id FROM meal_recipe_origin o
             WHERE o.recipe_id = ?1 AND o.recipe_catalog_version = ?2 AND o.adaptations_json = '[]'
               AND (SELECT MAX(version_no) FROM meal_version WHERE meal_id = o.meal_id) = 1
             ORDER BY o.meal_id LIMIT 1",
            params![recipe_id, catalog()?.version],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => Ok(id),
        None => Ok(recipes_repo::save_as_meal(
            conn,
            SaveRecipeInput {
                recipe_id: recipe_id.into(),
                ..Default::default()
            },
        )?
        .id),
    }
}

/// Recetas ya planificadas por día y franjas ocupadas.
fn week_state(
    conn: &Connection,
    days: &[String],
    replace_from: Option<&str>,
) -> AppResult<Vec<WeekDay>> {
    let mut st = conn.prepare_cached(
        "SELECT e.slot_position, o.recipe_id,
                e.status = 'planned' AND e.origin = 'generated' AND NOT EXISTS (
                  SELECT 1 FROM meal_log l WHERE l.plan_entry_id = e.id
                    AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id))
         FROM plan_entry e LEFT JOIN meal_recipe_origin o ON o.meal_id = e.meal_id
         WHERE e.date = ?1",
    )?;
    days.iter()
        .map(|d| {
            let mut day = WeekDay::default();
            let rows = st
                .query_map([d], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, Option<String>>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            for (pos, recipe, replaceable) in rows {
                if replaceable && replace_from.is_some() {
                    continue;
                }
                day.occupied.push(pos as usize);
                day.existing.extend(recipe);
            }
            Ok(day)
        })
        .collect()
}

/// Rellena las franjas vacías de la semana (lunes a domingo) de `date`, desde hoy.
/// Con `replace`, sustituye además las entradas generadas aún sin registrar. Nunca toca las
/// añadidas a mano, las saltadas, las registradas ni los días pasados.
pub fn plan_recipe_week(
    conn: &mut Connection,
    date: &str,
    today: &str,
    replace: bool,
    seed: u64,
) -> AppResult<RecipeWeekResult> {
    let start = dates::week_start(dates::parse("date", date)?);
    let first = start.max(dates::parse("today", today)?);
    let end = start + 6;
    if first > end {
        return Err(AppError::validation("date", "Esa semana ya ha pasado."));
    }
    let days: Vec<String> = (first..=end).map(dates::format).collect();
    let slots = week_slots(conn)?;
    let defs = planner_repo::slots(conn)?;
    let candidates = candidates(conn)?;
    let cooking = repo::get_cooking(conn)?;
    let rules = WeekRules {
        repeat_ok: cooking.as_ref().is_none_or(|c| c.repeat_meals_ok),
        max_minutes: cooking.as_ref().and_then(|c| max_minutes(c.max_prep_time)),
        seed,
    };
    let state = week_state(conn, &days, replace.then_some(days[0].as_str()))?;
    let (picks, empty) = plan_week(&state, &slots, &candidates, &rules);

    let mut meals: HashMap<&str, (i64, i64)> = HashMap::new();
    for p in &picks {
        if !meals.contains_key(p.recipe_id.as_str()) {
            let meal_id = ensure_meal(conn, &p.recipe_id)?;
            let (version_id, _) = planner_repo::latest_version(conn, meal_id)?;
            planner_repo::ensure_version_allowed_id(conn, version_id)?;
            meals.insert(&p.recipe_id, (meal_id, version_id));
        }
    }
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    let replaced = if replace {
        tx.execute(
            "DELETE FROM plan_entry WHERE date BETWEEN ?1 AND ?2
               AND status = 'planned' AND origin = 'generated'
               AND NOT EXISTS (
                 SELECT 1 FROM meal_log l WHERE l.plan_entry_id = plan_entry.id
                   AND NOT EXISTS (SELECT 1 FROM meal_log_void x WHERE x.log_id = l.id))",
            params![days[0], days[days.len() - 1]],
        )?
    } else {
        0
    };
    for p in &picks {
        let (meal_id, version_id) = meals[p.recipe_id.as_str()];
        planner_repo::insert_entry(
            &tx,
            &days[p.day],
            planner_repo::slot_def(&defs, p.slot_position)?,
            None,
            meal_id,
            version_id,
            p.servings,
            EntryOrigin::Generated,
            None,
            &at,
        )?;
    }
    tx.commit()?;
    Ok(RecipeWeekResult {
        week_start: dates::format(start),
        created: picks.len(),
        replaced,
        empty_slots: empty
            .into_iter()
            .map(|(d, slot_position)| EmptySlot {
                date: days[d].clone(),
                slot_position,
            })
            .collect(),
    })
}

/// Recetas que encajan en una franja, de más a menos adecuadas, con sus raciones.
pub fn recipe_options(
    conn: &Connection,
    slot_position: usize,
    limit: usize,
) -> AppResult<Vec<RecipeOption>> {
    let c = catalog()?;
    let slots = week_slots(conn)?;
    let slot = slots
        .iter()
        .find(|s| s.position == slot_position)
        .ok_or_else(|| AppError::validation("slotPosition", "Franja desconocida."))?;
    let rules = WeekRules {
        repeat_ok: true,
        max_minutes: repo::get_cooking(conn)?.and_then(|c| max_minutes(c.max_prep_time)),
        seed: 0,
    };
    let mut out: Vec<(f64, RecipeOption)> = Vec::new();
    for r in recipes_repo::list(conn)? {
        if !usable(&r) || disliked(&r) || !recipe_week::fits(slot.meal_type, r.kind) {
            continue;
        }
        let cand = candidate(c, &r)?;
        let (score, servings) = recipe_week::base_score(&cand, &slot.targets, &rules);
        out.push((
            score,
            RecipeOption {
                energy_kcal: cand.energy_kcal.map(|e| e * servings),
                servings,
                recipe: r,
            },
        ));
    }
    out.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1.recipe.id.cmp(&b.1.recipe.id))
    });
    out.truncate(limit);
    Ok(out.into_iter().map(|(_, o)| o).collect())
}

/// Pone una receta en una franja y, si se indica, quita la entrada que sustituye.
pub fn plan_recipe(conn: &mut Connection, input: PlanRecipeInput) -> AppResult<i64> {
    dates::parse("date", &input.date)?;
    let defs = planner_repo::slots(conn)?;
    let slot = planner_repo::slot_def(&defs, input.slot_position)?.clone();
    if let Some(id) = input.replace_entry_id {
        let e = planner_repo::entry_ref(conn, id)?;
        if e.date != input.date || e.slot_position != input.slot_position {
            return Err(AppError::validation(
                "replaceEntryId",
                "La comida que quieres cambiar no está en ese día y esa franja.",
            ));
        }
        if e.log_id.is_some() {
            return Err(AppError::validation(
                "replaceEntryId",
                "Esa comida ya está registrada: deshaz el registro para cambiarla.",
            ));
        }
    }
    let summary = recipes_repo::list(conn)?
        .into_iter()
        .find(|r| r.id == input.recipe_id)
        .ok_or_else(|| AppError::validation("recipeId", "Receta desconocida."))?;
    if !usable(&summary) {
        return Err(AppError::validation(
            "recipeId",
            "Esta receta no se puede planificar con tus restricciones o le faltan datos.",
        ));
    }
    let servings = match input.servings {
        Some(s) => check_servings("servings", s)?,
        None => servings_for(
            summary.per_serving.as_ref().and_then(|n| n.energy_kcal),
            slot.targets.energy_kcal,
        ),
    };
    let meal_id = ensure_meal(conn, &input.recipe_id)?;
    let (version_id, _) = planner_repo::latest_version(conn, meal_id)?;
    planner_repo::ensure_version_allowed_id(conn, version_id)?;
    let at = repo::now(conn)?;
    let tx = conn.transaction()?;
    if let Some(id) = input.replace_entry_id {
        planner_repo::remove_entry(&tx, id)?;
    }
    let id = planner_repo::insert_entry(
        &tx,
        &input.date,
        &slot,
        None,
        meal_id,
        version_id,
        servings,
        EntryOrigin::Manual,
        None,
        &at,
    )?;
    tx.commit()?;
    Ok(id)
}

/// Ingredientes del recetario sin origen y alérgenos confirmados, cuando las restricciones los
/// exigen. Vacío si no hace falta revisar nada.
pub fn list_recipe_reviews(conn: &Connection) -> AppResult<Vec<RecipeReviewItem>> {
    let ctx = load_context(conn)?;
    if !needs_verified_data(&ctx) {
        return Ok(Vec::new());
    }
    let c = catalog()?;
    let mut uses: HashMap<&str, usize> = HashMap::new();
    for r in &c.recipes {
        for i in &r.ingredients {
            *uses.entry(i.key.as_str()).or_default() += 1;
        }
    }
    let mut out: HashMap<String, RecipeReviewItem> = HashMap::new();
    for (key, count) in uses {
        let d = c.def(key);
        let Some(food_id) = recipes_repo::resolve(conn, d)? else {
            continue;
        };
        let facts = food_facts(conn, &food_id)?;
        if facts.data_status != DataStatus::Unverified {
            continue;
        }
        let concept = match facts.concept_id.as_ref().or(d.concept_id.as_ref()) {
            Some(id) => Some(food_facts(conn, id)?),
            None => None,
        };
        // Ya está bloqueado por una alergia, el patrón o una exclusión: revisarlo no cambia nada.
        let blocked = |f: &FoodFacts| {
            evaluate(f, &ctx)
                .blocks
                .iter()
                .any(|b| b.kind != BlockKind::UnverifiedData)
        };
        if blocked(&facts) || concept.as_ref().is_some_and(blocked) {
            continue;
        }
        let known = concept
            .as_ref()
            .and_then(|f| Some((f.name.as_str(), f.origin?, f.allergens.as_slice())))
            .or_else(|| Some((d.name_es.as_str(), d.origin?, d.allergens.as_slice())));
        // El grupo de la fuente es muy genérico (todo cereal «lleva gluten»): solo se usa cuando no
        // hay datos del propio ingrediente.
        let group = match known {
            Some(_) => None,
            None => group_name_of(conn, &food_id)?,
        };
        let hint = review_hint(known, group.as_deref());
        let emoji = match &concept {
            Some(f) => conn
                .query_row("SELECT emoji FROM food WHERE id = ?1", [&f.id], |r| {
                    r.get(0)
                })
                .optional()?
                .flatten(),
            None => None,
        };
        out.entry(food_id.clone())
            .and_modify(|i| i.recipe_count += count)
            .or_insert(RecipeReviewItem {
                food_id,
                name: d.name_es.clone(),
                emoji,
                origin: hint.origin,
                allergens: hint.allergens,
                from_catalog: known.is_some() && !d.brand_dependent,
                recipe_count: count,
            });
    }
    let mut out: Vec<_> = out.into_values().collect();
    out.sort_by(|a, b| {
        (b.recipe_count, a.name.to_lowercase()).cmp(&(a.recipe_count, b.name.to_lowercase()))
    });
    Ok(out)
}

#[cfg(test)]
mod tests;
