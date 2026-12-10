//! Borrador del constructor: formato de presentación, ingredientes (con bloqueo) y objetivos.
use serde::{Deserialize, Serialize};

use super::targets::{MealTarget, TargetEvaluation};
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::ingredient::{IngredientInput, RoleShare};
use crate::domain::engine::meal::{validate_shape, MealCalcInput, MealResult};
use crate::domain::engine::quantity::QuantityInput;
use crate::error::{AppError, AppResult};

/// Estructura de presentación del plato. No cambia el cálculo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlateFormat {
    Salad,
    #[default]
    Bowl,
    Plate,
    WarmBowl,
    ColdPlate,
    Wrap,
    Sandwich,
    Smoothie,
    Custom,
}

impl PlateFormat {
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuilderIngredient {
    pub food_id: String,
    pub quantity: QuantityInput,
    #[serde(default)]
    pub role: Option<CulinaryRole>,
    #[serde(default)]
    pub allocation: Vec<RoleShare>,
    /// Ingrediente y cantidad fijados por el usuario: ningún ajuste automático los cambia.
    #[serde(default)]
    pub locked: bool,
}

fn one() -> f64 {
    1.0
}

pub const DEFAULT_MARGIN_PCT: f64 = 5.0;
pub const MAX_MARGIN_PCT: f64 = 50.0;

fn default_margin() -> f64 {
    DEFAULT_MARGIN_PCT
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealDraft {
    #[serde(default)]
    pub format: PlateFormat,
    #[serde(default = "one")]
    pub servings: f64,
    pub ingredients: Vec<BuilderIngredient>,
    #[serde(default)]
    pub targets: Vec<MealTarget>,
    /// Margen (±%) para considerar un objetivo alcanzado. *Criterio FOOD OS*, editable.
    #[serde(default = "default_margin")]
    pub margin_pct: f64,
}

impl MealDraft {
    pub fn calc_input(&self) -> MealCalcInput {
        MealCalcInput {
            servings: self.servings,
            ingredients: self
                .ingredients
                .iter()
                .map(|i| IngredientInput {
                    food_id: i.food_id.clone(),
                    quantity: i.quantity.clone(),
                    role: i.role,
                    allocation: i.allocation.clone(),
                })
                .collect(),
        }
    }

    /// Posiciones de los ingredientes que un ajuste automático podría cambiar (no bloqueados).
    pub fn adjustable(&self) -> Vec<usize> {
        adjustable(&self.ingredients)
    }

    pub fn validate(&self) -> AppResult<()> {
        validate_shape(&self.calc_input())?;
        super::targets::validate_targets(&self.targets, self.margin_pct)
    }
}

pub fn adjustable(ingredients: &[BuilderIngredient]) -> Vec<usize> {
    ingredients
        .iter()
        .enumerate()
        .filter(|(_, i)| !i.locked)
        .map(|(k, _)| k)
        .collect()
}

/// Resultado de evaluar el borrador: cálculo del motor + objetivos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealEvaluation {
    pub result: MealResult,
    pub targets: TargetEvaluation,
    pub adjustable: Vec<usize>,
}

pub fn require_ingredients(d: &MealDraft) -> AppResult<()> {
    if d.ingredients.is_empty() {
        return Err(AppError::validation(
            "ingredients",
            "Añade al menos un ingrediente.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ing(id: &str, g: f64, locked: bool) -> BuilderIngredient {
        BuilderIngredient {
            food_id: id.into(),
            quantity: QuantityInput::grams(g),
            role: None,
            allocation: vec![],
            locked,
        }
    }

    #[test]
    fn bloqueados_no_son_ajustables() {
        let d = MealDraft {
            format: PlateFormat::Plate,
            servings: 1.0,
            ingredients: vec![
                ing("pollo", 150.0, true),
                ing("tomate", 100.0, false),
                ing("arroz", 160.0, false),
            ],
            targets: vec![],
            margin_pct: 5.0,
        };
        assert_eq!(d.adjustable(), vec![1, 2]);
        let c = d.calc_input();
        assert_eq!(c.ingredients.len(), 3);
        assert_eq!(c.ingredients[0].quantity.amount, 150.0);
    }

    #[test]
    fn formato_por_defecto_y_parseo() {
        let d: MealDraft =
            serde_json::from_value(serde_json::json!({ "ingredients": [] })).unwrap();
        assert_eq!(d.format, PlateFormat::Bowl);
        assert_eq!(d.margin_pct, DEFAULT_MARGIN_PCT);
        assert_eq!(PlateFormat::parse("warm_bowl"), Some(PlateFormat::WarmBowl));
        assert_eq!(PlateFormat::parse("pizza"), None);
        assert!(require_ingredients(&d).is_err());
    }
}
