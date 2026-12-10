//! Valores de entradas y días del plan a partir de la instantánea de cada versión (resultado del
//! motor de la Fase 3 guardado al crear la versión). Solo se escala y se suma con los tipos del motor:
//! un dato ausente sigue ausente y un total parcial sigue parcial.
use serde::{Deserialize, Serialize};

use super::model::TargetAdjustment;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::meal::MealResult;
use crate::domain::engine::totals::{find, sum_parts, Part, Total, TotalStatus};
use crate::domain::meals::NutrientValues;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanMetric {
    EnergyKcal,
    ProteinG,
    CarbsG,
    FatG,
    FiberG,
    VegetablesG,
    FruitG,
}

impl PlanMetric {
    /// Mismo orden que `NutrientValues::to_array`.
    pub const ALL: [PlanMetric; 7] = [
        PlanMetric::EnergyKcal,
        PlanMetric::ProteinG,
        PlanMetric::CarbsG,
        PlanMetric::FatG,
        PlanMetric::FiberG,
        PlanMetric::VegetablesG,
        PlanMetric::FruitG,
    ];
    pub fn unit(self) -> &'static str {
        if self == PlanMetric::EnergyKcal {
            "kcal"
        } else {
            "g"
        }
    }
    fn code(self) -> &'static str {
        match self {
            PlanMetric::EnergyKcal => "energy_kcal",
            PlanMetric::ProteinG => "protein",
            PlanMetric::CarbsG => "carbohydrate",
            PlanMetric::FatG => "fat_total",
            PlanMetric::FiberG => "fiber",
            PlanMetric::VegetablesG => "vegetables",
            PlanMetric::FruitG => "fruit",
        }
    }
    pub fn of(self, v: &NutrientValues) -> Option<f64> {
        v.to_array()[self as usize]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngredientFact {
    pub food_id: String,
    pub name: String,
    pub role: Option<CulinaryRole>,
    /// Peso comestible tal como se pesó, para la comida entera (g o ml).
    pub grams: f64,
    pub per_100ml: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupGrams {
    pub role: CulinaryRole,
    pub grams: f64,
}

/// Lo necesario de una versión inmutable para planificar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionFacts {
    pub meal_id: i64,
    pub version_id: i64,
    pub version_no: i64,
    pub meal_name: String,
    /// Raciones de la versión.
    pub servings: f64,
    /// Por ración, en el orden de `PlanMetric::ALL`.
    pub per_serving: Vec<Total>,
    /// Composición por rol (g de peso comestible) por ración.
    pub groups_per_serving: Vec<GroupGrams>,
    pub ingredients: Vec<IngredientFact>,
}

fn group_grams(r: &MealResult, role: CulinaryRole) -> f64 {
    r.plate
        .groups
        .iter()
        .filter(|g| g.role == role)
        .map(|g| g.grams)
        .sum()
}

fn known(code: &str, unit: &str, v: f64) -> Total {
    Total {
        code: code.into(),
        unit: unit.into(),
        value: Some(v),
        status: TotalStatus::Complete,
        missing_in: vec![],
        trace_in: vec![],
    }
}

impl VersionFacts {
    pub fn from_result(
        meal_id: i64,
        version_id: i64,
        version_no: i64,
        meal_name: &str,
        r: &MealResult,
    ) -> Self {
        let s = if r.servings > 0.0 { r.servings } else { 1.0 };
        let per_serving = PlanMetric::ALL
            .iter()
            .map(|m| {
                let t = match m {
                    PlanMetric::CarbsG => r.energy.carbohydrate.grams.clone(),
                    PlanMetric::VegetablesG => {
                        known("vegetables", "g", group_grams(r, CulinaryRole::Vegetable))
                    }
                    PlanMetric::FruitG => known("fruit", "g", group_grams(r, CulinaryRole::Fruit)),
                    _ => find(&r.total, m.code()).cloned().unwrap_or(Total {
                        code: m.code().into(),
                        unit: m.unit().into(),
                        value: None,
                        status: TotalStatus::Missing,
                        missing_in: vec![],
                        trace_in: vec![],
                    }),
                };
                Total {
                    code: m.code().into(),
                    unit: m.unit().into(),
                    ..t.scaled(s)
                }
            })
            .collect();
        VersionFacts {
            meal_id,
            version_id,
            version_no,
            meal_name: meal_name.into(),
            servings: s,
            per_serving,
            groups_per_serving: r
                .plate
                .groups
                .iter()
                .map(|g| GroupGrams {
                    role: g.role,
                    grams: g.grams / s,
                })
                .collect(),
            ingredients: r
                .ingredients
                .iter()
                .map(|i| IngredientFact {
                    food_id: i.food.id.clone(),
                    name: i.food.name.clone(),
                    role: i.role,
                    grams: i.edible_as_weighed,
                    per_100ml: i.food.basis == crate::domain::composition::Basis::Per100ml,
                })
                .collect(),
        }
    }

    pub fn metric(&self, m: PlanMetric) -> &Total {
        &self.per_serving[m as usize]
    }

    /// Ingrediente con más gramos de un rol (proteína, verdura o base de HC principal).
    pub fn main_food(&self, role: CulinaryRole) -> Option<&str> {
        self.ingredients
            .iter()
            .filter(|i| i.role == Some(role) && !i.per_100ml)
            .max_by(|a, b| a.grams.total_cmp(&b.grams).then(b.food_id.cmp(&a.food_id)))
            .map(|i| i.food_id.as_str())
    }
}

/// Valores de una entrada: instantánea por ración × raciones de la entrada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryValues {
    pub metrics: Vec<Total>,
    /// g por rol culinario (peso comestible).
    pub composition: Vec<GroupGrams>,
}

