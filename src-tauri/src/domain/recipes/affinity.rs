//! % de afinidad de una receta según las preferencias del usuario (Fase 5).
//!
//! *Criterio FOOD OS* (no es una cifra científica): media ponderada del nivel de preferencia de
//! cada ingrediente, con los mismos valores que `preferences::ranking::level_score`
//! (Favorito 1,0 · Me gusta 0,75 · Neutral 0,5 · No me gusta 0,1). Peso √g, ×0,5 para condimentos
//! y grasas añadidas para que 5 g de aceite no pesen como 150 g de pollo sin ignorarlos.
//! Un ingrediente bloqueado (alergia, patrón, exclusión) deja la receta «No apta» y sin %.
use serde::Serialize;

use crate::domain::engine::CulinaryRole;
use crate::domain::foods::{BlockKind, PreferenceLevel};
use crate::domain::preferences::{ranking::level_score, Verdict};

#[derive(Debug, Clone)]
pub struct ScoredItem<'a> {
    pub name: &'a str,
    pub grams: f64,
    pub role: CulinaryRole,
    pub verdict: &'a Verdict,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FitIssue {
    pub ingredient: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeFit {
    pub suitable: bool,
    /// 0–100, sin redondear. `None` si no es apta.
    pub affinity_pct: Option<f64>,
    /// Bloqueos firmes: alergia, patrón dietético, exclusión.
    pub blocks: Vec<FitIssue>,
    /// Registros sin alérgenos/origen revisados cuando hay restricciones que lo exigen (Fase 5,
    /// opción A): la receta no se puede guardar hasta revisarlos, pero sí tiene % de afinidad.
    pub needs_review: Vec<FitIssue>,
    pub warnings: Vec<FitIssue>,
    /// Ingredientes que suben la afinidad (Favorito / Me gusta), por peso.
    pub raises: Vec<String>,
    /// Ingredientes que la bajan (No me gusta).
    pub lowers: Vec<String>,
}

pub fn weight(grams: f64, role: CulinaryRole) -> f64 {
    let w = grams.max(0.0).sqrt();
    match role {
        CulinaryRole::Condiment | CulinaryRole::AddedFat => w * 0.5,
        _ => w,
    }
}

