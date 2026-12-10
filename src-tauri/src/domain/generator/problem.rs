//! Problema interno común al generador y a «Optimizar esta comida»: coeficientes sacados del motor,
//! construcción del MILP (normal y elástico), resolución con alternativas y verificación con el motor.
//!
//! Modelo (design.md, decisión 3): `x_i` cantidad (unidades de la plantilla de cantidad, g en el
//! generador) e `y_i ∈ {0,1}` uso. Objetivo = Σ pesos × desviación relativa + penalizaciones.
use crate::domain::builder::{
    actual, evaluate_targets, BuilderIngredient, MealDraft, MealEvaluation, MealTarget,
    PlateFormat, TargetMetric, TargetPriority,
};
use crate::domain::engine::food::{CalcFood, CulinaryRole};
use crate::domain::engine::ingredient::IngredientInput;
use crate::domain::engine::meal::{calculate_meal, FoodIndex, MealCalcInput};
use crate::domain::engine::quantity::QuantityInput;
use crate::error::AppResult;

use super::milp::{Cmp, LinearModel, MilpSolver, SolveStatus};
use super::model::{
    Conflict, GenStatus, GenTarget, Level, LimitWithLevel, Solution, SolutionItem, Weights,
    OPTIONAL_FACTOR,
};

pub const METRICS: [TargetMetric; 7] = [
    TargetMetric::EnergyKcal,
    TargetMetric::ProteinG,
    TargetMetric::CarbohydrateG,
    TargetMetric::FatG,
    TargetMetric::FiberG,
    TargetMetric::VegetablesG,
    TargetMetric::FruitG,
];

pub fn metric_index(m: TargetMetric) -> usize {
    METRICS.iter().position(|x| *x == m).unwrap_or(0)
}

pub fn metric_es(m: TargetMetric) -> &'static str {
    match m {
        TargetMetric::EnergyKcal => "Energía",
        TargetMetric::ProteinG => "Proteína",
        TargetMetric::CarbohydrateG => "Hidratos de carbono",
        TargetMetric::FatG => "Grasa",
        TargetMetric::FiberG => "Fibra",
        TargetMetric::VegetablesG => "Verdura",
        TargetMetric::FruitG => "Fruta",
    }
}

pub fn role_es(r: CulinaryRole) -> &'static str {
    match r {
        CulinaryRole::Carbohydrate => "hidratos (HC)",
        CulinaryRole::Protein => "proteína",
        CulinaryRole::Vegetable => "verdura",
        CulinaryRole::Fruit => "fruta",
        CulinaryRole::AddedFat => "grasa añadida",
        CulinaryRole::LegumeMixed => "legumbres/mixtos",
        CulinaryRole::Condiment => "condimento",
        CulinaryRole::Other => "otros",
    }
}

