//! Definiciones de nutrientes y unidades. Debe coincidir con `nutrient_definition` (migración 0003);
//! un test de `db` lo comprueba.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    #[serde(rename = "kcal")]
    Kcal,
    #[serde(rename = "kJ")]
    KJ,
    #[serde(rename = "g")]
    G,
    #[serde(rename = "mg")]
    Mg,
    #[serde(rename = "µg")]
    Ug,
}

impl Unit {
    /// Acepta las grafías de las fuentes (USDA usa "G", "MG", "UG", "KCAL"; otros "mcg", "μg").
    pub fn parse(s: &str) -> Option<Unit> {
        match s.trim().to_lowercase().as_str() {
            "kcal" => Some(Unit::Kcal),
            "kj" => Some(Unit::KJ),
            "g" => Some(Unit::G),
            "mg" => Some(Unit::Mg),
            "µg" | "μg" | "ug" | "mcg" => Some(Unit::Ug),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Unit::Kcal => "kcal",
            Unit::KJ => "kJ",
            Unit::G => "g",
            Unit::Mg => "mg",
            Unit::Ug => "µg",
        }
    }
    fn mass_in_ug(self) -> Option<f64> {
        match self {
            Unit::G => Some(1e6),
            Unit::Mg => Some(1e3),
            Unit::Ug => Some(1.0),
            _ => None,
        }
    }
}

/// Convierte entre unidades de masa (g, mg, µg). La energía solo se acepta en su misma unidad:
/// kcal y kJ son nutrientes distintos y no se convierten (se guarda lo que da la fuente).
pub fn convert(value: f64, from: Unit, to: Unit) -> Option<f64> {
    if from == to {
        return Some(value);
    }
    match (from.mass_in_ug(), to.mass_in_ug()) {
        (Some(f), Some(t)) => Some(value * f / t),
        _ => None,
    }
}

pub struct NutrientDef {
    pub code: &'static str,
    pub unit: Unit,
}

const fn d(code: &'static str, unit: Unit) -> NutrientDef {
    NutrientDef { code, unit }
}

pub const NUTRIENTS: &[NutrientDef] = &[
    d("energy_kcal", Unit::Kcal),
    d("energy_kj", Unit::KJ),
    d("water", Unit::G),
    d("protein", Unit::G),
    d("carbohydrate_total", Unit::G),
    d("carbohydrate_available", Unit::G),
    d("carbohydrate_label", Unit::G),
    d("sugars", Unit::G),
    d("starch", Unit::G),
    d("fiber", Unit::G),
    d("fat_total", Unit::G),
    d("fat_saturated", Unit::G),
    d("fat_monounsaturated", Unit::G),
    d("fat_polyunsaturated", Unit::G),
    d("fat_trans", Unit::G),
    d("cholesterol", Unit::Mg),
    d("alcohol", Unit::G),
    d("sodium", Unit::Mg),
    d("salt", Unit::G),
    d("calcium", Unit::Mg),
    d("iron", Unit::Mg),
    d("magnesium", Unit::Mg),
    d("potassium", Unit::Mg),
    d("phosphorus", Unit::Mg),
    d("zinc", Unit::Mg),
    d("selenium", Unit::Ug),
    d("iodine", Unit::Ug),
    d("vitamin_a", Unit::Ug),
    d("vitamin_c", Unit::Mg),
    d("vitamin_d", Unit::Ug),
    d("vitamin_e", Unit::Mg),
    d("vitamin_k", Unit::Ug),
    d("thiamin", Unit::Mg),
    d("riboflavin", Unit::Mg),
    d("niacin", Unit::Mg),
    d("pantothenic_acid", Unit::Mg),
    d("vitamin_b6", Unit::Mg),
    d("biotin", Unit::Ug),
    d("folate", Unit::Ug),
    d("vitamin_b12", Unit::Ug),
];

pub fn find(code: &str) -> Option<&'static NutrientDef> {
    NUTRIENTS.iter().find(|n| n.code == code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversiones_de_masa() {
        assert_eq!(convert(0.4, Unit::G, Unit::Mg), Some(400.0));
        assert_eq!(convert(2500.0, Unit::Ug, Unit::Mg), Some(2.5));
        assert_eq!(convert(100.0, Unit::Kcal, Unit::KJ), None);
        assert_eq!(convert(5.0, Unit::Kcal, Unit::Kcal), Some(5.0));
    }

    #[test]
    fn grafias_de_unidades() {
        assert_eq!(Unit::parse("MG"), Some(Unit::Mg));
        assert_eq!(Unit::parse("UG"), Some(Unit::Ug));
        assert_eq!(Unit::parse("µg"), Some(Unit::Ug));
        assert_eq!(Unit::parse("IU"), None);
    }
}
