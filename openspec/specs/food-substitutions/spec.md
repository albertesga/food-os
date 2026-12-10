# food-substitutions Specification

## Purpose

Propone alternativas permitidas para un ingrediente, ordenadas por perfil nutricional y preferencias, con las consecuencias calculadas por el motor.

## Requirements

### Requirement: Alternativas para un ingrediente
Cuando un ingrediente esté excluido, no disponible o el usuario pida sustituirlo, el sistema SHALL proponer alternativas permitidas por la regla de alimentos permitidos, ordenadas por similitud nutricional, preferencias, grupo o rol, precio y tiempo de preparación si el usuario los ha introducido, y disponibilidad. Cada alternativa MUST mostrar el desglose de su puntuación.

#### Scenario: Sustituir pollo
- **GIVEN** un plato con pechuga de pollo 150 g y atún en despensa
- **WHEN** el usuario pide sustituir el pollo
- **THEN** ve alternativas permitidas con su puntuación por componente y el atún indica "en casa"

#### Scenario: Sin precio
- **WHEN** ninguna alternativa tiene precio
- **THEN** el componente de precio aparece como "sin dato" y no cuenta en la puntuación

### Requirement: Consecuencias nutricionales
Cada alternativa SHALL mostrar las diferencias de energía (kcal), proteína, HC, grasa y fibra (g) y del % de energía de macros del plato, calculadas por el motor, a los mismos gramos y a los gramos que igualan la energía del original. Aplicar una alternativa MUST requerir que el usuario elija la cantidad.

#### Scenario: Mismos gramos
- **WHEN** el usuario aplica la alternativa con "mismos gramos"
- **THEN** el plato contiene la alternativa con 150 g y los totales coinciden con los mostrados

### Requirement: Sin equivalencias por nombre
La similitud MUST calcularse solo con valores nutricionales de la base de composición, grupo y rol; MUST NOT usar la semejanza de nombres.

#### Scenario: Nombres parecidos
- **GIVEN** "Coconut milk" y "Milk, whole"
- **THEN** su similitud depende solo de sus perfiles nutricionales
