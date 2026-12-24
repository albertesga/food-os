//! Comidas guardadas (Fase 4). Cada guardado crea una versión inmutable con la instantánea que
//! calcula el motor en ese momento; los metadatos (nombre, notas, etiquetas…) se editan en sitio.
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use super::{calc_repo, foods_repo, repo::now};
use crate::domain::builder::image::{parse_data_url, to_data_url};
use crate::domain::builder::snapshot::{group_rows, nutrient_rows, GroupSnapshotRow};
use crate::domain::builder::{
    code_of, evaluate_targets, normalized_quantity, require_ingredients, BuilderIngredient,
    MealDraft, MealEvaluation, MealTarget, PlateFormat, TargetMetric, TargetPriority,
};
use crate::domain::composition::enum_parse;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::meal::{calculate_meal, MealResult};
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::preferences::learning::EventKind;
use crate::error::{AppError, AppResult};

pub const MAX_NAME: usize = 120;
pub const MAX_TEXT: usize = 10_000;
pub const MAX_TAGS: usize = 20;
pub const MAX_TAG: usize = 40;

/// Calcula el borrador con el motor y compara con sus objetivos. No persiste nada.
pub fn evaluate(conn: &Connection, draft: &MealDraft) -> AppResult<MealEvaluation> {
    draft.validate()?;
    let input = draft.calc_input();
    let foods = calc_repo::load_index(conn, input.ingredients.iter().map(|i| i.food_id.as_str()))?;
    let result = calculate_meal(&input, &foods)?;
    let targets = evaluate_targets(&result, &draft.targets, draft.margin_pct)?;
    Ok(MealEvaluation {
        result,
        targets,
        adjustable: draft.adjustable(),
    })
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveMealInput {
    /// Comida existente: se crea una versión nueva. `None`: comida nueva.
    #[serde(default)]
    pub meal_id: Option<i64>,
    pub name: String,
    pub draft: MealDraft,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: i64,
    pub version_no: i64,
    pub created_at: String,
    pub energy_kcal_per_serving: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MealVersionView {
    pub id: i64,
    pub version_no: i64,
    pub created_at: String,
    pub draft: MealDraft,
    /// Resultado del motor guardado al crear la versión (instantánea, no se recalcula).
    pub snapshot: MealEvaluation,
    pub groups: Vec<GroupSnapshotRow>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MealDetail {
    pub id: i64,
    pub name: String,
    pub notes: Option<String>,
    pub instructions: Option<String>,
    pub duplicated_from_meal_id: Option<i64>,
    pub created_at: String,
    pub updated_at: String,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub image: Option<String>,
    /// Receta de la biblioteca de la que se guardó, si la hay.
    pub recipe_id: Option<String>,
    pub version: MealVersionView,
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MealSummary {
    pub id: i64,
    pub name: String,
    pub format: PlateFormat,
    pub servings: f64,
    pub version_no: i64,
    pub ingredient_count: i64,
    pub energy_kcal_per_serving: Option<f64>,
    pub protein_g_per_serving: Option<f64>,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub has_image: bool,
    /// Receta de la biblioteca de la que se guardó, si la hay.
    pub recipe_id: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealQuery {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub favorites_only: bool,
}

fn clean_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(AppError::validation(
            "name",
            format!("El nombre debe tener entre 1 y {MAX_NAME} caracteres."),
        ));
    }
    Ok(n.to_string())
}

fn clean_text(field: &str, t: Option<String>) -> AppResult<Option<String>> {
    let t = t.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if t.as_ref().is_some_and(|s| s.chars().count() > MAX_TEXT) {
        return Err(AppError::validation(
            field,
            format!("Máximo {MAX_TEXT} caracteres."),
        ));
    }
    Ok(t)
}

fn clean_tags(tags: &[String]) -> AppResult<Vec<String>> {
    let too_many = || AppError::validation("tags", format!("Máximo {MAX_TAGS} etiquetas."));
    if tags.len() > MAX_TAGS * 4 {
        return Err(too_many());
    }
    let mut out: Vec<String> = Vec::new();
    for t in tags {
        let t = t.trim().to_lowercase();
        if t.is_empty() {
            continue;
        }
        if t.chars().count() > MAX_TAG {
            return Err(AppError::validation(
                "tags",
                format!("Cada etiqueta admite como máximo {MAX_TAG} caracteres."),
            ));
        }
        if !out.contains(&t) {
            out.push(t);
            if out.len() > MAX_TAGS {
                return Err(too_many());
            }
        }
    }
    Ok(out)
}

fn require_meal(conn: &Connection, id: i64) -> AppResult<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM meal WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(AppError::validation("id", "Comida no encontrada."))
    }
}

fn write_tags(tx: &Transaction, id: i64, tags: &[String]) -> AppResult<()> {
    tx.execute("DELETE FROM meal_tag WHERE meal_id = ?1", [id])?;
    for t in tags {
        tx.execute(
            "INSERT INTO meal_tag (meal_id, tag) VALUES (?1, ?2)",
            params![id, t],
        )?;
    }
    Ok(())
}

/// Inserta una versión nueva recalculada por el motor. Devuelve su id.
fn insert_version(tx: &Transaction, meal_id: i64, draft: &MealDraft, at: &str) -> AppResult<i64> {
    require_ingredients(draft)?;
    let eval = evaluate(tx, draft)?;
    let version_no: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version_no), 0) + 1 FROM meal_version WHERE meal_id = ?1",
        [meal_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT INTO meal_version (meal_id, version_no, plate_format, servings, target_margin_pct, engine_result_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            meal_id,
            version_no,
            code_of(&draft.format),
            draft.servings,
            draft.margin_pct,
            serde_json::to_string(&eval.result)?,
            at
        ],
    )?;
    let vid = tx.last_insert_rowid();
    for (k, (i, r)) in draft
        .ingredients
        .iter()
        .zip(&eval.result.ingredients)
        .enumerate()
    {
        tx.execute(
            "INSERT INTO meal_ingredient (version_id, position, food_id, role, allocation_json, locked)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                vid,
                k as i64,
                i.food_id,
                i.role.map(|r| code_of(&r)),
                serde_json::to_string(&i.allocation)?,
                i.locked
            ],
        )?;
        let q = &normalized_quantity(&i.quantity);
        tx.execute(
            "INSERT INTO meal_ingredient_quantity (version_id, position, amount, unit, portion_label, measured_as,
               weighed_state, user_yield_pct, label_net_g, label_drained_g, edible_amount)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                vid,
                k as i64,
                q.amount,
                code_of(&q.unit),
                q.portion_label,
                code_of(&q.measured_as),
                q.weighed_state.map(|s| code_of(&s)),
                q.user_yield_pct,
                q.label_net_g,
                q.label_drained_g,
                r.edible_as_weighed
            ],
        )?;
    }
    for t in &draft.targets {
        tx.execute(
            "INSERT INTO meal_version_target (version_id, metric, value, priority) VALUES (?1, ?2, ?3, ?4)",
            params![vid, code_of(&t.metric), t.value, code_of(&t.priority)],
        )?;
    }
    for g in group_rows(&eval.result) {
        tx.execute(
            "INSERT INTO meal_group_composition (version_id, role, grams, pct) VALUES (?1, ?2, ?3, ?4)",
            params![vid, g.role, g.grams, g.pct],
        )?;
    }
    {
        let mut st = tx.prepare_cached(
            "INSERT INTO meal_nutrient_snapshot (version_id, scope, position, nutrient_code, unit, value, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for n in nutrient_rows(&eval.result) {
            st.execute(params![
                vid,
                code_of(&n.scope),
                n.position,
                n.code,
                n.unit,
                n.value,
                n.status
            ])?;
        }
    }
    Ok(vid)
}

