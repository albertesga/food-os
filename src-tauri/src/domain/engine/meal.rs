//! Cálculo de una comida: ingredientes, total y por ración.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::energy::{energy_distribution, EnergyConvention, EnergyDistribution};
use super::food::CalcFood;
use super::ingredient::{calculate_ingredient, IngredientInput, IngredientResult};
use super::plate::{plate_composition, PlateComposition};
use super::totals::{sum_amount_lists, Total};
use crate::error::{AppError, AppResult};

pub const MAX_INGREDIENTS: usize = 100;
pub const MAX_SERVINGS: f64 = 100.0;

fn one() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealCalcInput {
    pub ingredients: Vec<IngredientInput>,
    /// Raciones que salen de la comida (> 0). Por defecto 1.
    #[serde(default = "one")]
    pub servings: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealResult {
    pub ingredients: Vec<IngredientResult>,
    pub servings: f64,
    /// Total de la comida, un elemento por nutriente definido.
    pub total: Vec<Total>,
    /// Total / raciones.
    pub per_serving: Vec<Total>,
    pub energy: EnergyDistribution,
    pub plate: PlateComposition,
}

pub type FoodIndex = BTreeMap<String, CalcFood>;

/// Límites de tamaño, comprobados también en `commands` antes de leer la BD.
pub fn validate_shape(input: &MealCalcInput) -> AppResult<()> {
    if !input.servings.is_finite() || input.servings <= 0.0 || input.servings > MAX_SERVINGS {
        return Err(AppError::validation(
            "servings",
            format!("Las raciones deben ser mayores que 0 y como máximo {MAX_SERVINGS}."),
        ));
    }
    if input.ingredients.len() > MAX_INGREDIENTS {
        return Err(AppError::validation(
            "ingredients",
            format!("Máximo {MAX_INGREDIENTS} ingredientes."),
        ));
    }
    if let Some(k) = input
        .ingredients
        .iter()
        .position(|i| i.food_id.is_empty() || i.food_id.len() > MAX_ID_LEN)
    {
        return Err(AppError::validation(
            format!("ingredients.{k}.foodId"),
            "Identificador de alimento no válido.",
        ));
    }
    Ok(())
}

pub const MAX_ID_LEN: usize = 200;

pub fn calculate_meal(input: &MealCalcInput, foods: &FoodIndex) -> AppResult<MealResult> {
    validate_shape(input)?;
    let ingredients = input
        .ingredients
        .iter()
        .enumerate()
        .map(|(k, i)| {
            let food = foods.get(&i.food_id).ok_or_else(|| {
                AppError::validation(format!("ingredients.{k}.foodId"), "No existe el alimento.")
            })?;
            calculate_ingredient(food, i, k)
        })
        .collect::<AppResult<Vec<_>>>()?;
    let total = sum_amount_lists(ingredients.iter().map(|i| i.nutrients.as_slice()));
    let per_serving = total.iter().map(|t| t.scaled(input.servings)).collect();
    Ok(MealResult {
        energy: energy_distribution(&ingredients, EnergyConvention::Eu1169Annex14),
        plate: plate_composition(&ingredients),
        ingredients,
        servings: input.servings,
        total,
        per_serving,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::quantity::QuantityInput;
    use crate::domain::engine::totals::{find, TotalStatus};

    pub fn index(foods: &[CalcFood]) -> FoodIndex {
        foods.iter().map(|f| (f.id.clone(), f.clone())).collect()
    }

    pub fn item(f: &CalcFood, g: f64) -> IngredientInput {
        IngredientInput {
            food_id: f.id.clone(),
            quantity: QuantityInput::grams(g),
            role: None,
            allocation: vec![],
        }
    }

    /// Comida de referencia: arroz crudo 75 g, pollo asado 150 g, brócoli hervido 200 g, aceite 10 g.
    pub fn reference_meal(servings: f64) -> (MealCalcInput, FoodIndex) {
        let (r, c, b, o) = (
            rice_raw(),
            chicken_roasted(),
            broccoli_boiled(),
            olive_oil(),
        );
        (
            MealCalcInput {
                ingredients: vec![
                    item(&r, 75.0),
                    item(&c, 150.0),
                    item(&b, 200.0),
                    item(&o, 10.0),
                ],
                servings,
            },
            index(&[r, c, b, o]),
        )
    }

    #[test]
    fn comida_de_referencia_dos_raciones() {
        // Energía: 273,75 + 247,5 + 70 + 88,4 = 679,65 kcal; por ración 339,825.
        // Proteína: 5,3475 + 46,5 + 4,76 + 0 = 56,6075 g.
        let (input, foods) = reference_meal(2.0);
        let m = calculate_meal(&input, &foods).unwrap();
        let e = find(&m.total, "energy_kcal").unwrap();
        assert!(close(e.value.unwrap(), 679.65));
        assert_eq!(e.status, TotalStatus::Complete);
        assert!(close(
            find(&m.per_serving, "energy_kcal").unwrap().value.unwrap(),
            339.825
        ));
        assert!(close(
            find(&m.total, "protein").unwrap().value.unwrap(),
            56.6075
        ));
        // Fibra: 0,975 + 0 + 6,6 + 0 = 7,575 g
        assert!(close(
            find(&m.total, "fiber").unwrap().value.unwrap(),
            7.575
        ));
        // Vitamina C solo en brócoli → parcial, no 0
        let c = find(&m.total, "vitamin_c").unwrap();
        assert_eq!(c.status, TotalStatus::Partial);
        assert!(close(c.value.unwrap(), 129.8));
        assert_eq!(c.missing_in, vec![0, 1, 3]);
    }

    #[test]
    fn distribucion_de_macros_de_referencia() {
        // P 56,6075×4 = 226,43; HC totales 74,36×4 = 297,44; G 16,67×9 = 150,03; Σ 673,9
        let (input, foods) = reference_meal(1.0);
        let e = calculate_meal(&input, &foods).unwrap().energy;
        assert!(close(e.protein.kcal.unwrap(), 226.43));
        assert!(close(e.carbohydrate.kcal.unwrap(), 297.44));
        assert!(close(e.fat.kcal.unwrap(), 150.03));
        assert!(close(e.denominator_kcal, 673.9));
        assert!(close(
            e.protein.pct_of_macro_energy.unwrap(),
            226.43 / 673.9 * 100.0
        ));
        assert!(close(e.difference_kcal.unwrap(), 679.65 - 673.9));
    }

    #[test]
    fn determinista() {
        let (input, foods) = reference_meal(2.0);
        let a = calculate_meal(&input, &foods).unwrap();
        let b = calculate_meal(&input, &foods).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }

    #[test]
    fn cambiar_cantidad_actualiza_totales() {
        let (mut input, foods) = reference_meal(1.0);
        input.ingredients[0].quantity.amount = 150.0; // +75 g de arroz crudo = +273,75 kcal
        let m = calculate_meal(&input, &foods).unwrap();
        assert!(close(
            find(&m.total, "energy_kcal").unwrap().value.unwrap(),
            679.65 + 273.75
        ));
    }

    #[test]
    fn validaciones() {
        let (mut input, foods) = reference_meal(0.0);
        assert!(calculate_meal(&input, &foods).is_err());
        input.servings = 1.0;
        input.ingredients[0].food_id = "no-existe".into();
        assert!(calculate_meal(&input, &foods).is_err());
    }

    #[test]
    fn comida_vacia() {
        let m = calculate_meal(
            &MealCalcInput {
                ingredients: vec![],
                servings: 1.0,
            },
            &FoodIndex::new(),
        )
        .unwrap();
        assert_eq!(
            find(&m.total, "energy_kcal").unwrap().status,
            TotalStatus::Empty
        );
        assert_eq!(m.energy.protein.pct_of_macro_energy, None);
    }
}
