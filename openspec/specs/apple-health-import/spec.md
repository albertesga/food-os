# apple-health-import Specification

## Purpose

Importación del fichero «Exportar todos los datos de salud» del iPhone (ZIP o XML): peso y cintura como medidas corporales y entrenos como sugerencias de etiqueta de día. El Mac no tiene almacén de HealthKit.

## Requirements

### Requirement: Importar la exportación de Salud
Con el conector activado, el sistema SHALL importar el fichero de «Exportar todos los datos de salud» de la app Salud del iPhone (ZIP o `export.xml`) leyendo en streaming solo: peso (`HKQuantityTypeIdentifierBodyMass`), cintura (`HKQuantityTypeIdentifierWaistCircumference`) y entrenos (`Workout`). Las unidades SHALL convertirse a kg y cm; los valores fuera de los rangos de medidas corporales se rechazan con su error.

#### Scenario: Peso en libras
- **GIVEN** un registro de peso de 176,37 lb
- **WHEN** se importa
- **THEN** se guarda una medida de 80,0 kg (± 0,01) con procedencia «Apple Health (exportación)»

### Requirement: Tipos de Salud no importados
Energía activa, energía basal, alimentación y cualquier otro tipo de la exportación de Salud MUST NOT importarse.

#### Scenario: Energía activa ignorada
- **GIVEN** un fichero con registros de energía activa
- **WHEN** se importa
- **THEN** no se crea nada a partir de ellos y los objetivos no cambian

### Requirement: Sin acceso directo desde el Mac
El sistema MUST NOT intentar acceder al almacén de HealthKit desde macOS (no existe: `isHealthDataAvailable()` devuelve `false`); la ficha del conector SHALL explicar que la vía es la exportación del iPhone y que los datos del Apple Watch llegan por ella.

#### Scenario: Ficha
- **WHEN** el usuario abre el conector
- **THEN** ve los pasos «Salud → perfil → Exportar todos los datos de salud» y la nota sobre el Apple Watch

### Requirement: Entrenos como sugerencia
Los entrenos importados SHALL convertirse solo en sugerencias de etiqueta de día de entrenamiento que el usuario acepta o descarta; MUST NOT cambiar objetivos ni añadir kcal por gasto estimado.

#### Scenario: Entreno de fuerza
- **GIVEN** un entreno de fuerza el 7 de marzo
- **WHEN** se importa
- **THEN** el 7 de marzo muestra la sugerencia «fuerza» y no se aplica hasta que el usuario la acepta
