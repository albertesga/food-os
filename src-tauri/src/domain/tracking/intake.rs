//! Registro de ingesta (Fase 9): tipos, validaciones, instantánea a partir del resultado del motor y
//! diferencias plan ↔ real por ingrediente. Solo agrega lo que calcula el motor de la Fase 3: un
//! dato ausente sigue ausente.
use serde::{Deserialize, Serialize};

use crate::domain::builder::model::BuilderIngredient;
use crate::domain::composition::Basis;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::meal::MealResult;
use crate::domain::engine::totals::{AmountStatus, Total, TotalStatus};
use crate::error::{AppError, AppResult};

pub const MAX_ITEMS: usize = 60;
pub const MAX_NOTE: usize = 1000;
pub const MAX_LABEL: usize = 120;
pub const MAX_REASON: usize = 200;
/// Diferencia de cantidad que se considera «igual al plan» (g o ml), para absorber redondeos.
pub const SAME_AMOUNT_EPS: f64 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntakeSource {
    Plan,
    SavedMeal,
    Built,
    Food,
}

impl IntakeSource {
    pub fn as_str(self) -> &'static str {
        match self {
            IntakeSource::Plan => "plan",
            IntakeSource::SavedMeal => "saved_meal",
            IntakeSource::Built => "built",
            IntakeSource::Food => "food",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
}

/// Tipo de valor. Lo planificado nunca es un tipo de registro: sale del plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    /// Comido, cantidades pesadas.
    Consumed,
    /// Comido, cantidades estimadas por el usuario.
    Estimated,
    /// Procedente de otra app o dispositivo (reservado: sin importador en la Fase 9).
    Imported,
}

impl ValueKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ValueKind::Consumed => "consumed",
            ValueKind::Estimated => "estimated",
            ValueKind::Imported => "imported",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemChange {
    AsPlanned,
    Quantity,
    Substituted,
    Added,
    Removed,
    /// Registro sin referencia (comida construida o alimento suelto).
    None,
}

impl ItemChange {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemChange::AsPlanned => "as_planned",
            ItemChange::Quantity => "quantity",
            ItemChange::Substituted => "substituted",
            ItemChange::Added => "added",
            ItemChange::Removed => "removed",
            ItemChange::None => "none",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
}

/// Ingrediente de un registro. `planned_position` enlaza con el ingrediente de referencia (plan o
/// comida guardada) que sustituye o ajusta; `None` = añadido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogItem {
    #[serde(flatten)]
    pub ingredient: BuilderIngredient,
    #[serde(default)]
    pub planned_position: Option<usize>,
}

/// Ingrediente de referencia (plan o comida guardada) ya escalado a las raciones registradas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedItem {
    pub food_id: String,
    pub food_name: String,
    /// Porción comestible tal como se pesó (g o ml).
    pub edible: f64,
}

/// Total guardado de un registro con su cobertura.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTotal {
    pub code: String,
    pub unit: String,
    pub value: Option<f64>,
    pub status: TotalStatus,
    /// Alimentos con dato (conocido o traza).
    pub items_with_data: u32,
    pub items: u32,
}

impl StoredTotal {
    pub fn as_total(&self) -> Total {
        Total {
            code: self.code.clone(),
            unit: self.unit.clone(),
            value: self.value,
            status: self.status,
            missing_in: vec![],
            trace_in: vec![],
        }
    }
}

/// Ingrediente guardado de un registro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemFact {
    pub food_id: String,
    pub food_name: String,
    pub role: Option<CulinaryRole>,
    /// Porción comestible (g o ml).
    pub edible: f64,
    pub per_100ml: bool,
    /// `None` = sin clasificar.
    pub whole_grain: Option<bool>,
    pub change: ItemChange,
    /// Posición del ingrediente de referencia (plan o comida guardada).
    pub planned_position: Option<usize>,
    pub planned_food_id: Option<String>,
    pub planned_food_name: Option<String>,
    pub planned_edible: Option<f64>,
}

/// Métricas del plan además de los nutrientes definidos.
pub const CARBOHYDRATE: &str = "carbohydrate";
pub const VEGETABLES: &str = "vegetables";
pub const FRUIT: &str = "fruit";

fn group_grams(r: &MealResult, role: CulinaryRole) -> f64 {
    r.plate
        .groups
        .iter()
        .filter(|g| g.role == role)
        .map(|g| g.grams)
        .sum()
}

