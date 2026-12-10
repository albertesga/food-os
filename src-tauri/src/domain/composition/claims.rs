//! Filtros nutricionales. Umbrales del anexo del Reglamento (CE) 1924/2006 [EU1924]; factores de
//! energía del anexo XIV del Reglamento (UE) 1169/2011 [EU1169-XIV]. Se aplican por 100 g o 100 ml
//! y no califican un alimento de "sano" o "no sano". Sin el dato necesario, el filtro no se cumple.
use serde::{Deserialize, Serialize};

use super::model::Basis;

/// [EU1169-XIV] proteína 4 kcal/g; grasa 9 kcal/g.
pub const KCAL_PER_G_PROTEIN: f64 = 4.0;
pub const KCAL_PER_G_FAT: f64 = 9.0;

/// [EU1924] "Alto contenido de proteínas": ≥ 20 % del valor energético aportado por proteínas.
pub const HIGH_PROTEIN_ENERGY_FRACTION: f64 = 0.20;
/// [EU1924] "Alto contenido de fibra": ≥ 6 g/100 g o ≥ 3 g/100 kcal.
pub const HIGH_FIBER_G_PER_100G: f64 = 6.0;
pub const HIGH_FIBER_G_PER_100KCAL: f64 = 3.0;
/// [EU1924] "Bajo contenido de grasas saturadas": ≤ 1,5 g/100 g (sólidos) o ≤ 0,75 g/100 ml
/// (líquidos) y ≤ 10 % de la energía. El reglamento suma saturadas + trans; aquí se suman las
/// trans cuando hay dato y la UI lo indica.
pub const LOW_SATFAT_G_PER_100G: f64 = 1.5;
pub const LOW_SATFAT_G_PER_100ML: f64 = 0.75;
pub const LOW_SATFAT_ENERGY_FRACTION: f64 = 0.10;
/// [EU1924] "Bajo contenido de azúcares": ≤ 5 g/100 g (sólidos) o ≤ 2,5 g/100 ml (líquidos).
pub const LOW_SUGARS_G_PER_100G: f64 = 5.0;
pub const LOW_SUGARS_G_PER_100ML: f64 = 2.5;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutritionFilter {
    #[serde(default)]
    pub high_protein: bool,
    #[serde(default)]
    pub high_fiber: bool,
    #[serde(default)]
    pub low_saturated_fat: bool,
    #[serde(default)]
    pub low_sugars: bool,
    pub energy_min_kcal: Option<f64>,
    pub energy_max_kcal: Option<f64>,
    /// Mínimo de carbohidratos (g por 100 g/ml) elegido por el usuario: no hay umbral oficial.
    pub carbohydrate_min_g: Option<f64>,
}

impl NutritionFilter {
    pub fn is_empty(&self) -> bool {
        *self == NutritionFilter::default()
    }
}

/// Valores de un alimento necesarios para los filtros.
#[derive(Debug, Clone, Copy, Default)]
pub struct FilterValues {
    pub basis: Option<Basis>,
    pub energy_kcal: Option<f64>,
    pub protein: Option<f64>,
    pub fiber: Option<f64>,
    pub fat_saturated: Option<f64>,
    pub fat_trans: Option<f64>,
    pub sugars: Option<f64>,
    /// Disponibles; si no hay, según etiqueta; si no, totales.
    pub carbohydrate: Option<f64>,
}

pub fn high_protein(v: &FilterValues) -> bool {
    matches!((v.protein, v.energy_kcal), (Some(p), Some(e)) if e > 0.0 && p * KCAL_PER_G_PROTEIN >= HIGH_PROTEIN_ENERGY_FRACTION * e)
}

pub fn high_fiber(v: &FilterValues) -> bool {
    match v.fiber {
        Some(f) if f >= HIGH_FIBER_G_PER_100G => true,
        Some(f) => {
            matches!(v.energy_kcal, Some(e) if e > 0.0 && f * 100.0 / e >= HIGH_FIBER_G_PER_100KCAL)
        }
        None => false,
    }
}

