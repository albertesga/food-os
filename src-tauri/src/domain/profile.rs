//! Perfil personal y objetivos. Rangos de validación: *criterio FOOD OS*
//! (fitness-science/references/formulas.md → "Rangos de validez").
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sex {
    Female,
    Male,
}

/// Categorías de estilo de vida FAO/WHO/UNU [FAO2004].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityLevel {
    SedentaryLight,
    ActiveModerate,
    Vigorous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DailyActivity {
    MostlySitting,
    Mixed,
    MostlyStanding,
    PhysicalWork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeightGoal {
    Lose,
    Maintain,
    Gain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MassUnit {
    Kg,
    Lb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LengthUnit {
    Cm,
    In,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub nickname: String,
    pub age_years: u32,
    pub sex: Option<Sex>,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub target_weight_kg: Option<f64>,
    pub waist_cm: Option<f64>,
    pub activity_level: ActivityLevel,
    pub occupation: Option<String>,
    pub daily_activity: DailyActivity,
    pub training_days_per_week: u32,
    pub strength_training: bool,
    pub weight_goal: WeightGoal,
    pub mass_unit: MassUnit,
    pub length_unit: LengthUnit,
}

fn in_range(field: &str, v: f64, lo: f64, hi: f64, unit: &str) -> AppResult<()> {
    if !v.is_finite() || v < lo || v > hi {
        return Err(AppError::validation(
            field,
            format!("Debe estar entre {lo} y {hi} {unit}."),
        ));
    }
    Ok(())
}

impl Profile {
    /// Valida y normaliza (recorta textos). Devuelve el perfil listo para guardar.
    pub fn validated(mut self) -> AppResult<Self> {
        self.nickname = self.nickname.trim().to_string();
        if self.nickname.is_empty() || self.nickname.chars().count() > 40 {
            return Err(AppError::validation(
                "nickname",
                "Escribe un nombre o apodo (máx. 40 caracteres).",
            ));
        }
        if self.age_years < 18 {
            return Err(AppError::validation(
                "ageYears",
                "FOOD OS está pensado para adultos. Si eres menor de edad, consulta a un profesional sanitario.",
            ));
        }
        in_range("ageYears", self.age_years as f64, 18.0, 100.0, "años")?;
        in_range("heightCm", self.height_cm, 120.0, 230.0, "cm")?;
        in_range("weightKg", self.weight_kg, 30.0, 300.0, "kg")?;
        if let Some(t) = self.target_weight_kg {
            in_range("targetWeightKg", t, 30.0, 300.0, "kg")?;
        }
        if let Some(w) = self.waist_cm {
            in_range("waistCm", w, 40.0, 200.0, "cm")?;
        }
        if self.training_days_per_week > 7 {
            return Err(AppError::validation(
                "trainingDaysPerWeek",
                "Debe estar entre 0 y 7 días.",
            ));
        }
        self.occupation = self
            .occupation
            .map(|o| o.trim().chars().take(80).collect::<String>())
            .filter(|o| !o.is_empty());
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    FatLoss,
    WeightMaintenance,
    MuscleGain,
    AthleticPerformance,
    GeneralHealth,
    NutritionalQuality,
    DietaryConsistency,
    MealOrganization,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    pub primary: Goal,
    pub secondary: Vec<Goal>,
}

impl Goals {
    /// Quita duplicados y el principal de la lista de secundarios.
    pub fn normalized(mut self) -> Self {
        let mut seen = Vec::new();
        self.secondary.retain(|g| {
            if *g == self.primary || seen.contains(g) {
                false
            } else {
                seen.push(*g);
                true
            }
        });
        self
    }
}

#[cfg(test)]
pub(crate) fn sample_profile() -> Profile {
    Profile {
        nickname: "Tito".into(),
        age_years: 35,
        sex: None,
        height_cm: 178.0,
        weight_kg: 82.0,
        target_weight_kg: None,
        waist_cm: None,
        activity_level: ActivityLevel::ActiveModerate,
        occupation: None,
        daily_activity: DailyActivity::Mixed,
        training_days_per_week: 3,
        strength_training: true,
        weight_goal: WeightGoal::Maintain,
        mass_unit: MassUnit::Kg,
        length_unit: LengthUnit::Cm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfil_minimo_valido() {
        let p = sample_profile().validated().unwrap();
        assert_eq!(p.nickname, "Tito");
        assert!(p.sex.is_none() && p.waist_cm.is_none());
    }

    #[test]
    fn menor_de_edad_rechazado_con_aviso() {
        let mut p = sample_profile();
        p.age_years = 16;
        match p.validated() {
            Err(AppError::Validation { field, message }) => {
                assert_eq!(field, "ageYears");
                assert!(message.contains("profesional sanitario"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn rangos_fuera() {
        for (f, set) in [
            (
                "heightCm",
                Box::new(|p: &mut Profile| p.height_cm = 119.0) as Box<dyn Fn(&mut Profile)>,
            ),
            ("weightKg", Box::new(|p: &mut Profile| p.weight_kg = 301.0)),
            (
                "targetWeightKg",
                Box::new(|p: &mut Profile| p.target_weight_kg = Some(20.0)),
            ),
            (
                "waistCm",
                Box::new(|p: &mut Profile| p.waist_cm = Some(39.0)),
            ),
            (
                "trainingDaysPerWeek",
                Box::new(|p: &mut Profile| p.training_days_per_week = 8),
            ),
            ("ageYears", Box::new(|p: &mut Profile| p.age_years = 101)),
            (
                "weightKg",
                Box::new(|p: &mut Profile| p.weight_kg = f64::NAN),
            ),
        ] {
            let mut p = sample_profile();
            set(&mut p);
            match p.validated() {
                Err(AppError::Validation { field, .. }) => assert_eq!(field, f),
                other => panic!("{f}: {other:?}"),
            }
        }
    }

    #[test]
    fn principal_no_puede_ser_secundario() {
        let g = Goals {
            primary: Goal::GeneralHealth,
            secondary: vec![Goal::GeneralHealth, Goal::MuscleGain, Goal::MuscleGain],
        }
        .normalized();
        assert_eq!(g.secondary, vec![Goal::MuscleGain]);
    }
}
