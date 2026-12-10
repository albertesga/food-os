//! Estado de preparación a partir de palabras explícitas de la descripción de la fuente.
//! Nunca se deduce de otro registro. Si no hay palabra explícita: `Unspecified`.
use super::model::PreparationState;

/// Inglés (USDA, Open Food Facts) y español (plantilla). De más a menos específico.
const RULES: &[(PreparationState, &[&str])] = &[
    (
        PreparationState::Boiled,
        &["boiled", "hervido", "hervida", "hervidos", "hervidas"],
    ),
    (
        PreparationState::Grilled,
        &["grilled", "broiled", "plancha", "parrilla"],
    ),
    (
        PreparationState::Roasted,
        &[
            "roasted", "baked", "asado", "asada", "asados", "asadas", "horneado", "horneada",
        ],
    ),
    (
        PreparationState::Fried,
        &["fried", "frito", "frita", "fritos", "fritas"],
    ),
    (
        PreparationState::Drained,
        &[
            "drained",
            "escurrido",
            "escurrida",
            "escurridos",
            "escurridas",
        ],
    ),
    (
        PreparationState::Cooked,
        &[
            "cooked",
            "cocinado",
            "cocinada",
            "cocinados",
            "cocinadas",
            "cocido",
            "cocida",
            "cocidos",
            "cocidas",
        ],
    ),
    (
        PreparationState::Frozen,
        &[
            "frozen",
            "congelado",
            "congelada",
            "congelados",
            "congeladas",
        ],
    ),
    (
        PreparationState::Dried,
        &[
            "dried",
            "dehydrated",
            "dry",
            "seco",
            "seca",
            "secos",
            "secas",
            "deshidratado",
            "deshidratada",
        ],
    ),
    (
        PreparationState::Raw,
        &["raw", "crudo", "cruda", "crudos", "crudas"],
    ),
];

pub fn infer(description: &str) -> PreparationState {
    let words = super::text::tokens(description);
    for (state, keys) in RULES {
        if words.iter().any(|w| keys.contains(&w.as_str())) {
            return *state;
        }
    }
    PreparationState::Unspecified
}

pub fn parse(s: &str) -> Option<PreparationState> {
    let t = super::text::normalize(s);
    if t.is_empty() {
        return None;
    }
    if let Some(p) = super::model::enum_parse::<PreparationState>(&t) {
        return Some(p);
    }
    let inferred = infer(&t);
    (inferred != PreparationState::Unspecified).then_some(inferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arroz_crudo_y_cocido_son_distintos() {
        assert_eq!(
            infer("Rice, white, long-grain, regular, raw, enriched"),
            PreparationState::Raw
        );
        assert_eq!(
            infer("Rice, white, long-grain, regular, enriched, cooked"),
            PreparationState::Cooked
        );
    }

    #[test]
    fn mas_especifico_gana() {
        assert_eq!(
            infer("Broccoli, frozen, chopped, cooked, boiled, drained, without salt"),
            PreparationState::Boiled
        );
        assert_eq!(
            infer("Chickpeas, mature seeds, canned, drained solids"),
            PreparationState::Drained
        );
        assert_eq!(
            infer("Peanuts, all types, dry-roasted, with salt"),
            PreparationState::Roasted
        );
    }

    #[test]
    fn sin_palabra_explicita() {
        assert_eq!(infer("Hummus, commercial"), PreparationState::Unspecified);
    }

    #[test]
    fn parse_codigo_o_texto() {
        assert_eq!(parse("boiled"), Some(PreparationState::Boiled));
        assert_eq!(parse("Hervido"), Some(PreparationState::Boiled));
        assert_eq!(parse("as_sold"), Some(PreparationState::AsSold));
        assert_eq!(parse(""), None);
        assert_eq!(parse("xyz"), None);
    }
}