/// Totales de un resultado del motor × `factor` (raciones registradas / raciones del resultado):
/// todos los nutrientes, HC según la base de la distribución energética, verdura y fruta (g de
/// peso comestible). La cobertura cuenta los ingredientes con dato.
pub fn stored_totals(r: &MealResult, factor: f64) -> Vec<StoredTotal> {
    let n = r.ingredients.len() as u32;
    let with_data = |code: &str| -> u32 {
        r.ingredients
            .iter()
            .filter(|i| {
                i.amount(code)
                    .is_some_and(|a| matches!(a.status, AmountStatus::Known | AmountStatus::Trace))
            })
            .count() as u32
    };
    let scale = |t: &Total, items_with_data: u32| StoredTotal {
        code: t.code.clone(),
        unit: t.unit.clone(),
        value: t.value.map(|v| v * factor),
        status: t.status,
        items_with_data,
        items: n,
    };
    let mut out: Vec<StoredTotal> = r
        .total
        .iter()
        .map(|t| scale(t, with_data(&t.code)))
        .collect();
    let carbs = &r.energy.carbohydrate.grams;
    let carb_data = r
        .energy
        .carb_basis
        .iter()
        .filter(|b| !matches!(b, crate::domain::engine::energy::CarbBasis::Missing))
        .count() as u32;
    out.push(StoredTotal {
        code: CARBOHYDRATE.into(),
        unit: "g".into(),
        ..scale(carbs, carb_data)
    });
    for (code, role) in [
        (VEGETABLES, CulinaryRole::Vegetable),
        (FRUIT, CulinaryRole::Fruit),
    ] {
        out.push(StoredTotal {
            code: code.into(),
            unit: "g".into(),
            value: Some(group_grams(r, role) * factor),
            status: if n == 0 {
                TotalStatus::Empty
            } else {
                TotalStatus::Complete
            },
            items_with_data: n,
            items: n,
        });
    }
    out
}

/// Ingredientes de un resultado × `factor`, sin diferencias (marcas de integral por posición).
pub fn item_facts(r: &MealResult, factor: f64, whole_grain: &[Option<bool>]) -> Vec<ItemFact> {
    r.ingredients
        .iter()
        .enumerate()
        .map(|(k, i)| ItemFact {
            food_id: i.food.id.clone(),
            food_name: i.food.name.clone(),
            role: i.role,
            edible: i.edible_as_weighed * factor,
            per_100ml: i.food.basis == Basis::Per100ml,
            whole_grain: whole_grain.get(k).copied().flatten(),
            change: ItemChange::None,
            planned_position: None,
            planned_food_id: None,
            planned_food_name: None,
            planned_edible: None,
        })
        .collect()
}

/// Marca cada ingrediente real frente a la referencia y añade filas «quitado» para los
/// ingredientes de referencia que no aparecen. `links[k]` = posición de referencia del ingrediente k.
pub fn diff_items(
    actual: Vec<ItemFact>,
    links: &[Option<usize>],
    planned: &[PlannedItem],
) -> AppResult<Vec<ItemFact>> {
    let mut used = vec![false; planned.len()];
    let mut out = Vec::with_capacity(actual.len() + planned.len());
    for (k, mut a) in actual.into_iter().enumerate() {
        match links.get(k).copied().flatten() {
            None => a.change = ItemChange::Added,
            Some(p) => {
                let Some(pl) = planned.get(p) else {
                    return Err(AppError::validation(
                        format!("items.{k}.plannedPosition"),
                        "El ingrediente de referencia no existe.",
                    ));
                };
                if used[p] {
                    return Err(AppError::validation(
                        format!("items.{k}.plannedPosition"),
                        "Dos ingredientes apuntan al mismo ingrediente de referencia.",
                    ));
                }
                used[p] = true;
                a.change = if pl.food_id != a.food_id {
                    ItemChange::Substituted
                } else if (pl.edible - a.edible).abs() > SAME_AMOUNT_EPS {
                    ItemChange::Quantity
                } else {
                    ItemChange::AsPlanned
                };
                a.planned_position = Some(p);
                a.planned_food_id = Some(pl.food_id.clone());
                a.planned_food_name = Some(pl.food_name.clone());
                a.planned_edible = Some(pl.edible);
            }
        }
        out.push(a);
    }
    for (p, pl) in planned.iter().enumerate() {
        if !used[p] {
            out.push(ItemFact {
                food_id: pl.food_id.clone(),
                food_name: pl.food_name.clone(),
                role: None,
                edible: 0.0,
                per_100ml: false,
                whole_grain: None,
                change: ItemChange::Removed,
                planned_position: Some(p),
                planned_food_id: Some(pl.food_id.clone()),
                planned_food_name: Some(pl.food_name.clone()),
                planned_edible: Some(pl.edible),
            });
        }
    }
    Ok(out)
}

