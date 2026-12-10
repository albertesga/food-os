//! Batería de tests del optimizador con fixtures sintéticas explícitas (`fixtures.rs`).
use std::collections::{HashMap, HashSet};

use super::fixtures::{all, candidate, some};
use super::generate;
use super::microlp_solver::MicroLpSolver;
use super::model::*;
use super::optimize::{optimize, ChangeKind, OptimizeAction, OptimizeRequest};
use crate::domain::builder::{
    actual, BuilderIngredient, DeviationStatus, MealDraft, MealTarget, PlateFormat, TargetMetric,
    TargetPriority,
};
use crate::domain::engine::food::CulinaryRole;
use crate::domain::engine::quantity::QuantityInput;
use crate::domain::foods::{Block, BlockKind, PreferenceLevel};

fn t(metric: TargetMetric, value: f64, level: Level) -> GenTarget {
    GenTarget {
        metric,
        value,
        level,
    }
}

fn req(targets: Vec<GenTarget>) -> GenerationRequest {
    let mut r: GenerationRequest =
        serde_json::from_value(serde_json::json!({ "targets": [] })).unwrap();
    r.targets = targets;
    r
}

fn standard_targets() -> Vec<GenTarget> {
    vec![
        t(TargetMetric::EnergyKcal, 600.0, Level::Hard),
        t(TargetMetric::ProteinG, 40.0, Level::Hard),
        t(TargetMetric::CarbohydrateG, 70.0, Level::Preferred),
        t(TargetMetric::FatG, 18.0, Level::Preferred),
    ]
}

fn value(s: &Solution, m: TargetMetric) -> f64 {
    actual(&s.evaluation.result, m).0.unwrap()
}

fn ids(s: &Solution) -> Vec<String> {
    let mut v: Vec<String> = s.items.iter().map(|i| i.food_id.clone()).collect();
    v.sort();
    v
}

fn run(r: &GenerationRequest, c: &[Candidate]) -> GenerationResult {
    generate(r, c, &MicroLpSolver)
}

#[test]
fn objetivo_factible_con_valores_del_motor() {
    let mut r = req(standard_targets());
    r.alternatives = 1;
    r.structure = vec![
        CulinaryRole::Carbohydrate,
        CulinaryRole::Protein,
        CulinaryRole::Vegetable,
        CulinaryRole::AddedFat,
    ];
    let res = run(
        &r,
        &some(&["syn-hc-a", "syn-prot-a", "syn-veg-a", "syn-fat-a"]),
    );
    assert!(
        matches!(res.status, GenStatus::Optimal | GenStatus::Feasible),
        "{res:?}"
    );
    let s = &res.solutions[0];
    assert_eq!(s.items.len(), 4);
    let kcal = value(s, TargetMetric::EnergyKcal);
    let prot = value(s, TargetMetric::ProteinG);
    assert!((570.0..=630.0).contains(&kcal), "{kcal}");
    assert!((38.0..=42.0).contains(&prot), "{prot}");
    // Los valores son los del motor: misma suma que a mano con los registros sintéticos.
    let by_hand: f64 = s
        .items
        .iter()
        .map(|i| {
            let kcal100 = super::fixtures::ROWS
                .iter()
                .find(|r| r.0 == i.food_id)
                .unwrap()
                .2;
            kcal100 * i.grams / 100.0
        })
        .sum();
    assert!((kcal - by_hand).abs() < 1e-6);
    assert_eq!(s.evaluation.targets.mandatory_within, 2);
    assert_eq!(s.draft.ingredients.len(), 4);
    assert_eq!(s.draft.targets[0].priority, TargetPriority::Mandatory);
}

#[test]
fn proteina_imposible_para_la_energia() {
    // 250 kcal obligatorias (máx. 262,5 con ±5 %) con 60 g de proteína (mín. 57 g): la proteína más
    // magra (31 g/165 kcal por 100 g) necesita ≥ 183,9 g = 303 kcal, más la verdura obligatoria.
    let mut r = req(vec![
        t(TargetMetric::EnergyKcal, 250.0, Level::Hard),
        t(TargetMetric::ProteinG, 60.0, Level::Hard),
    ]);
    r.structure = vec![CulinaryRole::Protein, CulinaryRole::Vegetable];
    let res = run(&r, &some(&["syn-prot-a", "syn-veg-a"]));
    assert_eq!(res.status, GenStatus::Infeasible);
    assert!(res.solutions.is_empty());
    let kinds: HashSet<_> = res.conflicts.iter().map(|c| c.kind.as_str()).collect();
    assert!(
        kinds.contains("target_min") || kinds.contains("target_max"),
        "{:?}",
        res.conflicts
    );
    assert!(res
        .conflicts
        .iter()
        .any(|c| c.slack.is_some_and(|s| s > 0.0)));
}

