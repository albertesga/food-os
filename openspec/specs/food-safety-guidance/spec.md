# food-safety-guidance Specification

## Purpose

Información de conservación con procedencia: fichas oficiales incluidas en la app con fuente, URL y fecha de consulta, sin plazos inventados ni valores universales cuando la fuente no los da para ese alimento.

## Requirements

### Requirement: Fichas oficiales con procedencia
La información de conservación SHALL salir solo de fichas oficiales incluidas en la app, cada una con fuente, organismo, URL, fecha de consulta, condiciones de nevera y congelador, notas de manipulación y fecha de preparación del lote. La app MUST NOT inventar plazos.

#### Scenario: Pollo cocinado
- **GIVEN** un lote de pollo cocinado
- **THEN** se muestra la ficha «Sobras de carne o ave cocinada» con nevera 3–4 días a ≤ 4 °C, congelador 2–6 meses a ≤ −18 °C (solo calidad), la fuente FoodSafety.gov y su fecha de consulta

### Requirement: Sin valor universal
Cuando la fuente no da un plazo para ese alimento o depende del alimento y la cocción, el sistema MUST NOT mostrar un plazo genérico; SHALL mostrar las reglas generales de manipulación con su fuente y el aviso de que no hay plazo específico.

#### Scenario: Arroz cocido
- **GIVEN** un lote de arroz hervido
- **THEN** no se muestra ningún número de días y sí las reglas de refrigeración rápida y recalentado de AESAN con su fecha
