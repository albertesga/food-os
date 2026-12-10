## MODIFIED Requirements

### Requirement: Formas de registrar
El usuario SHALL poder registrar lo comido desde una entrada del plan, una comida guardada (con raciones), una comida construida en el momento o un alimento suelto con cantidad. Cada registro SHALL calcularse con el motor de la Fase 3 sobre la base de alimentos en ese momento. Con «guardar también como comida», la comida guardada y el registro MUST crearse en una sola operación atómica: si uno falla, no se guarda ninguno.

#### Scenario: Alimento suelto
- **GIVEN** un alimento con 130 kcal/100 g
- **WHEN** se registran 150 g como consumido el 2026-12-10
- **THEN** existe un registro de ese día con 195 kcal y origen «alimento»

#### Scenario: Comida construida y guardada
- **WHEN** se registra una comida construida con «guardar también como comida»
- **THEN** se crea el registro y una comida guardada con la misma composición

#### Scenario: Fallo al registrar con guardar como comida
- **GIVEN** una comida construida con «guardar también como comida» cuyo registro no puede escribirse
- **WHEN** se intenta registrar
- **THEN** no se crea ni el registro ni la comida guardada
