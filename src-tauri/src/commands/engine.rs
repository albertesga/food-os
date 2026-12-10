//! IPC del motor de cálculo (Fase 3). Capa fina: carga registros, delega en `domain::engine`.
//! No persiste nada.
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use tauri::State;

use super::{handlers, lock, AppState};
use crate::db::{calc_repo, repo};
use crate::domain::engine::daily::{self, DaySlot, DaySummary, NutrientTarget};
use crate::domain::engine::distribution::{
    distribute_targets, DistributionMode, MealSlotInput, TargetDistribution,
};
use crate::domain::engine::meal::{self, MealCalcInput, MealResult};
use crate::domain::engine::targets::{self, TargetRecord};
use crate::domain::meals::NutrientValues;
use crate::error::{AppError, AppResult};

pub fn calculate_meal_with(conn: &Connection, meal: &MealCalcInput) -> AppResult<MealResult> {
    meal::validate_shape(meal)?;
    let foods = calc_repo::load_index(conn, meal.ingredients.iter().map(|i| i.food_id.as_str()))?;
    meal::calculate_meal(meal, &foods)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DaySummaryView {
    #[serde(flatten)]
    pub summary: DaySummary,
    /// Micronutrientes objetivo de texto libre que no corresponden a un código conocido.
    pub unmapped_targets: Vec<String>,
}

pub fn summarize_day_with(
    conn: &Connection,
    slots: &[DaySlot],
    targets: Option<Vec<NutrientTarget>>,
) -> AppResult<DaySummaryView> {
    let (targets, unmapped) = match targets {
        Some(t) => (t, vec![]),
        None => repo::current_targets(conn)?
            .map(|v| daily::targets_from_daily(&v.targets))
            .unwrap_or_default(),
    };
    if slots.len() > daily::MAX_SLOTS {
        return Err(AppError::validation(
            "slots",
            format!("Máximo {} comidas al día.", daily::MAX_SLOTS),
        ));
    }
    for (k, s) in slots.iter().enumerate() {
        if let Some(m) = &s.meal {
            meal::validate_shape(m).map_err(|e| match e {
                AppError::Validation { field, message } => {
                    AppError::validation(format!("slots.{k}.meal.{field}"), message)
                }
                e => e,
            })?;
        }
    }
    let ids = slots
        .iter()
        .filter(|s| s.status != daily::SlotStatus::NotLogged)
        .filter_map(|s| s.meal.as_ref())
        .flat_map(|m| m.ingredients.iter().map(|i| i.food_id.as_str()));
    let foods = calc_repo::load_index(conn, ids)?;
    Ok(DaySummaryView {
        summary: daily::summarize_day(slots, &targets, &foods)?,
        unmapped_targets: unmapped,
    })
}

pub fn distribute_with(
    conn: &Connection,
    mode: DistributionMode,
    meals: &[MealSlotInput],
    daily: Option<NutrientValues>,
) -> AppResult<TargetDistribution> {
    let daily = match daily {
        Some(d) => d,
        None => repo::current_targets(conn)?
            .map(|v| v.targets.values)
            .ok_or_else(|| AppError::validation("daily", "Fija primero tus objetivos diarios."))?,
    };
    distribute_targets(&daily, mode, meals)
}

pub fn generate_targets_with(
    conn: &Connection,
    adjustment_pct: Option<f64>,
    manual: &NutrientValues,
) -> AppResult<TargetRecord> {
    let p = handlers::require_profile(conn)?;
    let g = repo::get_goals(conn)?;
    targets::generate_targets(&p, g.as_ref(), adjustment_pct, manual)
}

#[tauri::command]
pub async fn calculate_meal(
    state: State<'_, AppState>,
    meal: MealCalcInput,
) -> AppResult<MealResult> {
    calculate_meal_with(&lock(&state)?.db, &meal)
}

#[tauri::command]
pub async fn summarize_day(
    state: State<'_, AppState>,
    slots: Vec<DaySlot>,
    targets: Option<Vec<NutrientTarget>>,
) -> AppResult<DaySummaryView> {
    summarize_day_with(&lock(&state)?.db, &slots, targets)
}

#[tauri::command]
pub async fn distribute_meal_targets(
    state: State<'_, AppState>,
    mode: DistributionMode,
    meals: Vec<MealSlotInput>,
    daily: Option<NutrientValues>,
) -> AppResult<TargetDistribution> {
    distribute_with(&lock(&state)?.db, mode, &meals, daily)
}

#[tauri::command]
pub async fn generate_targets(
    state: State<'_, AppState>,
    adjustment_pct: Option<f64>,
    manual: Option<NutrientValues>,
) -> AppResult<TargetRecord> {
    generate_targets_with(
        &lock(&state)?.db,
        adjustment_pct,
        &manual.unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::domain::engine::daily::SlotStatus;
    use crate::domain::meals::MealType;

    #[test]
    fn sin_perfil_ni_objetivos() {
        let c = open_in_memory();
        assert!(generate_targets_with(&c, None, &NutrientValues::default()).is_err());
        let meals = vec![MealSlotInput {
            name: "A".into(),
            meal_type: MealType::Other,
            pct: None,
            fixed: NutrientValues::default(),
            manual: NutrientValues::default(),
        }];
        assert!(distribute_with(&c, DistributionMode::Equal, &meals, None).is_err());
        // Día sin objetivos guardados: sin filas, pero con franjas.
        let d = summarize_day_with(
            &c,
            &[DaySlot {
                name: "Cena".into(),
                meal_type: MealType::Dinner,
                status: SlotStatus::NotLogged,
                meal: None,
            }],
            None,
        )
        .unwrap();
        assert!(d.summary.rows.is_empty() && !d.summary.complete);
    }

    #[test]
    fn comida_con_alimento_inexistente() {
        let c = open_in_memory();
        let m: MealCalcInput = serde_json::from_value(serde_json::json!({
            "ingredients": [{ "foodId": "no-existe", "quantity": { "amount": 10, "unit": "g" } }]
        }))
        .unwrap();
        assert_eq!(m.servings, 1.0);
        assert!(calculate_meal_with(&c, &m).is_err());
    }
}
