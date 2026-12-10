//! Tipos del planificador, ajustes configurables y reglas de entrenamiento del usuario.
use serde::{Deserialize, Serialize};

use crate::domain::meals::{valid_hhmm, NutrientValues};
use crate::error::{AppError, AppResult};

pub const MAX_SERVINGS: f64 = 20.0;
pub const MAX_SLOTS: usize = 12;
pub const MAX_ENTRIES_PER_SLOT: usize = 6;
/// Repetición de plantillas o días recurrentes: máximo de semanas por operación.
pub const MAX_WEEKS: u32 = 12;
pub const MAX_TEMPLATE_ENTRIES: usize = 7 * MAX_SLOTS * 2;
pub const MAX_TEMPLATE_NAME: usize = 80;
pub const MAX_LABEL: usize = 40;
pub const MAX_RULE_DELTA: f64 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    Strength,
    Padel,
    Running,
    Rest,
    OtherSport,
}

impl Activity {
    pub const ALL: [Activity; 5] = [
        Activity::Strength,
        Activity::Padel,
        Activity::Running,
        Activity::Rest,
        Activity::OtherSport,
    ];
    pub fn as_str(self) -> &'static str {
        match self {
            Activity::Strength => "strength",
            Activity::Padel => "padel",
            Activity::Running => "running",
            Activity::Rest => "rest",
            Activity::OtherSport => "other_sport",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.as_str() == s)
    }
    pub fn is_sport(self) -> bool {
        self != Activity::Rest
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DayActivity {
    pub activity: Activity,
    #[serde(default)]
    pub label: Option<String>,
}

pub fn clean_activities(list: Vec<DayActivity>) -> AppResult<Vec<DayActivity>> {
    let mut out: Vec<DayActivity> = Vec::new();
    for (i, mut a) in list.into_iter().enumerate() {
        a.label = a
            .label
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty());
        if a.label
            .as_ref()
            .is_some_and(|l| l.chars().count() > MAX_LABEL)
        {
            return Err(AppError::validation(
                format!("activities.{i}.label"),
                format!("Máximo {MAX_LABEL} caracteres."),
            ));
        }
        if out.iter().any(|o| o.activity == a.activity) {
            return Err(AppError::validation("activities", "Etiqueta repetida."));
        }
        out.push(a);
    }
    out.sort_by_key(|a| a.activity);
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryStatus {
    Planned,
    Skipped,
    /// Tiene un registro de consumido vigente (no anulado).
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryOrigin {
    Manual,
    Template,
    Generated,
    Copy,
}

impl EntryOrigin {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryOrigin::Manual => "manual",
            EntryOrigin::Template => "template",
            EntryOrigin::Generated => "generated",
            EntryOrigin::Copy => "copy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateKind {
    Day,
    Week,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DayCategory {
    General,
    Workday,
    Training,
    Rest,
}

impl DayCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            DayCategory::General => "general",
            DayCategory::Workday => "workday",
            DayCategory::Training => "training",
            DayCategory::Rest => "rest",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [
            DayCategory::General,
            DayCategory::Workday,
            DayCategory::Training,
            DayCategory::Rest,
        ]
        .into_iter()
        .find(|c| c.as_str() == s)
    }
}

/// Tipo de día para elegir plantilla: deporte → entrenamiento; solo descanso → descanso;
/// lunes–viernes → laborable; si no, general.
pub fn day_category(weekday: i64, activities: &[DayActivity]) -> DayCategory {
    if activities.iter().any(|a| a.activity.is_sport()) {
        DayCategory::Training
    } else if activities.iter().any(|a| a.activity == Activity::Rest) {
        DayCategory::Rest
    } else if weekday < 5 {
        DayCategory::Workday
    } else {
        DayCategory::General
    }
}

/// Regla del usuario para una etiqueta. Sin regla, la etiqueta no cambia objetivos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrainingRule {
    pub activity: Activity,
    #[serde(default)]
    pub energy_delta_kcal: Option<f64>,
    #[serde(default)]
    pub carbs_delta_g: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VarietyRules {
    #[serde(default = "yes")]
    pub repeat_favorites: bool,
    #[serde(default)]
    pub max_repeats_per_week: Option<u32>,
    #[serde(default)]
    pub min_food_groups_per_day: Option<u32>,
    #[serde(default)]
    pub rotate_protein: bool,
    #[serde(default)]
    pub rotate_vegetables: bool,
    #[serde(default)]
    pub rotate_carb_base: bool,
}

fn yes() -> bool {
    true
}

impl Default for VarietyRules {
    fn default() -> Self {
        VarietyRules {
            repeat_favorites: true,
            max_repeats_per_week: None,
            min_food_groups_per_day: None,
            rotate_protein: false,
            rotate_vegetables: false,
            rotate_carb_base: false,
        }
    }
}

/// Plantilla de día por tipo de día, usada al generar la semana.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplates {
    #[serde(default)]
    pub general: Option<i64>,
    #[serde(default)]
    pub workday: Option<i64>,
    #[serde(default)]
    pub training: Option<i64>,
    #[serde(default)]
    pub rest: Option<i64>,
}

