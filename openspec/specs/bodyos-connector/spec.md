# bodyos-connector Specification

## Purpose

Contrato de fichero `bodyos.training.v1` para recibir entrenos planificados y realizados, clasificación del día, volumen e intensidad de BODY OS; solo sugiere etiquetas de día y nunca añade kcal.

## Requirements

### Requirement: Contrato BODY OS
El sistema SHALL definir y validar el contrato de fichero `bodyos.training.v1` con, por día: fecha, clasificación (`rest`, `low`, `moderate`, `high`), sesiones planificadas y realizadas con nombre, modalidad (`strength`, `running`, `padel`, `other`), duración (s), volumen (series, tonelaje en kg) e intensidad (RPE 0–10, sRPE en UA). Un fichero con otro `schema` SHALL rechazarse; campos desconocidos se ignoran con aviso.

#### Scenario: Esquema desconocido
- **WHEN** se importa un fichero con `schema` «bodyos.training.v2»
- **THEN** la vista previa lo rechaza indicando la versión admitida

#### Scenario: RPE fuera de rango
- **WHEN** una sesión trae RPE 14
- **THEN** ese día se marca como error con fila y campo

### Requirement: Uso de los datos de entrenamiento
Los días importados SHALL guardarse con su procedencia y mostrarse en el planificador como sugerencia de etiqueta (strength→fuerza, running→carrera, padel→pádel, other→otro deporte; `rest` sin sesiones→descanso). Solo al aceptarla el usuario SHALL aplicarse la etiqueta, y las reglas del usuario de la Fase 7 deciden el ajuste de HC o energía. El sistema MUST NOT añadir kcal por el gasto estimado del entreno.

#### Scenario: Día de fuerza alto
- **GIVEN** la regla del usuario «fuerza: +40 g de HC» y un día BODY OS `high` con sesión de fuerza
- **WHEN** el usuario acepta la sugerencia
- **THEN** el día queda etiquetado «fuerza» y su objetivo de HC sube 40 g por la regla del usuario, sin otros cambios

#### Scenario: Sin aceptar
- **WHEN** el usuario no acepta la sugerencia
- **THEN** el día y sus objetivos no cambian
