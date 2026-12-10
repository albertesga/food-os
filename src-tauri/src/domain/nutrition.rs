//! Estimaciones y cálculos nutricionales deterministas.
//! Fórmulas y cifras: .claude/skills/fitness-science/references/formulas.md (IDs entre corchetes).
use serde::{Deserialize, Serialize};

use super::profile::{ActivityLevel, Goal, Goals, Profile, Sex, WeightGoal};
use crate::error::{AppError, AppResult};

// Fuente: [EU1169-XIV] factores de conversión de energía (kcal/g).
pub const KCAL_PER_G_CARBS: f64 = 4.0;
pub const KCAL_PER_G_PROTEIN: f64 = 4.0;
pub const KCAL_PER_G_FAT: f64 = 9.0;

/// Fuente: [MSJ1990]. Unidades: kg, cm, años → kcal/día.
pub fn bmr_mifflin_st_jeor(sex: Sex, weight_kg: f64, height_cm: f64, age_years: f64) -> f64 {
    let base = 10.0 * weight_kg + 6.25 * height_cm - 5.0 * age_years;
    match sex {
        Sex::Male => base + 5.0,
        Sex::Female => base - 161.0,
    }
}

/// PAL: punto medio de cada categoría FAO/WHO/UNU (1,40–1,69 · 1,70–1,99 · 2,00–2,40). Fuente: [FAO2004].
pub fn pal_for(level: ActivityLevel) -> f64 {
    match level {
        ActivityLevel::SedentaryLight => 1.55,
        ActivityLevel::ActiveModerate => 1.85,
        ActivityLevel::Vigorous => 2.20,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Range {
    pub low: f64,
    pub high: f64,
}

impl Range {
    fn single(v: f64) -> Self {
        Range { low: v, high: v }
    }
    pub fn map(self, f: impl Fn(f64) -> f64) -> Self {
        let (a, b) = (f(self.low), f(self.high));
        Range {
            low: a.min(b),
            high: a.max(b),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdjustmentKind {
    None,
    Deficit,
    Surplus,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Adjustment {
    pub kind: AdjustmentKind,
    pub pct: f64,
    pub default_pct: f64,
    pub max_pct: f64,
}

/// Rango aceptado de energía diaria (validación de entrada): *criterio FOOD OS*, ver formulas.md.
pub const ENERGY_MIN_KCAL: f64 = 500.0;
pub const ENERGY_MAX_KCAL: f64 = 10000.0;

/// Límites del ajuste por objetivo: *criterio FOOD OS* (conservador). Déficit ≤25 % del TDEE y
/// nunca por debajo del BMR (regla de fitness-science); superávit moderado.
pub const DEFICIT_DEFAULT_PCT: f64 = 10.0;
pub const DEFICIT_MAX_PCT: f64 = 25.0;
pub const SURPLUS_DEFAULT_PCT: f64 = 5.0;
pub const SURPLUS_MAX_PCT: f64 = 10.0;

/// Aplica el ajuste al TDEE sin bajar nunca del BMR. Devuelve (energía, limitado_al_bmr).
pub fn adjusted_energy(bmr: f64, tdee: f64, kind: AdjustmentKind, pct: f64) -> (f64, bool) {
    let factor = match kind {
        AdjustmentKind::Deficit => 1.0 - pct / 100.0,
        AdjustmentKind::Surplus => 1.0 + pct / 100.0,
        AdjustmentKind::None => 1.0,
    };
    let raw = tdee * factor;
    if raw < bmr {
        (bmr, true)
    } else {
        (raw, false)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyEstimate {
    pub is_estimate: bool,
    pub sex_known: bool,
    pub bmr_kcal: Range,
    pub pal: f64,
    pub tdee_kcal: Range,
    pub adjustment: Adjustment,
    pub energy_kcal: Range,
    pub limited_to_bmr: bool,
    pub method: String,
    pub sources: Vec<String>,
}

pub fn estimate_energy(p: &Profile, adjustment_pct: Option<f64>) -> AppResult<EnergyEstimate> {
    let (w, h, a) = (p.weight_kg, p.height_cm, p.age_years as f64);
    let bmr = match p.sex {
        Some(s) => Range::single(bmr_mifflin_st_jeor(s, w, h, a)),
        // Sin sexo: se muestra el rango entre ambas ecuaciones; no se elige una en silencio.
        None => Range {
            low: bmr_mifflin_st_jeor(Sex::Female, w, h, a),
            high: bmr_mifflin_st_jeor(Sex::Male, w, h, a),
        },
    };
    let pal = pal_for(p.activity_level);
    let tdee = bmr.map(|b| b * pal);

    let (kind, default_pct, max_pct) = match p.weight_goal {
        WeightGoal::Lose => (
            AdjustmentKind::Deficit,
            DEFICIT_DEFAULT_PCT,
            DEFICIT_MAX_PCT,
        ),
        WeightGoal::Gain => (
            AdjustmentKind::Surplus,
            SURPLUS_DEFAULT_PCT,
            SURPLUS_MAX_PCT,
        ),
        WeightGoal::Maintain => (AdjustmentKind::None, 0.0, 0.0),
    };
    let pct = adjustment_pct.unwrap_or(default_pct);
    if !pct.is_finite() || pct < 0.0 || pct > max_pct {
        return Err(AppError::validation(
            "adjustmentPct",
            format!("El ajuste debe estar entre 0 y {max_pct} %."),
        ));
    }
    let (low, lim_low) = adjusted_energy(bmr.low, tdee.low, kind, pct);
    let (high, lim_high) = adjusted_energy(bmr.high, tdee.high, kind, pct);
    let energy = Range { low, high };
    let limited_to_bmr = lim_low || lim_high;

    Ok(EnergyEstimate {
        is_estimate: true,
        sex_known: p.sex.is_some(),
        bmr_kcal: bmr,
        pal,
        tdee_kcal: tdee,
        adjustment: Adjustment {
            kind,
            pct,
            default_pct,
            max_pct,
        },
        energy_kcal: energy,
        limited_to_bmr,
        method: "BMR Mifflin-St Jeor × PAL (punto medio de la categoría FAO/OMS/UNU)".into(),
        sources: vec!["MSJ1990".into(), "FAO2004".into()],
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroProposal {
    pub energy_kcal: f64,
    pub protein_g: f64,
    pub protein_g_per_kg: f64,
    pub protein_source: String,
    pub fat_g: f64,
    pub fat_pct_energy: f64,
    pub carbs_g: f64,
    pub fiber_g: f64,
    pub fruit_and_vegetables_min_g: f64,
    pub warnings: Vec<String>,
    pub sources: Vec<String>,
}

/// Proteína: 1,6 g/kg [MOR2018] si entrena fuerza ≥2 días/semana (umbral: *criterio FOOD OS*);
/// 1,6 g/kg dentro del rango 1,4–2,0 [JAG2017] si su objetivo principal es músculo/rendimiento sin fuerza
/// (punto elegido: *criterio FOOD OS*); si no, PRI adultos 0,83 g/kg [EFSA2012]. Grasa 30 % energía (dentro de 20–35 % [EFSA2010] y ≤30 % [WHO2026]).
/// HC = energía restante / 4 [EU1169-XIV]. Fibra 25 g [EFSA2010]. Fruta+verdura ≥400 g [WHO2026].
pub fn propose_macros(
    p: &Profile,
    goals: Option<&Goals>,
    energy_kcal: f64,
) -> AppResult<MacroProposal> {
    if !energy_kcal.is_finite() || !(ENERGY_MIN_KCAL..=ENERGY_MAX_KCAL).contains(&energy_kcal) {
        return Err(AppError::validation(
            "energyKcal",
            format!("La energía debe estar entre {ENERGY_MIN_KCAL} y {ENERGY_MAX_KCAL} kcal."),
        ));
    }
    let primary = goals.map(|g| g.primary);
    let strength = p.strength_training && p.training_days_per_week >= 2;
    let performance_goal = matches!(primary, Some(Goal::MuscleGain | Goal::AthleticPerformance));
    let (g_per_kg, src) = if strength {
        (1.6, "MOR2018")
    } else if performance_goal {
        (1.6, "JAG2017")
    } else {
        (0.83, "EFSA2012")
    };
    let protein_g = g_per_kg * p.weight_kg;
    let fat_pct = 30.0;
    let fat_g = energy_kcal * fat_pct / 100.0 / KCAL_PER_G_FAT;
    let rest = energy_kcal - protein_g * KCAL_PER_G_PROTEIN - fat_g * KCAL_PER_G_FAT;
    let mut warnings = Vec::new();
    let carbs_g = if rest < 0.0 {
        warnings.push(
            "La proteína y la grasa ya superan la energía objetivo; revisa los valores.".into(),
        );
        0.0
    } else {
        rest / KCAL_PER_G_CARBS
    };
    let carbs_pct = carbs_g * KCAL_PER_G_CARBS / energy_kcal * 100.0;
    if !(45.0..=60.0).contains(&carbs_pct) {
        warnings.push(format!(
            "Los hidratos quedan en {:.0} % de la energía, fuera del intervalo de referencia poblacional 45–60 % (EFSA). Es orientativo, no un error.",
            carbs_pct
        ));
    }
    Ok(MacroProposal {
        energy_kcal,
        protein_g,
        protein_g_per_kg: g_per_kg,
        protein_source: src.into(),
        fat_g,
        fat_pct_energy: fat_pct,
        carbs_g,
        fiber_g: 25.0,
        fruit_and_vegetables_min_g: 400.0,
        warnings,
        sources: vec![
            src.into(),
            "EFSA2010".into(),
            "WHO2026".into(),
            "EU1169-XIV".into(),
        ],
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroEnergy {
    pub grams: f64,
    pub kcal: f64,
    /// % de la energía aportada por los tres macros (no del objetivo). `None` si no hay energía.
    pub pct_energy: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyDistribution {
    pub protein: MacroEnergy,
    pub carbs: MacroEnergy,
    pub fat: MacroEnergy,
    pub macros_kcal: f64,
    pub target_kcal: Option<f64>,
    /// macros_kcal − objetivo. Se muestra; nunca se corrige en silencio.
    pub diff_kcal: Option<f64>,
}

pub fn energy_distribution(
    protein_g: f64,
    carbs_g: f64,
    fat_g: f64,
    target_kcal: Option<f64>,
) -> EnergyDistribution {
    let pk = protein_g.max(0.0) * KCAL_PER_G_PROTEIN;
    let ck = carbs_g.max(0.0) * KCAL_PER_G_CARBS;
    let fk = fat_g.max(0.0) * KCAL_PER_G_FAT;
    let total = pk + ck + fk;
    let pct = |k: f64| (total > 0.0).then(|| k / total * 100.0);
    EnergyDistribution {
        protein: MacroEnergy {
            grams: protein_g,
            kcal: pk,
            pct_energy: pct(pk),
        },
        carbs: MacroEnergy {
            grams: carbs_g,
            kcal: ck,
            pct_energy: pct(ck),
        },
        fat: MacroEnergy {
            grams: fat_g,
            kcal: fk,
            pct_energy: pct(fk),
        },
        macros_kcal: total,
        target_kcal,
        diff_kcal: target_kcal.map(|t| total - t),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::profile::sample_profile;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn msj_hombre_ejemplo_de_la_skill() {
        // 10·80 + 6,25·180 − 5·30 + 5 = 1780
        assert!(close(
            bmr_mifflin_st_jeor(Sex::Male, 80.0, 180.0, 30.0),
            1780.0
        ));
        // mujer: 800 + 1125 − 150 − 161 = 1614
        assert!(close(
            bmr_mifflin_st_jeor(Sex::Female, 80.0, 180.0, 30.0),
            1614.0
        ));
    }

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
    fn estimacion_con_sexo() {
        let e = estimate_energy(&man_30(), None).unwrap();
        assert!(e.is_estimate && e.sex_known);
        assert!(close(e.bmr_kcal.low, 1780.0));
        assert!(close(e.tdee_kcal.low, 2759.0)); // 1780 × 1,55
        assert!(close(e.energy_kcal.high, 2759.0));
        assert_eq!(e.adjustment.kind, AdjustmentKind::None);
    }

    #[test]
    fn estimacion_sin_sexo_da_rango() {
        let mut p = man_30();
        p.sex = None;
        let e = estimate_energy(&p, None).unwrap();
        assert!(!e.sex_known);
        assert!(close(e.bmr_kcal.low, 1614.0) && close(e.bmr_kcal.high, 1780.0));
        assert!(e.energy_kcal.low < e.energy_kcal.high);
    }

    #[test]
    fn deficit_por_defecto_10_y_maximo_25() {
        let mut p = man_30();
        p.weight_goal = WeightGoal::Lose;
        let e = estimate_energy(&p, None).unwrap();
        assert!(close(e.energy_kcal.low, 2759.0 * 0.9));
        assert!(!e.limited_to_bmr);
        assert!(estimate_energy(&p, Some(26.0)).is_err());
        assert!(estimate_energy(&p, Some(-1.0)).is_err());
    }

    #[test]
    fn deficit_nunca_bajo_bmr() {
        // Escenario de la spec: TDEE 1900, BMR 1700, 25 % → 1425 < 1700 → 1700 y aviso.
        assert_eq!(
            adjusted_energy(1700.0, 1900.0, AdjustmentKind::Deficit, 25.0),
            (1700.0, true)
        );
        assert_eq!(
            adjusted_energy(1700.0, 2000.0, AdjustmentKind::Deficit, 10.0),
            (1800.0, false)
        );
    }

    #[test]
    fn superavit_por_defecto_5_maximo_10() {
        let mut p = man_30();
        p.weight_goal = WeightGoal::Gain;
        let e = estimate_energy(&p, None).unwrap();
        assert!(close(e.energy_kcal.low, 2759.0 * 1.05));
        assert!(estimate_energy(&p, Some(11.0)).is_err());
    }

    #[test]
    fn mantener_no_admite_ajuste() {
        assert!(estimate_energy(&man_30(), Some(5.0)).is_err());
    }

    #[test]
    fn propuesta_para_quien_entrena() {
        let mut p = man_30();
        p.training_days_per_week = 3;
        p.strength_training = true;
        let m = propose_macros(&p, None, 2500.0).unwrap();
        assert!(close(m.protein_g, 128.0));
        assert!(close(m.fat_g, 750.0 / 9.0));
        assert!(close(m.carbs_g, (2500.0 - 512.0 - 750.0) / 4.0)); // 309,5
        assert!(close(m.fiber_g, 25.0));
        assert_eq!(m.protein_source, "MOR2018");
    }

    #[test]
    fn propuesta_sin_fuerza_usa_pri() {
        let mut p = man_30();
        p.strength_training = false;
        let m = propose_macros(&p, None, 2200.0).unwrap();
        assert!(close(m.protein_g, 0.83 * 80.0));
        assert_eq!(m.protein_source, "EFSA2012");
        // objetivo principal ganancia muscular → 1,6 aunque no entrene fuerza
        let g = Goals {
            primary: Goal::MuscleGain,
            secondary: vec![],
        };
        let m = propose_macros(&p, Some(&g), 2200.0).unwrap();
        assert!(close(m.protein_g, 128.0));
        assert_eq!(m.protein_source, "JAG2017");
    }

    #[test]
    fn aviso_hc_fuera_de_rango() {
        let mut p = man_30();
        p.weight_kg = 120.0;
        let m = propose_macros(&p, None, 1500.0).unwrap();
        assert!(!m.warnings.is_empty());
    }

    #[test]
    fn distribucion_no_fuerza_el_objetivo() {
        // 150 g P (600) + 200 g HC (800) + 100 g G (900) = 2300 kcal frente a 2000
        let d = energy_distribution(150.0, 200.0, 100.0, Some(2000.0));
        assert!(close(d.macros_kcal, 2300.0));
        assert!(close(d.diff_kcal.unwrap(), 300.0));
        assert!(close(d.fat.pct_energy.unwrap(), 900.0 / 2300.0 * 100.0));
        assert!(close(d.protein.grams, 150.0));
        let z = energy_distribution(0.0, 0.0, 0.0, None);
        assert!(z.protein.pct_energy.is_none());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetMethod {
    Manual,
    Estimated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Micronutrient {
    pub nutrient: String,
    pub amount: f64,
    pub unit: String,
}

/// Objetivos diarios tal como los fija el usuario. Se guardan como versión nueva (historial).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyTargets {
    #[serde(flatten)]
    pub values: super::meals::NutrientValues,
    #[serde(default)]
    pub micronutrients: Vec<Micronutrient>,
    pub method: TargetMethod,
    /// Entradas y resultado de la estimación usada, para trazabilidad.
    pub estimate: Option<serde_json::Value>,
}

impl DailyTargets {
    pub fn validated(mut self) -> AppResult<Self> {
        match self.values.energy_kcal {
            Some(e) if e.is_finite() && (ENERGY_MIN_KCAL..=ENERGY_MAX_KCAL).contains(&e) => {}
            _ => {
                return Err(AppError::validation(
                    "energyKcal",
                    format!("Indica un objetivo de energía entre {ENERGY_MIN_KCAL} y {ENERGY_MAX_KCAL} kcal."),
                ))
            }
        }
        self.values.validate_non_negative("")?;
        if self.micronutrients.len() > 50 {
            return Err(AppError::validation(
                "micronutrients",
                "Máximo 50 micronutrientes.",
            ));
        }
        for (i, m) in self.micronutrients.iter_mut().enumerate() {
            m.nutrient = m.nutrient.trim().chars().take(40).collect();
            m.unit = m.unit.trim().chars().take(10).collect();
            if m.nutrient.is_empty() || m.unit.is_empty() || !m.amount.is_finite() || m.amount < 0.0
            {
                return Err(AppError::validation(
                    format!("micronutrients.{i}"),
                    "Cada micronutriente necesita nombre, cantidad ≥ 0 y unidad.",
                ));
            }
        }
        let mut names: Vec<_> = self
            .micronutrients
            .iter()
            .map(|m| m.nutrient.to_lowercase())
            .collect();
        names.sort();
        if names.windows(2).any(|w| w[0] == w[1]) {
            return Err(AppError::validation(
                "micronutrients",
                "Hay micronutrientes repetidos.",
            ));
        }
        Ok(self)
    }
}

#[cfg(test)]
mod targets_tests {
    use super::*;
    use crate::domain::meals::NutrientValues;

    #[test]
    fn energia_obligatoria_y_valores_no_negativos() {
        let mut t = DailyTargets {
            values: NutrientValues::default(),
            micronutrients: vec![],
            method: TargetMethod::Manual,
            estimate: None,
        };
        assert!(t.clone().validated().is_err());
        t.values.energy_kcal = Some(2200.0);
        t.values.protein_g = Some(-1.0);
        assert!(t.clone().validated().is_err());
        t.values.protein_g = Some(140.0);
        t.micronutrients = vec![
            Micronutrient {
                nutrient: "Hierro".into(),
                amount: 11.0,
                unit: "mg".into(),
            },
            Micronutrient {
                nutrient: "hierro".into(),
                amount: 1.0,
                unit: "mg".into(),
            },
        ];
        assert!(t.clone().validated().is_err());
        t.micronutrients.pop();
        let v = t.validated().unwrap();
        assert_eq!(v.values.protein_g, Some(140.0)); // sin modificar
    }
}
