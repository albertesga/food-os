//! Datos de prueba de la compra (sin BD).
use super::{FoodInfo, UseOrigin};
use crate::domain::composition::{Basis, PreparationState};
use crate::domain::engine::food::{CookingYield, FoodRef};
use crate::domain::engine::ingredient::IngredientResult;
use crate::domain::engine::quantity::{Conversion, QuantityInput};

pub fn info(id: &str, name: &str) -> FoodInfo {
    FoodInfo {
        id: id.into(),
        name: name.into(),
        concept_id: None,
        concept_name: None,
        category: None,
        concept_category: None,
        source_group: None,
        preparation_state: PreparationState::Raw,
        basis: Basis::Per100g,
        edible_portion_pct: None,
        yields: vec![],
        group_override: None,
        preferred_unit: None,
        prep_minutes: None,
    }
}

pub fn origin(entry_id: i64, factor: f64) -> UseOrigin {
    UseOrigin {
        entry_id,
        date: "2026-12-14".into(),
        slot_name: "Comida".into(),
        meal_name: "Bol".into(),
        factor,
    }
}

pub fn yield_(raw: Option<&str>, cooked: Option<&str>, pct: f64) -> CookingYield {
    CookingYield {
        raw_food_id: raw.map(Into::into),
        cooked_food_id: cooked.map(Into::into),
        method: None,
        yield_pct: pct,
        source_id: "usda-test".into(),
        source_ref: "tabla".into(),
    }
}

fn base(food_id: &str, state: PreparationState, g: f64) -> IngredientResult {
    IngredientResult {
        position: 0,
        food: FoodRef {
            id: food_id.into(),
            name: food_id.into(),
            source_id: "user".into(),
            source_food_id: None,
            preparation_state: state,
            basis: Basis::Per100g,
        },
        quantity: QuantityInput::grams(g),
        entered: g,
        edible_as_weighed: g,
        record_amount: g,
        conversion: Conversion::None,
        steps: vec![],
        role: None,
        allocation: vec![],
        nutrients: vec![],
        warnings: vec![],
    }
}

/// Registro crudo pesado crudo.
pub fn ing_raw(food_id: &str, g: f64) -> IngredientResult {
    base(food_id, PreparationState::Raw, g)
}

/// Registro crudo pesado hervido con rendimiento `pct`.
pub fn ing_cooked_from_raw(food_id: &str, cooked_g: f64, pct: f64) -> IngredientResult {
    let mut i = base(food_id, PreparationState::Raw, cooked_g);
    i.quantity.weighed_state = Some(PreparationState::Boiled);
    i.record_amount = cooked_g * 100.0 / pct;
    i.conversion = Conversion::RawRecordWeighedCooked {
        cooked_state: PreparationState::Boiled,
        yield_pct: pct,
        origin: "usda-test · tabla".into(),
    };
    i
}

/// Pesado en el estado del registro.
pub fn ing_in_record_state(f: &FoodInfo, g: f64) -> IngredientResult {
    base(&f.id, f.preparation_state, g)
}
