//! Petición y resultado del generador. Pesos, márgenes y cantidades por defecto son *criterio de
//! FOOD OS* (decisiones de producto editables), no recomendaciones científicas.
use serde::{Deserialize, Serialize};

use crate::domain::builder::{MealDraft, MealEvaluation, PlateFormat, TargetMetric};
use crate::domain::engine::food::CulinaryRole;
use crate::domain::preferences::Verdict;
use crate::error::{AppError, AppResult};

/// Nivel de una restricción u objetivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Debe cumplirse (dentro del margen para objetivos nutricionales).
    Hard,
    /// Se acerca todo lo posible con su peso.
    #[default]
    Preferred,
    /// Se tiene en cuenta con peso reducido.
    Optional,
}

/// Peso de los opcionales respecto a los preferidos.
pub const OPTIONAL_FACTOR: f64 = 0.25;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenTarget {
    pub metric: TargetMetric,
    /// Por ración, en la unidad de la métrica (kcal o g).
    pub value: f64,
    #[serde(default)]
    pub level: Level,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Balanced,
    HighProtein,
    HighFiber,
    Budget,
    MinIngredients,
    Pantry,
    Custom,
}

/// Peso de quedarse por debajo y por encima de un objetivo (por unidad de desviación relativa).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricWeight {
    pub below: f64,
    pub above: f64,
}

