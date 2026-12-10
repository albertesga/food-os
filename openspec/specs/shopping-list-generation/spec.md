# shopping-list-generation Specification

## Purpose

Generación de listas de la compra como instantáneas del plan (día, semana, comidas elegidas o plan entero), agregando cantidades por alimento y medida de compra según los estados del alimento, agrupadas por sección.

## Requirements

### Requirement: Generar lista desde el plan
El sistema SHALL generar una lista de la compra desde un día, una semana (lunes–domingo), entradas seleccionadas o el plan entero desde hoy (máx. 12 semanas). Solo SHALL incluir entradas planificadas, no omitidas ni completadas. La lista MUST guardarse como instantánea con las entradas, versiones y raciones usadas, y generarla MUST NOT modificar ninguna entrada del plan.

#### Scenario: Semana
- **GIVEN** una semana con 5 entradas planificadas, 1 omitida y 1 completada
- **WHEN** se genera la lista de esa semana
- **THEN** la lista usa las 5 planificadas y el plan queda igual

#### Scenario: Sin entradas
- **WHEN** se genera la lista de un día sin entradas planificadas
- **THEN** se informa de que no hay nada que comprar y no se crea la lista

### Requirement: Agregación por alimento y medida
Las cantidades SHALL sumarse por alimento y medida de compra, escalando cada uso por raciones de la entrada / raciones de la versión. Usos con medidas distintas del mismo alimento MUST mostrarse por separado, nunca sumados.

#### Scenario: Pollo en tres días
- **GIVEN** pollo crudo comestible 150 g el lunes, 180 g el martes y 120 g el viernes (registro sin % de desperdicio)
- **WHEN** se genera la lista de la semana
- **THEN** la línea de pollo indica 450 g «parte comestible» y 3 usos

#### Scenario: Raciones
- **GIVEN** una versión de 2 raciones con 200 g de arroz y una entrada de 1 ración
- **THEN** el uso cuenta 100 g

### Requirement: Estados del alimento en la compra
Cada uso SHALL convertirse a peso de compra con los pasos guardados en la versión: equivalente en crudo cuando hay rendimiento (del registro o del usuario) y peso en compra cuando el registro tiene % comestible. Si falta un factor, la cantidad SHALL quedar en la medida conocida con aviso, y MUST NOT inventarse ningún factor.

#### Scenario: Pesado cocinado con rendimiento
- **GIVEN** un ingrediente de registro crudo pesado cocinado, 200 g, rendimiento 250 %
- **THEN** el uso cuenta 80 g de crudo comestible y muestra el origen del rendimiento

#### Scenario: Peso en compra
- **GIVEN** 80 g crudos comestibles y % comestible del registro 80 %
- **THEN** el uso cuenta 100 g en compra

#### Scenario: Cocinado sin rendimiento
- **GIVEN** un registro cocinado sin rendimiento disponible
- **THEN** la línea queda en «cocinado» con aviso de que falta el rendimiento

### Requirement: Agrupación y columnas
Las líneas SHALL agruparse en verduras, fruta, carne y aves, pescado y marisco, lácteos, cereales, legumbres, aceites y grasas y otros, según la elección del usuario, la categoría del alimento o de su concepto, o el grupo de la fuente; si nada aplica, otros. Cada línea SHALL mostrar alimento, cantidad necesaria, unidad preferida, nº de usos y coste estimado si hay precio.

#### Scenario: Grupo por fuente
- **GIVEN** un registro USDA sin categoría del catálogo y grupo «Poultry Products»
- **THEN** aparece en «Carne y aves»

#### Scenario: Unidad preferida
- **GIVEN** 1500 g y unidad preferida kg
- **THEN** se muestra 1,5 kg y se almacena 1500 g
