# Fase 9 — Panel y seguimiento nutricional

Estado: implementada. Especificación en `openspec/specs/` (intake-logging, intake-integrity, nutrition-dashboard, micronutrient-tracking, nutrition-analytics, body-measurements, plan-vs-actual; consumed-meal-log modificada). Migración `0008_nutrition_tracking`.

- **Registro de ingesta** (`intake_entry`, inmutable): desde una entrada del plan (tal cual o ajustada: cambiar cantidades, sustituir, añadir, quitar), una comida guardada (raciones), una comida construida (opcionalmente guardada como comida) o un alimento suelto. Se calcula con el motor de la Fase 3 y se guarda la instantánea completa: resultado del motor, ingredientes con fuente, registro de origen, estado de preparación, cantidad, porción comestible, marca de integral y diferencia con el plan, y totales por nutriente con estado y cobertura (n de m alimentos con dato). Nunca se recalcula.
- **Tipos de valor**: consumido (pesado), estimado (a ojo) e importado (reservado; sin importador). El planificado sale del plan y se muestra aparte; nada planificado cuenta como consumido sin registrarlo. «Registrado» = consumido + estimado + importado.
- **Corregir** = anular + registro nuevo con `replaces_id` (y nuevo `meal_log` si viene del plan). **Omitir** usa el estado de la Fase 7. **Notas** por registro o día, solo se añaden.
- **Fase 7**: completar en el planificador crea el registro de ingesta tal como estaba planificado; deshacer anula ambos. Los `meal_log` anteriores a la Fase 9 se leen desde la instantánea de su versión.
- **Panel del día**: objetivo vigente, registrado, pesado, estimado, planificado pendiente y % por objetivo (sin tope; sin objetivo = sin %). Día incompleto si alguna franja no está registrada ni omitida → provisional. Comidas registradas, omitidas, próximas y sin plan.
- **Macros** (% de la energía de P + HC + G con 4/4/9 kcal/g, UE 1169/2011) y **grupos** (verdura, fruta, cereales integrales, legumbres/mixtos, fuentes de proteína, grasas añadidas; g de peso comestible) en gráficas separadas. Integral = marca del usuario (heredada del concepto); arroz, pasta y pan integral del catálogo vienen marcados. Sin marca → «sin clasificar». Sin puntuación única.
- **Micronutrientes** (fibra, Ca, Fe, Mg, K, Zn, Se, I, vitaminas A, C, D, E, K y grupo B): total, estado y n de m alimentos con dato. Parcial = «≥ X»; sin dato = «Sin dato», nunca 0. % solo con objetivo del usuario (texto libre de la Fase 1 asociado a un código sin ambigüedad), «≥» si es parcial. Ninguna etiqueta de carencia.
- **Analítica** (7 d, 30 d, 90 d, 6 meses = 182 d, 1 año = 365 d, todo ≤ 10 años): historial diario, medias semanales (lunes–domingo) y mensuales solo sobre días con registro, tendencia con media móvil simple de 7 valores (performance-analytics, metrics.md), frecuencia por franja, comidas más registradas, alimentos distintos por semana y adherencia por objetivo (días completos dentro de ± tolerancia del planificador / días completos con objetivo y dato).
- **Medidas corporales** (`body_measurement`, inmutable con anulación; solo local): peso (30–300 kg), cintura (40–200 cm) —rangos de entrada del perfil, fitness-science/formulas.md— y cadera, pecho, brazo, muslo, cuello y otra (10–300 cm, criterio FOOD OS). Serie con el último valor del día y media móvil de 7 valores; aviso fijo de que la ingesta de un día no explica una fluctuación concreta. Sin exportación.
- **Plan vs real** (semana, ≤ 42 días): kcal y macros planificados vs registrados, comidas registradas/omitidas/pendientes/sin plan e ingredientes cambiados, sustituidos, añadidos o quitados.

## Limitaciones
- La completitud de días pasados usa el horario actual de franjas.
- La marca de integral se copia al registrar: cambiarla no reescribe registros anteriores.
- Los registros de la Fase 7 anteriores a esta fase no tienen marca de integral ni diferencias por ingrediente.
- Sin probar en ventana Tauri real.
