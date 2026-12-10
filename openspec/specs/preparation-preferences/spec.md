# preparation-preferences Specification

## Purpose

TBD - created by archiving change add-advanced-food-preferences. Update Purpose after archive.

## Requirements

### Requirement: Estilos de preparación
El sistema SHALL permitir valorar los estilos crudo, cocinado, plancha, horneado, al vapor, hervido, asado, frío y templado con los niveles de preferencia blanda. Los estilos que coinciden con el estado de preparación de un registro MUST aplicarse a ese registro.

#### Scenario: No me gusta lo crudo
- **GIVEN** crudo = No me gusta
- **THEN** los registros en estado crudo sin preferencia más específica son No me gusta

### Requirement: Complejidad y texturas
El sistema SHALL guardar la complejidad máxima de preparación (simple, moderada, elaborada) y las texturas preferidas.

#### Scenario: Guardar
- **WHEN** el usuario elige complejidad simple y texturas crujiente y cremosa
- **THEN** se conservan tras reiniciar
