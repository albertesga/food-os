//! Catálogo de alimentos, preferencias y restricciones.
//! Alérgenos: los 14 del anexo II del Reglamento (UE) 1169/2011 [EU1169-II].
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Allergen {
    GlutenCereals,
    Crustaceans,
    Eggs,
    Fish,
    Peanuts,
    Soybeans,
    Milk,
    TreeNuts,
    Celery,
    Mustard,
    Sesame,
    Sulphites,
    Lupin,
    Molluscs,
}

impl Allergen {
    pub const ALL: [Allergen; 14] = [
        Allergen::GlutenCereals,
        Allergen::Crustaceans,
        Allergen::Eggs,
        Allergen::Fish,
        Allergen::Peanuts,
        Allergen::Soybeans,
        Allergen::Milk,
        Allergen::TreeNuts,
        Allergen::Celery,
        Allergen::Mustard,
        Allergen::Sesame,
        Allergen::Sulphites,
        Allergen::Lupin,
        Allergen::Molluscs,
    ];
    pub fn label_es(self) -> &'static str {
        match self {
            Allergen::GlutenCereals => "cereales con gluten",
            Allergen::Crustaceans => "crustáceos",
            Allergen::Eggs => "huevo",
            Allergen::Fish => "pescado",
            Allergen::Peanuts => "cacahuetes",
            Allergen::Soybeans => "soja",
            Allergen::Milk => "leche",
            Allergen::TreeNuts => "frutos de cáscara",
            Allergen::Celery => "apio",
            Allergen::Mustard => "mostaza",
            Allergen::Sesame => "sésamo",
            Allergen::Sulphites => "sulfitos",
            Allergen::Lupin => "altramuces",
            Allergen::Molluscs => "moluscos",
        }
    }
    pub fn as_str(self) -> String {
        serde_json::to_value(self)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default()
    }
    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(s.into())).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Plant,
    Dairy,
    Egg,
    FishSeafood,
    Meat,
    OtherAnimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreferenceLevel {
    Love,
    Like,
    Neutral,
    Dislike,
    Exclude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DietaryPattern {
    Omnivore,
    Vegetarian,
    Vegan,
    Pescatarian,
    Other,
}

impl DietaryPattern {
    pub fn label_es(self) -> &'static str {
        match self {
            DietaryPattern::Omnivore => "omnívoro",
            DietaryPattern::Vegetarian => "vegetariano",
            DietaryPattern::Vegan => "vegano",
            DietaryPattern::Pescatarian => "pescetariano",
            DietaryPattern::Other => "personalizado",
        }
    }
    /// ¿Es compatible un alimento de este origen con el patrón?
    pub fn allows(self, origin: Origin) -> bool {
        match self {
            DietaryPattern::Omnivore | DietaryPattern::Other => true,
            DietaryPattern::Vegetarian => !matches!(origin, Origin::Meat | Origin::FishSeafood),
            DietaryPattern::Pescatarian => origin != Origin::Meat,
            DietaryPattern::Vegan => origin == Origin::Plant,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Mild,
    Moderate,
    Severe,
}

/// Objeto de una alergia: un alérgeno UE o un alimento concreto.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Allergies {
    pub allergens: Vec<Allergen>,
    pub food_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Intolerance {
    pub allergen: Option<Allergen>,
    pub food_id: Option<String>,
    pub label: Option<String>,
    pub severity: Severity,
    /// Estricta: bloquea como una exclusión. Si no, solo avisa (comportamiento de la Fase 1).
    #[serde(default)]
    pub strict: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatternChoice {
    pub pattern: DietaryPattern,
    pub custom_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restrictions {
    pub allergies: Allergies,
    pub intolerances: Vec<Intolerance>,
    pub pattern: PatternChoice,
}

impl Default for Restrictions {
    fn default() -> Self {
        Restrictions {
            allergies: Allergies {
                allergens: vec![],
                food_ids: vec![],
            },
            intolerances: vec![],
            pattern: PatternChoice {
                pattern: DietaryPattern::Omnivore,
                custom_label: None,
            },
        }
    }
}

impl Restrictions {
    pub fn validated(mut self) -> AppResult<Self> {
        if self.intolerances.len() > 50 || self.allergies.food_ids.len() > 200 {
            return Err(AppError::validation(
                "restrictions",
                "Demasiadas restricciones.",
            ));
        }
        for (i, it) in self.intolerances.iter_mut().enumerate() {
            it.label = it
                .label
                .take()
                .map(|l| l.trim().chars().take(60).collect::<String>())
                .filter(|l| !l.is_empty());
            let n =
                it.allergen.is_some() as u8 + it.food_id.is_some() as u8 + it.label.is_some() as u8;
            if n != 1 {
                return Err(AppError::validation(
                    format!("intolerances.{i}"),
                    "Cada intolerancia debe referirse a un alérgeno, a un alimento o a un texto.",
                ));
            }
        }
        self.pattern.custom_label = self
            .pattern
            .custom_label
            .take()
            .map(|l| l.trim().chars().take(60).collect::<String>())
            .filter(|l| !l.is_empty());
        if self.pattern.pattern == DietaryPattern::Other && self.pattern.custom_label.is_none() {
            return Err(AppError::validation(
                "pattern.customLabel",
                "Describe tu patrón personalizado.",
            ));
        }
        self.allergies.allergens.sort_by_key(|a| a.as_str());
        self.allergies.allergens.dedup();
        self.allergies.food_ids.sort();
        self.allergies.food_ids.dedup();
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Food {
    pub id: String,
    pub name: String,
    pub category: String,
    pub culinary_role: String,
    pub origin: Origin,
    pub emoji: String,
    pub allergens: Vec<Allergen>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    Allergy,
    /// Registro sin alérgenos/origen revisados con restricciones que dependen de ellos.
    UnverifiedData,
    Intolerance,
    Medical,
    /// Patrón dietético (vegano, vegetariano…), una restricción religiosa o ética.
    Pattern,
    ReligiousEthical,
    /// Exclusión personal.
    Exclusion,
    Temporary,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub kind: BlockKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IntoleranceWarning {
    pub severity: Severity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FoodStatus {
    pub allowed: bool,
    pub allergy_blocked: bool,
    pub blocks: Vec<Block>,
    pub warnings: Vec<IntoleranceWarning>,
}

// La regla única de alimentos permitidos vive en `domain::preferences::evaluate` (Fase 5).

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patrones() {
        use DietaryPattern::*;
        use Origin::*;
        assert!(
            !Vegan.allows(Egg)
                && !Vegan.allows(Dairy)
                && !Vegan.allows(Meat)
                && !Vegan.allows(OtherAnimal)
        );
        assert!(
            Vegetarian.allows(Egg) && Vegetarian.allows(Dairy) && !Vegetarian.allows(FishSeafood)
        );
        assert!(Pescatarian.allows(FishSeafood) && !Pescatarian.allows(Meat));
        assert!(Omnivore.allows(Meat));
    }

    #[test]
    fn validacion_intolerancias_y_patron() {
        let mut r = Restrictions::default();
        r.intolerances.push(Intolerance {
            allergen: Some(Allergen::Milk),
            food_id: Some("milk".into()),
            label: None,
            severity: Severity::Mild,
            strict: false,
        });
        assert!(r.clone().validated().is_err());
        r.intolerances.clear();
        r.pattern.pattern = DietaryPattern::Other;
        assert!(r.clone().validated().is_err());
        r.pattern.custom_label = Some(" Flexitariano ".into());
        assert_eq!(
            r.validated().unwrap().pattern.custom_label.as_deref(),
            Some("Flexitariano")
        );
    }

    #[test]
    fn alergenos_roundtrip() {
        for a in Allergen::ALL {
            assert_eq!(Allergen::parse(&a.as_str()), Some(a));
        }
    }
}
