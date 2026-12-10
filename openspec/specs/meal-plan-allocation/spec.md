# meal-plan-allocation Specification

## Purpose

Comparación por día de lo planificado (energía, macros, fibra, verdura y fruta) con el objetivo diario vigente y de la suma de objetivos por franja con el diario, resaltando falta o exceso sin forzar objetivos iguales.

## Requirements

### Requirement: Reparto diario planificado frente a objetivos
Para cada día el sistema SHALL mostrar energía (kcal), proteína, HC, grasa, fibra, verdura y fruta (g; fruta también en raciones si el usuario definió g por ración) planificados, desde las instantáneas × raciones, frente al objetivo diario vigente ese día más los ajustes de reglas configuradas. Cada fila SHALL marcarse «falta», «en rango» o «exceso» según una tolerancia configurable (10 % por defecto, criterio de FOOD OS). Un valor parcial MUST NOT tratarse como 0.

#### Scenario: Falta de proteína
- **GIVEN** objetivo diario de 140 g de proteína, tolerancia 10 % y 110 g planificados
- **WHEN** se muestra el día
- **THEN** la fila de proteína indica «falta» de 30 g (78,6 %)

#### Scenario: Fruta en raciones
- **GIVEN** el usuario definió 120 g por ración de fruta y el día tiene 240 g de fruta planificada
- **WHEN** se muestra el día
- **THEN** la fruta aparece como 240 g y 2 raciones

### Requirement: Suma de objetivos por comida frente al diario
El sistema SHALL comparar la suma de objetivos por franja (Fase 1) con el objetivo diario y resaltar lo no asignado y lo sobreasignado por nutriente, sin exigir que las franjas tengan objetivos iguales ni modificarlos.

#### Scenario: Sobreasignación
- **GIVEN** objetivo diario de 2000 kcal y franjas con objetivos que suman 2200 kcal
- **WHEN** se muestra el reparto
- **THEN** la energía aparece sobreasignada en 200 kcal y los objetivos por franja no cambian
