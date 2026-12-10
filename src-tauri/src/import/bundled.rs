//! Datasets oficiales incluidos en la app (ficheros ZIP sin modificar en `data/usda/`).
//! Dominio público (CC0 1.0). Procedencia y SHA-256 en `data/README.md`.
use serde::Serialize;
use std::io::{Cursor, Read};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BundledDataset {
    pub id: &'static str,
    pub name: &'static str,
    pub source_id: &'static str,
    pub file_name: &'static str,
    pub release: &'static str,
    pub records: u32,
    #[serde(skip)]
    pub bytes: &'static [u8],
}

pub const DATASETS: &[BundledDataset] = &[
    BundledDataset {
        id: "usda-foundation-2026-10",
        name: "USDA FoodData Central · Foundation Foods",
        source_id: "usda-fdc-foundation",
        file_name: "FoodData_Central_foundation_food_json_2026-10-29.zip",
        release: "2026-10-29",
        records: 424,
        bytes: include_bytes!(
            "../../../data/usda/FoodData_Central_foundation_food_json_2026-10-29.zip"
        ),
    },
    BundledDataset {
        id: "usda-sr-legacy-2018-04",
        name: "USDA FoodData Central · SR Legacy",
        source_id: "usda-fdc-sr-legacy",
        file_name: "FoodData_Central_sr_legacy_food_json_2018-04.zip",
        release: "2018-04",
        records: 7793,
        bytes: include_bytes!(
            "../../../data/usda/FoodData_Central_sr_legacy_food_json_2018-04.zip"
        ),
    },
    BundledDataset {
        id: "usda-fndds-2024-10",
        name: "USDA FoodData Central · FNDDS 2021-2023",
        source_id: "usda-fdc-fndds",
        file_name: "FoodData_Central_survey_food_json_2024-10-31.zip",
        release: "2024-10-31",
        records: 5432,
        bytes: include_bytes!(
            "../../../data/usda/FoodData_Central_survey_food_json_2024-10-31.zip"
        ),
    },
];

pub fn find(id: &str) -> AppResult<&'static BundledDataset> {
    DATASETS
        .iter()
        .find(|d| d.id == id)
        .ok_or_else(|| AppError::validation("dataset", "Dataset incluido desconocido."))
}

/// Abre el único JSON del ZIP y lo entrega a `f` como lector en streaming.
pub fn with_reader<T>(
    d: &BundledDataset,
    f: impl FnOnce(&mut dyn Read) -> AppResult<T>,
) -> AppResult<T> {
    let mut zip = zip::ZipArchive::new(Cursor::new(d.bytes))
        .map_err(|e| AppError::State(format!("ZIP incluido no válido: {e}")))?;
    let mut entry = zip
        .by_index(0)
        .map_err(|e| AppError::State(format!("ZIP incluido no válido: {e}")))?;
    f(&mut entry)
}
