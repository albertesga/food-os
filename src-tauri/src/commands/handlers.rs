//! Orquestación de cada comando sobre una conexión. Sin `tauri`, para poder testearla con SQLite en memoria.
//! Validan y delegan en `domain/` y `db/`; la lógica de negocio vive en `domain/`.
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::db::repo::{self, DailyTargetsVersion};
use crate::domain::cooking::CookingPreferences;
use crate::domain::foods::{
    check_preference_allowed, evaluate_food, Food, FoodStatus, PreferenceLevel, Restrictions,
};
use crate::domain::meals::{allocate, MealInput, MealPlan};
use crate::domain::nutrition::{
    self, DailyTargets, EnergyDistribution, EnergyEstimate, MacroProposal,
};
use crate::domain::profile::{Goals, Profile};
use crate::error::{AppError, AppResult};

pub const LAST_STEP: u32 = 7;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnboardingState {
    pub step: u32,
    pub completed_at: Option<String>,
    pub profile: Option<Profile>,
    pub goals: Option<Goals>,
    pub targets: Option<DailyTargetsVersion>,
    pub target_versions: i64,
    pub meal_plan: Option<MealPlan>,
    pub restrictions: Restrictions,
    pub cooking: Option<CookingPreferences>,
    pub preferences: HashMap<String, PreferenceLevel>,
}

pub fn get_state(conn: &Connection) -> AppResult<OnboardingState> {
    let (step, completed_at) = repo::get_step(conn)?;
    let targets = repo::current_targets(conn)?;
    let meals = repo::get_meal_inputs(conn)?;
    let meal_plan = if meals.is_empty() {
        None
    } else {
        Some(allocate(
            meals,
            targets.as_ref().map(|t| &t.targets.values),
        )?)
    };
    Ok(OnboardingState {
        step,
        completed_at,
        profile: repo::get_profile(conn)?,
        goals: repo::get_goals(conn)?,
        target_versions: repo::count_target_versions(conn)?,
        targets,
        meal_plan,
        restrictions: repo::get_restrictions(conn)?,
        cooking: repo::get_cooking(conn)?,
        preferences: repo::get_preferences(conn)?,
    })
}

pub fn save_profile(conn: &Connection, p: Profile) -> AppResult<Profile> {
    let p = p.validated()?;
    repo::upsert_profile(conn, &p)?;
    Ok(p)
}

pub fn save_goals(conn: &mut Connection, g: Goals) -> AppResult<Goals> {
    let g = g.normalized();
    let tx = conn.transaction()?;
    repo::save_goals(&tx, &g)?;
    tx.commit()?;
    Ok(g)
}

pub(crate) fn require_profile(conn: &Connection) -> AppResult<Profile> {
    repo::get_profile(conn)?
        .ok_or_else(|| AppError::validation("profile", "Completa primero tu perfil."))
}

pub fn estimate_energy(
    conn: &Connection,
    adjustment_pct: Option<f64>,
) -> AppResult<EnergyEstimate> {
    nutrition::estimate_energy(&require_profile(conn)?, adjustment_pct)
}

pub fn propose_macros(conn: &Connection, energy_kcal: f64) -> AppResult<MacroProposal> {
    let p = require_profile(conn)?;
    let g = repo::get_goals(conn)?;
    nutrition::propose_macros(&p, g.as_ref(), energy_kcal)
}

pub fn energy_distribution(
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    target_kcal: Option<f64>,
) -> AppResult<EnergyDistribution> {
    for (f, v) in [
        ("proteinG", protein_g),
        ("carbsG", carbs_g),
        ("fatG", fat_g),
    ] {
        if !v.is_finite() || v < 0.0 {
            return Err(AppError::validation(
                f,
                "Debe ser un número mayor o igual que 0.",
            ));
        }
    }
    if let Some(t) = target_kcal {
        if !t.is_finite() || t <= 0.0 {
            return Err(AppError::validation(
                "targetKcal",
                "El objetivo de energía debe ser mayor que 0.",
            ));
        }
    }
    Ok(nutrition::energy_distribution(
        protein_g,
        carbs_g,
        fat_g,
        target_kcal,
    ))
}

