//! Generador: de la petición y los candidatos (ya con veredicto de preferencias) al problema MILP,
//! comprobaciones previas de factibilidad y resolución con alternativas.
use std::collections::HashSet;

use crate::domain::builder::TargetMetric;
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::preferences::ranking::{availability_score, level_score};
use crate::domain::preferences::Availability;

use super::milp::MilpSolver;
use super::model::{
    Candidate, Conflict, Discarded, GenStatus, GenerationRequest, GenerationResult, Level,
};
use super::problem::{coefficients, metric_es, metric_index, role_es, Item, Problem};

/// (mínimo si se usa, máximo, umbral de cantidad excesiva) en g por rol. *Criterio FOOD OS*.
pub fn role_defaults(role: Option<CulinaryRole>) -> (f64, f64, f64) {
    match role {
        Some(CulinaryRole::AddedFat) => (3.0, 40.0, 15.0),
        Some(CulinaryRole::Condiment) => (2.0, 30.0, 15.0),
        Some(CulinaryRole::Vegetable) => (30.0, 500.0, 300.0),
        Some(CulinaryRole::Fruit) => (30.0, 400.0, 250.0),
        Some(CulinaryRole::Carbohydrate)
        | Some(CulinaryRole::Protein)
        | Some(CulinaryRole::LegumeMixed) => (20.0, 400.0, 250.0),
        Some(CulinaryRole::Other) | None => (10.0, 300.0, 200.0),
    }
}

pub const NOTE_CRITERIA: &str = "Pesos, márgenes y cantidades por defecto son criterio de FOOD OS, no una recomendación científica. Los valores nutricionales son los del motor de cálculo con los registros de la base de alimentos.";
pub const NOTE_STATE: &str =
    "Las cantidades se refieren al estado del registro (p. ej., arroz crudo o pollo asado).";

fn conflict(kind: &str, message: String) -> Conflict {
    Conflict {
        kind: kind.into(),
        message,
        metric: None,
        food_id: None,
        slack: None,
        unit: None,
    }
}

pub fn result(
    req: &GenerationRequest,
    status: GenStatus,
    conflicts: Vec<Conflict>,
    discarded: Vec<Discarded>,
    notes: Vec<String>,
    solver: &dyn MilpSolver,
) -> GenerationResult {
    GenerationResult {
        status,
        solutions: vec![],
        conflicts,
        discarded,
        notes,
        solver: solver.name().into(),
        mode: req.mode,
        weights: req.weights(),
    }
}