impl CategoryTemplates {
    /// Plantilla del tipo de día, o la general si no hay.
    pub fn for_category(&self, c: DayCategory) -> Option<i64> {
        let specific = match c {
            DayCategory::General => None,
            DayCategory::Workday => self.workday,
            DayCategory::Training => self.training,
            DayCategory::Rest => self.rest,
        };
        specific.or(self.general)
    }
    pub fn ids(&self) -> impl Iterator<Item = i64> {
        [self.general, self.workday, self.training, self.rest]
            .into_iter()
            .flatten()
    }
}

pub const DEFAULT_TOLERANCE_PCT: f64 = 10.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerSettings {
    /// Tolerancia para «en rango» (%). Criterio de FOOD OS, configurable; no es una recomendación.
    #[serde(default = "default_tolerance")]
    pub tolerance_pct: f64,
    /// g por ración de fruta. Sin valor por defecto: lo define el usuario.
    #[serde(default)]
    pub fruit_serving_g: Option<f64>,
    #[serde(default)]
    pub variety: VarietyRules,
    #[serde(default)]
    pub training_rules: Vec<TrainingRule>,
    #[serde(default)]
    pub category_templates: CategoryTemplates,
}

fn default_tolerance() -> f64 {
    DEFAULT_TOLERANCE_PCT
}

impl Default for PlannerSettings {
    fn default() -> Self {
        PlannerSettings {
            tolerance_pct: DEFAULT_TOLERANCE_PCT,
            fruit_serving_g: None,
            variety: VarietyRules::default(),
            training_rules: Vec::new(),
            category_templates: CategoryTemplates::default(),
        }
    }
}

