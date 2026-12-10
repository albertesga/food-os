# Design

## Contexto

- Fase 1: `food_preference` (love/like/neutral/dislike), `food_exclusion` (solo `personal`), `food_allergy` (alérgeno UE o alimento), `food_intolerance` (con gravedad, solo aviso), `dietary_pattern`, `cooking_preference` (+ métodos y equipamiento). Regla única `domain::foods::evaluate_food`.
- Fase 2: `food` ampliada (kind, preparation_state, brand, food_group_id, concept_id…), `food_favorite` (estrella). Los registros importados se insertan con `origin = 'unknown'` y sin `food_allergen`.
- Fase 3: motor `calculate_meal` puro. Fase 4: constructor, `evaluate_meal`/`save_meal`, comidas inmutables. Hoy no consulta restricciones.

## Capas

| Pieza | Capa |
|---|---|
| Resolución de preferencias, exclusiones, ranking, sustituciones, reglas de aprendizaje | `domain/preferences/` (Rust puro, sin `tauri`, sin BD) |
| Tablas nuevas, migración de datos, carga del contexto de preferencias | `db/preferences_repo.rs` + `migrations/0005_food_preferences.sql` |
| Comandos IPC | `commands/preferences.rs` |
| Gestor de preferencias, insignias y sustituir en el constructor | `src/features/preferences/`, `src/features/meal-builder/` |
| Capabilities / CSP | sin cambios (los comandos propios no necesitan permisos nuevos) |

## Decisiones

### D1. Niveles y ámbitos (preferencias blandas)
- Niveles UI → códigos BD: Favorito=`love`, Preferido=`like`, Neutral=`neutral`, No me gusta=`dislike`. «Excluido» no es un nivel blando: crea una exclusión estricta de tipo `personal` (como ya hacía la Fase 1).
- Ámbito alimento: se sigue usando `food_preference` (sin perder filas). Nueva tabla `preference_rule(scope, scope_value, preparation, level)` para `food_preparation` (alimento + estilo), `category`, `food_group`, `brand`, `preparation`.
- Resolución (más específica gana): alimento+estilo → alimento → concepto vinculado (`concept_id`) → marca → grupo → categoría → estilo de preparación → neutral. Se devuelve también qué regla decidió (explicable).
- `food_favorite` (Fase 2) se migra a `food_preference = 'love'` solo donde no haya valoración (si había una valoración explícita, prevalece y la estrella no se conserva); la estrella de la base de alimentos pasa a escribir esa preferencia. La tabla se elimina tras migrar (no es histórico).

### D2. Exclusiones estrictas
- Tipos: `allergy`, `intolerance`, `medical`, `religious_ethical`, `personal`, `temporary` (`ends_on` obligatorio; vencida = inactiva, no se borra). Quitar una exclusión es una acción manual del usuario y borra la regla (no es histórico de comidas ni de valores nutricionales).
- Las alergias siguen en `food_allergy` y el patrón en `dietary_pattern` (onboarding intacto). Intolerancias: columna nueva `strict` (0 = aviso como en Fase 1; 1 = bloqueo).
- Nueva tabla `exclusion_rule(id, kind, scope, scope_value, note, ends_on, created_at)` para medical/religious_ethical/personal/temporary con ámbitos alimento, categoría, grupo, marca, estilo de preparación, alérgeno y origen. `food_exclusion` se migra a `exclusion_rule(personal, food)` y se elimina.
- `evaluate_food` se amplía (misma firma conceptual: una sola regla) y devuelve `strict_blocks` con tipo y motivo. Estricta siempre gana: un alimento con exclusión estricta nunca aparece como candidato, ni aunque tenga «Favorito».
- Aplicación en backend: `evaluate_meal` marca violaciones; `save_meal` y la añadidura desde la biblioteca las rechazan con `AppError::validation`. Las comidas guardadas antes no se modifican; al abrirlas se avisa.

