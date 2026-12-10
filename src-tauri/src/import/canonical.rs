//! Plantilla canónica de FOOD OS (CSV y JSON/JSONL). Documentada en `docs/data-sources.md`.
//!
//! Columnas CSV: `source_food_id, name, preparation_state, basis, brand, barcode, category,
//! food_group, scientific_name, aliases, edible_portion_pct, portion_label, portion_grams, notes`
//! y una columna por nutriente con su código (`protein`) y, opcionalmente, unidad (`sodium[g]`).
//! Celdas: vacío = sin dato; `tr`/`traza` = trazas; `<…` = bajo el límite de detección.
//! Listas (`barcode`, `aliases`) separadas por `|`.
use serde_json::Value;
use std::io::{BufRead, BufReader, Read};

use super::{json_stream, Row, Sink};
use crate::domain::composition::{
    enum_parse, nutrients, prep, Basis, FoodDraft, Portion, RawNutrient, ValueStatus,
};
use crate::error::AppResult;

const META: [&str; 14] = [
    "source_food_id",
    "name",
    "preparation_state",
    "basis",
    "brand",
    "barcode",
    "category",
    "food_group",
    "scientific_name",
    "aliases",
    "edible_portion_pct",
    "portion_label",
    "portion_grams",
    "notes",
];

/// Columnas de procedencia que añade la exportación de FOOD OS (Fase 10). Al importar se ignoran:
/// la procedencia del alimento importado es la fuente que elige el usuario.
pub const PROVENANCE_COLUMNS: &[&str] = &[
    "food_id",
    "kind",
    "source_id",
    "source",
    "license",
    "attribution",
    "import_job_id",
    "obtained_at",
    "created_at",
    "verification_status",
    "quality",
    "confidence",
    "derived_from_food_id",
    "superseded_by_food_id",
    "source_name",
];

/// Cabecera de nutriente: `code`, `code[unit]` o `code (unit)`.
pub(crate) fn nutrient_header(h: &str) -> Option<(String, Option<String>)> {
    let h = h.trim();
    let (code, unit) = match h.find(['[', '(']) {
        Some(i) => (
            h[..i].trim(),
            Some(h[i + 1..].trim_end_matches([']', ')']).trim().to_string()),
        ),
        None => (h, None),
    };
    let code = code.to_lowercase();
    nutrients::find(&code).map(|_| (code, unit))
}

pub(crate) fn parse_number(s: &str) -> Option<f64> {
    let t = s.trim();
    let t = if t.contains(',') && !t.contains('.') {
        t.replace(',', ".")
    } else {
        t.to_string()
    };
    t.parse::<f64>().ok()
}

/// Valor de celda → (valor, estado). `None` = sin dato (no se guarda).
pub(crate) fn parse_cell(s: &str) -> Result<Option<(Option<f64>, ValueStatus)>, String> {
    let t = s.trim().to_lowercase();
    if t.is_empty() {
        return Ok(None);
    }
    if matches!(t.as_str(), "tr" | "traza" | "trazas" | "trace") {
        return Ok(Some((None, ValueStatus::Trace)));
    }
    if t.starts_with('<') {
        return Ok(Some((None, ValueStatus::BelowDetection)));
    }
    parse_number(&t)
        .map(|v| Some((Some(v), ValueStatus::Reported)))
        .ok_or_else(|| format!("Valor no numérico: «{s}»."))
}

fn list(s: Option<&str>) -> Vec<String> {
    s.map(|s| {
        s.split('|')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect()
    })
    .unwrap_or_default()
}

