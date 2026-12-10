//! Registro de alimento tal como lo consume el motor. Lo construye `db::calc_repo` a partir de la BD.
use serde::{Deserialize, Serialize};

use crate::domain::composition::{Basis, NutrientValue, Portion, PreparationState};

/// Rol culinario primario para la composición del plato. Códigos de la Fase 1 (`food.culinary_role`)
/// más `other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CulinaryRole {
    Carbohydrate,
    Protein,
    Vegetable,
    Fruit,
    AddedFat,
    LegumeMixed,
    Condiment,
    Other,
}

impl CulinaryRole {
    /// `None` para códigos sin rol (p. ej., `unassigned` de los registros importados).
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
}

/// Rendimiento de cocción publicado: masa cocinada / masa cruda × 100.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookingYield {
    pub raw_food_id: Option<String>,
    pub cooked_food_id: Option<String>,
    pub method: Option<PreparationState>,
    pub yield_pct: f64,
    pub source_id: String,
    pub source_ref: String,
}

/// Factor de retención de un nutriente para un método de preparación (%).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RetentionFactor {
    pub preparation_state: PreparationState,
    pub nutrient_code: String,
    pub retention_pct: f64,
    pub source_id: String,
    pub source_ref: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalcFood {
    pub id: String,
    pub name: String,
    pub source_id: String,
    pub source_food_id: Option<String>,
    pub preparation_state: PreparationState,
    pub basis: Basis,
    pub nutrients: Vec<NutrientValue>,
    pub portions: Vec<Portion>,
    pub edible_portion_pct: Option<f64>,
    pub culinary_role: Option<CulinaryRole>,
    pub yields: Vec<CookingYield>,
    pub retention: Vec<RetentionFactor>,
}

/// Referencia trazable al registro usado en un cálculo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodRef {
    pub id: String,
    pub name: String,
    pub source_id: String,
    pub source_food_id: Option<String>,
    pub preparation_state: PreparationState,
    pub basis: Basis,
}

impl CalcFood {
    pub fn food_ref(&self) -> FoodRef {
        FoodRef {
            id: self.id.clone(),
            name: self.name.clone(),
            source_id: self.source_id.clone(),
            source_food_id: self.source_food_id.clone(),
            preparation_state: self.preparation_state,
            basis: self.basis,
        }
    }

    pub fn nutrient(&self, code: &str) -> Option<&NutrientValue> {
        self.nutrients.iter().find(|n| n.code == code)
    }
}
