# recipe-affinity Specification

## Purpose

Aptitud de una receta según alergias, patrón y exclusiones, y porcentaje de afinidad según las preferencias del usuario; orden y filtros de la biblioteca.

## Requirements

### Requirement: Aptitud según restricciones
Una receta con algún ingrediente bloqueado por alergia, patrón dietético o exclusión estricta activa SHALL marcarse «No apta» con los motivos y MUST NOT mostrar porcentaje de afinidad.

#### Scenario: Alergia
- **GIVEN** alergia a pescado
- **WHEN** se lista una receta con salmón
- **THEN** aparece «No apta · Contiene pescado (alergia)» sin %

### Requirement: Porcentaje de afinidad
Para cada receta apta FOOD OS SHALL calcular una afinidad 0-100 % como media ponderada del nivel de preferencia de sus ingredientes (Favorito 1,0; Me gusta 0,75; Neutral 0,5; No me gusta 0,1), con peso √(g) y peso ×0,5 para condimentos y grasas añadidas. La UI SHALL rotularla como estimación de FOOD OS y mostrar qué ingredientes la suben o bajan.

#### Scenario: Todo neutral
- **GIVEN** un usuario sin preferencias
- **WHEN** se calcula la afinidad de cualquier receta apta
- **THEN** es 50 %

#### Scenario: Favorito sube
- **GIVEN** pollo marcado Favorito y el resto neutral
- **WHEN** se compara una receta con 150 g de pollo con otra sin pollo
- **THEN** la receta con pollo tiene mayor afinidad y el pollo aparece en «suben»

### Requirement: Orden y filtros
La biblioteca SHALL poder ordenarse por afinidad y filtrarse por tipo, aptitud, tiempo máximo y texto.

#### Scenario: Ocultar no aptas
- **GIVEN** el filtro «Solo aptas»
- **WHEN** se lista la biblioteca
- **THEN** no aparece ninguna receta «No apta»
