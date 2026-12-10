## MODIFIED Requirements

### Requirement: Importación de primer arranque
Si la base local no tiene ningún trabajo de importación al abrir la app, la app SHALL importar en segundo plano los datasets incluidos USDA Foundation y SR Legacy (CC0, sin condiciones de licencia que aceptar), uno tras otro y omitiendo duplicados, registrando cada uno como un trabajo normal. Una importación automática fallida MUST NOT reintentarse sola.

#### Scenario: Primer arranque
- **GIVEN** una base local sin ningún trabajo de importación
- **WHEN** se abre la app
- **THEN** se crean y completan dos trabajos de importación, Foundation y SR Legacy, y la búsqueda devuelve sus alimentos

#### Scenario: Arranques posteriores
- **GIVEN** una base con los datasets incluidos completados, o con un trabajo fallido por un error que no es el cierre de la app
- **WHEN** se abre la app
- **THEN** no se inicia ninguna importación automática

## ADDED Requirements

### Requirement: Reanudar el primer arranque interrumpido
Si un trabajo automático de primer arranque quedó interrumpido porque la app se cerró, la app SHALL reanudar en el siguiente arranque los datasets incluidos sin completar, con un trabajo nuevo y omitiendo duplicados. Un fallo por otra causa MUST NOT reintentarse solo.

#### Scenario: Cierre durante la importación
- **GIVEN** Foundation completado y SR Legacy marcado como fallido porque la app se cerró durante la importación
- **WHEN** se abre la app
- **THEN** se crea un trabajo nuevo de SR Legacy que se completa omitiendo los registros ya importados, y Foundation no se repite
