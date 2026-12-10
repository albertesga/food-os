# Fase 1 — Onboarding nutricional

Estado: implementada (cambio OpenSpec `add-nutrition-onboarding`, archivado). Fecha: 2026-12-10.

## Qué hace

Asistente de 8 pasos con progreso persistente (al reiniciar continúa en el mismo paso):

1. **Perfil**: apodo, edad, sexo opcional, altura, peso, peso objetivo y cintura opcionales, actividad (categorías FAO/OMS/UNU), día a día, ocupación, días de entrenamiento y si incluye fuerza, objetivo de peso. Unidades kg/lb y cm/in (se guarda siempre kg y cm).
2. **Objetivos**: uno principal y varios secundarios.
3. **Objetivos diarios**: energía, proteína, HC, grasa, fibra, verdura, fruta y micronutrientes opcionales. Estimación opcional, explicada y editable. Distribución de macros (g, kcal, % energía) con aviso si los gramos no cuadran con las kcal; nunca se corrige sola.
4. **Comidas**: 2–6, nombre, hora, tipo, orden por arrastre (también con teclado), % del día y valores manuales; muestra lo no asignado.
5. **Restricciones**: 14 alérgenos UE + alergia a alimentos concretos (estrictas), intolerancias con gravedad (aviso), patrón dietético.
6. **Alimentos**: explorador con búsqueda sin tildes, 13 categorías, multiselección y 5 valoraciones. Alimentos bloqueados por alergia no pueden marcarse como favoritos.
7. **Cocina**: tiempo máximo, métodos, equipamiento, batch cooking, frío/caliente, presupuesto, ingredientes por comida, repetir comidas.
8. **Resumen**: todas las secciones con "Editar"; tras confirmar, es la pantalla de configuración desde la que se edita todo.

## Cálculos (Rust, `src-tauri/src/domain/nutrition.rs`)

| Qué | Cómo | Fuente |
|---|---|---|
| BMR | Mifflin-St Jeor; sin sexo → rango entre ambas ecuaciones | MSJ1990 |
| TDEE | BMR × PAL, punto medio de la categoría (1,55 · 1,85 · 2,20) | FAO2004 |
| Ajuste | Perder: −10 % (0–25 %), nunca < BMR. Ganar: +5 % (0–10 %) | criterio FOOD OS |
| Proteína | 1,6 g/kg si fuerza ≥2 días/sem (MOR2018) u objetivo músculo/rendimiento (JAG2017); si no 0,83 g/kg (EFSA2012) | ver fuentes |
| Grasa / HC / fibra | 30 % energía; HC = resto / 4; 25 g fibra; aviso si HC fuera de 45–60 % | EFSA2010, WHO2026 |
| % energía | 4 / 4 / 9 kcal/g | EU1169-XIV |

Fuentes completas: `.claude/skills/fitness-science/references/`. Todo se presenta como estimación, no como prescripción médica.

## Datos

- SQLite local con `rusqlite` (ADR 0001). Migraciones `0001_onboarding.sql` (esquema) y `0002_food_catalog.sql` (137 alimentos genéricos).
- Tablas: `user_profile`, `onboarding_state`, `nutrition_goal`, `daily_nutrition_target` (versionada: solo INSERT, triggers impiden UPDATE/DELETE), `micronutrient_target`, `meal_schedule`, `meal_target`, `food`, `food_allergen`, `food_preference`, `food_exclusion`, `food_allergy`, `food_intolerance`, `dietary_pattern`, `cooking_preference`, `cooking_method`, `kitchen_equipment`.
- El catálogo **no tiene valores nutricionales**: llegarán de una base de composición real en otra fase. Alérgenos marcados: los evidentes del alimento genérico (p. ej. las pasas pueden llevar sulfitos según el producto; no se marcan). La UI recuerda leer la etiqueta.
- Regla única de alimentos permitidos: `domain::foods::evaluate_food` (alergia → bloqueo estricto; patrón → no compatible; exclusión personal; intolerancia → aviso). Las recomendaciones futuras deben usarla.

## Tests

- Rust: 43 tests (`cargo test`): dominio, migraciones, persistencia en disco, historial inmutable, flujo completo con BD en memoria.
- Frontend: Vitest + `mockIPC` (13 tests): primer arranque, reanudar, validación de edad, conversión lb→kg, edición desde el resumen, aviso de kcal, límites de comidas, bloqueo por alergia, búsqueda sin tildes.

## Limitaciones conocidas

- Imágenes de alimentos = emojis del sistema (se ven distinto en cada SO). Fotos con licencia: fase futura.
- No probado en una ventana real de Tauri en este entorno (sin escritorio); sí compilado y revisado en navegador con IPC simulado. Conviene un `npm run tauri dev` en el Mac para validar la CSP (estilos inline de Recharts/Radix).