pub fn low_saturated_fat(v: &FilterValues) -> bool {
    let (Some(s), Some(e), Some(b)) = (v.fat_saturated, v.energy_kcal, v.basis) else {
        return false;
    };
    let s = s + v.fat_trans.unwrap_or(0.0);
    let limit = match b {
        Basis::Per100g => LOW_SATFAT_G_PER_100G,
        Basis::Per100ml => LOW_SATFAT_G_PER_100ML,
    };
    s <= limit && s * KCAL_PER_G_FAT <= LOW_SATFAT_ENERGY_FRACTION * e
}

pub fn low_sugars(v: &FilterValues) -> bool {
    let (Some(s), Some(b)) = (v.sugars, v.basis) else {
        return false;
    };
    s <= match b {
        Basis::Per100g => LOW_SUGARS_G_PER_100G,
        Basis::Per100ml => LOW_SUGARS_G_PER_100ML,
    }
}

pub fn matches(f: &NutritionFilter, v: &FilterValues) -> bool {
    (!f.high_protein || high_protein(v))
        && (!f.high_fiber || high_fiber(v))
        && (!f.low_saturated_fat || low_saturated_fat(v))
        && (!f.low_sugars || low_sugars(v))
        && f.energy_min_kcal
            .map_or(true, |m| v.energy_kcal.is_some_and(|e| e >= m))
        && f.energy_max_kcal
            .map_or(true, |m| v.energy_kcal.is_some_and(|e| e <= m))
        && f.carbohydrate_min_g
            .map_or(true, |m| v.carbohydrate.is_some_and(|c| c >= m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v() -> FilterValues {
        FilterValues {
            basis: Some(Basis::Per100g),
            ..Default::default()
        }
    }

    #[test]
    fn proteina_20_por_ciento_de_la_energia() {
        // 25 g × 4 = 100 kcal = 20 % de 500 kcal → cumple justo en el umbral.
        assert!(high_protein(&FilterValues {
            protein: Some(25.0),
            energy_kcal: Some(500.0),
            ..v()
        }));
        assert!(!high_protein(&FilterValues {
            protein: Some(24.9),
            energy_kcal: Some(500.0),
            ..v()
        }));
        assert!(!high_protein(&FilterValues {
            protein: Some(25.0),
            ..v()
        }));
    }

    #[test]
    fn fibra_por_100_g_o_por_100_kcal() {
        assert!(high_fiber(&FilterValues {
            fiber: Some(6.0),
            ..v()
        }));
        assert!(high_fiber(&FilterValues {
            fiber: Some(3.0),
            energy_kcal: Some(100.0),
            ..v()
        }));
        assert!(!high_fiber(&FilterValues {
            fiber: Some(3.0),
            energy_kcal: Some(200.0),
            ..v()
        }));
        assert!(!high_fiber(&v()));
    }

    #[test]
    fn saturadas_solidos_y_liquidos() {
        assert!(low_saturated_fat(&FilterValues {
            fat_saturated: Some(1.5),
            energy_kcal: Some(200.0),
            ..v()
        }));
        assert!(!low_saturated_fat(&FilterValues {
            fat_saturated: Some(1.5),
            energy_kcal: Some(100.0),
            ..v()
        })); // 13,5 % > 10 %
        let liquid = FilterValues {
            basis: Some(Basis::Per100ml),
            fat_saturated: Some(1.0),
            energy_kcal: Some(500.0),
            ..v()
        };
        assert!(!low_saturated_fat(&liquid));
        assert!(!low_saturated_fat(&FilterValues {
            fat_saturated: Some(0.5),
            ..v()
        }));
    }

    #[test]
    fn azucares_y_dato_ausente() {
        assert!(low_sugars(&FilterValues {
            sugars: Some(5.0),
            ..v()
        }));
        assert!(!low_sugars(&FilterValues {
            basis: Some(Basis::Per100ml),
            sugars: Some(3.0),
            ..v()
        }));
        assert!(!low_sugars(&v()));
    }

    #[test]
    fn rangos() {
        let f = NutritionFilter {
            energy_min_kcal: Some(50.0),
            energy_max_kcal: Some(150.0),
            ..Default::default()
        };
        assert!(matches(
            &f,
            &FilterValues {
                energy_kcal: Some(100.0),
                ..v()
            }
        ));
        assert!(!matches(
            &f,
            &FilterValues {
                energy_kcal: Some(160.0),
                ..v()
            }
        ));
        assert!(!matches(&f, &v()));
        assert!(matches(&NutritionFilter::default(), &v()));
    }
}