/// Fase 10 (importación): crea una comida nueva con su primera versión dentro de `tx`, con las
/// mismas validaciones que `save_meal` (incluidas las exclusiones estrictas). Nunca toca otra comida.
pub(crate) fn create_meal_in_tx(
    tx: &Transaction,
    name: &str,
    draft: &MealDraft,
    notes: Option<String>,
) -> AppResult<i64> {
    let name = clean_name(name)?;
    let notes = clean_text("notes", notes)?;
    draft.validate()?;
    require_ingredients(draft)?;
    let ids: Vec<&str> = draft
        .ingredients
        .iter()
        .map(|i| i.food_id.as_str())
        .collect();
    super::preferences_repo::ensure_allowed(tx, &ids)?;
    let at = now(tx)?;
    tx.execute(
        "INSERT INTO meal (name, notes, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![name, notes, at],
    )?;
    let id = tx.last_insert_rowid();
    insert_version(tx, id, draft, &at)?;
    Ok(id)
}

pub fn save_meal(conn: &mut Connection, input: SaveMealInput) -> AppResult<MealDetail> {
    let tx = conn.transaction()?;
    let id = write_meal(&tx, input)?;
    tx.commit()?;
    after_meal_saved(conn, id)
}

/// Valida y escribe la comida (y su versión) dentro de la transacción del llamador.
pub(crate) fn write_meal(tx: &rusqlite::Transaction, input: SaveMealInput) -> AppResult<i64> {
    let name = clean_name(&input.name)?;
    let notes = clean_text("notes", input.notes)?;
    let instructions = clean_text("instructions", input.instructions)?;
    let tags = clean_tags(&input.tags)?;
    input.draft.validate()?;
    require_ingredients(&input.draft)?;
    // Fase 5: las exclusiones estrictas se aplican en el backend, no solo en la UI.
    let ids: Vec<&str> = input
        .draft
        .ingredients
        .iter()
        .map(|i| i.food_id.as_str())
        .collect();
    super::preferences_repo::ensure_allowed(tx, &ids)?;
    let at = now(tx)?;
    let id = match input.meal_id {
        Some(id) => {
            require_meal(tx, id)?;
            tx.execute(
                "UPDATE meal SET name = ?2, notes = ?3, instructions = ?4, updated_at = ?5 WHERE id = ?1",
                params![id, name, notes, instructions, at],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO meal (name, notes, instructions, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
                params![name, notes, instructions, at],
            )?;
            tx.last_insert_rowid()
        }
    };
    insert_version(tx, id, &input.draft, &at)?;
    write_tags(tx, id, &tags)?;
    Ok(id)
}

/// Tras confirmar el guardado: aprendizaje (secundario) y ficha.
pub(crate) fn after_meal_saved(conn: &mut Connection, id: i64) -> AppResult<MealDetail> {
    // El aprendizaje es secundario: un fallo aquí no debe hacer parecer fallido un guardado ya hecho.
    let _ = super::preferences_repo::record_meal_event(conn, EventKind::MealSaved, id);
    get_meal(conn, id, None)
}

pub(crate) fn load_draft(conn: &Connection, vid: i64) -> AppResult<(MealDraft, String)> {
    let (format, servings, margin, json): (String, f64, f64, String) = conn.query_row(
        "SELECT plate_format, servings, target_margin_pct, engine_result_json FROM meal_version WHERE id = ?1",
        [vid],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let mut st = conn.prepare_cached(
        "SELECT i.food_id, i.role, i.allocation_json, i.locked, q.amount, q.unit, q.portion_label, q.measured_as,
                q.weighed_state, q.user_yield_pct, q.label_net_g, q.label_drained_g
         FROM meal_ingredient i JOIN meal_ingredient_quantity q USING (version_id, position)
         WHERE i.version_id = ?1 ORDER BY i.position",
    )?;
    let rows = st.query_map([vid], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, bool>(3)?,
            r.get::<_, f64>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, String>(7)?,
            r.get::<_, Option<String>>(8)?,
            r.get::<_, Option<f64>>(9)?,
            r.get::<_, Option<f64>>(10)?,
            r.get::<_, Option<f64>>(11)?,
        ))
    })?;
    let bad = || AppError::State("comida guardada con datos no reconocidos".into());
    let mut ingredients = Vec::new();
    for row in rows {
        let (
            food_id,
            role,
            alloc,
            locked,
            amount,
            unit,
            label,
            measured,
            weighed,
            yld,
            net,
            drained,
        ) = row?;
        ingredients.push(BuilderIngredient {
            food_id,
            role: role.as_deref().and_then(CulinaryRole::parse),
            allocation: serde_json::from_str(&alloc)?,
            locked,
            quantity: QuantityInput {
                amount,
                unit: enum_parse(&unit).ok_or_else(bad)?,
                portion_label: label,
                measured_as: enum_parse(&measured).ok_or_else(bad)?,
                label_net_g: net,
                label_drained_g: drained,
                weighed_state: weighed.as_deref().and_then(enum_parse),
                user_yield_pct: yld,
            },
        });
    }
    let targets = conn
        .prepare_cached(
            "SELECT metric, value, priority FROM meal_version_target WHERE version_id = ?1 ORDER BY metric",
        )?
        .query_map([vid], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(m, value, p)| {
            Ok(MealTarget {
                metric: TargetMetric::parse(&m).ok_or_else(bad)?,
                value,
                priority: enum_parse::<TargetPriority>(&p).ok_or_else(bad)?,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;
    Ok((
        MealDraft {
            format: PlateFormat::parse(&format).ok_or_else(bad)?,
            servings,
            ingredients,
            targets,
            margin_pct: margin,
        },
        json,
    ))
}

/// Receta de la biblioteca de la que procede una comida guardada. `None` también si esa receta se
/// retiró del catálogo: la comida se muestra entonces con su propia copia, que no cambia.
pub fn recipe_id_of(conn: &Connection, meal_id: i64) -> AppResult<Option<String>> {
    let id: Option<String> = conn
        .prepare_cached("SELECT recipe_id FROM meal_recipe_origin WHERE meal_id = ?1")?
        .query_row([meal_id], |r| r.get(0))
        .optional()?;
    let catalog = crate::domain::recipes::catalog()?;
    Ok(id.filter(|id| catalog.recipe(id).is_ok()))
}

fn tags_of(conn: &Connection, id: i64) -> AppResult<Vec<String>> {
    Ok(conn
        .prepare_cached("SELECT tag FROM meal_tag WHERE meal_id = ?1 ORDER BY tag")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

fn per_serving(conn: &Connection, vid: i64, code: &str) -> AppResult<Option<f64>> {
    Ok(conn
        .query_row(
            "SELECT value FROM meal_nutrient_snapshot WHERE version_id = ?1 AND scope = 'per_serving' AND position = -1 AND nutrient_code = ?2",
            params![vid, code],
            |r| r.get(0),
        )
        .optional()?
        .flatten())
}

/// Comida con la versión pedida (o la última) y su instantánea guardada.
pub fn get_meal(conn: &Connection, id: i64, version_no: Option<i64>) -> AppResult<MealDetail> {
    let meal = conn
        .query_row(
            "SELECT m.name, m.notes, m.instructions, m.duplicated_from_meal_id, m.created_at, m.updated_at,
                    EXISTS (SELECT 1 FROM meal_favorite f WHERE f.meal_id = m.id)
             FROM meal m WHERE m.id = ?1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, bool>(6)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| AppError::validation("id", "Comida no encontrada."))?;
    let versions: Vec<(i64, i64, String)> = conn
        .prepare_cached(
            "SELECT id, version_no, created_at FROM meal_version WHERE meal_id = ?1 ORDER BY version_no DESC",
        )?
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let (vid, vno, vat) = match version_no {
        Some(n) => versions.iter().find(|v| v.1 == n),
        None => versions.first(),
    }
    .cloned()
    .ok_or_else(|| AppError::validation("version", "Versión no encontrada."))?;
    let (draft, json) = load_draft(conn, vid)?;
    let result: MealResult = serde_json::from_str(&json)?;
    let targets = evaluate_targets(&result, &draft.targets, draft.margin_pct)?;
    let groups = conn
        .prepare_cached(
            "SELECT role, grams, pct FROM meal_group_composition WHERE version_id = ?1 ORDER BY role",
        )?
        .query_map([vid], |r| {
            Ok(GroupSnapshotRow {
                role: r.get(0)?,
                grams: r.get(1)?,
                pct: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let image = conn
        .query_row(
            "SELECT mime, data FROM meal_image WHERE meal_id = ?1",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)),
        )
        .optional()?
        .map(|(m, d)| to_data_url(&m, &d));
    let versions = versions
        .iter()
        .map(|(vid, no, at)| {
            Ok(VersionSummary {
                id: *vid,
                version_no: *no,
                created_at: at.clone(),
                energy_kcal_per_serving: per_serving(conn, *vid, "energy_kcal")?,
            })
        })
        .collect::<AppResult<Vec<_>>>()?;
    let adjustable = draft.adjustable();
    Ok(MealDetail {
        id,
        name: meal.0,
        notes: meal.1,
        instructions: meal.2,
        duplicated_from_meal_id: meal.3,
        created_at: meal.4,
        updated_at: meal.5,
        favorite: meal.6,
        tags: tags_of(conn, id)?,
        image,
        recipe_id: recipe_id_of(conn, id)?,
        version: MealVersionView {
            id: vid,
            version_no: vno,
            created_at: vat,
            draft,
            snapshot: MealEvaluation {
                result,
                targets,
                adjustable,
            },
            groups,
        },
        versions,
    })
}

/// id, nombre, versión, formato, raciones, nº versión, actualizada, nº ingredientes, favorita, imagen.
type ListRow = (i64, String, i64, String, f64, i64, String, i64, bool, bool);

pub fn list_meals(conn: &Connection, q: &MealQuery) -> AppResult<Vec<MealSummary>> {
    if q.text
        .as_ref()
        .is_some_and(|t| t.chars().count() > MAX_NAME)
        || q.tag.as_ref().is_some_and(|t| t.chars().count() > MAX_TAG)
    {
        return Err(AppError::validation("query", "Búsqueda demasiado larga."));
    }
    let text = q
        .text
        .as_deref()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty());
    let tag = q
        .tag
        .as_deref()
        .map(|t| t.trim().to_lowercase())
        .filter(|t| !t.is_empty());
    let mut st = conn.prepare(
        "SELECT m.id, m.name, v.id, v.plate_format, v.servings, v.version_no, m.updated_at,
                (SELECT COUNT(*) FROM meal_ingredient i WHERE i.version_id = v.id),
                EXISTS (SELECT 1 FROM meal_favorite f WHERE f.meal_id = m.id),
                EXISTS (SELECT 1 FROM meal_image im WHERE im.meal_id = m.id)
         FROM meal m
         JOIN meal_version v ON v.meal_id = m.id
          AND v.version_no = (SELECT MAX(version_no) FROM meal_version WHERE meal_id = m.id)
         WHERE (?1 IS NULL OR instr(lower(m.name), ?1) > 0)
           AND (?2 IS NULL OR EXISTS (SELECT 1 FROM meal_tag t WHERE t.meal_id = m.id AND t.tag = ?2))
           AND (?3 = 0 OR EXISTS (SELECT 1 FROM meal_favorite f WHERE f.meal_id = m.id))
         ORDER BY m.updated_at DESC, m.id DESC",
    )?;
    let rows: Vec<ListRow> = st
        .query_map(params![text, tag, q.favorites_only], |r| {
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
            ))
        })?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(
            |(id, name, vid, format, servings, vno, updated, count, fav, img)| {
                Ok(MealSummary {
                    id,
                    name,
                    format: PlateFormat::parse(&format).unwrap_or_default(),
                    servings,
                    version_no: vno,
                    ingredient_count: count,
                    energy_kcal_per_serving: per_serving(conn, vid, "energy_kcal")?,
                    protein_g_per_serving: per_serving(conn, vid, "protein")?,
                    favorite: fav,
                    tags: tags_of(conn, id)?,
                    has_image: img,
                    recipe_id: recipe_id_of(conn, id)?,
                    updated_at: updated,
                })
            },
        )
        .collect()
}

pub fn duplicate_meal(conn: &mut Connection, id: i64) -> AppResult<MealDetail> {
    let src = get_meal(conn, id, None)?;
    let suffix = " (copia)";
    let base: String = src
        .name
        .chars()
        .take(MAX_NAME - suffix.chars().count())
        .collect();
    let at = now(conn)?;
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO meal (name, notes, instructions, duplicated_from_meal_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![format!("{base}{suffix}"), src.notes, src.instructions, id, at],
    )?;
    let new_id = tx.last_insert_rowid();
    insert_version(&tx, new_id, &src.version.draft, &at)?;
    write_tags(&tx, new_id, &src.tags)?;
    tx.commit()?;
    let _ = super::preferences_repo::record_meal_event(conn, EventKind::MealRepeated, new_id);
    get_meal(conn, new_id, None)
}

/// «No me gustó»: alimenta el aprendizaje (si está activado). No modifica la comida.
pub fn mark_disliked(conn: &mut Connection, id: i64) -> AppResult<()> {
    require_meal(conn, id)?;
    super::preferences_repo::record_meal_event(conn, EventKind::MealDisliked, id)
}

pub fn rename_meal(conn: &Connection, id: i64, name: &str) -> AppResult<MealDetail> {
    let name = clean_name(name)?;
    require_meal(conn, id)?;
    conn.execute(
        "UPDATE meal SET name = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, name, now(conn)?],
    )?;
    get_meal(conn, id, None)
}

pub fn update_details(
    conn: &Connection,
    id: i64,
    notes: Option<String>,
    instructions: Option<String>,
) -> AppResult<MealDetail> {
    let notes = clean_text("notes", notes)?;
    let instructions = clean_text("instructions", instructions)?;
    require_meal(conn, id)?;
    conn.execute(
        "UPDATE meal SET notes = ?2, instructions = ?3, updated_at = ?4 WHERE id = ?1",
        params![id, notes, instructions, now(conn)?],
    )?;
    get_meal(conn, id, None)
}

pub fn set_favorite(conn: &Connection, id: i64, favorite: bool) -> AppResult<bool> {
    require_meal(conn, id)?;
    if favorite {
        conn.execute(
            "INSERT OR IGNORE INTO meal_favorite (meal_id, created_at) VALUES (?1, ?2)",
            params![id, now(conn)?],
        )?;
    } else {
        conn.execute("DELETE FROM meal_favorite WHERE meal_id = ?1", [id])?;
    }
    Ok(favorite)
}

pub fn set_tags(conn: &mut Connection, id: i64, tags: &[String]) -> AppResult<Vec<String>> {
    let tags = clean_tags(tags)?;
    require_meal(conn, id)?;
    let at = now(conn)?;
    let tx = conn.transaction()?;
    write_tags(&tx, id, &tags)?;
    tx.execute(
        "UPDATE meal SET updated_at = ?2 WHERE id = ?1",
        params![id, at],
    )?;
    tx.commit()?;
    tags_of(conn, id)
}

pub fn list_all_tags(conn: &Connection) -> AppResult<Vec<String>> {
    Ok(conn
        .prepare("SELECT DISTINCT tag FROM meal_tag ORDER BY tag")?
        .query_map([], |r| r.get(0))?
        .collect::<Result<_, _>>()?)
}

/// Sustituye (o quita, con `None`) la imagen de la comida.
pub fn set_image(conn: &Connection, id: i64, data_url: Option<&str>) -> AppResult<bool> {
    require_meal(conn, id)?;
    match data_url {
        Some(url) => {
            let (mime, data) = parse_data_url(url)?;
            conn.execute(
                "INSERT INTO meal_image (meal_id, mime, data, created_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (meal_id) DO UPDATE SET mime = excluded.mime, data = excluded.data, created_at = excluded.created_at",
                params![id, mime, data, now(conn)?],
            )?;
            Ok(true)
        }
        None => {
            conn.execute("DELETE FROM meal_image WHERE meal_id = ?1", [id])?;
            Ok(false)
        }
    }
}

/// Alimentos de las comidas guardadas, el más reciente primero y sin repetir.
pub fn recent_foods(conn: &Connection, limit: u32) -> AppResult<Vec<foods_repo::FoodSummary>> {
    let ids: Vec<String> = conn
        .prepare(
            "SELECT i.food_id FROM meal_ingredient i JOIN meal_version v ON v.id = i.version_id
             GROUP BY i.food_id ORDER BY MAX(v.created_at) DESC, MAX(v.id) DESC LIMIT ?1",
        )?
        .query_map([limit.clamp(1, 100)], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.iter().map(|id| foods_repo::summary(conn, id)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::foods_repo::{create_job, run_import, ConflictPolicy, ImportSpec};
    use crate::db::open_in_memory;
    use crate::domain::builder::DeviationStatus;
    use crate::domain::engine::fixtures::close;
    use crate::domain::engine::totals::find;
    use crate::import::{self, ImportFormat};

    /// Valores reales de USDA SR Legacy (FDC 171477 pollo asado, 170379 brócoli crudo), por 100 g.
    const CSV: &str = "source_food_id,name,preparation_state,energy_kcal,protein,carbohydrate_total,fiber,fat_total\n\
        171477,\"Chicken, broilers or fryers, breast, meat only, cooked, roasted\",roasted,165,31.02,0,0,3.57\n\
        170379,\"Broccoli, raw\",raw,34,2.82,6.64,2.6,0.37\n";
    const CHICKEN: &str = "usda-fdc-sr-legacy:171477";
    const BROCCOLI: &str = "usda-fdc-sr-legacy:170379";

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
        assert_eq!(j.imported, 2, "{j:?}");
        c
    }

    fn ing(id: &str, g: f64, role: CulinaryRole, locked: bool) -> BuilderIngredient {
        BuilderIngredient {
            food_id: id.into(),
            quantity: QuantityInput::grams(g),
            role: Some(role),
            allocation: vec![],
            locked,
        }
    }

    fn draft(chicken_g: f64) -> MealDraft {
        MealDraft {
            format: PlateFormat::Bowl,
            servings: 1.0,
            ingredients: vec![
                ing(CHICKEN, chicken_g, CulinaryRole::Protein, true),
                ing(BROCCOLI, 200.0, CulinaryRole::Vegetable, false),
            ],
            targets: vec![MealTarget {
                metric: TargetMetric::ProteinG,
                value: 60.0,
                priority: TargetPriority::Mandatory,
            }],
            margin_pct: 5.0,
        }
    }

    fn input(meal_id: Option<i64>, chicken_g: f64) -> SaveMealInput {
        SaveMealInput {
            meal_id,
            name: "Bowl de pollo".into(),
            draft: draft(chicken_g),
            notes: Some("nota".into()),
            instructions: None,
            tags: vec!["Cena".into(), "cena".into(), "rápida".into()],
        }
    }

    #[test]
    fn evalua_con_valores_reales() {
        let c = setup();
        let e = evaluate(&c, &draft(150.0)).unwrap();
        // 150 g × 31,02 / 100 + 200 g × 2,82 / 100 = 46,53 + 5,64 = 52,17 g
        let p = find(&e.result.total, "protein").unwrap().value.unwrap();
        assert!(close(p, 52.17));
        assert_eq!(e.adjustable, vec![1]);
        assert_eq!(e.targets.deviations[0].status, DeviationStatus::Below);
    }

    #[test]
    fn guardar_versionar_y_conservar_historico() {
        let mut c = setup();
        let m = save_meal(&mut c, input(None, 150.0)).unwrap();
        assert_eq!(m.version.version_no, 1);
        assert_eq!(m.tags, vec!["cena", "rápida"]);
        assert!(m.version.draft.ingredients[0].locked);
        let m2 = save_meal(&mut c, input(Some(m.id), 200.0)).unwrap();
        assert_eq!(
            (m2.id, m2.version.version_no, m2.versions.len()),
            (m.id, 2, 2)
        );
        let v1 = get_meal(&c, m.id, Some(1)).unwrap();
        assert_eq!(v1.version.draft.ingredients[0].quantity.amount, 150.0);
        let kcal = |d: &MealDetail| {
            find(&d.version.snapshot.result.total, "energy_kcal")
                .unwrap()
                .value
                .unwrap()
        };
        assert!(close(kcal(&v1), 150.0 * 1.65 + 200.0 * 0.34));
        assert!(close(kcal(&m2), 200.0 * 1.65 + 200.0 * 0.34));
        let veg = v1
            .version
            .groups
            .iter()
            .find(|g| g.role == "vegetable")
            .unwrap();
        assert!(close(veg.grams, 200.0));
        // Inmutable
        for sql in [
            "UPDATE meal_nutrient_snapshot SET value = 0",
            "DELETE FROM meal_nutrient_snapshot",
            "UPDATE meal_ingredient_quantity SET amount = 1",
            "UPDATE meal_version SET servings = 2",
            "DELETE FROM meal_version_target",
            "UPDATE meal_group_composition SET grams = 1",
            "DELETE FROM meal",
            "INSERT INTO meal_version_target (version_id, metric, value, priority) VALUES (1, 'fat_g', 1, 'mandatory')",
            "INSERT INTO meal_group_composition (version_id, role, grams) VALUES (1, 'fruit', 1)",
            "INSERT OR REPLACE INTO meal_nutrient_snapshot (version_id, scope, position, nutrient_code, unit, value, status) VALUES (1, 'total', -1, 'protein', 'g', 0, 'complete')",
        ] {
            assert!(c.execute(sql, []).is_err(), "{sql}");
        }
    }

    #[test]
    fn duplicar_renombrar_favorito_etiquetas_imagen_y_lista() {
        let mut c = setup();
        let m = save_meal(&mut c, input(None, 150.0)).unwrap();
        let d = duplicate_meal(&mut c, m.id).unwrap();
        assert_eq!(d.name, "Bowl de pollo (copia)");
        assert_eq!(d.duplicated_from_meal_id, Some(m.id));
        assert_eq!(d.version.draft, m.version.draft);
        assert_eq!(get_meal(&c, m.id, None).unwrap().name, "Bowl de pollo");
        rename_meal(&c, d.id, "Otro").unwrap();
        assert!(rename_meal(&c, d.id, "  ").is_err());
        let up = update_details(&c, d.id, None, Some("Hornear 20 min".into())).unwrap();
        assert_eq!(up.instructions.as_deref(), Some("Hornear 20 min"));
        assert_eq!(up.version.version_no, 1); // metadatos: sin versión nueva
        set_favorite(&c, m.id, true).unwrap();
        set_tags(&mut c, d.id, &["comida".into()]).unwrap();
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2];
        set_image(&c, d.id, Some(&to_data_url("image/png", &png))).unwrap();
        assert!(set_image(&c, d.id, Some("data:image/gif;base64,R0lGODlh")).is_err());
        assert_eq!(
            get_meal(&c, d.id, None).unwrap().image.unwrap(),
            to_data_url("image/png", &png)
        );
        let all = list_meals(&c, &MealQuery::default()).unwrap();
        assert_eq!(all.len(), 2);
        let favs = list_meals(
            &c,
            &MealQuery {
                favorites_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(favs.iter().map(|m| m.id).collect::<Vec<_>>(), vec![m.id]);
        let by_tag = list_meals(
            &c,
            &MealQuery {
                tag: Some("Comida".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(by_tag.len(), 1);
        assert!(by_tag[0].has_image);
        let by_text = list_meals(
            &c,
            &MealQuery {
                text: Some("otro".into()),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(by_text.len(), 1);
        assert!(close(
            favs[0].energy_kcal_per_serving.unwrap(),
            150.0 * 1.65 + 200.0 * 0.34
        ));
        assert_eq!(list_all_tags(&c).unwrap(), vec!["cena", "comida", "rápida"]);
    }

    #[test]
    fn recientes_sin_repetir() {
        let mut c = setup();
        save_meal(&mut c, input(None, 150.0)).unwrap();
        let r = recent_foods(&c, 10).unwrap();
        let mut ids: Vec<_> = r.iter().map(|f| f.id.as_str()).collect();
        ids.sort();
        assert_eq!(ids, vec![BROCCOLI, CHICKEN]);
    }

    #[test]
    fn rechaza_vacia_e_inexistente() {
        let mut c = setup();
        let mut i = input(None, 150.0);
        i.draft.ingredients.clear();
        assert!(save_meal(&mut c, i).is_err());
        assert!(save_meal(&mut c, input(Some(99), 150.0)).is_err());
        assert!(get_meal(&c, 99, None).is_err());
        let n: i64 = c
            .query_row("SELECT COUNT(*) FROM meal", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0);
    }
}
