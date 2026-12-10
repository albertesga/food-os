# Fórmulas (unidades: kg, cm, años, kcal/día)

## Metabolismo basal / en reposo

| ID | Fórmula | Fuente |
|---|---|---|
| Mifflin-St Jeor, hombre | `10·peso + 6,25·altura − 5·edad + 5` | [MSJ1990] |
| Mifflin-St Jeor, mujer | `10·peso + 6,25·altura − 5·edad − 161` | [MSJ1990] |
| Katch-McArdle | `370 + 21,6·MLG` (MLG = masa libre de grasa, kg) | Ecuación de práctica derivada de McArdle, Katch & Katch; sin artículo primario único verificado aquí → preferir Cunningham si se requiere cita primaria |
| Cunningham | `500 + 22·MLG` | [CUN1980] |

MLG = peso × (1 − %grasa/100).

## Gasto energético total

`TDEE = BMR × PAL`

Rangos de PAL (estilo de vida) [FAO2004]:
| Categoría | PAL |
|---|---|
| Sedentario o actividad ligera | 1,40–1,69 |
| Activo o moderadamente activo | 1,70–1,99 |
| Vigoroso o muy activo | 2,00–2,40 |

Elección de PAL: usa el punto medio de la categoría (1,55 · 1,85 · 2,20) salvo que haya datos de actividad. Ojo: muchas calculadoras usan los multiplicadores de Harris-Benedict/"actividad moderada = 1,55"; no son la misma escala que FAO. Indica siempre qué escala usas.

Gasto de una actividad: `kcal ≈ MET × peso(kg) × horas` (1 MET ≈ 1 kcal·kg⁻¹·h⁻¹; aproximación estándar del Compendium [AIN2011]). Valores MET: Compendium 2011 [AIN2011] o actualización 2024 [HER2024].

## Objetivos

- Ritmo de pérdida: 0,5–1,0 % del peso/semana [HEL2014].
- La regla estática de 3500 kcal ≈ 0,45 kg sobreestima la pérdida a largo plazo por adaptación dinámica [HAL2011]. Para proyecciones, mostrar rango y recalibrar con datos reales.

## Proteína

| Contexto | Recomendación | Fuente |
|---|---|---|
| Adultos con entrenamiento de fuerza | ~1,6 g/kg/día (meseta 1,62; IC95 superior ~2,2) | [MOR2018] |
| Personas que hacen ejercicio | 1,4–2,0 g/kg/día | [JAG2017] |
| Atletas magros en déficit | 2,3–3,1 g/kg MLG/día | [HEL2014] |

## Objetivos nutricionales de referencia (adultos, población general)

| Magnitud | Valor | Fuente |
|---|---|---|
| Proteína (PRI adultos) | 0,83 g/kg peso/día | [EFSA2012] |
| Hidratos de carbono (intervalo de referencia) | 45–60 % de la energía | [EFSA2010] |
| Grasa total (intervalo de referencia) | 20–35 % de la energía | [EFSA2010] |
| Grasa total (OMS) | ≤30 % de la energía; mínimo 15 % | [WHO2026] |
| Fibra | 25 g/día (adecuada para función intestinal normal) | [EFSA2010] |
| Fruta y verdura | ≥400 g/día combinadas (mayores de 10 años) | [WHO2026] |

Son valores de referencia poblacionales, no prescripciones individuales. El reparto entre fruta y verdura dentro de los 400 g no tiene valor de referencia: lo decide el usuario.

## Energía de los macronutrientes (factores de conversión)

| Componente | kcal/g | Fuente |
|---|---|---|
| Hidratos de carbono (excepto polioles) | 4 | [EU1169-XIV] |
| Proteína | 4 | [EU1169-XIV] |
| Grasa | 9 | [EU1169-XIV] |
| Fibra | 2 | [EU1169-XIV] |
| Alcohol (etanol) | 7 | [EU1169-XIV] |

`% energía de un macro = g × factor / Σ(g × factor)`. Si la suma de kcal de los macros no coincide con el objetivo calórico, se muestra la diferencia; no se ajusta en silencio.

## Composición corporal

- IMC = peso / (altura_m)². Categorías OMS adultos: <18,5 bajo peso; 18,5–24,9 normal; 25–29,9 sobrepeso; ≥30 obesidad. No aplicar a menores ni interpretar como % grasa.
- % grasa por pliegues: ver skill `fitness-assessments` (Jackson-Pollock + Siri).

## Frecuencia cardiaca

- FCmáx estimada = `208 − 0,7·edad` [TAN2001] (error individual ~±10 lpm; preferir FCmáx medida).
- Karvonen: `FC objetivo = FCreposo + %intensidad × (FCmáx − FCreposo)` [KAR1957].

## Rangos de validez (rechazar fuera de rango)

| Variable | Rango aceptado | Nota |
|---|---|---|
| Edad | 18–100 años | Ecuaciones de adultos |
| Peso | 30–300 kg | |
| Altura | 120–230 cm | |
| % grasa | 3–60 % | |
| PAL | 1,40–2,40 | Rango FAO/WHO/UNU [FAO2004] |
| Cintura | 40–200 cm | |
| Energía diaria objetivo | 500–10000 kcal | Solo validación de entrada; no es una recomendación |

*Criterio FOOD OS* para validación de entrada, no un límite científico.
