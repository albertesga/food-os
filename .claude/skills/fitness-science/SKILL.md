---
name: fitness-science
description: "Base científica de nutrición y fisiología para FOOD OS. Úsala al calcular o explicar metabolismo basal (BMR/RMR: Mifflin-St Jeor, Katch-McArdle, Cunningham), gasto energético total (TDEE, PAL, METs), objetivos calóricos de déficit/superávit, macronutrientes, proteína por kg, fibra, composición corporal (IMC, % grasa, masa magra), FC máxima o zonas de FC, o al revisar si una cifra nutricional o fisiológica es correcta."
when_to_use: "Ejemplos: 'calcula las calorías de mantenimiento', 'cuánta proteína para ganar músculo', 'implementa la fórmula de BMR', '¿es correcto que 3500 kcal = 0,45 kg?', 'zonas de FC por Karvonen'."
---

# Fitness science

Fórmulas, rangos y evidencia para cálculos de nutrición y fisiología. Fórmulas exactas en `references/formulas.md`; fuentes en `references/sources.md`.

## Flujo de trabajo

1. Identifica la magnitud (BMR, TDEE, macros, composición, FC) y los datos de entrada disponibles.
2. Elige la ecuación por defecto según el árbol de decisión de abajo. Explica por qué si eliges otra.
3. Comprueba rangos de entrada válidos (`formulas.md` → "Rangos de validez"); si están fuera, no calcules y devuelve error/aviso.
4. Calcula en unidades SI (kg, cm, años, kcal). Redondea solo al mostrar.
5. Presenta el resultado como **estimación** con su incertidumbre o rango, y la fuente (ID de `sources.md`).

## Árbol de decisión

- **BMR/RMR**: por defecto Mifflin-St Jeor [MSJ1990]. Si hay % grasa fiable (DEXA, pliegues bien medidos) → Katch-McArdle o Cunningham [CUN1980] (usan masa magra).
- **TDEE**: BMR × PAL (rangos FAO/WHO/UNU [FAO2004]). Para actividades concretas, METs del Compendium [AIN2011/HER2024].
- **Objetivo de pérdida de peso**: ritmo 0,5–1 % del peso corporal/semana para preservar masa magra [HEL2014]. No uses la "regla de 3500 kcal" para proyectar a largo plazo [HAL2011].
- **Proteína** (adultos entrenando fuerza): 1,6 g/kg/día cubre a la mayoría (punto de meseta ≈1,62; IC hasta ≈2,2) [MOR2018]; rango ISSN 1,4–2,0 g/kg/día [JAG2017]; en déficit en atletas magros, 2,3–3,1 g/kg de masa libre de grasa [HEL2014].
- **FC máx**: 208 − 0,7 × edad [TAN2001]; zonas por FC de reserva (Karvonen) [KAR1957]. Si hay FC máx medida en test, úsala.

## Reglas

- Toda cifra mostrada al usuario es una **estimación poblacional**; el error individual de las ecuaciones de BMR es grande. Recomienda ajustar con la evolución real del peso (2–4 semanas).
- No des recomendaciones a menores de 18, embarazadas, lactantes ni personas con patologías (renal, diabetes, TCA): muestra aviso y deriva a profesional sanitario.
- Mínimos de seguridad: no propongas ingestas por debajo del BMR estimado ni déficits > 25 % del TDEE sin supervisión profesional (*criterio FOOD OS*, conservador).
- Cada fórmula implementada en código lleva comentario `// Fuente: [ID]` y test con un caso numérico calculado a mano.

## Antialucinaciones

- Usa solo coeficientes de `references/formulas.md`. Si necesitas una ecuación que no está, dilo, busca la fuente primaria y añádela con cita antes de usarla.
- No cites autores, años, DOIs ni PMIDs que no estén en `sources.md` o que no hayas comprobado en esta sesión.
- Distingue evidencia (meta-análisis, posicionamientos) de heurísticas de práctica. Marca las heurísticas como tales.
- Si dos fuentes discrepan, muestra ambas y el rango, no elijas una en silencio.

## Ejemplo

Entrada: hombre, 30 años, 80 kg, 180 cm, PAL 1,6.
- BMR (MSJ) = 10·80 + 6,25·180 − 5·30 + 5 = 800 + 1125 − 150 + 5 = **1780 kcal/día**.
- TDEE ≈ 1780 × 1,6 = **2848 kcal/día** (estimación; ajustar con datos reales).
- Proteína objetivo ≈ 1,6 × 80 = **128 g/día** [MOR2018].

## Compatibilidad

Produce valores que consumen `training-programming` (gasto por sesión), `fitness-assessments` (composición corporal) y `performance-analytics` (tendencias de peso/energía). No define UI ni persistencia (ver `tauri-desktop-engineering`).
