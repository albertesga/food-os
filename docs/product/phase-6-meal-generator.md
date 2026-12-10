# Fase 6 — Generador automático de comidas (optimización matemática)

Estado: implementada. Especificación en `openspec/specs/` (meal-generator, meal-optimization, meal-builder). Solver: ADR 0003.

- **Sin IA**: las cantidades salen de un modelo MILP (`domain/generator/`); los valores nutricionales, del motor de la Fase 3. Cada solución se recalcula con el motor y, si no coincide con el modelo (tolerancia 1e-3 + 1e-6 relativo) o un obligatorio queda fuera del margen, se marca «sin solución fiable».
- **Modelo**: gramos por ingrediente (continua, en el estado del registro) y uso (binaria). Coeficientes por gramo calculados por el motor. Objetivo = Σ peso × desviación relativa (por debajo y por encima por separado) + penalizaciones de preferencia, nº de ingredientes, tiempo, coste, cantidad excesiva, disponibilidad y variedad.
- **Niveles**: obligatorio (dentro de ±margen, 5 % por defecto), preferido, opcional (peso × 0,25). Pesos por modo: equilibrado, alta proteína, alta fibra, presupuesto, mínimo de ingredientes, usar despensa y personalizado. Son criterio de FOOD OS, no recomendación científica; por defecto energía y proteína pesan más.
- **Restricciones duras**: alergias y exclusiones estrictas de la Fase 5 se filtran antes del modelo (nunca son variables, no se pueden relajar). Mínimos/máximos del usuario, bloqueados, máximo de ingredientes, estructura por roles, tiempo y coste máximos (si el usuario introdujo tiempos y precios).
- **Factibilidad**: estados óptima, factible (sin optimalidad probada), imposible y sin solución fiable. Comprobaciones previas deterministas (mín > máx, bloqueados excluidos, sin candidatos por rol, cotas inalcanzables) y modelo elástico que dice qué restricciones chocan y cuánto falta o sobra.
- **Alternativas**: hasta 5 (configurable), distintas en al menos N ingredientes no bloqueados mediante cortes de «no repetir combinación».
- **Candidatos**: los que elige el usuario o, si no elige, un conjunto de hasta 40 con preferidos, despensa y disponibles (ranking de la Fase 5, cubriendo roles). Un candidato sin dato para una métrica con objetivo se descarta con motivo; si está bloqueado, no hay solución fiable.
- **Cantidades por defecto por rol** (criterio FOOD OS): grasa añadida 3–40 g, condimento 2–30 g, verdura 30–500 g, fruta 30–400 g, HC/proteína/legumbre 20–400 g; umbral de cantidad excesiva por rol.
- **«Optimizar esta comida»** (constructor): optimizar resto, reducir/aumentar/sustituir un ingrediente (±10 % por defecto), añadir fibra (+5 g por defecto, con alimentos opcionales), aumentar proteína (+10 g por defecto), reducir energía (−15 % por defecto, obligatorio) o cambiar el reparto de macros. Los valores por defecto son criterio de FOOD OS y el usuario puede indicar otros. Vista previa con antes/después; nada cambia sin «Aplicar». Solo se ajustan ingredientes en gramos; raciones y ml quedan fijos.
- **Pantalla «Generador»** con «Enviar al constructor» para editar y guardar.
- IPC: `generate_meals`, `optimize_meal` (`src/lib/generator.ts`). El solver corre fuera del bloqueo de la BD, un cálculo a la vez y con un presupuesto total de 30 s por petición.

## Limitaciones
- Sin datos de equipamiento ni de métodos por registro: no hay restricciones de equipamiento. Los estilos sin dato (horneado, vapor…) siguen sin aplicarse.
- Tiempo y coste solo con lo que introdujo el usuario; si falta, se indica «sin dato» o «parcial».
- El rol culinario es heurístico (nombre/categoría/grupo) y editable; afecta a estructura y a gramos de verdura/fruta, no a nutrientes.
- Sin probar en ventana Tauri real.
