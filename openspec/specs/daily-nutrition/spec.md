# daily-nutrition Specification

## Purpose

Agregación diaria de comidas y comparación con los objetivos, distinguiendo registrado, estimado, planificado y no registrado.

## Requirements

### Requirement: Comparación con objetivos
Para energía, proteína, HC, grasa, fibra y micronutrientes seleccionados, el día SHALL mostrar objetivo, consumido, restante (objetivo − consumido) y % alcanzado (consumido / objetivo × 100, sin tope).

#### Scenario: Día con dos comidas registradas
- **WHEN** el objetivo es 2000 kcal y se registran 500 kcal y 679,65 kcal
- **THEN** consumido = 1179,65 kcal, restante = 820,35 kcal y alcanzado = 58,98 %

### Requirement: Días incompletos
Una franja sin registrar MUST NOT contar como 0 kcal: el día SHALL marcarse incompleto y el restante como provisional. Los totales parciales por nutrientes sin dato SHALL marcarse igual.

#### Scenario: Cena sin registrar
- **WHEN** el día tiene la cena `not_logged`
- **THEN** el día es incompleto y el restante se indica como provisional

### Requirement: Registrado, estimado y planificado
El consumido SHALL incluir solo comidas registradas; las estimadas y planificadas SHALL sumarse en totales separados.

#### Scenario: Comida planificada
- **WHEN** la cena está planificada con 500 kcal
- **THEN** el consumido no cambia y el total planificado es 500 kcal
