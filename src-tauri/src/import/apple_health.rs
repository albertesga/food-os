//! Lector en streaming de la exportación de Apple Health (`export.zip` → `apple_health_export/
//! export.xml`, o el XML suelto) con `quick-xml` (ADR 0004). Solo mira elementos `Record` de peso y
//! cintura y `Workout`; ignora el resto sin cargarlo. Pendiente de verificar con una exportación
//! real (no se tuvo acceso a una): los nombres de elemento y atributo siguen el DTD que Apple
//! incluye en la cabecera del fichero (`HealthKit Export Version`).
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Seek};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use quick_xml::XmlVersion;

use crate::domain::interop::apple_health::{
    duration_s, local_date, measurement_kind, to_internal, workout_activity, HealthItem,
};
use crate::domain::interop::RowIssue;
use crate::error::AppResult;

#[derive(Debug, Default)]
pub struct HealthScan {
    pub items: Vec<HealthItem>,
    pub errors: Vec<RowIssue>,
    /// Registros leídos de los tipos que se importan.
    pub records_read: u32,
    /// Otros tipos encontrados (solo recuento, no se leen sus valores).
    pub ignored: BTreeMap<String, u64>,
    /// Errores no guardados por superar `MAX_ERRORS` (solo recuento).
    pub errors_omitted: u64,
}

/// Topes de memoria (criterio FOOD OS): errores guardados, tipos ignorados distintos, tamaño de
/// un elemento XML y relación de compresión del ZIP.
pub const MAX_ERRORS: usize = 200;
const MAX_IGNORED_KINDS: usize = 200;
const MAX_ELEMENT_BYTES: usize = 1 << 20;
const MAX_ZIP_RATIO: u64 = 100;
/// Tamaño máximo descomprimido de `export.xml`.
pub const MAX_XML_BYTES: u64 = 8 * 1024 * 1024 * 1024;

fn push_err(scan: &mut HealthScan, i: RowIssue) {
    if scan.errors.len() < MAX_ERRORS {
        scan.errors.push(i);
    } else {
        scan.errors_omitted += 1;
    }
}

fn attrs(e: &BytesStart) -> BTreeMap<String, String> {
    e.attributes()
        .flatten()
        .filter_map(|a| {
            let k = a.key.as_ref().to_string();
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|v| (k, v.into_owned()))
        })
        .collect()
}

fn issue(row: u64, field: &str, message: &str) -> RowIssue {
    RowIssue {
        row_ref: format!("registro {row}"),
        field: Some(field.into()),
        message: message.into(),
    }
}

fn record(n: u64, a: &BTreeMap<String, String>, scan: &mut HealthScan) {
    let t = a.get("type").map(String::as_str).unwrap_or("");
    let Some(kind) = measurement_kind(t) else {
        let key: String = t.chars().take(80).collect();
        let key = if scan.ignored.contains_key(&key) || scan.ignored.len() < MAX_IGNORED_KINDS {
            key
        } else {
            "(otros tipos)".to_string()
        };
        *scan.ignored.entry(key).or_default() += 1;
        return;
    };
    scan.records_read += 1;
    let start = a.get("startDate").cloned().unwrap_or_default();
    let Some(date) = local_date(&start) else {
        push_err(scan, issue(n, "startDate", "Fecha no válida."));
        return;
    };
    let Some(raw) = a.get("value").and_then(|v| v.trim().parse::<f64>().ok()) else {
        push_err(scan, issue(n, "value", "Valor no numérico."));
        return;
    };
    let unit = a.get("unit").map(String::as_str).unwrap_or("");
    let Some(value) = to_internal(kind, raw, unit) else {
        push_err(scan, issue(n, "unit", "Unidad no admitida."));
        return;
    };
    scan.items.push(HealthItem::Measurement {
        kind,
        date,
        value,
        source_name: a.get("sourceName").cloned().unwrap_or_default(),
        start,
    });
}

