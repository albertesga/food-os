# nutrition-analytics Specification

## Purpose

Analítica histórica de lo registrado por periodos: medias semanales y mensuales, tendencias, frecuencia, comidas más registradas, variedad y adherencia por objetivo.

## Requirements

### Requirement: Periodos y medias
La analítica SHALL admitir los periodos 7 días, 30 días, 90 días, 6 meses, 1 año y todo. SHALL mostrar el historial diario, medias semanales (lunes–domingo) y mensuales calculadas solo sobre días con registro, indicando cuántos días tienen registro y cuántos están incompletos.

#### Scenario: Media semanal
- **GIVEN** una semana con 5 días registrados de 2000 kcal y 2 días sin registro
- **WHEN** se muestra la media semanal
- **THEN** es 2000 kcal sobre 5 días y se indican 2 días sin registro

### Requirement: Tendencias, frecuencia, favoritas y variedad
La analítica SHALL mostrar la tendencia con media móvil simple de 7 valores disponibles (performance-analytics, metrics.md), la frecuencia de registros por franja, las comidas guardadas más registradas y el nº de alimentos distintos por semana. Todas las gráficas SHALL usar solo valores registrados.

#### Scenario: Media móvil
- **GIVEN** energía registrada de 7 días: 1800, 2000, 2200, 1900, 2100, 2000, 2000 kcal
- **WHEN** se calcula la tendencia del 7.º día
- **THEN** vale 2000 kcal

### Requirement: Adherencia por objetivo
La adherencia SHALL calcularse por objetivo como días con valor dentro de ± tolerancia (ajuste de la Fase 7) / días con registro completo, sin combinar objetivos en una cifra única.

#### Scenario: Adherencia de energía
- **GIVEN** tolerancia 10 %, objetivo 2000 kcal y 4 días completos con 1950, 2300, 2050 y 1700 kcal
- **WHEN** se calcula la adherencia de energía
- **THEN** es 2 de 4 días (50 %)
