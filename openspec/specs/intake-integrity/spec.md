# intake-integrity Specification

## Purpose

TBD - created by archiving change add-nutrition-dashboard. Update Purpose after archive.

## Requirements

### Requirement: Instantánea histórica
Cada registro SHALL guardar por alimento: id, nombre, fuente y registro de origen, estado de preparación, cantidad, unidad, porción comestible y marca de integral en ese momento; y del total: valor y estado por nutriente, fecha, hora, tipo de valor y resultado completo del motor. Registros, ingredientes, totales, anulaciones y notas MUST ser inmutables (la BD aborta UPDATE y DELETE).

#### Scenario: Cambio posterior en la base de alimentos
- **GIVEN** un registro de 150 g de un alimento con 195 kcal
- **WHEN** después se importa una versión nueva de ese alimento con otros valores
- **THEN** el registro y los informes históricos siguen mostrando 195 kcal

#### Scenario: Borrado rechazado
- **WHEN** se intenta actualizar o borrar un registro de ingesta en la BD
- **THEN** la operación se aborta
