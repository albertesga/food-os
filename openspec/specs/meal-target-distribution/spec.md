# meal-target-distribution Specification

## Purpose

Reparto de los objetivos diarios entre comidas, con varios modos y señalando discrepancias sin reajustar.

## Requirements

### Requirement: Modos de reparto
El motor SHALL repartir el objetivo diario entre N comidas en modo igual, por porcentaje por comida, por gramos fijos por comida, o con valores manuales por comida, que tienen prioridad. Cada comida conserva su tipo.

#### Scenario: Igual
- **WHEN** el objetivo es 2000 kcal y hay 3 comidas en modo igual
- **THEN** cada comida recibe 666,67 kcal aprox. y la suma es 2000 kcal

### Requirement: Discrepancias visibles
El motor SHALL comparar la suma asignada con el objetivo diario por nutriente y listar las discrepancias (exceso o defecto), y MUST NOT reajustar valores en silencio.

#### Scenario: Porcentajes que no suman 100
- **WHEN** el objetivo es 2000 kcal y el reparto es 30 %, 40 % y 20 %
- **THEN** las comidas reciben 600, 800 y 400 kcal y se señala un defecto de 200 kcal

#### Scenario: Gramos fijos de proteína
- **WHEN** el objetivo es 140 g de proteína y cada una de 3 comidas tiene 40 g fijos
- **THEN** la suma es 120 g y se señala un defecto de 20 g
