//! «Optimizar esta comida»: convierte el borrador del constructor y una acción en un problema MILP y
//! devuelve una PROPUESTA con antes/después calculados por el motor. No aplica nada: la UI la muestra
//! y el usuario decide.
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::domain::builder::{actual, MealDraft, MealEvaluation, TargetMetric, TargetPriority};
use crate::domain::engine::quantity::{QuantityInput, QuantityUnit};
use crate::domain::preferences::ranking::{availability_score, level_score};
use crate::error::{AppError, AppResult};

use super::generate::{precheck, role_defaults, NOTE_CRITERIA};
use super::milp::MilpSolver;
use super::model::{Candidate, Conflict, GenStatus, GenTarget, Level, Mode, Weights};
use super::problem::{coefficients, metric_es, metric_index, Item, Problem};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OptimizeAction {
    /// Ajusta las cantidades no bloqueadas hacia los objetivos.
    Rebalance,
    /// Reduce un ingrediente (por defecto un 10 %, criterio FOOD OS; `value` = gramos menos).
    Reduce { position: usize },
    /// Aumenta un ingrediente (por defecto un 10 %, criterio FOOD OS; `value` = gramos más).
    Increase { position: usize },
    /// Sustituye un ingrediente por otro permitido y reajusta.
    #[serde(rename_all = "camelCase")]
    Replace { position: usize, food_id: String },
    /// Sube la fibra (`value` = g/ración; por defecto la actual + 5 g, criterio FOOD OS).
    AddFiber,
    /// Sube la proteína (`value` = g/ración; por defecto la actual + 10 g, criterio FOOD OS).
    IncreaseProtein,
    /// Baja la energía (`value` = kcal/ración, obligatorio dentro del margen; por defecto −15 %,
    /// criterio FOOD OS).
    ReduceEnergy,
    /// Nuevo reparto de la energía de macros (% que suman 100).
    #[serde(rename_all = "camelCase")]
    SetMacros {
        protein_pct: f64,
        carbohydrate_pct: f64,
        fat_pct: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeRequest {
    pub draft: MealDraft,
    pub action: OptimizeAction,
    #[serde(default)]
    pub value: Option<f64>,
    /// Alimentos que el optimizador puede añadir (no obligatorios).
    #[serde(default)]
    pub extra_food_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Unchanged,
    Increased,
    Reduced,
    Replaced,
    Added,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuantityChange {
    /// Posición en el borrador propuesto.
    pub position: usize,
    pub food_id: String,
    pub name: String,
    pub previous_food_id: Option<String>,
    pub before: Option<f64>,
    pub after: f64,
    pub unit: QuantityUnit,
    pub locked: bool,
    pub kind: ChangeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizationPreview {
    pub status: GenStatus,
    pub before: MealEvaluation,
    pub after: Option<MealEvaluation>,
    pub proposed: Option<MealDraft>,
    pub changes: Vec<QuantityChange>,
    pub conflicts: Vec<Conflict>,
    pub notes: Vec<String>,
    pub solver: String,
}

/// Solo se optimizan cantidades en gramos (cualquier forma de medir). Raciones y ml quedan fijas.
fn optimizable(q: &QuantityInput) -> bool {
    q.unit == QuantityUnit::G
}

fn position_ok(d: &MealDraft, p: usize) -> AppResult<()> {
    let ing = d
        .ingredients
        .get(p)
        .ok_or_else(|| AppError::validation("action.position", "Ingrediente no encontrado."))?;
    if ing.locked {
        return Err(AppError::validation(
            "action.position",
            "El ingrediente está bloqueado: desbloquéalo para cambiarlo.",
        ));
    }
    if !optimizable(&ing.quantity) {
        return Err(AppError::validation(
            "action.position",
            "Solo se pueden ajustar ingredientes medidos en gramos.",
        ));
    }
    Ok(())
}

pub fn validate(req: &OptimizeRequest) -> AppResult<()> {
    req.draft.validate()?;
    crate::domain::builder::model::require_ingredients(&req.draft)?;
    if req
        .value
        .is_some_and(|v| !v.is_finite() || v <= 0.0 || v > 100_000.0)
    {
        return Err(AppError::validation("value", "Valor no válido."));
    }
    for (k, id) in req.extra_food_ids.iter().enumerate() {
        super::model::check_id(&format!("extraFoodIds.{k}"), id)?;
    }
    if req.extra_food_ids.len() > 10 {
        return Err(AppError::validation(
            "extraFoodIds",
            "Como máximo 10 alimentos extra.",
        ));
    }
    match &req.action {
        OptimizeAction::Reduce { position } | OptimizeAction::Increase { position } => {
            position_ok(&req.draft, *position)?
        }
        OptimizeAction::Replace { position, food_id } => {
            position_ok(&req.draft, *position)?;
            super::model::check_id("action.foodId", food_id)?;
        }
        OptimizeAction::SetMacros {
            protein_pct,
            carbohydrate_pct,
            fat_pct,
        } => {
            let all = [*protein_pct, *carbohydrate_pct, *fat_pct];
            if all.iter().any(|p| !p.is_finite() || *p < 0.0 || *p > 100.0)
                || ((all.iter().sum::<f64>()) - 100.0).abs() > 1.0
            {
                return Err(AppError::validation(
                    "action",
                    "Los porcentajes deben sumar 100.",
                ));
            }
        }
        _ => {}
    }
    Ok(())
}

fn upsert(targets: &mut Vec<GenTarget>, metric: TargetMetric, value: f64, level: Level) {
    if let Some(t) = targets.iter_mut().find(|t| t.metric == metric) {
        t.value = value;
        if level == Level::Hard {
            t.level = Level::Hard;
        }
    } else {
        targets.push(GenTarget {
            metric,
            value,
            level,
        });
    }
}

/// Métricas que la propia acción persigue (su dato es imprescindible).
fn action_metrics(action: &OptimizeAction) -> Vec<TargetMetric> {
    match action {
        OptimizeAction::AddFiber => vec![TargetMetric::FiberG],
        OptimizeAction::IncreaseProtein => vec![TargetMetric::ProteinG],
        OptimizeAction::ReduceEnergy => vec![TargetMetric::EnergyKcal],
        OptimizeAction::SetMacros { .. } => vec![
            TargetMetric::ProteinG,
            TargetMetric::CarbohydrateG,
            TargetMetric::FatG,
        ],
        _ => vec![],
    }
}

/// `foods`: candidato de cada alimento del borrador, del sustituto y de los extra.
pub fn optimize(
    req: &OptimizeRequest,
    foods: &HashMap<String, Candidate>,
    solver: &dyn MilpSolver,
) -> AppResult<OptimizationPreview> {
    validate(req)?;
    let d = &req.draft;
    let index = foods
        .values()
        .map(|c| (c.food.id.clone(), c.food.clone()))
        .collect();
    let mut problem = Problem {
        items: vec![],
        targets: vec![],
        margin_pct: d.margin_pct,
        max_ingredients: None,
        structure: vec![],
        max_prep: None,
        max_cost: None,
        weights: Weights::for_mode(Mode::Balanced),
        format: d.format,
        time_limit_s: 2.0,
        servings: d.servings,
        index,
    };
    let before = problem.evaluate(d)?;
    let current = |m: TargetMetric| actual(&before.result, m).0;
    let mut notes = vec![NOTE_CRITERIA.to_string()];

    // Objetivos: los del borrador y el de la acción.
    let mut targets: Vec<GenTarget> = d
        .targets
        .iter()
        .map(|t| GenTarget {
            metric: t.metric,
            value: t.value,
            level: if t.priority == TargetPriority::Mandatory {
                Level::Hard
            } else {
                Level::Preferred
            },
        })
        .collect();
    let keep = |targets: &mut Vec<GenTarget>, m: TargetMetric| {
        if !targets.iter().any(|t| t.metric == m) {
            if let Some(v) = current(m).filter(|v| *v > 0.0) {
                targets.push(GenTarget {
                    metric: m,
                    value: v,
                    level: Level::Preferred,
                });
            }
        }
    };
    let need = |m: TargetMetric| {
        current(m).ok_or_else(|| {
            AppError::validation(
                "action",
                format!(
                    "La comida no tiene dato de {}.",
                    metric_es(m).to_lowercase()
                ),
            )
        })
    };
    match &req.action {
        OptimizeAction::AddFiber => {
            let v = req.value.unwrap_or(need(TargetMetric::FiberG)? + 5.0);
            upsert(&mut targets, TargetMetric::FiberG, v, Level::Preferred);
            keep(&mut targets, TargetMetric::EnergyKcal);
            problem.weights = Weights::for_mode(Mode::HighFiber);
        }
        OptimizeAction::IncreaseProtein => {
            let v = req.value.unwrap_or(need(TargetMetric::ProteinG)? + 10.0);
            upsert(&mut targets, TargetMetric::ProteinG, v, Level::Preferred);
            keep(&mut targets, TargetMetric::EnergyKcal);
            problem.weights = Weights::for_mode(Mode::HighProtein);
        }
        OptimizeAction::ReduceEnergy => {
            let v = req.value.unwrap_or(need(TargetMetric::EnergyKcal)? * 0.85);
            upsert(&mut targets, TargetMetric::EnergyKcal, v, Level::Hard);
            keep(&mut targets, TargetMetric::ProteinG);
        }
        OptimizeAction::SetMacros {
            protein_pct,
            carbohydrate_pct,
            fat_pct,
        } => {
            let e = targets
                .iter()
                .find(|t| t.metric == TargetMetric::EnergyKcal)
                .map(|t| t.value)
                .map(Ok)
                .unwrap_or_else(|| need(TargetMetric::EnergyKcal))?;
            let f = before.result.energy.factors;
            for (m, pct, k) in [
                (TargetMetric::ProteinG, protein_pct, f.protein),
                (
                    TargetMetric::CarbohydrateG,
                    carbohydrate_pct,
                    f.carbohydrate,
                ),
                (TargetMetric::FatG, fat_pct, f.fat),
            ] {
                if *pct > 0.0 {
                    upsert(&mut targets, m, e * pct / 100.0 / k, Level::Preferred);
                }
            }
            keep(&mut targets, TargetMetric::EnergyKcal);
            notes.push(format!(
                "Reparto pedido con factores {}/{}/{} kcal/g; no existe un reparto óptimo universal.",
                f.protein, f.carbohydrate, f.fat
            ));
        }
        _ => {}
    }
    if targets.is_empty() {
        return Err(AppError::validation(
            "targets",
            "Añade objetivos a la comida para poder optimizarla.",
        ));
    }
    problem.targets = targets;

    // Ítems: uno por ingrediente del borrador (todos se conservan) + extra opcionales.
    let mut item_food: Vec<String> = vec![];
    let mut previous: Vec<Option<String>> = vec![];
    let mut unreliable: Vec<Conflict> = vec![];
    for (k, ing) in d.ingredients.iter().enumerate() {
        let mut food_id = ing.food_id.clone();
        let mut prev = None;
        let mut quantity = ing.quantity.clone();
        if let OptimizeAction::Replace {
            position,
            food_id: new,
        } = &req.action
        {
            if *position == k {
                prev = Some(food_id.clone());
                food_id = new.clone();
                quantity = QuantityInput::grams(quantity.amount);
            }
        }
        let c = foods
            .get(&food_id)
            .ok_or_else(|| AppError::validation("foodId", "Alimento desconocido."))?;
        if prev.is_some() && !c.verdict.allowed {
            let why: Vec<String> = c.verdict.blocks.iter().map(|b| b.message.clone()).collect();
            return Ok(OptimizationPreview {
                status: GenStatus::Infeasible,
                before,
                after: None,
                proposed: None,
                changes: vec![],
                conflicts: vec![Conflict {
                    kind: "excluded".into(),
                    message: format!("«{}» no está permitido: {}.", c.food.name, why.join("; ")),
                    metric: None,
                    food_id: Some(food_id),
                    slack: None,
                    unit: None,
                }],
                notes,
                solver: solver.name().into(),
            });
        }
        let role = ing.role.or(c.role);
        let fixed = ing.locked || !optimizable(&quantity);
        let coef = coefficients(&c.food, &quantity, role, d.servings)?;
        for t in &problem.targets {
            if coef[metric_index(t.metric)].is_none() {
                unreliable.push(Conflict {
                    kind: "missing_data".into(),
                    message: format!(
                        "«{}» no tiene dato de {}: no se puede optimizar de forma fiable.",
                        c.food.name,
                        metric_es(t.metric).to_lowercase()
                    ),
                    metric: Some(t.metric),
                    food_id: Some(food_id.clone()),
                    slack: None,
                    unit: None,
                });
            }
        }
        let (dmin, dmax, thr) = role_defaults(role);
        let a = quantity.amount;
        let (mut min, mut max) = (dmin.min(a), dmax.max(a));
        match &req.action {
            OptimizeAction::Reduce { position } if *position == k => {
                max = req.value.map(|v| a - v).unwrap_or(a * 0.9).max(0.0);
                min = min.min(max);
            }
            OptimizeAction::Increase { position } if *position == k => {
                min = req.value.map(|v| a + v).unwrap_or(a * 1.1);
                max = max.max(min);
            }
            _ => {}
        }
        problem.items.push(Item {
            food_id: food_id.clone(),
            name: c.food.name.clone(),
            role,
            template: quantity.clone(),
            coef,
            fixed: fixed.then_some(a),
            min,
            max,
            user_min: false,
            user_max: false,
            force: true,
            pref: level_score(c.verdict.level),
            avail: availability_score(&c.verdict),
            price_per_unit: c.price_per_kg.map(|p| p / 1000.0),
            prep_minutes: c.prep_minutes,
            excess_threshold: thr.max(a).min(max),
        });
        item_food.push(food_id);
        previous.push(prev);
    }
    // Un objetivo que no es obligatorio ni el de la acción y al que le falta el dato en algún
    // ingrediente no se puede evaluar: se deja fuera (avisando) en vez de bloquear toda la
    // optimización. Nunca se cuenta el dato ausente como 0.
    let action_metrics = action_metrics(&req.action);
    let mut dropped: Vec<TargetMetric> = vec![];
    for t in &problem.targets {
        if t.level != Level::Hard && !action_metrics.contains(&t.metric) {
            let names: Vec<String> = unreliable
                .iter()
                .filter(|c| c.metric == Some(t.metric))
                .filter_map(|c| c.food_id.as_ref())
                .filter_map(|id| foods.get(id).map(|c| format!("«{}»", c.food.name)))
                .collect();
            if !names.is_empty() {
                dropped.push(t.metric);
                notes.push(format!(
                    "No se ha tenido en cuenta {} (preferencia): {} sin dato.",
                    metric_es(t.metric).to_lowercase(),
                    names.join(", ")
                ));
            }
        }
    }
    if !dropped.is_empty() {
        problem.targets.retain(|t| !dropped.contains(&t.metric));
        unreliable.retain(|c| !c.metric.is_some_and(|m| dropped.contains(&m)));
        if problem.targets.is_empty() {
            return Err(AppError::validation(
                "targets",
                "Ningún objetivo de la comida tiene datos en todos sus ingredientes.",
            ));
        }
    }
    if !unreliable.is_empty() {
        return Ok(OptimizationPreview {
            status: GenStatus::Unreliable,
            before,
            after: None,
            proposed: None,
            changes: vec![],
            conflicts: unreliable,
            notes,
            solver: solver.name().into(),
        });
    }
    for id in &req.extra_food_ids {
        if item_food.contains(id) {
            continue;
        }
        let Some(c) = foods.get(id) else { continue };
        if !c.verdict.allowed {
            notes.push(format!("«{}» no se usa: no está permitido.", c.food.name));
            continue;
        }
        let role = c.role;
        let q = QuantityInput::grams(1.0);
        let Ok(coef) = coefficients(&c.food, &q, role, d.servings) else {
            continue;
        };
        if problem
            .targets
            .iter()
            .any(|t| coef[metric_index(t.metric)].is_none())
        {
            notes.push(format!("«{}» no se usa: le faltan datos.", c.food.name));
            continue;
        }
        let (min, max, thr) = role_defaults(role);
        problem.items.push(Item {
            food_id: id.clone(),
            name: c.food.name.clone(),
            role,
            template: q,
            coef,
            fixed: None,
            min,
            max,
            user_min: false,
            user_max: false,
            force: false,
            pref: level_score(c.verdict.level),
            avail: availability_score(&c.verdict),
            price_per_unit: c.price_per_kg.map(|p| p / 1000.0),
            prep_minutes: c.prep_minutes,
            excess_threshold: thr,
        });
        item_food.push(id.clone());
    }

    let fail = |status, conflicts, notes| OptimizationPreview {
        status,
        before: before.clone(),
        after: None,
        proposed: None,
        changes: vec![],
        conflicts,
        notes,
        solver: solver.name().into(),
    };
    let pre = precheck(&problem);
    if !pre.is_empty() {
        return Ok(fail(GenStatus::Infeasible, pre, notes));
    }
    let (status, solutions, conflicts, more) = problem.solve_all(solver, 1, 1);
    notes.extend(more);
    let Some(sol) = solutions.into_iter().next() else {
        return Ok(fail(status, conflicts, notes));
    };

    // Propuesta: el borrador original con las cantidades nuevas (conserva rol, reparto y bloqueos).
    let mut proposed = d.clone();
    let mut changes = vec![];
    let amount_of = |id: &str| sol.items.iter().find(|i| i.food_id == id).map(|i| i.grams);
    for (k, ing) in proposed.ingredients.iter_mut().enumerate() {
        let id = item_food[k].clone();
        let after = amount_of(&id).unwrap_or(ing.quantity.amount);
        let before_amount = ing.quantity.amount;
        if let Some(prev) = &previous[k] {
            ing.food_id = id.clone();
            ing.quantity = QuantityInput::grams(after);
            ing.role = problem.items[k].role;
            let _ = prev;
        } else if !ing.locked {
            ing.quantity.amount = after;
        }
        let kind = if previous[k].is_some() {
            ChangeKind::Replaced
        } else if (after - before_amount).abs() < 1e-6 {
            ChangeKind::Unchanged
        } else if after > before_amount {
            ChangeKind::Increased
        } else {
            ChangeKind::Reduced
        };
        changes.push(QuantityChange {
            position: k,
            food_id: id,
            name: problem.items[k].name.clone(),
            previous_food_id: previous[k].clone(),
            before: Some(before_amount),
            after: ing.quantity.amount,
            unit: ing.quantity.unit,
            locked: ing.locked,
            kind,
        });
    }
    for it in sol.items.iter().filter(|i| {
        !d.ingredients
            .iter()
            .enumerate()
            .any(|(k, _)| item_food[k] == i.food_id)
    }) {
        proposed
            .ingredients
            .push(crate::domain::builder::BuilderIngredient {
                food_id: it.food_id.clone(),
                quantity: QuantityInput::grams(it.grams),
                role: it.role,
                allocation: vec![],
                locked: false,
            });
        changes.push(QuantityChange {
            position: proposed.ingredients.len() - 1,
            food_id: it.food_id.clone(),
            name: it.name.clone(),
            previous_food_id: None,
            before: None,
            after: it.grams,
            unit: QuantityUnit::G,
            locked: false,
            kind: ChangeKind::Added,
        });
    }
    proposed.targets = problem.draft(&[]).targets;
    let after = problem.evaluate(&proposed)?;
    Ok(OptimizationPreview {
        status,
        before,
        after: Some(after),
        proposed: Some(proposed),
        changes,
        conflicts: vec![],
        notes,
        solver: solver.name().into(),
    })
}
