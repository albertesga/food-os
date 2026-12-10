//! Variedad configurable. Solo produce avisos y penalizaciones suaves: nunca descarta comidas ni se
//! antepone a las preferencias o a la practicidad (decisión de producto de la Fase 7).
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::model::VarietyRules;
use super::totals::VersionFacts;
use crate::domain::engine::food::CulinaryRole;

/// Una comida colocada en la semana (`day` = 0..7 desde el lunes o desde el inicio del rango).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeekItem {
    pub day: usize,
    pub meal_id: i64,
    pub version_id: i64,
}

pub type FactsById = BTreeMap<i64, VersionFacts>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum VarietyWarning {
    Repeated {
        meal_id: i64,
        meal_name: String,
        count: u32,
        max: u32,
    },
    FewGroups {
        day: usize,
        groups: u32,
        min: u32,
    },
    Rotation {
        day: usize,
        role: CulinaryRole,
        food_id: String,
        food_name: String,
    },
}

/// Roles que cuentan como grupo de alimentos (sin condimento ni «otros»).
pub fn counts_as_group(r: CulinaryRole) -> bool {
    !matches!(r, CulinaryRole::Condiment | CulinaryRole::Other)
}

pub fn rotation_roles(rules: &VarietyRules) -> Vec<CulinaryRole> {
    let mut v = Vec::new();
    if rules.rotate_protein {
        v.push(CulinaryRole::Protein);
    }
    if rules.rotate_vegetables {
        v.push(CulinaryRole::Vegetable);
    }
    if rules.rotate_carb_base {
        v.push(CulinaryRole::Carbohydrate);
    }
    v
}

/// Alimentos principales de un día para un rol.
pub fn day_mains(
    items: &[WeekItem],
    facts: &FactsById,
    day: usize,
    role: CulinaryRole,
) -> BTreeSet<String> {
    items
        .iter()
        .filter(|i| i.day == day)
        .filter_map(|i| facts.get(&i.version_id))
        .filter_map(|f| f.main_food(role).map(str::to_string))
        .collect()
}

pub fn warnings(
    days: usize,
    items: &[WeekItem],
    facts: &FactsById,
    rules: &VarietyRules,
) -> Vec<VarietyWarning> {
    let mut out = Vec::new();
    if let Some(max) = rules.max_repeats_per_week {
        let mut counts: BTreeMap<i64, u32> = BTreeMap::new();
        for i in items {
            *counts.entry(i.meal_id).or_default() += 1;
        }
        for (meal_id, count) in counts {
            if count > max {
                let meal_name = items
                    .iter()
                    .find(|i| i.meal_id == meal_id)
                    .and_then(|i| facts.get(&i.version_id))
                    .map(|f| f.meal_name.clone())
                    .unwrap_or_default();
                out.push(VarietyWarning::Repeated {
                    meal_id,
                    meal_name,
                    count,
                    max,
                });
            }
        }
    }
    if let Some(min) = rules.min_food_groups_per_day {
        for day in 0..days {
            let day_items: Vec<_> = items.iter().filter(|i| i.day == day).collect();
            if day_items.is_empty() {
                continue;
            }
            let groups: BTreeSet<CulinaryRole> = day_items
                .iter()
                .filter_map(|i| facts.get(&i.version_id))
                .flat_map(|f| f.groups_per_serving.iter())
                .filter(|g| g.grams > 0.0 && counts_as_group(g.role))
                .map(|g| g.role)
                .collect();
            if (groups.len() as u32) < min {
                out.push(VarietyWarning::FewGroups {
                    day,
                    groups: groups.len() as u32,
                    min,
                });
            }
        }
    }
    for role in rotation_roles(rules) {
        for day in 1..days {
            let prev = day_mains(items, facts, day - 1, role);
            for food in day_mains(items, facts, day, role).intersection(&prev) {
                let food_name = facts
                    .values()
                    .flat_map(|f| f.ingredients.iter())
                    .find(|i| &i.food_id == food)
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| food.clone());
                out.push(VarietyWarning::Rotation {
                    day,
                    role,
                    food_id: food.clone(),
                    food_name,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::planner::fixtures::{facts, with_foods};

    fn map(fs: Vec<VersionFacts>) -> FactsById {
        fs.into_iter().map(|f| (f.version_id, f)).collect()
    }

    #[test]
    fn exceso_de_repeticion() {
        let f = map(vec![facts(1, "Bowl", 500.0, 30.0, None)]);
        let items: Vec<_> = (0..4)
            .map(|d| WeekItem {
                day: d,
                meal_id: 1,
                version_id: 10,
            })
            .collect();
        let rules = VarietyRules {
            max_repeats_per_week: Some(3),
            ..Default::default()
        };
        let w = warnings(7, &items, &f, &rules);
        assert_eq!(
            w,
            vec![VarietyWarning::Repeated {
                meal_id: 1,
                meal_name: "Bowl".into(),
                count: 4,
                max: 3
            }]
        );
        // Sin regla configurada, no hay aviso.
        assert!(warnings(7, &items, &f, &VarietyRules::default()).is_empty());
    }

    #[test]
    fn rotacion_y_grupos() {
        let a = with_foods(
            facts(1, "Pollo y arroz", 600.0, 40.0, None),
            &[
                ("pollo", CulinaryRole::Protein, 150.0),
                ("arroz", CulinaryRole::Carbohydrate, 80.0),
            ],
        );
        let f = map(vec![a]);
        let items = vec![
            WeekItem {
                day: 0,
                meal_id: 1,
                version_id: 10,
            },
            WeekItem {
                day: 1,
                meal_id: 1,
                version_id: 10,
            },
        ];
        let rules = VarietyRules {
            rotate_protein: true,
            min_food_groups_per_day: Some(3),
            ..Default::default()
        };
        let w = warnings(7, &items, &f, &rules);
        assert!(w.contains(&VarietyWarning::FewGroups {
            day: 0,
            groups: 2,
            min: 3
        }));
        assert!(w.iter().any(|x| matches!(x, VarietyWarning::Rotation { day: 1, role: CulinaryRole::Protein, food_id, .. } if food_id == "pollo")));
    }
}
