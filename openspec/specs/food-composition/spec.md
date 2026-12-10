# food-composition Specification

## Purpose

Modelo canónico y normalizado de alimentos de FOOD OS: identidad, estado de preparación y composición nutricional por 100 g (o 100 ml) de porción comestible, con unidades explícitas y sin confundir ausencia de dato con cero.

## Requirements

### Requirement: Identidad del alimento
Cada alimento SHALL tener ID interno estable, nombre, tipo de registro (`concept`, `generic`, `branded`, `custom`), categoría, rol culinario primario y estado de preparación; y MAY tener nombre científico o técnico, marca, subcategoría, grupo de alimentos, alias de búsqueda y uno o varios códigos de barras.

#### Scenario: Producto comercial con marca y código de barras
- **WHEN** se guarda un producto comercial con marca "Marca X" y código de barras GTIN-13 válido
- **THEN** el alimento queda con tipo `branded`, la marca y el código de barras asociados, y puede recuperarse por ambos

#### Scenario: Alimento genérico sin marca
- **WHEN** se guarda un alimento genérico sin marca ni código de barras
- **THEN** se guarda con tipo `generic` y marca y código de barras vacíos

### Requirement: Nutrientes definidos por tabla, no por columnas fijas
Los nutrientes SHALL definirse en un catálogo de definiciones (código estable, nombre, unidad y grupo) y cada valor SHALL guardarse como una fila independiente alimento–nutriente. Añadir un nutriente nuevo MUST NOT requerir cambiar el esquema de la tabla de alimentos.

#### Scenario: Nutrientes soportados
- **WHEN** se consultan las definiciones de nutrientes
- **THEN** existen al menos: energía (kcal y kJ), proteína, carbohidratos totales, carbohidratos disponibles, azúcares, grasa total, grasa saturada, monoinsaturada y poliinsaturada, fibra, sodio, sal, calcio, hierro, magnesio, potasio, fósforo, zinc, selenio, yodo, vitaminas A, C, D, E, K, B1, B2, B3, B5, B6, B9 (folato), B12 y biotina, cada una con su unidad (kcal, kJ, g, mg o µg)

#### Scenario: Unidad incompatible
- **WHEN** una importación aporta "vitamina C" en una unidad que no es convertible a la unidad definida
- **THEN** el valor se rechaza con un error de validación que indica nutriente y unidad, y no se guarda

### Requirement: Base de los valores
Los valores nutricionales SHALL expresarse por 100 g de porción comestible, o por 100 ml cuando la fuente los da por volumen, y la base MUST quedar registrada en el alimento.

#### Scenario: Bebida por 100 ml
- **WHEN** se importa una bebida con valores por 100 ml
- **THEN** el alimento guarda base `per_100ml` y la UI muestra "por 100 ml"

### Requirement: Dato ausente no es cero
Un nutriente sin dato SHALL representarse como ausente (sin valor) o con un estado explícito (`not_available`, `trace`, `below_detection`) y MUST NOT guardarse como 0. Un 0 solo SHALL guardarse cuando la fuente declara 0.

#### Scenario: Fibra no informada
- **WHEN** se importa un alimento sin valor de fibra
- **THEN** la fibra del alimento figura como "sin dato" y los filtros por fibra no lo incluyen como 0 g

#### Scenario: Cero declarado
- **WHEN** la fuente declara 0 g de azúcares
- **THEN** se guarda el valor 0 con su procedencia

### Requirement: Estados de preparación
El sistema SHALL distinguir los estados: crudo, cocinado, hervido, a la plancha, asado, frito, escurrido, congelado, seco/deshidratado, tal como se vende y sin especificar. Estados distintos del mismo alimento MUST ser registros distintos y la UI MUST mostrar el estado junto al nombre.

#### Scenario: Arroz seco y cocido
- **WHEN** existen "Arroz blanco (crudo/seco)" y "Arroz blanco (hervido)"
- **THEN** son dos alimentos distintos con sus propios valores por 100 g y ninguno hereda los valores del otro

### Requirement: Porción comestible, rendimiento y retención
El sistema SHALL poder guardar el porcentaje de porción comestible, rendimientos de cocción (masa cocinada / masa cruda, en %) y factores de retención de nutrientes por método de preparación, con su fuente. MUST NOT calcular ni rellenar estos valores si ninguna fuente los aporta.

#### Scenario: Sin rendimiento publicado
- **WHEN** un alimento no tiene rendimiento de cocción de ninguna fuente
- **THEN** el rendimiento figura como "sin dato" y no se convierte entre crudo y cocinado

### Requirement: Porciones
Un alimento SHALL poder tener porciones con nombre (p. ej., "1 rebanada"), cantidad, unidad y su masa en g, con la fuente de la porción.

#### Scenario: Porción de etiqueta
- **WHEN** se guarda la porción "1 barrita = 25 g"
- **THEN** al elegir esa porción se usan 25 g