### D3. Registros sin alérgenos/origen conocidos — **decidido: opción A (Tito, 2026-12-10)**
Efectivos = propios ∪ concepto vinculado ∪ revisión del usuario (`food_restriction_review(food_id, origin, allergens_json, reviewed_at)`). Sugerencia para revisar (prerrellenada, el usuario confirma): concepto vinculado + mapeo fijo de grupos USDA a origen (p. ej., «Finfish and Shellfish Products» → pescado/marisco, «Dairy and Egg Products» → lácteo/huevo). La sugerencia por grupo solo puede **añadir** bloqueos, nunca quitarlos.
- **Opción A (elegida)**: si el usuario tiene alergias o patrón que dependan de esos datos, un registro sin revisar queda bloqueado («sin datos de alérgenos verificados») hasta que lo revise. Revisión masiva en el gestor. Usuarios sin alergias ni patrón no se ven afectados.
- **Opción B**: se permite con aviso destacado y solo se bloquea lo sospechoso por grupo. Menos fricción, pero no garantiza «las exclusiones estrictas nunca se violan».

### D4. Sustituciones
- Candidatos: registros con energía, proteína, HC y grasa conocidos, del mismo grupo de la fuente o rol sugerido, más favoritos/preferidos y despensa; máx. 400, prefiltrados en SQL. Se descartan los bloqueados por D2/D3.
- Similitud nutricional (criterio FOOD OS, no recomendación científica): distancia entre perfiles por 100 g de proteína, HC, grasa y fibra (g) y energía (kcal/10), normalizada a 0–1. Ningún nombre interviene.
- Puntuación = 0,40 similitud + 0,20 preferencia + 0,15 grupo + 0,15 disponibilidad + 0,05 precio + 0,05 tiempo; componentes sin dato (precio o tiempo no introducidos) se omiten y los pesos se renormalizan. Se devuelve el desglose.
- Consecuencias: el motor calcula el plato con la alternativa a los mismos gramos y, aparte, a los gramos que igualan la energía del original. Se muestran Δ energía, proteína, HC, grasa, fibra, % de macros y rol. Aplicar requiere elegir explícitamente una de las dos cantidades.
- Precio (€/kg) y tiempo de preparación (min) por alimento: atributos opcionales del usuario en `food_user_attribute`.

### D5. Preparación y textura
`preparation_preference(style, level)` con los 9 estilos del prompt; los que coinciden con `preparation_state` (crudo, cocinado, plancha, hervido, asado) filtran registros; horneado, vapor, frío y templado no tienen dato en los registros: se guardan para el generador y frío/templado se usan para ordenar formatos de plato. `prep_settings(max_complexity: simple|moderate|elaborate, textures_json)`. El tiempo máximo sigue en `cooking_preference` (Fase 1).

### D6. Disponibilidad y despensa
`food_availability(food_id, status: always|usually|buy_when_needed|unavailable)` y `pantry_item(food_id, quantity_g?, note?)`. «No disponible» no es exclusión: el alimento se puede añadir a mano con aviso, pero no se propone y ofrece sustitutos.

### D7. Aprendizaje
- `learning_settings(enabled)` (por defecto activado, desactivable; desactivado no registra eventos ni sugiere). `preference_event` solo INSERT. Se puede borrar el historial de eventos desde el gestor.
- Reglas deterministas (umbrales FOOD OS, editables en código): alimento en ≥3 comidas guardadas distintas → sugerir «Preferido»; quitado ≥3 veces en 30 días sin usarse en comidas guardadas → sugerir «No me gusta»; A sustituido por B ≥2 veces → sugerir «Preferido» para B; 2 comidas «no me gustó» con el mismo alimento → sugerir «No me gusta».
- `preference_suggestion(status: pending|accepted|rejected)`; nunca se sugiere sobre alimentos con exclusión estricta ni se crean exclusiones. Solo aceptar aplica el cambio.

### D8. Generador (futuro)
`domain::preferences::{PreferenceContext, evaluate, filter_candidates, rank_candidates, substitutions}` reciben datos ya cargados; el generador solo tendrá que construir el contexto con `db::preferences_repo::load_context` y llamar a estas funciones. Falta: el propio generador, su selección de cantidades (optimizador) y su UI.

## Riesgos
- Bloqueo masivo con la opción A para usuarios con alergias: mitigado con revisión masiva y sugerencia prerrellenada.
- Rendimiento con ~500k registros: la evaluación se hace sobre la página de búsqueda o el conjunto de candidatos, no sobre toda la base.
- Datos de salud: solo locales; no se registran en logs.