/// Convierte candidatos en ítems del modelo. Las exclusiones estrictas y alergias se aplican AQUÍ,
/// antes del modelo: un alimento no permitido nunca es variable, así que no se puede relajar.
pub fn build_items(
    req: &GenerationRequest,
    candidates: &[Candidate],
    servings: f64,
) -> (Vec<Item>, Vec<Conflict>, Vec<Discarded>, bool) {
    let excluded: HashSet<&str> = req.excluded.iter().map(String::as_str).collect();
    let mut items = vec![];
    let mut conflicts = vec![];
    let mut discarded = vec![];
    let mut unreliable = false;
    let mut seen = HashSet::new();
    for c in candidates {
        let f = &c.food;
        let locked = c.input.locked_g;
        if !seen.insert(f.id.clone()) {
            conflicts.push(Conflict {
                food_id: Some(f.id.clone()),
                ..conflict("bounds", format!("«{}» aparece dos veces.", f.name))
            });
            continue;
        }
        let mut reasons: Vec<String> = vec![];
        if excluded.contains(f.id.as_str()) {
            reasons.push("Excluido para esta generación".into());
        }
        if !c.verdict.allowed {
            reasons.extend(c.verdict.blocks.iter().map(|b| b.message.clone()));
            if reasons.is_empty() {
                reasons.push("No permitido por tus exclusiones".into());
            }
        }
        if !reasons.is_empty() {
            if locked.is_some() {
                conflicts.push(Conflict {
                    food_id: Some(f.id.clone()),
                    ..conflict(
                        "excluded",
                        format!(
                            "El ingrediente bloqueado «{}» no está permitido: {}. Las exclusiones estrictas nunca se relajan.",
                            f.name,
                            reasons.join("; ")
                        ),
                    )
                });
            }
            discarded.push(Discarded {
                food_id: f.id.clone(),
                name: f.name.clone(),
                reasons,
            });
            continue;
        }
        if locked.is_none() && c.verdict.availability == Some(Availability::Unavailable) {
            discarded.push(Discarded {
                food_id: f.id.clone(),
                name: f.name.clone(),
                reasons: vec!["Temporalmente no disponible".into()],
            });
            continue;
        }
        let role = c.input.role.or(c.role);
        let template = QuantityInput::grams(1.0);
        let coef = match coefficients(f, &template, role, servings) {
            Ok(c) => c,
            Err(e) => {
                if locked.is_some() {
                    unreliable = true;
                }
                discarded.push(Discarded {
                    food_id: f.id.clone(),
                    name: f.name.clone(),
                    reasons: vec![format!("El motor no puede calcularlo: {e}")],
                });
                continue;
            }
        };
        let missing: Vec<TargetMetric> = req
            .targets
            .iter()
            .map(|t| t.metric)
            .filter(|m| coef[metric_index(*m)].is_none())
            .collect();
        if !missing.is_empty() {
            let names: Vec<&str> = missing.iter().map(|m| metric_es(*m)).collect();
            if locked.is_some() {
                unreliable = true;
                conflicts.push(Conflict {
                    food_id: Some(f.id.clone()),
                    metric: missing.first().copied(),
                    ..conflict(
                        "missing_data",
                        format!(
                            "El ingrediente bloqueado «{}» no tiene dato de {}: no se puede calcular un resultado fiable.",
                            f.name,
                            names.join(", ")
                        ),
                    )
                });
            }
            discarded.push(Discarded {
                food_id: f.id.clone(),
                name: f.name.clone(),
                reasons: vec![format!("Sin dato de {}", names.join(", "))],
            });
            continue;
        }
        let (dmin, dmax, thr) = role_defaults(role);
        let max = c
            .input
            .max_g
            .unwrap_or(dmax.max(c.input.min_g.unwrap_or(0.0)));
        let min = c.input.min_g.unwrap_or(dmin.min(max));
        let mut pref = level_score(c.verdict.level);
        if c.input.preferred {
            pref = 1.0;
        }
        items.push(Item {
            food_id: f.id.clone(),
            name: f.name.clone(),
            role,
            template,
            coef,
            fixed: locked,
            min,
            max,
            user_min: c.input.min_g.is_some(),
            user_max: c.input.max_g.is_some(),
            force: false,
            pref,
            avail: availability_score(&c.verdict),
            price_per_unit: c.price_per_kg.map(|p| p / 1000.0),
            prep_minutes: c.prep_minutes,
            excess_threshold: thr.min(max),
        });
    }
    (items, conflicts, discarded, unreliable)
}