/// Coeficientes por unidad de cantidad y por ración, calculados por el motor de la Fase 3 (ingrediente solo a
/// 100 unidades / 100). `None` = el registro no tiene dato para esa métrica (nunca 0).
pub fn coefficients(
    food: &CalcFood,
    template: &QuantityInput,
    role: Option<CulinaryRole>,
    servings: f64,
) -> AppResult<[Option<f64>; 7]> {
    let mut q = template.clone();
    q.amount = 100.0;
    let input = MealCalcInput {
        servings,
        ingredients: vec![IngredientInput {
            food_id: food.id.clone(),
            quantity: q,
            role,
            allocation: vec![],
        }],
    };
    let index: FoodIndex = [(food.id.clone(), food.clone())].into_iter().collect();
    let r = calculate_meal(&input, &index)?;
    let mut out = [None; 7];
    for (k, m) in METRICS.iter().enumerate() {
        let (v, partial) = actual(&r, *m);
        out[k] = if partial { None } else { v.map(|v| v / 100.0) };
    }
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct Item {
    pub food_id: String,
    pub name: String,
    pub role: Option<CulinaryRole>,
    /// Forma de medir; `amount` lo pone el solver.
    pub template: QuantityInput,
    pub coef: [Option<f64>; 7],
    /// Bloqueado con esta cantidad.
    pub fixed: Option<f64>,
    pub min: f64,
    pub max: f64,
    pub user_min: bool,
    pub user_max: bool,
    /// Debe aparecer (optimizar comida existente).
    pub force: bool,
    /// Puntuación de preferencia 0–1 (Fase 5).
    pub pref: f64,
    /// Disponibilidad 0–1 (Fase 5; 1 = despensa o siempre en casa).
    pub avail: f64,
    /// €/unidad de cantidad.
    pub price_per_unit: Option<f64>,
    pub prep_minutes: Option<u32>,
    /// Por encima de esta cantidad se penaliza como excesiva.
    pub excess_threshold: f64,
}

#[derive(Debug, Clone)]
pub struct Problem {
    pub items: Vec<Item>,
    pub targets: Vec<GenTarget>,
    pub margin_pct: f64,
    pub max_ingredients: Option<usize>,
    pub structure: Vec<CulinaryRole>,
    pub max_prep: Option<LimitWithLevel>,
    pub max_cost: Option<LimitWithLevel>,
    pub weights: Weights,
    pub format: PlateFormat,
    pub time_limit_s: f64,
    /// Raciones de la comida: objetivos y coeficientes son por ración.
    pub servings: f64,
    pub index: FoodIndex,
}

/// Penalización por unidad relativa de holgura en el modelo elástico.
const BIG: f64 = 1_000.0;
/// Las restricciones duras de objetivos se estrechan este tanto por uno para que la tolerancia del
/// solver no deje la solución justo fuera del margen al verificarla con el motor.
const SHRINK: f64 = 1e-4;

#[derive(Debug, Clone)]
struct SlackInfo {
    var: usize,
    scale: f64,
    kind: &'static str,
    metric: Option<TargetMetric>,
    item: Option<usize>,
    unit: &'static str,
}

#[allow(clippy::too_many_arguments)]
fn add_slack(
    m: &mut LinearModel,
    slacks: &mut Vec<SlackInfo>,
    elastic: bool,
    scale: f64,
    kind: &'static str,
    metric: Option<TargetMetric>,
    item: Option<usize>,
    unit: &'static str,
) -> Option<usize> {
    if !elastic {
        return None;
    }
    let s = m.continuous(0.0, f64::INFINITY);
    let scale = scale.abs().max(1e-6);
    m.cost(s, BIG / scale);
    slacks.push(SlackInfo {
        var: s,
        scale,
        kind,
        metric,
        item,
        unit,
    });
    Some(s)
}

struct Built {
    model: LinearModel,
    x: Vec<usize>,
    y: Vec<usize>,
    slacks: Vec<SlackInfo>,
}

fn level_factor(l: Level) -> f64 {
    match l {
        Level::Optional => OPTIONAL_FACTOR,
        _ => 1.0,
    }
}

impl Problem {
    fn build(&self, cuts: &[Vec<usize>], min_difference: usize, elastic: bool) -> Built {
        let mut m = LinearModel::default();
        let w = &self.weights;
        let mut slacks: Vec<SlackInfo> = vec![];
        let mut x = vec![];
        let mut y = vec![];
        for (i, it) in self.items.iter().enumerate() {
            let upper = it.fixed.unwrap_or(it.max).max(it.max);
            let xi = m.continuous(0.0, if elastic { f64::INFINITY } else { upper });
            let yi = m.binary();
            x.push(xi);
            y.push(yi);
            if let Some(q) = it.fixed {
                m.row(vec![(yi, 1.0)], Cmp::Eq, 1.0);
                let mut t = vec![(xi, 1.0)];
                if let Some(s) = add_slack(
                    &mut m,
                    &mut slacks,
                    elastic,
                    q,
                    "locked",
                    None,
                    Some(i),
                    "g",
                ) {
                    let s2 = add_slack(
                        &mut m,
                        &mut slacks,
                        elastic,
                        q,
                        "locked",
                        None,
                        Some(i),
                        "g",
                    )
                    .unwrap_or(s);
                    t.push((s, 1.0));
                    t.push((s2, -1.0));
                }
                m.row(t, Cmp::Eq, q);
                continue;
            }
            if it.force {
                m.row(vec![(yi, 1.0)], Cmp::Eq, 1.0);
            }
            let mut up = vec![(xi, 1.0), (yi, -it.max)];
            if let Some(s) = add_slack(
                &mut m,
                &mut slacks,
                elastic,
                it.max,
                "max_quantity",
                None,
                Some(i),
                "g",
            ) {
                up.push((s, -1.0));
            }
            m.row(up, Cmp::Le, 0.0);
            let mut lo = vec![(xi, 1.0), (yi, -it.min)];
            if let Some(s) = add_slack(
                &mut m,
                &mut slacks,
                elastic,
                it.min,
                "min_quantity",
                None,
                Some(i),
                "g",
            ) {
                lo.push((s, 1.0));
            }
            m.row(lo, Cmp::Ge, 0.0);
            // Cantidad excesiva: e ≥ x − umbral.
            if w.excess_quantity > 0.0 && it.excess_threshold < it.max {
                let e = m.continuous(0.0, f64::INFINITY);
                m.row(vec![(e, 1.0), (xi, -1.0)], Cmp::Ge, -it.excess_threshold);
                m.cost(e, w.excess_quantity / 100.0);
            }
            m.cost(yi, w.ingredient_count);
            m.cost(yi, w.preference * (1.0 - it.pref));
            m.cost(yi, w.availability * (1.0 - it.avail));
            if let Some(p) = it.prep_minutes {
                m.cost(yi, w.prep_time * p as f64);
            }
            if let Some(c) = it.price_per_unit {
                m.cost(xi, w.cost * c);
            }
        }
        // Máximo de ingredientes.
        if let Some(n) = self.max_ingredients {
            let mut t: Vec<_> = y.iter().map(|&v| (v, 1.0)).collect();
            if let Some(s) = add_slack(
                &mut m,
                &mut slacks,
                elastic,
                1.0,
                "max_ingredients",
                None,
                None,
                "ingredientes",
            ) {
                t.push((s, -1.0));
            }
            m.row(t, Cmp::Le, n as f64);
        }
        // Estructura por roles y variedad.
        let mut roles: Vec<CulinaryRole> = self.items.iter().filter_map(|i| i.role).collect();
        roles.sort();
        roles.dedup();
        for r in &roles {
            let members: Vec<usize> = (0..self.items.len())
                .filter(|&i| self.items[i].role == Some(*r))
                .collect();
            if self.structure.contains(r) {
                let mut t: Vec<_> = members.iter().map(|&i| (y[i], 1.0)).collect();
                if let Some(s) = add_slack(
                    &mut m,
                    &mut slacks,
                    elastic,
                    1.0,
                    "structure",
                    None,
                    Some(members[0]),
                    "",
                ) {
                    t.push((s, 1.0));
                }
                m.row(t, Cmp::Ge, 1.0);
            }
            if w.variety > 0.0 && members.len() > 1 {
                let v = m.continuous(0.0, f64::INFINITY);
                let mut t = vec![(v, 1.0)];
                t.extend(members.iter().map(|&i| (y[i], -1.0)));
                m.row(t, Cmp::Ge, -1.0);
                m.cost(v, w.variety);
            }
        }
        // Objetivos nutricionales.
        for t in &self.targets {
            let k = metric_index(t.metric);
            let terms: Vec<(usize, f64)> = self
                .items
                .iter()
                .enumerate()
                .filter_map(|(i, it)| it.coef[k].map(|c| (x[i], c)))
                .collect();
            let dp = m.continuous(0.0, f64::INFINITY);
            let dm = m.continuous(0.0, f64::INFINITY);
            let mut row = terms.clone();
            row.push((dp, -1.0));
            row.push((dm, 1.0));
            m.row(row, Cmp::Eq, t.value);
            let mw = w.metric(t.metric);
            let f = level_factor(t.level);
            m.cost(dp, f * mw.above / t.value);
            m.cost(dm, f * mw.below / t.value);
            if t.level == Level::Hard {
                let (lo, hi) = self.hard_bounds(t.value);
                let mut r_lo = terms.clone();
                if let Some(s) = add_slack(
                    &mut m,
                    &mut slacks,
                    elastic,
                    t.value,
                    "target_min",
                    Some(t.metric),
                    None,
                    "",
                ) {
                    r_lo.push((s, 1.0));
                }
                m.row(r_lo, Cmp::Ge, lo);
                let mut r_hi = terms;
                if let Some(s) = add_slack(
                    &mut m,
                    &mut slacks,
                    elastic,
                    t.value,
                    "target_max",
                    Some(t.metric),
                    None,
                    "",
                ) {
                    r_hi.push((s, -1.0));
                }
                m.row(r_hi, Cmp::Le, hi);
            }
        }
        // Tiempo y coste máximos.
        let prep_terms: Vec<(usize, f64)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.prep_minutes.map(|p| (y[i], p as f64)))
            .collect();
        let cost_terms: Vec<(usize, f64)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.price_per_unit.map(|c| (x[i], c)))
            .collect();
        for (lim, terms, kind, unit) in [
            (&self.max_prep, prep_terms, "max_prep", "min"),
            (&self.max_cost, cost_terms, "max_cost", "€"),
        ] {
            let Some(l) = lim else { continue };
            if terms.is_empty() {
                continue;
            }
            let mut t = terms;
            if l.level == Level::Hard {
                if let Some(s) = add_slack(
                    &mut m,
                    &mut slacks,
                    elastic,
                    l.value,
                    kind,
                    None,
                    None,
                    unit,
                ) {
                    t.push((s, -1.0));
                }
                m.row(t, Cmp::Le, l.value);
            } else {
                // Exceso penalizado: e ≥ Σ − límite.
                let e = m.continuous(0.0, f64::INFINITY);
                t.push((e, -1.0));
                m.row(t, Cmp::Le, l.value);
                m.cost(e, 3.0 * level_factor(l.level) / l.value);
            }
        }
        // Diversidad: cada solución anterior S → Σ_{i∈S} y_i ≤ |S| − d.
        for s in cuts {
            if s.is_empty() {
                continue;
            }
            let d = min_difference.min(s.len()) as f64;
            m.row(
                s.iter().map(|&i| (y[i], 1.0)).collect(),
                Cmp::Le,
                s.len() as f64 - d,
            );
        }
        Built {
            model: m,
            x,
            y,
            slacks,
        }
    }

    pub fn hard_bounds(&self, value: f64) -> (f64, f64) {
        let m = self.margin_pct / 100.0;
        if m == 0.0 {
            return (value, value);
        }
        let eps = SHRINK * value;
        (value * (1.0 - m) + eps, value * (1.0 + m) - eps)
    }

    /// Borrador para el constructor con las cantidades dadas (solo ingredientes usados).
    pub fn draft(&self, amounts: &[(usize, f64)]) -> MealDraft {
        MealDraft {
            format: self.format,
            servings: self.servings,
            ingredients: amounts
                .iter()
                .map(|&(i, a)| {
                    let it = &self.items[i];
                    let mut q = it.template.clone();
                    q.amount = a;
                    BuilderIngredient {
                        food_id: it.food_id.clone(),
                        quantity: q,
                        role: it.role,
                        allocation: vec![],
                        locked: it.fixed.is_some(),
                    }
                })
                .collect(),
            targets: self
                .targets
                .iter()
                .map(|t| MealTarget {
                    metric: t.metric,
                    value: t.value,
                    priority: if t.level == Level::Hard {
                        TargetPriority::Mandatory
                    } else {
                        TargetPriority::Preference
                    },
                })
                .collect(),
            margin_pct: self.margin_pct,
        }
    }

    pub fn evaluate(&self, draft: &MealDraft) -> AppResult<MealEvaluation> {
        let result = calculate_meal(&draft.calc_input(), &self.index)?;
        let targets = evaluate_targets(&result, &draft.targets, draft.margin_pct)?;
        Ok(MealEvaluation {
            result,
            targets,
            adjustable: draft.adjustable(),
        })
    }

    /// Recalcula con el motor y comprueba que coincide con el modelo y cumple los obligatorios.
    fn verify(&self, used: &[(usize, f64)]) -> Result<(MealDraft, MealEvaluation), String> {
        let draft = self.draft(used);
        let ev = self
            .evaluate(&draft)
            .map_err(|e| format!("El motor no pudo calcular la solución: {e}"))?;
        for t in &self.targets {
            let k = metric_index(t.metric);
            let predicted: f64 = used
                .iter()
                .map(|&(i, a)| self.items[i].coef[k].unwrap_or(0.0) * a)
                .sum();
            let (real, _) = actual(&ev.result, t.metric);
            let Some(real) = real else {
                return Err(format!("{}: sin dato en el motor.", metric_es(t.metric)));
            };
            if (real - predicted).abs() > 1e-3 + 1e-6 * predicted.abs() {
                return Err(format!(
                    "{}: el modelo ({predicted:.3}) y el motor ({real:.3}) no coinciden.",
                    metric_es(t.metric)
                ));
            }
        }
        if ev.targets.mandatory_within < ev.targets.mandatory_total {
            return Err("Un objetivo obligatorio queda fuera del margen al verificarlo.".into());
        }
        Ok((draft, ev))
    }

    fn solution(
        &self,
        rank: usize,
        status: GenStatus,
        used: &[(usize, f64)],
        score: f64,
    ) -> Result<Solution, String> {
        let (draft, evaluation) = self.verify(used)?;
        let items: Vec<SolutionItem> = used
            .iter()
            .map(|&(i, a)| {
                let it = &self.items[i];
                SolutionItem {
                    food_id: it.food_id.clone(),
                    name: it.name.clone(),
                    role: it.role,
                    grams: a,
                    locked: it.fixed.is_some(),
                    prep_minutes: it.prep_minutes,
                    cost: it.price_per_unit.map(|p| p * a),
                }
            })
            .collect();
        let prep: Vec<Option<u32>> = items.iter().map(|i| i.prep_minutes).collect();
        let cost: Vec<Option<f64>> = items.iter().map(|i| i.cost).collect();
        let known_prep: Vec<u32> = prep.iter().flatten().copied().collect();
        let known_cost: Vec<f64> = cost.iter().flatten().copied().collect();
        Ok(Solution {
            rank,
            status,
            prep_minutes: (!known_prep.is_empty()).then(|| known_prep.iter().sum()),
            prep_partial: !known_prep.is_empty() && known_prep.len() < prep.len(),
            cost: (!known_cost.is_empty()).then(|| known_cost.iter().sum()),
            cost_partial: !known_cost.is_empty() && known_cost.len() < cost.len(),
            items,
            draft,
            evaluation,
            score,
        })
    }

    /// Diagnóstico con el modelo elástico: qué restricciones duras habría que relajar y cuánto.
    pub fn diagnose(&self, solver: &dyn MilpSolver) -> Vec<Conflict> {
        let b = self.build(&[], 1, true);
        let out = solver.solve(&b.model, self.time_limit_s.max(2.0));
        if out.values.is_empty() {
            return vec![Conflict {
                kind: "bounds".into(),
                message: "Las restricciones no se pueden cumplir a la vez y no se pudo aislar cuáles chocan.".into(),
                metric: None,
                food_id: None,
                slack: None,
                unit: None,
            }];
        }
        let mut conflicts = vec![];
        for s in &b.slacks {
            let v = out.values[s.var];
            if v <= 1e-6 * s.scale.max(1.0) + 1e-6 {
                continue;
            }
            let item = s.item.map(|i| &self.items[i]);
            let name = item.map(|i| i.name.as_str()).unwrap_or("");
            let unit = s.metric.map(|m| m.unit()).unwrap_or(s.unit).to_string();
            let message = match s.kind {
                "target_min" => {
                    let m = s.metric.unwrap_or(TargetMetric::EnergyKcal);
                    let t = self
                        .targets
                        .iter()
                        .find(|t| t.metric == m)
                        .map(|t| t.value)
                        .unwrap_or(0.0);
                    format!(
                        "{}: faltan {v:.1} {unit} para llegar al mínimo obligatorio ({:.1} {unit}) con el resto de restricciones.",
                        metric_es(m),
                        self.hard_bounds(t).0
                    )
                }
                "target_max" => {
                    let m = s.metric.unwrap_or(TargetMetric::EnergyKcal);
                    let t = self
                        .targets
                        .iter()
                        .find(|t| t.metric == m)
                        .map(|t| t.value)
                        .unwrap_or(0.0);
                    format!(
                        "{}: sobran {v:.1} {unit} sobre el máximo obligatorio ({:.1} {unit}) con el resto de restricciones.",
                        metric_es(m),
                        self.hard_bounds(t).1
                    )
                }
                "locked" => format!(
                    "Ingrediente bloqueado «{name}»: habría que cambiar su cantidad en {v:.1} g."
                ),
                "max_quantity" => {
                    let mx = item.map(|i| i.max).unwrap_or(0.0);
                    let src = if item.is_some_and(|i| i.user_max) {
                        "su máximo"
                    } else {
                        "el máximo por defecto"
                    };
                    format!("«{name}»: haría falta superar {src} de {mx:.0} g en {v:.1} g.")
                }
                "min_quantity" => {
                    let mn = item.map(|i| i.min).unwrap_or(0.0);
                    let src = if item.is_some_and(|i| i.user_min) {
                        "su mínimo"
                    } else {
                        "el mínimo por defecto"
                    };
                    format!("«{name}»: haría falta bajar de {src} de {mn:.0} g en {v:.1} g.")
                }
                "max_ingredients" => format!(
                    "Harían falta {:.0} ingredientes más que el máximo ({}).",
                    v.ceil(),
                    self.max_ingredients.unwrap_or(0)
                ),
                "structure" => format!(
                    "No se puede incluir {} sin incumplir otra restricción.",
                    item.and_then(|i| i.role)
                        .map(role_es)
                        .unwrap_or("el rol pedido")
                ),
                "max_prep" => format!("Haría falta superar el tiempo máximo en {v:.0} min."),
                "max_cost" => format!("Haría falta superar el coste máximo en {v:.2} €."),
                _ => format!("Restricción en conflicto ({v:.2})."),
            };
            conflicts.push(Conflict {
                kind: s.kind.into(),
                message,
                metric: s.metric,
                food_id: item.map(|i| i.food_id.clone()),
                slack: Some(v),
                unit: Some(unit),
            });
        }
        if conflicts.is_empty() {
            conflicts.push(Conflict {
                kind: "bounds".into(),
                message: "El solver no encontró solución, pero el diagnóstico no aisló ninguna restricción: trátalo como resultado no fiable.".into(),
                metric: None,
                food_id: None,
                slack: None,
                unit: None,
            });
        }
        conflicts
    }

    /// Resuelve hasta `n` soluciones distintas. Devuelve (estado, soluciones, conflictos, notas).
    pub fn solve_all(
        &self,
        solver: &dyn MilpSolver,
        n: usize,
        min_difference: usize,
    ) -> (GenStatus, Vec<Solution>, Vec<Conflict>, Vec<String>) {
        let mut cuts: Vec<Vec<usize>> = vec![];
        let mut solutions: Vec<Solution> = vec![];
        let mut notes: Vec<String> = vec![];
        let mut first_status: Option<GenStatus> = None;
        let mut attempts = 0;
        while solutions.len() < n && attempts < n + 3 {
            attempts += 1;
            let b = self.build(&cuts, min_difference, false);
            let out = solver.solve(&b.model, self.time_limit_s);
            let status = match &out.status {
                SolveStatus::Optimal => GenStatus::Optimal,
                SolveStatus::Stopped => GenStatus::Feasible,
                SolveStatus::Infeasible => {
                    if solutions.is_empty() {
                        return (GenStatus::Infeasible, vec![], self.diagnose(solver), notes);
                    }
                    notes.push(format!(
                        "Solo hay {} combinaciones distintas que cumplan las restricciones.",
                        solutions.len()
                    ));
                    break;
                }
                SolveStatus::Unbounded | SolveStatus::Error(_) => {
                    let msg = match &out.status {
                        SolveStatus::Error(e) => e.clone(),
                        _ => "modelo no acotado".into(),
                    };
                    if solutions.is_empty() {
                        notes.push(format!("El solver no dio una solución fiable: {msg}"));
                        return (GenStatus::Unreliable, vec![], vec![], notes);
                    }
                    notes.push(format!("Búsqueda de alternativas detenida: {msg}"));
                    break;
                }
            };
            let used: Vec<(usize, f64)> = (0..self.items.len())
                .filter(|&i| out.values[b.y[i]] > 0.5)
                .map(|i| (i, out.values[b.x[i]].max(0.0)))
                .collect();
            let score: f64 = b
                .model
                .objective
                .iter()
                .map(|&(v, c)| c * out.values[v])
                .sum();
            cuts.push(
                used.iter()
                    .map(|&(i, _)| i)
                    .filter(|&i| self.items[i].fixed.is_none())
                    .collect(),
            );
            match self.solution(solutions.len() + 1, status, &used, score) {
                Ok(s) => {
                    first_status.get_or_insert(status);
                    solutions.push(s);
                }
                Err(e) => {
                    notes.push(format!(
                        "Solución descartada por no superar la verificación con el motor: {e}"
                    ));
                    if solutions.is_empty() && cuts.last().is_some_and(|c| c.is_empty()) {
                        return (GenStatus::Unreliable, vec![], vec![], notes);
                    }
                }
            }
            if cuts.last().is_some_and(|c| c.is_empty()) {
                if n > 1 && !solutions.is_empty() {
                    notes.push(
                        "Todos los ingredientes están bloqueados: solo hay una combinación.".into(),
                    );
                }
                break;
            }
        }
        if solutions.is_empty() {
            return (GenStatus::Unreliable, vec![], vec![], notes);
        }
        if solutions.len() < n && !notes.iter().any(|x| x.starts_with("Solo hay")) && n > 1 {
            notes.push(format!(
                "Se encontraron {} de {n} alternativas.",
                solutions.len()
            ));
        }
        (
            first_status.unwrap_or(GenStatus::Feasible),
            solutions,
            vec![],
            notes,
        )
    }
}
