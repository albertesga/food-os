# meal-plan-templates Specification

## Purpose

Plantillas de día y de semana reutilizables, día recurrente y generación determinista de la semana con vista previa a partir de plantillas y comidas guardadas.

## Requirements

### Requirement: Plantillas de día y de semana
El usuario SHALL poder crear, renombrar, editar y borrar plantillas de día (categoría general, laborable, entrenamiento o descanso) y de semana, desde un día o semana del plan o desde cero. Una plantilla SHALL guardar por entrada día de la semana (semana), franja, orden, hora opcional, comida y raciones. Al aplicarla SHALL fijarse la última versión de cada comida.

#### Scenario: Guardar semana como plantilla
- **GIVEN** una semana con 21 entradas
- **WHEN** se guarda como plantilla semanal
- **THEN** la plantilla tiene 21 entradas con su día de la semana y franja

### Requirement: Aplicar y repetir plantillas
El usuario SHALL poder aplicar una plantilla de día a una fecha o a ciertos días de la semana durante N semanas (día recurrente) y una plantilla semanal a N semanas consecutivas (1 ≤ N ≤ 12). Por defecto solo se rellenan franjas vacías; reemplazar entradas planificadas requiere elegirlo, y las completadas MUST NOT cambiar.

#### Scenario: Día recurrente
- **GIVEN** una plantilla de día «laborable»
- **WHEN** se aplica a lunes–viernes durante 2 semanas
- **THEN** los 10 días reciben sus entradas en las franjas vacías

#### Scenario: Completadas intactas
- **GIVEN** un día con una entrada completada y opción «reemplazar» elegida
- **WHEN** se aplica una plantilla
- **THEN** la entrada completada sigue igual

### Requirement: Generar semana
El sistema SHALL generar una vista previa de semana que rellena solo franjas vacías, primero con la plantilla del tipo de día y después con comidas guardadas elegidas de forma determinista (cercanía al objetivo de la franja, favoritas, variedad configurada), excluyendo comidas con alimentos no permitidos por la Fase 5. Nada se guarda hasta aplicar la vista previa. Una franja sin candidato SHALL quedar vacía con opción de usar el optimizador de la Fase 6.

#### Scenario: Determinismo
- **GIVEN** el mismo plan, comidas y ajustes
- **WHEN** se genera dos veces
- **THEN** las vistas previas son idénticas

#### Scenario: Alimento bloqueado
- **GIVEN** una comida guardada con un alimento al que el usuario es alérgico
- **WHEN** se genera la semana
- **THEN** esa comida no se propone