/// Comprobaciones deterministas antes del solver: devuelven conflictos explicados.
pub fn precheck(p: &Problem) -> Vec<Conflict> {
    let mut out = vec![];
    for it in &p.items {
        if it.fixed.is_none() && it.min > it.max {
            out.push(Conflict {
                food_id: Some(it.food_id.clone()),
                ..conflict(
                    "bounds",
                    format!(
                        "«{}»: el mínimo ({:.0} g) es mayor que el máximo ({:.0} g).",
                        it.name, it.min, it.max
                    ),
                )
            });
        }
    }
    let locked = p
        .items
        .iter()
        .filter(|i| i.fixed.is_some() || i.force)
        .count();
    if let Some(n) = p.max_ingredients {
        if locked > n {
            out.push(conflict(
                "max_ingredients",
                format!("Hay {locked} ingredientes fijos y el máximo es {n}."),
            ));
        }
    }
    if p.items.is_empty() {
        out.push(conflict(
            "no_candidates",
            "No queda ningún ingrediente permitido con datos para los objetivos pedidos.".into(),
        ));
        return out;
    }
    for r in &p.structure {
        if !p.items.iter().any(|i| i.role == Some(*r)) {
            out.push(conflict(
                "no_candidates",
                format!("Sin candidatos permitidos para {}.", role_es(*r)),
            ));
        }
    }
    if let Some(n) = p.max_ingredients {
        if p.structure.len() > n {
            out.push(conflict(
                "structure",
                format!(
                    "La estructura pide {} roles y el máximo de ingredientes es {n}.",
                    p.structure.len()
                ),
            ));
        }
    }
    // Cotas de cada objetivo obligatorio con las cantidades extremas posibles.
    for t in p.targets.iter().filter(|t| t.level == Level::Hard) {
        let k = metric_index(t.metric);
        let (lo, hi) = p.hard_bounds(t.value);
        let (mut reach_max, mut forced_min) = (0.0, 0.0);
        for it in &p.items {
            let c = it.coef[k].unwrap_or(0.0);
            match it.fixed {
                Some(q) => {
                    reach_max += c * q;
                    forced_min += c * q;
                }
                None => {
                    reach_max += c * it.max;
                    if it.force {
                        forced_min += c * it.min;
                    }
                }
            }
        }
        let unit = t.metric.unit();
        if reach_max < lo {
            out.push(Conflict {
                metric: Some(t.metric),
                slack: Some(lo - reach_max),
                unit: Some(unit.into()),
                ..conflict(
                    "target_min",
                    format!(
                        "{}: aun con todos los ingredientes en su cantidad máxima se llega a {reach_max:.1} {unit}; el mínimo obligatorio es {lo:.1} {unit}.",
                        metric_es(t.metric)
                    ),
                )
            });
        }
        if forced_min > hi {
            out.push(Conflict {
                metric: Some(t.metric),
                slack: Some(forced_min - hi),
                unit: Some(unit.into()),
                ..conflict(
                    "target_max",
                    format!(
                        "{}: los ingredientes fijos ya aportan {forced_min:.1} {unit}; el máximo obligatorio es {hi:.1} {unit}.",
                        metric_es(t.metric)
                    ),
                )
            });
        }
    }
    out
}

pub fn generate(
    req: &GenerationRequest,
    candidates: &[Candidate],
    solver: &dyn MilpSolver,
) -> GenerationResult {
    let mut notes = vec![NOTE_CRITERIA.to_string(), NOTE_STATE.to_string()];
    let (items, mut conflicts, discarded, unreliable) = build_items(req, candidates, 1.0);
    if unreliable && conflicts.iter().all(|c| c.kind != "excluded") {
        notes.push(
            "Hay ingredientes bloqueados sin datos suficientes: no hay solución fiable.".into(),
        );
        return result(
            req,
            GenStatus::Unreliable,
            conflicts,
            discarded,
            notes,
            solver,
        );
    }
    if !conflicts.is_empty() {
        return result(
            req,
            GenStatus::Infeasible,
            conflicts,
            discarded,
            notes,
            solver,
        );
    }
    let index = candidates
        .iter()
        .map(|c| (c.food.id.clone(), c.food.clone()))
        .collect();
    let problem = Problem {
        items,
        targets: req.targets.clone(),
        margin_pct: req.margin_pct,
        max_ingredients: req.max_ingredients,
        structure: req.structure.clone(),
        max_prep: req.max_prep_minutes.clone(),
        max_cost: req.max_cost.clone(),
        weights: req.weights(),
        format: req.format,
        time_limit_s: req.time_limit_s,
        servings: 1.0,
        index,
    };
    conflicts = precheck(&problem);
    if !conflicts.is_empty() {
        return result(
            req,
            GenStatus::Infeasible,
            conflicts,
            discarded,
            notes,
            solver,
        );
    }
    if problem.items.iter().all(|i| i.prep_minutes.is_none()) && req.max_prep_minutes.is_some() {
        notes.push(
            "No has introducido tiempos de preparación: el límite de tiempo no se puede aplicar."
                .into(),
        );
    }
    if problem.items.iter().all(|i| i.price_per_unit.is_none())
        && (req.max_cost.is_some() || req.weights().cost > 0.0)
    {
        notes.push("No has introducido precios: el coste no se puede calcular.".into());
    }
    let (status, solutions, conflicts, more) =
        problem.solve_all(solver, req.alternatives, req.min_difference);
    notes.extend(more);
    let mut r = result(req, status, conflicts, discarded, notes, solver);
    r.solutions = solutions;
    r
}
