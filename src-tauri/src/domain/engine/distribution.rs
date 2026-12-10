//! Reparto de los objetivos diarios entre comidas. Señala discrepancias; nunca reajusta.
use serde::{Deserialize, Serialize};

use crate::domain::meals::{MealType, NutrientValues, MAX_MEALS, NUTRIENT_FIELDS};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistributionMode {
    /// Objetivo diario / nº de comidas.
    Equal,
    /// % del objetivo diario por comida (`pct`), igual para todos los nutrientes.
    Percentage,
    /// Cantidades fijas por comida (`fixed`).
    Fixed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealSlotInput {
    pub name: String,
    pub meal_type: MealType,
    #[serde(default)]
    pub pct: Option<f64>,
    #[serde(default)]
    pub fixed: NutrientValues,
    /// Valores editados a mano: ganan sobre el modo.
    #[serde(default)]
    pub manual: NutrientValues,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueOrigin {
    Equal,
    Percentage,
    Fixed,
    Manual,
    Unassigned,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealSlotTargets {
    pub position: usize,
    pub name: String,
    pub meal_type: MealType,
    pub targets: NutrientValues,
    /// Origen de cada campo, en el orden de `NUTRIENT_FIELDS`.
    pub origins: Vec<ValueOrigin>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscrepancyKind {
    Over,
    Under,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discrepancy {
    pub field: String,
    pub daily: f64,
    /// Suma asignada; 0 si ninguna comida tiene valor para ese campo.
    pub allocated: f64,
    /// asignado − diario.
    pub difference: f64,
    pub kind: DiscrepancyKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetDistribution {
    pub mode: DistributionMode,
    pub daily: NutrientValues,
    pub meals: Vec<MealSlotTargets>,
    pub allocated: NutrientValues,
    /// asignado − diario, por campo con objetivo diario.
    pub difference: NutrientValues,
    pub discrepancies: Vec<Discrepancy>,
    /// Suma de `pct` en modo porcentaje.
    pub pct_sum: Option<f64>,
}

/// Tolerancia solo para ruido de coma flotante (relativa).
const REL_EPS: f64 = 1e-9;

pub fn distribute_targets(
    daily: &NutrientValues,
    mode: DistributionMode,
    meals: &[MealSlotInput],
) -> AppResult<TargetDistribution> {
    if meals.is_empty() || meals.len() > MAX_MEALS {
        return Err(AppError::validation(
            "meals",
            format!("Indica entre 1 y {MAX_MEALS} comidas."),
        ));
    }
    daily.validate_non_negative("daily.")?;
    for (i, m) in meals.iter().enumerate() {
        if m.name.trim().is_empty() || m.name.trim().chars().count() > 40 {
            return Err(AppError::validation(
                format!("meals.{i}.name"),
                "Pon un nombre (máx. 40 caracteres).",
            ));
        }
        if let Some(p) = m.pct {
            if !p.is_finite() || !(0.0..=100.0).contains(&p) {
                return Err(AppError::validation(
                    format!("meals.{i}.pct"),
                    "El porcentaje debe estar entre 0 y 100.",
                ));
            }
        }
        m.fixed
            .validate_non_negative(&format!("meals.{i}.fixed."))?;
        m.manual
            .validate_non_negative(&format!("meals.{i}.manual."))?;
    }
    let day = daily.to_array();
    let n = meals.len() as f64;
    let mut sums = [None::<f64>; 7];
    let computed: Vec<MealSlotTargets> = meals
        .iter()
        .enumerate()
        .map(|(position, m)| {
            let manual = m.manual.to_array();
            let fixed = m.fixed.to_array();
            let mut t = [None; 7];
            let mut origins = Vec::with_capacity(7);
            for k in 0..7 {
                let (v, o) = if let Some(v) = manual[k] {
                    (Some(v), ValueOrigin::Manual)
                } else {
                    match mode {
                        DistributionMode::Equal => (day[k].map(|d| d / n), ValueOrigin::Equal),
                        DistributionMode::Percentage => (
                            day[k].zip(m.pct).map(|(d, p)| d * p / 100.0),
                            ValueOrigin::Percentage,
                        ),
                        DistributionMode::Fixed => (fixed[k], ValueOrigin::Fixed),
                    }
                };
                let o = if v.is_none() {
                    ValueOrigin::Unassigned
                } else {
                    o
                };
                if let Some(v) = v {
                    sums[k] = Some(sums[k].unwrap_or(0.0) + v);
                }
                t[k] = v;
                origins.push(o);
            }
            MealSlotTargets {
                position,
                name: m.name.trim().to_string(),
                meal_type: m.meal_type,
                targets: NutrientValues::from_array(t),
                origins,
            }
        })
        .collect();

    let mut diff = [None; 7];
    let mut discrepancies = Vec::new();
    for k in 0..7 {
        let Some(d) = day[k] else { continue };
        let a = sums[k].unwrap_or(0.0);
        let delta = a - d;
        diff[k] = Some(delta);
        if delta.abs() > REL_EPS * d.abs().max(1.0) {
            discrepancies.push(Discrepancy {
                field: NUTRIENT_FIELDS[k].into(),
                daily: d,
                allocated: a,
                difference: delta,
                kind: if delta > 0.0 {
                    DiscrepancyKind::Over
                } else {
                    DiscrepancyKind::Under
                },
            });
        }
    }
    Ok(TargetDistribution {
        mode,
        daily: daily.clone(),
        meals: computed,
        allocated: NutrientValues::from_array(sums),
        difference: NutrientValues::from_array(diff),
        discrepancies,
        pct_sum: (mode == DistributionMode::Percentage)
            .then(|| meals.iter().filter_map(|m| m.pct).sum()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9 * a.abs().max(1.0)
    }

    fn day() -> NutrientValues {
        NutrientValues {
            energy_kcal: Some(2000.0),
            protein_g: Some(140.0),
            ..Default::default()
        }
    }

    fn slot(name: &str, t: MealType) -> MealSlotInput {
        MealSlotInput {
            name: name.into(),
            meal_type: t,
            pct: None,
            fixed: NutrientValues::default(),
            manual: NutrientValues::default(),
        }
    }

    fn three() -> Vec<MealSlotInput> {
        vec![
            slot("Desayuno", MealType::Breakfast),
            slot("Comida", MealType::MainMeal),
            slot("Cena", MealType::Dinner),
        ]
    }

    #[test]
    fn igual() {
        let d = distribute_targets(&day(), DistributionMode::Equal, &three()).unwrap();
        assert!(close(d.meals[0].targets.energy_kcal.unwrap(), 2000.0 / 3.0));
        assert!(close(d.allocated.energy_kcal.unwrap(), 2000.0));
        assert!(d.discrepancies.is_empty());
        assert_eq!(d.meals[2].meal_type, MealType::Dinner);
        // fibra sin objetivo diario → sin asignar
        assert_eq!(d.meals[0].targets.fiber_g, None);
        assert_eq!(d.meals[0].origins[4], ValueOrigin::Unassigned);
    }

    #[test]
    fn porcentajes_que_no_suman_100() {
        let mut m = three();
        for (s, p) in m.iter_mut().zip([30.0, 40.0, 20.0]) {
            s.pct = Some(p);
        }
        let d = distribute_targets(&day(), DistributionMode::Percentage, &m).unwrap();
        let e: Vec<f64> = d
            .meals
            .iter()
            .map(|m| m.targets.energy_kcal.unwrap())
            .collect();
        assert!(close(e[0], 600.0) && close(e[1], 800.0) && close(e[2], 400.0));
        assert_eq!(d.pct_sum, Some(90.0));
        let x = &d.discrepancies[0];
        assert_eq!(
            (x.field.as_str(), x.kind),
            ("energyKcal", DiscrepancyKind::Under)
        );
        assert!(close(x.difference, -200.0));
        // los valores no se reescalan
        assert!(close(d.allocated.energy_kcal.unwrap(), 1800.0));
    }

    #[test]
    fn gramos_fijos_de_proteina() {
        let mut m = three();
        for s in &mut m {
            s.fixed.protein_g = Some(40.0);
        }
        let d = distribute_targets(&day(), DistributionMode::Fixed, &m).unwrap();
        let p = d
            .discrepancies
            .iter()
            .find(|x| x.field == "proteinG")
            .unwrap();
        assert!(close(p.allocated, 120.0) && close(p.difference, -20.0));
        // energía sin fijar → sin asignar y defecto de 2000
        let e = d
            .discrepancies
            .iter()
            .find(|x| x.field == "energyKcal")
            .unwrap();
        assert!(close(e.difference, -2000.0));
    }

    #[test]
    fn manual_gana_y_exceso() {
        let mut m = three();
        m[0].manual.energy_kcal = Some(1000.0);
        let d = distribute_targets(&day(), DistributionMode::Equal, &m).unwrap();
        assert_eq!(d.meals[0].origins[0], ValueOrigin::Manual);
        let e = &d.discrepancies[0];
        assert_eq!(e.kind, DiscrepancyKind::Over);
        assert!(close(e.difference, 1000.0 + 2.0 * 2000.0 / 3.0 - 2000.0));
    }

    #[test]
    fn validaciones() {
        assert!(distribute_targets(&day(), DistributionMode::Equal, &[]).is_err());
        let mut m = three();
        m[0].pct = Some(120.0);
        assert!(distribute_targets(&day(), DistributionMode::Percentage, &m).is_err());
    }
}
