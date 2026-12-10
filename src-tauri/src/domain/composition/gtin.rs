//! Validación de códigos de barras GTIN-8/12/13/14 con dígito de control módulo 10 [GS1]:
//! desde el dígito anterior al de control y hacia la izquierda, pesos alternos 3 y 1;
//! el dígito de control es (10 − suma mod 10) mod 10.

pub fn is_valid(code: &str) -> bool {
    let len = code.len();
    if !matches!(len, 8 | 12 | 13 | 14) || !code.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let digits: Vec<u32> = code.bytes().map(|b| (b - b'0') as u32).collect();
    let (body, check) = digits.split_at(len - 1);
    let sum: u32 = body
        .iter()
        .rev()
        .enumerate()
        .map(|(i, d)| if i % 2 == 0 { d * 3 } else { *d })
        .sum();
    (10 - sum % 10) % 10 == check[0]
}

/// Normaliza: quita espacios y guiones. No rellena con ceros.
pub fn normalize(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gtin_validos() {
        // Ejemplos con dígito de control calculado a mano.
        assert!(is_valid("4006381333931")); // GTIN-13
        assert!(is_valid("96385074")); // GTIN-8
        assert!(is_valid("036000291452")); // GTIN-12 (UPC-A)
        assert!(is_valid("10036000291459")); // GTIN-14
    }

    #[test]
    fn gtin_invalidos() {
        assert!(!is_valid("4006381333932"));
        assert!(!is_valid("12345"));
        assert!(!is_valid("40063813339AB"));
    }
}
