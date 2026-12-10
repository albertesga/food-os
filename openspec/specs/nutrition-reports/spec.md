# nutrition-reports Specification

## Purpose

Informes semanal y mensual a partir de los registros, el plan y los objetivos, sin conclusiones médicas ni equiparar cumplir objetivos con una dieta adecuada.

## Requirements

### Requirement: Informe mensual de ingesta
El usuario SHALL poder generar un informe de cualquier mes natural con: resumen (días del mes, días con registro, días completos, nº de registros), energía media diaria (kcal), proteína, HC y grasa medias (g), fibra media (g) con cobertura y fruta y verdura medias (g de peso comestible), calculadas solo sobre días con registro.

#### Scenario: Medias solo con días registrados
- **GIVEN** un mes de 30 días con 20 días con registro que suman 40 000 kcal
- **WHEN** se genera el informe
- **THEN** la energía media diaria es 2000 kcal y el resumen indica 20 de 30 días con registro

#### Scenario: Dato parcial
- **GIVEN** un día del mes cuya fibra es parcial (algún alimento sin dato)
- **WHEN** se genera el informe
- **THEN** la fibra media se muestra como «≥» con la cobertura

### Requirement: Informe mensual de hábitos y contexto
El informe mensual SHALL incluir además: regularidad por franja, comidas más registradas (máx. 10) con marca de favorita, ingredientes más usados (máx. 15) con nº de registros y g totales, variedad (alimentos distintos, media semanal y grupos presentes), plan vs real del mes, tendencia de peso si hay medidas y cambios de objetivos nutricionales.

#### Scenario: Sin medidas de peso
- **GIVEN** un mes sin medidas de peso
- **WHEN** se genera el informe
- **THEN** la sección de peso indica «sin medidas» y no muestra ningún valor

#### Scenario: Cambio de objetivos
- **GIVEN** una versión nueva de objetivos creada el día 12 del mes
- **WHEN** se genera el informe
- **THEN** la sección de objetivos muestra la versión vigente el día 1, la del día 12 y la diferencia por métrica

### Requirement: Informe semanal
El usuario SHALL poder generar un informe de una semana (lunes–domingo) con: resumen por día, medias de la semana sobre días con registro, desviación por día frente al objetivo (registrado − objetivo, en unidad y %), registros que faltan (franjas sin registro ni omitidas y días sin registros), comidas más comunes y resumen de compra (listas creadas, artículos, artículos marcados) y de preparación (lotes registrados, cantidad preparada en g y comidas enlazadas).

#### Scenario: Registros que faltan
- **GIVEN** un miércoles con desayuno y comida registrados, cena sin registrar ni omitir
- **WHEN** se genera el informe de esa semana
- **THEN** «Registros que faltan» lista la cena del miércoles

#### Scenario: Desviación sin objetivo
- **GIVEN** un día sin objetivo de fibra
- **WHEN** se genera el informe
- **THEN** la desviación de fibra de ese día se muestra como «sin objetivo», no como 0

#### Scenario: Día incompleto
- **GIVEN** un día con alguna franja sin registrar
- **WHEN** se calcula su desviación
- **THEN** se marca como provisional

### Requirement: Sin conclusiones médicas
Los informes MUST NOT incluir diagnósticos, conclusiones sobre enfermedades, puntuaciones de salud ni etiquetas de carencia, y SHALL mostrar siempre: «Este informe resume tus registros. No es una valoración médica ni diagnostica nada.» y «Cumplir objetivos de energía o macronutrientes no implica que la dieta sea nutricionalmente adecuada.» La adherencia SHALL mostrarse como días dentro de tolerancia, nunca como adecuación.

#### Scenario: Adherencia completa
- **GIVEN** un mes con todos los días dentro de la tolerancia de energía y macros
- **WHEN** se genera el informe
- **THEN** el informe muestra la adherencia y el aviso de que no implica adecuación, sin ningún texto de valoración positiva de la dieta

### Requirement: Informes reproducibles
Los informes SHALL generarse a partir de los registros inmutables y sus instantáneas, sin recalcular valores pasados con la base de alimentos actual, e incluir fecha de generación, rango y versión de la app.

#### Scenario: Cambio en un alimento
- **GIVEN** un informe de enero generado
- **WHEN** se corrige un alimento usado en enero y se vuelve a generar
- **THEN** los totales del informe no cambian