pub fn entry_values(f: &VersionFacts, servings: f64) -> EntryValues {
    EntryValues {
        metrics: f
            .per_serving
            .iter()
            .map(|t| t.scaled(1.0 / servings))
            .collect(),
        composition: f
            .groups_per_serving
            .iter()
            .map(|g| GroupGrams {
                role: g.role,
                grams: g.grams * servings,
            })
            .collect(),
    }
}

/// Suma de varias entradas (posiciones = índice de la entrada). Día vacío: `Empty` con valor 0.
pub fn sum_entries<'a>(entries: impl Iterator<Item = &'a EntryValues> + Clone) -> Vec<Total> {
    PlanMetric::ALL
        .iter()
        .map(|m| {
            sum_parts(
                m.code(),
                m.unit(),
                entries
                    .clone()
                    .enumerate()
                    .map(|(i, e)| (i, Part::from(&e.metrics[*m as usize]))),
            )
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocationState {
    /// Por debajo del objetivo más allá de la tolerancia.
    Under,
    Ok,
    Over,
    NoTarget,
    /// Sin dato planificado.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationRow {
    pub metric: PlanMetric,
    pub unit: String,
    pub planned: Total,
    /// Objetivo con el que se compara (diario + regla del usuario, si hay).
    pub target: Option<f64>,
    /// Objetivo diario sin ajuste.
    pub base_target: Option<f64>,
    /// planificado − objetivo.
    pub delta: Option<f64>,
    /// planificado / objetivo × 100.
    pub pct: Option<f64>,
    pub state: AllocationState,
    /// El planificado no tiene todos los datos: la comparación es provisional.
    pub partial: bool,
    /// Solo fruta y si el usuario definió g por ración.
    pub servings: Option<f64>,
}

pub fn compare(
    planned: &[Total],
    base: &NutrientValues,
    target: &NutrientValues,
    tolerance_pct: f64,
    fruit_serving_g: Option<f64>,
) -> Vec<AllocationRow> {
    PlanMetric::ALL
        .iter()
        .map(|&m| {
            let p = &planned[m as usize];
            let t = m.of(target);
            let delta = match (p.value, t) {
                (Some(v), Some(t)) => Some(v - t),
                _ => None,
            };
            let pct = match (p.value, t) {
                (Some(v), Some(t)) if t > 0.0 => Some(v / t * 100.0),
                _ => None,
            };
            let state = match (p.value, t) {
                (_, None) => AllocationState::NoTarget,
                (None, _) => AllocationState::Unknown,
                (Some(v), Some(t)) => {
                    let tol = t * tolerance_pct / 100.0;
                    if v < t - tol {
                        AllocationState::Under
                    } else if v > t + tol {
                        AllocationState::Over
                    } else {
                        AllocationState::Ok
                    }
                }
            };
            AllocationRow {
                metric: m,
                unit: m.unit().into(),
                planned: p.clone(),
                target: t,
                base_target: m.of(base),
                delta,
                pct,
                state,
                partial: !matches!(p.status, TotalStatus::Complete | TotalStatus::Empty),
                servings: match (m, fruit_serving_g, p.value) {
                    (PlanMetric::FruitG, Some(g), Some(v)) if g > 0.0 => Some(v / g),
                    _ => None,
                },
            }
        })
        .collect()
}

/// Suma de objetivos por franja (Fase 1) frente al objetivo diario: sin asignar (> 0) o
/// sobreasignado (< 0). No modifica nada.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotTargetRow {
    pub metric: PlanMetric,
    pub daily: Option<f64>,
    pub slots_sum: Option<f64>,
    /// diario − suma de franjas.
    pub unallocated: Option<f64>,
    pub state: AllocationState,
}

pub fn slot_target_rows(
    daily: &NutrientValues,
    slots: &[NutrientValues],
    tolerance_pct: f64,
) -> Vec<SlotTargetRow> {
    PlanMetric::ALL
        .iter()
        .map(|&m| {
            let d = m.of(daily);
            let vals: Vec<f64> = slots.iter().filter_map(|s| m.of(s)).collect();
            let sum = (!vals.is_empty()).then(|| vals.iter().sum::<f64>());
            let unallocated = match (d, sum) {
                (Some(d), Some(s)) => Some(d - s),
                (Some(d), None) => Some(d),
                _ => None,
            };
            let state = match (d, unallocated) {
                (None, _) | (_, None) => AllocationState::NoTarget,
                (Some(d), Some(u)) => {
                    let tol = d * tolerance_pct / 100.0;
                    if u > tol {
                        AllocationState::Under
                    } else if u < -tol {
                        AllocationState::Over
                    } else {
                        AllocationState::Ok
                    }
                }
            };
            SlotTargetRow {
                metric: m,
                daily: d,
                slots_sum: sum,
                unallocated,
                state,
            }
        })
        .collect()
}

/// Para mostrar el origen del objetivo de un día.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTargets {
    pub base: NutrientValues,
    pub target: NutrientValues,
    pub adjustment: Option<TargetAdjustment>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::planner::fixtures::facts;

    #[test]
    fn escala_por_raciones() {
        let f = facts(1, "Arroz con pollo", 550.0, 40.0, None);
        let e = entry_values(&f, 2.0);
        assert_eq!(
            e.metrics[PlanMetric::EnergyKcal as usize].value,
            Some(1100.0)
        );
        assert_eq!(e.metrics[PlanMetric::ProteinG as usize].value, Some(80.0));
        // La fibra no tiene dato: sigue ausente, no 0.
        assert_eq!(e.metrics[PlanMetric::FiberG as usize].value, None);
    }

    #[test]
    fn suma_parcial_no_es_cero() {
        let a = entry_values(&facts(1, "A", 500.0, 30.0, Some(5.0)), 1.0);
        let b = entry_values(&facts(2, "B", 600.0, 40.0, None), 1.0);
        let t = sum_entries([&a, &b].into_iter());
        assert_eq!(t[PlanMetric::EnergyKcal as usize].value, Some(1100.0));
        let fiber = &t[PlanMetric::FiberG as usize];
        assert_eq!(fiber.value, Some(5.0));
        assert_eq!(fiber.status, TotalStatus::Partial);
        let empty = sum_entries(std::iter::empty::<&EntryValues>());
        assert_eq!(empty[0].status, TotalStatus::Empty);
    }

    #[test]
    fn falta_de_proteina() {
        let a = entry_values(&facts(1, "A", 2000.0, 110.0, Some(30.0)), 1.0);
        let planned = sum_entries([&a].into_iter());
        let target = NutrientValues {
            protein_g: Some(140.0),
            energy_kcal: Some(2000.0),
            ..Default::default()
        };
        let rows = compare(&planned, &target, &target, 10.0, None);
        let p = &rows[PlanMetric::ProteinG as usize];
        assert_eq!(p.state, AllocationState::Under);
        assert_eq!(p.delta, Some(-30.0));
        assert!((p.pct.unwrap() - 78.571).abs() < 0.01);
        assert_eq!(rows[0].state, AllocationState::Ok);
        assert_eq!(
            rows[PlanMetric::FatG as usize].state,
            AllocationState::NoTarget
        );
    }

    #[test]
    fn fruta_en_raciones() {
        let mut f = facts(1, "Fruta", 120.0, 1.0, Some(3.0));
        f.per_serving[PlanMetric::FruitG as usize].value = Some(240.0);
        let planned = sum_entries([&entry_values(&f, 1.0)].into_iter());
        let rows = compare(
            &planned,
            &NutrientValues::default(),
            &NutrientValues::default(),
            10.0,
            Some(120.0),
        );
        assert_eq!(rows[PlanMetric::FruitG as usize].servings, Some(2.0));
    }

    #[test]
    fn sobreasignacion_de_franjas() {
        let daily = NutrientValues {
            energy_kcal: Some(2000.0),
            ..Default::default()
        };
        let slots = vec![
            NutrientValues {
                energy_kcal: Some(1200.0),
                ..Default::default()
            },
            NutrientValues {
                energy_kcal: Some(1000.0),
                ..Default::default()
            },
        ];
        let rows = slot_target_rows(&daily, &slots, 5.0);
        assert_eq!(rows[0].unallocated, Some(-200.0));
        assert_eq!(rows[0].state, AllocationState::Over);
    }
}
