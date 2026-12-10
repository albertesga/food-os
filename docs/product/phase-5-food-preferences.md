# Fase 5 — Preferencias alimentarias y filtros dietéticos

Estado: implementada. Especificación en `openspec/specs/` (food-preferences, strict-exclusions, dietary-restrictions, food-substitutions, preparation-preferences, food-availability, preference-learning, preference-manager, meal-builder).

- **Pantalla «Preferencias alimentarias»**: Alimentos (búsqueda, categorías, filtros por estado guardado, mostrar/ocultar bloqueados, selección múltiple y edición masiva atómica), Categorías y marcas, Exclusiones, Despensa, Preparación y Aprendizaje. Todo lo que el sistema aplica se puede cambiar a mano.
- **Niveles blandos**: Favorito, Preferido, Neutral, No me gusta (códigos `love/like/neutral/dislike` de la Fase 1). Ámbitos: alimento, alimento + estado de preparación (pollo sí, pollo frito no), marca, grupo de la fuente, categoría y estilo de preparación. Gana el más específico y se indica qué regla decidió. La estrella de la base de alimentos es «Favorito».
- **Exclusiones estrictas**: alergia e intolerancia (Fase 1; la intolerancia puede marcarse estricta), restricción médica, religiosa/ética (incluye el patrón dietético), exclusión personal («Excluido») y temporal con fecha de fin. Ámbitos: alimento, categoría, grupo, marca, estilo, alérgeno y origen. Mandan sobre cualquier preferencia y el backend rechaza guardar un plato que las viole. El aprendizaje nunca las toca.
- **Registros importados sin alérgenos** (decisión de Tito, 2026-12-10, opción A): con alergias, patrón o exclusiones por alérgeno/origen, un registro sin revisar queda bloqueado hasta que el usuario revise su origen y alérgenos. Revisión masiva con propuesta prerrellenada (concepto vinculado + mapeo fijo de grupos USDA) que el usuario confirma.
- **Sustituciones**: candidatos permitidos y comparables, ordenados por similitud del perfil por 100 g (proteína, HC, grasa, fibra, energía; nunca el nombre), preferencia, grupo, disponibilidad y, si el usuario los introdujo, precio (€/kg) y tiempo. Cada alternativa muestra el desglose y las consecuencias calculadas por el motor de la Fase 3 a la misma cantidad y a igual energía; el usuario elige la cantidad.
- **Preparación y textura**: preferencia por estilo (crudo, cocinado, plancha, hervido y asado se aplican a registros en ese estado; horneado, vapor, frío y templado no tienen dato en los registros y se guardan), complejidad máxima y texturas.
- **Despensa y disponibilidad**: siempre en casa, normalmente, comprar cuando haga falta, temporalmente no disponible (no es exclusión); despensa con cantidad y nota. Se priorizan en el ranking.
- **Aprendizaje** (activable): eventos locales de comidas guardadas, repetidas (duplicar), «no me gustó», alimentos quitados y sustituidos. Reglas deterministas proponen sugerencias que el usuario acepta o rechaza; se puede borrar el historial.
- **Constructor**: biblioteca ordenada por preferencia y disponibilidad, bloqueados ocultos (o visibles y deshabilitados), insignias, «Sustituir» por ingrediente, aviso en ingredientes hoy excluidos (las versiones guardadas no cambian), «No me gustó» en Mis comidas.
- **Migración 0005**: `food_exclusion` → `exclusion_rule` (personal), `food_favorite` → `food_preference = love` sin pisar valoraciones; tablas nuevas de reglas, revisión, atributos, disponibilidad, despensa, preparación y aprendizaje.

## Generador de comidas (Fase 6)
Implementado en la Fase 6 (`phase-6-meal-generator.md`). Nota original:
El módulo `domain::preferences` (`evaluate`, `filter_candidates`, `rank_candidates`, `rank_substitutes`) y `db::preferences_repo::load_context` están listos para que el generador los use. Falta: el propio generador (elección de ingredientes por rol/comida), el ajuste de cantidades hacia objetivos y su UI. Los estilos sin dato (horneado, vapor, frío, templado), la complejidad y las texturas solo podrán aplicarse cuando el generador tenga recetas o métodos asociados.

## Limitaciones
- Las alternativas se buscan entre un máximo de 400 candidatos prefiltrados en SQL (mismo grupo, preferidos, despensa o perfil cercano).
- La similitud y los pesos del ranking son criterio de ordenación de FOOD OS, no una recomendación científica.
- Sin probar en ventana Tauri real.
