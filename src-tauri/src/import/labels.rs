//! Etiquetas propias por ración (Fase 10): CSV con `name, brand, barcode, preparation_state,
//! serving_g | serving_ml, serving_label` y una columna por nutriente (`protein[g]`) con el valor
//! **por ración**. Se convierte a 100 g/100 ml con `domain::composition::label::per_100` (misma regla
//! que el formulario de alimento personalizado) y la ración se guarda como porción.
use std::io::{BufRead, BufReader, Read};

use super::canonical::{detect_delimiter, nutrient_header, parse_cell, parse_number};
use super::{Row, Sink};
use crate::domain::composition::label::per_100;
use crate::domain::composition::{prep, Basis, FoodDraft, FoodKind, Portion, RawNutrient};
use crate::error::AppResult;

const META: [&str; 7] = [
    "name",
    "brand",
    "barcode",
    "preparation_state",
    "serving_g",
    "serving_ml",
    "serving_label",
];

pub fn read_csv(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    let mut br = BufReader::new(reader);
    let mut first = String::new();
    // La cabecera no puede ocupar más de 64 KiB (fichero sin saltos de línea).
    br.by_ref()
        .take(64 * 1024)
        .read_line(&mut first)
        .map_err(|e| super::file_error(format!("No se pudo leer el fichero: {e}")))?;
    let first = first.trim_start_matches('\u{feff}').to_string();
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(detect_delimiter(&first))
        .flexible(true)
        .from_reader(first.as_bytes().chain(br));
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| super::file_error(format!("Cabecera CSV no válida: {e}")))?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();
    for req in ["name"] {
        if !headers.iter().any(|h| h == req) {
            return Err(super::file_error(format!(
                "Falta la columna obligatoria «{req}»."
            )));
        }
    }
    if !headers
        .iter()
        .any(|h| h == "serving_g" || h == "serving_ml")
    {
        return Err(super::file_error(
            "Falta la ración: columna «serving_g» o «serving_ml».",
        ));
    }
    let unknown: Vec<&String> = headers
        .iter()
        .filter(|h| !META.contains(&h.as_str()) && nutrient_header(h).is_none())
        .collect();
    if !unknown.is_empty() {
        return Err(super::file_error(format!(
            "Columnas desconocidas: {}.",
            unknown
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    for (i, rec) in rdr.records().enumerate() {
        let row_ref = format!("fila {}", i + 2);
        let draft = rec
            .map_err(|e| format!("Fila CSV no válida: {e}"))
            .and_then(|rec| {
                let get = |k: &str| {
                    headers
                        .iter()
                        .position(|h| h == k)
                        .and_then(|p| rec.get(p))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                };
                build(&get, &headers, &rec)
            });
        sink(Row { row_ref, draft })?;
    }
    Ok(())
}

fn build(
    get: &dyn Fn(&str) -> Option<String>,
    headers: &[String],
    rec: &csv::StringRecord,
) -> Result<FoodDraft, String> {
    let name = get("name").ok_or("Falta el nombre.")?;
    let (serving, basis) = match (get("serving_g"), get("serving_ml")) {
        (Some(_), Some(_)) => return Err("Indica la ración en g o en ml, no ambas.".into()),
        (Some(g), None) => (g, Basis::Per100g),
        (None, Some(ml)) => (ml, Basis::Per100ml),
        (None, None) => return Err("Falta la ración (serving_g o serving_ml).".into()),
    };
    // Ración admitida 0–5000 g/ml: criterio FOOD OS, no científico (descarta errores de unidad).
    let serving = parse_number(&serving)
        .filter(|s| s.is_finite() && *s > 0.0 && *s <= 5000.0)
        .ok_or_else(|| format!("Ración no válida: «{serving}» (entre 0 y 5000)."))?;
    let preparation_state = match get("preparation_state") {
        None => None,
        Some(p) => {
            Some(prep::parse(&p).ok_or_else(|| format!("Estado de preparación no válido: {p}."))?)
        }
    };
    let unit = if basis == Basis::Per100g { "g" } else { "ml" };
    let mut nutrients = Vec::new();
    for (p, h) in headers.iter().enumerate() {
        let Some((code, u)) = nutrient_header(h) else {
            continue;
        };
        let Some((value, status)) = parse_cell(rec.get(p).unwrap_or(""))? else {
            continue;
        };
        nutrients.push(RawNutrient {
            code,
            value: match value {
                Some(v) => Some(per_100(v, serving).ok_or("Valor no válido.")?),
                None => None,
            },
            unit: u,
            status,
            derivation: Some(format!(
                "Etiqueta del usuario, por ración de {serving} {unit}; convertido a 100 {unit}"
            )),
        });
    }
    Ok(FoodDraft {
        source_id: Some("user".into()),
        source_name: Some(name.clone()),
        name,
        kind: Some(FoodKind::Branded),
        preparation_state,
        basis: Some(basis),
        brand: get("brand"),
        barcodes: get("barcode")
            .map(|b| {
                b.split('|')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        nutrients,
        portions: if basis == Basis::Per100g {
            vec![Portion {
                label: get("serving_label").unwrap_or_else(|| "1 ración".into()),
                amount: Some(1.0),
                unit: None,
                gram_weight: serving,
            }]
        } else {
            vec![]
        },
        notes: Some("Importado desde un CSV de etiquetas por ración.".into()),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> Vec<Row> {
        let mut rows = vec![];
        read_csv(s.as_bytes(), &mut |r| {
            rows.push(r);
            Ok(())
        })
        .unwrap();
        rows
    }

    #[test]
    fn convierte_racion_a_100g() {
        let rows = read("name,brand,serving_g,serving_label,protein[g],energy_kcal\nBarrita,Marca,30,1 barrita,6,120\n");
        let d = rows[0].draft.as_ref().unwrap();
        let p = d.nutrients.iter().find(|n| n.code == "protein").unwrap();
        assert!((p.value.unwrap() - 20.0).abs() < 1e-9);
        let e = d
            .nutrients
            .iter()
            .find(|n| n.code == "energy_kcal")
            .unwrap();
        assert!((e.value.unwrap() - 400.0).abs() < 1e-9);
        assert_eq!(d.portions[0].gram_weight, 30.0);
        assert_eq!(d.portions[0].label, "1 barrita");
    }

    #[test]
    fn errores_de_fila_y_de_cabecera() {
        let rows = read("name,serving_g,protein\nA,0,1\nB,,1\n");
        assert!(rows[0].draft.is_err());
        assert!(rows[1].draft.is_err());
        assert!(read_csv("name,protein\nA,1\n".as_bytes(), &mut |_| Ok(())).is_err());
        assert!(read_csv("name,serving_g,foo\nA,1,1\n".as_bytes(), &mut |_| Ok(())).is_err());
        let ml = read("name,serving_ml,sugars\nZumo,200,20\n");
        let d = ml[0].draft.as_ref().unwrap();
        assert_eq!(d.basis, Some(Basis::Per100ml));
        assert!(d.portions.is_empty());
    }
}
