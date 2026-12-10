//! USDA FoodData Central, descarga JSON (dominio público, CC0 1.0).
//! Estructura verificada con los ficheros oficiales Foundation 2026-10-29, SR Legacy 2018-04 y
//! FNDDS 2024-10-31 (descargados de fdc.nal.usda.gov el 2026-12-10): ver design.md.
//! Branded no se ha verificado con un fichero real (pendiente): se lee con el mismo esquema.
use serde::Deserialize;
use std::io::Read;

use super::{json_stream, us_date_to_iso, Row, Sink};
use crate::domain::composition::{
    prep, Basis, FoodDraft, FoodKind, Portion, PreparationState, RawNutrient, ValueStatus,
};
use crate::error::AppResult;

pub const ROOT_KEYS: [&str; 4] = [
    "FoundationFoods",
    "SRLegacyFoods",
    "SurveyFoods",
    "BrandedFoods",
];

/// Nutriente canónico ← ID de nutriente de FDC, por orden de preferencia.
/// Energía: 1008 (kcal); si falta, 2048 (Atwater específicos) y 2047 (Atwater generales).
pub const NUTRIENT_MAP: &[(&str, &[u32])] = &[
    ("energy_kcal", &[1008, 2048, 2047]),
    ("energy_kj", &[1062]),
    ("water", &[1051]),
    ("protein", &[1003]),
    ("carbohydrate_total", &[1005]),
    ("sugars", &[2000, 1063]),
    ("starch", &[1009]),
    ("fiber", &[1079, 2033]),
    ("fat_total", &[1004, 1085]),
    ("fat_saturated", &[1258]),
    ("fat_monounsaturated", &[1292]),
    ("fat_polyunsaturated", &[1293]),
    ("fat_trans", &[1257]),
    ("cholesterol", &[1253]),
    ("alcohol", &[1018]),
    ("sodium", &[1093]),
    ("calcium", &[1087]),
    ("iron", &[1089]),
    ("magnesium", &[1090]),
    ("potassium", &[1092]),
    ("phosphorus", &[1091]),
    ("zinc", &[1095]),
    ("selenium", &[1103]),
    ("iodine", &[1100]),
    ("vitamin_a", &[1106]),
    ("vitamin_c", &[1162]),
    ("vitamin_d", &[1114]),
    ("vitamin_e", &[1109]),
    ("vitamin_k", &[1185]),
    ("thiamin", &[1165]),
    ("riboflavin", &[1166]),
    ("niacin", &[1167]),
    ("pantothenic_acid", &[1170]),
    ("vitamin_b6", &[1175]),
    ("biotin", &[1176]),
    ("folate", &[1177]),
    ("vitamin_b12", &[1178]),
];

