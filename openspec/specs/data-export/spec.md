# data-export Specification

## Purpose

Exportación de informes (PDF, CSV, JSON) y de conjuntos de datos (alimentos, comidas, planes, registros, objetivos, medidas) con unidades, estado del alimento y procedencia, más copia completa en ZIP.

## Requirements

### Requirement: Conjuntos exportables
El usuario SHALL poder exportar a CSV y JSON: base de alimentos, alimentos personalizados, comidas (con versiones e ingredientes), planes (rango de fechas ≤ 366 días), registros de ingesta (rango de fechas), objetivos nutricionales (todas las versiones) y medidas corporales; y los informes semanal y mensual a PDF, CSV y JSON. El fichero se guarda donde el usuario elija en un diálogo nativo.

#### Scenario: Exportar registros
- **WHEN** el usuario exporta los registros de enero a CSV
- **THEN** se guarda un CSV con una fila por ingrediente de cada registro de enero

#### Scenario: Cancelar
- **WHEN** el usuario cancela el diálogo
- **THEN** no se escribe ningún fichero

### Requirement: Unidades, estado y procedencia
Cada valor exportado SHALL llevar su unidad; cada alimento su estado de preparación, base (100 g/100 ml), fuente, ID de origen, licencia y trabajo de importación; cada nutriente su estado (informado, calculado, traza, sin dato). Un valor sin dato MUST exportarse vacío (CSV) o `null` (JSON), nunca 0.

#### Scenario: Nutriente sin dato
- **GIVEN** un alimento sin dato de vitamina D
- **WHEN** se exporta a JSON
- **THEN** la vitamina D aparece con `value: null` y su estado

#### Scenario: Reimportar alimentos
- **GIVEN** un CSV de alimentos personalizados exportado
- **WHEN** se importa en otra instalación con la plantilla canónica
- **THEN** los alimentos se crean con los mismos nutrientes, unidades y estado de preparación

### Requirement: Historia completa en la exportación
La exportación de registros SHALL incluir los registros anulados y corregidos con su fecha de anulación y el registro al que sustituyen, y el tipo de valor (consumido, estimado, importado).

#### Scenario: Registro corregido
- **GIVEN** un registro anulado y su corrección
- **WHEN** se exportan los registros a JSON
- **THEN** aparecen ambos, el anulado con `voidedAt` y el nuevo con `replacesId`

### Requirement: Copia completa
El usuario SHALL poder exportar todos sus datos en un ZIP con un JSON por conjunto y un `manifest.json` (esquema, versión de la app, versión de migración, recuentos). Antes de exportar datos de salud (registros y medidas) SHALL avisarse de que el fichero contiene datos de salud sin cifrar.

#### Scenario: Copia
- **WHEN** el usuario confirma la copia completa
- **THEN** el ZIP contiene un fichero por conjunto y el manifiesto con los recuentos de cada uno

### Requirement: PDF de informes
Los informes SHALL poder exportarse a PDF (A4) con su texto, tablas y avisos, generado localmente sin servicios externos. Los caracteres del español SHALL mostrarse correctamente.

#### Scenario: PDF mensual
- **WHEN** el usuario exporta el informe de marzo a PDF
- **THEN** se guarda un PDF válido con las secciones del informe, los avisos y la numeración de páginas
