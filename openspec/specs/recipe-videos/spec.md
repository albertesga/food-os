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
El vídeo SHALL presentarse como técnica o plato parecido, con un título en español. MUST NOT presentarse como la elaboración exacta de la receta. El vídeo MUST NOT mostrar carne, pescado, marisco, huevo o lácteos en una receta que no lleva ningún alimento de origen animal.

#### Scenario: Técnica
- **GIVEN** la receta de salmón con espárragos
- **WHEN** se abre su detalle
- **THEN** el vídeo aparece con su título de técnica y no como la receta exacta

#### Scenario: Receta sin alimentos animales
- **GIVEN** una receta cuyos ingredientes son todos vegetales
- **WHEN** se le asocia un vídeo
- **THEN** el vídeo no muestra carne, pescado, marisco, huevo ni lácteos

### Requirement: Integridad de los vídeos
Cada vídeo del catálogo SHALL tener su fichero y su portada incluidos en la app, durar menos de 60 s y figurar en los créditos con autor, licencia y página de origen. Una receta MUST NOT estar asociada a más de un vídeo.

#### Scenario: Fichero ausente
- **GIVEN** un vídeo del catálogo cuyo fichero o portada no está en la app
- **WHEN** se ejecutan las pruebas del catálogo
- **THEN** la prueba falla e indica qué fichero falta

#### Scenario: Receta repetida
- **GIVEN** dos vídeos del catálogo asociados a la misma receta
- **WHEN** se ejecutan las pruebas del catálogo
- **THEN** la prueba falla e indica la receta
