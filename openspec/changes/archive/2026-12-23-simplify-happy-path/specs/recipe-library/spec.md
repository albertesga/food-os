## MODIFIED Requirements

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
