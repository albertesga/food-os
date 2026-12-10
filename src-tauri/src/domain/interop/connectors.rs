//! Catálogo de conectores (Fase 10). Cada conector declara fuente, autenticación, permisos, campos
//! que importa y que nunca importa, destino y etiqueta de procedencia. Todos desactivados por
//! defecto; activarlos requiere el consentimiento explícito del usuario (ver `db::interop_repo`).
use serde::Serialize;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    /// Lee un fichero que elige el usuario. Sin red ni credenciales.
    File,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorDef {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: ConnectorKind,
    pub source: &'static str,
    pub authentication: &'static str,
    pub permissions: &'static [&'static str],
    pub fields: &'static [&'static str],
    pub never_imports: &'static [&'static str],
    pub destination: &'static str,
    pub provenance_label: &'static str,
    pub purpose: &'static str,
    pub instructions: &'static [&'static str],
    pub notes: &'static [&'static str],
    pub file_extensions: &'static [&'static str],
}

pub const APPLE_HEALTH: &str = "apple_health_export";
pub const BODYOS: &str = "bodyos_file";

pub const CONNECTORS: &[ConnectorDef] = &[
    ConnectorDef {
        id: APPLE_HEALTH,
        name: "Apple Health (exportación del iPhone)",
        kind: ConnectorKind::File,
        source: "Fichero «Exportar todos los datos de salud» de la app Salud del iPhone (export.zip o export.xml).",
        authentication: "Ninguna: lees un fichero que tú eliges. Sin conexión de red.",
        permissions: &["Leer el fichero que elijas en el diálogo, solo en el momento de importar."],
        fields: &[
            "Peso corporal (HKQuantityTypeIdentifierBodyMass) → medidas corporales, en kg",
            "Perímetro de cintura (HKQuantityTypeIdentifierWaistCircumference) → medidas corporales, en cm",
            "Entrenamientos (Workout: tipo, fecha, duración) → solo sugerencias de etiqueta de día",
        ],
        never_imports: &[
            "Energía activa o en reposo (no se añaden kcal por el ejercicio)",
            "Alimentación y nutrientes",
            "Cualquier otro tipo de dato de Salud (frecuencia cardiaca, sueño, ciclo, etc.)",
        ],
        destination: "Medidas corporales locales (con procedencia) y sugerencias de etiqueta en el planificador.",
        provenance_label: "Apple Health (exportación)",
        purpose: "Ver tu peso y cintura junto a tu nutrición y sugerir etiquetas de día de entrenamiento que tú decides aplicar.",
        instructions: &[
            "En el iPhone, abre Salud y toca tu foto o tus iniciales (arriba a la derecha).",
            "Toca «Exportar todos los datos de salud» y comparte el fichero con tu Mac (AirDrop, Archivos…).",
            "En FOOD OS, elige ese fichero export.zip (o el export.xml que contiene).",
        ],
        notes: &[
            "macOS no tiene almacén de HealthKit: el Mac no puede leer Salud directamente (isHealthDataAvailable() devuelve false). Por eso se usa la exportación oficial del iPhone.",
            "Los datos del Apple Watch se sincronizan con Salud del iPhone y llegan en esa misma exportación.",
            "Apple no documenta el formato del fichero más allá de que es XML: el lector solo usa los campos indicados e ignora el resto.",
        ],
        file_extensions: &["zip", "xml"],
    },
    ConnectorDef {
        id: BODYOS,
        name: "BODY OS (fichero de entrenamiento)",
        kind: ConnectorKind::File,
        source: "Fichero JSON con el esquema «bodyos.training.v1» exportado por BODY OS.",
        authentication: "Ninguna: lees un fichero que tú eliges. Sin conexión de red.",
        permissions: &["Leer el fichero que elijas en el diálogo, solo en el momento de importar."],
        fields: &[
            "Entrenamiento planificado y realizado (nombre, modalidad, duración)",
            "Clasificación del día (descanso, baja, moderada, alta)",
            "Volumen de la sesión (series, tonelaje en kg)",
            "Intensidad de la sesión (RPE 0–10, sRPE en UA)",
        ],
        never_imports: &[
            "Gasto energético estimado (no se añaden kcal por el entrenamiento)",
            "Datos de salud que no sean de entrenamiento",
        ],
        destination: "Sugerencias de etiqueta de día en el planificador; tus reglas de la Fase 7 deciden el ajuste de hidratos.",
        provenance_label: "BODY OS",
        purpose: "Sugerir la etiqueta de entrenamiento de cada día para que tus reglas repartan los hidratos de carbono.",
        instructions: &[
            "Exporta desde BODY OS el fichero de entrenamiento (bodyos.training.v1).",
            "En FOOD OS, elige ese fichero y revisa la vista previa.",
        ],
        notes: &[
            "BODY OS todavía no existe: este conector define el contrato de fichero para cuando exista.",
            "Las sugerencias no cambian nada hasta que las aceptas.",
        ],
        file_extensions: &["json"],
    },
];

pub fn find(id: &str) -> AppResult<&'static ConnectorDef> {
    CONNECTORS
        .iter()
        .find(|c| c.id == id)
        .ok_or_else(|| AppError::validation("connectorId", "Conector desconocido."))
}

/// Campos que se registran en el consentimiento (lo que el usuario vio y aceptó).
pub fn consent_fields(c: &ConnectorDef) -> Vec<String> {
    c.fields.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todos_los_conectores_son_de_fichero_y_declaran_su_ficha() {
        for c in CONNECTORS {
            assert_eq!(c.kind, ConnectorKind::File);
            assert!(
                !c.fields.is_empty() && !c.never_imports.is_empty(),
                "{}",
                c.id
            );
            assert!(c.authentication.contains("Sin conexión de red"));
        }
        assert!(find("nope").is_err());
        assert!(find(APPLE_HEALTH)
            .unwrap()
            .never_imports
            .iter()
            .any(|f| f.contains("Energía activa")));
    }
}
