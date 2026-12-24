//! Recetas casi iguales (cambio expand-healthy-recipes). Criterio editorial de FOOD OS para el
//! catálogo incluido: no es un cálculo nutricional ni se usa en la app en marcha.
use std::collections::HashSet;

use super::{Catalog, Recipe};
use crate::domain::engine::CulinaryRole;

/// Coincidencia de alimentos principales a partir de la que dos recetas del mismo tipo y formato
/// se consideran repetidas.
pub const MAX_SIMILARITY: f64 = 0.75;

/// Aromas y aliños que no distinguen un plato de otro.
const AROMATICS: [&str; 8] = [
    "olive-oil",
    "sesame-oil",
    "garlic",
    "onion",
    "red-onion",
    "spring-onion",
    "sesame-seeds",
    "capers",
];
const STATES: [&str; 6] = [
    "-cooked", "-raw", "-baked", "-boiled", "-roasted", "-canned",
];

/// Alimentos que definen el plato, sin distinguir crudo de cocinado.
fn main_foods<'a>(c: &'a Catalog, r: &'a Recipe) -> HashSet<&'a str> {
    r.ingredients
        .iter()
        .filter(|i| {
            !AROMATICS.contains(&i.key.as_str())
                && !matches!(
                    c.def(&i.key).role,
                    CulinaryRole::Condiment | CulinaryRole::Other
                )
        })
        .map(|i| match &c.def(&i.key).concept_id {
            Some(concept) => concept.as_str(),
            None => STATES
                .iter()
                .find_map(|s| i.key.strip_suffix(s))
                .unwrap_or(&i.key),
        })
        .collect()
}

/// Índice de Jaccard de los alimentos principales, en [0, 1].
pub fn similarity(c: &Catalog, a: &Recipe, b: &Recipe) -> f64 {
    let (a, b) = (main_foods(c, a), main_foods(c, b));
    let union = a.union(&b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / union as f64
}

/// Parejas del mismo tipo y formato que alcanzan `MAX_SIMILARITY`.
pub fn near_duplicates(c: &Catalog) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    for (i, a) in c.recipes.iter().enumerate() {
        for b in &c.recipes[i + 1..] {
            if a.kind == b.kind && a.format == b.format && similarity(c, a, b) >= MAX_SIMILARITY {
                out.push((a.id.as_str(), b.id.as_str()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::recipes::catalog;

    #[test]
    fn catalogo_sin_recetas_casi_iguales() {
        let dup = near_duplicates(catalog().unwrap());
        assert!(dup.is_empty(), "{dup:?}");
    }

    #[test]
    fn ignora_alinos_y_estado_de_cocinado() {
        let c = catalog().unwrap();
        let base = c.recipe("gazpacho").unwrap();
        let mut same = base.clone();
        for i in &mut same.ingredients {
            if i.key == "tomato" {
                i.key = "cherry-tomato".into();
            }
        }
        same.ingredients.retain(|i| i.key != "olive-oil");
        assert_eq!(similarity(c, base, &same), 1.0);
        assert!(similarity(c, base, c.recipe("lentil-stew").unwrap()) < 0.5);
    }
}
