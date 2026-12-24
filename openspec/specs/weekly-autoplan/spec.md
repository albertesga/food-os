# weekly-autoplan Specification

## Purpose

Define cómo se rellena la semana con recetas aptas y raciones ajustadas al objetivo, cómo se cambian y qué hay que confirmar antes cuando hay restricciones.

## Requirements

### Requirement: Semana de recetas con un botón
FOOD OS SHALL rellenar las franjas vacías de la semana, desde hoy si es la semana en curso, con recetas aptas acordes al tipo de franja y con raciones entre 0,5 y 2 que acerquen la energía (kcal) al objetivo de la franja. MUST NOT proponer una receta con un ingrediente bloqueado ni pendiente de revisión, ni cambiar entradas existentes.

#### Scenario: Usuario nuevo
- **GIVEN** objetivos diarios, 4 comidas al día y ninguna comida guardada
- **WHEN** pulsa «Crear mi semana»
- **THEN** cada franja vacía desde hoy tiene una receta con sus raciones y los valores calculados por el motor

#### Scenario: Entradas existentes
- **GIVEN** una cena añadida a mano el jueves
- **WHEN** se crea la semana
- **THEN** esa cena no cambia

### Requirement: Otra propuesta
El usuario SHALL poder pedir otra propuesta. El sistema MUST sustituir solo las comidas propuestas automáticamente que sigan planificadas desde hoy, y MUST conservar las añadidas a mano, las completadas y las omitidas.

#### Scenario: Conservar lo registrado
- **GIVEN** el desayuno de hoy registrado
- **WHEN** el usuario pide otra propuesta
- **THEN** el desayuno de hoy sigue igual y las franjas propuestas cambian

### Requirement: Cambiar una comida
El usuario SHALL poder poner una receta en una franja concreta o sustituir la comida que hay en ella, con las raciones ajustadas al objetivo de la franja y visibles.

#### Scenario: Sustituir la cena
- **GIVEN** una cena planificada
- **WHEN** el usuario elige otra receta para esa cena
- **THEN** la franja tiene solo la nueva receta

### Requirement: Revisión de ingredientes con restricciones
Con alergias, patrón de alimentación u otra restricción que exija datos verificados, el sistema SHALL listar los ingredientes de recetas sin revisar con el origen y los alérgenos propuestos por el catálogo, para que el usuario los confirme en bloque. La propuesta SHALL basarse en datos del propio ingrediente; MUST NOT usar los de su grupo de alimentos si se conocen los suyos. Un ingrediente sin propuesta del catálogo, o cuya composición depende de la marca, MUST NOT aparecer preseleccionado.

#### Scenario: Persona vegetariana
- **GIVEN** patrón vegetariano y ningún ingrediente revisado
- **WHEN** quiere crear su semana
- **THEN** ve la lista de ingredientes pendientes y, tras confirmarla, la semana solo contiene recetas aptas

#### Scenario: Celiaquía
- **GIVEN** alergia a cereales con gluten y la lista de revisión abierta
- **WHEN** el usuario mira el arroz
- **THEN** se propone sin gluten aunque su grupo incluya cereales que lo llevan, y no se usa hasta que lo confirma

### Requirement: Sin recetas que encajen
Si no se puede crear ninguna comida, el sistema SHALL decirlo y ofrecer confirmar más ingredientes si quedan. MUST NOT presentar una semana vacía como creada.

#### Scenario: Restricciones muy estrictas
- **GIVEN** ninguna receta apta con los datos confirmados
- **WHEN** el usuario pulsa «Crear mi semana»
- **THEN** ve el aviso de que no hay recetas que encajen y la opción de confirmar más ingredientes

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
