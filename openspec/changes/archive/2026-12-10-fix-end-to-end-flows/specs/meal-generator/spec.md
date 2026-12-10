## ADDED Requirements

### Requirement: Objetivos desde el plan
El generador SHALL permitir cargar los objetivos por comida del reparto diario (redondeados a unidades enteras de kcal y g) y editarlos después. El constructor SHALL redondear igual al cargar del plan.

#### Scenario: Cargar la comida principal
- **GIVEN** un día de 2901 kcal repartido a partes iguales entre 3 comidas
- **WHEN** el usuario elige «Comida principal» en «Cargar de tu plan»
- **THEN** el objetivo de energía es 967 kcal, editable
