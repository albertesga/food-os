# meal-plan-summary Specification

## Purpose

Resumen semanal del plan: totales diarios, medias, cobertura, comidas planificadas, alimentos repetidos y esfuerzo de preparación estimado, con aviso de que la media no compensa los desequilibrios diarios.

## Requirements

### Requirement: Resumen semanal
El resumen de una semana SHALL mostrar totales por día, medias semanales sobre los días con comidas planificadas, cobertura por nutriente (días en rango, con falta y con exceso), comidas planificadas y completadas, alimentos repetidos (nº de días y de comidas) y esfuerzo de preparación estimado. SHALL mostrar el aviso de que la media semanal no compensa todos los desequilibrios diarios.

#### Scenario: Media semanal
- **GIVEN** 5 días con 2000 kcal planificadas y 2 días sin comidas
- **WHEN** se muestra el resumen
- **THEN** la media es 2000 kcal sobre 5 días y se indica que 2 días no tienen plan

### Requirement: Esfuerzo de preparación estimado
El esfuerzo SHALL calcularse con los minutos de preparación introducidos por el usuario (Fase 5) por comida distinta, contando cada comida distinta una vez por semana, y el nº de comidas distintas. Si faltan minutos de algún ingrediente SHALL indicarse como parcial con cuántos tienen dato.

#### Scenario: Datos parciales
- **GIVEN** una semana con 4 comidas distintas y 2 ingredientes sin minutos de preparación
- **WHEN** se muestra el esfuerzo
- **THEN** se muestran los minutos sumados como «parcial» y las 4 comidas distintas
