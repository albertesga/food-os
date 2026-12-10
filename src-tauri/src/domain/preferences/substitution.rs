//! Sustituciones de ingredientes (Fase 5).
//!
//! - Solo se proponen candidatos permitidos por `evaluate` (las exclusiones estrictas mandan).
//! - La similitud usa únicamente valores de la base de composición (por 100 g/ml); el nombre no
//!   interviene nunca: dos alimentos no son equivalentes por llamarse parecido.
//! - Pesos y fórmula de similitud: *criterio FOOD OS* para ordenar, no una recomendación científica.
//!   Las consecuencias nutricionales las calcula el motor de la Fase 3 (en `db::preferences_repo`).
use serde::{Deserialize, Serialize};

use super::model::{evaluate, Availability, FoodFacts, PreferenceContext, Verdict};
use super::ranking::{availability_score, level_score};

pub const W_SIMILARITY: f64 = 0.40;
pub const W_PREFERENCE: f64 = 0.20;
pub const W_GROUP: f64 = 0.15;
pub const W_AVAILABILITY: f64 = 0.15;
pub const W_PRICE: f64 = 0.05;
pub const W_PREP_TIME: f64 = 0.05;

/// Perfil por 100 g (o 100 ml) de porción comestible. HC con la misma base que el motor.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NutrientProfile {
    pub energy_kcal: f64,
    pub protein: f64,
    pub carbohydrate: f64,
    pub fat: f64,
    pub fiber: Option<f64>,
}

