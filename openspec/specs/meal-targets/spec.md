# meal-targets Specification

## Purpose

Objetivos por ración de una comida (obligatorios o preferencias), desviaciones en g, kcal y % y feedback neutro.

## Requirements

### Requirement: Objetivos de la comida
El usuario SHALL poder fijar objetivos por ración para energía (kcal), proteína, HC, grasa, fibra (g), verdura (g) y fruta (g), marcando cada uno como obligatorio o preferencia, y precargarlos desde una comida de su plan.

#### Scenario: Precargar desde el plan
- **GIVEN** el plan de comidas tiene «Comida» con 700 kcal y 40 g de proteína
- **WHEN** el usuario elige precargar «Comida»
- **THEN** los objetivos muestran 700 kcal y 40 g de proteína como preferencia

### Requirement: Desviaciones en g, kcal y %
Para cada objetivo el backend SHALL calcular el valor real por ración, la desviación en g (o kcal para energía), en kcal (factores 4/4/9 de `eu1169_annex14` para proteína, HC y grasa; sin kcal para fibra, verdura y fruta) y en % del objetivo. Un valor ausente MUST dar estado `no_data`, nunca 0.

#### Scenario: Proteína por debajo
- **GIVEN** objetivo de proteína 60 g y un plato con 50 g de proteína por ración
- **WHEN** se evalúa
- **THEN** la desviación es −10 g, −40 kcal y −16,67 % y el estado es `below`

#### Scenario: Raciones
- **GIVEN** un plato con 100 g de proteína total y 2 raciones, objetivo 50 g
- **THEN** el estado es `within` con desviación 0 g

### Requirement: Feedback neutro
El feedback SHALL indicar por objetivo «por debajo / dentro del margen / por encima / sin dato» con cifras, y cuántos objetivos obligatorios están dentro del margen. MUST NOT usar juicios de saludable/no saludable ni codificación rojo/verde. El margen MUST ser editable por el usuario (por defecto ±5 %) y presentarse como criterio de FOOD OS, no como recomendación.

#### Scenario: Margen
- **GIVEN** margen ±5 % y objetivo de 700 kcal
- **WHEN** el plato tiene 730 kcal por ración
- **THEN** el estado de energía es `within`
