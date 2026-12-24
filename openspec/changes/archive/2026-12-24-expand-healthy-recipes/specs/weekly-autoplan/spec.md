## ADDED Requirements

### Requirement: Preferidas y descartadas en la semana
Al proponer recetas, el sistema SHALL dar prioridad a las preferidas del usuario entre las que encajan en la franja y MUST NOT proponer ni ofrecer las descartadas. Las comidas ya planificadas MUST NOT cambiar al marcar una receta.

#### Scenario: Descartar una receta
- **GIVEN** una receta marcada «No me gusta»
- **WHEN** el usuario crea la semana o cambia una comida
- **THEN** esa receta no se propone ni sale entre las opciones

#### Scenario: Preferida
- **GIVEN** dos recetas equivalentes para la franja y solo una preferida
- **WHEN** se crea la semana
- **THEN** se elige antes la preferida
