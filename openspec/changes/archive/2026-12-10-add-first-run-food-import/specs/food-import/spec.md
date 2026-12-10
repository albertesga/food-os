## ADDED Requirements

### Requirement: Importación de primer arranque
Si la base local no tiene ningún trabajo de importación al abrir la app, la app SHALL importar en segundo plano los datasets incluidos USDA Foundation y SR Legacy (CC0, sin condiciones de licencia que aceptar), uno tras otro y omitiendo duplicados, registrando cada uno como un trabajo normal. Una importación automática fallida MUST NOT reintentarse sola.

#### Scenario: Primer arranque
- **GIVEN** una base local sin ningún trabajo de importación
- **WHEN** se abre la app
- **THEN** se crean y completan dos trabajos de importación, Foundation y SR Legacy, y la búsqueda devuelve sus alimentos

#### Scenario: Arranques posteriores
- **GIVEN** una base con algún trabajo de importación (completado o fallido)
- **WHEN** se abre la app
- **THEN** no se inicia ninguna importación automática