pub fn check_time(field: &str, s: &str) -> AppResult<()> {
    let b = s.as_bytes();
    let ok = b.len() == 5
        && b[2] == b':'
        && s[..2].parse::<u8>().is_ok_and(|h| h < 24)
        && s[3..].parse::<u8>().is_ok_and(|m| m < 60)
        && s.bytes()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit());
    if ok {
        Ok(())
    } else {
        Err(AppError::validation(field, "Hora no válida (HH:MM)."))
    }
}

pub fn clean_text(field: &str, s: Option<String>, max: usize) -> AppResult<Option<String>> {
    let s = s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if s.as_ref().is_some_and(|s| s.chars().count() > max) {
        return Err(AppError::validation(
            field,
            format!("Máximo {max} caracteres."),
        ));
    }
    Ok(s)
}

pub fn check_items(items: &[LogItem]) -> AppResult<()> {
    if items.is_empty() {
        return Err(AppError::validation("items", "Añade al menos un alimento."));
    }
    if items.len() > MAX_ITEMS {
        return Err(AppError::validation(
            "items",
            format!("Máximo {MAX_ITEMS} alimentos por registro."),
        ));
    }
    Ok(())
}

pub fn check_servings(s: f64) -> AppResult<()> {
    if !s.is_finite() || s <= 0.0 || s > 20.0 {
        return Err(AppError::validation(
            "servings",
            "Las raciones deben estar entre 0 y 20.",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::meal::calculate_meal;
    use crate::domain::engine::meal::tests::reference_meal;
    use crate::domain::engine::totals::find;

    fn fact(id: &str, g: f64) -> ItemFact {
        ItemFact {
            food_id: id.into(),
            food_name: id.into(),
            role: None,
            edible: g,
            per_100ml: false,
            whole_grain: None,
            change: ItemChange::None,
            planned_position: None,
            planned_food_id: None,
            planned_food_name: None,
            planned_edible: None,
        }
    }

    fn planned(id: &str, g: f64) -> PlannedItem {
        PlannedItem {
            food_id: id.into(),
            food_name: id.into(),
            edible: g,
        }
    }

    #[test]
    fn diferencias_plan_real() {
        let plan = [
            planned("rice", 200.0),
            planned("chicken", 150.0),
            planned("oil", 10.0),
        ];
        let actual = vec![
            fact("rice", 150.0),
            fact("turkey", 150.0),
            fact("salad", 80.0),
        ];
        let d = diff_items(actual, &[Some(0), Some(1), None], &plan).unwrap();
        assert_eq!(d[0].change, ItemChange::Quantity);
        assert_eq!(d[0].planned_edible, Some(200.0));
        assert_eq!(d[1].change, ItemChange::Substituted);
        assert_eq!(d[1].planned_food_name.as_deref(), Some("chicken"));
        assert_eq!(d[2].change, ItemChange::Added);
        assert_eq!(d[3].change, ItemChange::Removed);
        assert_eq!(d[3].food_id, "oil");
        assert_eq!(d[3].edible, 0.0);
    }

    #[test]
    fn igual_al_plan_y_errores() {
        let plan = [planned("rice", 200.0)];
        let d = diff_items(vec![fact("rice", 200.01)], &[Some(0)], &plan).unwrap();
        assert_eq!(d[0].change, ItemChange::AsPlanned);
        assert!(diff_items(vec![fact("rice", 1.0)], &[Some(3)], &plan).is_err());
        assert!(diff_items(
            vec![fact("rice", 1.0), fact("rice", 2.0)],
            &[Some(0), Some(0)],
            &plan
        )
        .is_err());
    }

    #[test]
    fn totales_escalados_con_cobertura() {
        let (input, foods) = reference_meal(2.0);
        let r = calculate_meal(&input, &foods).unwrap();
        let t = stored_totals(&r, 0.5);
        let kcal = t.iter().find(|t| t.code == "energy_kcal").unwrap();
        let full = find(&r.total, "energy_kcal").unwrap().value.unwrap();
        assert!((kcal.value.unwrap() - full / 2.0).abs() < 1e-9);
        assert_eq!(kcal.items, 4);
        let veg = t.iter().find(|t| t.code == VEGETABLES).unwrap();
        assert!(veg.value.unwrap() > 0.0);
        assert!(t.iter().any(|t| t.code == CARBOHYDRATE));
        // Cobertura: nunca más alimentos con dato que alimentos.
        assert!(t.iter().all(|t| t.items_with_data <= t.items));
    }

    #[test]
    fn hora_y_texto() {
        assert!(check_time("t", "08:30").is_ok());
        assert!(check_time("t", "24:00").is_err());
        assert!(check_time("t", "8:30").is_err());
        assert_eq!(clean_text("n", Some("  ".into()), 10).unwrap(), None);
        assert!(clean_text("n", Some("x".repeat(11)), 10).is_err());
    }
}