impl PlannerSettings {
    pub fn validate(&self) -> AppResult<()> {
        if !self.tolerance_pct.is_finite() || !(0.0..=50.0).contains(&self.tolerance_pct) {
            return Err(AppError::validation(
                "tolerancePct",
                "La tolerancia debe estar entre 0 y 50 %.",
            ));
        }
        if let Some(g) = self.fruit_serving_g {
            if !g.is_finite() || !(1.0..=1000.0).contains(&g) {
                return Err(AppError::validation(
                    "fruitServingG",
                    "La ración de fruta debe estar entre 1 y 1000 g.",
                ));
            }
        }
        let v = &self.variety;
        if v.max_repeats_per_week
            .is_some_and(|n| !(1..=84).contains(&n))
        {
            return Err(AppError::validation(
                "variety.maxRepeatsPerWeek",
                "Entre 1 y 84.",
            ));
        }
        if v.min_food_groups_per_day
            .is_some_and(|n| !(1..=6).contains(&n))
        {
            return Err(AppError::validation(
                "variety.minFoodGroupsPerDay",
                "Entre 1 y 6 grupos.",
            ));
        }
        for (i, r) in self.training_rules.iter().enumerate() {
            if self.training_rules[..i]
                .iter()
                .any(|o| o.activity == r.activity)
            {
                return Err(AppError::validation(
                    "trainingRules",
                    "Hay dos reglas para la misma etiqueta.",
                ));
            }
            for (f, x) in [
                ("energyDeltaKcal", r.energy_delta_kcal),
                ("carbsDeltaG", r.carbs_delta_g),
            ] {
                if x.is_some_and(|x| !x.is_finite() || x.abs() > MAX_RULE_DELTA) {
                    return Err(AppError::validation(
                        format!("trainingRules.{i}.{f}"),
                        format!("Entre −{MAX_RULE_DELTA} y +{MAX_RULE_DELTA}."),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Ajuste aplicado al objetivo de un día por una regla del usuario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetAdjustment {
    pub activity: Activity,
    pub energy_delta_kcal: Option<f64>,
    pub carbs_delta_g: Option<f64>,
}

/// Regla aplicable a un día: con varias etiquetas, la de mayor Δ de energía (sin sumar). Sin reglas
/// configuradas para sus etiquetas, `None`: los objetivos no cambian.
pub fn applicable_rule(rules: &[TrainingRule], day: &[DayActivity]) -> Option<TargetAdjustment> {
    day.iter()
        .filter_map(|a| rules.iter().find(|r| r.activity == a.activity))
        .filter(|r| r.energy_delta_kcal.is_some() || r.carbs_delta_g.is_some())
        .fold(None::<&TrainingRule>, |best, r| match best {
            Some(b) if b.energy_delta_kcal.unwrap_or(0.0) >= r.energy_delta_kcal.unwrap_or(0.0) => {
                Some(b)
            }
            _ => Some(r),
        })
        .map(|r| TargetAdjustment {
            activity: r.activity,
            energy_delta_kcal: r.energy_delta_kcal,
            carbs_delta_g: r.carbs_delta_g,
        })
}

/// Objetivo del día = objetivo diario + ajuste (nunca < 0). Los objetivos guardados no cambian.
pub fn adjusted_targets(base: &NutrientValues, adj: Option<&TargetAdjustment>) -> NutrientValues {
    let mut t = base.clone();
    if let Some(a) = adj {
        if let (Some(v), Some(d)) = (t.energy_kcal, a.energy_delta_kcal) {
            t.energy_kcal = Some((v + d).max(0.0));
        }
        if let (Some(v), Some(d)) = (t.carbs_g, a.carbs_delta_g) {
            t.carbs_g = Some((v + d).max(0.0));
        }
    }
    t
}

/// Franja del horario actual (Fase 1) con su objetivo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotDef {
    pub position: usize,
    pub name: String,
    pub time_hhmm: String,
    pub targets: NutrientValues,
}

pub fn check_servings(field: &str, s: f64) -> AppResult<f64> {
    if !s.is_finite() || s <= 0.0 || s > MAX_SERVINGS {
        return Err(AppError::validation(
            field,
            format!("Las raciones deben ser mayores que 0 y como máximo {MAX_SERVINGS}."),
        ));
    }
    Ok(s)
}

pub fn check_time(field: &str, t: &str) -> AppResult<()> {
    if !valid_hhmm(t) {
        return Err(AppError::validation(field, "Hora no válida (HH:MM)."));
    }
    Ok(())
}

pub fn check_slot(field: &str, pos: usize, slots: usize) -> AppResult<()> {
    if pos >= slots.min(MAX_SLOTS) {
        return Err(AppError::validation(
            field,
            "Esa franja no existe en tu horario.",
        ));
    }
    Ok(())
}

pub fn clean_template_name(name: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_TEMPLATE_NAME {
        return Err(AppError::validation(
            "name",
            format!("El nombre debe tener entre 1 y {MAX_TEMPLATE_NAME} caracteres."),
        ));
    }
    Ok(n.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(a: Activity) -> DayActivity {
        DayActivity {
            activity: a,
            label: None,
        }
    }

    #[test]
    fn sin_regla_no_cambia_objetivos() {
        let base = NutrientValues {
            energy_kcal: Some(2200.0),
            carbs_g: Some(250.0),
            ..Default::default()
        };
        let adj = applicable_rule(&[], &[act(Activity::Running)]);
        assert_eq!(adj, None);
        assert_eq!(adjusted_targets(&base, adj.as_ref()), base);
    }

    #[test]
    fn regla_de_fuerza_suma_hc() {
        let rules = vec![TrainingRule {
            activity: Activity::Strength,
            energy_delta_kcal: None,
            carbs_delta_g: Some(40.0),
        }];
        let base = NutrientValues {
            energy_kcal: Some(2200.0),
            carbs_g: Some(250.0),
            ..Default::default()
        };
        let adj = applicable_rule(&rules, &[act(Activity::Strength)]);
        let t = adjusted_targets(&base, adj.as_ref());
        assert_eq!(t.carbs_g, Some(290.0));
        assert_eq!(t.energy_kcal, Some(2200.0));
    }

    #[test]
    fn varias_etiquetas_mayor_delta_sin_sumar() {
        let rules = vec![
            TrainingRule {
                activity: Activity::Strength,
                energy_delta_kcal: Some(200.0),
                carbs_delta_g: None,
            },
            TrainingRule {
                activity: Activity::Padel,
                energy_delta_kcal: Some(300.0),
                carbs_delta_g: Some(30.0),
            },
        ];
        let adj =
            applicable_rule(&rules, &[act(Activity::Strength), act(Activity::Padel)]).unwrap();
        assert_eq!(adj.activity, Activity::Padel);
        assert_eq!(adj.energy_delta_kcal, Some(300.0));
    }

    #[test]
    fn categoria_de_dia() {
        assert_eq!(day_category(0, &[]), DayCategory::Workday);
        assert_eq!(day_category(6, &[]), DayCategory::General);
        assert_eq!(day_category(6, &[act(Activity::Rest)]), DayCategory::Rest);
        assert_eq!(
            day_category(2, &[act(Activity::Rest), act(Activity::Padel)]),
            DayCategory::Training
        );
        let ct = CategoryTemplates {
            general: Some(1),
            training: Some(2),
            ..Default::default()
        };
        assert_eq!(ct.for_category(DayCategory::Training), Some(2));
        assert_eq!(ct.for_category(DayCategory::Rest), Some(1));
    }

    #[test]
    fn ajustes_validos() {
        assert!(PlannerSettings::default().validate().is_ok());
        let s = PlannerSettings {
            tolerance_pct: 80.0,
            ..Default::default()
        };
        assert!(s.validate().is_err());
        let s = PlannerSettings {
            training_rules: vec![TrainingRule {
                activity: Activity::Running,
                energy_delta_kcal: Some(5000.0),
                carbs_delta_g: None,
            }],
            ..Default::default()
        };
        assert!(s.validate().is_err());
        let parsed: PlannerSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(parsed, PlannerSettings::default());
    }

    #[test]
    fn etiquetas_limpias() {
        let l = clean_activities(vec![
            DayActivity {
                activity: Activity::OtherSport,
                label: Some("  Escalada ".into()),
            },
            act(Activity::Strength),
        ])
        .unwrap();
        assert_eq!(l[0].activity, Activity::Strength);
        assert_eq!(l[1].label.as_deref(), Some("Escalada"));
        assert!(clean_activities(vec![act(Activity::Rest), act(Activity::Rest)]).is_err());
    }
}