#[test]
fn minimo_mayor_que_maximo_sin_llamar_al_solver() {
    let mut r = req(standard_targets());
    let mut c = some(&["syn-hc-a", "syn-prot-a"]);
    c[0].input.min_g = Some(200.0);
    c[0].input.max_g = Some(100.0);
    let res = run(&r, &c);
    assert_eq!(res.status, GenStatus::Infeasible);
    assert_eq!(res.conflicts[0].kind, "bounds");
    assert!(res.conflicts[0].message.contains("Sintético syn-hc-a"));
    r.targets.clear();
}

#[test]
fn sin_candidatos_para_un_rol() {
    let mut r = req(standard_targets());
    r.structure = vec![CulinaryRole::Vegetable];
    let res = run(&r, &some(&["syn-hc-a", "syn-prot-a"]));
    assert_eq!(res.status, GenStatus::Infeasible);
    assert!(res.conflicts[0].message.contains("verdura"));
}

#[test]
fn sin_alimentos_elegibles() {
    let r = req(standard_targets());
    let res = run(&r, &[]);
    assert_eq!(res.status, GenStatus::Infeasible);
    assert_eq!(res.conflicts[0].kind, "no_candidates");
}

#[test]
fn bloqueado_se_respeta_en_todas_las_soluciones() {
    let mut r = req(standard_targets());
    r.alternatives = 3;
    let mut c = all();
    let k = c.iter().position(|c| c.food.id == "syn-prot-a").unwrap();
    c[k].input.locked_g = Some(100.0);
    let res = run(&r, &c);
    assert!(!res.solutions.is_empty(), "{res:?}");
    for s in &res.solutions {
        let it = s.items.iter().find(|i| i.food_id == "syn-prot-a").unwrap();
        assert!(it.locked && (it.grams - 100.0).abs() < 1e-6);
        assert!(s.draft.ingredients.iter().any(|i| i.locked));
    }
}

#[test]
fn bloqueados_en_conflicto() {
    // Dos bloqueados que ya superan la energía obligatoria.
    let mut r = req(standard_targets());
    let mut c = some(&["syn-hc-a", "syn-fat-a", "syn-prot-a"]);
    c[0].input.locked_g = Some(150.0);
    c[1].input.locked_g = Some(20.0);
    let res = run(&r, &c);
    assert_eq!(res.status, GenStatus::Infeasible);
    assert!(res
        .conflicts
        .iter()
        .any(|c| c.kind == "target_max" && c.metric == Some(TargetMetric::EnergyKcal)));
    r.max_ingredients = Some(1);
    let res = run(&r, &c);
    assert!(res.conflicts.iter().any(|c| c.kind == "max_ingredients"));
}

fn allergic(mut c: Candidate) -> Candidate {
    c.verdict.allowed = false;
    c.verdict.allergy_blocked = true;
    c.verdict.blocks = vec![Block {
        kind: BlockKind::Allergy,
        message: "Contiene cacahuete (alergia)".into(),
    }];
    c
}

#[test]
fn alergia_nunca_se_relaja() {
    // Solo el alimento con alérgeno permitiría llegar a la proteína: aun así no se usa.
    let r = req(vec![
        t(TargetMetric::ProteinG, 40.0, Level::Hard),
        t(TargetMetric::EnergyKcal, 500.0, Level::Preferred),
    ]);
    let c = vec![allergic(candidate("syn-prot-a")), candidate("syn-veg-b")];
    let res = run(&r, &c);
    assert_eq!(res.status, GenStatus::Infeasible);
    assert!(res
        .solutions
        .iter()
        .all(|s| s.items.iter().all(|i| i.food_id != "syn-prot-a")));
    assert!(res
        .discarded
        .iter()
        .any(|d| d.food_id == "syn-prot-a" && d.reasons[0].contains("alergia")));
}

