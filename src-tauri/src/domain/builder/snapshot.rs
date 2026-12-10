//! Instantánea de una comida para guardarla: nutrientes (total, por ración, por ingrediente) y
//! composición por grupo, tal como los devolvió el motor. Sin redondeo.
use serde::{Deserialize, Serialize};

use super::code_of;
use crate::domain::engine::meal::MealResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotScope {
    Total,
    PerServing,
    Ingredient,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientSnapshotRow {
    pub scope: SnapshotScope,
    /// Posición del ingrediente; -1 para total y por ración.
    pub position: i64,
    pub code: String,
    pub unit: String,
    pub value: Option<f64>,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupSnapshotRow {
    /// Código del rol culinario o `unclassified`.
    pub role: String,
    pub grams: f64,
    pub pct: Option<f64>,
}

pub const UNCLASSIFIED: &str = "unclassified";

pub fn nutrient_rows(r: &MealResult) -> Vec<NutrientSnapshotRow> {
    let mut rows = Vec::new();
    for (scope, list) in [
        (SnapshotScope::Total, &r.total),
        (SnapshotScope::PerServing, &r.per_serving),
    ] {
        rows.extend(list.iter().map(|t| NutrientSnapshotRow {
            scope,
            position: -1,
            code: t.code.clone(),
            unit: t.unit.clone(),
            value: t.value,
            status: code_of(&t.status),
        }));
    }
    for i in &r.ingredients {
        rows.extend(i.nutrients.iter().map(|a| NutrientSnapshotRow {
            scope: SnapshotScope::Ingredient,
            position: i.position as i64,
            code: a.code.clone(),
            unit: a.unit.clone(),
            value: a.value,
            status: code_of(&a.status),
        }));
    }
    rows
}

pub fn group_rows(r: &MealResult) -> Vec<GroupSnapshotRow> {
    let mut rows: Vec<GroupSnapshotRow> = r
        .plate
        .groups
        .iter()
        .map(|g| GroupSnapshotRow {
            role: code_of(&g.role),
            grams: g.grams,
            pct: g.pct,
        })
        .collect();
    if !r.plate.unclassified_ingredients.is_empty() {
        rows.push(GroupSnapshotRow {
            role: UNCLASSIFIED.into(),
            grams: r.plate.unclassified_g,
            pct: r.plate.unclassified_pct,
        });
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::composition::nutrients::NUTRIENTS;
    use crate::domain::engine::fixtures::close;
    use crate::domain::engine::meal::calculate_meal;
    use crate::domain::engine::meal::tests::reference_meal;

    #[test]
    fn instantanea_completa_y_sin_redondeo() {
        let (input, foods) = reference_meal(2.0);
        let r = calculate_meal(&input, &foods).unwrap();
        let rows = nutrient_rows(&r);
        assert_eq!(rows.len(), NUTRIENTS.len() * (2 + 4));
        let kcal = |scope| {
            rows.iter()
                .find(|x| x.scope == scope && x.code == "energy_kcal")
                .unwrap()
                .value
                .unwrap()
        };
        assert!(close(kcal(SnapshotScope::Total), 679.65));
        assert!(close(kcal(SnapshotScope::PerServing), 679.65 / 2.0));
        let groups = group_rows(&r);
        let veg = groups.iter().find(|g| g.role == "vegetable").unwrap();
        assert!(close(veg.grams, 200.0));
        assert!(close(veg.pct.unwrap(), 200.0 / 435.0 * 100.0));
        assert!(groups.iter().all(|g| g.role != UNCLASSIFIED));
    }
}
