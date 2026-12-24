# cooking-mode Specification

## Purpose

Define el modo cocina: ingredientes a la vista, un paso cada vez, temporizador y registro de la comida al terminar.

## Requirements

### Requirement: Cocinar paso a paso
El modo cocina SHALL mostrar a pantalla completa los ingredientes con sus cantidades en g para las raciones planificadas y los pasos de uno en uno, con la foto o el vídeo de la receta si existe. SHALL poder usarse con el teclado (flechas y Escape).

#### Scenario: Raciones escaladas
- **GIVEN** una comida planificada con 1,5 raciones y 100 g de arroz por ración
- **WHEN** se abre el modo cocina
- **THEN** el arroz muestra 150 g

### Requirement: Temporizador del paso
Un paso que indique minutos SHALL ofrecer un temporizador con ese tiempo.

#### Scenario: Paso con tiempo
- **GIVEN** el paso «Asa el boniato a 200 °C unos 25 min»
- **WHEN** se muestra
- **THEN** hay un temporizador de 25 min que el usuario puede iniciar

### Requirement: Terminar registrando
Al terminar una comida planificada, el modo cocina SHALL ofrecer registrarla como consumida. MUST NOT registrarla sin que el usuario lo pida.

#### Scenario: Me lo he comido
- **GIVEN** el último paso de una comida planificada
- **WHEN** el usuario pulsa «Me lo he comido»
- **THEN** la comida queda registrada y se vuelve a «Hoy»
