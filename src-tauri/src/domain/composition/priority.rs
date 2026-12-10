//! Regla de prioridad entre registros que describen el mismo alimento en el mismo estado, y
//! clasificación de duplicados en importaciones. Determinista.
use std::cmp::Ordering;

use super::model::{NutrientValue, SourceType, VerificationStatus};

/// Rango por tipo de fuente para alimentos genéricos (menor = preferido).
/// 1 genéricos locales verificados, 2 oficiales analíticos, 3 oficiales compilados,
/// 4 etiqueta del fabricante, 5 colaborativos. El catálogo no tiene valores.
pub fn generic_rank(t: SourceType) -> u8 {
    match t {
        SourceType::OfficialGenericLocal => 1,
        SourceType::OfficialAnalytical => 2,
        SourceType::OfficialCompiled => 3,
        SourceType::ManufacturerLabel => 4,
        SourceType::Crowdsourced => 5,
        SourceType::UserEntered => 6,
        SourceType::Catalog => 9,
    }
}

/// Para un código de barras concreto, la etiqueta del fabricante va primero.
pub fn barcode_rank(t: SourceType) -> u8 {
    match t {
        SourceType::ManufacturerLabel => 1,
        SourceType::Crowdsourced => 2,
        other => 2 + generic_rank(other),
    }
}

/// Calidad y confianza por defecto según el tipo de fuente (clasificación interna de FOOD OS).
pub fn default_quality(t: SourceType) -> (&'static str, &'static str) {
    match t {
        SourceType::OfficialGenericLocal | SourceType::OfficialAnalytical => ("A", "high"),
        SourceType::OfficialCompiled => ("B", "medium"),
        SourceType::ManufacturerLabel => ("B", "medium"),
        SourceType::UserEntered => ("C", "medium"),
        SourceType::Crowdsourced | SourceType::Catalog => ("D", "low"),
    }
}

pub fn default_verification(t: SourceType) -> VerificationStatus {
    match t {
        SourceType::Crowdsourced => VerificationStatus::Unverified,
        SourceType::UserEntered => VerificationStatus::UserEntered,
        SourceType::Catalog => VerificationStatus::NotApplicable,
        _ => VerificationStatus::Official,
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub food_id: String,
    pub source_type: SourceType,
    pub verification: VerificationStatus,
    /// Elegido explícitamente por el usuario (alimento personalizado o vínculo manual).
    pub user_choice: bool,
    pub obtained_at: String,
}

/// Ordena candidatos: elección del usuario; tipo de fuente (o regla de código de barras);
/// verificado antes que no verificado; más reciente; id.
pub fn rank(mut c: Vec<Candidate>, by_barcode: bool) -> Vec<Candidate> {
    let r = |x: &Candidate| {
        if by_barcode {
            barcode_rank(x.source_type)
        } else {
            generic_rank(x.source_type)
        }
    };
    let verified = |x: &Candidate| {
        !matches!(
            x.verification,
            VerificationStatus::Official | VerificationStatus::UserVerified
        )
    };
    c.sort_by(|a, b| {
        b.user_choice
            .cmp(&a.user_choice)
            .then(r(a).cmp(&r(b)))
            .then(verified(a).cmp(&verified(b)))
            .then(b.obtained_at.cmp(&a.obtained_at))
            .then(a.food_id.cmp(&b.food_id))
    });
    c
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportOutcome {
    New,
    /// Misma identidad y mismos valores: se omite.
    Duplicate,
    /// Misma identidad y valores distintos: no se sobrescribe.
    Conflict,
}

fn same_values(a: &[NutrientValue], b: &[NutrientValue]) -> bool {
    let key = |v: &NutrientValue| (v.code.clone(), v.value.map(f64::to_bits), v.status);
    let mut x: Vec<_> = a.iter().map(key).collect();
    let mut y: Vec<_> = b.iter().map(key).collect();
    x.sort_by(|p, q| p.0.cmp(&q.0).then(Ordering::Equal));
    y.sort_by(|p, q| p.0.cmp(&q.0).then(Ordering::Equal));
    x == y
}

pub fn classify(existing: Option<&[NutrientValue]>, incoming: &[NutrientValue]) -> ImportOutcome {
    match existing {
        None => ImportOutcome::New,
        Some(e) if same_values(e, incoming) => ImportOutcome::Duplicate,
        Some(_) => ImportOutcome::Conflict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::composition::model::ValueStatus;

    fn cand(id: &str, t: SourceType, v: VerificationStatus) -> Candidate {
        Candidate {
            food_id: id.into(),
            source_type: t,
            verification: v,
            user_choice: false,
            obtained_at: "2026-12-10".into(),
        }
    }

    #[test]
    fn genericos_verificados_antes_que_colaborativos() {
        let r = rank(
            vec![
                cand(
                    "off:1",
                    SourceType::Crowdsourced,
                    VerificationStatus::Unverified,
                ),
                cand(
                    "bedca:1",
                    SourceType::OfficialGenericLocal,
                    VerificationStatus::Official,
                ),
                cand(
                    "usda:1",
                    SourceType::OfficialAnalytical,
                    VerificationStatus::Official,
                ),
                cand(
                    "fndds:1",
                    SourceType::OfficialCompiled,
                    VerificationStatus::Official,
                ),
            ],
            false,
        );
        let ids: Vec<_> = r.iter().map(|c| c.food_id.as_str()).collect();
        assert_eq!(ids, ["bedca:1", "usda:1", "fndds:1", "off:1"]);
    }

    #[test]
    fn por_codigo_de_barras_gana_el_fabricante() {
        let r = rank(
            vec![
                cand(
                    "off:1",
                    SourceType::Crowdsourced,
                    VerificationStatus::Unverified,
                ),
                cand(
                    "usda-branded:1",
                    SourceType::ManufacturerLabel,
                    VerificationStatus::Official,
                ),
            ],
            true,
        );
        assert_eq!(r[0].food_id, "usda-branded:1");
    }

    #[test]
    fn eleccion_del_usuario_primero_y_orden_determinista() {
        let mut u = cand(
            "custom:1",
            SourceType::UserEntered,
            VerificationStatus::UserEntered,
        );
        u.user_choice = true;
        let a = vec![
            cand(
                "b",
                SourceType::OfficialAnalytical,
                VerificationStatus::Official,
            ),
            u.clone(),
            cand(
                "a",
                SourceType::OfficialAnalytical,
                VerificationStatus::Official,
            ),
        ];
        let r = rank(a, false);
        assert_eq!(
            r.iter().map(|c| c.food_id.as_str()).collect::<Vec<_>>(),
            ["custom:1", "a", "b"]
        );
    }

    #[test]
    fn duplicado_y_conflicto() {
        let v = |x| {
            vec![NutrientValue {
                code: "protein".into(),
                value: Some(x),
                status: ValueStatus::Reported,
                derivation: None,
            }]
        };
        assert_eq!(classify(None, &v(1.0)), ImportOutcome::New);
        assert_eq!(classify(Some(&v(1.0)), &v(1.0)), ImportOutcome::Duplicate);
        assert_eq!(classify(Some(&v(1.0)), &v(2.0)), ImportOutcome::Conflict);
    }
}