const fn mw(below: f64, above: f64) -> MetricWeight {
    MetricWeight { below, above }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Weights {
    pub energy: MetricWeight,
    pub protein: MetricWeight,
    pub carbohydrate: MetricWeight,
    pub fat: MetricWeight,
    pub fiber: MetricWeight,
    pub vegetables: MetricWeight,
    pub fruit: MetricWeight,
    /// Por ingrediente elegido × (1 − puntuación de preferencia 0–1).
    pub preference: f64,
    /// Por ingrediente elegido.
    pub ingredient_count: f64,
    /// Por minuto de preparación (si el usuario lo introdujo).
    pub prep_time: f64,
    /// Por euro (si el usuario introdujo el precio).
    pub cost: f64,
    /// Por cada 100 g por encima del umbral de cantidad del ingrediente.
    pub excess_quantity: f64,
    /// Por ingrediente elegido × (1 − disponibilidad 0–1); 0 en la despensa.
    pub availability: f64,
    /// Por cada ingrediente más del mismo rol culinario.
    pub variety: f64,
}

impl Weights {
    pub fn metric(&self, m: TargetMetric) -> MetricWeight {
        match m {
            TargetMetric::EnergyKcal => self.energy,
            TargetMetric::ProteinG => self.protein,
            TargetMetric::CarbohydrateG => self.carbohydrate,
            TargetMetric::FatG => self.fat,
            TargetMetric::FiberG => self.fiber,
            TargetMetric::VegetablesG => self.vegetables,
            TargetMetric::FruitG => self.fruit,
        }
    }

    /// Pesos por modo (*criterio FOOD OS*). No son iguales: energía y proteína pesan más por defecto.
    pub fn for_mode(mode: Mode) -> Weights {
        let mut w = Weights {
            energy: mw(3.0, 3.0),
            protein: mw(3.0, 2.0),
            carbohydrate: mw(1.5, 1.5),
            fat: mw(1.5, 1.5),
            fiber: mw(1.0, 0.3),
            vegetables: mw(1.0, 0.3),
            fruit: mw(0.5, 0.3),
            preference: 0.1,
            ingredient_count: 0.02,
            prep_time: 0.002,
            cost: 0.0,
            excess_quantity: 0.05,
            availability: 0.03,
            variety: 0.03,
        };
        match mode {
            Mode::Balanced | Mode::Custom => {}
            Mode::HighProtein => w.protein = mw(8.0, 0.3),
            Mode::HighFiber => w.fiber = mw(6.0, 0.1),
            Mode::Budget => w.cost = 0.3,
            Mode::MinIngredients => {
                w.ingredient_count = 0.3;
                w.prep_time = 0.01;
            }
            Mode::Pantry => w.availability = 0.5,
        }
        w
    }

    fn all(&self) -> Vec<f64> {
        let mut v = vec![
            self.preference,
            self.ingredient_count,
            self.prep_time,
            self.cost,
            self.excess_quantity,
            self.availability,
            self.variety,
        ];
        for m in [
            self.energy,
            self.protein,
            self.carbohydrate,
            self.fat,
            self.fiber,
            self.vegetables,
            self.fruit,
        ] {
            v.push(m.below);
            v.push(m.above);
        }
        v
    }
}

/// Ingrediente candidato tal como lo pide el usuario.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CandidateInput {
    pub food_id: String,
    /// Mínimo (g) si se usa. `None` = por defecto según el rol.
    #[serde(default)]
    pub min_g: Option<f64>,
    /// Máximo (g). `None` = por defecto.
    #[serde(default)]
    pub max_g: Option<f64>,
    /// Bloqueado con esta cantidad (g): aparece siempre y no cambia.
    #[serde(default)]
    pub locked_g: Option<f64>,
    /// El usuario lo prefiere para esta generación (mejora su puntuación de preferencia).
    #[serde(default)]
    pub preferred: bool,
    /// Rol culinario elegido por el usuario. `None` = el del registro o el sugerido.
    #[serde(default)]
    pub role: Option<CulinaryRole>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LimitWithLevel {
    pub value: f64,
    #[serde(default)]
    pub level: Level,
}

fn default_margin() -> f64 {
    crate::domain::builder::model::DEFAULT_MARGIN_PCT
}
fn default_alternatives() -> usize {
    5
}
fn one() -> usize {
    1
}
fn default_time() -> f64 {
    2.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationRequest {
    pub targets: Vec<GenTarget>,
    /// Ingredientes disponibles. Vacío = FOOD OS propone un conjunto con preferidos, despensa y
    /// disponibles (siempre filtrado por exclusiones).
    #[serde(default)]
    pub candidates: Vec<CandidateInput>,
    /// Excluidos solo para esta generación (además de las exclusiones estrictas).
    #[serde(default)]
    pub excluded: Vec<String>,
    #[serde(default)]
    pub max_ingredients: Option<usize>,
    /// Roles culinarios que deben aparecer (estructura modular).
    #[serde(default)]
    pub structure: Vec<CulinaryRole>,
    /// Tiempo de preparación máximo (min), con los tiempos que introdujo el usuario.
    #[serde(default)]
    pub max_prep_minutes: Option<LimitWithLevel>,
    /// Coste máximo (€), con los precios que introdujo el usuario.
    #[serde(default)]
    pub max_cost: Option<LimitWithLevel>,
    #[serde(default)]
    pub format: PlateFormat,
    #[serde(default)]
    pub mode: Mode,
    /// Solo en modo personalizado; si falta se usan los del modo.
    #[serde(default)]
    pub weights: Option<Weights>,
    #[serde(default = "default_margin")]
    pub margin_pct: f64,
    #[serde(default = "default_alternatives")]
    pub alternatives: usize,
    /// Cada alternativa cambia al menos este nº de ingredientes no bloqueados.
    #[serde(default = "one")]
    pub min_difference: usize,
    /// Límite de tiempo del solver por solución (s).
    #[serde(default = "default_time")]
    pub time_limit_s: f64,
}

pub const MAX_CANDIDATES: usize = 60;
pub const MAX_EXCLUDED: usize = 200;
pub const MAX_ID_LEN: usize = 200;
/// Presupuesto total del solver por petición (s): límite por solución × alternativas.
pub const MAX_TOTAL_TIME_S: f64 = 30.0;

pub fn check_id(field: &str, id: &str) -> AppResult<()> {
    if id.trim().is_empty() || id.chars().count() > MAX_ID_LEN {
        return Err(AppError::validation(
            field,
            "Identificador de alimento no válido.",
        ));
    }
    Ok(())
}
pub const MAX_ALTERNATIVES: usize = 10;
pub const MAX_GRAMS: f64 = 2_000.0;

impl GenerationRequest {
    pub fn weights(&self) -> Weights {
        match (&self.weights, self.mode) {
            (Some(w), Mode::Custom) => w.clone(),
            _ => Weights::for_mode(self.mode),
        }
    }

    pub fn validate(&self) -> AppResult<()> {
        let gen_targets: Vec<_> = self
            .targets
            .iter()
            .map(|t| crate::domain::builder::MealTarget {
                metric: t.metric,
                value: t.value,
                priority: Default::default(),
            })
            .collect();
        crate::domain::builder::validate_targets(&gen_targets, self.margin_pct)?;
        if self.targets.is_empty() {
            return Err(AppError::validation(
                "targets",
                "Indica al menos un objetivo.",
            ));
        }
        if self.candidates.len() > MAX_CANDIDATES {
            return Err(AppError::validation(
                "candidates",
                format!("Como máximo {MAX_CANDIDATES} ingredientes."),
            ));
        }
        if self.excluded.len() > MAX_EXCLUDED {
            return Err(AppError::validation(
                "excluded",
                format!("Como máximo {MAX_EXCLUDED} excluidos."),
            ));
        }
        for (k, id) in self.excluded.iter().enumerate() {
            check_id(&format!("excluded.{k}"), id)?;
        }
        for (k, c) in self.candidates.iter().enumerate() {
            check_id(&format!("candidates.{k}.foodId"), &c.food_id)?;
            for (name, v) in [
                ("minG", c.min_g),
                ("maxG", c.max_g),
                ("lockedG", c.locked_g),
            ] {
                if v.is_some_and(|g| !g.is_finite() || g <= 0.0 || g > MAX_GRAMS) {
                    return Err(AppError::validation(
                        format!("candidates.{k}.{name}"),
                        format!("La cantidad debe estar entre 0 y {MAX_GRAMS} g."),
                    ));
                }
            }
        }
        if !(1..=MAX_ALTERNATIVES).contains(&self.alternatives) {
            return Err(AppError::validation(
                "alternatives",
                format!("Entre 1 y {MAX_ALTERNATIVES} alternativas."),
            ));
        }
        if !(1..=5).contains(&self.min_difference) {
            return Err(AppError::validation(
                "minDifference",
                "Entre 1 y 5 ingredientes distintos.",
            ));
        }
        if self.max_ingredients.is_some_and(|n| !(1..=15).contains(&n)) {
            return Err(AppError::validation(
                "maxIngredients",
                "Entre 1 y 15 ingredientes.",
            ));
        }
        for (name, l) in [
            ("maxPrepMinutes", &self.max_prep_minutes),
            ("maxCost", &self.max_cost),
        ] {
            if l.as_ref()
                .is_some_and(|l| !l.value.is_finite() || l.value <= 0.0 || l.value > 10_000.0)
            {
                return Err(AppError::validation(name, "Límite no válido."));
            }
        }
        if !self.time_limit_s.is_finite() || !(0.1..=30.0).contains(&self.time_limit_s) {
            return Err(AppError::validation(
                "timeLimitS",
                "Entre 0,1 y 30 s por solución.",
            ));
        }
        if self.time_limit_s * self.alternatives as f64 > MAX_TOTAL_TIME_S {
            return Err(AppError::validation(
                "timeLimitS",
                format!("El tiempo total (límite × alternativas) no puede pasar de {MAX_TOTAL_TIME_S} s."),
            ));
        }
        if let Some(w) = &self.weights {
            if w.all()
                .iter()
                .any(|v| !v.is_finite() || *v < 0.0 || *v > 100.0)
            {
                return Err(AppError::validation(
                    "weights",
                    "Cada peso debe estar entre 0 y 100.",
                ));
            }
        }
        Ok(())
    }
}

/// Estado del resultado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GenStatus {
    Optimal,
    /// Factible pero sin optimalidad probada.
    Feasible,
    Infeasible,
    /// Sin solución fiable (error numérico, datos ausentes o verificación con el motor fallida).
    Unreliable,
}

/// Restricción que impide encontrar solución, con la holgura que haría falta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    /// Código estable: `target_min`, `target_max`, `min_quantity`, `max_quantity`, `locked`,
    /// `max_ingredients`, `structure`, `max_prep`, `max_cost`, `excluded`, `no_candidates`,
    /// `missing_data`, `bounds`.
    pub kind: String,
    pub message: String,
    #[serde(default)]
    pub metric: Option<TargetMetric>,
    #[serde(default)]
    pub food_id: Option<String>,
    /// Cuánto habría que relajar (en la unidad indicada).
    #[serde(default)]
    pub slack: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
}

