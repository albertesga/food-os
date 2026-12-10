//! Datos de etiqueta: conversión por ración → por 100 g/100 ml y sal↔sodio.
use super::model::{NutrientValue, ValueStatus};

/// [EU1169-I] Anexo I, punto 11: "sal = sodio × 2,5". Sodio en mg, sal en g.
pub const SALT_PER_SODIUM: f64 = 2.5;

pub fn salt_g_from_sodium_mg(sodium_mg: f64) -> f64 {
    sodium_mg / 1000.0 * SALT_PER_SODIUM
}

pub fn sodium_mg_from_salt_g(salt_g: f64) -> f64 {
    salt_g / SALT_PER_SODIUM * 1000.0
}

/// Si falta sal o sodio y el otro tiene valor, lo calcula y lo marca como calculado.
pub fn derive_salt_sodium(nutrients: &mut Vec<NutrientValue>) {
    let get = |n: &Vec<NutrientValue>, c: &str| n.iter().find(|x| x.code == c).cloned();
    let (sodium, salt) = (get(nutrients, "sodium"), get(nutrients, "salt"));
    match (sodium, salt) {
        (
            Some(NutrientValue {
                value: Some(na), ..
            }),
            None,
        ) => nutrients.push(NutrientValue {
            code: "salt".into(),
            value: Some(salt_g_from_sodium_mg(na)),
            status: ValueStatus::Calculated,
            derivation: Some("sal = sodio × 2,5 (Reglamento (UE) 1169/2011, anexo I)".into()),
        }),
        (None, Some(NutrientValue { value: Some(s), .. })) => nutrients.push(NutrientValue {
            code: "sodium".into(),
            value: Some(sodium_mg_from_salt_g(s)),
            status: ValueStatus::Calculated,
            derivation: Some("sodio = sal / 2,5 (Reglamento (UE) 1169/2011, anexo I)".into()),
        }),
        _ => {}
    }
}

/// Valor por ración → por 100 (g o ml). `serving` en la misma unidad que la base.
pub fn per_100(value_per_serving: f64, serving: f64) -> Option<f64> {
    (serving.is_finite() && serving > 0.0 && value_per_serving.is_finite())
        .then(|| value_per_serving * 100.0 / serving)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn etiqueta_por_30_g() {
        assert_eq!(per_100(6.0, 30.0), Some(20.0));
        assert_eq!(per_100(6.0, 0.0), None);
    }

    #[test]
    fn sal_y_sodio() {
        assert!((salt_g_from_sodium_mg(400.0) - 1.0).abs() < 1e-12);
        assert!((sodium_mg_from_salt_g(1.0) - 400.0).abs() < 1e-9);
        let mut n = vec![NutrientValue {
            code: "salt".into(),
            value: Some(1.0),
            status: ValueStatus::Label,
            derivation: None,
        }];
        derive_salt_sodium(&mut n);
        let na = n.iter().find(|x| x.code == "sodium").unwrap();
        assert_eq!(na.status, ValueStatus::Calculated);
        assert!((na.value.unwrap() - 400.0).abs() < 1e-9);
    }

    #[test]
    fn no_sobrescribe_si_hay_ambos() {
        let mk = |c: &str, v| NutrientValue {
            code: c.into(),
            value: Some(v),
            status: ValueStatus::Reported,
            derivation: None,
        };
        let mut n = vec![mk("salt", 1.2), mk("sodium", 400.0)];
        derive_salt_sodium(&mut n);
        assert_eq!(n.len(), 2);
    }
}
