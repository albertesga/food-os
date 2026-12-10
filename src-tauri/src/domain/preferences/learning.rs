//! Aprendizaje de preferencias (Fase 5): reglas deterministas que proponen cambios de preferencia
//! blanda a partir de acciones del usuario. Nunca aplica nada sin confirmación y nunca toca
//! exclusiones estrictas. Umbrales: *criterio FOOD OS*.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use crate::domain::foods::PreferenceLevel;

pub const SAVED_MEALS_FOR_PREFERRED: usize = 3;
pub const REMOVALS_FOR_DISLIKED: usize = 3;
pub const REMOVAL_WINDOW_DAYS: i64 = 30;
pub const REPLACEMENTS_FOR_PREFERRED: usize = 2;
pub const DISLIKED_MEALS_FOR_DISLIKED: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    MealSaved,
    MealRepeated,
    FoodRemoved,
    FoodReplaced,
    MealDisliked,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferenceEvent {
    pub kind: EventKind,
    pub food_id: Option<String>,
    /// Alimento elegido en su lugar (sustituciones).
    pub other_food_id: Option<String>,
    pub meal_id: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningRule {
    SavedInMeals,
    RemovedOften,
    ChosenAsReplacement,
    InDislikedMeals,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionDraft {
    pub food_id: String,
    pub proposed_level: PreferenceLevel,
    pub rule: LearningRule,
    pub reason: String,
    pub evidence: usize,
}

pub struct LearningInput<'a> {
    pub events: &'a [PreferenceEvent],
    /// Instante a partir del cual cuenta la ventana de quitados (ISO 8601 UTC).
    pub removal_since: &'a str,
    /// Preferencia actual por alimento (sin entrada = neutral).
    pub current: &'a HashMap<String, PreferenceLevel>,
    /// Alimentos con exclusión estricta: nunca reciben sugerencias.
    pub strictly_blocked: &'a HashSet<String>,
    /// (alimento, regla) ya sugeridos antes (pendientes, aceptados o rechazados): no se repiten.
    pub already: &'a HashSet<(String, LearningRule)>,
}

pub fn suggest(input: &LearningInput) -> Vec<SuggestionDraft> {
    let mut saved: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
    let mut removed: BTreeMap<&str, usize> = BTreeMap::new();
    let mut chosen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut disliked: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
    for e in input.events {
        let Some(f) = e.food_id.as_deref() else {
            continue;
        };
        match e.kind {
            EventKind::MealSaved | EventKind::MealRepeated => {
                if let Some(m) = e.meal_id {
                    saved.entry(f).or_default().insert(m);
                }
            }
            EventKind::FoodRemoved if e.created_at.as_str() >= input.removal_since => {
                *removed.entry(f).or_default() += 1;
            }
            EventKind::FoodReplaced => {
                if let Some(o) = e.other_food_id.as_deref() {
                    *chosen.entry(o).or_default() += 1;
                }
            }
            EventKind::MealDisliked => {
                if let Some(m) = e.meal_id {
                    disliked.entry(f).or_default().insert(m);
                }
            }
            EventKind::FoodRemoved => {}
        }
    }
    let level = |f: &str| {
        input
            .current
            .get(f)
            .copied()
            .unwrap_or(PreferenceLevel::Neutral)
    };
    let mut out = Vec::new();
    let mut push = |f: &str, proposed: PreferenceLevel, rule: LearningRule, reason: String, n| {
        let cur = level(f);
        let improves = match proposed {
            PreferenceLevel::Like => matches!(cur, PreferenceLevel::Neutral),
            PreferenceLevel::Dislike => {
                matches!(cur, PreferenceLevel::Neutral | PreferenceLevel::Like)
            }
            _ => false,
        };
        if improves
            && !input.strictly_blocked.contains(f)
            && !input.already.contains(&(f.to_string(), rule))
            && !out
                .iter()
                .any(|s: &SuggestionDraft| s.food_id == f && s.proposed_level == proposed)
        {
            out.push(SuggestionDraft {
                food_id: f.to_string(),
                proposed_level: proposed,
                rule,
                reason,
                evidence: n,
            });
        }
    };
    for (f, meals) in &disliked {
        if meals.len() >= DISLIKED_MEALS_FOR_DISLIKED {
            push(
                f,
                PreferenceLevel::Dislike,
                LearningRule::InDislikedMeals,
                format!(
                    "Está en {} comidas que marcaste como «no me gustó»",
                    meals.len()
                ),
                meals.len(),
            );
        }
    }
    for (f, n) in &removed {
        if *n >= REMOVALS_FOR_DISLIKED && !saved.contains_key(f) {
            push(
                f,
                PreferenceLevel::Dislike,
                LearningRule::RemovedOften,
                format!(
                    "Lo has quitado del plato {n} veces en {REMOVAL_WINDOW_DAYS} días y no está en ninguna comida guardada"
                ),
                *n,
            );
        }
    }
    for (f, meals) in &saved {
        if meals.len() >= SAVED_MEALS_FOR_PREFERRED && !disliked.contains_key(f) {
            push(
                f,
                PreferenceLevel::Like,
                LearningRule::SavedInMeals,
                format!("Está en {} comidas guardadas", meals.len()),
                meals.len(),
            );
        }
    }
    for (f, n) in &chosen {
        if *n >= REPLACEMENTS_FOR_PREFERRED {
            push(
                f,
                PreferenceLevel::Like,
                LearningRule::ChosenAsReplacement,
                format!("Lo has elegido como sustituto {n} veces"),
                *n,
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(kind: EventKind, food: &str, meal: Option<i64>, at: &str) -> PreferenceEvent {
        PreferenceEvent {
            kind,
            food_id: Some(food.into()),
            other_food_id: None,
            meal_id: meal,
            created_at: at.into(),
        }
    }

    fn run(events: &[PreferenceEvent], blocked: &[&str]) -> Vec<SuggestionDraft> {
        let current = HashMap::new();
        let blocked: HashSet<String> = blocked.iter().map(|s| s.to_string()).collect();
        let already = HashSet::new();
        suggest(&LearningInput {
            events,
            removal_since: "2026-11-15T00:00:00Z",
            current: &current,
            strictly_blocked: &blocked,
            already: &already,
        })
    }

    #[test]
    fn quinoa_en_tres_comidas() {
        let e: Vec<_> = (1..=3)
            .map(|m| {
                ev(
                    EventKind::MealSaved,
                    "quinoa",
                    Some(m),
                    "2026-12-01T00:00:00Z",
                )
            })
            .collect();
        let s = run(&e, &[]);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].proposed_level, PreferenceLevel::Like);
        assert_eq!(s[0].rule, LearningRule::SavedInMeals);
        // Dos comidas no bastan; la misma comida tres veces tampoco.
        let e: Vec<_> = (0..3)
            .map(|_| {
                ev(
                    EventKind::MealSaved,
                    "quinoa",
                    Some(1),
                    "2026-12-01T00:00:00Z",
                )
            })
            .collect();
        assert!(run(&e, &[]).is_empty());
    }

    #[test]
    fn nunca_sobre_bloqueados() {
        let e: Vec<_> = (0..5)
            .map(|_| ev(EventKind::FoodRemoved, "nuts", None, "2026-12-01T00:00:00Z"))
            .collect();
        assert!(run(&e, &["nuts"]).is_empty());
        assert_eq!(run(&e, &[])[0].proposed_level, PreferenceLevel::Dislike);
    }

    #[test]
    fn quitados_fuera_de_ventana_no_cuentan() {
        let e: Vec<_> = (0..3)
            .map(|_| ev(EventKind::FoodRemoved, "kale", None, "2026-10-01T00:00:00Z"))
            .collect();
        assert!(run(&e, &[]).is_empty());
    }

    #[test]
    fn sustituto_elegido_y_comidas_no_gustadas() {
        let mut e = vec![];
        for _ in 0..2 {
            let mut x = ev(
                EventKind::FoodReplaced,
                "chicken",
                None,
                "2026-12-01T00:00:00Z",
            );
            x.other_food_id = Some("tofu".into());
            e.push(x);
        }
        e.push(ev(
            EventKind::MealDisliked,
            "beet",
            Some(1),
            "2026-12-01T00:00:00Z",
        ));
        e.push(ev(
            EventKind::MealDisliked,
            "beet",
            Some(2),
            "2026-12-01T00:00:00Z",
        ));
        let s = run(&e, &[]);
        assert!(s
            .iter()
            .any(|x| x.food_id == "tofu" && x.proposed_level == PreferenceLevel::Like));
        assert!(s
            .iter()
            .any(|x| x.food_id == "beet" && x.proposed_level == PreferenceLevel::Dislike));
    }
}
