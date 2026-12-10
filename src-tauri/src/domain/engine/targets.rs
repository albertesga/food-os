//! Generación de objetivos trazable: ecuación, entradas, supuestos, incertidumbre y sobrescritura.
//! Reutiliza la estimación de la Fase 1 ([MSJ1990], [FAO2004]) y sus límites de ajuste.
use serde::{Deserialize, Serialize};

use crate::domain::meals::NutrientValues;
use crate::domain::nutrition::{
    estimate_energy, propose_macros, EnergyEstimate, MacroProposal, TargetMethod, ENERGY_MAX_KCAL,
    ENERGY_MIN_KCAL,
};
use crate::domain::profile::{Goals, Profile};
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInputs {
    pub sex: Option<crate::domain::profile::Sex>,
    pub age_years: u32,
    pub weight_kg: f64,
    pub height_cm: f64,
    pub activity_level: crate::domain::profile::ActivityLevel,
    pub pal: f64,
    pub weight_goal: crate::domain::profile::WeightGoal,
    pub adjustment_pct: f64,
    pub strength_training: bool,
    pub training_days_per_week: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetRecord {
    pub method: TargetMethod,
    pub equation: String,
    pub sources: Vec<String>,
    pub inputs: TargetInputs,
    pub assumptions: Vec<String>,
    pub uncertainty: String,
    pub estimate: EnergyEstimate,
    /// Propuesta de macros sobre la energía final; `None` si la energía es un rango sin elegir.
    pub proposal: Option<MacroProposal>,
    /// Objetivos resultantes (estimación o valores manuales).
    pub targets: NutrientValues,
    /// Campos (`NUTRIENT_FIELDS`) fijados a mano.
    pub overridden: Vec<String>,
    pub notes: Vec<String>,
}

pub fn generate_targets(
    profile: &Profile,
    goals: Option<&Goals>,
    adjustment_pct: Option<f64>,
    manual: &NutrientValues,
) -> AppResult<TargetRecord> {
    manual.validate_non_negative("manual.")?;
    if let Some(e) = manual.energy_kcal {
        if !(ENERGY_MIN_KCAL..=ENERGY_MAX_KCAL).contains(&e) {
            return Err(AppError::validation(
                "manual.energyKcal",
                format!("La energía debe estar entre {ENERGY_MIN_KCAL} y {ENERGY_MAX_KCAL} kcal."),
            ));
        }
    }
    let estimate = estimate_energy(profile, adjustment_pct)?;
    let mut notes = Vec::new();
    let estimated_energy =
        (estimate.energy_kcal.low == estimate.energy_kcal.high).then_some(estimate.energy_kcal.low);
    if estimated_energy.is_none() && manual.energy_kcal.is_none() {
        notes.push(
            "Sin sexo indicado la estimación es un rango: elige la energía para proponer macros."
                .into(),
        );
    }
    if estimate.limited_to_bmr {
        notes.push(
            "El déficit se limitó para no quedar por debajo del metabolismo basal estimado.".into(),
        );
    }
    let energy = manual.energy_kcal.or(estimated_energy);
    let proposal = energy
        .map(|e| propose_macros(profile, goals, e))
        .transpose()?;

    let proposed = NutrientValues {
        energy_kcal: energy,
        protein_g: proposal.as_ref().map(|p| p.protein_g),
        carbs_g: proposal.as_ref().map(|p| p.carbs_g),
        fat_g: proposal.as_ref().map(|p| p.fat_g),
        fiber_g: proposal.as_ref().map(|p| p.fiber_g),
        vegetables_g: None,
        fruit_g: None,
    };
    let (m, p) = (manual.to_array(), proposed.to_array());
    let mut merged = [None; 7];
    let mut overridden = Vec::new();
    for k in 0..7 {
        merged[k] = m[k].or(p[k]);
        if m[k].is_some() {
            overridden.push(crate::domain::meals::NUTRIENT_FIELDS[k].to_string());
        }
    }
    let method = if overridden.is_empty() {
        TargetMethod::Estimated
    } else {
        TargetMethod::Manual
    };

    Ok(TargetRecord {
        method,
        equation: estimate.method.clone(),
        sources: estimate.sources.clone(),
        inputs: TargetInputs {
            sex: profile.sex,
            age_years: profile.age_years,
            weight_kg: profile.weight_kg,
            height_cm: profile.height_cm,
            activity_level: profile.activity_level,
            pal: estimate.pal,
            weight_goal: profile.weight_goal,
            adjustment_pct: estimate.adjustment.pct,
            strength_training: profile.strength_training,
            training_days_per_week: profile.training_days_per_week,
        },
        assumptions: vec![
            "PAL = punto medio de la categoría de actividad FAO/OMS/UNU elegida, no medido.".into(),
            "Sin sexo indicado se muestran ambas ecuaciones como rango; no se elige una.".into(),
            format!(
                "Ajuste por objetivo con límites de FOOD OS: déficit por defecto 10 % (máx. 25 %) y nunca bajo el BMR; superávit por defecto 5 % (máx. 10 %). Ajuste usado: {} %.",
                estimate.adjustment.pct
            ),
            "No se usa el IMC: peso y altura solo entran en la ecuación de metabolismo basal, y el IMC no describe la composición corporal ni la salud.".into(),
            "Valores de referencia poblacionales, no una prescripción.".into(),
        ],
        uncertainty: "Estimación poblacional: el error individual de las ecuaciones de metabolismo basal es grande. Revisa la energía con la evolución real del peso en 2–4 semanas (plazo: criterio FOOD OS).".into(),
        estimate,
        proposal,
        targets: NutrientValues::from_array(merged),
        overridden,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile::{sample_profile, ActivityLevel, Sex};

    fn man_30() -> Profile {
        let mut p = sample_profile();
        p.sex = Some(Sex::Male);
        p.age_years = 30;
        p.weight_kg = 80.0;
        p.height_cm = 180.0;
        p.activity_level = ActivityLevel::SedentaryLight;
        p
    }

    #[test]
    fn registro_de_la_estimacion() {
        let r = generate_targets(&man_30(), None, None, &NutrientValues::default()).unwrap();
        assert_eq!(r.method, TargetMethod::Estimated);
        assert!((r.estimate.bmr_kcal.low - 1780.0).abs() < 1e-9);
        assert!((r.targets.energy_kcal.unwrap() - 2759.0).abs() < 1e-9);
        assert_eq!(r.inputs.pal, 1.55);
        assert!(r.equation.contains("Mifflin-St Jeor"));
        assert!(!r.uncertainty.is_empty());
        assert!(r.assumptions.iter().any(|a| a.contains("IMC")));
        assert!(r.proposal.is_some());
    }

    #[test]
    fn sobrescritura_conserva_la_estimacion() {
        let manual = NutrientValues {
            energy_kcal: Some(2400.0),
            ..Default::default()
        };
        let r = generate_targets(&man_30(), None, None, &manual).unwrap();
        assert_eq!(r.method, TargetMethod::Manual);
        assert_eq!(r.targets.energy_kcal, Some(2400.0));
        assert!((r.estimate.energy_kcal.low - 2759.0).abs() < 1e-9);
        assert_eq!(r.overridden, vec!["energyKcal".to_string()]);
        // macros propuestos sobre la energía manual
        assert!((r.proposal.unwrap().energy_kcal - 2400.0).abs() < 1e-9);
    }

    #[test]
    fn sin_sexo_no_elige_energia() {
        let mut p = man_30();
        p.sex = None;
        let r = generate_targets(&p, None, None, &NutrientValues::default()).unwrap();
        assert_eq!(r.targets.energy_kcal, None);
        assert!(r.proposal.is_none());
        assert!(!r.notes.is_empty());
    }

    #[test]
    fn sin_deficit_agresivo() {
        let mut p = man_30();
        p.weight_goal = crate::domain::profile::WeightGoal::Lose;
        assert!(generate_targets(&p, None, Some(30.0), &NutrientValues::default()).is_err());
    }
}
