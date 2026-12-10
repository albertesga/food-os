//! Repositorios. SQL siempre parametrizado. Los datos de salud nunca se registran en logs.
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use crate::domain::cooking::CookingPreferences;
use crate::domain::foods::{
    Allergen, Allergies, Food, Intolerance, PatternChoice, PreferenceLevel, Restrictions,
};
use crate::domain::meals::{MealComputed, MealInput, MealPlan, NutrientValues};
use crate::domain::nutrition::{DailyTargets, Micronutrient};
use crate::domain::profile::{Goal, Goals, Profile};
use crate::error::{AppError, AppResult};

fn s<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn e<T: DeserializeOwned>(v: String) -> rusqlite::Result<T> {
    serde_json::from_value(serde_json::Value::String(v.clone())).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(err))
    })
}

pub fn now(conn: &Connection) -> AppResult<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |r| {
            r.get(0)
        })?,
    )
}

// ── Perfil ──────────────────────────────────────────────────────────────────

pub fn get_profile(conn: &Connection) -> AppResult<Option<Profile>> {
    Ok(conn
        .query_row(
            "SELECT nickname, age_years, sex, height_cm, weight_kg, target_weight_kg, waist_cm, activity_level,
                    occupation, daily_activity, training_days_per_week, strength_training, weight_goal, mass_unit, length_unit
             FROM user_profile WHERE id = 1",
            [],
            |r| {
                Ok(Profile {
                    nickname: r.get(0)?,
                    age_years: r.get(1)?,
                    sex: r.get::<_, Option<String>>(2)?.map(e).transpose()?,
                    height_cm: r.get(3)?,
                    weight_kg: r.get(4)?,
                    target_weight_kg: r.get(5)?,
                    waist_cm: r.get(6)?,
                    activity_level: e(r.get(7)?)?,
                    occupation: r.get(8)?,
                    daily_activity: e(r.get(9)?)?,
                    training_days_per_week: r.get(10)?,
                    strength_training: r.get(11)?,
                    weight_goal: e(r.get(12)?)?,
                    mass_unit: e(r.get(13)?)?,
                    length_unit: e(r.get(14)?)?,
                })
            },
        )
        .optional()?)
}

pub fn upsert_profile(conn: &Connection, p: &Profile) -> AppResult<()> {
    let ts = now(conn)?;
    conn.execute(
        "INSERT INTO user_profile (id, nickname, age_years, sex, height_cm, weight_kg, target_weight_kg, waist_cm,
            activity_level, occupation, daily_activity, training_days_per_week, strength_training, weight_goal,
            mass_unit, length_unit, updated_at)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT (id) DO UPDATE SET nickname = excluded.nickname, age_years = excluded.age_years, sex = excluded.sex,
            height_cm = excluded.height_cm, weight_kg = excluded.weight_kg, target_weight_kg = excluded.target_weight_kg,
            waist_cm = excluded.waist_cm, activity_level = excluded.activity_level, occupation = excluded.occupation,
            daily_activity = excluded.daily_activity, training_days_per_week = excluded.training_days_per_week,
            strength_training = excluded.strength_training, weight_goal = excluded.weight_goal,
            mass_unit = excluded.mass_unit, length_unit = excluded.length_unit, updated_at = excluded.updated_at",
        params![
            p.nickname,
            p.age_years,
            p.sex.map(s),
            p.height_cm,
            p.weight_kg,
            p.target_weight_kg,
            p.waist_cm,
            s(p.activity_level),
            p.occupation,
            s(p.daily_activity),
            p.training_days_per_week,
            p.strength_training,
            s(p.weight_goal),
            s(p.mass_unit),
            s(p.length_unit),
            ts
        ],
    )?;
    Ok(())
}

// ── Objetivos ───────────────────────────────────────────────────────────────

