# Protocolos y ecuaciones

## Cribado
- **PAR-Q+** [WAR2011]: cuestionario de 7 preguntas generales; cualquier "sí" lleva a preguntas de seguimiento / derivación. Usar la versión oficial vigente (eparmedx.com). No reescribir las preguntas.

## Fuerza
| Ecuación | Fórmula | Fuente |
|---|---|---|
| Epley | `1RM = w · (1 + reps/30)` | [EPL1985] |
| Brzycki | `1RM = w · 36 / (37 − reps)` | [BRZ1993] |

Validez: reps 1–10, serie al fallo o con RIR conocido (si RIR>0, usar reps + RIR como aproximación y marcarlo como tal: *heurística*).

Test de RM directo (protocolo general, ACSM GETP [ACSM2025]): calentamiento progresivo, 3–5 intentos con 3–5 min de descanso. Solo usuarios con experiencia y cribado negativo.

## Composición corporal (pliegues, mm)

Jackson-Pollock 3 pliegues:
- **Hombres** (pecho, abdomen, muslo) [JP1978]: `DC = 1,10938 − 0,0008267·S + 0,0000016·S² − 0,0002574·edad`
- **Mujeres** (tríceps, suprailiaco, muslo) [JPW1980]: `DC = 1,0994921 − 0,0009929·S + 0,0000023·S² − 0,0001392·edad`

Siri [SIR1961]: `%grasa = 495/DC − 450`

Coeficientes transcritos de fuentes secundarias de uso común; verificar contra el artículo original antes de producción (*pendiente*).

## Perímetros
- Cintura/altura (WHtR) = cintura_cm / altura_cm. Valor ≥0,5 asociado a mayor riesgo cardiometabólico en adultos (NICE lo usa desde 2022) [NICE2022]. Indicador, no diagnóstico.

## Cardiorrespiratorio
- **Cooper 12 min** [COO1968]: `VO2max (ml·kg⁻¹·min⁻¹) ≈ (distancia_m − 504,9) / 44,73`. Requiere esfuerzo máximo: solo con cribado negativo.
- **FC en reposo**: al despertar, sentado/tumbado, 1 min, media de 3 días.

## Error y fiabilidad
Registrar siempre: método, condiciones, quién mide. Para decidir si un cambio es real, usar error típico y cambio mínimo detectable (ver `performance-analytics`).
