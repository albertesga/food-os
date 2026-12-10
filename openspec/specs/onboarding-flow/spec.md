# onboarding-flow Specification

## Purpose

Guía al usuario en la configuración inicial con un asistente visual por pasos y le permite revisar y editar todo después.

## Requirements

### Requirement: Asistente por pasos
El sistema SHALL mostrar el onboarding en pasos (perfil, objetivos, objetivos diarios, comidas, restricciones, alimentos, cocina, resumen; restricciones antes de alimentos para que el explorador ya muestre los bloqueos) con indicador de progreso, navegación adelante/atrás y validación por paso.

#### Scenario: Primer arranque
- **WHEN** el usuario abre la app sin onboarding completado
- **THEN** ve el paso 1 de 8 con el indicador de progreso

### Requirement: Progreso persistente
Cada paso validado MUST guardarse al avanzar, de modo que al reiniciar la app el usuario continúe donde lo dejó.

#### Scenario: Reinicio a mitad
- **WHEN** el usuario completa 3 pasos y cierra la app
- **THEN** al abrirla continúa en el paso 4 con los datos anteriores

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
