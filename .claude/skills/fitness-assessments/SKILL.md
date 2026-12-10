---
name: fitness-assessments
description: "Protocolos de evaluación física para FOOD OS. Úsala al diseñar, implementar o interpretar tests: cribado previo PAR-Q+, antropometría (peso, perímetros, cintura/altura, pliegues cutáneos con Jackson-Pollock y Siri), estimación de 1RM (Epley, Brzycki) y tests de RM, test de Cooper de 12 min y VO2max estimado, FC en reposo; o al definir cómo se registra y repite una evaluación y qué fiabilidad tiene."
when_to_use: "Ejemplos: 'añade un test de 1RM estimado', 'calcula el % de grasa con 3 pliegues', 'implementa el cuestionario PAR-Q+', 'cómo interpreto el test de Cooper', 'cada cuánto repetir las mediciones'."
---

# Fitness assessments

Protocolos estandarizados, fórmulas y reglas de seguridad para evaluar al usuario. Protocolos y ecuaciones en `references/protocols.md`; fuentes en `references/sources.md`.

## Flujo de trabajo

1. **Cribado primero**: antes de cualquier test de esfuerzo (RM, Cooper) el usuario completa el PAR-Q+ [WAR2011]. Si alguna respuesta es "sí", la app no propone tests máximos y recomienda consultar a un profesional.
2. **Elegir test** según objetivo y riesgo: preferir submáximos (e1RM por repeticiones, RM con RIR ≥1) frente a máximos en principiantes.
3. **Estandarizar**: misma hora, condiciones, calentamiento y equipo en cada repetición. Registrar estas condiciones con el resultado.
4. **Calcular** con las ecuaciones de `protocols.md`, dentro de su rango de validez.
5. **Interpretar** con prudencia: dar el valor, su error típico conocido si existe, y la tendencia frente a mediciones previas (ver `performance-analytics`). No clasificar con baremos sin fuente.

## Reglas

- Estimación de 1RM solo con series de ≤10 repeticiones; por encima, el error crece mucho (*práctica habitual*; Brzycki es inválida con ≥37 reps por construcción).
- Pliegues: solo si el usuario indica medición con plicómetro; registrar quién mide (auto/profesional). Fiabilidad baja en automedición.
- IMC y cintura/altura son indicadores de riesgo poblacional, no diagnóstico.
- Repetición: antropometría cada 2–4 semanas; tests de fuerza al final de cada mesociclo; Cooper cada 6–8 semanas (*criterio FOOD OS*).
- Nunca registrar ni exportar respuestas del PAR-Q+ fuera del dispositivo.

## Antialucinaciones

- No inventes baremos ("excelente/bueno/malo") ni percentiles: solo si la tabla y su fuente están en `references/`.
- Usa los coeficientes exactos de `protocols.md`. Si un protocolo no está (p. ej. YMCA, Rockport), dilo y busca la fuente primaria antes de implementarlo.
- Distingue PAR-Q (1994) de PAR-Q+ (versión actualizada): FOOD OS usa PAR-Q+; descarga el formulario oficial vigente de eparmedx.com y respeta sus condiciones de uso.

## Ejemplo

Usuario levanta 100 kg × 5 reps.
- Epley: 100 × (1 + 5/30) = **116,7 kg**
- Brzycki: 100 × 36 / (37 − 5) = **112,5 kg**
Mostrar: "1RM estimado ≈ 112–117 kg (dos ecuaciones; estimación, no medida)". Guardar ambas y el método.

Hombre 35 años, pliegues pecho 12 + abdomen 20 + muslo 15 = 47 mm:
- DC = 1,10938 − 0,0008267·47 + 0,0000016·47² − 0,0002574·35 = 1,10938 − 0,038855 + 0,003534 − 0,009009 ≈ **1,06505**
- % grasa (Siri) = 495/1,06505 − 450 ≈ **14,8 %**

## Compatibilidad

Entrega 1RM/e1RM a `training-programming`, composición corporal a `fitness-science` (MLG para Katch-McArdle/Cunningham) y series temporales a `performance-analytics`. Persistencia e IPC: `tauri-desktop-engineering`.
