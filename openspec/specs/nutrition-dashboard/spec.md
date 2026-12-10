# nutrition-dashboard Specification

## Purpose

Panel del día: objetivos, registrado, estimado y planificado por separado, comidas, distribución de macros y grupos de alimentos independientes, con días y totales incompletos marcados.

## Requirements

### Requirement: Panel de hoy
El panel SHALL mostrar para hoy el objetivo de energía vigente y, para energía, proteína, HC, grasa, fibra, fruta y verdura: objetivo (si existe), consumido, estimado, importado, registrado (consumido + estimado + importado), planificado pendiente y progreso (registrado / objetivo × 100, sin tope), cada uno por separado. SHALL mostrar las comidas completadas, omitidas y próximas. SHALL actualizarse al registrar sin recargar.

#### Scenario: Progreso
- **GIVEN** objetivo de proteína 140 g y 70 g registrados
- **WHEN** se abre el panel
- **THEN** la proteína muestra 50 % y el resto de objetivos se muestran por separado

#### Scenario: Sin objetivo
- **GIVEN** sin objetivo de fibra
- **WHEN** se abre el panel
- **THEN** la fibra muestra el consumido y «sin objetivo», sin porcentaje

### Requirement: Distribución de macros y grupos por separado
El panel SHALL mostrar la distribución de macros (% de energía de HC, proteína y grasa con g y kcal) y, en otra gráfica, gramos de peso comestible por grupo: verdura, fruta, cereales integrales, legumbres/mixtos, fuentes de proteína y grasas añadidas. Los alimentos sin marca de integral SHALL contarse como «sin clasificar». MUST NOT mostrarse una puntuación única de salud.

#### Scenario: Integral sin clasificar
- **GIVEN** un registro con 100 g de un cereal sin marca de integral
- **WHEN** se muestran los grupos
- **THEN** cereales integrales no suma esos 100 g y se indica 100 g de cereal sin clasificar

### Requirement: Datos incompletos
Un día con franjas sin registrar ni omitir SHALL marcarse incompleto y su restante como provisional. Un total con nutrientes sin dato SHALL mostrarse como parcial.

#### Scenario: Cena pendiente
- **GIVEN** la cena sin registrar
- **WHEN** se muestra el día
- **THEN** el día aparece incompleto y el restante provisional
