# intake-logging Specification

## Purpose

Registro de lo realmente comido desde el plan (ajustable), comidas guardadas, comidas construidas o alimentos sueltos, con tipo de valor (consumido, estimado, importado), correcciones, omisiones y notas.

## Requirements

### Requirement: Formas de registrar
El usuario SHALL poder registrar lo comido desde una entrada del plan, una comida guardada (con raciones), una comida construida en el momento o un alimento suelto con cantidad. Cada registro SHALL calcularse con el motor de la Fase 3 sobre la base de alimentos en ese momento. Con «guardar también como comida», la comida guardada y el registro MUST crearse en una sola operación atómica: si uno falla, no se guarda ninguno.

#### Scenario: Alimento suelto
- **GIVEN** un alimento con 130 kcal/100 g
- **WHEN** se registran 150 g como consumido el 2026-12-10
- **THEN** existe un registro de ese día con 195 kcal y origen «alimento»

#### Scenario: Comida construida y guardada
- **WHEN** se registra una comida construida con «guardar también como comida»
- **THEN** se crea el registro y una comida guardada con la misma composición

#### Scenario: Fallo al registrar con guardar como comida
- **GIVEN** una comida construida con «guardar también como comida» cuyo registro no puede escribirse
- **WHEN** se intenta registrar
- **THEN** no se crea ni el registro ni la comida guardada

### Requirement: Ajustar al registrar una entrada del plan
Al registrar una entrada del plan el usuario SHALL poder cambiar cantidades, sustituir, añadir y quitar ingredientes. Cada ingrediente SHALL guardar si coincide con el plan, cambió de cantidad, se sustituyó, se añadió o se quitó.

#### Scenario: Cantidad cambiada
- **GIVEN** una entrada planificada con 200 g de arroz cocido
- **WHEN** se registra con 150 g
- **THEN** el ingrediente queda como «cantidad cambiada» con 200 g planificados y 150 g reales, y los totales usan 150 g

### Requirement: Lo planificado no se consume solo
Una entrada del plan MUST NOT contar como consumida hasta que el usuario la registre.

#### Scenario: Día pasado sin registrar
- **GIVEN** una entrada planificada del día anterior sin registro
- **WHEN** se abre el panel
- **THEN** su energía aparece en planificado y no en consumido

### Requirement: Tipos de valor
Cada registro SHALL tener tipo consumido (pesado), estimado (cantidades estimadas por el usuario) o importado. El panel SHALL sumar cada tipo por separado y mostrar el planificado aparte.

#### Scenario: Estimado aparte
- **GIVEN** 600 kcal registradas como consumido y 400 kcal como estimado
- **WHEN** se muestra el día
- **THEN** consumido = 600 kcal, estimado = 400 kcal y ambos se distinguen visualmente

### Requirement: Corregir, omitir y notas
Editar las cantidades de un registro SHALL crear un registro nuevo que referencia al anterior y anular el anterior. Omitir una entrada del plan SHALL usar el estado omitida de la Fase 7. El usuario SHALL poder añadir notas a un registro o a un día; las notas solo se añaden.

#### Scenario: Corrección
- **GIVEN** un registro de 195 kcal
- **WHEN** se corrige la cantidad a 100 g
- **THEN** el registro original queda anulado y conservado, y el nuevo (130 kcal) lo referencia
