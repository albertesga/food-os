# consumed-meal-log Specification

## Purpose

Histórico inmutable de lo consumido, separado del plan: completar crea un registro que no se modifica ni se borra; deshacer añade una anulación.

## Requirements

### Requirement: Registro consumido separado del plan
Completar una entrada SHALL crear un registro en el histórico de consumido con fecha, franja, hora, comida, versión y raciones, y un registro de ingesta enlazado con la instantánea de lo realmente comido (con los ajustes del usuario, si los hay). El histórico MUST ser inmutable: no se actualiza ni se borra. Deshacer una completada SHALL añadir una anulación al registro y a su registro de ingesta, conservando ambos, y la entrada vuelve a estar planificada.

#### Scenario: Completar
- **GIVEN** una entrada planificada
- **WHEN** se marca como completada
- **THEN** existe un registro de consumido con su versión y raciones, un registro de ingesta enlazado, y la entrada se muestra «completada»

#### Scenario: Deshacer
- **GIVEN** una entrada completada
- **WHEN** se deshace
- **THEN** el registro y su registro de ingesta siguen existiendo con una anulación, dejan de contar como consumido y la entrada vuelve a ser editable

#### Scenario: Borrado rechazado
- **WHEN** se intenta borrar o actualizar un registro de consumido en la base de datos
- **THEN** la operación se aborta
