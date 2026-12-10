//! Composición del plato por rol culinario. Medida: peso comestible (g) tal como se pesó.
//! Independiente de la distribución de macros; sin objetivos ni porcentajes «óptimos».
use serde::{Deserialize, Serialize};

use super::food::CulinaryRole;
use super::ingredient::IngredientResult;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupShare {
    pub role: CulinaryRole,
    pub grams: f64,
    /// % de `denominatorG`.
    pub pct: Option<f64>,
    pub ingredients: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlateComposition {
    /// Siempre `edible_weight_g`: peso comestible en el estado en que se pesó.
    pub measure: String,
    pub measure_label: String,
    /// Peso comestible total de la comida, incluida la parte sin clasificar.
    pub denominator_g: f64,
    pub groups: Vec<GroupShare>,
    pub unclassified_g: f64,
    pub unclassified_pct: Option<f64>,
    pub unclassified_ingredients: Vec<usize>,
    /// Ingredientes medidos en ml (base por 100 ml): no se suman a un peso.
    pub excluded_volume_ingredients: Vec<usize>,
    pub notes: Vec<String>,
}

pub const MEASURE: &str = "edible_weight_g";

pub fn plate_composition(ingredients: &[IngredientResult]) -> PlateComposition {
    let mut groups: Vec<GroupShare> = Vec::new();
    let (mut unclassified_g, mut unclassified) = (0.0, Vec::new());
    let mut excluded = Vec::new();
    let mut add =
        |role: CulinaryRole, g: f64, pos: usize| match groups.iter_mut().find(|s| s.role == role) {
            Some(s) => {
                s.grams += g;
                if !s.ingredients.contains(&pos) {
                    s.ingredients.push(pos);
                }
            }
            None => groups.push(GroupShare {
                role,
                grams: g,
                pct: None,
                ingredients: vec![pos],
            }),
        };
    for (k, i) in ingredients.iter().enumerate() {
        if i.food.basis == crate::domain::composition::Basis::Per100ml {
            excluded.push(k);
            continue;
        }
        let g = i.edible_as_weighed;
        if !i.allocation.is_empty() {
            for s in &i.allocation {
                add(s.role, g * s.pct / 100.0, k);
            }
        } else if let Some(r) = i.role {
            add(r, g, k);
        } else {
            unclassified_g += g;
            unclassified.push(k);
        }
    }
    groups.sort_by_key(|g| g.role);
    let denominator: f64 = groups.iter().map(|g| g.grams).sum::<f64>() + unclassified_g;
    let pct = |g: f64| (denominator > 0.0).then(|| g / denominator * 100.0);
    for g in &mut groups {
        g.pct = pct(g.grams);
    }
    let mut notes = vec![
        "Porcentajes sobre el peso comestible total de la comida (no sobre la superficie del plato ni la energía).".to_string(),
    ];
    if !excluded.is_empty() {
        notes.push("Los ingredientes medidos en ml no se incluyen en el peso.".into());
    }
    PlateComposition {
        measure: MEASURE.into(),
        measure_label: "Peso comestible (g), tal como se pesó".into(),
        denominator_g: denominator,
        groups,
        unclassified_g,
        unclassified_pct: pct(unclassified_g),
        unclassified_ingredients: unclassified,
        excluded_volume_ingredients: excluded,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::food::CalcFood;
    use crate::domain::engine::ingredient::{calculate_ingredient, IngredientInput, RoleShare};
    use crate::domain::engine::quantity::QuantityInput;

    fn ing(f: &CalcFood, g: f64, pos: usize, alloc: Vec<RoleShare>) -> IngredientResult {
        calculate_ingredient(
            f,
            &IngredientInput {
                food_id: f.id.clone(),
                quantity: QuantityInput::grams(g),
                role: None,
                allocation: alloc,
            },
            pos,
        )
        .unwrap()
    }

    #[test]
    fn comida_de_referencia() {
        let p = plate_composition(&[
            ing(&rice_raw(), 75.0, 0, vec![]),
            ing(&chicken_roasted(), 150.0, 1, vec![]),
            ing(&broccoli_boiled(), 200.0, 2, vec![]),
            ing(&olive_oil(), 10.0, 3, vec![]),
        ]);
        assert!(close(p.denominator_g, 435.0));
        let veg = p
            .groups
            .iter()
            .find(|g| g.role == CulinaryRole::Vegetable)
            .unwrap();
        assert!(close(veg.grams, 200.0));
        assert!(close(veg.pct.unwrap(), 200.0 / 435.0 * 100.0));
        assert_eq!(p.measure, MEASURE);
        assert_eq!(p.unclassified_g, 0.0);
    }

    #[test]
    fn sin_clasificar_y_reparto() {
        let mut f = chickpeas_drained();
        f.culinary_role = None;
        let p = plate_composition(&[
            ing(&f, 50.0, 0, vec![]),
            ing(
                &chickpeas_drained(),
                100.0,
                1,
                vec![
                    RoleShare {
                        role: CulinaryRole::LegumeMixed,
                        pct: 50.0,
                    },
                    RoleShare {
                        role: CulinaryRole::Protein,
                        pct: 50.0,
                    },
                ],
            ),
        ]);
        assert!(close(p.denominator_g, 150.0));
        assert!(close(p.unclassified_g, 50.0));
        assert_eq!(p.unclassified_ingredients, vec![0]);
        assert_eq!(p.groups.len(), 2);
        assert!(close(p.groups[0].grams, 50.0));
    }
}