#[derive(Deserialize)]
struct Desc {
    description: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wweia {
    wweia_food_category_description: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NutrientRef {
    id: u32,
    name: Option<String>,
    unit_name: Option<String>,
}
#[derive(Deserialize)]
struct Derivation {
    code: Option<String>,
    description: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoodNutrient {
    nutrient: Option<NutrientRef>,
    amount: Option<f64>,
    food_nutrient_derivation: Option<Derivation>,
}
#[derive(Deserialize)]
struct MeasureUnit {
    name: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FoodPortion {
    gram_weight: Option<f64>,
    amount: Option<f64>,
    measure_unit: Option<MeasureUnit>,
    modifier: Option<String>,
    portion_description: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Food {
    fdc_id: u64,
    description: String,
    data_type: Option<String>,
    publication_date: Option<String>,
    scientific_name: Option<String>,
    food_category: Option<Desc>,
    wweia_food_category: Option<Wweia>,
    branded_food_category: Option<String>,
    brand_owner: Option<String>,
    brand_name: Option<String>,
    gtin_upc: Option<String>,
    serving_size_unit: Option<String>,
    footnote: Option<String>,
    #[serde(default)]
    food_nutrients: Vec<FoodNutrient>,
    #[serde(default)]
    food_portions: Vec<FoodPortion>,
}

fn source_for(data_type: Option<&str>) -> Result<(&'static str, FoodKind), String> {
    match data_type {
        Some("Foundation") => Ok(("usda-fdc-foundation", FoodKind::Generic)),
        Some("SR Legacy") => Ok(("usda-fdc-sr-legacy", FoodKind::Generic)),
        Some("Survey (FNDDS)") => Ok(("usda-fdc-fndds", FoodKind::Generic)),
        Some("Branded") => Ok(("usda-fdc-branded", FoodKind::Branded)),
        other => Err(format!(
            "Tipo de datos de USDA no admitido: {}.",
            other.unwrap_or("(vacío)")
        )),
    }
}

fn portion_label(p: &FoodPortion) -> String {
    if let Some(d) = p
        .portion_description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
    {
        return d.to_string();
    }
    let mut parts = vec![];
    if let Some(a) = p.amount {
        parts.push(format!("{a}"));
    }
    if let Some(u) = p
        .measure_unit
        .as_ref()
        .and_then(|u| u.name.as_deref())
        .filter(|u| *u != "undetermined")
    {
        parts.push(u.to_string());
    }
    if let Some(m) = p
        .modifier
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        parts.push(m.to_string());
    }
    parts.join(" ")
}

fn to_draft(f: Food) -> Result<FoodDraft, String> {
    let (source_id, kind) = source_for(f.data_type.as_deref())?;
    let mut nutrients = Vec::new();
    for (code, ids) in NUTRIENT_MAP {
        let hit = ids.iter().find_map(|id| {
            f.food_nutrients
                .iter()
                .find(|n| n.nutrient.as_ref().is_some_and(|r| r.id == *id) && n.amount.is_some())
        });
        if let Some(n) = hit {
            let r = n.nutrient.as_ref().expect("filtrado arriba");
            let mut derivation = format!(
                "USDA FDC nutriente {} «{}»",
                r.id,
                r.name.as_deref().unwrap_or("")
            );
            if let Some(d) = &n.food_nutrient_derivation {
                derivation.push_str(&format!(
                    "; derivación {}: {}",
                    d.code.as_deref().unwrap_or("?"),
                    d.description.as_deref().unwrap_or("")
                ));
            }
            nutrients.push(RawNutrient {
                code: (*code).into(),
                value: n.amount,
                unit: r.unit_name.clone(),
                status: ValueStatus::Reported,
                derivation: Some(derivation),
            });
        }
    }
    let portions = f
        .food_portions
        .iter()
        .filter_map(|p| {
            let g = p.gram_weight?;
            let label = portion_label(p);
            (g > 0.0 && !label.is_empty()).then(|| Portion {
                label,
                amount: p.amount,
                unit: p.measure_unit.as_ref().and_then(|u| u.name.clone()),
                gram_weight: g,
            })
        })
        .collect();
    let branded = kind == FoodKind::Branded;
    let state = match prep::infer(&f.description) {
        PreparationState::Unspecified if branded => PreparationState::AsSold,
        s => s,
    };
    // Pendiente de verificar con un fichero Branded real: base por 100 ml si la ración es en ml.
    let basis = match f
        .serving_size_unit
        .as_deref()
        .map(str::to_lowercase)
        .as_deref()
    {
        Some("ml") if branded => Basis::Per100ml,
        _ => Basis::Per100g,
    };
    let group = f
        .food_category
        .and_then(|c| c.description)
        .or(f
            .wweia_food_category
            .and_then(|c| c.wweia_food_category_description))
        .or(f.branded_food_category);
    Ok(FoodDraft {
        source_id: Some(source_id.into()),
        source_food_id: Some(f.fdc_id.to_string()),
        source_name: Some(f.description.clone()),
        name: f.description,
        kind: Some(kind),
        preparation_state: Some(state),
        basis: Some(basis),
        brand: f.brand_name.or(f.brand_owner),
        scientific_name: f.scientific_name,
        barcodes: f.gtin_upc.into_iter().collect(),
        category: None,
        food_group: group,
        aliases: vec![],
        nutrients,
        portions,
        source_updated_at: f.publication_date.as_deref().map(us_date_to_iso),
        edible_portion_pct: None,
        notes: f.footnote,
    })
}

pub fn read(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    json_stream::object_array(reader, &ROOT_KEYS, &mut |i, v| {
        let id = v.get("fdcId").and_then(|x| x.as_u64());
        let row_ref = match id {
            Some(id) => format!("#{i} (FDC {id})"),
            None => format!("#{i}"),
        };
        let draft = serde_json::from_value::<Food>(v)
            .map_err(|e| format!("Registro de USDA no válido: {e}"))
            .and_then(to_draft);
        sink(Row { row_ref, draft })
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Fixture SINTÉTICO con la estructura real del JSON de FDC; valores inventados para el test,
    /// no son datos nutricionales de ningún alimento.
    const FIXTURE: &str = r#"{"FoundationFoods":[
      {"fdcId": 1, "description": "Test food, raw", "dataType": "Foundation", "publicationDate": "4/1/2019",
       "foodCategory": {"description": "Test Group"},
       "foodNutrients": [
         {"nutrient": {"id": 2048, "name": "Energy (Atwater Specific Factors)", "unitName": "kcal"}, "amount": 111.0},
         {"nutrient": {"id": 2047, "name": "Energy (Atwater General Factors)", "unitName": "kcal"}, "amount": 112.0},
         {"nutrient": {"id": 1003, "name": "Protein", "unitName": "g"}, "amount": 10.0,
          "foodNutrientDerivation": {"code": "A", "description": "Analytical"}},
         {"nutrient": {"id": 1093, "name": "Sodium, Na", "unitName": "mg"}, "amount": 400.0},
         {"nutrient": {"id": 1110, "name": "Vitamin D (D2 + D3), International Units", "unitName": "IU"}, "amount": 5.0}
       ],
       "foodPortions": [{"gramWeight": 30.0, "amount": 1.0, "measureUnit": {"name": "cup"}, "modifier": "chopped"}]},
      {"fdcId": 2, "description": "Bad", "dataType": "Experimental"}
    ]}"#;

    #[test]
    fn lee_estructura_fdc() {
        let mut rows = vec![];
        read(FIXTURE.as_bytes(), &mut |r| {
            rows.push(r);
            Ok(())
        })
        .unwrap();
        assert_eq!(rows.len(), 2);
        let d = rows[0].draft.as_ref().unwrap();
        assert_eq!(d.source_id.as_deref(), Some("usda-fdc-foundation"));
        assert_eq!(d.source_food_id.as_deref(), Some("1"));
        assert_eq!(d.preparation_state, Some(PreparationState::Raw));
        assert_eq!(d.source_updated_at.as_deref(), Some("2019-04-01"));
        assert_eq!(d.food_group.as_deref(), Some("Test Group"));
        let e = d
            .nutrients
            .iter()
            .find(|n| n.code == "energy_kcal")
            .unwrap();
        assert_eq!(e.value, Some(111.0)); // 2048 antes que 2047
        assert!(e.derivation.as_ref().unwrap().contains("2048"));
        assert!(d.nutrients.iter().all(|n| n.code != "vitamin_d")); // UI no se mapea
        assert_eq!(d.portions[0].label, "1 cup chopped");
        assert!(rows[1].draft.is_err());
    }
}
