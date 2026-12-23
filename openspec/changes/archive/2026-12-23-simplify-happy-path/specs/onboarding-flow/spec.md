## MODIFIED Requirements

### Requirement: Asistente por pasos
El sistema SHALL ofrecer en el primer arranque un inicio rápido de 4 pantallas (objetivo, sobre ti, qué no comes, tus comidas) con indicador de progreso, navegación adelante/atrás y validación por pantalla. Al terminar SHALL guardar perfil, objetivos, restricciones, objetivos diarios estimados, horario y preferencias de cocina con las mismas validaciones que el asistente completo, que queda disponible en «Más › Perfil» para editar cada sección.

#### Scenario: Primer arranque
- **WHEN** el usuario abre la app sin onboarding completado
- **THEN** ve la pantalla 1 de 4 con las opciones de objetivo

#### Scenario: Objetivo estimado visible
- **GIVEN** las pantallas anteriores completas
- **WHEN** llega a la última pantalla
- **THEN** ve la energía diaria estimada en kcal, los macros en g y el aviso de que es una estimación y no una prescripción médica

### Requirement: Progreso persistente
Cada pantalla validada MUST guardar sus datos al avanzar, de modo que al reiniciar la app el usuario los encuentre rellenos.

#### Scenario: Reinicio a mitad
- **WHEN** el usuario completa las 2 primeras pantallas y cierra la app
- **THEN** al abrirla sus datos siguen rellenos