#[test]
fn alergia_con_alternativa_factible() {
    let r = req(standard_targets());
    let mut c = all();
    let k = c.iter().position(|c| c.food.id == "syn-prot-a").unwrap();
    c[k] = allergic(c[k].clone());
    let res = run(&r, &c);
    assert!(!res.solutions.is_empty(), "{res:?}");
    for s in &res.solutions {
        assert!(s.items.iter().all(|i| i.food_id != "syn-prot-a"));
    }
}

#[test]
fn bloqueado_excluido_es_infactible() {
    let r = req(standard_targets());
    let mut c = vec![allergic(candidate("syn-prot-a")), candidate("syn-hc-a")];
    c[0].input.locked_g = Some(100.0);
    let res = run(&r, &c);
    assert_eq!(res.status, GenStatus::Infeasible);
    assert_eq!(res.conflicts[0].kind, "excluded");
    assert!(res.conflicts[0].message.contains("nunca se relajan"));
    // Exclusión solo para esta generación.
    let mut r2 = req(standard_targets());
    r2.excluded = vec!["syn-hc-a".into()];
    let res = run(&r2, &all());
    assert!(res
        .solutions
        .iter()
        .all(|s| s.items.iter().all(|i| i.food_id != "syn-hc-a")));
}

#[test]
fn limites_de_porcion() {
    let mut r = req(standard_targets());
    r.alternatives = 3;
    let mut c = all();
    for c in c.iter_mut() {
        if c.food.id == "syn-hc-a" {
            c.input.max_g = Some(50.0);
        }
        if c.food.id.starts_with("syn-veg") {
            c.input.min_g = Some(120.0);
        }
    }
    let res = run(&r, &c);
    assert!(!res.solutions.is_empty(), "{res:?}");
    for s in &res.solutions {
        for i in &s.items {
            if i.food_id == "syn-hc-a" {
                assert!(i.grams <= 50.0 + 1e-6);
            }
            if i.food_id.starts_with("syn-veg") {
                assert!(i.grams >= 120.0 - 1e-6);
            }
        }
    }
}

#[test]
fn nutriente_ausente_descarta_o_no_es_fiable() {
    let r = req(vec![
        t(TargetMetric::FiberG, 8.0, Level::Hard),
        t(TargetMetric::EnergyKcal, 500.0, Level::Preferred),
    ]);
    let mut c = all();
    let k = c.iter().position(|c| c.food.id == "syn-leg-a").unwrap();
    c[k].food.nutrients.retain(|n| n.code != "fiber");
    let res = run(&r, &c);
    assert!(res
        .discarded
        .iter()
        .any(|d| d.food_id == "syn-leg-a" && d.reasons[0].contains("Fibra")));
    assert!(res
        .solutions
        .iter()
        .all(|s| s.items.iter().all(|i| i.food_id != "syn-leg-a")));
    // Bloqueado sin dato: sin solución fiable.
    c[k].input.locked_g = Some(100.0);
    let res = run(&r, &c);
    assert_eq!(res.status, GenStatus::Unreliable);
    assert_eq!(res.conflicts[0].kind, "missing_data");
}

#[test]
fn cinco_alternativas_distintas() {
    let r = req(standard_targets());
    let res = run(&r, &all());
    assert_eq!(res.solutions.len(), 5, "{:?}", res.notes);
    let sets: HashSet<Vec<String>> = res.solutions.iter().map(ids).collect();
    assert_eq!(sets.len(), 5);
    for s in &res.solutions {
        assert_eq!(s.evaluation.targets.mandatory_within, 2);
        assert!(s.cost.is_none() && s.prep_minutes.is_none());
    }
    // Ordenadas de mejor a peor.
    assert!(res
        .solutions
        .windows(2)
        .all(|w| w[0].score <= w[1].score + 1e-6));
}

#[test]
fn diferencia_minima_de_dos_ingredientes() {
    let mut r = req(standard_targets());
    r.alternatives = 3;
    r.min_difference = 2;
    let res = run(&r, &all());
    assert!(res.solutions.len() >= 2);
    let a: HashSet<String> = ids(&res.solutions[0]).into_iter().collect();
    let b: HashSet<String> = ids(&res.solutions[1]).into_iter().collect();
    let kept = a.intersection(&b).count();
    assert!(kept <= a.len() - 2.min(a.len()), "{a:?} {b:?}");
}

