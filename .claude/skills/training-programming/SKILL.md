---
name: training-programming
description: "Diseño de programas de entrenamiento de fuerza e hipertrofia (y su combinación con cardio) basado en evidencia. Úsala al crear o revisar rutinas y mesociclos; fijar series semanales por grupo muscular, frecuencia, rangos de repeticiones, %1RM, RPE/RIR, descansos; definir reglas de progresión (doble progresión, autorregulación), descargas y periodización; o al implementar el motor que genera o ajusta planes en FOOD OS."
when_to_use: "Ejemplos: 'crea una rutina full body de 3 días para principiante', 'cuántas series por semana para pecho', 'implementa la progresión de cargas', 'cuándo programar una descarga', 'pasa esta rutina a RIR'."
---

# Training programming

Reglas para generar y ajustar programas. Parámetros y evidencia en `references/evidence.md`; plantillas en `references/templates.md`.

## Flujo de trabajo

1. **Contexto del usuario**: objetivo (fuerza, hipertrofia, salud general, resistencia), experiencia (principiante <~1 año de entrenamiento consistente, intermedio, avanzado), días/semana, duración de sesión, material, limitaciones. Si falta algo crítico, pregunta.
2. **Cribado**: si `fitness-assessments` marca el PAR-Q+ como positivo o no se ha hecho, no generes un programa de intensidad alta; recomienda autorización médica.
3. **Estructura**: elige división por días disponibles (2–3 → full body; 4 → torso/pierna o full body; 5–6 → push/pull/legs o similar). Cada grupo muscular ≥2 sesiones/semana si los días lo permiten.
4. **Volumen**: series efectivas semanales por grupo muscular (ver tabla en `evidence.md`). Principiantes en la parte baja; subir progresivamente.
5. **Intensidad y esfuerzo**: rango de repeticiones + RIR objetivo por ejercicio.
6. **Progresión**: define la regla explícita (p. ej. doble progresión) y la condición de descarga.
7. **Salida**: plan estructurado (JSON del esquema de `templates.md`) referenciando ejercicios por `id` de `exercise-library`.

## Reglas de dominio

- Para hipertrofia, ≥10 series semanales por músculo dan más crecimiento que <5 (relación dosis-respuesta) [SCH2017V]; más allá de ~20 la evidencia es incierta: no superes 20 sin justificación.
- Frecuencia: entrenar cada músculo 2/semana dio más hipertrofia que 1/semana en el meta-análisis de 2016 [SCH2016F]; con volumen igualado, revisiones posteriores encuentran efecto pequeño o nulo [GRG2019]. Práctica: ≥2/semana para repartir volumen.
- Hipertrofia similar con cargas bajas (≤60 % 1RM) y altas si las series se acercan al fallo; la fuerza máxima mejora más con cargas altas [SCH2017L].
- Progresión de carga para fuerza en adultos sanos: incrementos del 2–10 % cuando se supera el objetivo de repeticiones [ACSM2009].
- Descansos: 2–3 min en ejercicios multiarticulares pesados; descansos más largos favorecen fuerza e hipertrofia frente a 1 min en entrenados [SCH2016R].
- RIR/RPE: escala RPE basada en repeticiones en reserva [ZOU2016]; principiantes estiman RIR con menos precisión → usar RIR 2–3, no fallo.
- Salud general (adultos): 150–300 min/semana de aeróbico moderado o 75–150 vigoroso, + fuerza ≥2 días/semana [WHO2020].
- Descarga: *heurística de práctica*, no protocolo con evidencia sólida. Programar cuando el rendimiento cae 2 sesiones seguidas o cada 4–8 semanas: −40–50 % series, misma carga o −10 %.

## Antialucinaciones

- Los "landmarks" MEV/MAV/MRV son heurísticas de divulgadores, no medidas validadas: si se usan, etiquetarlos así.
- No atribuyas porcentajes, tablas RPE-%1RM ni modelos de periodización a autores sin la fuente en `evidence.md`.
- No prometas resultados ("ganarás X kg de músculo"). Describe expectativas como rangos y con incertidumbre.
- Si un ejercicio no existe en `exercise-library`, no lo inventes en el plan: pide crearlo allí primero.

## Ejemplo (principiante, 3 días, full body, hipertrofia)

| Día | Ejercicio (`id`) | Series × reps | RIR | Descanso |
|---|---|---|---|---|
| A | `barbell-back-squat` | 3 × 8–10 | 2–3 | 2–3 min |
| A | `dumbbell-bench-press` | 3 × 8–12 | 2–3 | 2 min |
| A | `seated-cable-row` | 3 × 10–12 | 2 | 90 s |
| B | `romanian-deadlift` | 3 × 8–10 | 2–3 | 2–3 min |
| B | `overhead-press` | 3 × 8–10 | 2–3 | 2 min |
| B | `lat-pulldown` | 3 × 10–12 | 2 | 90 s |

Progresión: doble progresión — al completar todas las series en el tope del rango con el RIR objetivo, sube la carga lo mínimo disponible (≈2–5 %) y vuelve al fondo del rango.
Volumen resultante (A-B-A una semana, B-A-B la siguiente): 3–6 series directas/semana por grupo (media ≈4,5). Es deliberadamente bajo para las primeras 2–4 semanas; para llegar a ≥10 [SCH2017V] añade una serie por ejercicio o un ejercicio accesorio por grupo, de forma progresiva. Comprueba siempre el volumen calculado con el script mental "series × sesiones/semana" antes de afirmarlo.

## Compatibilidad

Consume: `exercise-library` (ids, patrones, músculos), `fitness-assessments` (1RM, cribado), `fitness-science` (gasto). Produce planes que `performance-analytics` evalúa. Implementación en Rust `domain/training` (ver `tauri-desktop-engineering`).
