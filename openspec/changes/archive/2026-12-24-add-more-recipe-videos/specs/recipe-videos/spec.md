## MODIFIED Requirements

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

## ADDED Requirements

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
