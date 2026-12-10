# Fase 4 — Constructor interactivo de platos

Estado: implementada. Especificación en `openspec/specs/` (meal-builder, plate-visualization, meal-targets, saved-meals).

- **Pantalla «Platos»** (por defecto con el onboarding completo): biblioteca (buscar, categorías = grupos de la fuente, favoritos, recientes, filtros de estado, fuente y alto en proteína/fibra; «+» o arrastrar), plato y panel nutricional.
- **Cálculo**: todo lo hace el motor de la Fase 3 vía `evaluate_meal` (Rust). La UI solo muestra y redondea. Si un ingrediente no se puede calcular (p. ej., pesado cocinado sin rendimiento) se marca y se conserva el último resultado.
- **Ingredientes**: cantidad (campo, slider, raciones rápidas, unidad g/ml o raciones del registro), estado en que se pesó (crudo/cocinado con rendimiento propio), rol culinario (sugerido por nombre/categoría/grupo USDA y editable), candado y traza del registro.
- **Bloqueo**: un ingrediente bloqueado no cambia de cantidad ni se quita; se guarda con la comida. `adjustable` lista los no bloqueados para el ajuste automático, que Tito decidió dejar para otra fase.
- **Dos visualizaciones**: A = % de la energía de proteína + HC + grasa (4/4/9, UE 1169/2011 anexo XIV) con g y kcal; B = composición por rol principal en % del peso comestible (no de superficie), sin doble conteo.
- **Objetivos de la comida** por ración (kcal, proteína, HC, grasa, fibra, verdura, fruta), obligatorio o preferencia, precarga desde el plan de la Fase 1. Desviaciones en g, kcal (4/4/9 para proteína, HC y grasa; fibra sin kcal para no contarla dos veces) y %. Feedback neutro con margen editable (±5 % por defecto, criterio FOOD OS).
- **Ilustración**: SVG generado por render (sin fotos): contenedor por formato (plato, plato frío, bowl, bowl caliente, ensalada, wrap en corte, sándwich por capas, batido en vaso, tabla libre) y piezas procedimentales por textura y color según el alimento. Determinista y con descripción accesible.
- **Comidas guardadas** (migración 0004): cada guardado = versión inmutable con cantidades, bloqueos, objetivos, resultado completo del motor e instantánea normalizada (nutrientes total/ración/ingrediente y composición). Nombre, notas, preparación, etiquetas, favorito e imagen (≤ 2 MB, JPEG/PNG/WebP, reducida a 1024 px en el equipo) son metadatos editables. Duplicar crea otra comida. No se borran comidas.

- **Primer arranque**: si la base no tiene ningún trabajo de importación, la app importa sola en segundo plano USDA Foundation y SR Legacy (CC0) y la biblioteca avisa mientras tanto. Si falla, no se reintenta; se puede importar a mano en «Base de alimentos». FNDDS sigue siendo manual (decisión de Tito, 2026-12-10).

## Limitaciones
- Sin ajuste automático de cantidades (otra fase).
- La categoría de la biblioteca usa los grupos de la fuente (USDA); los registros sin grupo solo aparecen sin filtrar.
- El rol sugerido es una heurística de presentación; no afecta a los nutrientes.