#[test]
fn menos_alternativas_si_no_hay_mas() {
    let mut r = req(standard_targets());
    r.structure = vec![CulinaryRole::Carbohydrate, CulinaryRole::Protein];
    let res = run(&r, &some(&["syn-hc-a", "syn-prot-a"]));
    assert_eq!(res.solutions.len(), 1, "{res:?}");
    assert!(res.notes.iter().any(|n| n.contains("Solo hay 1")));
}

#[test]
fn cambio_de_preferencias() {
    let mut r = req(standard_targets());
    r.alternatives = 1;
    r.structure = vec![CulinaryRole::Carbohydrate, CulinaryRole::Protein];
    let mut c = some(&["syn-hc-a", "syn-hc-b", "syn-prot-a"]);
    let first = run(&r, &c);
    let used_a = first.solutions[0]
        .items
        .iter()
        .any(|i| i.food_id == "syn-hc-a");
    // Lo que se usó pasa a «No me gusta» y lo otro a «Favorito».
    let (bad, good) = if used_a { (0, 1) } else { (1, 0) };
    c[bad].verdict.level = PreferenceLevel::Dislike;
    c[good].verdict.level = PreferenceLevel::Love;
    r.weights = Some(Weights {
        preference: 2.0,
        ..Weights::for_mode(Mode::Balanced)
    });
    r.mode = Mode::Custom;
    let second = run(&r, &c);
    let ids2 = ids(&second.solutions[0]);
    assert!(ids2.contains(&c[good].food.id), "{ids2:?}");
    assert!(!ids2.contains(&c[bad].food.id));
}

#[test]
fn modo_despensa_prioriza_lo_que_hay_en_casa() {
    let mut r = req(standard_targets());
    r.alternatives = 1;
    r.mode = Mode::Pantry;
    r.structure = vec![CulinaryRole::Carbohydrate, CulinaryRole::Protein];
    let mut c = some(&["syn-hc-a", "syn-hc-b", "syn-prot-a"]);
    for pantry in [0usize, 1] {
        for (k, x) in c.iter_mut().enumerate().take(2) {
            x.verdict.in_pantry = k == pantry;
        }
        let res = run(&r, &c);
        let ids = ids(&res.solutions[0]);
        assert!(ids.contains(&c[pantry].food.id), "{ids:?}");
    }
}

#[test]
fn presupuesto_y_tiempo() {
    let mut r = req(standard_targets());
    r.alternatives = 1;
    r.mode = Mode::Budget;
    r.structure = vec![CulinaryRole::Carbohydrate, CulinaryRole::Protein];
    let mut c = some(&["syn-hc-a", "syn-hc-b", "syn-prot-a"]);
    c[0].price_per_kg = Some(10.0);
    c[1].price_per_kg = Some(1.0);
    c[2].price_per_kg = Some(8.0);
    c[0].prep_minutes = Some(15);
    let res = run(&r, &c);
    let s = &res.solutions[0];
    assert!(ids(s).contains(&"syn-hc-b".to_string()));
    assert!(s.cost.unwrap() > 0.0 && !s.cost_partial);
    // Tiempo máximo obligatorio: el que tarda 15 min no cabe en 10.
    r.mode = Mode::Balanced;
    c[1].price_per_kg = None;
    c[1].prep_minutes = Some(5);
    r.max_prep_minutes = Some(LimitWithLevel {
        value: 10.0,
        level: Level::Hard,
    });
    let res = run(&r, &c);
    let s = &res.solutions[0];
    assert!(!ids(s).contains(&"syn-hc-a".to_string()));
    assert!(s.cost_partial);
}

#[test]
fn tolerancia_numerica_al_borde_del_margen() {
    // Margen 1 %: los obligatorios quedan dentro según el motor (verificación incluida).
    let mut r = req(standard_targets());
    r.margin_pct = 1.0;
    r.alternatives = 2;
    let res = run(&r, &all());
    assert!(!res.solutions.is_empty(), "{res:?}");
    for s in &res.solutions {
        for d in &s.evaluation.targets.deviations {
            if d.priority == TargetPriority::Mandatory {
                assert_eq!(d.status, DeviationStatus::Within, "{d:?}");
                assert!(d.diff_pct.unwrap().abs() <= 1.0);
            }
        }
    }
}