fn opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Construye el borrador a partir de pares (campo, texto).
fn build(
    get: &dyn Fn(&str) -> Option<String>,
    nutrient_cells: Vec<(String, Option<String>, String)>,
) -> Result<FoodDraft, String> {
    let basis = match opt(get("basis").as_deref()).as_deref() {
        None => None,
        Some(b) => Some(
            enum_parse::<Basis>(b)
                .ok_or_else(|| format!("Base no válida: {b} (per_100g o per_100ml)."))?,
        ),
    };
    let preparation_state = match opt(get("preparation_state").as_deref()) {
        None => None,
        Some(p) => {
            Some(prep::parse(&p).ok_or_else(|| format!("Estado de preparación no válido: {p}."))?)
        }
    };
    let num = |k: &str| -> Result<Option<f64>, String> {
        match opt(get(k).as_deref()) {
            None => Ok(None),
            Some(v) => parse_number(&v)
                .map(Some)
                .ok_or_else(|| format!("{k}: valor no numérico «{v}».")),
        }
    };
    let mut portions = vec![];
    if let (Some(label), Some(g)) = (opt(get("portion_label").as_deref()), num("portion_grams")?) {
        portions.push(Portion {
            label,
            amount: None,
            unit: None,
            gram_weight: g,
        });
    }
    let mut nutrients_out = vec![];
    for (code, unit, cell) in nutrient_cells {
        if let Some((value, status)) = parse_cell(&cell)? {
            nutrients_out.push(RawNutrient {
                code,
                value,
                unit,
                status,
                derivation: None,
            });
        }
    }
    Ok(FoodDraft {
        source_id: None,
        source_food_id: opt(get("source_food_id").as_deref()),
        name: get("name").unwrap_or_default(),
        source_name: opt(get("name").as_deref()),
        kind: None,
        preparation_state,
        basis,
        brand: opt(get("brand").as_deref()),
        scientific_name: opt(get("scientific_name").as_deref()),
        barcodes: list(get("barcode").as_deref()),
        category: opt(get("category").as_deref()),
        food_group: opt(get("food_group").as_deref()),
        aliases: list(get("aliases").as_deref()),
        nutrients: nutrients_out,
        portions,
        source_updated_at: None,
        edible_portion_pct: num("edible_portion_pct")?,
        notes: opt(get("notes").as_deref()),
    })
}

pub(crate) fn detect_delimiter(first_line: &str) -> u8 {
    let c = |ch| first_line.matches(ch).count();
    if c('\t') > c(',') && c('\t') >= c(';') {
        b'\t'
    } else if c(';') > c(',') {
        b';'
    } else {
        b','
    }
}

pub fn read_csv(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    let mut br = BufReader::new(reader);
    let mut first = String::new();
    br.read_line(&mut first)
        .map_err(|e| super::file_error(format!("No se pudo leer el fichero: {e}")))?;
    let first = first.trim_start_matches('\u{feff}').to_string();
    let delim = detect_delimiter(&first);
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delim)
        .flexible(true)
        .from_reader(first.as_bytes().chain(br));
    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| super::file_error(format!("Cabecera CSV no válida: {e}")))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    if !headers.iter().any(|h| h.eq_ignore_ascii_case("name")) {
        return Err(super::file_error("Falta la columna obligatoria «name»."));
    }
    let unknown: Vec<&String> = headers
        .iter()
        .filter(|h| {
            let l = h.to_lowercase();
            !META.contains(&l.as_str())
                && !PROVENANCE_COLUMNS.contains(&l.as_str())
                && nutrient_header(h).is_none()
        })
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
                        .position(|h| h.eq_ignore_ascii_case(k))
                        .and_then(|p| rec.get(p))
                        .map(str::to_string)
                };
                let cells = headers
                    .iter()
                    .enumerate()
                    .filter_map(|(p, h)| {
                        nutrient_header(h)
                            .map(|(c, u)| (c, u, rec.get(p).unwrap_or("").to_string()))
                    })
                    .collect();
                build(&get, cells)
            });
        sink(Row { row_ref, draft })?;
    }
    Ok(())
}

fn json_scalar(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(a) => Some(
            a.iter()
                .filter_map(json_scalar)
                .collect::<Vec<_>>()
                .join("|"),
        ),
        Value::Object(_) => None,
    }
}

fn from_json(v: Value) -> Result<FoodDraft, String> {
    let obj = v
        .as_object()
        .ok_or("Cada registro debe ser un objeto JSON.")?;
    let get = |k: &str| obj.get(k).and_then(json_scalar);
    let mut cells = vec![];
    if let Some(n) = obj.get("nutrients") {
        let n = n.as_object().ok_or("«nutrients» debe ser un objeto.")?;
        for (k, val) in n {
            let (code, unit_h) =
                nutrient_header(k).ok_or_else(|| format!("Nutriente desconocido: {k}."))?;
            match val {
                Value::Object(o) => {
                    let unit = o
                        .get("unit")
                        .and_then(|u| u.as_str())
                        .map(str::to_string)
                        .or(unit_h);
                    let status = o.get("status").and_then(|s| s.as_str());
                    let cell = match status {
                        Some("trace") => "tr".to_string(),
                        Some("below_detection") => "<".to_string(),
                        Some("not_available") => String::new(),
                        _ => o.get("value").and_then(json_scalar).unwrap_or_default(),
                    };
                    cells.push((code, unit, cell));
                }
                other => cells.push((code, unit_h, json_scalar(other).unwrap_or_default())),
            }
        }
    }
    build(&get, cells)
}

