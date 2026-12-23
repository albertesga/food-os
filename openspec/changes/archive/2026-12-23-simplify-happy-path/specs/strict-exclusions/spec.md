## MODIFIED Requirements

### Requirement: Alérgenos y origen de registros importados
Los alérgenos y el origen efectivos de un registro SHALL ser la unión de los propios, los de su concepto, los del ingrediente del recetario que lo cita y los revisados por el usuario. Una sugerencia por grupo de la fuente MUST poder añadir bloqueos y MUST NOT quitarlos. Con alergias (también a un alimento concreto), intolerancias estrictas o un patrón dietético, un registro sin revisar MUST quedar bloqueado con el motivo "sin datos de alérgenos verificados".

#### Scenario: Registro USDA sin revisar
- **GIVEN** alergia a leche y el registro USDA "Cheese, cheddar" sin revisar
- **THEN** está bloqueado por falta de datos verificados y por sospecha de leche según su grupo

#### Scenario: Revisión del usuario
- **WHEN** el usuario revisa "Rice, white, cooked" y confirma que no contiene alérgenos y es de origen vegetal
- **THEN** el registro queda permitido para un usuario vegano alérgico a la leche

## ADDED Requirements

### Requirement: Alergia a un alimento concreto
Una alergia, intolerancia o exclusión médica o religiosa sobre un alimento concreto SHALL alcanzar también a los ingredientes del recetario que lo llevan o proceden de él (tomate → tomate triturado, salsa; pimiento → pimentón). Una exclusión personal o temporal SHALL referirse solo a ese alimento. Esta relación MUST poder añadir bloqueos y MUST NOT quitarlos.

#### Scenario: Alergia al tomate
- **GIVEN** alergia al alimento "Tomate" y ninguna otra restricción
- **WHEN** el usuario confirma los ingredientes que se le muestran y crea su semana
- **THEN** ninguna comida lleva tomate, tomate triturado ni salsa de tomate

#### Scenario: No me gusta el pimiento
- **GIVEN** una exclusión personal de "Pimiento"
- **WHEN** se evalúa una receta con pimentón y sin pimiento
- **THEN** la receta no queda bloqueada
