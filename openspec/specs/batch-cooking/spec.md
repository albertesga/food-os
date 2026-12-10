# batch-cooking Specification

## Purpose

Planificador de batch cooking: agrupa por alimento y método los ingredientes que se cocinan en las comidas elegidas, con cantidades cocinadas y en crudo y tareas por duración, y registra lotes preparados inmutables con eventos.

## Requirements

### Requirement: Planificador de batch cooking
Para las entradas elegidas, el sistema SHALL identificar los ingredientes que se cocinan (pesados o registrados cocinados, con rendimiento, o salsas) y agruparlos por alimento y método, con la cantidad total cocinada y su equivalente en crudo cuando haya rendimiento. Las tareas SHALL ordenarse por método y duración usando los minutos de preparación del usuario, y mostrar «sin dato» si faltan.

#### Scenario: Arroz en tres comidas
- **GIVEN** arroz hervido 150 g, 200 g y 150 g en tres entradas
- **THEN** hay una tarea «arroz · hervido» de 500 g cocinados y 3 comidas destino

#### Scenario: Sin minutos
- **GIVEN** un alimento sin minutos de preparación
- **THEN** su duración es «sin dato» y no cuenta como 0

### Requirement: Registro de preparaciones
El usuario SHALL poder registrar un lote con fecha de preparación, cantidad cocinada, lugar (nevera, congelador, despensa, otro), comidas destino y caducidad solo si la conoce. Los lotes MUST ser inmutables; el estado se cambia añadiendo eventos (consumido, descartado, nota).

#### Scenario: Registrar lote
- **WHEN** se registra 500 g de arroz el 2026-12-14 en nevera sin caducidad
- **THEN** el lote se guarda sin fecha de caducidad y la app no calcula ninguna

#### Scenario: Descartar
- **WHEN** se descarta un lote
- **THEN** se añade un evento y el lote original no cambia
