//! Fixtures SINTÉTICAS para los tests del generador. Los valores son inventados a propósito (números
//! redondos con perfiles plausibles) y NO representan ningún alimento real: sirven para comprobar el
//! optimizador, no la composición. En producción el generador solo usa registros reales de la base.
use crate::domain::composition::{Basis, NutrientValue, PreparationState, ValueStatus};
use crate::domain::engine::food::{CalcFood, CulinaryRole};
use crate::domain::foods::PreferenceLevel;
use crate::domain::preferences::{DataStatus, Verdict};

use super::model::{Candidate, CandidateInput};

/// (id, rol, kcal, proteína, HC, grasa, fibra) por 100 g.
type Row = (&'static str, CulinaryRole, f64, f64, f64, f64, f64);

pub const ROWS: &[Row] = &[
    (
        "syn-hc-a",
        CulinaryRole::Carbohydrate,
        360.0,
        7.0,
        80.0,
        1.0,
        1.5,
    ),
    (
        "syn-hc-b",
        CulinaryRole::Carbohydrate,
        350.0,
        12.0,
        72.0,
        1.5,
        3.0,
    ),
    (
        "syn-hc-c",
        CulinaryRole::Carbohydrate,
        80.0,
        2.0,
        17.0,
        0.1,
        2.0,
    ),
    (
        "syn-prot-a",
        CulinaryRole::Protein,
        165.0,
        31.0,
        0.0,
        3.6,
        0.0,
    ),
    (
        "syn-prot-b",
        CulinaryRole::Protein,
        145.0,
        15.0,
        3.0,
        9.0,
        2.0,
    ),
    (
        "syn-prot-c",
        CulinaryRole::Protein,
        143.0,
        12.5,
        0.7,
        9.5,
        0.0,
    ),
    (
        "syn-veg-a",
        CulinaryRole::Vegetable,
        35.0,
        2.4,
        7.0,
        0.4,
        3.3,
    ),
    (
        "syn-veg-b",
        CulinaryRole::Vegetable,
        20.0,
        1.0,
        4.0,
        0.2,
        1.5,
    ),
    (
        "syn-veg-c",
        CulinaryRole::Vegetable,
        25.0,
        1.5,
        4.5,
        0.3,
        2.8,
    ),
    (
        "syn-fat-a",
        CulinaryRole::AddedFat,
        880.0,
        0.0,
        0.0,
        100.0,
        0.0,
    ),
    (
        "syn-fat-b",
        CulinaryRole::AddedFat,
        570.0,
        20.0,
        20.0,
        48.0,
        9.0,
    ),
    (
        "syn-leg-a",
        CulinaryRole::LegumeMixed,
        120.0,
        9.0,
        20.0,
        0.5,
        8.0,
    ),
    (
        "syn-fruit-a",
        CulinaryRole::Fruit,
        90.0,
        1.0,
        23.0,
        0.3,
        2.6,
    ),
];

pub fn food(r: &Row) -> CalcFood {
    let (id, role, kcal, p, c, f, fib) = *r;
    let values = [
        ("energy_kcal", kcal),
        ("protein", p),
        ("carbohydrate_total", c),
        ("fat_total", f),
        ("fiber", fib),
    ];
    CalcFood {
        id: id.into(),
        name: format!("Sintético {id}"),
        source_id: "test-synthetic".into(),
        source_food_id: None,
        preparation_state: PreparationState::Unspecified,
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
        portions: vec![],
        edible_portion_pct: None,
        culinary_role: Some(role),
        yields: vec![],
        retention: vec![],
    }
}

pub fn verdict() -> Verdict {
    Verdict {
        allowed: true,
        allergy_blocked: false,
        blocks: vec![],
        warnings: vec![],
        level: PreferenceLevel::Neutral,
        level_source: None,
        availability: None,
        in_pantry: false,
        data_status: DataStatus::Catalog,
    }
}

pub fn input(id: &str) -> CandidateInput {
    CandidateInput {
        food_id: id.into(),
        min_g: None,
        max_g: None,
        locked_g: None,
        preferred: false,
        role: None,
    }
}

pub fn candidate(id: &str) -> Candidate {
    let r = ROWS
        .iter()
        .find(|r| r.0 == id)
        .unwrap_or_else(|| panic!("fixture {id}"));
    let f = food(r);
    Candidate {
        input: input(id),
        role: f.culinary_role,
        food: f,
        verdict: verdict(),
        price_per_kg: None,
        prep_minutes: None,
    }
}

pub fn all() -> Vec<Candidate> {
    ROWS.iter().map(|r| candidate(r.0)).collect()
}

pub fn some(ids: &[&str]) -> Vec<Candidate> {
    ids.iter().map(|id| candidate(id)).collect()
}