#[test]
fn determinista() {
    let r = req(standard_targets());
    let a = run(&r, &all());
    let b = run(&r, &all());
    assert_eq!(
        a.solutions.iter().map(ids).collect::<Vec<_>>(),
        b.solutions.iter().map(ids).collect::<Vec<_>>()
    );
}

// ── Optimizar esta comida ──

fn index_of(c: &[Candidate]) -> HashMap<String, Candidate> {
    c.iter().map(|c| (c.food.id.clone(), c.clone())).collect()
}

fn ing(id: &str, g: f64, locked: bool) -> BuilderIngredient {
    BuilderIngredient {
        food_id: id.into(),
        quantity: QuantityInput::grams(g),
        role: None,
        allocation: vec![],
        locked,
    }
}

fn meal(targets: Vec<MealTarget>) -> MealDraft {
    MealDraft {
        format: PlateFormat::Plate,
        servings: 1.0,
        ingredients: vec![
            ing("syn-hc-a", 80.0, true),
            ing("syn-prot-a", 100.0, false),
            ing("syn-veg-a", 150.0, false),
            ing("syn-fat-a", 10.0, false),
        ],
        targets,
        margin_pct: 5.0,
    }
}

fn opt(draft: MealDraft, action: OptimizeAction, value: Option<f64>) -> super::OptimizationPreview {
    optimize(
        &OptimizeRequest {
            draft,
            action,
            value,
            extra_food_ids: vec![],
        },
        &index_of(&all()),
        &MicroLpSolver,
    )
    .unwrap()
}

#[test]
fn aumentar_proteina_conserva_bloqueados_y_no_aplica() {
    let d = meal(vec![]);
    let original = d.clone();
    let p = opt(d.clone(), OptimizeAction::IncreaseProtein, None);
    assert!(
        matches!(p.status, GenStatus::Optimal | GenStatus::Feasible),
        "{p:?}"
    );
    let before = actual(&p.before.result, TargetMetric::ProteinG).0.unwrap();
    let after = actual(&p.after.as_ref().unwrap().result, TargetMetric::ProteinG)
        .0
        .unwrap();
    assert!(after > before + 5.0, "{before} → {after}");
    let prop = p.proposed.unwrap();
    assert_eq!(prop.ingredients[0].quantity.amount, 80.0);
    assert!(prop.ingredients[0].locked);
    assert_eq!(d, original, "la vista previa no modifica el borrador");
    assert!(p.changes.iter().any(|c| c.kind == ChangeKind::Increased));
}

#[test]
fn reducir_energia_dentro_del_margen_o_explica() {
    let p = opt(meal(vec![]), OptimizeAction::ReduceEnergy, Some(450.0));
    if let Some(after) = &p.after {
        let kcal = actual(&after.result, TargetMetric::EnergyKcal).0.unwrap();
        assert!((427.5..=472.5).contains(&kcal), "{kcal}");
    } else {
        assert_eq!(p.status, GenStatus::Infeasible);
        assert!(!p.conflicts.is_empty());
    }
    // Imposible: 200 kcal con 80 g de HC bloqueados (288 kcal).
    let p = opt(meal(vec![]), OptimizeAction::ReduceEnergy, Some(200.0));
    assert_eq!(p.status, GenStatus::Infeasible);
    assert!(p
        .conflicts
        .iter()
        .any(|c| c.metric == Some(TargetMetric::EnergyKcal)));
    assert!(p.proposed.is_none());
}

#[test]
fn reducir_y_aumentar_un_ingrediente() {
    let d = meal(vec![MealTarget {
        metric: TargetMetric::EnergyKcal,
        value: 600.0,
        priority: TargetPriority::Preference,
    }]);
    let p = opt(d.clone(), OptimizeAction::Reduce { position: 1 }, None);
    let g = p.proposed.unwrap().ingredients[1].quantity.amount;
    assert!(g <= 90.0 + 1e-6, "{g}");
    let p = opt(
        d.clone(),
        OptimizeAction::Increase { position: 2 },
        Some(50.0),
    );
    let g = p.proposed.unwrap().ingredients[2].quantity.amount;
    assert!(g >= 200.0 - 1e-6, "{g}");
    // Bloqueado: no se puede reducir.
    assert!(optimize(
        &OptimizeRequest {
            draft: d,
            action: OptimizeAction::Reduce { position: 0 },
            value: None,
            extra_food_ids: vec![],
        },
        &index_of(&all()),
        &MicroLpSolver
    )
    .is_err());
}

