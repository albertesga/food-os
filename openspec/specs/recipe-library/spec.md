# recipe-library Specification

## Purpose

Biblioteca de recetas incluida en la app, con ingredientes citados a USDA, valores calculados por el motor nutricional, guardado como comida e imagen (foto con licencia libre o ilustración).

## Requirements

### Requirement: Biblioteca de recetas incluida
FOOD OS SHALL incluir al menos 120 recetas originales de estilo fast-casual saludable (bowls, ensaladas, platos calientes, wraps/sándwiches, platos de cuchara, desayunos y snacks), cada una con nombre, tipo, formato de plato, raciones, tiempo en minutos, ingredientes con cantidad en g de porción comestible por ración y estado, rol culinario de cada ingrediente y al menos un paso de preparación.

#### Scenario: Catálogo válido
- **GIVEN** los ficheros de recetas incluidos en la app
- **WHEN** se cargan
- **THEN** hay ≥120 recetas con IDs únicos, todas con ≥2 ingredientes de cantidad > 0 g y ≥1 paso

### Requirement: Procedencia citada de los ingredientes
Cada ingrediente de receta SHALL citar un registro de una fuente incluida (fuente y FDC ID) y, si existe, su concepto del catálogo. El vínculo MUST NOT deducirse por similitud de nombre.

#### Scenario: FDC ID existente
- **GIVEN** cada ingrediente de la biblioteca
- **WHEN** se busca su FDC ID en el ZIP USDA de su fuente incluido en `data/usda/`
- **THEN** el registro existe

### Requirement: Valores nutricionales del motor
La energía y los nutrientes de una receta SHALL calcularse con el motor nutricional existente a partir de los registros importados. Si algún registro citado no está importado, la receta SHALL indicar qué base falta y MUST NOT mostrar totales.

#### Scenario: Base importada
- **GIVEN** SR Legacy y Foundation importadas
- **WHEN** el usuario abre una receta
- **THEN** ve energía (kcal) y macros por ración calculados por el motor, la distribución de macros y la composición del plato por rol con su medida (peso comestible)

#### Scenario: Base no importada
- **GIVEN** ninguna base USDA importada
- **WHEN** el usuario abre una receta
- **THEN** ve «Importa USDA SR Legacy para calcular» y ningún valor de energía

### Requirement: Guardar receta como comida
El usuario SHALL poder guardar una receta (con o sin adaptaciones aceptadas) como comida nueva versionada, con los pasos como preparación y la etiqueta `receta`, y planificarla como cualquier otra comida. También SHALL poder abrirla en el constructor para ajustar cantidades antes de guardar.

#### Scenario: Guardar y planificar
- **GIVEN** una receta calculable
- **WHEN** el usuario pulsa «Guardar como comida»
- **THEN** aparece en Mis comidas con versión 1, los mismos ingredientes y cantidades, su preparación y la etiqueta `receta`, y puede añadirse al plan semanal

### Requirement: Imagen ilustrativa
Cada receta SHALL mostrar una imagen: una foto con licencia libre de Wikimedia Commons o Flickr (CC0, dominio público, CC BY o CC BY-SA) con autor, licencia y enlace a la fuente visibles, o, si no hay foto apta, una ilustración del plato generada con sus ingredientes y rotulada «Ilustración». La ilustración MUST NOT presentarse como porcentaje de superficie del plato y MUST NOT usarse ninguna foto sin licencia que permita redistribuirla.

#### Scenario: Receta con foto
- **GIVEN** una receta con foto en `photos.json`
- **WHEN** se abre su detalle
- **THEN** se ve la foto con «Foto orientativa: <autor> · <licencia> · <sitio de origen>» y enlaces a la licencia y a la página de origen

#### Scenario: Receta sin foto
- **GIVEN** una receta sin foto apta
- **WHEN** se muestra su tarjeta
- **THEN** hay una ilustración del plato rotulada «Ilustración» cuyo texto alternativo nombra los ingredientes
