//! Biblioteca de recetas: resolución de ingredientes a registros importados, cálculo con el motor
//! (vía `meals_repo::evaluate`), afinidad, ingredientes preferidos, asesor y guardado como comida.
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use super::meals_repo::{self, MealDetail, SaveMealInput};
use super::preferences_repo::{food_facts, load_context};
use crate::domain::builder::MealEvaluation;
use crate::domain::engine::meal::MealResult;
use crate::domain::engine::totals::find;
use crate::domain::engine::CulinaryRole;
use crate::domain::foods::PreferenceLevel;
use crate::domain::preferences::{evaluate, DataStatus, FoodFacts, PreferenceContext, Verdict};
use crate::domain::recipes::advisor::{self, Adaptation, AdvisorItem, FocusItem, MAX_FOCUS};
use crate::domain::recipes::affinity::{self, RecipeFit, ScoredItem};
use crate::domain::recipes::{
    self, catalog, Catalog, Difficulty, Recipe, RecipeIngredientDef, RecipeKind, RecipePhoto,
    RecipePreference, RecipeVideo, Substitution,
};
use crate::error::{AppError, AppResult};

// ── Vistas ───────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NutritionSummary {
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbohydrate_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
}

/// Ingrediente para la ilustración del plato (nombre, rol y peso).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateBit {
    pub name: String,
    pub role: CulinaryRole,
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeSummary {
    pub id: String,
    pub name: String,
    pub kind: RecipeKind,
    pub format: crate::domain::builder::PlateFormat,
    pub minutes: u32,
    pub difficulty: Difficulty,
    pub tags: Vec<String>,
    pub ingredient_names: Vec<String>,
    /// Ingredientes de la receta, para la ilustración cuando no hay foto.
    pub plate: Vec<PlateBit>,
    pub fit: RecipeFit,
    /// `None` si falta importar algún registro citado.
    pub per_serving: Option<NutritionSummary>,
    pub missing_sources: Vec<String>,
    pub photo: Option<RecipePhoto>,
    pub video: Option<RecipeVideo>,
    pub focus_uses: Vec<String>,
    /// Marca del usuario; `None` = sin marcar.
    pub preference: Option<RecipePreference>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeIngredientView {
    pub position: usize,
    pub key: String,
    pub name: String,
    pub grams: f64,
    pub role: CulinaryRole,
    pub source_id: String,
    pub fdc_id: String,
    pub concept_id: Option<String>,
    /// Registro importado usado (o el del sustituto). `None` = no importado.
    pub food_id: Option<String>,
    pub source_description: Option<String>,
    pub level: PreferenceLevel,
    pub allowed: bool,
    pub substituted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeAdaptation {
    #[serde(flatten)]
    pub adaptation: Adaptation,
    /// Registro con el que se sustituiría. `None` = el concepto no tiene registro importado.
    pub to_food_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeDetail {
    pub recipe: Recipe,
    pub catalog_version: String,
    pub ingredients: Vec<RecipeIngredientView>,
    pub fit: RecipeFit,
    pub evaluation: Option<MealEvaluation>,
    pub missing_sources: Vec<String>,
    pub photo: Option<RecipePhoto>,
    pub video: Option<RecipeVideo>,
    pub adaptations: Vec<RecipeAdaptation>,
    pub focus_uses: Vec<String>,
    pub preference: Option<RecipePreference>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub recipe: RecipeSummary,
    pub coverage: f64,
    pub score: f64,
    pub adaptations: Vec<RecipeAdaptation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FocusIngredient {
    pub concept_id: String,
    pub name: String,
    pub emoji: Option<String>,
    pub role: Option<CulinaryRole>,
    pub allowed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRecipeInput {
    pub recipe_id: String,
    #[serde(default)]
    pub substitutions: Vec<Substitution>,
    #[serde(default)]
    pub name: Option<String>,
}

// ── Resolución ───────────────────────────────────────────────────────────────

/// Registro importado que corresponde a la cita (fuente + FDC ID). Nunca un concepto.
pub fn resolve(conn: &Connection, d: &RecipeIngredientDef) -> AppResult<Option<String>> {
    Ok(conn
        .prepare_cached(
            "SELECT id FROM food WHERE source_id = ?1 AND source_food_id = ?2 AND kind <> 'concept'
             ORDER BY id LIMIT 1",
        )?
        .query_row(params![d.source_id, d.fdc_id], |r| r.get(0))
        .optional()?)
}

fn source_label(source: &str) -> String {
    match source {
        "usda-fdc-foundation" => "USDA Foundation Foods".into(),
        "usda-fdc-sr-legacy" => "USDA SR Legacy".into(),
        s => s.into(),
    }
}

/// Datos para evaluar preferencias: los del registro (con el concepto de la receta si el registro
/// no tiene uno), los del concepto si no está importado, o solo el nombre.
fn facts(
    conn: &Connection,
    d: &RecipeIngredientDef,
    food_id: Option<&str>,
) -> AppResult<FoodFacts> {
    if let Some(id) = food_id {
        // `food_facts` ya une lo que el recetario sabe del registro (alérgenos, origen, parentesco).
        let mut f = food_facts(conn, id)?;
        if f.concept_id.is_none() {
            f.concept_id.clone_from(&d.concept_id);
        }
        return Ok(f);
    }
    if let Some(c) = &d.concept_id {
        let mut f = food_facts(conn, c)?;
        f.related.extend(d.related_concept_ids.iter().cloned());
        return Ok(f);
    }
    Ok(FoodFacts {
        id: format!("recipe-ingredient:{}", d.key),
        name: d.name_es.clone(),
        concept_id: None,
        related: d.related_concept_ids.clone(),
        category: None,
        food_group_id: None,
        brand: None,
        preparation_state: "unspecified".into(),
        allergens: d.allergens.clone(),
        origin: d.origin,
        data_status: DataStatus::Unverified,
    })
}

/// Registro y veredicto por ingrediente del recetario: no cambian de una receta a otra, así que
/// recorrer el catálogo entero los consulta una sola vez.
type IngredientMemo = HashMap<String, (Option<String>, Verdict)>;

struct Resolved {
    food_ids: Vec<Option<String>>,
    verdicts: Vec<Verdict>,
    names: Vec<String>,
    substituted: Vec<bool>,
}

fn resolve_recipe(
    conn: &Connection,
    ctx: &PreferenceContext,
    c: &Catalog,
    r: &Recipe,
    subs: &[Substitution],
    memo: &mut IngredientMemo,
) -> AppResult<Resolved> {
    let mut out = Resolved {
        food_ids: Vec::new(),
        verdicts: Vec::new(),
        names: Vec::new(),
        substituted: Vec::new(),
    };
    for (pos, it) in r.ingredients.iter().enumerate() {
        let d = c.def(&it.key);
        if let Some(s) = subs.iter().find(|s| s.position == pos) {
            let f = food_facts(conn, &s.food_id)?;
            if matches!(f.data_status, DataStatus::Catalog) {
                return Err(AppError::validation(
                    "substitutions",
                    "El sustituto debe ser un registro con datos, no un concepto.",
                ));
            }
            out.names.push(display_name(conn, &f)?);
            out.verdicts.push(evaluate(&f, ctx));
            out.food_ids.push(Some(s.food_id.clone()));
            out.substituted.push(true);
            continue;
        }
        let (id, verdict) = match memo.get(&it.key) {
            Some(x) => x.clone(),
            None => {
                let id = resolve(conn, d)?;
                let x = (id.clone(), evaluate(&facts(conn, d, id.as_deref())?, ctx));
                memo.insert(it.key.clone(), x.clone());
                x
            }
        };
        out.verdicts.push(verdict);
        out.names.push(d.name_es.clone());
        out.food_ids.push(id);
        out.substituted.push(false);
    }
    Ok(out)
}

/// Nombre en español del concepto vinculado si existe; si no, el del registro.
fn display_name(conn: &Connection, f: &FoodFacts) -> AppResult<String> {
    if let Some(c) = &f.concept_id {
        if let Some(n) = conn
            .query_row("SELECT name_es FROM food WHERE id = ?1", [c], |r| r.get(0))
            .optional()?
        {
            return Ok(n);
        }
    }
    Ok(f.name.clone())
}

fn validate_subs(r: &Recipe, subs: &[Substitution]) -> AppResult<()> {
    let mut seen = HashSet::new();
    for s in subs {
        if s.position >= r.ingredients.len() || !seen.insert(s.position) {
            return Err(AppError::validation(
                "substitutions",
                "Sustitución no válida.",
            ));
        }
    }
    Ok(())
}

fn fit_of(c: &Catalog, r: &Recipe, res: &Resolved) -> RecipeFit {
    let items: Vec<ScoredItem> = r
        .ingredients
        .iter()
        .enumerate()
        .map(|(i, it)| ScoredItem {
            name: &res.names[i],
            grams: it.grams,
            role: c.def(&it.key).role,
            verdict: &res.verdicts[i],
        })
        .collect();
    affinity::fit(&items)
}

fn missing_sources(c: &Catalog, r: &Recipe, res: &Resolved) -> Vec<String> {
    let mut m: Vec<String> = r
        .ingredients
        .iter()
        .zip(&res.food_ids)
        .filter(|(_, id)| id.is_none())
        .map(|(it, _)| source_label(&c.def(&it.key).source_id))
        .collect();
    m.sort();
    m.dedup();
    m
}

fn summary_of(result: &MealResult) -> NutritionSummary {
    let ps = |code: &str| find(&result.per_serving, code).and_then(|t| t.value);
    NutritionSummary {
        energy_kcal: ps("energy_kcal"),
        protein_g: ps("protein"),
        carbohydrate_g: result
            .energy
            .carbohydrate
            .grams
            .value
            .map(|v| v / result.servings),
        fat_g: ps("fat_total"),
        fiber_g: ps("fiber"),
    }
}

// ── Caché de valores (solo dependen de los registros importados) ────────────

type NutritionCache = (String, HashMap<String, Option<NutritionSummary>>);
static CACHE: Mutex<Option<NutritionCache>> = Mutex::new(None);

/// Cambia con cada importación o registro nuevo.
fn data_stamp(conn: &Connection) -> AppResult<String> {
    let (n, m): (i64, Option<String>) = conn.query_row(
        "SELECT COUNT(*), MAX(created_at) FROM food WHERE kind <> 'concept'",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(format!(
        "{}|{n}|{}",
        catalog()?.version,
        m.unwrap_or_default()
    ))
}

fn nutrition(
    conn: &Connection,
    c: &Catalog,
    r: &Recipe,
    food_ids: &[Option<String>],
) -> AppResult<Option<NutritionSummary>> {
    let Some(ids) = food_ids.iter().cloned().collect::<Option<Vec<String>>>() else {
        return Ok(None);
    };
    let ev = meals_repo::evaluate(conn, &recipes::draft(r, c, &ids))?;
    Ok(Some(summary_of(&ev.result)))
}

// ── Recetas preferidas y descartadas ─────────────────────────────────────────

fn preferences(conn: &Connection) -> AppResult<HashMap<String, RecipePreference>> {
    let rows = conn
        .prepare_cached("SELECT recipe_id, level FROM recipe_preference")?
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, level)| Some((id, RecipePreference::parse(&level)?)))
        .collect())
}

/// Marca una receta como preferida o descartada; `None` quita la marca.
pub fn set_preference(
    conn: &Connection,
    recipe_id: &str,
    preference: Option<RecipePreference>,
) -> AppResult<()> {
    catalog()?.recipe(recipe_id)?;
    match preference {
        Some(p) => conn.execute(
            "INSERT INTO recipe_preference (recipe_id, level, updated_at)
             VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ','now'))
             ON CONFLICT (recipe_id) DO UPDATE SET level = excluded.level, updated_at = excluded.updated_at",
            params![recipe_id, p.as_str()],
        )?,
        None => conn.execute(
            "DELETE FROM recipe_preference WHERE recipe_id = ?1",
            [recipe_id],
        )?,
    };
    Ok(())
}

// ── Preferidos ───────────────────────────────────────────────────────────────

pub fn list_focus(conn: &Connection) -> AppResult<Vec<FocusIngredient>> {
    let ctx = load_context(conn)?;
    focus_with(conn, &ctx)
}

fn focus_with(conn: &Connection, ctx: &PreferenceContext) -> AppResult<Vec<FocusIngredient>> {
    let rows: Vec<(String, String, Option<String>, Option<String>)> = conn
        .prepare(
            "SELECT f.id, f.name_es, f.emoji, f.culinary_role FROM recipe_focus_ingredient r
             JOIN food f ON f.id = r.concept_id ORDER BY r.position",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(id, name, emoji, role)| {
            let v = evaluate(&food_facts(conn, &id)?, ctx);
            Ok(FocusIngredient {
                concept_id: id,
                name,
                emoji,
                role: role.as_deref().and_then(CulinaryRole::parse),
                allowed: v.allowed,
            })
        })
        .collect()
}

/// Sustituye la lista entera (orden = el dado). Máximo 20, solo conceptos permitidos.
pub fn set_focus(conn: &mut Connection, ids: &[String]) -> AppResult<Vec<FocusIngredient>> {
    if ids.len() > MAX_FOCUS {
        return Err(AppError::validation(
            "conceptIds",
            "Máximo 20 ingredientes preferidos.",
        ));
    }
    let mut seen = HashSet::new();
    let ctx = load_context(conn)?;
    for id in ids {
        if !seen.insert(id.as_str()) {
            return Err(AppError::validation("conceptIds", "Ingrediente repetido."));
        }
        let kind: Option<String> = conn
            .query_row("SELECT kind FROM food WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        if kind.as_deref() != Some("concept") {
            return Err(AppError::validation(
                "conceptIds",
                "Elige ingredientes del catálogo.",
            ));
        }
        let f = food_facts(conn, id)?;
        if !evaluate(&f, &ctx).allowed {
            return Err(AppError::validation(
                "conceptIds",
                format!("«{}» no está permitido por tus restricciones.", f.name),
            ));
        }
    }
    let tx = conn.transaction()?;
    let at: String = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })?;
    tx.execute("DELETE FROM recipe_focus_ingredient", [])?;
    for (i, id) in ids.iter().enumerate() {
        tx.execute(
            "INSERT INTO recipe_focus_ingredient (concept_id, position, added_at) VALUES (?1, ?2, ?3)",
            params![id, i as i64, at],
        )?;
    }
    tx.commit()?;
    list_focus(conn)
}

