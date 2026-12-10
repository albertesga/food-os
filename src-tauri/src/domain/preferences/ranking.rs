//! Filtrado y ranking reutilizables por el constructor y por el futuro generador de comidas.
//! Las exclusiones estrictas se aplican siempre antes (un bloqueado nunca es candidato).
//! Pesos y puntuaciones: *criterio FOOD OS* (ordenación de producto, no recomendación científica).
use super::model::{evaluate, Availability, FoodFacts, PreferenceContext, Verdict};
use crate::domain::foods::PreferenceLevel;

/// Puntuación 0–1 de la preferencia blanda.
pub fn level_score(l: PreferenceLevel) -> f64 {
    match l {
        PreferenceLevel::Love => 1.0,
        PreferenceLevel::Like => 0.75,
        PreferenceLevel::Neutral => 0.5,
        PreferenceLevel::Dislike => 0.1,
        PreferenceLevel::Exclude => 0.0,
    }
}

/// Puntuación 0–1 de disponibilidad: la despensa y «siempre en casa» primero.
pub fn availability_score(v: &Verdict) -> f64 {
    if v.in_pantry {
        return 1.0;
    }
    match v.availability {
        Some(Availability::Always) => 1.0,
        Some(Availability::Usually) => 0.7,
        None | Some(Availability::BuyWhenNeeded) => 0.4,
        Some(Availability::Unavailable) => 0.0,
    }
}

/// Candidatos permitidos (sin exclusiones estrictas) y no marcados como no disponibles.
pub fn filter_candidates<'a>(
    foods: &'a [FoodFacts],
    ctx: &PreferenceContext,
) -> Vec<(&'a FoodFacts, Verdict)> {
    foods
        .iter()
        .map(|f| (f, evaluate(f, ctx)))
        .filter(|(_, v)| v.allowed && v.availability != Some(Availability::Unavailable))
        .collect()
}

/// Ordena candidatos ya filtrados: 0,6 preferencia + 0,4 disponibilidad; empate por nombre.
pub fn rank_candidates(mut items: Vec<(&FoodFacts, Verdict)>) -> Vec<(&FoodFacts, Verdict, f64)> {
    items.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    let mut out: Vec<_> = items
        .into_iter()
        .map(|(f, v)| {
            let s = 0.6 * level_score(v.level) + 0.4 * availability_score(&v);
            (f, v, s)
        })
        .collect();
    out.sort_by(|a, b| b.2.total_cmp(&a.2));
    out
}

#[cfg(test)]
mod tests {
    use super::super::model::tests::{ctx, facts};
    use super::*;
    use crate::domain::foods::{Allergen, Origin};

    #[test]
    fn despensa_primero_a_igualdad() {
        let foods = vec![
            facts("a", Some(Origin::Plant), &[]),
            facts("b", Some(Origin::Plant), &[]),
        ];
        let mut c = ctx();
        c.pantry.insert("b".into());
        let r = rank_candidates(filter_candidates(&foods, &c));
        assert_eq!(r[0].0.id, "b");
    }

    #[test]
    fn bloqueados_y_no_disponibles_fuera() {
        let foods = vec![
            facts("nuez", Some(Origin::Plant), &[Allergen::TreeNuts]),
            facts("pan", Some(Origin::Plant), &[]),
            facts("arroz", Some(Origin::Plant), &[]),
        ];
        let mut c = ctx();
        c.restrictions.allergies.allergens = vec![Allergen::TreeNuts];
        c.availability
            .insert("pan".into(), Availability::Unavailable);
        let r = filter_candidates(&foods, &c);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0.id, "arroz");
    }
}
