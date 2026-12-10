# food-cost-estimates Specification

## Purpose

Costes estimados con precios introducidos por el usuario (historial por kg o litro): coste por línea, comida, día y semana, y comparación de comidas, siempre etiquetados como estimación y parciales si falta algún precio.

## Requirements

### Requirement: Precios del usuario
El usuario SHALL poder introducir precios por kg o por litro con moneda, fecha y origen; se guardan como historial y se usa el último. Si no hay, se usa el precio por kg de Preferencias, indicando el origen.

#### Scenario: Nuevo precio
- **WHEN** el usuario introduce un precio nuevo
- **THEN** el anterior se conserva en el historial y las estimaciones usan el nuevo

### Requirement: Coste estimado
Con precios disponibles, el sistema SHALL estimar el coste de comida, día y semana del plan y de cada línea de la lista, etiquetado siempre como estimación con su origen. Si falta algún precio o la medida no se puede valorar, el coste SHALL marcarse parcial (n de m) y MUST NOT tratar lo desconocido como 0 sin decirlo.

#### Scenario: Línea
- **GIVEN** 450 g y 8 €/kg
- **THEN** la línea muestra «≈ 3,60 € (estimación, precio del usuario)»

#### Scenario: Parcial
- **GIVEN** una comida con 3 ingredientes y 1 sin precio
- **THEN** el coste se muestra «parcial (2 de 3)»

### Requirement: Comparar alternativas
El sistema SHALL comparar comidas guardadas elegidas por coste por ración, por 100 kcal y por 10 g de proteína, a partir de sus instantáneas.

#### Scenario: Dos comidas
- **WHEN** se comparan dos comidas con precios completos
- **THEN** se muestran las tres métricas de cada una con la etiqueta de estimación