fn focus_items(focus: &[FocusIngredient]) -> Vec<FocusItem> {
    focus
        .iter()
        .map(|f| FocusItem {
            concept_id: f.concept_id.clone(),
            name: f.name.clone(),
            role: f.role,
            allowed: f.allowed,
        })
        .collect()
}

/// Registro importado de un concepto, preferiblemente en el mismo estado que el original.
fn record_for_concept(
    conn: &Connection,
    concept: &str,
    like: Option<&str>,
) -> AppResult<Option<String>> {
    let state: Option<String> = match like {
        Some(id) => conn
            .query_row(
                "SELECT preparation_state FROM food WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()?,
        None => None,
    };
    let cooked = state
        .as_deref()
        .is_some_and(|s| s != "raw" && s != "unspecified");
    Ok(conn
        .prepare_cached(
            "SELECT id FROM food WHERE concept_id = ?1 AND kind <> 'concept'
             ORDER BY (preparation_state = ?2) DESC,
                      ((preparation_state NOT IN ('raw', 'unspecified')) = ?3) DESC, id LIMIT 1",
        )?
        .query_row(params![concept, state.unwrap_or_default(), cooked], |r| {
            r.get(0)
        })
        .optional()?)
}

fn advisor_items<'a>(c: &'a Catalog, r: &'a Recipe, res: &'a Resolved) -> Vec<AdvisorItem<'a>> {
    r.ingredients
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let d = c.def(&it.key);
            AdvisorItem {
                name: &res.names[i],
                concept_id: if res.substituted[i] {
                    None
                } else {
                    d.concept_id.as_deref()
                },
                role: d.role,
                grams: it.grams,
            }
        })
        .collect()
}