pub fn fit(items: &[ScoredItem]) -> RecipeFit {
    let mut blocks = Vec::new();
    let mut needs_review = Vec::new();
    let mut warnings = Vec::new();
    let (mut num, mut den) = (0.0, 0.0);
    let mut raises: Vec<(f64, String)> = Vec::new();
    let mut lowers: Vec<(f64, String)> = Vec::new();
    for it in items {
        for b in &it.verdict.blocks {
            let list = if b.kind == BlockKind::UnverifiedData {
                &mut needs_review
            } else {
                &mut blocks
            };
            list.push(FitIssue {
                ingredient: it.name.to_string(),
                message: b.message.clone(),
            });
        }
        if !it.verdict.allowed && it.verdict.blocks.is_empty() {
            blocks.push(FitIssue {
                ingredient: it.name.to_string(),
                message: "No permitido por tus restricciones".into(),
            });
        }
        for w in &it.verdict.warnings {
            warnings.push(FitIssue {
                ingredient: it.name.to_string(),
                message: w.message.clone(),
            });
        }
        let w = weight(it.grams, it.role);
        num += w * level_score(it.verdict.level);
        den += w;
        match it.verdict.level {
            PreferenceLevel::Love | PreferenceLevel::Like => raises.push((w, it.name.to_string())),
            PreferenceLevel::Dislike => lowers.push((w, it.name.to_string())),
            _ => {}
        }
    }
    let by_weight = |mut v: Vec<(f64, String)>| {
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<String> = Vec::new();
        for (_, n) in v {
            if !out.contains(&n) {
                out.push(n);
            }
        }
        out
    };
    let firm_ok = blocks.is_empty();
    RecipeFit {
        suitable: firm_ok && needs_review.is_empty(),
        affinity_pct: (firm_ok && den > 0.0).then(|| 100.0 * num / den),
        blocks,
        needs_review,
        warnings,
        raises: by_weight(raises),
        lowers: by_weight(lowers),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::foods::Block;
    use crate::domain::preferences::DataStatus;

    fn v(level: PreferenceLevel) -> Verdict {
        Verdict {
            allowed: true,
            allergy_blocked: false,
            blocks: vec![],
            warnings: vec![],
            level,
            level_source: None,
            availability: None,
            in_pantry: false,
            data_status: DataStatus::Reviewed,
        }
    }

    #[test]
    fn todo_neutral_es_50() {
        let n = v(PreferenceLevel::Neutral);
        let items = [
            ScoredItem {
                name: "a",
                grams: 150.0,
                role: CulinaryRole::Carbohydrate,
                verdict: &n,
            },
            ScoredItem {
                name: "b",
                grams: 8.0,
                role: CulinaryRole::AddedFat,
                verdict: &n,
            },
        ];
        let f = fit(&items);
        assert!(f.suitable);
        assert!((f.affinity_pct.unwrap() - 50.0).abs() < 1e-9);
    }

    #[test]
    fn favorito_sube_y_no_me_gusta_baja() {
        let n = v(PreferenceLevel::Neutral);
        let love = v(PreferenceLevel::Love);
        let bad = v(PreferenceLevel::Dislike);
        let con_pollo = fit(&[
            ScoredItem {
                name: "Pollo",
                grams: 150.0,
                role: CulinaryRole::Protein,
                verdict: &love,
            },
            ScoredItem {
                name: "Arroz",
                grams: 150.0,
                role: CulinaryRole::Carbohydrate,
                verdict: &n,
            },
        ]);
        let sin_pollo = fit(&[
            ScoredItem {
                name: "Tofu",
                grams: 150.0,
                role: CulinaryRole::Protein,
                verdict: &bad,
            },
            ScoredItem {
                name: "Arroz",
                grams: 150.0,
                role: CulinaryRole::Carbohydrate,
                verdict: &n,
            },
        ]);
        assert!(con_pollo.affinity_pct.unwrap() > 50.0);
        assert!(sin_pollo.affinity_pct.unwrap() < 50.0);
        assert_eq!(con_pollo.raises, vec!["Pollo".to_string()]);
        assert_eq!(sin_pollo.lowers, vec!["Tofu".to_string()]);
    }

    #[test]
    fn grasa_pesa_la_mitad() {
        assert!((weight(100.0, CulinaryRole::AddedFat) - 5.0).abs() < 1e-9);
        assert!((weight(100.0, CulinaryRole::Protein) - 10.0).abs() < 1e-9);
    }

    #[test]
    fn bloqueo_deja_no_apta_sin_porcentaje() {
        let mut b = v(PreferenceLevel::Love);
        b.allowed = false;
        b.blocks.push(Block {
            kind: BlockKind::Allergy,
            message: "Contiene pescado (alergia)".into(),
        });
        let f = fit(&[ScoredItem {
            name: "Salmón",
            grams: 120.0,
            role: CulinaryRole::Protein,
            verdict: &b,
        }]);
        assert!(!f.suitable);
        assert_eq!(f.affinity_pct, None);
        assert_eq!(f.blocks[0].message, "Contiene pescado (alergia)");
    }

    #[test]
    fn datos_sin_revisar_piden_revision_pero_dan_porcentaje() {
        let mut b = v(PreferenceLevel::Neutral);
        b.allowed = false;
        b.blocks.push(Block {
            kind: BlockKind::UnverifiedData,
            message: "Sin datos de alérgenos verificados".into(),
        });
        let f = fit(&[ScoredItem {
            name: "Feta",
            grams: 30.0,
            role: CulinaryRole::Protein,
            verdict: &b,
        }]);
        assert!(!f.suitable);
        assert!(f.blocks.is_empty());
        assert_eq!(f.needs_review.len(), 1);
        assert!(f.affinity_pct.is_some());
    }
}