/// Candidato que no entra en el modelo y por qué.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Discarded {
    pub food_id: String,
    pub name: String,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolutionItem {
    pub food_id: String,
    pub name: String,
    pub role: Option<CulinaryRole>,
    /// Gramos en el estado del registro, sin redondear.
    pub grams: f64,
    pub locked: bool,
    pub prep_minutes: Option<u32>,
    pub cost: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Solution {
    pub rank: usize,
    pub status: GenStatus,
    pub items: Vec<SolutionItem>,
    /// Borrador listo para el constructor (cantidades, roles, bloqueos, objetivos y formato).
    pub draft: MealDraft,
    /// Cálculo del motor de la Fase 3 y desviaciones de los objetivos.
    pub evaluation: MealEvaluation,
    /// Suma de los minutos introducidos por el usuario; `prep_partial` si falta alguno.
    pub prep_minutes: Option<u32>,
    pub prep_partial: bool,
    /// Coste (€) con los precios introducidos; `cost_partial` si falta alguno. `None` = sin dato.
    pub cost: Option<f64>,
    pub cost_partial: bool,
    /// Valor del objetivo del modelo (menor = mejor). Solo para ordenar.
    pub score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationResult {
    pub status: GenStatus,
    pub solutions: Vec<Solution>,
    pub conflicts: Vec<Conflict>,
    pub discarded: Vec<Discarded>,
    pub notes: Vec<String>,
    pub solver: String,
    pub mode: Mode,
    pub weights: Weights,
}

/// Candidato con todo lo que el dominio necesita. Lo construye `db::generator_repo`.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub input: CandidateInput,
    pub food: crate::domain::engine::food::CalcFood,
    pub verdict: Verdict,
    pub role: Option<CulinaryRole>,
    pub price_per_kg: Option<f64>,
    pub prep_minutes: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pesos_por_modo_no_son_iguales() {
        let b = Weights::for_mode(Mode::Balanced);
        assert!(b.energy.below > b.carbohydrate.below);
        assert!(Weights::for_mode(Mode::HighProtein).protein.below > b.protein.below);
        assert!(Weights::for_mode(Mode::Budget).cost > b.cost);
        assert!(Weights::for_mode(Mode::Pantry).availability > b.availability);
        assert!(Weights::for_mode(Mode::MinIngredients).ingredient_count > b.ingredient_count);
    }

    #[test]
    fn validacion_basica() {
        let mut r: GenerationRequest = serde_json::from_value(serde_json::json!({
            "targets": [{ "metric": "energy_kcal", "value": 600, "level": "hard" }]
        }))
        .unwrap();
        assert_eq!((r.alternatives, r.min_difference), (5, 1));
        assert!(r.validate().is_ok());
        r.candidates.push(CandidateInput {
            food_id: "a".into(),
            min_g: Some(-1.0),
            max_g: None,
            locked_g: None,
            preferred: false,
            role: None,
        });
        assert!(r.validate().is_err());
        r.candidates.clear();
        r.targets.clear();
        assert!(r.validate().is_err());
    }

    #[test]
    fn limites_de_tiempo_y_tamano() {
        let mut r: GenerationRequest = serde_json::from_value(serde_json::json!({
            "targets": [{ "metric": "energy_kcal", "value": 600 }],
            "alternatives": 10,
            "timeLimitS": 5
        }))
        .unwrap();
        assert!(
            r.validate().is_err(),
            "10 × 5 s supera el presupuesto total"
        );
        r.time_limit_s = 2.0;
        assert!(r.validate().is_ok());
        r.excluded = vec!["x".repeat(MAX_ID_LEN + 1)];
        assert!(r.validate().is_err());
        r.excluded = vec!["a".into(); MAX_EXCLUDED + 1];
        assert!(r.validate().is_err());
    }
}
