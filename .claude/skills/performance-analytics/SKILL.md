---
name: performance-analytics
description: "Analítica de rendimiento y progreso para FOOD OS. Úsala al calcular o visualizar métricas de entrenamiento y salud: volumen (series, tonelaje) por músculo, e1RM a lo largo del tiempo, carga interna con sRPE, modelo fitness-fatiga, tendencias de peso con medias móviles, adherencia, cambio real vs ruido (error típico, cambio mínimo detectable), o al diseñar dashboards y gráficas de progreso."
when_to_use: "Ejemplos: 'gráfica de e1RM de sentadilla', 'tendencia de peso sin el ruido diario', 'calcula la carga semanal', '¿esta mejora es real o ruido?', 'implementa el ACWR'."
---

# Performance analytics

Métricas, agregaciones e interpretación honesta del progreso. Definiciones exactas en `references/metrics.md`; fuentes en `references/sources.md`.

## Flujo de trabajo

1. **Pregunta**: ¿qué decisión quiere tomar el usuario con el dato? Elige la métrica mínima que la responde.
2. **Datos**: comprueba cobertura (días con datos / días del periodo). Si < 60 %, avisa de baja fiabilidad (*criterio FOOD OS*).
3. **Calcular** con las definiciones de `metrics.md` y unidades SI. Guarda valores crudos; las agregaciones se recalculan.
4. **Ruido vs señal**: antes de decir "has mejorado", compara el cambio con el cambio mínimo detectable o el error típico de la métrica. Si no hay error típico conocido (p. ej. peso corporal de ese usuario), estímalo con sus propios datos (DE de las diferencias día a día / √2) cuando haya ≥2 semanas; si no, di "sin datos suficientes para separar señal de ruido" en vez de concluir.
5. **Visualizar**: series temporales con línea de tendencia (media móvil o exponencial) sobre los puntos crudos atenuados. Para el diseño visual concreto usa también la skill/plugin de frontend del proyecto.

## Reglas

- Peso corporal: mostrar tendencia (media móvil exponencial o 7 días), no el valor diario aislado; las fluctuaciones diarias por agua/glucógeno son normales.
- e1RM: usar las ecuaciones de `fitness-assessments`, solo series ≤10 reps; mostrar la mejor serie de cada sesión.
- Volumen por músculo: contar series de trabajo (no calentamiento) por `primary_muscles` = 1 serie; `secondary_muscles` = 0,5 (*convención FOOD OS*, declarada en la UI).
- sRPE = RPE CR-10 × duración (min) [FOS2001].
- Modelo fitness-fatiga [BAN1975]: las constantes (p. ej. 42 y 7 días) son convenciones, no valores universales; si se usan, mostrar como orientativo.
- **ACWR**: no usarlo como predictor de lesiones; su base conceptual y estadística está cuestionada [IMP2020]. Si se muestra, solo como descriptor de cambios bruscos de carga, con aviso.
- No inferir causalidad ("subiste porque comiste X").

## Antialucinaciones

- Nunca rellenes huecos de datos con valores inventados; interpola solo para dibujar y márcalo.
- No des umbrales de "zona de riesgo" sin fuente en `references/`.
- Si una métrica requiere datos que no existen (p. ej. FC de sesión), dilo; no la aproximes en silencio.

## Ejemplo

Pesos (kg) lunes→domingo: 80,4 · 80,9 · 80,1 · 80,6 · 80,2 · 79,9 · 80,3
- Media 7 días = 562,4 / 7 = **80,34 kg**. Rango diario 1,0 kg → no interpretar el 80,9 del martes como ganancia.
- Comparar medias de semanas consecutivas, no días sueltos.

e1RM sentadilla: 112 → 118 kg en 6 semanas (+5,4 %). Si el error típico de e1RM del usuario se estima en ~2–3 %, el cambio supera el ruido → "mejora probable".

## Compatibilidad

Consume registros de `training-programming` (sesiones), `exercise-library` (mapeo músculo), `fitness-assessments` (tests) y `fitness-science` (energía). Las consultas SQL/agregaciones se implementan en Rust (`domain/analytics`) según `tauri-desktop-engineering`.
