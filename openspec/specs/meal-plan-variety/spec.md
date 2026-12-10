# meal-plan-variety Specification

## Purpose

Reglas de variedad configurables (favoritas, repeticiones, grupos por día, rotación de proteína, verdura y base de HC) que solo avisan o desempatan, sin anteponerse a las preferencias.

## Requirements

### Requirement: Variedad configurable y no prioritaria
El usuario SHALL poder configurar: repetir favoritas (activado por defecto), máximo de veces que se repite una comida por semana, mínimo de grupos de alimentos (roles culinarios distintos, sin condimento ni «otros») por día, y rotar fuente de proteína, verdura y base de HC. Las reglas de variedad SHALL usarse solo como avisos y como penalización suave al generar; MUST NOT descartar comidas ni anteponerse a preferencias o practicidad.

#### Scenario: Exceso de repetición
- **GIVEN** máximo 3 repeticiones por semana y una comida planificada 4 veces
- **WHEN** se muestra la semana
- **THEN** aparece un aviso de repetición y las entradas no se modifican

#### Scenario: Favorita única
- **GIVEN** rotación de proteína activada y una sola comida candidata para una franja, favorita, con la misma proteína que el día anterior
- **WHEN** se genera la semana
- **THEN** esa comida se propone igualmente, con aviso de rotación
