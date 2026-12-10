# meal-schedule Specification

## Purpose

Configura cuántas comidas hace el usuario al día, cuándo y con qué objetivos, repartiendo los objetivos diarios entre ellas.

## Requirements

### Requirement: Número de comidas
El sistema SHALL permitir entre 2 y 6 comidas al día y MUST rechazar menos de 2 o más de 6.

#### Scenario: Añadir la séptima
- **WHEN** el usuario tiene 6 comidas e intenta añadir otra
- **THEN** la acción está deshabilitada y se indica el máximo de 6

### Requirement: Configuración por comida
Cada comida SHALL tener nombre, hora preferida (HH:MM), tipo (desayuno, comida principal, cena, snack, pre-entreno, post-entreno, otra) y objetivos opcionales de energía, proteína, HC, grasa, fibra, verdura y fruta.

#### Scenario: Comida principal a las 13:00
- **WHEN** el usuario crea "Comida principal" a las 13:00 de tipo comida principal
- **THEN** se guarda y aparece en el resumen con esa hora

### Requirement: Orden por arrastre
El sistema SHALL permitir reordenar las comidas arrastrándolas y también con teclado, y MUST persistir el orden.

#### Scenario: Reordenar
- **WHEN** el usuario arrastra "Snack" antes de "Comida principal"
- **THEN** el nuevo orden se mantiene tras reiniciar la app

### Requirement: Reparto desde el día con parte sin asignar
El sistema SHALL repartir los objetivos diarios por porcentaje asignado a cada comida, permitir valores manuales por comida y MUST mostrar la cantidad sin asignar. La suma asignada MUST NOT superar el objetivo diario.

#### Scenario: Reparto parcial
- **WHEN** el día tiene 2000 kcal y las comidas reciben 40 % y 30 %
- **THEN** reciben 800 y 600 kcal y se muestran 600 kcal sin asignar

#### Scenario: Exceso
- **WHEN** los porcentajes asignados suman 110 %
- **THEN** el sistema no guarda y muestra que se excede en 10 %

### Requirement: Horario por defecto y reparto a partes iguales
El horario por defecto de 3 comidas SHALL ser Desayuno (08:00), Comida principal (13:00) y Cena (19:00), sin reparto asignado. El sistema SHALL ofrecer «Repartir por igual», que asigna a cada comida el mismo porcentaje del día con un decimal (la última recibe el resto hasta 100 %), editable después.

#### Scenario: Horario inicial
- **WHEN** el usuario llega al paso de comidas sin horario guardado
- **THEN** ve Desayuno 08:00, Comida principal 13:00 y Cena 19:00

#### Scenario: Repartir por igual
- **GIVEN** 3 comidas sin reparto
- **WHEN** el usuario pulsa «Repartir por igual»
- **THEN** reciben 33,3 %, 33,3 % y 33,4 % y no queda nada sin asignar
