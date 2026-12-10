# Proposal

## Why

La Fase 9 (prompt 9 de Tito, 2026-12-10) pide un panel de nutrición que compare lo planificado con lo realmente consumido, registro de comidas real (no solo «completar» una entrada del plan), analítica histórica, micronutrientes con datos incompletos explícitos, medidas corporales opcionales y comparación plan↔real. Hoy la Fase 7 solo permite marcar una entrada del plan como completada con la versión y raciones planificadas (`meal_log`): no se pueden cambiar cantidades, sustituir ingredientes, registrar un alimento suelto ni una comida no planificada, y no hay panel ni histórico.

## What Changes

- **Registro de ingesta** (`intake_entry`, inmutable): registrar una entrada del plan (tal cual o ajustada), una comida guardada (raciones), una comida nueva construida en el momento (opcionalmente guardada también como comida) o un alimento suelto. Cada registro guarda su **instantánea completa**: alimentos (id, nombre, fuente y registro de origen, estado de preparación), cantidades, porción comestible, resultado del motor de la Fase 3 y totales por nutriente con su estado (completo/parcial/sin dato). Nunca se recalcula con la base de alimentos actual.
- **Tipo de valor** por registro: *consumido* (pesado), *estimado* (cantidades a ojo, marcadas por el usuario) e *importado* (reservado en el esquema; sin importador en esta fase). Lo *planificado* sale del plan y se muestra siempre aparte. Una entrada planificada **nunca** cuenta como consumida automáticamente.
- **Editar cantidades consumidas** = corrección: se anula el registro anterior y se crea uno nuevo que lo referencia (histórico intacto). **Omitir** usa el estado `skipped` de la Fase 7. **Notas** por registro y por día, solo añadir.
- Registrar desde el plan sigue escribiendo `meal_log` de la Fase 7 (bloqueo de la entrada, lista de compra) enlazado al registro nuevo; anular uno anula el otro. Los `meal_log` anteriores a esta fase se leen desde la instantánea de su versión.
- **Panel de hoy**: objetivo de energía vigente, consumido, estimado y planificado pendiente por separado para energía, proteína, HC, grasa, fibra, fruta y verdura; comidas completadas, omitidas y próximas; progreso frente a cada objetivo del usuario por separado. Se actualiza solo al registrar (invalidación de consultas).
- **Visualización**: distribución de macros (% de energía con g y kcal) y seguimiento por grupos (verdura, fruta, cereales integrales, legumbres/mixtos, fuentes de proteína, grasas añadidas) en g de peso comestible, en gráficas independientes. Sin puntuación única de salud.
- **Micronutrientes** (fibra, calcio, hierro, magnesio, potasio, zinc, selenio, yodo, vitaminas A, C, D, E, K y grupo B): total con estado y «n de m alimentos con dato». Si falta dato en algún alimento: «parcial, al menos X» o «sin dato», nunca 0. Comparación con objetivo solo si el usuario lo fijó. No se infieren carencias.
- **Analítica histórica** con periodos 7 d, 30 d, 90 d, 6 meses, 1 año y todo: historial diario, medias semanales y mensuales (solo días con registro, días incompletos marcados), tendencias con media móvil de 7 días, frecuencia de comidas por franja, comidas más registradas, variedad de alimentos (distintos por semana) y adherencia por objetivo (días dentro de la tolerancia de la Fase 7 / días con registro completo).
- **Medidas corporales opcionales** (`body_measurement`, inmutable con anulación): peso, cintura, cadera, pecho, brazo, muslo, cuello y «otra» con etiqueta. Tabla y gráfica separadas de la nutrición, media móvil de 7 días del peso y aviso de que la ingesta de un día no explica una fluctuación concreta de peso.
- **Plan vs real**: kcal y macros planificados vs consumidos por día, comidas planificadas vs consumidas/omitidas/pendientes/no planificadas, e ingredientes planificados vs reales (cantidad cambiada, sustituido, añadido, quitado).
- **Cereal integral**: marca por alimento que pone el usuario (heredada del concepto del catálogo); se pre-marcan los 3 conceptos del catálogo que ya se llaman integrales (arroz, pasta y pan integral). Sin marca → «sin clasificar», no cuenta como 0 ni como refinado.
- Comandos IPC y pantalla «Panel» (pestañas Hoy, Registro, Historial, Medidas, Plan vs real).

**Sensible** según la política: añade la migración `0008_nutrition_tracking` y guarda **datos de salud** (peso y medidas corporales, solo en local; no se exportan ni se registran en logs). Más de 8 tareas. No añade dependencias (Recharts ya está), capabilities, permisos ni cambios de CSP.

## Fuera de alcance

- Fase 10 y siguientes.
- Importar registros de otras apps o dispositivos (el tipo «importado» queda reservado).
- Exportar el historial o las medidas corporales.
- Introducir kcal/macros a mano sin alimentos (rompería la exactitud: todo valor sale de la base de alimentos).
- Puntuaciones de salud, diagnósticos, detección de carencias o explicaciones causales peso↔ingesta.
- % de grasa corporal o fórmulas antropométricas (Jackson-Pollock, etc.).
- Builds o pruebas en Windows/Linux: solo macOS.
