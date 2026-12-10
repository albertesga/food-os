//! Propuesta prerrellenada para revisar alérgenos y origen de un registro importado.
//!
//! Es solo una ayuda para la revisión del usuario (decisión de Tito, 2026-12-10, opción A): nunca
//! marca un registro como revisado ni quita bloqueos. Fuentes: concepto vinculado (catálogo de la
//! Fase 1) y un mapeo fijo de grupos de alimentos de USDA FoodData Central, que solo añade.
use serde::{Deserialize, Serialize};

use crate::domain::foods::{Allergen, Origin};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewHint {
    pub origin: Option<Origin>,
    pub allergens: Vec<Allergen>,
    /// De dónde sale cada parte de la propuesta, para mostrarlo al usuario.
    pub reasons: Vec<String>,
}

/// Grupo USDA (nombre en minúsculas, contiene) → origen y alérgenos probables.
const GROUPS: &[(&str, Option<Origin>, &[Allergen])] = &[
    (
        "dairy and egg",
        Some(Origin::Dairy),
        &[Allergen::Milk, Allergen::Eggs],
    ),
    (
        "finfish and shellfish",
        Some(Origin::FishSeafood),
        &[Allergen::Fish, Allergen::Crustaceans, Allergen::Molluscs],
    ),
    ("poultry", Some(Origin::Meat), &[]),
    ("beef", Some(Origin::Meat), &[]),
    ("pork", Some(Origin::Meat), &[]),
    ("lamb, veal", Some(Origin::Meat), &[]),
    ("sausages and luncheon", Some(Origin::Meat), &[]),
    (
        "nut and seed",
        Some(Origin::Plant),
        &[Allergen::TreeNuts, Allergen::Sesame],
    ),
    (
        "legumes",
        Some(Origin::Plant),
        &[Allergen::Peanuts, Allergen::Soybeans, Allergen::Lupin],
    ),
    (
        "cereal grains and pasta",
        Some(Origin::Plant),
        &[Allergen::GlutenCereals],
    ),
    ("breakfast cereals", None, &[Allergen::GlutenCereals]),
    (
        "baked products",
        None,
        &[Allergen::GlutenCereals, Allergen::Eggs, Allergen::Milk],
    ),
    ("vegetables", Some(Origin::Plant), &[]),
    ("fruits", Some(Origin::Plant), &[]),
    ("spices and herbs", Some(Origin::Plant), &[]),
];

pub fn review_hint(
    concept: Option<(&str, Origin, &[Allergen])>,
    group_name: Option<&str>,
) -> ReviewHint {
    let mut h = ReviewHint {
        origin: None,
        allergens: vec![],
        reasons: vec![],
    };
    if let Some((name, origin, allergens)) = concept {
        h.origin = Some(origin);
        h.allergens.extend_from_slice(allergens);
        h.reasons
            .push(format!("Concepto vinculado del catálogo: {name}"));
    }
    if let Some(g) = group_name {
        let lower = g.to_lowercase();
        if let Some((_, origin, allergens)) = GROUPS.iter().find(|(k, _, _)| lower.contains(k)) {
            if h.origin.is_none() {
                h.origin = *origin;
            }
            for a in *allergens {
                if !h.allergens.contains(a) {
                    h.allergens.push(*a);
                }
            }
            h.reasons.push(format!(
                "Grupo de la fuente «{g}»: alérgenos probables, compruébalos en el envase"
            ));
        }
    }
    h.allergens.sort_by_key(|a| a.as_str());
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grupo_solo_anade() {
        let h = review_hint(
            Some(("Queso fresco", Origin::Dairy, &[Allergen::Milk])),
            Some("Dairy and Egg Products"),
        );
        assert_eq!(h.origin, Some(Origin::Dairy));
        assert!(h.allergens.contains(&Allergen::Milk) && h.allergens.contains(&Allergen::Eggs));
        assert_eq!(h.reasons.len(), 2);
    }

    #[test]
    fn sin_datos() {
        let h = review_hint(None, Some("Beverages"));
        assert!(h.origin.is_none() && h.allergens.is_empty() && h.reasons.is_empty());
    }
}