fn with_records(
    conn: &Connection,
    adaptations: Vec<Adaptation>,
    res: &Resolved,
) -> AppResult<Vec<RecipeAdaptation>> {
    adaptations
        .into_iter()
        .map(|a| {
            let like = res.food_ids[a.position].as_deref();
            Ok(RecipeAdaptation {
                to_food_id: record_for_concept(conn, &a.to_concept_id, like)?,
                adaptation: a,
            })
        })
        .collect()
}

// ── Consultas ────────────────────────────────────────────────────────────────

fn summary(
    c: &Catalog,
    r: &Recipe,
    res: &Resolved,
    nutrition: Option<NutritionSummary>,
    focus_uses: Vec<String>,
    preference: Option<RecipePreference>,
) -> AppResult<RecipeSummary> {
    let plate = r
        .ingredients
        .iter()
        .zip(&res.names)
        .map(|(it, name)| PlateBit {
            name: name.clone(),
            role: c.def(&it.key).role,
            grams: it.grams,
        })
        .collect();
    Ok(RecipeSummary {
        id: r.id.clone(),
        name: r.name.clone(),
        kind: r.kind,
        format: r.format,
        minutes: r.minutes,
        difficulty: r.difficulty,
        tags: r.tags.clone(),
        ingredient_names: res.names.clone(),
        plate,
        fit: fit_of(c, r, res),
        per_serving: nutrition,
        missing_sources: missing_sources(c, r, res),
        photo: c.photos.get(&r.id).cloned(),
        video: c.videos.get(&r.id).cloned(),
        focus_uses,
        preference,
    })
}

