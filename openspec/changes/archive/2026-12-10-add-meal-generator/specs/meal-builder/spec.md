## ADDED Requirements

### Requirement: Recibir soluciones del generador
El constructor SHALL poder cargar cualquier solución del generador como borrador editable (ingredientes, cantidades en g, roles, bloqueos, formato y objetivos) para editarla y guardarla como comida con el flujo normal de versiones.

#### Scenario: Enviar al constructor
- **GIVEN** una solución generada con 4 ingredientes
- **WHEN** el usuario pulsa «Enviar al constructor»
- **THEN** el constructor muestra esos 4 ingredientes con sus cantidades y objetivos y el motor recalcula el plato
