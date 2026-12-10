# meal-optimization Specification

## Purpose

«Optimizar esta comida» en el constructor: propuestas de cantidades hacia objetivos con acciones concretas, conservando bloqueados, siempre con vista previa antes de aplicar.

## Requirements

### Requirement: Optimizar esta comida
El constructor SHALL ofrecer «Optimizar esta comida» con las acciones: optimizar cantidades restantes, reducir o aumentar un ingrediente, sustituir un ingrediente, añadir fibra, aumentar proteína, reducir energía y modificar el reparto de macros. Los ingredientes bloqueados MUST conservar su cantidad.

#### Scenario: Aumentar proteína
- **GIVEN** una comida con pollo no bloqueado y arroz bloqueado
- **WHEN** el usuario pide aumentar proteína
- **THEN** la propuesta aumenta la proteína calculada por el motor y el arroz no cambia

#### Scenario: Reducir energía
- **GIVEN** una comida de 700 kcal
- **WHEN** el usuario pide reducir energía a 550 kcal
- **THEN** la propuesta queda en 550 kcal ±margen o explica por qué no es posible

### Requirement: Vista previa obligatoria
Toda propuesta SHALL mostrarse como vista previa con cantidades y nutrientes antes y después, calculados por el motor, y MUST NOT aplicarse al constructor sin confirmación explícita del usuario.

#### Scenario: Descartar
- **GIVEN** una propuesta en vista previa
- **WHEN** el usuario la descarta
- **THEN** el borrador del constructor no cambia

#### Scenario: Aplicar
- **GIVEN** una propuesta en vista previa
- **WHEN** el usuario la aplica
- **THEN** las cantidades del constructor son las de la propuesta y los bloqueados son idénticos
