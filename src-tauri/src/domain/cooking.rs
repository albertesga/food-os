//! Preferencias de cocina.
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrepTime {
    NoCooking,
    Under10,
    From10To20,
    From20To40,
    Over40,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatchCooking {
    No,
    Sometimes,
    Yes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Temperature {
    Cold,
    Hot,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Budget {
    Tight,
    Medium,
    Flexible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CookingMethod {
    Raw,
    Grill,
    Oven,
    Boil,
    Steam,
    Saute,
    AirFryer,
    Microwave,
    Stew,
    PressureCook,
    SlowCook,
    Fry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Equipment {
    Hob,
    Oven,
    Microwave,
    AirFryer,
    GrillPan,
    Blender,
    FoodProcessor,
    PressureCooker,
    SlowCooker,
    Steamer,
    KitchenScale,
    MealPrepContainers,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CookingPreferences {
    pub max_prep_time: PrepTime,
    pub methods: Vec<CookingMethod>,
    pub batch_cooking: BatchCooking,
    pub temperature: Temperature,
    pub equipment: Vec<Equipment>,
    pub budget: Budget,
    pub ingredients_per_meal: u32,
    pub repeat_meals_ok: bool,
}

impl CookingPreferences {
    pub fn validated(mut self) -> AppResult<Self> {
        if !(2..=12).contains(&self.ingredients_per_meal) {
            return Err(AppError::validation(
                "ingredientsPerMeal",
                "Elige entre 2 y 12 ingredientes por comida.",
            ));
        }
        self.methods.sort();
        self.methods.dedup();
        self.equipment.sort();
        self.equipment.dedup();
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rango_de_ingredientes() {
        let mut c = CookingPreferences {
            max_prep_time: PrepTime::From10To20,
            methods: vec![
                CookingMethod::Oven,
                CookingMethod::Grill,
                CookingMethod::Oven,
            ],
            batch_cooking: BatchCooking::Yes,
            temperature: Temperature::Both,
            equipment: vec![Equipment::AirFryer, Equipment::Microwave],
            budget: Budget::Medium,
            ingredients_per_meal: 20,
            repeat_meals_ok: true,
        };
        assert!(c.clone().validated().is_err());
        c.ingredients_per_meal = 5;
        let v = c.validated().unwrap();
        assert_eq!(v.methods, vec![CookingMethod::Grill, CookingMethod::Oven]);
    }
}
