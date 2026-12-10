//! Registros de referencia para tests. Valores **reales** copiados de USDA FoodData Central,
//! SR Legacy 2018-04 (CC0), fichero incluido en `data/usda/FoodData_Central_sr_legacy_food_json_2018-04.zip`.
//! Por 100 g de porción comestible. Solo se copian los nutrientes que usan los tests; el resto queda
//! ausente a propósito. `carbohydrate_total` = «Carbohydrate, by difference» (ID 1005).
//!
//! Rendimientos, retenciones y % comestible NO vienen de ninguna tabla publicada: cada test que los usa
//! los declara como «dato de prueba».
use super::food::{CalcFood, CulinaryRole};
use crate::domain::composition::{Basis, NutrientValue, Portion, PreparationState, ValueStatus};

fn food(
    fdc: &str,
    name: &str,
    state: PreparationState,
    role: CulinaryRole,
    values: &[(&str, f64)],
    portions: &[(&str, f64)],
) -> CalcFood {
    CalcFood {
        id: format!("usda-fdc-sr-legacy:{fdc}"),
        name: name.into(),
        source_id: "usda-fdc-sr-legacy".into(),
        source_food_id: Some(fdc.into()),
        preparation_state: state,
        basis: Basis::Per100g,
        nutrients: values
            .iter()
            .map(|(code, v)| NutrientValue {
                code: (*code).into(),
                value: Some(*v),
                status: ValueStatus::Reported,
                derivation: None,
            })
            .collect(),
        portions: portions
            .iter()
            .map(|(label, g)| Portion {
                label: (*label).into(),
                amount: Some(1.0),
                unit: None,
                gram_weight: *g,
            })
            .collect(),
        edible_portion_pct: None,
        culinary_role: Some(role),
        yields: vec![],
        retention: vec![],
    }
}

/// FDC 168877 — Rice, white, long-grain, regular, raw, enriched.
pub fn rice_raw() -> CalcFood {
    food(
        "168877",
        "Rice, white, long-grain, regular, raw, enriched",
        PreparationState::Raw,
        CulinaryRole::Carbohydrate,
        &[
            ("energy_kcal", 365.0),
            ("protein", 7.13),
            ("carbohydrate_total", 80.0),
            ("sugars", 0.12),
            ("fiber", 1.3),
            ("fat_total", 0.66),
            ("fat_saturated", 0.18),
            ("sodium", 5.0),
            ("iron", 4.31),
        ],
        &[("cup", 185.0)],
    )
}

/// FDC 168878 — Rice, white, long-grain, regular, enriched, cooked.
pub fn rice_cooked() -> CalcFood {
    food(
        "168878",
        "Rice, white, long-grain, regular, enriched, cooked",
        PreparationState::Cooked,
        CulinaryRole::Carbohydrate,
        &[
            ("energy_kcal", 130.0),
            ("protein", 2.69),
            ("carbohydrate_total", 28.2),
            ("fiber", 0.4),
            ("fat_total", 0.28),
        ],
        &[("cup", 158.0)],
    )
}

/// FDC 171477 — Chicken, broilers or fryers, breast, meat only, cooked, roasted.
pub fn chicken_roasted() -> CalcFood {
    food(
        "171477",
        "Chicken, broilers or fryers, breast, meat only, cooked, roasted",
        PreparationState::Roasted,
        CulinaryRole::Protein,
        &[
            ("energy_kcal", 165.0),
            ("protein", 31.0),
            ("carbohydrate_total", 0.0),
            ("fiber", 0.0),
            ("fat_total", 3.57),
            ("fat_saturated", 1.01),
            ("sodium", 74.0),
        ],
        &[],
    )
}

/// FDC 170379 — Broccoli, raw.
pub fn broccoli_raw() -> CalcFood {
    food(
        "170379",
        "Broccoli, raw",
        PreparationState::Raw,
        CulinaryRole::Vegetable,
        &[
            ("energy_kcal", 34.0),
            ("protein", 2.82),
            ("carbohydrate_total", 6.64),
            ("fiber", 2.6),
            ("fat_total", 0.37),
            ("vitamin_c", 89.2),
        ],
        &[],
    )
}

/// FDC 169967 — Broccoli, cooked, boiled, drained, without salt.
pub fn broccoli_boiled() -> CalcFood {
    food(
        "169967",
        "Broccoli, cooked, boiled, drained, without salt",
        PreparationState::Boiled,
        CulinaryRole::Vegetable,
        &[
            ("energy_kcal", 35.0),
            ("protein", 2.38),
            ("carbohydrate_total", 7.18),
            ("sugars", 1.39),
            ("fiber", 3.3),
            ("fat_total", 0.41),
            ("fat_saturated", 0.079),
            ("sodium", 41.0),
            ("vitamin_c", 64.9),
        ],
        &[],
    )
}

/// FDC 171413 — Oil, olive, salad or cooking.
pub fn olive_oil() -> CalcFood {
    food(
        "171413",
        "Oil, olive, salad or cooking",
        PreparationState::Unspecified,
        CulinaryRole::AddedFat,
        &[
            ("energy_kcal", 884.0),
            ("protein", 0.0),
            ("carbohydrate_total", 0.0),
            ("fiber", 0.0),
            ("fat_total", 100.0),
            ("fat_saturated", 13.8),
            ("sodium", 2.0),
        ],
        &[("tablespoon", 13.5), ("tsp", 4.5)],
    )
}

/// FDC 173800 — Chickpeas, mature seeds, canned, drained solids.
pub fn chickpeas_drained() -> CalcFood {
    food(
        "173800",
        "Chickpeas (garbanzo beans, bengal gram), mature seeds, canned, drained solids",
        PreparationState::Drained,
        CulinaryRole::LegumeMixed,
        &[
            ("energy_kcal", 139.0),
            ("protein", 7.05),
            ("carbohydrate_total", 22.5),
            ("fiber", 6.4),
            ("fat_total", 2.77),
            ("sodium", 246.0),
        ],
        &[("can drained", 253.0)],
    )
}

/// FDC 173944 — Bananas, raw.
pub fn banana() -> CalcFood {
    food(
        "173944",
        "Bananas, raw",
        PreparationState::Raw,
        CulinaryRole::Fruit,
        &[
            ("energy_kcal", 89.0),
            ("protein", 1.09),
            ("carbohydrate_total", 22.8),
            ("sugars", 12.2),
            ("fiber", 2.6),
            ("fat_total", 0.33),
            ("vitamin_c", 8.7),
        ],
        &[],
    )
}

pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * a.abs().max(b.abs()).max(1.0)
}
