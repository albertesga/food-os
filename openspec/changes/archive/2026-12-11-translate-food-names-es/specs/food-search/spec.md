## MODIFIED Requirements

### Requirement: Búsqueda por texto
El sistema SHALL buscar por nombre, nombre original de la fuente, alias, marca y nombre del concepto del catálogo vinculado, sin distinguir mayúsculas ni tildes, con coincidencia por prefijo de palabra, y ordenar los resultados por relevancia y prioridad de fuente.

#### Scenario: Alias sin tilde
- **WHEN** el usuario busca "platano" y "banana" es alias de "Plátano"
- **THEN** aparece "Plátano" en ambos casos

#### Scenario: Nombre del catálogo en español
- **GIVEN** FDC 2646170 vinculado al concepto «Pechuga de pollo»
- **WHEN** el usuario busca "pechuga pollo"
- **THEN** aparece el registro FDC 2646170, mostrado con su nombre en español

#### Scenario: Nombre original en inglés
- **GIVEN** FDC 2646170 con nombre original «Chicken, breast, boneless, skinless, raw»
- **WHEN** el usuario busca "chicken breast"
- **THEN** aparece el registro FDC 2646170