/// Atributos opcionales introducidos por el usuario.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserAttributes {
    pub price_per_kg: Option<f64>,
    pub prep_minutes: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubstituteCandidate {
    pub facts: FoodFacts,
    pub profile: NutrientProfile,
    pub attrs: UserAttributes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoreBreakdown {
    pub similarity: f64,
    pub preference: f64,
    pub group: f64,
    pub availability: f64,
    /// `None` = sin dato (no cuenta y los demás pesos se renormalizan).
    pub price: Option<f64>,
    pub prep_time: Option<f64>,
    pub total: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankedSubstitute {
    pub candidate: SubstituteCandidate,
    pub verdict: Verdict,
    pub score: ScoreBreakdown,
}

/// Similitud 0–1 entre perfiles: 1 / (1 + d / 10), con d la distancia euclídea entre
/// (proteína, HC, grasa, fibra en g/100 g; energía en kcal/10 por 100 g). La fibra solo cuenta si
/// ambos la tienen.
pub fn similarity(a: &NutrientProfile, b: &NutrientProfile) -> f64 {
    let mut d2 = (a.protein - b.protein).powi(2)
        + (a.carbohydrate - b.carbohydrate).powi(2)
        + (a.fat - b.fat).powi(2)
        + ((a.energy_kcal - b.energy_kcal) / 10.0).powi(2);
    if let (Some(x), Some(y)) = (a.fiber, b.fiber) {
        d2 += (x - y).powi(2);
    }
    1.0 / (1.0 + d2.sqrt() / 10.0)
}

fn same_group(a: &FoodFacts, b: &FoodFacts) -> bool {
    (a.food_group_id.is_some() && a.food_group_id == b.food_group_id)
        || (a.category.is_some() && a.category == b.category)
}

pub fn score(
    original: &SubstituteCandidate,
    c: &SubstituteCandidate,
    v: &Verdict,
) -> ScoreBreakdown {
    let similarity = similarity(&original.profile, &c.profile);
    let preference = level_score(v.level);
    let group = if same_group(&original.facts, &c.facts) {
        1.0
    } else {
        0.0
    };
    let availability = availability_score(v);
    let price = match (original.attrs.price_per_kg, c.attrs.price_per_kg) {
        (Some(o), Some(p)) if o > 0.0 && p > 0.0 => Some((o / p).min(1.0)),
        _ => None,
    };
    let prep_time = c
        .attrs
        .prep_minutes
        .map(|m| 1.0 / (1.0 + f64::from(m) / 30.0));
    let mut parts = vec![
        (W_SIMILARITY, similarity),
        (W_PREFERENCE, preference),
        (W_GROUP, group),
        (W_AVAILABILITY, availability),
    ];
    parts.extend(price.map(|p| (W_PRICE, p)));
    parts.extend(prep_time.map(|t| (W_PREP_TIME, t)));
    let wsum: f64 = parts.iter().map(|(w, _)| w).sum();
    let total = parts.iter().map(|(w, s)| w * s).sum::<f64>() / wsum;
    ScoreBreakdown {
        similarity,
        preference,
        group,
        availability,
        price,
        prep_time,
        total,
    }
}

/// Alternativas permitidas, disponibles y distintas del original, de mejor a peor.
pub fn rank_substitutes(
    original: &SubstituteCandidate,
    candidates: Vec<SubstituteCandidate>,
    ctx: &PreferenceContext,
    limit: usize,
) -> Vec<RankedSubstitute> {
    let mut out: Vec<RankedSubstitute> = candidates
        .into_iter()
        .filter(|c| c.facts.id != original.facts.id)
        .filter_map(|c| {
            let verdict = evaluate(&c.facts, ctx);
            if !verdict.allowed || verdict.availability == Some(Availability::Unavailable) {
                return None;
            }
            let score = score(original, &c, &verdict);
            Some(RankedSubstitute {
                candidate: c,
                verdict,
                score,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        b.score
            .total
            .total_cmp(&a.score.total)
            .then_with(|| a.candidate.facts.id.cmp(&b.candidate.facts.id))
    });
    out.truncate(limit);
    out
}

/// Gramos del sustituto que aportan la misma energía que el ingrediente original.
pub fn equal_energy_amount(original_kcal: f64, candidate: &NutrientProfile) -> Option<f64> {
    (candidate.energy_kcal > 0.0 && original_kcal > 0.0)
        .then(|| original_kcal / candidate.energy_kcal * 100.0)
}

#[cfg(test)]
mod tests {
    use super::super::model::tests::{ctx, facts};
    use super::*;
    use crate::domain::foods::{Allergen, Origin, PreferenceLevel};

    fn cand(id: &str, p: f64, c: f64, f: f64, kcal: f64) -> SubstituteCandidate {
        let mut facts = facts(id, Some(Origin::Plant), &[]);
        facts.food_group_id = Some("g1".into());
        SubstituteCandidate {
            facts,
            profile: NutrientProfile {
                energy_kcal: kcal,
                protein: p,
                carbohydrate: c,
                fat: f,
                fiber: None,
            },
            attrs: UserAttributes::default(),
        }
    }

    #[test]
    fn similitud_solo_por_perfil() {
        let chicken = cand("chicken", 31.0, 0.0, 3.6, 165.0);
        let tuna = cand("tuna", 29.0, 0.0, 1.0, 132.0);
        let rice = cand("rice", 2.7, 28.0, 0.3, 130.0);
        assert!(
            similarity(&chicken.profile, &tuna.profile)
                > similarity(&chicken.profile, &rice.profile)
        );
        assert!((similarity(&chicken.profile, &chicken.profile) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn nombres_parecidos_no_implican_equivalencia() {
        // Misma familia de nombre, perfiles distintos: puntúa por el perfil, no por el nombre.
        let milk = cand("milk-whole", 3.3, 4.6, 3.3, 61.0);
        let coconut = cand("coconut-milk", 2.3, 6.0, 24.0, 230.0);
        let soy = cand("soy-drink", 3.3, 1.8, 1.8, 43.0);
        assert!(
            similarity(&milk.profile, &soy.profile) > similarity(&milk.profile, &coconut.profile)
        );
    }

    #[test]
    fn excluye_bloqueados_y_renormaliza_sin_precio() {
        let orig = cand("chicken", 31.0, 0.0, 3.6, 165.0);
        let mut nuts = cand("nuts", 15.0, 14.0, 65.0, 654.0);
        nuts.facts.allergens = vec![Allergen::TreeNuts];
        let tuna = cand("tuna", 29.0, 0.0, 1.0, 132.0);
        let mut c = ctx();
        c.restrictions.allergies.allergens = vec![Allergen::TreeNuts];
        c.pantry.insert("tuna".into());
        let r = rank_substitutes(&orig, vec![nuts, tuna, orig.clone()], &c, 10);
        assert_eq!(r.len(), 1);
        let s = &r[0].score;
        assert!(s.price.is_none() && s.prep_time.is_none());
        let expected = (W_SIMILARITY * s.similarity
            + W_PREFERENCE * s.preference
            + W_GROUP * 1.0
            + W_AVAILABILITY * 1.0)
            / (W_SIMILARITY + W_PREFERENCE + W_GROUP + W_AVAILABILITY);
        assert!((s.total - expected).abs() < 1e-12);
    }

    #[test]
    fn preferencia_y_precio_cuentan() {
        let mut orig = cand("chicken", 31.0, 0.0, 3.6, 165.0);
        orig.attrs.price_per_kg = Some(8.0);
        let mut a = cand("a", 29.0, 0.0, 1.0, 132.0);
        a.attrs.price_per_kg = Some(16.0);
        let b = cand("b", 29.0, 0.0, 1.0, 132.0);
        let mut c = ctx();
        c.food_levels.insert("b".into(), PreferenceLevel::Love);
        let r = rank_substitutes(&orig, vec![a, b], &c, 10);
        assert_eq!(r[0].candidate.facts.id, "b");
        assert_eq!(r[1].score.price, Some(0.5));
    }

    #[test]
    fn gramos_de_igual_energia() {
        let p = NutrientProfile {
            energy_kcal: 132.0,
            protein: 29.0,
            carbohydrate: 0.0,
            fat: 1.0,
            fiber: None,
        };
        assert!((equal_energy_amount(247.5, &p).unwrap() - 187.5).abs() < 1e-9);
        assert!(equal_energy_amount(0.0, &p).is_none());
    }
}
