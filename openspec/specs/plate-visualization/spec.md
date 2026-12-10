# plate-visualization Specification

## Purpose

Ilustración dinámica y determinista del plato generada a partir de sus ingredientes y formato, sin imágenes fijas.

## Requirements

### Requirement: Ilustración dinámica por ingrediente
El plato SHALL representarse con una ilustración generada a partir de los ingredientes actuales (no una imagen fija), con una zona por ingrediente agrupada por rol y tamaño ligado a su peso comestible con un mínimo visible.

#### Scenario: Añadir un ingrediente cambia la ilustración
- **WHEN** el usuario añade brócoli a un plato con arroz y pollo
- **THEN** aparece una zona nueva para el brócoli y las de arroz y pollo se conservan

### Requirement: Contenedor según formato
Cada formato de plato SHALL tener su propio contenedor (plato, cuenco, cuenco caliente, base de hojas, plato frío, wrap en corte, sándwich por capas, vaso de batido, bandeja libre).

#### Scenario: Batido
- **WHEN** el formato es batido
- **THEN** los ingredientes se dibujan como capas dentro de un vaso

### Requirement: Determinista y honesta
La ilustración MUST ser determinista (mismos ingredientes → misma imagen) y MUST indicar que es orientativa y que su tamaño no representa % de superficie del plato. MUST tener una descripción accesible con ingredientes y gramos.

#### Scenario: Leyenda
- **WHEN** se muestra cualquier plato con ingredientes
- **THEN** bajo la ilustración se lee que es orientativa y que los % están en el panel de composición