pub fn get_goals(conn: &Connection) -> AppResult<Option<Goals>> {
    let mut st = conn.prepare("SELECT goal, is_primary FROM nutrition_goal ORDER BY rowid")?;
    let rows: Vec<(Goal, bool)> = st
        .query_map([], |r| Ok((e(r.get(0)?)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let Some(primary) = rows.iter().find(|(_, p)| *p).map(|(g, _)| *g) else {
        return Ok(None);
    };
    Ok(Some(Goals {
        primary,
        secondary: rows
            .into_iter()
            .filter(|(_, p)| !p)
            .map(|(g, _)| g)
            .collect(),
    }))
}

pub fn save_goals(tx: &Transaction, g: &Goals) -> AppResult<()> {
    tx.execute("DELETE FROM nutrition_goal", [])?;
    tx.execute(
        "INSERT INTO nutrition_goal (goal, is_primary) VALUES (?1, 1)",
        params![s(g.primary)],
    )?;
    for sg in &g.secondary {
        tx.execute(
            "INSERT INTO nutrition_goal (goal, is_primary) VALUES (?1, 0)",
            params![s(*sg)],
        )?;
    }
    Ok(())
}

// ── Objetivos diarios (versionados) ─────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyTargetsVersion {
    pub id: i64,
    pub created_at: String,
    #[serde(flatten)]
    pub targets: DailyTargets,
}

pub fn current_targets(conn: &Connection) -> AppResult<Option<DailyTargetsVersion>> {
    let row = conn
        .query_row(
            "SELECT id, created_at, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g, method, estimate_json
             FROM daily_nutrition_target ORDER BY id DESC LIMIT 1",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    NutrientValues {
                        energy_kcal: r.get(2)?,
                        protein_g: r.get(3)?,
                        carbs_g: r.get(4)?,
                        fat_g: r.get(5)?,
                        fiber_g: r.get(6)?,
                        vegetables_g: r.get(7)?,
                        fruit_g: r.get(8)?,
                    },
                    e(r.get(9)?)?,
                    r.get::<_, Option<String>>(10)?,
                ))
            },
        )
        .optional()?;
    let Some((id, created_at, values, method, est)) = row else {
        return Ok(None);
    };
    let mut st = conn.prepare("SELECT nutrient, amount, unit FROM micronutrient_target WHERE target_id = ?1 ORDER BY nutrient")?;
    let micronutrients = st
        .query_map([id], |r| {
            Ok(Micronutrient {
                nutrient: r.get(0)?,
                amount: r.get(1)?,
                unit: r.get(2)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Some(DailyTargetsVersion {
        id,
        created_at,
        targets: DailyTargets {
            values,
            micronutrients,
            method,
            estimate: est.map(|j| serde_json::from_str(&j)).transpose()?,
        },
    }))
}

pub fn insert_targets(tx: &Transaction, t: &DailyTargets) -> AppResult<i64> {
    let ts = now(tx)?;
    let v = &t.values;
    tx.execute(
        "INSERT INTO daily_nutrition_target (created_at, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g, method, estimate_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            ts,
            v.energy_kcal,
            v.protein_g,
            v.carbs_g,
            v.fat_g,
            v.fiber_g,
            v.vegetables_g,
            v.fruit_g,
            s(t.method),
            t.estimate.as_ref().map(|j| j.to_string())
        ],
    )?;
    let id = tx.last_insert_rowid();
    for m in &t.micronutrients {
        tx.execute(
            "INSERT INTO micronutrient_target (target_id, nutrient, amount, unit) VALUES (?1, ?2, ?3, ?4)",
            params![id, m.nutrient, m.amount, m.unit],
        )?;
    }
    Ok(id)
}

pub fn count_target_versions(conn: &Connection) -> AppResult<i64> {
    Ok(
        conn.query_row("SELECT COUNT(*) FROM daily_nutrition_target", [], |r| {
            r.get(0)
        })?,
    )
}

// ── Comidas ─────────────────────────────────────────────────────────────────

pub fn get_meal_inputs(conn: &Connection) -> AppResult<Vec<MealInput>> {
    let mut st = conn.prepare(
        "SELECT m.name, m.time_hhmm, m.meal_type, m.energy_share_pct, t.manual_json
         FROM meal_schedule m LEFT JOIN meal_target t ON t.meal_id = m.id ORDER BY m.position",
    )?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                e(r.get(2)?)?,
                r.get::<_, Option<f64>>(3)?,
                r.get::<_, Option<String>>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(name, time_hhmm, meal_type, energy_share_pct, manual)| {
            Ok(MealInput {
                name,
                time_hhmm,
                meal_type,
                energy_share_pct,
                manual: manual
                    .map(|j| serde_json::from_str(&j))
                    .transpose()?
                    .unwrap_or_default(),
            })
        })
        .collect()
}

/// El horario es configuración actual (no historial): se reemplaza entero.
pub fn save_meals(tx: &Transaction, plan: &MealPlan) -> AppResult<()> {
    tx.execute("DELETE FROM meal_schedule", [])?;
    for MealComputed {
        position,
        input,
        targets,
    } in &plan.meals
    {
        tx.execute(
            "INSERT INTO meal_schedule (position, name, time_hhmm, meal_type, energy_share_pct) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![*position as i64, input.name, input.time_hhmm, s(input.meal_type), input.energy_share_pct],
        )?;
        let id = tx.last_insert_rowid();
        let t = targets;
        tx.execute(
            "INSERT INTO meal_target (meal_id, energy_kcal, protein_g, carbs_g, fat_g, fiber_g, vegetables_g, fruit_g, manual_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, t.energy_kcal, t.protein_g, t.carbs_g, t.fat_g, t.fiber_g, t.vegetables_g, t.fruit_g, serde_json::to_string(&input.manual)?],
        )?;
    }
    Ok(())
}

