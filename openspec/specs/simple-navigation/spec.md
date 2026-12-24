# simple-navigation Specification

## Purpose

Define la navegación principal, reducida a los destinos del recorrido diario, y dónde quedan las herramientas avanzadas.

## Requirements

### Requirement: Cinco destinos
La navegación principal SHALL mostrar solo Hoy, Recetas, Semana, Compra, Progreso y Más. «Más» SHALL dar acceso a constructor, generador, planificador avanzado, preparación, alimentos, preferencias, informes, seguimiento detallado, perfil y datos.

#### Scenario: Herramienta avanzada
- **GIVEN** el usuario en «Hoy»
- **WHEN** abre «Más» y pulsa «Constructor de platos»
- **THEN** ve el constructor y un enlace para volver a «Más»

### Requirement: Hoy dice el siguiente paso
La pantalla «Hoy» SHALL mostrar las comidas del día con foto, la energía y los macros registrados frente al objetivo y una única acción principal: crear la semana si no hay plan, cocinar la siguiente comida pendiente si lo hay.

#### Scenario: Sin plan
- **GIVEN** el onboarding completado y ninguna comida planificada esta semana
- **WHEN** se abre la app
- **THEN** la acción principal es «Crear mi semana»

#### Scenario: Registrar en un clic
- **GIVEN** una comida planificada hoy
- **WHEN** el usuario pulsa «Me lo he comido»
- **THEN** la comida queda registrada en el histórico y la energía del día se actualiza
