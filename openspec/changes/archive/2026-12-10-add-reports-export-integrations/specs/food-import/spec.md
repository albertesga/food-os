## ADDED Requirements

### Requirement: Vista previa de importación de alimentos
Las importaciones de alimentos (plantilla canónica, FoodData Central, Open Food Facts y datasets incluidos elegidos por el usuario) SHALL pasar por la vista previa sin escribir antes de crear el trabajo de importación. La importación automática de primer arranque queda exenta. En ficheros de más de 50 MB la muestra SHALL tomarse de los primeros registros y, si el análisis supera 2 minutos, la vista previa SHALL indicarse como parcial.

#### Scenario: Errores de validación visibles antes
- **GIVEN** un CSV con una fila con unidad desconocida
- **WHEN** el usuario pide la vista previa
- **THEN** ve la fila, el campo y el motivo, y no se ha creado ningún trabajo de importación
