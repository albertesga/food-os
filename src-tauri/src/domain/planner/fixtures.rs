//! Datos de prueba del planificador.
use super::totals::{GroupGrams, IngredientFact, PlanMetric, VersionFacts};
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::totals::{Total, TotalStatus};

fn total(m: PlanMetric, v: Option<f64>) -> Total {
    Total {
        code: format!("{m:?}"),
        unit: m.unit().into(),
        value: v,
        status: if v.is_some() {
            TotalStatus::Complete
        } else {
            TotalStatus::Missing
        },
        missing_in: vec![],
        trace_in: vec![],
    }
}

/// Comida de 1 ración con kcal, proteína y fibra (opcional); versión = meal_id × 10.
pub fn facts(
    meal_id: i64,
    name: &str,
    kcal: f64,
    protein: f64,
    fiber: Option<f64>,
) -> VersionFacts {
    let vals = [
        Some(kcal),
        Some(protein),
        Some(50.0),
        Some(15.0),
        fiber,
        Some(0.0),
        Some(0.0),
    ];
    VersionFacts {
        meal_id,
        version_id: meal_id * 10,
        version_no: 1,
        meal_name: name.into(),
        servings: 1.0,
        per_serving: PlanMetric::ALL
            .iter()
            .zip(vals)
            .map(|(m, v)| total(*m, v))
            .collect(),
        groups_per_serving: vec![],
        ingredients: vec![],
    }
}

pub fn with_foods(mut f: VersionFacts, foods: &[(&str, CulinaryRole, f64)]) -> VersionFacts {
    f.ingredients = foods
        .iter()
        .map(|(id, role, g)| IngredientFact {
            food_id: (*id).into(),
            name: (*id).into(),
            role: Some(*role),
            grams: *g,
            per_100ml: false,
        })
        .collect();
    let mut groups: Vec<GroupGrams> = Vec::new();
    for (_, role, g) in foods {
        match groups.iter_mut().find(|x| x.role == *role) {
            Some(x) => x.grams += g,
            None => groups.push(GroupGrams {
                role: *role,
                grams: *g,
            }),
        }
    }
    f.groups_per_serving = groups;
    f
}
