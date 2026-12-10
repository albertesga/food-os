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

pub const MAX_LABEL: usize = 120;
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
                    quantity: normalized_quantity(&i.quantity),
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
        for (k, i) in self.ingredients.iter().enumerate() {
            let q = &i.quantity;
            if !q.amount.is_finite() || q.amount <= 0.0 {
                return Err(AppError::validation(
                    format!("ingredients.{k}.quantity.amount"),
                    "La cantidad debe ser mayor que 0.",
                ));
            }
            if q.portion_label
                .as_ref()
                .is_some_and(|l| l.chars().count() > MAX_LABEL)
            {
                return Err(AppError::validation(
                    format!("ingredients.{k}.quantity.portionLabel"),
                    "Nombre de ración demasiado largo.",
                ));
            }
        }
        super::targets::validate_targets(&self.targets, self.margin_pct)
    }
}

/// Deja a `None` los campos de cantidad que no aplican, para no guardar en el histórico datos que el
/// motor no usó.
pub fn normalized_quantity(q: &QuantityInput) -> QuantityInput {
    use crate::domain::engine::quantity::{MeasuredAs, QuantityUnit};
    let mut q = q.clone();
    if q.unit != QuantityUnit::Portion {
        q.portion_label = None;
    }
    if q.measured_as != MeasuredAs::NetWithLiquid {
        q.label_net_g = None;
        q.label_drained_g = None;
    }
    if q.weighed_state.is_none() {
        q.user_yield_pct = None;
    }
    q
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

    #[test]
    fn cantidad_cero_y_campos_que_no_aplican() {
        let mut d = MealDraft {
            format: PlateFormat::Bowl,
            servings: 1.0,
            ingredients: vec![ing("a", 0.0, false)],
            targets: vec![],
            margin_pct: 5.0,
        };
        assert!(d.validate().is_err());
        d.ingredients[0].quantity.amount = 10.0;
        d.ingredients[0].quantity.portion_label = Some("taza".into());
        d.ingredients[0].quantity.user_yield_pct = Some(-5.0);
        d.ingredients[0].quantity.label_net_g = Some(1e9);
        let q = &d.calc_input().ingredients[0].quantity;
        assert_eq!(
            (q.portion_label.clone(), q.user_yield_pct, q.label_net_g),
            (None, None, None)
        );
    }
}
