//! Distribución energética de los macronutrientes con convención declarada.
//! Fuente de factores: [EU1169-XIV] (fitness-science/references/formulas.md).
use serde::{Deserialize, Serialize};

use super::ingredient::IngredientResult;
use super::totals::{sum_parts, Part, Total, TotalStatus};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnergyConvention {
    /// Reglamento (UE) 1169/2011, anexo XIV.
    Eu1169Annex14,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConventionFactors {
    pub carbohydrate: f64,
    pub protein: f64,
    pub fat: f64,
    pub fiber: f64,
    pub alcohol: f64,
}

impl EnergyConvention {
    /// kcal/g. Fuente: [EU1169-XIV].
    pub fn factors(self) -> ConventionFactors {
        match self {
            EnergyConvention::Eu1169Annex14 => ConventionFactors {
                carbohydrate: 4.0,
                protein: 4.0,
                fat: 9.0,
                fiber: 2.0,
                alcohol: 7.0,
            },
        }
    }
}

/// Qué valor de HC se usó para un ingrediente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarbBasis {
    /// HC disponibles (definición UE, sin fibra).
    Available,
    /// HC de etiqueta (UE: disponibles).
    Label,
    /// HC totales por diferencia (incluyen fibra).
    Total,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroEnergy {
    pub grams: Total,
    pub kcal: Option<f64>,
    /// % de `denominatorKcal`, no de la energía declarada ni del objetivo. `None` si algún macro
    /// está incompleto.
    pub pct_of_macro_energy: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyComponent {
    pub code: String,
    pub grams: f64,
    pub kcal: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnergyDistribution {
    pub convention: EnergyConvention,
    pub factors: ConventionFactors,
    pub protein: MacroEnergy,
    pub carbohydrate: MacroEnergy,
    pub fat: MacroEnergy,
    /// Base de HC por ingrediente (misma posición que los ingredientes).
    pub carb_basis: Vec<CarbBasis>,
    /// Energía de proteína + HC + grasa: denominador de los %. Con macros incompletos es solo la
    /// suma de lo conocido y no se usa para % ni diferencias.
    pub denominator_kcal: f64,
    pub denominator_label: String,
    /// Suma de la energía declarada por los registros (`energy_kcal`).
    pub declared_energy_kcal: Total,
    /// Declarada − macros. Solo se muestra; nada se reescala. `None` si falta algún dato.
    pub difference_kcal: Option<f64>,
    /// Componentes conocidos que explican parte de la diferencia.
    pub explained: Vec<EnergyComponent>,
    pub unexplained_kcal: Option<f64>,
    pub notes: Vec<String>,
}

pub const DENOMINATOR_LABEL: &str = "Energía de proteína + hidratos de carbono + grasa";

fn carb_for(i: &IngredientResult) -> (CarbBasis, Part) {
    for (code, basis) in [
        ("carbohydrate_available", CarbBasis::Available),
        ("carbohydrate_label", CarbBasis::Label),
        ("carbohydrate_total", CarbBasis::Total),
    ] {
        if let Some(v) = i.value(code) {
            return (basis, Part::Known(v));
        }
    }
    (CarbBasis::Missing, Part::Missing)
}

fn part(i: &IngredientResult, code: &str) -> Part {
    i.amount(code).map(Part::from).unwrap_or(Part::Missing)
}

pub fn energy_distribution(
    ingredients: &[IngredientResult],
    convention: EnergyConvention,
) -> EnergyDistribution {
    let f = convention.factors();
    let carbs: Vec<(CarbBasis, Part)> = ingredients.iter().map(carb_for).collect();
    let carb_basis: Vec<CarbBasis> = carbs.iter().map(|c| c.0).collect();
    let sum = |code: &str| {
        sum_parts(
            code,
            "g",
            ingredients
                .iter()
                .enumerate()
                .map(|(k, i)| (k, part(i, code))),
        )
    };
    let protein_g = sum("protein");
    let fat_g = sum("fat_total");
    let carb_g = sum_parts(
        "carbohydrate",
        "g",
        carbs.iter().enumerate().map(|(k, c)| (k, c.1)),
    );
    let kcal = |t: &Total, factor: f64| t.value.map(|g| g * factor);
    let (pk, ck, fk) = (
        kcal(&protein_g, f.protein),
        kcal(&carb_g, f.carbohydrate),
        kcal(&fat_g, f.fat),
    );
    let macros_complete = [&protein_g, &carb_g, &fat_g]
        .iter()
        .all(|t| t.is_complete());
    // Con algún macro incompleto no hay denominador fiable: ni % ni diferencia (ausente ≠ 0).
    let denominator = pk.unwrap_or(0.0) + ck.unwrap_or(0.0) + fk.unwrap_or(0.0);
    let pct = |k: Option<f64>| {
        k.filter(|_| macros_complete && denominator > 0.0)
            .map(|k| k / denominator * 100.0)
    };

    let declared = sum_parts(
        "energy_kcal",
        "kcal",
        ingredients
            .iter()
            .enumerate()
            .map(|(k, i)| (k, part(i, "energy_kcal"))),
    );
    let difference = declared
        .value
        .filter(|_| macros_complete && declared.is_complete())
        .map(|d| d - denominator);

    // Componentes conocidos que aportan energía fuera de los tres macros.
    let mut explained = Vec::new();
    let fiber_g: f64 = ingredients
        .iter()
        .zip(&carb_basis)
        .filter(|(_, b)| matches!(b, CarbBasis::Available | CarbBasis::Label))
        .filter_map(|(i, _)| i.value("fiber"))
        .sum();
    if fiber_g > 0.0 {
        explained.push(EnergyComponent {
            code: "fiber".into(),
            grams: fiber_g,
            kcal: fiber_g * f.fiber,
        });
    }
    let alcohol_g: f64 = ingredients.iter().filter_map(|i| i.value("alcohol")).sum();
    if alcohol_g > 0.0 {
        explained.push(EnergyComponent {
            code: "alcohol".into(),
            grams: alcohol_g,
            kcal: alcohol_g * f.alcohol,
        });
    }
    let explained_kcal: f64 = explained.iter().map(|e| e.kcal).sum();
    let unexplained = difference.map(|d| d - explained_kcal);

    let mut notes = Vec::new();
    if carb_basis.contains(&CarbBasis::Total) {
        notes.push("Algunos registros solo tienen hidratos de carbono totales (por diferencia), que incluyen la fibra: con 4 kcal/g su energía queda por encima de la convención UE. No se resta la fibra para no fabricar un dato.".into());
    }
    if [&protein_g, &carb_g, &fat_g]
        .iter()
        .any(|t| !matches!(t.status, TotalStatus::Complete | TotalStatus::Empty))
    {
        notes.push("Faltan datos de algún macronutriente: no se calculan porcentajes ni la diferencia con la energía declarada.".into());
    }
    if !declared.is_complete() && declared.status != TotalStatus::Empty {
        notes.push("La energía declarada está incompleta: falta en algún registro.".into());
    }
    if let Some(u) = unexplained {
        if u.abs() > 0.5 {
            notes.push(format!(
                "La energía declarada difiere de la de los macros en {:+.1} kcal no explicadas por fibra o alcohol: la fuente puede usar factores específicos por alimento u otros componentes (ácidos orgánicos, polialcoholes). Se conserva el valor de la fuente.",
                u
            ));
        }
    }

    EnergyDistribution {
        convention,
        factors: f,
        protein: MacroEnergy {
            grams: protein_g,
            kcal: pk,
            pct_of_macro_energy: pct(pk),
        },
        carbohydrate: MacroEnergy {
            grams: carb_g,
            kcal: ck,
            pct_of_macro_energy: pct(ck),
        },
        fat: MacroEnergy {
            grams: fat_g,
            kcal: fk,
            pct_of_macro_energy: pct(fk),
        },
        carb_basis,
        denominator_kcal: denominator,
        denominator_label: DENOMINATOR_LABEL.into(),
        declared_energy_kcal: declared,
        difference_kcal: difference,
        explained,
        unexplained_kcal: unexplained,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::composition::{NutrientValue, ValueStatus};
    use crate::domain::engine::fixtures::*;
    use crate::domain::engine::food::CalcFood;
    use crate::domain::engine::ingredient::{calculate_ingredient, IngredientInput};
    use crate::domain::engine::quantity::QuantityInput;

    fn ing(f: &CalcFood, g: f64, pos: usize) -> IngredientResult {
        calculate_ingredient(
            f,
            &IngredientInput {
                food_id: f.id.clone(),
                quantity: QuantityInput::grams(g),
                role: None,
                allocation: vec![],
            },
            pos,
        )
        .unwrap()
    }

    #[test]
    fn platano_energia_declarada_frente_a_macros() {
        // 1,09×4 + 22,8×4 + 0,33×9 = 4,36 + 91,2 + 2,97 = 98,53 kcal; declarada 89 → −9,53
        let d = energy_distribution(&[ing(&banana(), 100.0, 0)], EnergyConvention::Eu1169Annex14);
        assert!(close(d.denominator_kcal, 98.53));
        assert!(close(d.declared_energy_kcal.value.unwrap(), 89.0));
        assert!(close(d.difference_kcal.unwrap(), -9.53));
        assert_eq!(d.carb_basis, vec![CarbBasis::Total]);
        assert!(d.explained.is_empty()); // HC totales: la fibra ya está dentro
        assert!(d.notes.len() >= 2);
        assert_eq!(d.denominator_label, DENOMINATOR_LABEL);
    }

    #[test]
    fn hc_disponibles_explican_la_fibra() {
        // Registro sintético: 10 g proteína, 50 g HC disponibles, 5 g fibra, 2 g grasa, 300 kcal declaradas.
        let mut f = banana();
        f.nutrients = [
            ("energy_kcal", 300.0),
            ("protein", 10.0),
            ("carbohydrate_available", 50.0),
            ("fiber", 5.0),
            ("fat_total", 2.0),
        ]
        .iter()
        .map(|(c, v)| NutrientValue {
            code: (*c).into(),
            value: Some(*v),
            status: ValueStatus::Label,
            derivation: None,
        })
        .collect();
        let d = energy_distribution(&[ing(&f, 100.0, 0)], EnergyConvention::Eu1169Annex14);
        // macros: 40 + 200 + 18 = 258; fibra 5×2 = 10; diferencia 42; sin explicar 32
        assert!(close(d.denominator_kcal, 258.0));
        assert!(close(d.explained[0].kcal, 10.0));
        assert!(close(d.unexplained_kcal.unwrap(), 32.0));
        assert_eq!(d.carb_basis, vec![CarbBasis::Available]);
    }

    #[test]
    fn macro_ausente_no_cuenta_como_cero() {
        // Plátano sin dato de grasa: ni % ni diferencia con la energía declarada.
        let mut f = banana();
        f.nutrients.retain(|n| n.code != "fat_total");
        let d = energy_distribution(&[ing(&f, 100.0, 0)], EnergyConvention::Eu1169Annex14);
        assert_eq!(d.fat.grams.status, TotalStatus::Missing);
        assert_eq!(d.protein.pct_of_macro_energy, None);
        assert_eq!(d.difference_kcal, None);
        assert_eq!(d.unexplained_kcal, None);
        assert!(close(d.declared_energy_kcal.value.unwrap(), 89.0));
    }

    #[test]
    fn sin_datos_no_hay_porcentajes() {
        let mut f = banana();
        f.nutrients.clear();
        let d = energy_distribution(&[ing(&f, 100.0, 0)], EnergyConvention::Eu1169Annex14);
        assert_eq!(d.protein.pct_of_macro_energy, None);
        assert_eq!(d.declared_energy_kcal.value, None);
        assert_eq!(d.carb_basis, vec![CarbBasis::Missing]);
    }
}