// ── Alimentos y preferencias ────────────────────────────────────────────────

pub fn list_foods(conn: &Connection) -> AppResult<Vec<Food>> {
    let mut al: HashMap<String, Vec<Allergen>> = HashMap::new();
    let mut st = conn.prepare("SELECT food_id, allergen FROM food_allergen")?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (f, a) = row?;
        if let Some(a) = Allergen::parse(&a) {
            al.entry(f).or_default().push(a);
        }
    }
    let mut st = conn.prepare(
        "SELECT id, name_es, category, culinary_role, origin, emoji FROM food WHERE kind = 'concept' ORDER BY sort_order",
    )?;
    let foods = st
        .query_map([], |r| {
            let id: String = r.get(0)?;
            Ok(Food {
                allergens: al.get(&id).cloned().unwrap_or_default(),
                id,
                name: r.get(1)?,
                category: r.get(2)?,
                culinary_role: r.get(3)?,
                origin: e(r.get(4)?)?,
                emoji: r.get(5)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(foods)
}

pub fn get_preferences(conn: &Connection) -> AppResult<HashMap<String, PreferenceLevel>> {
    let mut st = conn.prepare("SELECT food_id, level FROM food_preference")?;
    let mut map: HashMap<String, PreferenceLevel> = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, e(r.get(1)?)?)))?
        .collect::<Result<_, _>>()?;
    for f in get_exclusions(conn)? {
        map.insert(f, PreferenceLevel::Exclude);
    }
    Ok(map)
}

pub fn get_exclusions(conn: &Connection) -> AppResult<HashSet<String>> {
    let mut st = conn.prepare(
        "SELECT scope_value FROM exclusion_rule WHERE kind = 'personal' AND scope = 'food'",
    )?;
    let set = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<_, _>>()?;
    Ok(set)
}

pub fn set_preference(tx: &Transaction, food_id: &str, level: PreferenceLevel) -> AppResult<()> {
    let ts = now(tx)?;
    tx.execute("DELETE FROM food_preference WHERE food_id = ?1", [food_id])?;
    tx.execute(
        "DELETE FROM exclusion_rule WHERE kind = 'personal' AND scope = 'food' AND scope_value = ?1",
        [food_id],
    )?;
    match level {
        // «Excluido» es una exclusión estricta de tipo personal (Fase 5), no una preferencia blanda.
        PreferenceLevel::Exclude => {
            tx.execute(
                "INSERT INTO exclusion_rule (kind, scope, scope_value, created_at) VALUES ('personal', 'food', ?1, ?2)",
                params![food_id, ts],
            )?;
        }
        PreferenceLevel::Neutral => {} // sin valoración = neutral
        other => {
            tx.execute(
                "INSERT INTO food_preference (food_id, level, updated_at) VALUES (?1, ?2, ?3)",
                params![food_id, s(other), ts],
            )?;
        }
    }
    Ok(())
}

// ── Restricciones ───────────────────────────────────────────────────────────

