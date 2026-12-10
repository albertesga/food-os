//! Modelo canónico de alimento.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FoodKind {
    /// Concepto de catálogo (Fase 1): sin valores propios.
    Concept,
    Generic,
    Branded,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreparationState {
    Unspecified,
    Raw,
    Cooked,
    Boiled,
    Grilled,
    Roasted,
    Fried,
    Drained,
    Frozen,
    Dried,
    AsSold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Basis {
    #[serde(rename = "per_100g")]
    Per100g,
    #[serde(rename = "per_100ml")]
    Per100ml,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueStatus {
    /// Valor dado por la fuente; su derivación original va en `derivation`.
    Reported,
    /// Calculado por FOOD OS con una regla citada (p. ej., sal = sodio × 2,5).
    Calculated,
    /// Introducido desde una etiqueta.
    Label,
    Trace,
    BelowDetection,
    NotAvailable,
}

impl ValueStatus {
    pub fn needs_value(self) -> bool {
        matches!(
            self,
            ValueStatus::Reported | ValueStatus::Calculated | ValueStatus::Label
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    Catalog,
    OfficialGenericLocal,
    OfficialAnalytical,
    OfficialCompiled,
    ManufacturerLabel,
    Crowdsourced,
    UserEntered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    NotApplicable,
    Official,
    Unverified,
    UserEntered,
    UserVerified,
}

/// Valor de un nutriente tal como llega de una fuente (unidad sin normalizar).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawNutrient {
    pub code: String,
    pub value: Option<f64>,
    pub unit: Option<String>,
    pub status: ValueStatus,
    pub derivation: Option<String>,
}

/// Valor normalizado a la unidad canónica de su nutriente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientValue {
    pub code: String,
    pub value: Option<f64>,
    pub status: ValueStatus,
    pub derivation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Portion {
    pub label: String,
    pub amount: Option<f64>,
    pub unit: Option<String>,
    pub gram_weight: f64,
}

/// Registro leído de una fuente, antes de normalizar y validar.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FoodDraft {
    /// Fuente del registro si el formato la determina (p. ej., `dataType` de USDA).
    pub source_id: Option<String>,
    pub source_food_id: Option<String>,
    pub name: String,
    pub source_name: Option<String>,
    pub kind: Option<FoodKind>,
    pub preparation_state: Option<PreparationState>,
    pub basis: Option<Basis>,
    pub brand: Option<String>,
    pub scientific_name: Option<String>,
    pub barcodes: Vec<String>,
    pub category: Option<String>,
    pub food_group: Option<String>,
    pub aliases: Vec<String>,
    pub nutrients: Vec<RawNutrient>,
    pub portions: Vec<Portion>,
    pub source_updated_at: Option<String>,
    pub edible_portion_pct: Option<f64>,
    pub notes: Option<String>,
}

/// Registro canónico listo para guardar.
#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalFood {
    pub source_id: String,
    pub source_food_id: Option<String>,
    pub name: String,
    pub name_norm: String,
    pub source_name: Option<String>,
    pub kind: FoodKind,
    pub preparation_state: PreparationState,
    pub basis: Basis,
    pub brand: Option<String>,
    pub scientific_name: Option<String>,
    pub barcodes: Vec<String>,
    pub category: Option<String>,
    pub food_group: Option<String>,
    pub aliases: Vec<String>,
    pub nutrients: Vec<NutrientValue>,
    pub portions: Vec<Portion>,
    pub source_updated_at: Option<String>,
    pub edible_portion_pct: Option<f64>,
    pub notes: Option<String>,
}

impl CanonicalFood {
    pub fn value(&self, code: &str) -> Option<f64> {
        self.nutrients
            .iter()
            .find(|n| n.code == code)
            .and_then(|n| n.value)
    }
}

/// Las 13 categorías del catálogo (Fase 1).
pub const CATEGORIES: [&str; 13] = [
    "cereals_grains",
    "potatoes_tubers",
    "legumes",
    "meat_poultry",
    "fish_seafood",
    "eggs",
    "dairy",
    "plant_proteins",
    "vegetables",
    "fruit",
    "nuts_seeds",
    "oils_fats",
    "sauces_condiments",
];

pub fn enum_str<T: Serialize>(v: T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

pub fn enum_parse<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s.into())).ok()
}
