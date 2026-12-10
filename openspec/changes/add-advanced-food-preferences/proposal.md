# Proposal

## Why

La Fase 5 (prompt 5 de Tito, 2026-12-10) pide que el usuario controle por completo qué ingredientes pueden usar el constructor de platos y el futuro generador de comidas. La Fase 1 dejó preferencias por alimento (encanta/gusta/neutral/no gusta/excluir), alergias, intolerancias, patrón dietético y preferencias de cocina, pero: solo a nivel de alimento del catálogo, sin exclusiones estrictas tipadas ni temporales, sin despensa ni sustituciones, y **el constructor de la Fase 4 ignora todas las restricciones**. Además, los registros importados de USDA (los que tienen nutrientes y se usan en el constructor) no traen alérgenos ni origen, así que hoy una alergia no se puede garantizar sobre ellos.

## What Changes

- **Niveles de preferencia** (Favorito, Preferido, Neutral, No me gusta, Excluido) a nivel de alimento, alimento + estilo de preparación (p. ej., pollo «Preferido» y pollo frito «No me gusta»), categoría, grupo de la fuente, marca y estilo de preparación. Regla de resolución: gana la más específica. Reutiliza `food_preference` de la Fase 1 (códigos `love/like/neutral/dislike`); el favorito con estrella de la Fase 2 (`food_favorite`) se unifica con «Favorito» migrando sus filas sin pisar valoraciones explícitas.
- **Exclusiones estrictas tipadas**: alergia (tabla de la Fase 1), intolerancia (Fase 1; nueva opción «estricta»: si no, sigue siendo aviso), restricción médica indicada por el usuario, restricción religiosa/ética (incluye el patrón dietético de la Fase 1), exclusión personal (la «excluir» de la Fase 1, migrada) y exclusión temporal con fecha de fin. Ámbitos: alimento, categoría, grupo, marca, estilo de preparación, alérgeno y origen. Se aplican siempre antes que cualquier preferencia blanda y **el backend rechaza** añadir o guardar un ingrediente que las viole.
- **Alérgenos y origen de registros importados**: los efectivos son los propios ∪ los del concepto vinculado ∪ los revisados por el usuario. Un registro sin datos revisados se trata según la decisión pendiente (ver design, D3; recomendado: bloqueado para usuarios con alergias/patrón hasta que el usuario lo revise, con revisión masiva y propuesta prerrellenada).
- **Sustituciones**: para un ingrediente excluido, no disponible o elegido por el usuario, lista de alternativas permitidas ordenadas por similitud nutricional (perfil por 100 g de energía, proteína, HC, grasa y fibra), preferencias, grupo/rol, precio y tiempo de preparación (si el usuario los ha introducido) y disponibilidad. Cada alternativa muestra el desglose de la puntuación y las **consecuencias nutricionales calculadas por el motor de la Fase 3** sobre el plato (mismos gramos y, como opción explícita, gramos para igualar energía). Nunca se asume equivalencia por nombre ni se cambian cantidades sin que el usuario lo elija.
- **Preparación y textura**: preferencias por estilo (crudo, cocinado, plancha, horneado, al vapor, hervido, asado, frío, templado), complejidad máxima de preparación y texturas preferidas.
- **Despensa y disponibilidad**: siempre en casa, normalmente disponible, comprar cuando haga falta, temporalmente no disponible; lista de despensa con cantidad opcional. El ranking prioriza lo que hay en casa.
- **Aprendizaje de preferencias** (activable/desactivable): registra comidas guardadas, repetidas, alimentos quitados, sustituidos y comidas marcadas «no me gustó»; genera **sugerencias** que el usuario acepta o rechaza. Nunca toca exclusiones estrictas ni cambia nada sin confirmación.
- **Gestor de preferencias** (pantalla nueva «Preferencias»): búsqueda, categorías, filtros, favoritos, exclusiones, despensa, preparación, sugerencias y edición masiva.
- **Constructor (Fase 4)**: biblioteca con insignias (favorito, despensa, no me gusta), bloqueados ocultos por defecto (o visibles y deshabilitados con motivo), orden por preferencia y disponibilidad, botón «Sustituir» por ingrediente, aviso en comidas guardadas que hoy violan una exclusión (el histórico no se modifica).
- **Módulo reutilizable para el generador**: `domain/preferences` (evaluación, filtrado y ranking puros) que el generador de una fase futura usará tal cual.
- **Migración 0005** y comandos IPC nuevos.

**Sensible** según la política: migración de BD y datos de salud (alergias, restricciones médicas). No añade dependencias, capabilities ni cambia CSP. Más de 8 tareas.

## Fuera de alcance

- **Generador de comidas**: no existe aún; solo se deja el módulo de filtrado/ranking y se documenta qué falta para integrarlo.
- Ajuste automático de cantidades (optimizador), plan diario/semanal, lista de la compra, adherencia (otras fases).
- Precios o tiempos de preparación de fuentes externas: solo los que introduzca el usuario.
- Detección automática de alérgenos a partir de nombres o ingredientes de etiqueta.
- Diagnóstico médico: la app registra lo que el usuario indica y recomienda consultar a un profesional.
- Builds o pruebas en Windows/Linux: solo macOS.