pub fn get_restrictions(conn: &Connection) -> AppResult<Restrictions> {
    let mut allergies = Allergies {
        allergens: vec![],
        food_ids: vec![],
    };
    let mut st = conn.prepare("SELECT allergen, food_id FROM food_allergy ORDER BY id")?;
    for row in st.query_map([], |r| {
        Ok((
            r.get::<_, Option<String>>(0)?,
            r.get::<_, Option<String>>(1)?,
        ))
    })? {
        match row? {
            (Some(a), _) => allergies.allergens.extend(Allergen::parse(&a)),
            (None, Some(f)) => allergies.food_ids.push(f),
            _ => {}
        }
    }
    let mut st = conn.prepare(
        "SELECT allergen, food_id, label, severity, strict FROM food_intolerance ORDER BY id",
    )?;
    let intolerances = st
        .query_map([], |r| {
            Ok(Intolerance {
                allergen: r
                    .get::<_, Option<String>>(0)?
                    .and_then(|a| Allergen::parse(&a)),
                food_id: r.get(1)?,
                label: r.get(2)?,
                severity: e(r.get(3)?)?,
                strict: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    let pattern = conn
        .query_row(
            "SELECT pattern, custom_label FROM dietary_pattern WHERE id = 1",
            [],
            |r| {
                Ok(PatternChoice {
                    pattern: e(r.get(0)?)?,
                    custom_label: r.get(1)?,
                })
            },
        )
        .optional()?
        .unwrap_or_else(|| Restrictions::default().pattern);
    Ok(Restrictions {
        allergies,
        intolerances,
        pattern,
    })
}

pub fn food_exists(conn: &Connection, id: &str) -> AppResult<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM food WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?)
}

pub fn save_restrictions(tx: &Transaction, r: &Restrictions) -> AppResult<()> {
    for f in r
        .allergies
        .food_ids
        .iter()
        .chain(r.intolerances.iter().filter_map(|i| i.food_id.as_ref()))
    {
        if !food_exists(tx, f)? {
            return Err(AppError::validation("foodId", "Alimento desconocido."));
        }
    }
    tx.execute("DELETE FROM food_allergy", [])?;
    for a in &r.allergies.allergens {
        tx.execute(
            "INSERT INTO food_allergy (allergen) VALUES (?1)",
            [a.as_str()],
        )?;
    }
    for f in &r.allergies.food_ids {
        tx.execute("INSERT INTO food_allergy (food_id) VALUES (?1)", [f])?;
    }
    tx.execute("DELETE FROM food_intolerance", [])?;
    for i in &r.intolerances {
        tx.execute(
            "INSERT INTO food_intolerance (allergen, food_id, label, severity, strict) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![i.allergen.map(|a| a.as_str()), i.food_id, i.label, s(i.severity), i.strict],
        )?;
    }
    tx.execute(
        "INSERT INTO dietary_pattern (id, pattern, custom_label) VALUES (1, ?1, ?2)
         ON CONFLICT (id) DO UPDATE SET pattern = excluded.pattern, custom_label = excluded.custom_label",
        params![s(r.pattern.pattern), r.pattern.custom_label],
    )?;
    Ok(())
}

// ── Cocina ──────────────────────────────────────────────────────────────────

pub fn get_cooking(conn: &Connection) -> AppResult<Option<CookingPreferences>> {
    let base = conn
        .query_row(
            "SELECT max_prep_time, batch_cooking, temperature, budget, ingredients_per_meal, repeat_meals_ok FROM cooking_preference WHERE id = 1",
            [],
            |r| {
                Ok(CookingPreferences {
                    max_prep_time: e(r.get(0)?)?,
                    batch_cooking: e(r.get(1)?)?,
                    temperature: e(r.get(2)?)?,
                    budget: e(r.get(3)?)?,
                    ingredients_per_meal: r.get(4)?,
                    repeat_meals_ok: r.get(5)?,
                    methods: vec![],
                    equipment: vec![],
                })
            },
        )
        .optional()?;
    let Some(mut c) = base else { return Ok(None) };
    let mut st = conn.prepare("SELECT method FROM cooking_method ORDER BY method")?;
    c.methods = st
        .query_map([], |r| e(r.get(0)?))?
        .collect::<Result<_, _>>()?;
    let mut st = conn.prepare("SELECT equipment FROM kitchen_equipment ORDER BY equipment")?;
    c.equipment = st
        .query_map([], |r| e(r.get(0)?))?
        .collect::<Result<_, _>>()?;
    c.methods.sort();
    c.equipment.sort();
    Ok(Some(c))
}

pub fn save_cooking(tx: &Transaction, c: &CookingPreferences) -> AppResult<()> {
    tx.execute(
        "INSERT INTO cooking_preference (id, max_prep_time, batch_cooking, temperature, budget, ingredients_per_meal, repeat_meals_ok)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (id) DO UPDATE SET max_prep_time = excluded.max_prep_time, batch_cooking = excluded.batch_cooking,
            temperature = excluded.temperature, budget = excluded.budget,
            ingredients_per_meal = excluded.ingredients_per_meal, repeat_meals_ok = excluded.repeat_meals_ok",
        params![s(c.max_prep_time), s(c.batch_cooking), s(c.temperature), s(c.budget), c.ingredients_per_meal, c.repeat_meals_ok],
    )?;
    tx.execute("DELETE FROM cooking_method", [])?;
    for m in &c.methods {
        tx.execute("INSERT INTO cooking_method (method) VALUES (?1)", [s(*m)])?;
    }
    tx.execute("DELETE FROM kitchen_equipment", [])?;
    for q in &c.equipment {
        tx.execute(
            "INSERT INTO kitchen_equipment (equipment) VALUES (?1)",
            [s(*q)],
        )?;
    }
    Ok(())
}

// ── Estado del asistente ────────────────────────────────────────────────────

pub fn get_step(conn: &Connection) -> AppResult<(u32, Option<String>)> {
    Ok(conn.query_row(
        "SELECT step, completed_at FROM onboarding_state WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

pub fn set_step(conn: &Connection, step: u32) -> AppResult<()> {
    conn.execute("UPDATE onboarding_state SET step = ?1 WHERE id = 1", [step])?;
    Ok(())
}

pub fn complete(conn: &Connection) -> AppResult<String> {
    let ts = now(conn)?;
    conn.execute(
        "UPDATE onboarding_state SET completed_at = COALESCE(completed_at, ?1) WHERE id = 1",
        [&ts],
    )?;
    Ok(get_step(conn)?.1.unwrap_or(ts))
}
