# plan-vs-actual Specification

## Purpose

Comparación entre lo planificado y lo registrado: energía, macros, comidas y cambios de ingredientes.

## Requirements

### Requirement: Comparación plan vs real
Para un día o periodo SHALL compararse energía y macros planificados vs consumidos, y comidas planificadas vs consumidas, omitidas, pendientes y no planificadas.

#### Scenario: Comida no planificada
- **GIVEN** un día con 3 comidas planificadas, 2 registradas, 1 omitida y un tentempié registrado sin plan
- **WHEN** se muestra la comparación
- **THEN** se ven 2 consumidas, 1 omitida, 0 pendientes y 1 no planificada

### Requirement: Ingredientes planificados vs reales
SHALL listarse por registro de plan los ingredientes con cantidad cambiada, sustituidos, añadidos y quitados, con cantidad planificada y real en peso comestible.

#### Scenario: Sustitución
- **GIVEN** pollo planificado 150 g y registrado como pavo 150 g
- **WHEN** se muestra la comparación
- **THEN** aparece «pollo → pavo» con 150 g planificados y 150 g reales
