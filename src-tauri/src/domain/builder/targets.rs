//! Objetivos de una comida y desviaciones (g, kcal, %). Comparación pura sobre el resultado del motor.
//! Factores kcal/g de la convención del motor: [EU1169-XIV] (`engine::energy`).
use serde::{Deserialize, Serialize};

use crate::domain::engine::energy::MacroEnergy;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::meal::MealResult;
use crate::domain::engine::totals::{find, Total, TotalStatus};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetMetric {
    EnergyKcal,
    ProteinG,
    CarbohydrateG,
    FatG,
    FiberG,
    VegetablesG,
    FruitG,
}

impl TargetMetric {
    pub fn parse(s: &str) -> Option<Self> {
        crate::domain::composition::enum_parse(s)
    }
    pub fn unit(self) -> &'static str {
        match self {
            TargetMetric::EnergyKcal => "kcal",
            _ => "g",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPriority {
    Mandatory,
    #[default]
    Preference,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealTarget {
    pub metric: TargetMetric,
    /// Por ración, en la unidad de la métrica.
    pub value: f64,
    #[serde(default)]
    pub priority: TargetPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviationStatus {
    Below,
    Within,
    Above,
    NoData,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDeviation {
    pub metric: TargetMetric,
    pub priority: TargetPriority,
    pub unit: String,
    pub target: f64,
    /// Valor real por ración. `None` = sin dato (nunca 0).
    pub actual: Option<f64>,
    /// Algún ingrediente no tiene dato: el valor es una suma parcial.
    pub partial: bool,
    /// real − objetivo, en la unidad de la métrica.
    pub diff: Option<f64>,
    /// Desviación expresada en kcal (proteína, HC y grasa con factores de la convención; energía =
    /// diff; fibra, verdura y fruta sin kcal).
    pub diff_kcal: Option<f64>,
    pub diff_pct: Option<f64>,
    pub status: DeviationStatus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetEvaluation {
    pub margin_pct: f64,
    pub deviations: Vec<TargetDeviation>,
    pub mandatory_total: usize,
    pub mandatory_within: usize,
    pub notes: Vec<String>,
}

pub const MAX_TARGET: f64 = 100_000.0;

pub fn validate_targets(targets: &[MealTarget], margin_pct: f64) -> AppResult<()> {
    if !margin_pct.is_finite() || !(0.0..=super::model::MAX_MARGIN_PCT).contains(&margin_pct) {
        return Err(AppError::validation(
            "marginPct",
            "El margen debe estar entre 0 y 50 %.",
        ));
    }
    for (k, t) in targets.iter().enumerate() {
        if !t.value.is_finite() || t.value <= 0.0 || t.value > MAX_TARGET {
            return Err(AppError::validation(
                format!("targets.{k}.value"),
                "El objetivo debe ser mayor que 0.",
            ));
        }
        if targets[..k].iter().any(|o| o.metric == t.metric) {
            return Err(AppError::validation(
                format!("targets.{k}.metric"),
                "Objetivo repetido.",
            ));
        }
    }
    Ok(())
}

/// (valor por ración, parcial).
fn from_total(t: &Total, servings: f64) -> (Option<f64>, bool) {
    match t.status {
        TotalStatus::Missing => (None, false),
        TotalStatus::Empty => (Some(0.0), false),
        TotalStatus::Partial => (t.value.map(|v| v / servings), true),
        _ => (t.value.map(|v| v / servings), false),
    }
}

fn from_macro(m: &MacroEnergy, servings: f64) -> (Option<f64>, bool) {
    from_total(&m.grams, servings)
}

fn group_grams(r: &MealResult, role: CulinaryRole) -> f64 {
    r.plate
        .groups
        .iter()
        .filter(|g| g.role == role)
        .map(|g| g.grams)
        .sum()
}

/// Valor real por ración de una métrica.
pub fn actual(r: &MealResult, metric: TargetMetric) -> (Option<f64>, bool) {
    let s = r.servings;
    match metric {
        TargetMetric::EnergyKcal => find(&r.total, "energy_kcal")
            .map(|t| from_total(t, s))
            .unwrap_or((None, false)),
        TargetMetric::FiberG => find(&r.total, "fiber")
            .map(|t| from_total(t, s))
            .unwrap_or((None, false)),
        TargetMetric::ProteinG => from_macro(&r.energy.protein, s),
        // Misma base de HC que la distribución energética (disponibles > etiqueta > totales).
        TargetMetric::CarbohydrateG => from_macro(&r.energy.carbohydrate, s),
        TargetMetric::FatG => from_macro(&r.energy.fat, s),
        TargetMetric::VegetablesG => (Some(group_grams(r, CulinaryRole::Vegetable) / s), false),
        TargetMetric::FruitG => (Some(group_grams(r, CulinaryRole::Fruit) / s), false),
    }
}

pub fn evaluate_targets(
    r: &MealResult,
    targets: &[MealTarget],
    margin_pct: f64,
) -> AppResult<TargetEvaluation> {
    validate_targets(targets, margin_pct)?;
    let f = r.energy.factors;
    let mut deviations: Vec<TargetDeviation> = targets
        .iter()
        .map(|t| {
            let (actual, partial) = actual(r, t.metric);
            let diff = actual.map(|a| a - t.value);
            let kcal_factor = match t.metric {
                TargetMetric::EnergyKcal => Some(1.0),
                TargetMetric::ProteinG => Some(f.protein),
                TargetMetric::CarbohydrateG => Some(f.carbohydrate),
                TargetMetric::FatG => Some(f.fat),
                // Sin kcal para fibra: con HC totales (que la incluyen) se contaría dos veces.
                TargetMetric::FiberG | TargetMetric::VegetablesG | TargetMetric::FruitG => None,
            };
            let diff_pct = diff.map(|d| d / t.value * 100.0);
            let status = match diff_pct {
                None => DeviationStatus::NoData,
                Some(p) if p.abs() <= margin_pct + 1e-9 => DeviationStatus::Within,
                Some(p) if p < 0.0 => DeviationStatus::Below,
                Some(_) => DeviationStatus::Above,
            };
            TargetDeviation {
                metric: t.metric,
                priority: t.priority,
                unit: t.metric.unit().into(),
                target: t.value,
                actual,
                partial,
                diff,
                diff_kcal: diff.zip(kcal_factor).map(|(d, k)| d * k),
                diff_pct,
                status,
            }
        })
        .collect();
    deviations.sort_by_key(|d| d.metric);
    let mandatory: Vec<_> = deviations
        .iter()
        .filter(|d| d.priority == TargetPriority::Mandatory)
        .collect();
    let mut notes = vec![format!(
        "Objetivos por ración. «Dentro del margen» = desviación de ±{margin_pct} % o menos; el margen es un criterio de FOOD OS, no una recomendación."
    )];
    if !r.plate.excluded_volume_ingredients.is_empty()
        && targets
            .iter()
            .any(|t| matches!(t.metric, TargetMetric::VegetablesG | TargetMetric::FruitG))
    {
        notes.push(
            "Los ingredientes medidos en ml no cuentan en los gramos de verdura o fruta.".into(),
        );
    }
    Ok(TargetEvaluation {
        margin_pct,
        mandatory_total: mandatory.len(),
        mandatory_within: mandatory
            .iter()
            .filter(|d| d.status == DeviationStatus::Within)
            .count(),
        deviations,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::engine::fixtures::close;
    use crate::domain::engine::meal::calculate_meal;
    use crate::domain::engine::meal::tests::reference_meal;

    fn t(metric: TargetMetric, value: f64, priority: TargetPriority) -> MealTarget {
        MealTarget {
            metric,
            value,
            priority,
        }
    }

    #[test]
    fn desviaciones_de_la_comida_de_referencia() {
        let (input, foods) = reference_meal(1.0);
        let r = calculate_meal(&input, &foods).unwrap();
        let protein = r.energy.protein.grams.value.unwrap();
        let e = evaluate_targets(
            &r,
            &[
                t(
                    TargetMetric::ProteinG,
                    protein + 10.0,
                    TargetPriority::Mandatory,
                ),
                t(TargetMetric::VegetablesG, 200.0, TargetPriority::Mandatory),
                t(TargetMetric::FruitG, 80.0, TargetPriority::Preference),
            ],
            5.0,
        )
        .unwrap();
        let p = &e.deviations[0];
        assert_eq!(p.metric, TargetMetric::ProteinG);
        assert!(close(p.diff.unwrap(), -10.0));
        assert!(close(p.diff_kcal.unwrap(), -40.0));
        assert!(close(p.diff_pct.unwrap(), -10.0 / (protein + 10.0) * 100.0));
        assert_eq!(p.status, DeviationStatus::Below);
        let veg = &e.deviations[1];
        assert!(close(veg.actual.unwrap(), 200.0));
        assert_eq!(veg.status, DeviationStatus::Within);
        assert_eq!(veg.diff_kcal, None);
        let fruit = &e.deviations[2];
        assert_eq!(
            (fruit.actual, fruit.status),
            (Some(0.0), DeviationStatus::Below)
        );
        assert_eq!((e.mandatory_total, e.mandatory_within), (2, 1));
    }

    #[test]
    fn por_racion_y_margen() {
        let (input, foods) = reference_meal(2.0);
        let r = calculate_meal(&input, &foods).unwrap();
        let kcal_total = find(&r.total, "energy_kcal").unwrap().value.unwrap();
        // Objetivo = mitad de la energía +4 %: dentro de ±5 %.
        let target = kcal_total / 2.0 / 1.04;
        let e = evaluate_targets(
            &r,
            &[t(
                TargetMetric::EnergyKcal,
                target,
                TargetPriority::Preference,
            )],
            5.0,
        )
        .unwrap();
        let d = &e.deviations[0];
        assert!(close(d.actual.unwrap(), kcal_total / 2.0));
        assert!(close(d.diff_pct.unwrap(), 4.0));
        assert_eq!(d.status, DeviationStatus::Within);
        assert_eq!(d.diff_kcal, d.diff);
        let e = evaluate_targets(
            &r,
            &[t(
                TargetMetric::EnergyKcal,
                target,
                TargetPriority::Preference,
            )],
            3.0,
        )
        .unwrap();
        assert_eq!(e.deviations[0].status, DeviationStatus::Above);
    }

    #[test]
    fn sin_dato_no_es_cero() {
        let (mut input, mut foods) = reference_meal(1.0);
        input.ingredients.retain(|i| i.food_id.ends_with("171413")); // solo aceite
        let oil = foods.get_mut("usda-fdc-sr-legacy:171413").unwrap();
        oil.nutrients.retain(|n| n.code != "fiber");
        let r = calculate_meal(&input, &foods).unwrap();
        assert_eq!(
            find(&r.total, "fiber").unwrap().status,
            TotalStatus::Missing
        );
        let e = evaluate_targets(
            &r,
            &[t(TargetMetric::FiberG, 5.0, TargetPriority::Mandatory)],
            5.0,
        )
        .unwrap();
        let d = &e.deviations[0];
        assert_eq!(
            (d.actual, d.diff, d.status),
            (None, None, DeviationStatus::NoData)
        );
        assert_eq!(e.mandatory_within, 0);
    }

    #[test]
    fn validacion() {
        assert!(validate_targets(
            &[t(TargetMetric::FatG, 0.0, TargetPriority::Mandatory)],
            5.0
        )
        .is_err());
        assert!(validate_targets(&[], 60.0).is_err());
        assert!(validate_targets(
            &[
                t(TargetMetric::FatG, 10.0, TargetPriority::Mandatory),
                t(TargetMetric::FatG, 12.0, TargetPriority::Preference)
            ],
            5.0
        )
        .is_err());
    }
}
