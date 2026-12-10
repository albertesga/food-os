//! Normalización de texto para búsquedas e identidad: minúsculas, sin tildes, espacios simples.

fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

pub fn normalize(s: &str) -> String {
    let lower = s.to_lowercase();
    let folded: String = lower.chars().map(fold).collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Palabras para la búsqueda FTS: solo alfanuméricos, sin tildes.
pub fn tokens(s: &str) -> Vec<String> {
    normalize(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Limpia un nombre visible: recorta y colapsa espacios.
pub fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_tildes_y_mayusculas() {
        assert_eq!(normalize("  Plátano  de Canarias "), "platano de canarias");
        assert_eq!(normalize("ÑANDÚ"), "nandu");
    }

    #[test]
    fn tokens_ignoran_puntuacion() {
        assert_eq!(
            tokens("Rice, white; cooked"),
            vec!["rice", "white", "cooked"]
        );
    }
}