/// Guarda una versión nueva (nunca sobrescribe) y recalcula el reparto por comidas con ella.
pub fn save_daily_targets(
    conn: &mut Connection,
    t: DailyTargets,
) -> AppResult<DailyTargetsVersion> {
    let t = t.validated()?;
    let meals = repo::get_meal_inputs(conn)?;
    let tx = conn.transaction()?;
    repo::insert_targets(&tx, &t)?;
    if !meals.is_empty() {
        let plan = allocate(meals, Some(&t.values))?;
        repo::save_meals(&tx, &plan)?;
    }
    tx.commit()?;
    repo::current_targets(conn)?.ok_or_else(|| AppError::State("objetivos no guardados".into()))
}

pub fn preview_meal_plan(conn: &Connection, meals: Vec<MealInput>) -> AppResult<MealPlan> {
    let t = repo::current_targets(conn)?;
    allocate(meals, t.as_ref().map(|t| &t.targets.values))
}

pub fn save_meal_schedule(conn: &mut Connection, meals: Vec<MealInput>) -> AppResult<MealPlan> {
    let plan = preview_meal_plan(conn, meals)?;
    let tx = conn.transaction()?;
    repo::save_meals(&tx, &plan)?;
    tx.commit()?;
    Ok(plan)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodView {
    #[serde(flatten)]
    pub food: Food,
    pub preference: PreferenceLevel,
    pub status: FoodStatus,
}

pub fn list_foods(conn: &Connection) -> AppResult<Vec<FoodView>> {
    let r = repo::get_restrictions(conn)?;
    let prefs = repo::get_preferences(conn)?;
    Ok(repo::list_foods(conn)?
        .into_iter()
        .map(|food| {
            let preference = prefs
                .get(&food.id)
                .copied()
                .unwrap_or(PreferenceLevel::Neutral);
            let status = evaluate_food(&food, &r, preference == PreferenceLevel::Exclude);
            FoodView {
                food,
                preference,
                status,
            }
        })
        .collect())
}

pub fn set_food_preferences(
    conn: &mut Connection,
    food_ids: Vec<String>,
    level: PreferenceLevel,
) -> AppResult<Vec<FoodView>> {
    if food_ids.is_empty() || food_ids.len() > 500 {
        return Err(AppError::validation(
            "foodIds",
            "Selecciona entre 1 y 500 alimentos.",
        ));
    }
    let r = repo::get_restrictions(conn)?;
    let foods: HashMap<String, Food> = repo::list_foods(conn)?
        .into_iter()
        .map(|f| (f.id.clone(), f))
        .collect();
    for id in &food_ids {
        let f = foods
            .get(id)
            .ok_or_else(|| AppError::validation("foodIds", "Alimento desconocido."))?;
        check_preference_allowed(f, &evaluate_food(f, &r, false), level)?;
    }
    let tx = conn.transaction()?;
    for id in &food_ids {
        repo::set_preference(&tx, id, level)?;
    }
    tx.commit()?;
    list_foods(conn)
}

pub fn save_restrictions(conn: &mut Connection, r: Restrictions) -> AppResult<Restrictions> {
    let r = r.validated()?;
    let tx = conn.transaction()?;
    repo::save_restrictions(&tx, &r)?;
    tx.commit()?;
    repo::get_restrictions(conn)
}

pub fn save_cooking(conn: &mut Connection, c: CookingPreferences) -> AppResult<CookingPreferences> {
    let c = c.validated()?;
    let tx = conn.transaction()?;
    repo::save_cooking(&tx, &c)?;
    tx.commit()?;
    Ok(c)
}

pub fn set_step(conn: &Connection, step: u32) -> AppResult<u32> {
    if step > LAST_STEP {
        return Err(AppError::validation("step", "Paso no válido."));
    }
    repo::set_step(conn, step)?;
    Ok(step)
}

pub fn complete_onboarding(conn: &Connection) -> AppResult<OnboardingState> {
    let s = get_state(conn)?;
    let missing = [
        ("profile", s.profile.is_none()),
        ("goals", s.goals.is_none()),
        ("targets", s.targets.is_none()),
        ("meals", s.meal_plan.is_none()),
        ("cooking", s.cooking.is_none()),
    ];
    if let Some((f, _)) = missing.iter().find(|(_, m)| *m) {
        return Err(AppError::validation(
            *f,
            "Falta completar esta sección antes de confirmar.",
        ));
    }
    repo::complete(conn)?;
    get_state(conn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::domain::cooking::*;
    use crate::domain::foods::{Allergen, DietaryPattern, Intolerance, Severity};
    use crate::domain::meals::{MealType, NutrientValues};
    use crate::domain::nutrition::TargetMethod;
    use crate::domain::profile::{sample_profile, Goal};

    fn targets(kcal: f64) -> DailyTargets {
        DailyTargets {
            values: NutrientValues {
                energy_kcal: Some(kcal),
                protein_g: Some(140.0),
                ..Default::default()
            },
            micronutrients: vec![],
            method: TargetMethod::Manual,
            estimate: None,
        }
    }
    fn meal(n: &str, t: &str, pct: f64) -> MealInput {
        MealInput {
            name: n.into(),
            time_hhmm: t.into(),
            meal_type: MealType::MainMeal,
            energy_share_pct: Some(pct),
            manual: NutrientValues::default(),
        }
    }
    fn cooking() -> CookingPreferences {
        CookingPreferences {
            max_prep_time: PrepTime::From10To20,
            methods: vec![CookingMethod::Grill, CookingMethod::Oven],
            batch_cooking: BatchCooking::Yes,
            temperature: Temperature::Both,
            equipment: vec![Equipment::AirFryer, Equipment::Microwave],
            budget: Budget::Medium,
            ingredients_per_meal: 5,
            repeat_meals_ok: true,
        }
    }

    #[test]
    fn onboarding_completo_y_persistente() {
        let mut c = open_in_memory();
        assert!(complete_onboarding(&c).is_err());
        save_profile(&c, sample_profile()).unwrap();
        save_goals(
            &mut c,
            Goals {
                primary: Goal::GeneralHealth,
                secondary: vec![Goal::MealOrganization],
            },
        )
        .unwrap();
        save_daily_targets(&mut c, targets(2000.0)).unwrap();
        save_meal_schedule(
            &mut c,
            vec![
                meal("Comida principal", "13:00", 40.0),
                meal("Snack", "16:30", 10.0),
                meal("Cena", "19:00", 30.0),
            ],
        )
        .unwrap();
        save_cooking(&mut c, cooking()).unwrap();
        set_food_preferences(&mut c, vec!["salmon".into()], PreferenceLevel::Love).unwrap();
        set_step(&c, 7).unwrap();
        let s = complete_onboarding(&c).unwrap();
        assert!(s.completed_at.is_some());
        let plan = s.meal_plan.unwrap();
        assert_eq!(plan.meals.len(), 3);
        assert_eq!(plan.meals[1].input.time_hhmm, "16:30");
        assert_eq!(plan.unallocated.energy_kcal, Some(400.0));
        assert_eq!(s.preferences.get("salmon"), Some(&PreferenceLevel::Love));
        assert_eq!(
            s.cooking.unwrap().equipment,
            vec![Equipment::Microwave, Equipment::AirFryer]
        );
    }

    #[test]
    fn objetivos_versionados_y_reparto_recalculado() {
        let mut c = open_in_memory();
        save_daily_targets(&mut c, targets(2200.0)).unwrap();
        save_meal_schedule(
            &mut c,
            vec![meal("A", "13:00", 50.0), meal("B", "19:00", 50.0)],
        )
        .unwrap();
        let v = save_daily_targets(&mut c, targets(2000.0)).unwrap();
        assert_eq!(v.targets.values.energy_kcal, Some(2000.0));
        let s = get_state(&c).unwrap();
        assert_eq!(s.target_versions, 2);
        assert_eq!(
            s.meal_plan.unwrap().meals[0].targets.energy_kcal,
            Some(1000.0)
        );
        let first: f64 = c
            .query_row(
                "SELECT energy_kcal FROM daily_nutrition_target ORDER BY id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(first, 2200.0);
    }

    #[test]
    fn reorden_persiste() {
        let mut c = open_in_memory();
        save_meal_schedule(
            &mut c,
            vec![meal("Comida", "13:00", 0.0), meal("Snack", "16:30", 0.0)],
        )
        .unwrap();
        save_meal_schedule(
            &mut c,
            vec![meal("Snack", "16:30", 0.0), meal("Comida", "13:00", 0.0)],
        )
        .unwrap();
        let names: Vec<_> = get_state(&c)
            .unwrap()
            .meal_plan
            .unwrap()
            .meals
            .into_iter()
            .map(|m| m.input.name)
            .collect();
        assert_eq!(names, vec!["Snack", "Comida"]);
    }

    #[test]
    fn alergia_bloquea_preferencia_y_exclusion_no_crea_alergia() {
        let mut c = open_in_memory();
        let mut r = Restrictions::default();
        r.allergies.allergens = vec![Allergen::TreeNuts];
        save_restrictions(&mut c, r).unwrap();
        let err = set_food_preferences(&mut c, vec!["walnuts".into()], PreferenceLevel::Love)
            .unwrap_err();
        assert!(err.to_string().contains("frutos de cáscara"));
        // Operación atómica: si un alimento falla, no se guarda ninguno.
        assert!(set_food_preferences(
            &mut c,
            vec!["salmon".into(), "almonds".into()],
            PreferenceLevel::Like
        )
        .is_err());
        assert!(!get_state(&c).unwrap().preferences.contains_key("salmon"));
        let foods = set_food_preferences(
            &mut c,
            vec!["prawns".into(), "beef-liver".into()],
            PreferenceLevel::Exclude,
        )
        .unwrap();
        let prawns = foods.iter().find(|f| f.food.id == "prawns").unwrap();
        assert!(!prawns.status.allowed && !prawns.status.allergy_blocked);
        assert_eq!(
            get_state(&c).unwrap().restrictions.allergies.allergens,
            vec![Allergen::TreeNuts]
        );
        let walnuts = foods.iter().find(|f| f.food.id == "walnuts").unwrap();
        assert!(walnuts.status.allergy_blocked);
    }

    #[test]
    fn patron_vegano_e_intolerancia() {
        let mut c = open_in_memory();
        let mut r = Restrictions::default();
        r.pattern.pattern = DietaryPattern::Vegan;
        r.intolerances.push(Intolerance {
            allergen: Some(Allergen::Soybeans),
            food_id: None,
            label: None,
            severity: Severity::Moderate,
        });
        save_restrictions(&mut c, r).unwrap();
        let foods = list_foods(&c).unwrap();
        let get = |id: &str| foods.iter().find(|f| f.food.id == id).unwrap();
        for id in ["egg", "plain-yogurt", "chicken-breast", "honey"] {
            assert!(!get(id).status.allowed, "{id}");
        }
        assert!(get("tofu").status.allowed);
        assert_eq!(get("tofu").status.warnings.len(), 1);
    }

    #[test]
    fn estimacion_requiere_perfil() {
        let c = open_in_memory();
        assert!(estimate_energy(&c, None).is_err());
        save_profile(&c, sample_profile()).unwrap();
        assert!(estimate_energy(&c, None).unwrap().is_estimate);
        assert!(propose_macros(&c, 2400.0).is_ok());
    }

    #[test]
    fn restricciones_con_alimento_desconocido() {
        let mut c = open_in_memory();
        let mut r = Restrictions::default();
        r.allergies.food_ids = vec!["no-existe".into()];
        assert!(save_restrictions(&mut c, r).is_err());
    }

    #[test]
    fn paso_fuera_de_rango() {
        let c = open_in_memory();
        assert!(set_step(&c, 8).is_err());
    }
}
