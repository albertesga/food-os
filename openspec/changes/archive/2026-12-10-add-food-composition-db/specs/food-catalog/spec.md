# food-catalog

## MODIFIED Requirements

### Requirement: Datos de cada alimento
Cada alimento del catálogo SHALL tener identificador estable, nombre en español, categoría, rol culinario primario, alérgenos de la lista del anexo II del Reglamento (UE) 1169/2011 que contiene y su origen (vegetal, lácteo, huevo, pescado/marisco, carne).

#### Scenario: Alérgenos de un alimento
- **WHEN** se consulta "Pan de trigo"
- **THEN** figura el alérgeno "cereales con gluten"

## ADDED Requirements

### Requirement: Conceptos de catálogo
Los alimentos del catálogo SHALL ser conceptos genéricos (tipo `concept`, estado "sin especificar", fuente "catálogo FOOD OS") sin valores nutricionales propios; sus valores proceden de registros de composición vinculados explícitamente.

#### Scenario: Catálogo conservado
- **WHEN** se aplica la migración de la base de composición sobre una base de la Fase 1
- **THEN** los 137 alimentos, sus alérgenos, preferencias y exclusiones se conservan sin cambios
