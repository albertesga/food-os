# micronutrient-tracking Specification

## Purpose

Seguimiento de micronutrientes con cobertura (n de m alimentos con dato), totales parciales como mínimos, datos ausentes explícitos y sin inferir carencias.

## Requirements

### Requirement: Micronutrientes con cobertura
Para fibra, calcio, hierro, magnesio, potasio, zinc, selenio, yodo, vitaminas A, C, D, E, K y grupo B, el día SHALL mostrar el total con su estado y cuántos alimentos tienen dato (n de m). Un nutriente sin dato en algún alimento SHALL mostrarse «parcial, al menos X»; sin dato en ninguno, «sin dato»; MUST NOT mostrarse como 0.

#### Scenario: Vitamina D parcial
- **GIVEN** 4 alimentos registrados y solo 1 con vitamina D (2 µg)
- **WHEN** se muestran los micronutrientes
- **THEN** la vitamina D aparece «parcial, al menos 2 µg (1 de 4 alimentos con dato)»

### Requirement: Sin inferir carencias
El sistema MUST NOT etiquetar un nutriente como deficiente ni insuficiente. El % del objetivo SHALL mostrarse solo si el usuario fijó ese objetivo; si el total es parcial SHALL mostrarse como «≥ X %».

#### Scenario: Parcial bajo objetivo
- **GIVEN** objetivo de hierro 8 mg y total parcial de 3 mg
- **WHEN** se muestra
- **THEN** se ve «≥ 38 %» con aviso de datos incompletos y ninguna etiqueta de carencia
