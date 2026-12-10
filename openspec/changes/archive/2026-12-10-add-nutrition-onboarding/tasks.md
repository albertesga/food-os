# Tasks

## 1. Esqueleto

- [x] 1.1 Crear proyecto Tauri 2 + React + TS + Vite + Tailwind, CSP estricta y capability mínima; verificar con `cargo build` y `npm run build`
- [x] 1.2 Añadir scripts `lint`, `typecheck`, `test` y que `scripts/check.sh` los ejecute; verificar con `scripts/check.sh`

## 2. Base de datos

- [x] 2.1 Migrador con `PRAGMA user_version` y migración 0001 (esquema del onboarding); test: BD en memoria migra dos veces sin error y conserva datos
- [x] 2.2 Migración 0002 con el catálogo inicial de alimentos y alérgenos; test: 13 categorías presentes, sin valores nutricionales
- [x] 2.3 Repositorios de perfil, objetivos (versionados), comidas, preferencias, restricciones y cocina; tests de ida y vuelta y de no sobrescritura de versiones

## 3. Dominio

- [x] 3.1 Validación de perfil, conversión de unidades; tests con los escenarios de `user-profile`
- [x] 3.2 BMR/TDEE, ajuste por objetivo, propuesta de macros, % energía; tests con casos calculados a mano de `nutrition-targets`
- [x] 3.3 Reparto por comidas y regla de alimentos permitidos; tests de `meal-schedule` y `dietary-restrictions`

## 4. Comandos IPC

- [x] 4.1 Comandos del onboarding con `AppError` serializable y registro en `generate_handler!`; tests de comandos sobre BD en memoria

## 5. Frontend

- [x] 5.1 Componentes base (estilo shadcn/ui), cliente IPC tipado, Zod, TanStack Query, shell del wizard con progreso persistente; test Vitest con mockIPC
- [x] 5.2 Pasos perfil, objetivos y objetivos diarios (estimación explicada, sliders, aviso no médico); tests de validación y del aviso de desajuste de kcal
- [x] 5.3 Paso de comidas con drag-and-drop y reparto; test de límite 2–6 y de "sin asignar"
- [x] 5.4 Explorador de alimentos (búsqueda, categorías, multiselección, bloqueos) y paso de restricciones; test de bloqueo por alergia
- [x] 5.5 Paso de cocina, resumen editable, confirmación y pantalla de configuración posterior; test de edición desde el resumen

## 6. Cierre

- [x] 6.1 README (cómo ejecutar, arquitectura, datos) y documentación de la fase en `docs/product/phase-1-onboarding.md`
- [x] 6.2 Revisión con subagentes `tauri-security-reviewer` y `science-reviewer`; resolver hallazgos
- [x] 6.3 Verificar con scripts/check.sh en verde