fn workout(n: u64, a: &BTreeMap<String, String>, scan: &mut HealthScan) {
    scan.records_read += 1;
    let start = a.get("startDate").cloned().unwrap_or_default();
    let Some(date) = local_date(&start) else {
        push_err(scan, issue(n, "startDate", "Fecha no válida."));
        return;
    };
    let t = a.get("workoutActivityType").cloned().unwrap_or_default();
    scan.items.push(HealthItem::Workout {
        date,
        activity: workout_activity(&t),
        activity_type: t,
        duration_s: a
            .get("duration")
            .and_then(|d| d.trim().parse::<f64>().ok())
            .and_then(|d| duration_s(d, a.get("durationUnit").map(String::as_str))),
        source_name: a.get("sourceName").cloned().unwrap_or_default(),
        start,
    });
}

/// Recorre el XML. Falla si no es una exportación de Salud (`HealthData` como raíz).
pub fn scan_xml(reader: impl BufRead) -> AppResult<HealthScan> {
    let mut xml = Reader::from_reader(reader);
    xml.config_mut().trim_text(true);
    let mut buf = Vec::new();
    let mut scan = HealthScan::default();
    let mut root_seen = false;
    let mut n: u64 = 0;
    loop {
        let ev = xml.read_event_into(&mut buf).map_err(|e| {
            super::file_error(format!(
                "XML no válido (posición {}): {e}",
                xml.buffer_position()
            ))
        })?;
        let size = match &ev {
            Event::Start(e) | Event::Empty(e) => e.len(),
            Event::Text(t) => t.len(),
            Event::CData(t) => t.len(),
            _ => 0,
        };
        if size > MAX_ELEMENT_BYTES {
            return Err(super::file_error(
                "El fichero contiene un elemento XML demasiado grande: no parece una exportación de Salud.",
            ));
        }
        match ev {
            Event::Start(ref e) | Event::Empty(ref e) => {
                let name = e.name();
                match name.as_ref() {
                    "HealthData" => root_seen = true,
                    "Record" if root_seen => {
                        n += 1;
                        record(n, &attrs(e), &mut scan);
                    }
                    "Workout" if root_seen => {
                        n += 1;
                        workout(n, &attrs(e), &mut scan);
                    }
                    _ if !root_seen => {
                        return Err(super::file_error(
                            "No es una exportación de Apple Health (falta el elemento HealthData).",
                        ))
                    }
                    _ => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    if !root_seen {
        return Err(super::file_error(
            "No es una exportación de Apple Health (falta el elemento HealthData).",
        ));
    }
    Ok(scan)
}

/// ZIP de la exportación: busca `export.xml` (no `export_cda.xml`).
pub fn scan_zip(reader: impl Read + Seek) -> AppResult<HealthScan> {
    let mut z = zip::ZipArchive::new(reader)
        .map_err(|_| super::file_error("No se pudo abrir el ZIP: ¿está dañado?"))?;
    let name = (0..z.len())
        .filter_map(|i| z.by_index(i).ok().map(|f| f.name().to_string()))
        .find(|n| n == "export.xml" || n.ends_with("/export.xml"))
        .ok_or_else(|| super::file_error("El ZIP no contiene export.xml."))?;
    let f = z
        .by_name(&name)
        .map_err(|_| super::file_error("No se pudo leer export.xml dentro del ZIP."))?;
    // Defensa frente a ZIP manipulados: tamaño declarado, relación de compresión y tope real.
    if f.size() > MAX_XML_BYTES || f.size() > f.compressed_size().max(1) * MAX_ZIP_RATIO {
        return Err(super::file_error(
            "export.xml es demasiado grande o tiene una compresión anómala.",
        ));
    }
    let limit = f.size().min(MAX_XML_BYTES);
    scan_xml(BufReader::with_capacity(1 << 16, f.take(limit)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::interop::DayActivity;
    use crate::domain::tracking::body::MeasurementKind;

    // Fixture SINTÉTICO con la estructura de la exportación (valores inventados).
    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE HealthData [
<!ELEMENT HealthData (ExportDate,Me,(Record|Workout)*)>
]>
<HealthData locale="es_ES">
 <ExportDate value="2027-03-10 09:00:00 +0100"/>
 <Me HKCharacteristicTypeIdentifierBiologicalSex="HKBiologicalSexNotSet"/>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Báscula &amp; Co" unit="lb" creationDate="2027-03-05 08:01:00 +0100" startDate="2027-03-05 08:00:00 +0100" endDate="2027-03-05 08:00:00 +0100" value="176.37"/>
 <Record type="HKQuantityTypeIdentifierWaistCircumference" sourceName="Salud" unit="cm" startDate="2027-03-06 08:00:00 +0100" endDate="2027-03-06 08:00:00 +0100" value="84.5">
  <MetadataEntry key="HKWasUserEntered" value="1"/>
 </Record>
 <Record type="HKQuantityTypeIdentifierActiveEnergyBurned" sourceName="Watch" unit="kcal" startDate="2027-03-06 10:00:00 +0100" endDate="2027-03-06 10:05:00 +0100" value="35"/>
 <Record type="HKQuantityTypeIdentifierBodyMass" sourceName="Salud" unit="oz" startDate="2027-03-07 08:00:00 +0100" endDate="2027-03-07 08:00:00 +0100" value="2800"/>
 <Workout workoutActivityType="HKWorkoutActivityTypeTraditionalStrengthTraining" duration="55" durationUnit="min" sourceName="Watch" startDate="2027-03-07 18:00:00 +0100" endDate="2027-03-07 18:55:00 +0100">
  <WorkoutStatistics type="HKQuantityTypeIdentifierActiveEnergyBurned" sum="300" unit="kcal"/>
 </Workout>
</HealthData>"#;

    #[test]
    fn lee_peso_cintura_y_entrenos_e_ignora_el_resto() {
        let s = scan_xml(XML.as_bytes()).unwrap();
        assert_eq!(s.records_read, 4);
        assert_eq!(s.items.len(), 3);
        match &s.items[0] {
            HealthItem::Measurement {
                kind,
                date,
                value,
                source_name,
                ..
            } => {
                assert_eq!(
                    (*kind, date.as_str()),
                    (MeasurementKind::Weight, "2027-03-05")
                );
                assert!((value - 80.0).abs() < 0.01);
                assert_eq!(source_name, "Báscula & Co");
            }
            _ => panic!(),
        }
        match &s.items[2] {
            HealthItem::Workout {
                activity,
                duration_s,
                ..
            } => {
                assert_eq!(activity.activity, DayActivity::Strength);
                assert_eq!(*duration_s, Some(3300.0));
            }
            _ => panic!(),
        }
        assert_eq!(s.errors.len(), 1);
        assert_eq!(s.errors[0].field.as_deref(), Some("unit"));
        assert_eq!(
            s.ignored.get("HKQuantityTypeIdentifierActiveEnergyBurned"),
            Some(&1)
        );
    }

    #[test]
    fn zip_y_ficheros_no_validos() {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("apple_health_export/export_cda.xml", o)
                .unwrap();
            std::io::Write::write_all(&mut z, b"<ClinicalDocument/>").unwrap();
            z.start_file("apple_health_export/export.xml", o).unwrap();
            std::io::Write::write_all(&mut z, XML.as_bytes()).unwrap();
            z.finish().unwrap();
        }
        buf.set_position(0);
        assert_eq!(scan_zip(buf).unwrap().items.len(), 3);
        assert!(scan_xml("<Other><Record/></Other>".as_bytes()).is_err());
        assert!(scan_xml("<HealthData><Record".as_bytes()).is_err());
        assert!(scan_zip(std::io::Cursor::new(b"no zip".to_vec())).is_err());
    }
}
