# preference-manager Specification

## Purpose

Pantalla donde el usuario ve y cambia a mano todas sus preferencias, exclusiones, despensa y ajustes de preparación.

## Requirements

### Requirement: Gestor de preferencias
La app SHALL ofrecer una pantalla de preferencias con búsqueda, categorías, filtros (nivel, exclusión, disponibilidad, revisión pendiente), favoritos, exclusiones, despensa, preparación y sugerencias de aprendizaje. Todo lo que el sistema aplica MUST poder cambiarse a mano desde ahí.

#### Scenario: Filtrar excluidos
- **WHEN** el usuario filtra por "excluidos"
- **THEN** ve cada alimento bloqueado con su tipo y motivo

### Requirement: Edición masiva
El usuario SHALL poder seleccionar varios alimentos y aplicarles en una operación un nivel, una exclusión, una disponibilidad o la revisión de alérgenos. La operación MUST ser atómica y MUST NOT asignar Favorito, Preferido o Neutral a un alimento bloqueado por alergia.

#### Scenario: Masiva con alergia
- **GIVEN** "Nueces" bloqueadas por alergia y "Almendras" sin restricción
- **WHEN** el usuario marca ambas como Favorito
- **THEN** la operación se rechaza indicando "Nueces" y no cambia ninguna