/// Todas las recetas con afinidad y valores por ración (calculados por el motor y cacheados).
pub fn list(conn: &Connection) -> AppResult<Vec<RecipeSummary>> {
    let c = catalog()?;
    let ctx = load_context(conn)?;
    let focus = focus_items(&focus_with(conn, &ctx)?);
    let stamp = data_stamp(conn)?;
    let marks = preferences(conn)?;
    let mut cache = CACHE
        .lock()
        .map_err(|_| AppError::State("caché de recetas".into()))?;
    if cache.as_ref().map(|(s, _)| s) != Some(&stamp) {
        *cache = None;
    }
    let values = &mut cache.get_or_insert_with(|| (stamp, HashMap::new())).1;
    let mut out = Vec::with_capacity(c.recipes.len());
    let mut memo = IngredientMemo::new();
    for r in &c.recipes {
        let res = resolve_recipe(conn, &ctx, c, r, &[], &mut memo)?;
        let n = match values.get(&r.id) {
            Some(v) => v.clone(),
            None => {
                let v = nutrition(conn, c, r, &res.food_ids)?;
                values.insert(r.id.clone(), v.clone());
                v
            }
        };
        let uses = advisor::advise(&advisor_items(c, r, &res), &focus, 50.0).uses;
        out.push(summary(c, r, &res, n, uses, marks.get(&r.id).copied())?);
    }
    Ok(out)
}

