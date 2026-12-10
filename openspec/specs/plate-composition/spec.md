# plate-composition Specification

## Purpose

Composición del plato por rol culinario, con medida y denominador definidos, independiente de la distribución de macros.

## Requirements

### Requirement: Rol o reparto por ingrediente
Cada ingrediente SHALL tener un rol culinario primario (`carbohydrate`, `protein`, `vegetable`, `fruit`, `added_fat`, `legume_mixed`, `condiment`, `other`) tomado de la entrada del usuario, del registro o de su concepto vinculado, o bien pesos de reparto explícitos que sumen 100 %. Sin rol queda como sin clasificar.

#### Scenario: Pesos de reparto que no suman 100
- **WHEN** un ingrediente tiene pesos 60 % y 30 %
- **THEN** se rechaza con un error de validación

### Requirement: Medida y denominador definidos
La composición SHALL medirse en peso comestible (g) tal como se pesó, y el % de cada grupo MUST calcularse sobre el peso comestible total de la comida, mostrando aparte la cantidad sin clasificar. El resultado MUST indicar la medida y MUST NOT incluir objetivos ni porcentajes "óptimos".

#### Scenario: Comida de referencia
- **GIVEN** arroz crudo 75 g (`carbohydrate`), pollo 150 g (`protein`), brócoli 200 g (`vegetable`) y aceite 10 g (`added_fat`)
- **WHEN** se calcula la composición
- **THEN** el denominador es 435 g de peso comestible y verdura = 200 g (45,98 % aprox.)

#### Scenario: Ingrediente sin clasificar
- **WHEN** un ingrediente de 50 g no tiene rol
- **THEN** aparece como 50 g sin clasificar dentro del denominador
