//! Lectores de formatos de importación. Rust puro (sin `tauri`): convierten cada registro de la
//! fuente en un `FoodDraft` y lo entregan a un sumidero. No validan ni escriben en la BD: eso lo
//! hacen `domain::composition::validate` y `db::foods_repo`.
pub mod apple_health;
pub mod bundled;
pub mod canonical;
pub mod json_stream;
pub mod labels;
pub mod off;
pub mod usda;

use serde::{Deserialize, Serialize};
use std::io::Read;

use crate::domain::composition::FoodDraft;
use crate::error::{AppError, AppResult};

/// Un registro leído: referencia de fila/posición y borrador o error de lectura.
pub struct Row {
    pub row_ref: String,
    pub draft: Result<FoodDraft, String>,
}

pub type Sink<'a> = dyn FnMut(Row) -> AppResult<()> + 'a;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportFormat {
    /// Plantilla canónica de FOOD OS en CSV (separador `,`, `;` o tabulador).
    CanonicalCsv,
    /// Plantilla canónica en JSON (array de objetos) o JSONL (un objeto por línea).
    CanonicalJson,
    /// Descarga JSON de USDA FoodData Central (Foundation, SR Legacy, FNDDS, Branded).
    UsdaFdcJson,
    /// Exportación CSV (separada por tabuladores) de Open Food Facts.
    OffCsv,
    /// Exportación JSONL de Open Food Facts.
    OffJsonl,
    /// Producto suelto de la API v2 de Open Food Facts guardado como JSON (Fase 10).
    OffProductJson,
    /// CSV de etiquetas propias por ración (Fase 10).
    LabelCsv,
}

impl ImportFormat {
    pub fn label(self) -> &'static str {
        match self {
            ImportFormat::CanonicalCsv => "canonical_csv",
            ImportFormat::CanonicalJson => "canonical_json",
            ImportFormat::UsdaFdcJson => "usda_fdc_json",
            ImportFormat::OffCsv => "off_csv",
            ImportFormat::OffJsonl => "off_jsonl",
            ImportFormat::OffProductJson => "off_product_json",
            ImportFormat::LabelCsv => "label_csv",
        }
    }
}

pub fn read(format: ImportFormat, reader: impl Read, sink: &mut Sink) -> AppResult<()> {
    match format {
        ImportFormat::CanonicalCsv => canonical::read_csv(reader, sink),
        ImportFormat::CanonicalJson => canonical::read_json(reader, sink),
        ImportFormat::UsdaFdcJson => usda::read(reader, sink),
        ImportFormat::OffCsv => off::read_csv(reader, sink),
        ImportFormat::OffJsonl => off::read_jsonl(reader, sink),
        ImportFormat::OffProductJson => off::read_product_json(reader, sink),
        ImportFormat::LabelCsv => labels::read_csv(reader, sink),
    }
}

pub(crate) fn file_error(msg: impl Into<String>) -> AppError {
    AppError::validation("file", msg)
}

/// Fecha `M/D/YYYY` (USDA) → `YYYY-MM-DD`; otros formatos se devuelven tal cual.
pub(crate) fn us_date_to_iso(s: &str) -> String {
    let p: Vec<&str> = s.split('/').collect();
    if let [m, d, y] = p.as_slice() {
        if let (Ok(m), Ok(d), Ok(y)) = (m.parse::<u32>(), d.parse::<u32>(), y.parse::<u32>()) {
            return format!("{y:04}-{m:02}-{d:02}");
        }
    }
    s.to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn fecha_usda() {
        assert_eq!(super::us_date_to_iso("4/1/2019"), "2019-04-01");
        assert_eq!(super::us_date_to_iso("2019-04-01"), "2019-04-01");
    }
}
