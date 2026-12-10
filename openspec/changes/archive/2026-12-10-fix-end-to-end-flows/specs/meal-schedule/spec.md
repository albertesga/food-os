## MODIFIED Requirements

### Requirement: Reparto desde el día con parte sin asignar
El sistema SHALL repartir los objetivos diarios por porcentaje asignado a cada comida, permitir valores manuales por comida y MUST mostrar la cantidad sin asignar. La suma asignada MUST NOT superar el objetivo diario.

#### Scenario: Reparto parcial
- **WHEN** el día tiene 2000 kcal y las comidas reciben 40 % y 30 %
- **THEN** reciben 800 y 600 kcal y se muestran 600 kcal sin asignar

#### Scenario: Exceso
- **WHEN** los porcentajes asignados suman 110 %
- **THEN** el sistema no guarda y muestra que se excede en 10 %

## ADDED Requirements

### Requirement: Horario por defecto y reparto a partes iguales
El horario por defecto de 3 comidas SHALL ser Desayuno (08:00), Comida principal (13:00) y Cena (19:00), sin reparto asignado. El sistema SHALL ofrecer «Repartir por igual», que asigna a cada comida el mismo porcentaje del día con un decimal (la última recibe el resto hasta 100 %), editable después.

#### Scenario: Horario inicial
- **WHEN** el usuario llega al paso de comidas sin horario guardado
- **THEN** ve Desayuno 08:00, Comida principal 13:00 y Cena 19:00

#### Scenario: Repartir por igual
- **GIVEN** 3 comidas sin reparto
- **WHEN** el usuario pulsa «Repartir por igual»
- **THEN** reciben 33,3 %, 33,3 % y 33,4 % y no queda nada sin asignar
