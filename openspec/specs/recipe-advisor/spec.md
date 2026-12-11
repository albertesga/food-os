# recipe-advisor Specification

## Purpose

Ingredientes preferidos del usuario (hasta 20), recomendación de recetas por cobertura y afinidad, y adaptaciones explícitas del mismo rol que nunca se aplican solas.

## Requirements

### Requirement: Ingredientes preferidos
El usuario SHALL poder elegir hasta 20 ingredientes preferidos del catálogo, guardados en local. Con menos de 10 la app SHALL avisar de que las recomendaciones serán menos precisas. Un ingrediente excluido o bloqueado MUST NOT poder añadirse.

#### Scenario: Límite
- **GIVEN** 20 ingredientes preferidos
- **WHEN** el usuario intenta añadir otro
- **THEN** se rechaza con «Máximo 20 ingredientes preferidos»

### Requirement: Recomendaciones
Con ingredientes preferidos, FOOD OS SHALL recomendar recetas aptas ordenadas por 0,6 × cobertura (fracción del peso sin condimentos aportada por ingredientes preferidos) + 0,4 × afinidad, mostrando qué preferidos usa, cuáles no y los pasos de preparación.

#### Scenario: Recomendación
- **GIVEN** preferidos pollo, quinoa, aguacate, espinacas, garbanzos, boniato, salmón, tomate, limón y huevo
- **WHEN** el usuario abre «Qué preparo»
- **THEN** las primeras recetas usan varios de esos ingredientes y cada una indica cuáles

### Requirement: Adaptaciones explícitas
El asesor SHALL proponer sustituciones de un ingrediente no preferido por un preferido apto del mismo rol culinario, con la misma cantidad. La sustitución MUST NOT aplicarse sin confirmación; al aceptarla, el motor recalcula la receta y se muestra la diferencia.

#### Scenario: Sustituir proteína
- **GIVEN** tofu preferido y una receta con 150 g de pollo
- **WHEN** el usuario acepta «Sustituir pollo por tofu (150 g)»
- **THEN** la receta adaptada lleva 150 g de tofu, sus macros se recalculan y puede guardarse como comida con la nota de la sustitución
