//! Exportación (Fase 10): formatos, sobre JSON versionado y maquetación de informes para PDF y CSV.
//! El redondeo solo se aplica en el PDF (presentación); CSV y JSON llevan el valor almacenado.
pub mod pdf;
pub mod report;

use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = "foodos.export.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    Csv,
    Json,
    Pdf,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Csv => "csv",
            ExportFormat::Json => "json",
            ExportFormat::Pdf => "pdf",
        }
    }
}

/// Conjuntos de datos exportables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dataset {
    Foods,
    CustomFoods,
    Meals,
    Plans,
    Intake,
    Targets,
    BodyMeasurements,
}

impl Dataset {
    pub const ALL: [Dataset; 7] = [
        Dataset::Foods,
        Dataset::CustomFoods,
        Dataset::Meals,
        Dataset::Plans,
        Dataset::Intake,
        Dataset::Targets,
        Dataset::BodyMeasurements,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Dataset::Foods => "foods",
            Dataset::CustomFoods => "custom_foods",
            Dataset::Meals => "meals",
            Dataset::Plans => "plans",
            Dataset::Intake => "intake",
            Dataset::Targets => "targets",
            Dataset::BodyMeasurements => "body_measurements",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Dataset::Foods => "Base de alimentos",
            Dataset::CustomFoods => "Alimentos personalizados",
            Dataset::Meals => "Comidas",
            Dataset::Plans => "Planes",
            Dataset::Intake => "Registros de ingesta",
            Dataset::Targets => "Objetivos nutricionales",
            Dataset::BodyMeasurements => "Medidas corporales",
        }
    }
    /// Contiene datos de salud (RGPD art. 9): se avisa antes de exportar.
    pub fn health_data(self) -> bool {
        matches!(
            self,
            Dataset::Intake | Dataset::BodyMeasurements | Dataset::Targets
        )
    }
    /// Necesita rango de fechas.
    pub fn dated(self) -> bool {
        matches!(self, Dataset::Plans | Dataset::Intake)
    }
}

/// Unidades internas, repetidas en cada fichero JSON.
pub fn units() -> serde_json::Value {
    serde_json::json!({
        "mass": "g (alimentos), kg (peso corporal)",
        "length": "cm",
        "energy": "kcal (kJ cuando el nutriente es energy_kj)",
        "volume": "ml",
        "dates": "ISO 8601; días como fecha local AAAA-MM-DD, instantes en UTC",
        "nutrient_basis": "por 100 g o 100 ml del alimento en el estado de preparación indicado",
        "missing_values": "null = sin dato (nunca 0)"
    })
}

/// Cabecera de un JSON de exportación en streaming; se cierra con [`JSON_TAIL`].
pub fn json_head(
    dataset: &str,
    generated_at: &str,
    app_version: &str,
    extra: serde_json::Value,
) -> String {
    let head = serde_json::json!({
        "schema": SCHEMA,
        "dataset": dataset,
        "generated_at": generated_at,
        "app_version": app_version,
        "units": units(),
        "meta": extra,
    });
    let s = head.to_string();
    // Se reabre el objeto para añadir "records" en streaming.
    format!("{},\"records\":[", &s[..s.len() - 1])
}

pub const JSON_TAIL: &str = "]}\n";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cabecera_json_valida() {
        let s = format!(
            "{}{}{}",
            json_head(
                "foods",
                "2027-01-01T00:00:00Z",
                "0.1.0",
                serde_json::json!({})
            ),
            "{\"a\":1}",
            JSON_TAIL
        );
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["schema"], SCHEMA);
        assert_eq!(v["records"][0]["a"], 1);
        assert_eq!(v["units"]["missing_values"], "null = sin dato (nunca 0)");
    }

    #[test]
    fn datos_de_salud_marcados() {
        assert!(Dataset::Intake.health_data());
        assert!(Dataset::BodyMeasurements.health_data());
        assert!(!Dataset::Foods.health_data());
    }
}