pub fn detail(conn: &Connection, id: &str, subs: &[Substitution]) -> AppResult<RecipeDetail> {
    let c = catalog()?;
    let r = c.recipe(id)?;
    validate_subs(r, subs)?;
    let ctx = load_context(conn)?;
    let res = resolve_recipe(conn, &ctx, c, r, subs, &mut IngredientMemo::new())?;
    let evaluation = match res
        .food_ids
        .iter()
        .cloned()
        .collect::<Option<Vec<String>>>()
    {
        Some(ids) => Some(meals_repo::evaluate(conn, &recipes::draft(r, c, &ids))?),
        None => None,
    };
    let fit = fit_of(c, r, &res);
    let focus = focus_items(&focus_with(conn, &ctx)?);
    let advice = advisor::advise(
        &advisor_items(c, r, &res),
        &focus,
        fit.affinity_pct.unwrap_or(0.0),
    );
    let mut ingredients = Vec::new();
    for (i, it) in r.ingredients.iter().enumerate() {
        let d = c.def(&it.key);
        let food_id = res.food_ids[i].clone();
        let source_description = match &food_id {
            Some(fid) => conn
                .query_row(
                    "SELECT COALESCE(display_name_es, name_es) FROM food WHERE id = ?1",
                    [fid],
                    |r| r.get(0),
                )
                .optional()?,
            None => None,
        };
        ingredients.push(RecipeIngredientView {
            position: i,
            key: it.key.clone(),
            name: res.names[i].clone(),
            grams: it.grams * r.servings,
            role: d.role,
            source_id: d.source_id.clone(),
            fdc_id: d.fdc_id.clone(),
            concept_id: d.concept_id.clone(),
            food_id,
            source_description,
            level: res.verdicts[i].level,
            allowed: res.verdicts[i].allowed,
            substituted: res.substituted[i],
        });
    }
    Ok(RecipeDetail {
        recipe: r.clone(),
        catalog_version: c.version.clone(),
        ingredients,
        missing_sources: missing_sources(c, r, &res),
        photo: c.photos.get(&r.id).cloned(),
        video: c.videos.get(&r.id).cloned(),
        adaptations: with_records(conn, advice.adaptations, &res)?,
        focus_uses: advice.uses,
        preference: preferences(conn)?.get(&r.id).copied(),
        fit,
        evaluation,
    })
}

