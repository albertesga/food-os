//! Rol culinario SUGERIDO para un registro sin rol (los importados de USDA no lo traen). Port de
//! `src/features/meal-builder/roles.ts` (Fase 4): misma heurística de presentación por nombre,
//! categoría de FOOD OS y grupo de la fuente. No afecta a los nutrientes; el usuario puede cambiarlo
//! en el constructor.
use crate::domain::engine::food::CulinaryRole;

fn normalize(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

fn by_category(c: &str) -> Option<CulinaryRole> {
    use CulinaryRole::*;
    Some(match c {
        "cereals_grains" | "potatoes_tubers" => Carbohydrate,
        "legumes" => LegumeMixed,
        "meat_poultry" | "fish_seafood" | "eggs" | "plant_proteins" => Protein,
        "vegetables" => Vegetable,
        "fruit" => Fruit,
        "oils_fats" => AddedFat,
        "sauces_condiments" => Condiment,
        _ => return None,
    })
}

/// ¿Empieza alguna palabra del nombre por alguno de los prefijos? (equivale a `\b(prefijo)`).
fn word_starts(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| {
        name.match_indices(p).any(|(i, _)| {
            i == 0
                || !name[..i]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric())
        })
    })
}

const CARB_WORDS: &[&str] = &[
    "potato",
    "patata",
    "sweet potato",
    "boniato",
    "rice",
    "arroz",
    "pasta",
    "spaghetti",
    "macaroni",
    "noodle",
    "bread",
    "pan ",
    "quinoa",
    "couscous",
    "oat",
    "avena",
    "bulgur",
    "tortilla",
];
const FAT_WORDS: &[&str] = &["olive oil", "aceite", "butter", "mantequilla", "oil,"];

pub fn suggest_role(
    name: &str,
    category: Option<&str>,
    group: Option<&str>,
) -> Option<CulinaryRole> {
    use CulinaryRole::*;
    let name = format!(" {}", normalize(name));
    if word_starts(&name, CARB_WORDS) {
        return Some(Carbohydrate);
    }
    if word_starts(&name, FAT_WORDS) {
        return Some(AddedFat);
    }
    if let Some(r) = category.and_then(by_category) {
        return Some(r);
    }
    let g = normalize(group.unwrap_or(""));
    if g.is_empty() {
        return None;
    }
    let has = |ws: &[&str]| ws.iter().any(|w| g.contains(w));
    if has(&["legume"]) {
        Some(LegumeMixed)
    } else if has(&["vegetable"]) {
        Some(Vegetable)
    } else if has(&["fruit"]) {
        Some(Fruit)
    } else if has(&[
        "poultry",
        "beef",
        "pork",
        "lamb",
        "veal",
        "game",
        "finfish",
        "shellfish",
        "sausage",
        "egg",
    ]) {
        Some(Protein)
    } else if has(&["cereal", "grain", "pasta", "baked"]) {
        Some(Carbohydrate)
    } else if has(&["fats and oils"]) {
        Some(AddedFat)
    } else if has(&["spice", "herb", "sauce", "gravies"]) {
        Some(Condiment)
    } else if has(&["meals", "entree", "side dish", "fast food", "restaurant"]) {
        Some(LegumeMixed)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CulinaryRole::*;

    #[test]
    fn mismos_casos_que_el_frontend() {
        assert_eq!(
            suggest_role(
                "Potatoes, boiled",
                None,
                Some("Vegetables and Vegetable Products")
            ),
            Some(Carbohydrate)
        );
        assert_eq!(
            suggest_role(
                "Broccoli, raw",
                None,
                Some("Vegetables and Vegetable Products")
            ),
            Some(Vegetable)
        );
        assert_eq!(
            suggest_role("Garbanzos", Some("legumes"), None),
            Some(LegumeMixed)
        );
        assert_eq!(suggest_role("Algo raro", None, None), None);
        assert_eq!(
            suggest_role("Oil, olive, salad or cooking", None, Some("Fats and Oils")),
            Some(AddedFat)
        );
        // «boat» no es avena: el prefijo tiene que empezar palabra.
        assert_eq!(suggest_role("Boat snack", None, None), None);
    }
}
