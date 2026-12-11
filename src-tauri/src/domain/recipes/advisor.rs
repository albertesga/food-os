//! Asesor «Qué preparo»: recomienda recetas según 10-20 ingredientes preferidos del usuario.
//!
//! *Criterio FOOD OS*: puntuación = 0,6 × cobertura + 0,4 × afinidad/100, donde cobertura es la
//! fracción del peso (sin condimentos ni «otros») aportada por ingredientes cuyo concepto es
//! preferido. Las adaptaciones son propuestas: sustituir un ingrediente no preferido por un
//! preferido apto del mismo rol culinario, con la misma cantidad. Nunca se aplican solas.
use serde::Serialize;
use std::collections::HashSet;

use crate::domain::engine::CulinaryRole;

pub const MAX_FOCUS: usize = 20;
pub const MIN_FOCUS_HINT: usize = 10;
pub const MAX_ADAPTATIONS: usize = 3;
pub const COVERAGE_WEIGHT: f64 = 0.6;

#[derive(Debug, Clone)]
pub struct AdvisorItem<'a> {
    pub name: &'a str,
    pub concept_id: Option<&'a str>,
    pub role: CulinaryRole,
    pub grams: f64,
}

#[derive(Debug, Clone)]
pub struct FocusItem {
    pub concept_id: String,
    pub name: String,
    pub role: Option<CulinaryRole>,
    /// Apto según restricciones (si no, nunca se propone).
    pub allowed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Adaptation {
    pub position: usize,
    pub from_name: String,
    pub to_concept_id: String,
    pub to_name: String,
    /// Misma cantidad que el original (g de porción comestible por ración).
    pub grams: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advice {
    /// 0–1.
    pub coverage: f64,
    /// 0–1.
    pub score: f64,
    pub uses: Vec<String>,
    pub adaptations: Vec<Adaptation>,
}

fn counts(role: CulinaryRole) -> bool {
    !matches!(role, CulinaryRole::Condiment | CulinaryRole::Other)
}

pub fn advise(items: &[AdvisorItem], focus: &[FocusItem], affinity_pct: f64) -> Advice {
    let focus_ids: HashSet<&str> = focus.iter().map(|f| f.concept_id.as_str()).collect();
    let is_focus = |it: &AdvisorItem| it.concept_id.is_some_and(|c| focus_ids.contains(c));
    let total: f64 = items
        .iter()
        .filter(|i| counts(i.role))
        .map(|i| i.grams)
        .sum();
    let covered: f64 = items
        .iter()
        .filter(|i| counts(i.role) && is_focus(i))
        .map(|i| i.grams)
        .sum();
    let coverage = if total > 0.0 { covered / total } else { 0.0 };
    let mut uses: Vec<String> = Vec::new();
    let mut used: HashSet<&str> = HashSet::new();
    for it in items.iter().filter(|i| is_focus(i)) {
        let c = it.concept_id.unwrap_or_default();
        if used.insert(c) {
            uses.push(
                focus
                    .iter()
                    .find(|f| f.concept_id == c)
                    .map_or(it.name, |f| f.name.as_str())
                    .to_string(),
            );
        }
    }
    let in_recipe: HashSet<&str> = items.iter().filter_map(|i| i.concept_id).collect();
    let mut taken: HashSet<&str> = HashSet::new();
    let mut adaptations = Vec::new();
    // Primero los ingredientes con más peso: es donde una sustitución cambia más el plato.
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| items[b].grams.total_cmp(&items[a].grams));
    for pos in order {
        if adaptations.len() >= MAX_ADAPTATIONS {
            break;
        }
        let it = &items[pos];
        if !counts(it.role) || is_focus(it) {
            continue;
        }
        if let Some(f) = focus.iter().find(|f| {
            f.allowed
                && f.role == Some(it.role)
                && !in_recipe.contains(f.concept_id.as_str())
                && !taken.contains(f.concept_id.as_str())
        }) {
            taken.insert(f.concept_id.as_str());
            adaptations.push(Adaptation {
                position: pos,
                from_name: it.name.to_string(),
                to_concept_id: f.concept_id.clone(),
                to_name: f.name.clone(),
                grams: it.grams,
            });
        }
    }
    Advice {
        coverage,
        score: COVERAGE_WEIGHT * coverage + (1.0 - COVERAGE_WEIGHT) * (affinity_pct / 100.0),
        uses,
        adaptations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn focus(id: &str, role: CulinaryRole) -> FocusItem {
        FocusItem {
            concept_id: id.into(),
            name: id.into(),
            role: Some(role),
            allowed: true,
        }
    }

    fn items() -> Vec<AdvisorItem<'static>> {
        vec![
            AdvisorItem {
                name: "Arroz",
                concept_id: Some("white-rice"),
                role: CulinaryRole::Carbohydrate,
                grams: 150.0,
            },
            AdvisorItem {
                name: "Pollo",
                concept_id: Some("chicken-breast"),
                role: CulinaryRole::Protein,
                grams: 150.0,
            },
            AdvisorItem {
                name: "Soja",
                concept_id: Some("soy-sauce"),
                role: CulinaryRole::Condiment,
                grams: 10.0,
            },
        ]
    }

    #[test]
    fn cobertura_ignora_condimentos() {
        let a = advise(
            &items(),
            &[focus("white-rice", CulinaryRole::Carbohydrate)],
            50.0,
        );
        assert!((a.coverage - 0.5).abs() < 1e-9);
        assert_eq!(a.uses, vec!["white-rice".to_string()]);
        assert!((a.score - (0.6 * 0.5 + 0.4 * 0.5)).abs() < 1e-9);
    }

    #[test]
    fn propone_sustituir_mismo_rol_y_cantidad() {
        let a = advise(&items(), &[focus("tofu", CulinaryRole::Protein)], 50.0);
        assert_eq!(a.adaptations.len(), 1);
        let s = &a.adaptations[0];
        assert_eq!(
            (s.position, s.to_concept_id.as_str(), s.grams),
            (1, "tofu", 150.0)
        );
    }

    #[test]
    fn no_propone_no_aptos_ni_ya_presentes() {
        let mut t = focus("tofu", CulinaryRole::Protein);
        t.allowed = false;
        let a = advise(
            &items(),
            &[t, focus("chicken-breast", CulinaryRole::Protein)],
            50.0,
        );
        assert!(a.adaptations.is_empty());
    }

    #[test]
    fn mas_preferidos_mas_puntuacion() {
        let one = advise(
            &items(),
            &[focus("white-rice", CulinaryRole::Carbohydrate)],
            50.0,
        );
        let two = advise(
            &items(),
            &[
                focus("white-rice", CulinaryRole::Carbohydrate),
                focus("chicken-breast", CulinaryRole::Protein),
            ],
            50.0,
        );
        assert!(two.score > one.score);
        assert!((two.coverage - 1.0).abs() < 1e-9);
    }
}
