# meal-plan-calendar Specification

## Purpose

Calendario del planificador (día, semana, mes) y operaciones sobre entradas que apuntan a versiones inmutables de comidas guardadas: asignar, mover, reordenar, copiar, duplicar, intercambiar, omitir y completar.

## Requirements

### Requirement: Vistas de calendario
El sistema SHALL ofrecer vista diaria, semanal (lunes a domingo) y mensual del plan. Cada día SHALL mostrar las franjas del horario configurado en la Fase 1 y, por entrada, nombre de la comida, hora, composición por rol culinario (g de peso comestible), kcal, proteína, HC, grasa, fibra y estado (planificada, completada u omitida). La vista mensual SHALL resumir por día kcal planificadas frente a objetivo, nº de comidas planificadas y completadas y etiquetas de entrenamiento.

#### Scenario: Día con dos franjas
- **GIVEN** un horario de 3 franjas y una comida de 550 kcal por ración asignada al desayuno del 2026-12-14
- **WHEN** se abre la vista diaria de ese día
- **THEN** se ven las 3 franjas, el desayuno con 550 kcal y estado «planificada», y las otras dos vacías

#### Scenario: Valores desde la instantánea
- **GIVEN** una entrada que apunta a la versión 1 de una comida y un alimento de esa comida corregido después
- **WHEN** se muestra la entrada
- **THEN** los valores son los de la instantánea de la versión 1

### Requirement: Asignar y mover comidas
El usuario SHALL poder asignar una comida guardada a una fecha y franja arrastrándola o con un control alternativo, y SHALL poder mover entre franjas y días, reordenar dentro de una franja, copiar a otra fecha, duplicar, intercambiar dos entradas, cambiar raciones (0 < raciones ≤ 20), marcar como omitida y quitar. Una entrada SHALL fijar la versión de la comida vigente al asignarla.

#### Scenario: Mover
- **GIVEN** una entrada planificada el lunes en la comida
- **WHEN** se arrastra a la cena del martes
- **THEN** la entrada queda en martes, franja cena, con la hora de esa franja

#### Scenario: Intercambiar
- **GIVEN** entradas A (lunes comida) y B (miércoles cena)
- **WHEN** se intercambian
- **THEN** A queda en miércoles cena y B en lunes comida

### Requirement: Entradas completadas no editables
Una entrada completada MUST NOT poder modificarse, moverse, intercambiarse ni quitarse; la base de datos SHALL rechazarlo. Editar la comida guardada SHALL crear una versión nueva sin cambiar entradas ni registros existentes; las entradas planificadas con versión antigua SHALL indicar que hay versión nueva y solo se actualizan con acción explícita del usuario.

#### Scenario: Editar comida tras completarla
- **GIVEN** una entrada completada con la versión 1 de una comida
- **WHEN** el usuario guarda la versión 2 de esa comida
- **THEN** la entrada y su registro siguen en la versión 1 con los mismos valores

#### Scenario: Actualizar versión de entradas futuras
- **GIVEN** una entrada planificada con la versión 1 y existe la versión 2
- **WHEN** el usuario pulsa «Usar versión 2»
- **THEN** la entrada apunta a la versión 2 y una entrada completada de la misma comida no cambia
