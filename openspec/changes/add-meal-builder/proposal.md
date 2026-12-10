# Proposal

## Why

La Fase 4 (prompt 4 de Tito, 2026-12-10) pide la experiencia central de FOOD OS: el **constructor interactivo de platos**. El usuario monta un plato ingrediente a ingrediente (no elige recetas), ve en tiempo real la nutrición y la composición, fija objetivos para esa comida y guarda el plato para reutilizarlo. Las fases 1–3 dejaron los objetivos y el plan de comidas, la base de composición (USDA en `data/usda/`) y el motor de cálculo determinista (`calculate_meal`). Falta la pantalla, la comparación con objetivos de la comida y la persistencia de comidas con su instantánea nutricional.

## What Changes

- **Pantalla «Constructor de platos»** con tres zonas:
  - **Izquierda, biblioteca de alimentos**: búsqueda (reutiliza `search_foods`), categorías, favoritos, recientes (alimentos usados en comidas guardadas) y filtros (estado de preparación, fuente, filtros nutricionales de la Fase 2). Añadir por clic («+» rápido con ración del registro o 100 g) o **arrastrando** al plato (`@dnd-kit/core`, ya instalado).
  - **Centro, plato**: ilustración grande generada dinámicamente (SVG) a partir de los ingredientes; lista de ingredientes agrupados por rol culinario con cantidad, ración, estado, rol y candado.
  - **Derecha, panel nutricional**: energía, proteína, HC, grasa y fibra; **distribución de macros** (% de energía, g y kcal) y, separada, **composición por grupo** (g y % de peso comestible, con explicación de la medida); comparación con objetivos.
- **Formatos de plato**: ensalada, bowl, plato convencional, bowl caliente, plato frío, wrap, sándwich, batido y composición libre. Son estructuras de presentación: cambian la ilustración, no el cálculo.
- **Cantidades**: campo numérico, slider, botones de ración rápida (raciones del registro y múltiplos), unidad (g o ración del registro; el motor convierte), estado en que se pesó (crudo/cocinado si el registro lo permite), y **candado**. Cada cambio recalcula vía IPC (sin cálculo en la UI) y actualiza totales, %, composición, ilustración y desviaciones.
- **Ingredientes bloqueados**: el candado fija ingrediente y cantidad; la UI impide editarlo o quitarlo y el modelo lo guarda (`locked`). El dominio expone qué ingredientes son ajustables para que cualquier ajuste automático futuro respete los bloqueados.
- **Modo objetivo**: objetivos de la comida (kcal, proteína, HC, grasa, fibra, g de verdura, g de fruta), cada uno **obligatorio** o **preferencia**; se pueden precargar desde una comida del plan (Fase 1). Desviaciones en g, kcal y % calculadas en Rust (`evaluate_meal`).
- **Feedback neutro**: «por debajo / dentro del margen / por encima / sin dato» con cifras, sin rojo/verde ni juicios de saludable/no saludable. El margen es un criterio FOOD OS editable (por defecto ±5 %), no una recomendación científica.
- **Guardar comidas** (migración 0004): guardar, favorito, duplicar, renombrar, notas, preparación, nº de raciones, etiquetas e imagen. Cada guardado crea una **versión inmutable** con cantidades originales e **instantánea nutricional** recalculada por el backend con el motor; nunca se sobrescribe.
- **Modelo de datos**: Meal, MealIngredient, MealIngredientQuantity, MealTarget, MealNutrientSnapshot, MealGroupComposition, MealFavorite, MealTag (más MealVersion y MealImage, necesarios para histórico e imagen).
- **Comandos IPC**: `evaluate_meal`, `save_meal`, `list_meals`, `get_meal`, `duplicate_meal`, `rename_meal`, `update_meal_details`, `set_meal_favorite`, `set_meal_tags`, `set_meal_image`, `list_recent_foods`.

**Sensible** según la política: añade una migración de BD. No toca capabilities, CSP (la imagen se muestra como `data:`, ya permitido) ni añade dependencias. Más de 8 tareas.

## Fuera de alcance

- **Ajuste automático de cantidades** hacia los objetivos (optimizador): solo se deja el candado y la regla de qué es ajustable. Pendiente de confirmar con Tito si entra aquí o en otra fase.
- Plan diario/semanal, registro de lo comido y adherencia (fases posteriores).
- Fotografía de alimentos con licencia (no hay en el repo): se usa ilustración generada.
- Densidades ml↔g, tablas de rendimiento/retención y otras limitaciones del motor de la Fase 3.
- Exportar/compartir comidas, sincronización, IA o red.
- Builds o pruebas en Windows/Linux: solo macOS.
