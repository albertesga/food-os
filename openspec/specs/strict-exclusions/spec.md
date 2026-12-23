# strict-exclusions Specification

## Purpose

Define las exclusiones estrictas (alergias, intolerancias estrictas, médicas, religiosas/éticas, personales y temporales) y garantiza que nunca se violan.

## Requirements

### Requirement: Tipos de exclusión estricta
El sistema SHALL distinguir alergia, intolerancia, restricción médica indicada por el usuario, restricción religiosa o ética, exclusión personal y exclusión temporal (con fecha de fin obligatoria). Cada exclusión SHALL poder aplicarse a un alimento, categoría, grupo de la fuente, marca, estilo de preparación, alérgeno u origen.

#### Scenario: Exclusión temporal
- **GIVEN** una exclusión temporal de "Café" hasta 2026-12-20
- **WHEN** se evalúa "Café" el 2026-12-15 y el 2026-12-21
- **THEN** está bloqueado el 15 y permitido el 21, y la exclusión sigue registrada

#### Scenario: Restricción religiosa por grupo
- **WHEN** el usuario añade una restricción religiosa sobre el grupo de la fuente "Pork Products"
- **THEN** los registros de ese grupo quedan bloqueados con el motivo "Restricción religiosa/ética"

### Requirement: Las exclusiones estrictas no son preferencias
Las exclusiones estrictas MUST evaluarse antes que cualquier preferencia y MUST bloquear el alimento aunque tenga Favorito o Preferido en otro ámbito. El aprendizaje MUST NOT crearlas, modificarlas ni retirarlas.

#### Scenario: Favorito con alergia
- **GIVEN** categoría Frutos secos = Favorito y alergia a frutos de cáscara
- **WHEN** se evalúa "Nueces"
- **THEN** está bloqueado con el aviso de alergia y no aparece como candidato

### Requirement: Intolerancia estricta opcional
Cada intolerancia SHALL poder marcarse como estricta. Una intolerancia no estricta MUST seguir mostrándose como aviso sin bloquear, como en la Fase 1.

#### Scenario: Lactosa estricta
- **GIVEN** intolerancia moderada a leche marcada como estricta
- **THEN** "Yogur natural" queda bloqueado con motivo "intolerancia"

### Requirement: Alérgenos y origen de registros importados
Los alérgenos y el origen efectivos de un registro SHALL ser la unión de los propios, los de su concepto, los del ingrediente del recetario que lo cita y los revisados por el usuario. Una sugerencia por grupo de la fuente MUST poder añadir bloqueos y MUST NOT quitarlos. Con alergias (también a un alimento concreto), intolerancias estrictas o un patrón dietético, un registro sin revisar MUST quedar bloqueado con el motivo "sin datos de alérgenos verificados".

#### Scenario: Registro USDA sin revisar
- **GIVEN** alergia a leche y el registro USDA "Cheese, cheddar" sin revisar
- **THEN** está bloqueado por falta de datos verificados y por sospecha de leche según su grupo

#### Scenario: Revisión del usuario
- **WHEN** el usuario revisa "Rice, white, cooked" y confirma que no contiene alérgenos y es de origen vegetal
- **THEN** el registro queda permitido para un usuario vegano alérgico a la leche

### Requirement: Aplicación en el backend
El backend SHALL rechazar guardar una comida que contenga un ingrediente con exclusión estricta activa y MUST marcar esos ingredientes al evaluar el plato. Las comidas guardadas antes MUST NOT modificarse.

#### Scenario: Guardar con alérgeno
- **GIVEN** alergia a huevo y un plato con "Egg, whole, cooked"
- **WHEN** se intenta guardar
- **THEN** el guardado falla indicando el ingrediente y el motivo

### Requirement: Datos de salud locales
Las alergias, intolerancias y restricciones médicas MUST guardarse solo en la base local y MUST NOT escribirse en logs.

#### Scenario: Sin logs
- **WHEN** el usuario guarda una restricción médica
- **THEN** su contenido no aparece en ningún log de la app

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
