//! Open Food Facts (ODbL 1.0 / DbCL 1.0). Campos según `data-fields.txt` de OFF: valores `_100g`
//! en g salvo energía (kJ o kcal). Datos colaborativos: se importan como no verificados.
//! Pendiente de verificar con un fichero real (no hubo acceso de red a openfoodfacts.org).
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};

use super::{Row, Sink};
use crate::domain::composition::{
    Basis, FoodDraft, FoodKind, PreparationState, RawNutrient, ValueStatus,
};
use crate::error::AppResult;

/// Campo OFF → (nutriente canónico, unidad de OFF). Vitamina A y E no se importan: OFF no
/// distingue su definición (RAE/RE, α-TE/α-tocoferol). Los carbohidratos van a
/// `carbohydrate_label`: según el país, la etiqueta declara disponibles o totales.
pub const FIELD_MAP: &[(&str, &str, &str)] = &[
    ("energy-kcal_100g", "energy_kcal", "kcal"),
    ("energy-kj_100g", "energy_kj", "kJ"),
    ("proteins_100g", "protein", "g"),
    ("carbohydrates_100g", "carbohydrate_label", "g"),
    ("sugars_100g", "sugars", "g"),
    ("starch_100g", "starch", "g"),
    ("fiber_100g", "fiber", "g"),
    ("fat_100g", "fat_total", "g"),
    ("saturated-fat_100g", "fat_saturated", "g"),
    ("monounsaturated-fat_100g", "fat_monounsaturated", "g"),
    ("polyunsaturated-fat_100g", "fat_polyunsaturated", "g"),
    ("trans-fat_100g", "fat_trans", "g"),
    ("cholesterol_100g", "cholesterol", "g"),
    ("salt_100g", "salt", "g"),
    ("sodium_100g", "sodium", "g"),
    ("calcium_100g", "calcium", "g"),
    ("iron_100g", "iron", "g"),
    ("magnesium_100g", "magnesium", "g"),
    ("potassium_100g", "potassium", "g"),
    ("phosphorus_100g", "phosphorus", "g"),
    ("zinc_100g", "zinc", "g"),
    ("selenium_100g", "selenium", "g"),
    ("iodine_100g", "iodine", "g"),
    ("vitamin-c_100g", "vitamin_c", "g"),
    ("vitamin-d_100g", "vitamin_d", "g"),
    ("vitamin-k_100g", "vitamin_k", "g"),
    ("vitamin-b1_100g", "thiamin", "g"),
    ("vitamin-b2_100g", "riboflavin", "g"),
    ("vitamin-pp_100g", "niacin", "g"),
    ("pantothenic-acid_100g", "pantothenic_acid", "g"),
    ("vitamin-b6_100g", "vitamin_b6", "g"),
    ("biotin_100g", "biotin", "g"),
    ("vitamin-b9_100g", "folate", "g"),
    ("vitamin-b12_100g", "vitamin_b12", "g"),
];

fn draft(get: &dyn Fn(&str) -> Option<String>) -> Result<FoodDraft, String> {
    let code = get("code")
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
        .ok_or("Falta el código del producto.")?;
    let mut nutrients = vec![];
    for (field, nutrient, unit) in FIELD_MAP {
        if let Some(raw) = get(field)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
        {
            let v: f64 = raw
                .parse()
                .map_err(|_| format!("{field}: valor no numérico «{raw}»."))?;
            nutrients.push(RawNutrient {
                code: (*nutrient).into(),
                value: Some(v),
                unit: Some((*unit).into()),
                status: ValueStatus::Reported,
                derivation: Some(format!("Open Food Facts «{field}» (dato colaborativo)")),
            });
        }
    }
    let first = |k: &str| {
        get(k)
            .and_then(|s| s.split(',').next().map(|x| x.trim().to_string()))
            .filter(|s| !s.is_empty())
    };
    let name = get("product_name")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Producto {code}"));
    Ok(FoodDraft {
        source_id: Some("off".into()),
        source_food_id: Some(code.clone()),
        source_name: Some(name.clone()),
        name,
        kind: Some(FoodKind::Branded),
        preparation_state: Some(PreparationState::AsSold),
        basis: Some(Basis::Per100g),
        brand: first("brands"),
        barcodes: vec![code],
        food_group: first("categories"),
        nutrients,
        notes: Some(
            "Open Food Facts: los valores «_100g» son por 100 g o 100 ml según el producto.".into(),
        ),
        ..Default::default()
    })
}

pub fn read_csv(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .quoting(false)
        .flexible(true)
        .from_reader(reader);
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| super::file_error(format!("Cabecera no válida: {e}")))?
        .iter()
        .map(str::to_string)
        .collect();
    if !headers.iter().any(|h| h == "code") {
        return Err(super::file_error(
            "No parece una exportación de Open Food Facts: falta la columna «code».",
        ));
    }
    for (i, rec) in rdr.records().enumerate() {
        let row_ref = format!("fila {}", i + 2);
        let d = rec
            .map_err(|e| format!("Fila no válida: {e}"))
            .and_then(|rec| {
                let get = |k: &str| {
                    headers
                        .iter()
                        .position(|h| h == k)
                        .and_then(|p| rec.get(p))
                        .map(str::to_string)
                };
                draft(&get)
            });
        sink(Row { row_ref, draft: d })?;
    }
    Ok(())
}

pub fn read_jsonl(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    for (i, line) in BufReader::new(reader).lines().enumerate() {
        let line = line.map_err(|e| super::file_error(format!("No se pudo leer: {e}")))?;
        if line.trim().is_empty() {
            continue;
        }
        let d = serde_json::from_str::<Value>(&line)
            .map_err(|e| format!("JSON no válido: {e}"))
            .and_then(|v| {
                let scalar = |x: &Value| match x {
                    Value::String(s) => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                };
                let get = |k: &str| {
                    if k.ends_with("_100g") {
                        v.get("nutriments").and_then(|n| n.get(k)).and_then(scalar)
                    } else {
                        v.get(k).and_then(scalar)
                    }
                };
                draft(&get)
            });
        sink(Row {
            row_ref: format!("línea {}", i + 1),
            draft: d,
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Fixtures SINTÉTICOS con los nombres de campo de data-fields.txt; valores inventados.
    #[test]
    fn tsv_y_jsonl() {
        let tsv = "code\tproduct_name\tbrands\tcategories\tproteins_100g\tsodium_100g\n4006381333931\tProducto X\tMarca, Otra\tYogures, Lácteos\t4.1\t0.05\n";
        let mut rows = vec![];
        read_csv(tsv.as_bytes(), &mut |r| {
            rows.push(r);
            Ok(())
        })
        .unwrap();
        let d = rows[0].draft.as_ref().unwrap();
        assert_eq!(d.brand.as_deref(), Some("Marca"));
        assert_eq!(d.food_group.as_deref(), Some("Yogures"));
        let na = d.nutrients.iter().find(|n| n.code == "sodium").unwrap();
        assert_eq!((na.value, na.unit.as_deref()), (Some(0.05), Some("g")));

        let jl = r#"{"code":"96385074","product_name":"Y","nutriments":{"energy-kcal_100g":50,"sugars_100g":"4"}}"#;
        let mut rows = vec![];
        read_jsonl(jl.as_bytes(), &mut |r| {
            rows.push(r);
            Ok(())
        })
        .unwrap();
        assert_eq!(rows[0].draft.as_ref().unwrap().nutrients.len(), 2);
    }
}