#[test]
fn sustituir_respeta_exclusiones() {
    let d = meal(vec![MealTarget {
        metric: TargetMetric::ProteinG,
        value: 35.0,
        priority: TargetPriority::Preference,
    }]);
    let p = opt(
        d.clone(),
        OptimizeAction::Replace {
            position: 1,
            food_id: "syn-prot-b".into(),
        },
        None,
    );
    let prop = p.proposed.unwrap();
    assert_eq!(prop.ingredients[1].food_id, "syn-prot-b");
    assert_eq!(p.changes[1].kind, ChangeKind::Replaced);
    let mut foods = index_of(&all());
    let k = "syn-prot-c".to_string();
    let blocked = allergic(foods[&k].clone());
    foods.insert(k.clone(), blocked);
    let p = optimize(
        &OptimizeRequest {
            draft: d,
            action: OptimizeAction::Replace {
                position: 1,
                food_id: k,
            },
            value: None,
            extra_food_ids: vec![],
        },
        &foods,
        &MicroLpSolver,
    )
    .unwrap();
    assert_eq!(p.status, GenStatus::Infeasible);
    assert_eq!(p.conflicts[0].kind, "excluded");
}

#[test]
fn reparto_de_macros_y_fibra_con_extra() {
    let d = meal(vec![MealTarget {
        metric: TargetMetric::EnergyKcal,
        value: 600.0,
        priority: TargetPriority::Preference,
    }]);
    let p = opt(
        d.clone(),
        OptimizeAction::SetMacros {
            protein_pct: 30.0,
            carbohydrate_pct: 40.0,
            fat_pct: 30.0,
        },
        None,
    );
    let prop = p.proposed.unwrap();
    assert!(prop
        .targets
        .iter()
        .any(|t| t.metric == TargetMetric::ProteinG && (t.value - 45.0).abs() < 1e-9));
    let p = optimize(
        &OptimizeRequest {
            draft: d,
            action: OptimizeAction::AddFiber,
            value: Some(15.0),
            extra_food_ids: vec!["syn-leg-a".into()],
        },
        &index_of(&all()),
        &MicroLpSolver,
    )
    .unwrap();
    let after = actual(&p.after.unwrap().result, TargetMetric::FiberG)
        .0
        .unwrap();
    assert!(after > 8.0, "{after}");
}

#[test]
fn optimizar_sin_objetivos_pide_objetivos() {
    let r = optimize(
        &OptimizeRequest {
            draft: meal(vec![]),
            action: OptimizeAction::Rebalance,
            value: None,
            extra_food_ids: vec![],
        },
        &index_of(&all()),
        &MicroLpSolver,
    );
    assert!(r.is_err());
}

#[test]
fn objetivo_preferido_sin_dato_se_omite_con_aviso() {
    let mut index = index_of(&all());
    // La proteína sintética pierde el dato de fibra (como muchas carnes de USDA Foundation).
    index
        .get_mut("syn-prot-a")
        .unwrap()
        .food
        .nutrients
        .retain(|n| n.code != "fiber");
    let target = |metric, value, priority| MealTarget {
        metric,
        value,
        priority,
    };
    let run = |targets: Vec<MealTarget>| {
        optimize(
            &OptimizeRequest {
                draft: meal(targets),
                action: OptimizeAction::Rebalance,
                value: None,
                extra_food_ids: vec![],
            },
            &index,
            &MicroLpSolver,
        )
        .unwrap()
    };
    let p = run(vec![
        target(TargetMetric::EnergyKcal, 600.0, TargetPriority::Preference),
        target(TargetMetric::FiberG, 8.0, TargetPriority::Preference),
    ]);
    assert!(
        matches!(p.status, GenStatus::Optimal | GenStatus::Feasible),
        "{p:?}"
    );
    assert!(p.notes.iter().any(|n| n.contains("fibra")), "{:?}", p.notes);
    // Obligatorio: sigue sin poder optimizarse de forma fiable.
    let p = run(vec![
        target(TargetMetric::EnergyKcal, 600.0, TargetPriority::Preference),
        target(TargetMetric::FiberG, 8.0, TargetPriority::Mandatory),
    ]);
    assert_eq!(p.status, GenStatus::Unreliable);
}
