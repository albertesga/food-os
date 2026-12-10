# Proposal

## Why

La Fase 3 (prompt 3 de Tito, 2026-12-10) pide el motor de cálculo nutricional de FOOD OS: determinista, independiente de la interfaz y del constructor de platos, y sin IA. La Fase 2 dejó los registros de composición (valores por 100 g de porción comestible, estado de preparación, procedencia, valor ausente ≠ 0, tablas de rendimiento y retención) y la Fase 1 los objetivos diarios y la estimación de energía. Falta lo que convierte cantidades en nutrientes y los compara con objetivos.

## What Changes

- **Cálculo por ingrediente** (`domain/engine/`, Rust puro): `nutriente = valor por 100 g × gramos comestibles / 100` para energía, proteína, HC, azúcares, grasa, saturada, fibra, sodio y todos los micronutrientes del registro. Resuelve unidades (g, kg, mg, ml solo si la base es por 100 ml, raciones del registro), porción comestible (peso en compra × % comestible), peso escurrido (de la etiqueta), rendimiento de cocción y factores de retención, crudo ↔ cocinado. El rendimiento se aplica **como máximo una vez** y la retención solo al calcular un alimento cocinado desde un registro crudo. Cada resultado lleva la traza: registro (ID, fuente, ID en la fuente), pasos y factores aplicados.
- **Cálculo de comida**: varios ingredientes, totales por ingrediente y de la comida, por ración y total, con número de raciones configurable.
- **Distribución energética de macros** con convención declarada (Reglamento UE 1169/2011 anexo XIV: 4/4/9). El denominador se etiqueta "energía de proteína + HC + grasa". Se conserva la energía declarada por la fuente y se muestra la diferencia con su explicación (fibra, alcohol, factores específicos de la fuente, HC totales vs disponibles), sin forzar nada.
- **Composición del plato** por rol culinario primario (o pesos de reparto editables), medida en **peso comestible (g)**, con denominador explícito y cantidad sin clasificar. Separada de los % de macros.
- **Nutrición diaria**: agrega comidas registradas, compara con objetivos (objetivo, consumido, restante, % alcanzado). Una comida no registrada **no cuenta como 0**: el día queda incompleto. Registrado, estimado y planificado se suman por separado.
- **Reparto de objetivos por comida**: igual, por porcentaje, gramos fijos por comida, tipos de comida y valores manuales. Compara la suma con el objetivo diario y señala discrepancias sin reajustar.
- **Generación de objetivos**: registro trazable de la estimación existente (ecuación, entradas, supuestos, incertidumbre) con sobrescritura manual. Sin déficits agresivos (se reutilizan los límites de la Fase 1) y sin usar el IMC.
- **Acceso a datos**: cargador `db` que construye la entrada del motor a partir de un registro de alimento (nutrientes, raciones, % comestible, rendimientos y retenciones de su fuente, rol culinario). Comandos IPC finos: `calculate_meal`, `summarize_day`, `distribute_meal_targets`, `generate_targets`.
- **Tests** con casos de referencia de registros reales de USDA SR Legacy (CC0, incluidos en `data/usda/`) y cálculos a mano documentados.
- **Documentación**: `docs/product/phase-3-nutrition-engine.md` y referencia de convenciones en `fitness-science/references/nutrition-engine.md`.

No es sensible según la política: sin migraciones, sin capabilities/CSP, sin dependencias nuevas, sin almacenamiento ni exportación de datos de salud (no persiste nada). Se pausa solo por tamaño (>8 tareas).

## Fuera de alcance

- Constructor de platos, UI de cálculo y gráficas (Fase 4+). No hay pantallas nuevas en esta fase.
- Persistencia de comidas, registros diarios o planes (fases posteriores). El motor recibe las comidas como entrada.
- Cargar tablas publicadas de rendimientos o retenciones (p. ej., USDA Retention Factors): el motor las usa si existen en `cooking_yield` / `nutrient_retention_factor`, o si el usuario introduce su propio rendimiento medido. No se inventan.
- Densidades (ml ↔ g para alimentos con base por 100 g): sin fuente, se rechaza con error claro.
- Conversiones imperiales (solo en la UI, según CLAUDE.md).
- Otras convenciones energéticas (p. ej., factores Atwater específicos de USDA): la estructura las admite, pero solo se implementa la UE.
- Cualquier IA o servicio remoto.