/// Recetas aptas ordenadas por el asesor (0,6 cobertura + 0,4 afinidad).
pub fn recommend(conn: &Connection, limit: usize) -> AppResult<Vec<Recommendation>> {
    let c = catalog()?;
    let ctx = load_context(conn)?;
    let focus = focus_items(&focus_with(conn, &ctx)?);
    if focus.is_empty() {
        return Ok(Vec::new());
    }
    let summaries = list(conn)?;
    let mut out = Vec::new();
    let mut memo = IngredientMemo::new();
    for s in summaries {
        let Some(aff) = s.fit.affinity_pct else {
            continue;
        };
        if s.preference == Some(RecipePreference::Dislike) {
            continue;
        }
        let r = c.recipe(&s.id)?;
        let res = resolve_recipe(conn, &ctx, c, r, &[], &mut memo)?;
        let a = advisor::advise(&advisor_items(c, r, &res), &focus, aff);
        if a.coverage <= 0.0 && a.adaptations.is_empty() {
            continue;
        }
        out.push(Recommendation {
            coverage: a.coverage,
            score: a.score,
            adaptations: with_records(conn, a.adaptations, &res)?,
            recipe: s,
        });
    }
    out.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.recipe.name.cmp(&b.recipe.name))
    });
    out.truncate(limit);
    Ok(out)
}

/// Guarda la receta (con las sustituciones aceptadas) como comida nueva, versión 1.
pub fn save_as_meal(conn: &mut Connection, input: SaveRecipeInput) -> AppResult<MealDetail> {
    let c = catalog()?;
    let r = c.recipe(&input.recipe_id)?;
    validate_subs(r, &input.substitutions)?;
    let ctx = load_context(conn)?;
    let res = resolve_recipe(
        conn,
        &ctx,
        c,
        r,
        &input.substitutions,
        &mut IngredientMemo::new(),
    )?;
    let Some(ids) = res
        .food_ids
        .iter()
        .cloned()
        .collect::<Option<Vec<String>>>()
    else {
        return Err(AppError::validation(
            "recipeId",
            format!(
                "Importa {} para calcular y guardar esta receta.",
                missing_sources(c, r, &res).join(" y ")
            ),
        ));
    };
    let notes: Vec<String> = input
        .substitutions
        .iter()
        .map(|s| {
            let it = &r.ingredients[s.position];
            format!(
                "{} sustituido por {} ({} g)",
                c.def(&it.key).name_es,
                res.names[s.position],
                it.grams * r.servings
            )
        })
        .collect();
    let mut tags = vec!["receta".to_string(), recipes::kind_tag(r.kind).to_string()];
    tags.extend(r.tags.iter().take(10).cloned());
    tags.dedup();
    let save = SaveMealInput {
        meal_id: None,
        name: input.name.unwrap_or_else(|| r.name.clone()),
        draft: recipes::draft(r, c, &ids),
        notes: None,
        instructions: Some(recipes::instructions(r, &notes)),
        tags,
    };
    let tx = conn.transaction()?;
    let meal_id = meals_repo::write_meal(&tx, save)?;
    let at: String = tx.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ','now')", [], |r| {
        r.get(0)
    })?;
    tx.execute(
        "INSERT INTO meal_recipe_origin (meal_id, recipe_id, recipe_catalog_version, adaptations_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            meal_id,
            r.id,
            c.version,
            serde_json::to_string(&input.substitutions).unwrap_or_else(|_| "[]".into()),
            at
        ],
    )?;
    tx.commit()?;
    meals_repo::after_meal_saved(conn, meal_id)
}

/// Borrador para abrir la receta en el constructor (exige registros importados).
pub fn builder_draft(
    conn: &Connection,
    id: &str,
    subs: &[Substitution],
) -> AppResult<crate::domain::builder::MealDraft> {
    let c = catalog()?;
    let r = c.recipe(id)?;
    validate_subs(r, subs)?;
    let ctx = load_context(conn)?;
    let res = resolve_recipe(conn, &ctx, c, r, subs, &mut IngredientMemo::new())?;
    let ids = res
        .food_ids
        .iter()
        .cloned()
        .collect::<Option<Vec<String>>>()
        .ok_or_else(|| {
            AppError::validation(
                "recipeId",
                format!(
                    "Importa {} para abrir esta receta.",
                    missing_sources(c, r, &res).join(" y ")
                ),
            )
        })?;
    Ok(recipes::draft(r, c, &ids))
}

#[cfg(test)]
pub(crate) mod tests;
