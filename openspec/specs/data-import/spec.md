# data-import Specification

## Purpose

Importación de comidas y registros de ingesta desde exportaciones de FOOD OS o CSV, recalculados con la base local, sin sobrescribir ni anular nada existente.

## Requirements

### Requirement: Importar comidas
El sistema SHALL importar comidas desde una exportación JSON de FOOD OS creando siempre comidas nuevas; un nombre ya existente recibe el sufijo «(importada)». Los ingredientes SHALL resolverse por ID de alimento o por fuente e ID de origen; un ingrediente sin resolver hace que la comida se omita con su error.

#### Scenario: Nombre repetido
- **GIVEN** una comida local «Bol de avena»
- **WHEN** se importa otra «Bol de avena»
- **THEN** se crea «Bol de avena (importada)» y la local no cambia

### Requirement: Importar registros de ingesta
El sistema SHALL importar registros de ingesta desde una exportación JSON de FOOD OS o un CSV (fecha, hora, franja, alimento, cantidad, unidad, estado de preparación) como registros de tipo «importado», calculados con el motor de la Fase 3 y la base local. Los registros anulados del fichero MUST NOT importarse. Si el fichero trae totales que difieren más de un 1 % de lo recalculado SHALL mostrarse un aviso.

#### Scenario: Día con registros existentes
- **GIVEN** el 3 de enero ya tiene registros
- **WHEN** la vista previa incluye registros del 3 de enero
- **THEN** ese día aparece marcado y por defecto se omite; solo se añade si el usuario lo elige

#### Scenario: Tipo importado
- **WHEN** se importan registros
- **THEN** el panel los suma como «importado», separado de consumido y estimado

### Requirement: Producto de Open Food Facts y etiquetas
El sistema SHALL importar un producto suelto de Open Food Facts (JSON de la API v2 con `code` y `product`) con el mismo mapeo y licencia (ODbL) que el importador OFF de la Fase 2, y un CSV de etiquetas propias por ración (g o ml) que se convierte a 100 g/100 ml guardando la ración como porción, con fuente «Etiqueta del usuario».

#### Scenario: Etiqueta por ración
- **WHEN** se importa una etiqueta con 6 g de proteína por ración de 30 g
- **THEN** el alimento tiene 20 g de proteína por 100 g y la porción «1 ración = 30 g»
