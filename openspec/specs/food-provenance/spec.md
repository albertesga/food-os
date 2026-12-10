# food-provenance Specification

## Purpose

Trazabilidad de cada dato nutricional: de dónde sale, con qué licencia y atribución, cuánta confianza merece y cómo se resuelven conflictos entre fuentes, sin sobrescribir el histórico.

## Requirements

### Requirement: Procedencia de cada registro
Cada alimento con valores nutricionales SHALL guardar: fuente, ID en la fuente, fecha de obtención, última actualización declarada por la fuente (si existe), tipo de fuente, estado de verificación, licencia, indicador de calidad y clasificación de confianza. Cada valor SHALL poder indicar su derivación (analítico, calculado, etiqueta, imputado).

#### Scenario: Ficha con procedencia
- **WHEN** el usuario abre la ficha de un alimento importado de USDA FoodData Central
- **THEN** ve la fuente, el FDC ID, la fecha de importación, la licencia "dominio público (CC0 1.0)" y la confianza

### Requirement: Registro de fuentes y licencias
El sistema SHALL mantener un registro de fuentes con nombre, tipo, licencia, URL de la licencia, texto de atribución, si permite redistribución y prioridad. Las fuentes iniciales SHALL ser: catálogo FOOD OS, USDA FDC (Foundation, SR Legacy, FNDDS, Branded), Open Food Facts, BEDCA y usuario.

#### Scenario: Atribución de Open Food Facts
- **WHEN** hay al menos un alimento de Open Food Facts en la base
- **THEN** la pantalla de fuentes muestra la atribución y la licencia ODbL con su enlace

### Requirement: Datos colaborativos no verificados
Los registros de fuentes colaborativas SHALL marcarse como no verificados y la UI MUST mostrar un aviso en la ficha y en los resultados de búsqueda.

#### Scenario: Aviso en producto de Open Food Facts
- **WHEN** el usuario ve un producto importado de Open Food Facts
- **THEN** se muestra "Datos colaborativos, no verificados de forma independiente"

### Requirement: Regla de prioridad entre fuentes
Cuando varios registros del mismo estado de preparación están vinculados al mismo concepto, el sistema SHALL preferirlos en este orden: (1) genéricos locales verificados, (2) oficiales de origen analítico, (3) oficiales compilados, (4) etiqueta del fabricante, (5) colaborativos. El orden MUST ser determinista.

#### Scenario: Genérico verificado frente a colaborativo
- **WHEN** un concepto tiene un registro BEDCA verificado y uno de Open Food Facts en el mismo estado
- **THEN** el registro preferido es el de BEDCA y el otro sigue disponible

### Requirement: Prioridad para productos exactos
Para un código de barras concreto, la etiqueta del fabricante SHALL preceder a los datos genéricos, y un registro del usuario SHALL respetarse como elección explícita.

#### Scenario: Producto escaneado
- **WHEN** un código de barras tiene un registro USDA Branded y otro de Open Food Facts
- **THEN** se prefiere el de etiqueta del fabricante (USDA Branded)

### Requirement: Sin fusión por nombre
El sistema MUST NOT fusionar ni vincular automáticamente registros por similitud de nombre. Un vínculo a un concepto de catálogo SHALL crearse solo por acción del usuario o por un mapeo curado que cite el ID de fuente. El mapeo curado SHALL aplicarse al terminar cada importación a lo importado en ella, y por acción explícita del usuario, solo a registros sin vínculo: MUST NOT cambiar ni rehacer un vínculo que el usuario haya fijado o quitado.

#### Scenario: Nombres parecidos
- **WHEN** se importa "Rice, white, glutinous, unenriched, uncooked" (FDC 168883), que no está en el mapeo curado, y existe el concepto "Arroz blanco"
- **THEN** el registro se importa sin vínculo y el usuario puede vincularlo manualmente

#### Scenario: Mapeo curado por FDC ID
- **WHEN** se importa el registro FDC 2646170 «Chicken, breast, boneless, skinless, raw» de USDA Foundation
- **THEN** queda vinculado al concepto «Pechuga de pollo» porque el mapeo curado cita ese FDC ID

#### Scenario: Vínculo quitado por el usuario
- **GIVEN** el usuario quitó el vínculo de FDC 2646170
- **WHEN** se vuelve a abrir la app
- **THEN** el registro sigue sin vínculo

### Requirement: Histórico inmutable
Los valores nutricionales guardados MUST NOT modificarse ni borrarse. Una corrección SHALL crear un registro nuevo que referencia al original y lo marca como sustituido; el original sigue consultable.

#### Scenario: Intento de modificar un valor
- **WHEN** cualquier proceso intenta actualizar o borrar un valor nutricional guardado
- **THEN** la base de datos lo rechaza
