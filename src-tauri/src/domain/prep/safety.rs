//! Fichas oficiales de conservación (`data/food-safety/guidance.json`), verificadas a mano en sus
//! fuentes y con fecha de consulta. La app no calcula ni inventa plazos: si la fuente no da uno para
//! ese alimento, la ficha no lo tiene y solo se muestran las reglas generales.
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use super::PrepMethod;

const RAW: &str = include_str!("../../../../data/food-safety/guidance.json");

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetySource {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub url: String,
    pub retrieved_on: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conditions {
    pub fridge: String,
    pub freezer: String,
    pub source_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneralRule {
    pub text: String,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidanceEntry {
    pub id: String,
    pub title_es: String,
    pub categories: Vec<String>,
    /// Plazo en nevera según la fuente; `None` = la fuente no da plazo para esto.
    pub fridge: Option<String>,
    pub freezer: Option<String>,
    pub handling: Vec<String>,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SafetyGuide {
    pub version: String,
    pub note: String,
    pub sources: Vec<SafetySource>,
    pub conditions: Conditions,
    pub general: Vec<GeneralRule>,
    pub entries: Vec<GuidanceEntry>,
}

impl SafetyGuide {
    pub fn entry(&self, id: &str) -> Option<&GuidanceEntry> {
        self.entries.iter().find(|e| e.id == id)
    }
    pub fn source(&self, id: &str) -> Option<&SafetySource> {
        self.sources.iter().find(|s| s.id == id)
    }
}

pub fn guide() -> &'static SafetyGuide {
    static G: OnceLock<SafetyGuide> = OnceLock::new();
    G.get_or_init(|| serde_json::from_str(RAW).expect("data/food-safety/guidance.json válido"))
}

/// Ficha que corresponde a un alimento cocinado por categoría. Huevos: solo cocidos (huevo duro).
pub fn guidance_for(category: Option<&str>, method: PrepMethod) -> Option<&'static GuidanceEntry> {
    let c = category?;
    if c == "eggs" {
        return (method == PrepMethod::Boiled)
            .then(|| guide().entry("hard-cooked-eggs"))
            .flatten();
    }
    guide()
        .entries
        .iter()
        .find(|e| e.categories.iter().any(|x| x == c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichas_validas_y_con_fuente() {
        let g = guide();
        assert!(!g.entries.is_empty());
        for e in &g.entries {
            let s = g.source(&e.source_id).expect("fuente de la ficha");
            assert!(s.url.starts_with("https://"));
            assert_eq!(s.retrieved_on.len(), 10);
        }
        for r in &g.general {
            assert!(g.source(&r.source_id).is_some());
        }
        for id in &g.conditions.source_ids {
            assert!(g.source(id).is_some());
        }
    }

    #[test]
    fn pollo_cocinado_tiene_plazo_de_la_fuente() {
        let e = guidance_for(Some("meat_poultry"), PrepMethod::Grilled).unwrap();
        assert_eq!(e.fridge.as_deref(), Some("3–4 días"));
        assert_eq!(e.source_id, "foodsafety-gov-cold-storage");
    }

    #[test]
    fn arroz_y_legumbres_sin_plazo_universal() {
        for c in [
            "cereals_grains",
            "legumes",
            "vegetables",
            "sauces_condiments",
            "fish_seafood",
        ] {
            let e = guidance_for(Some(c), PrepMethod::Boiled).unwrap();
            assert!(e.fridge.is_none() && e.freezer.is_none(), "{c}");
        }
        assert!(guidance_for(None, PrepMethod::Boiled).is_none());
        assert!(guidance_for(Some("eggs"), PrepMethod::Fried).is_none());
        assert_eq!(
            guidance_for(Some("eggs"), PrepMethod::Boiled).unwrap().id,
            "hard-cooked-eggs"
        );
    }
}
