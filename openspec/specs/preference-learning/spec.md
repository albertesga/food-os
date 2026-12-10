# preference-learning Specification

## Purpose

TBD - created by archiving change add-advanced-food-preferences. Update Purpose after archive.

## Requirements

### Requirement: Registro de acciones
Con el aprendizaje activado, el sistema SHALL registrar comidas guardadas, comidas repetidas, alimentos quitados, alimentos sustituidos y comidas marcadas "no me gustó". Con el aprendizaje desactivado MUST NOT registrar ni sugerir.

#### Scenario: Desactivar
- **WHEN** el usuario desactiva el aprendizaje y quita un alimento del plato
- **THEN** no se registra ningún evento

### Requirement: Sugerencias con confirmación
El aprendizaje SHALL generar sugerencias de cambio de preferencia blanda que el usuario acepta o rechaza; MUST NOT aplicar cambios sin confirmación y MUST NOT crear, modificar ni retirar exclusiones estrictas.

#### Scenario: Alimento repetido
- **GIVEN** "Quinoa" en 3 comidas guardadas distintas
- **THEN** aparece la sugerencia "marcar Quinoa como Preferido" y la preferencia no cambia hasta aceptarla

#### Scenario: Alimento con alergia
- **GIVEN** un alimento bloqueado por alergia y quitado 5 veces
- **THEN** no se genera ninguna sugerencia sobre él
