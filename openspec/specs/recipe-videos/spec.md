# recipe-videos Specification

## Purpose

Define los vídeos de cocina incluidos en la app: locales, con licencia libre, con atribución y presentados como técnica orientativa.

## Requirements

### Requirement: Vídeos locales con licencia libre
FOOD OS SHALL incluir vídeos de cocina de Wikimedia Commons con licencia que permita redistribuirlos y adaptarlos, reproducibles sin conexión, con autor, licencia, página de origen y la indicación de que se han recortado. MUST NOT cargar vídeos de internet.

#### Scenario: Reproducir sin red
- **GIVEN** una receta con vídeo y el equipo sin conexión
- **WHEN** el usuario pulsa reproducir
- **THEN** el vídeo se reproduce dentro de la app y su crédito es visible

### Requirement: Relación con la receta
El vídeo SHALL presentarse como técnica o plato parecido, con un título en español. MUST NOT presentarse como la elaboración exacta de la receta.

#### Scenario: Técnica
- **GIVEN** la receta de salmón con espárragos
- **WHEN** se abre su detalle
- **THEN** el vídeo aparece con su título de técnica y no como la receta exacta