/// ¿Es una exportación `foodos.export.v1` (sobre con `records`)? Mira solo el inicio del búfer.
fn is_export_envelope(br: &mut BufReader<impl Read>) -> AppResult<bool> {
    let buf = br
        .fill_buf()
        .map_err(|e| super::file_error(format!("No se pudo leer: {e}")))?;
    let head = String::from_utf8_lossy(&buf[..buf.len().min(4096)]);
    Ok(head.contains(crate::domain::export::SCHEMA) && head.contains("\"records\""))
}

pub fn read_json(reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    let mut br = BufReader::new(reader);
    let first = loop {
        let buf = br
            .fill_buf()
            .map_err(|e| super::file_error(format!("No se pudo leer: {e}")))?;
        match buf
            .iter()
            .position(|b| !b.is_ascii_whitespace() && *b != 0xEF && *b != 0xBB && *b != 0xBF)
        {
            Some(p) => {
                let c = buf[p];
                br.consume(p);
                break Some(c);
            }
            None if buf.is_empty() => break None,
            None => {
                let n = buf.len();
                br.consume(n);
            }
        }
    };
    match first {
        Some(b'[') => json_stream::top_array(br, &mut |i, v| {
            sink(Row {
                row_ref: format!("#{i}"),
                draft: from_json(v),
            })
        }),
        Some(b'{') if is_export_envelope(&mut br)? => {
            json_stream::object_array(br, &["records"], &mut |i, v| {
                sink(Row {
                    row_ref: format!("#{i}"),
                    draft: from_json(v),
                })
            })
            .map(|_| ())
        }
        Some(b'{') => {
            for (i, line) in br.lines().enumerate() {
                let line = line.map_err(|e| super::file_error(format!("No se pudo leer: {e}")))?;
                if line.trim().is_empty() {
                    continue;
                }
                let draft = serde_json::from_str::<Value>(&line)
                    .map_err(|e| format!("JSON no válido: {e}"))
                    .and_then(from_json);
                sink(Row {
                    row_ref: format!("línea {}", i + 1),
                    draft,
                })?;
            }
            Ok(())
        }
        _ => Err(super::file_error(
            "El JSON debe ser un array de objetos o JSONL (un objeto por línea).",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(f: impl FnOnce(&mut Sink) -> AppResult<()>) -> Vec<Row> {
        let mut rows = vec![];
        f(&mut |r| {
            rows.push(r);
            Ok(())
        })
        .unwrap();
        rows
    }

    // Datos SINTÉTICOS de prueba (no son valores de ningún alimento real).
    #[test]
    fn csv_con_punto_y_coma_y_unidades() {
        let csv = "name;preparation_state;protein;sodium[g];sugars;fiber;barcode\nAlimento A;hervido;3,5;0,1;tr;;4006381333931\n;crudo;x;;;;\n";
        let rows = collect(|s| read_csv(csv.as_bytes(), s));
        assert_eq!(rows.len(), 2);
        let d = rows[0].draft.as_ref().unwrap();
        assert_eq!(
            d.preparation_state,
            Some(crate::domain::composition::PreparationState::Boiled)
        );
        let p = d.nutrients.iter().find(|n| n.code == "protein").unwrap();
        assert_eq!(p.value, Some(3.5));
        let na = d.nutrients.iter().find(|n| n.code == "sodium").unwrap();
        assert_eq!(na.unit.as_deref(), Some("g"));
        assert_eq!(
            d.nutrients
                .iter()
                .find(|n| n.code == "sugars")
                .unwrap()
                .status,
            ValueStatus::Trace
        );
        assert!(d.nutrients.iter().all(|n| n.code != "fiber"));
        assert_eq!(d.barcodes, vec!["4006381333931"]);
        assert_eq!(rows[1].row_ref, "fila 3");
        assert!(rows[1].draft.is_err());
    }

    #[test]
    fn csv_columna_desconocida() {
        let mut sink = |_r: Row| Ok(());
        assert!(read_csv("name,proteina\nA,1\n".as_bytes(), &mut sink).is_err());
    }

    #[test]
    fn json_array_y_jsonl() {
        let arr = r#"[{"name":"A","nutrients":{"protein":1.5,"vitamin_c":{"value":2,"unit":"mg"},"sugars":{"status":"trace"}}}]"#;
        let rows = collect(|s| read_json(arr.as_bytes(), s));
        let d = rows[0].draft.as_ref().unwrap();
        assert_eq!(d.nutrients.len(), 3);
        let jsonl = "{\"name\":\"A\"}\n\n{\"name\":\"B\",\"nutrients\":{\"xx\":1}}\n";
        let rows = collect(|s| read_json(jsonl.as_bytes(), s));
        assert_eq!(rows.len(), 2);
        assert!(rows[1].draft.is_err());
    }
}
