# onboarding-flow Specification

## Purpose

Guía al usuario en la configuración inicial con un asistente visual por pasos y le permite revisar y editar todo después.

## Requirements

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

### Requirement: Resumen y confirmación
El último paso SHALL mostrar perfil, energía diaria, macros (g, kcal y % de energía), número y horas de comidas, alimentos favoritos, excluidos y bloqueados, y preferencias de cocina, con acceso a editar cada sección antes de confirmar.

#### Scenario: Editar desde el resumen
- **WHEN** el usuario pulsa editar en "Comidas" desde el resumen
- **THEN** vuelve al paso de comidas y al guardar regresa al resumen

### Requirement: Edición posterior
Tras confirmar, el sistema SHALL ofrecer una pantalla de configuración desde la que editar cada sección, con los mismos controles y validaciones.

#### Scenario: Cambiar hora de la cena
- **WHEN** tras completar el onboarding el usuario cambia la cena de 19:00 a 20:30
- **THEN** el cambio persiste tras reiniciar

### Requirement: Aviso no médico
El sistema MUST indicar que FOOD OS no ofrece consejo médico y recomendar un profesional sanitario en caso de embarazo, lactancia, patologías o trastornos de la conducta alimentaria.

#### Scenario: Aviso visible
- **WHEN** el usuario está en el paso de objetivos diarios
- **THEN** ve el aviso de que las cifras son estimaciones y no prescripciones médicas
