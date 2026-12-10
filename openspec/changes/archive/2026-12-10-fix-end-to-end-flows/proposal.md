## Why

La revisión final de punta a punta en una ventana real (WebKit) encontró fallos que rompen flujos entre fases:
una ración del registro con cantidad distinta de 1 (p. ej. «100 milliliter» = 90,7 g del aceite de oliva FDC 748608) se resolvía como 0,9 g;
si la app se cierra durante la importación de primer arranque, SR Legacy queda a medias para siempre;
«guardar también como comida» al registrar no era atómico (la comida se guardaba aunque fallase el registro);
el horario por defecto empezaba sin desayuno y no había forma rápida de repartir el día entre comidas;
el selector de grupo repetía nombres (uno por fuente) y el título del planificador salía en «Title Case».

## What Changes

- El motor resuelve una ración del registro como nº × peso en gramos de esa ración, también cuando la ración de la fuente se define para una cantidad distinta de 1 (corrige el código para cumplir la spec).
- La importación de primer arranque se reanuda en el siguiente arranque si se interrumpió por cierre de la app (omitiendo duplicados). Un fallo real sigue sin reintentarse solo.
- Registrar con «guardar también como comida» guarda la comida y el registro en una sola transacción.
- Horario por defecto de 3 comidas: Desayuno, Comida principal y Cena. Nuevo botón «Repartir por igual» que asigna el 100 % del día a partes iguales (editable después).
- Los grupos de la fuente con el mismo nombre se distinguen por su fuente en los selectores.
- El generador puede cargar los objetivos de una comida del plan; los objetivos cargados se redondean (generador y constructor).
- Textos de desarrollo eliminados («siguiente fase», «futuro generador»); «Favoritos y preferidos» en el resumen.
- Título del planificador en minúsculas españolas («Semana del 7 de diciembre»).

Fuera de alcance: cambios de esquema de BD, nuevas dependencias, permisos o CSP. No es un cambio sensible.

## Capabilities

### New Capabilities

### Modified Capabilities
- `nutrition-calculation`: ración de la fuente con cantidad distinta de 1.
- `food-import`: reanudar la importación de primer arranque interrumpida por cierre.
- `intake-logging`: «guardar también como comida» atómico.
- `meal-schedule`: horario por defecto y reparto a partes iguales.
- `meal-generator`: objetivos desde el plan.

## Impact

- `src-tauri/src/domain/engine/quantity.rs`, `src-tauri/src/commands/food_db.rs`, `src-tauri/src/db/{foods_repo,meals_repo,tracking_repo}.rs`.
- Frontend: `MealsStep.tsx`, selectores de grupo (`FoodLibrary.tsx`, `FoodsTab.tsx`), `PlannerPage.tsx`.
- Las comidas ya guardadas conservan su instantánea; solo cambian los cálculos nuevos con raciones de cantidad ≠ 1.
