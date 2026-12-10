# cooking-preferences Specification

## Purpose

Registra cómo y cuánto quiere cocinar el usuario para adaptar futuras propuestas de platos a su realidad.

## Requirements

### Requirement: Preferencias de cocina
El sistema SHALL guardar: tiempo máximo de preparación (sin cocinar, <10 min, 10–20 min, 20–40 min, >40 min), métodos de cocción preferidos, preferencia de batch cooking (no, a veces, sí), frío/caliente/ambos, equipamiento de cocina disponible, presupuesto (ajustado, medio, flexible), número preferido de ingredientes por comida (2–12) y si acepta repetir comidas.

#### Scenario: Guardar preferencias
- **WHEN** el usuario elige "10–20 min", plancha y horno, batch cooking "sí", airfryer y microondas
- **THEN** se guardan y se muestran en el resumen

#### Scenario: Ingredientes fuera de rango
- **WHEN** el usuario indica 20 ingredientes por comida
- **THEN** el sistema no lo acepta e indica el rango 2–12
