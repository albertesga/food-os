# training-day-rules Specification

## Purpose

Etiquetas de entrenamiento por día y reglas del usuario que ajustan el objetivo de comparación del día; sin regla, los objetivos no cambian.

## Requirements

### Requirement: Etiquetas de entrenamiento por día
El usuario SHALL poder marcar cada día con una o varias etiquetas: fuerza, pádel, carrera, descanso u otro deporte (con texto opcional, máx. 40 caracteres).

#### Scenario: Marcar
- **WHEN** el usuario marca el jueves como fuerza y pádel
- **THEN** el jueves muestra ambas etiquetas

### Requirement: Ajustes solo por reglas del usuario
El sistema MUST NOT cambiar energía ni macros por tener una etiqueta. Solo si el usuario configura una regla para una etiqueta (Δ kcal y/o Δ g de HC, entre −1000 y +1000) SHALL aplicarse al objetivo con el que se compara el día, mostrando el ajuste y su origen. Con varias etiquetas, SHALL usarse la regla de mayor Δ de energía, sin sumarlas. Los objetivos guardados de la Fase 1 MUST NOT modificarse.

#### Scenario: Sin regla
- **GIVEN** un día marcado «carrera» sin regla configurada
- **WHEN** se compara con objetivos
- **THEN** el objetivo es el diario sin cambios

#### Scenario: Con regla
- **GIVEN** la regla «fuerza: +40 g de HC» y objetivo diario de 250 g de HC
- **WHEN** se compara un día de fuerza
- **THEN** el objetivo de HC de ese día es 290 g con la etiqueta «regla tuya: fuerza»
