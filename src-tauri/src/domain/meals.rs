//! Horario de comidas y reparto de los objetivos diarios entre comidas.
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MealType {
    Breakfast,
    MainMeal,
    Dinner,
    Snack,
    PreWorkout,
    PostWorkout,
    Other,
}

pub const MIN_MEALS: usize = 2;
pub const MAX_MEALS: usize = 6;

/// Valores de objetivo de un día o de una comida. `None` = sin fijar / sin asignar.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientValues {
    pub energy_kcal: Option<f64>,
    pub protein_g: Option<f64>,
    pub carbs_g: Option<f64>,
    pub fat_g: Option<f64>,
    pub fiber_g: Option<f64>,
    pub vegetables_g: Option<f64>,
    pub fruit_g: Option<f64>,
}

pub const NUTRIENT_FIELDS: [&str; 7] = [
    "energyKcal",
    "proteinG",
    "carbsG",
    "fatG",
    "fiberG",
    "vegetablesG",
    "fruitG",
];

impl NutrientValues {
    pub fn to_array(&self) -> [Option<f64>; 7] {
        [
            self.energy_kcal,
            self.protein_g,
            self.carbs_g,
            self.fat_g,
            self.fiber_g,
            self.vegetables_g,
            self.fruit_g,
        ]
    }
    pub fn from_array(a: [Option<f64>; 7]) -> Self {
        NutrientValues {
            energy_kcal: a[0],
            protein_g: a[1],
            carbs_g: a[2],
            fat_g: a[3],
            fiber_g: a[4],
            vegetables_g: a[5],
            fruit_g: a[6],
        }
    }
    pub fn validate_non_negative(&self, prefix: &str) -> AppResult<()> {
        for (v, f) in self.to_array().iter().zip(NUTRIENT_FIELDS) {
            if let Some(x) = v {
                if !x.is_finite() || *x < 0.0 {
                    return Err(AppError::validation(
                        format!("{prefix}{f}"),
                        "Debe ser un número mayor o igual que 0.",
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealInput {
    pub name: String,
    pub time_hhmm: String,
    pub meal_type: MealType,
    /// % de los objetivos diarios asignado a esta comida (0–100). `None` = sin asignar.
    pub energy_share_pct: Option<f64>,
    /// Valores fijados a mano; tienen prioridad sobre el reparto por %.
    #[serde(default)]
    pub manual: NutrientValues,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealComputed {
    pub position: usize,
    #[serde(flatten)]
    pub input: MealInput,
    pub targets: NutrientValues,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MealPlan {
    pub meals: Vec<MealComputed>,
    pub allocated_share_pct: f64,
    /// Objetivo diario − suma asignada, por nutriente. `None` si el día no tiene ese objetivo.
    pub unallocated: NutrientValues,
}

pub fn valid_hhmm(t: &str) -> bool {
    let b = t.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    let num = |x: &[u8]| -> Option<u32> {
        x.iter().try_fold(0u32, |acc, c| {
            c.is_ascii_digit().then(|| acc * 10 + (c - b'0') as u32)
        })
    };
    matches!((num(&b[0..2]), num(&b[3..5])), (Some(h), Some(m)) if h < 24 && m < 60)
}

const EPS: f64 = 1e-6;

pub fn allocate(meals: Vec<MealInput>, daily: Option<&NutrientValues>) -> AppResult<MealPlan> {
    if meals.len() < MIN_MEALS || meals.len() > MAX_MEALS {
        return Err(AppError::validation(
            "meals",
            format!("Elige entre {MIN_MEALS} y {MAX_MEALS} comidas al día."),
        ));
    }
    let mut share_sum = 0.0;
    for (i, m) in meals.iter().enumerate() {
        let name = m.name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(AppError::validation(
                format!("meals.{i}.name"),
                "Pon un nombre (máx. 40 caracteres).",
            ));
        }
        if !valid_hhmm(&m.time_hhmm) {
            return Err(AppError::validation(
                format!("meals.{i}.timeHhmm"),
                "Hora no válida (HH:MM).",
            ));
        }
        if let Some(s) = m.energy_share_pct {
            if !s.is_finite() || !(0.0..=100.0).contains(&s) {
                return Err(AppError::validation(
                    format!("meals.{i}.energySharePct"),
                    "El porcentaje debe estar entre 0 y 100.",
                ));
            }
            share_sum += s;
        }
        m.manual
            .validate_non_negative(&format!("meals.{i}.manual."))?;
    }
    if share_sum > 100.0 + EPS {
        return Err(AppError::validation(
            "meals",
            format!(
                "El reparto suma {:.0} %: se excede en {:.0} %.",
                share_sum,
                share_sum - 100.0
            ),
        ));
    }

    let day = daily.map(|d| d.to_array()).unwrap_or([None; 7]);
    let mut totals = [0.0f64; 7];
    let computed: Vec<MealComputed> = meals
        .into_iter()
        .enumerate()
        .map(|(position, mut input)| {
            input.name = input.name.trim().to_string();
            let manual = input.manual.to_array();
            let mut t = [None; 7];
            for k in 0..7 {
                t[k] = manual[k].or_else(|| match (input.energy_share_pct, day[k]) {
                    (Some(s), Some(d)) => Some(d * s / 100.0),
                    _ => None,
                });
                totals[k] += t[k].unwrap_or(0.0);
            }
            MealComputed {
                position,
                input,
                targets: NutrientValues::from_array(t),
            }
        })
        .collect();

    let mut un = [None; 7];
    for k in 0..7 {
        if let Some(d) = day[k] {
            let rest = d - totals[k];
            if rest < -EPS {
                return Err(AppError::validation(
                    format!("meals.total.{}", NUTRIENT_FIELDS[k]),
                    format!(
                        "Lo asignado a las comidas supera el objetivo diario en {:.0}.",
                        -rest
                    ),
                ));
            }
            un[k] = Some(rest.max(0.0));
        }
    }
    Ok(MealPlan {
        meals: computed,
        allocated_share_pct: share_sum,
        unallocated: NutrientValues::from_array(un),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meal(name: &str, t: &str, share: Option<f64>) -> MealInput {
        MealInput {
            name: name.into(),
            time_hhmm: t.into(),
            meal_type: MealType::Other,
            energy_share_pct: share,
            manual: NutrientValues::default(),
        }
    }
    fn day() -> NutrientValues {
        NutrientValues {
            energy_kcal: Some(2000.0),
            protein_g: Some(150.0),
            ..Default::default()
        }
    }

    #[test]
    fn limites_2_a_6() {
        assert!(allocate(vec![meal("A", "13:00", None)], None).is_err());
        let seven = (0..7)
            .map(|i| meal(&format!("M{i}"), "10:00", None))
            .collect();
        assert!(allocate(seven, None).is_err());
        let six = (0..6)
            .map(|i| meal(&format!("M{i}"), "10:00", None))
            .collect();
        assert!(allocate(six, None).is_ok());
    }

    #[test]
    fn reparto_parcial_deja_sin_asignar() {
        let p = allocate(
            vec![
                meal("Comida", "13:00", Some(40.0)),
                meal("Cena", "19:00", Some(30.0)),
            ],
            Some(&day()),
        )
        .unwrap();
        assert_eq!(p.meals[0].targets.energy_kcal, Some(800.0));
        assert_eq!(p.meals[1].targets.energy_kcal, Some(600.0));
        assert_eq!(p.unallocated.energy_kcal, Some(600.0));
        assert_eq!(p.meals[0].targets.protein_g, Some(60.0));
        assert_eq!(p.unallocated.fat_g, None); // el día no tiene objetivo de grasa
    }

    #[test]
    fn exceso_de_porcentaje() {
        let e = allocate(
            vec![
                meal("A", "13:00", Some(60.0)),
                meal("B", "19:00", Some(50.0)),
            ],
            Some(&day()),
        )
        .unwrap_err();
        assert!(e.to_string().contains("se excede en 10"));
    }

    #[test]
    fn manual_tiene_prioridad_y_no_excede() {
        let mut a = meal("A", "13:00", Some(50.0));
        a.manual.protein_g = Some(100.0);
        let p = allocate(
            vec![a.clone(), meal("B", "19:00", Some(20.0))],
            Some(&day()),
        )
        .unwrap();
        assert_eq!(p.meals[0].targets.protein_g, Some(100.0));
        assert_eq!(p.unallocated.protein_g, Some(150.0 - 100.0 - 30.0));
        a.manual.protein_g = Some(140.0);
        assert!(allocate(vec![a, meal("B", "19:00", Some(20.0))], Some(&day())).is_err());
    }

    #[test]
    fn horas() {
        assert!(valid_hhmm("13:00") && valid_hhmm("00:00") && valid_hhmm("23:59"));
        assert!(
            !valid_hhmm("24:00")
                && !valid_hhmm("7:00")
                && !valid_hhmm("12:60")
                && !valid_hhmm("ab:cd")
        );
        assert!(allocate(
            vec![meal("A", "25:00", None), meal("B", "19:00", None)],
            None
        )
        .is_err());
    }
}
