# Fase 7 — Planificador diario y semanal

Estado: implementada. Especificación en `openspec/specs/` (meal-plan-calendar, consumed-meal-log, meal-plan-allocation, meal-plan-variety, meal-plan-summary, training-day-rules, meal-plan-templates). Migración `0006_meal_planner`.

- **Plan y consumido separados**: `plan_entry` (futuro, editable) apunta a una **versión inmutable** de una comida guardada (Fase 4) con raciones, hora y orden. Completar crea una fila en `meal_log`, que la BD no deja modificar ni borrar; deshacer añade `meal_log_void`. Una entrada completada queda bloqueada por trigger.
- **Versiones**: editar una comida crea una versión nueva; las entradas no cambian solas (decisión de Tito, 2026-12-10). Las planificadas muestran «hay versión nueva» con «Usar vN» (una) o «en todas las planificadas desde aquí».
- **Franjas**: el horario de la Fase 1 se reemplaza entero al guardarse, así que el plan guarda la posición de la franja y copia nombre y hora. Entradas de franjas que ya no existen se muestran aparte.
- **Valores**: siempre de la instantánea de la versión (motor Fase 3) × raciones; un dato ausente o parcial no cuenta como 0. Composición por rol en peso comestible.
- **Objetivo del día**: versión de `daily_nutrition_target` vigente al final de ese día; para días futuros, la actual. Estado «falta / en rango / exceso» con tolerancia configurable (10 % por defecto, criterio de FOOD OS). Suma de objetivos por franja frente al diario, sin forzar objetivos iguales.
- **Fruta en raciones** solo si el usuario define g por ración: las referencias del repo no traen un tamaño de ración.
- **Entrenamiento**: etiquetas por día (fuerza, pádel, carrera, descanso, otro). Sin regla del usuario no cambia nada; con regla (Δ kcal, Δ g HC) se ajusta solo el objetivo de comparación del día, eligiendo la de mayor Δ de energía (no se suman).
- **Variedad** (opcional): repetir favoritas, máximo de repeticiones semanales, mínimo de grupos por día, rotar proteína/verdura/base de HC. Solo avisos y penalizaciones suaves al generar.
- **Plantillas** de día (general, laborable, entrenamiento, descanso) y de semana; desde el plan o vía IPC. Aplicar a una fecha, día recurrente (días de la semana × N semanas) o semana × N (máx. 12). Por defecto solo franjas vacías; «reemplazar» nunca toca completadas. Al aplicar se fija la última versión.
- **Generar semana**: vista previa determinista; rellena solo franjas vacías con la plantilla del tipo de día y luego con comidas guardadas permitidas por la Fase 5 (puntuación: cercanía a kcal y proteína de la franja, favorita, variedad; pesos en `domain/planner/generate.rs`, criterio de FOOD OS). Franja sin candidata: botón del optimizador (Fase 6) con los objetivos de la franja; al guardar la comida nueva en el constructor se asigna a esa franja.
- **Resumen semanal**: totales por día, medias sobre días con plan, cobertura (días en rango/falta/exceso), comidas planificadas/completadas/omitidas, alimentos repetidos y esfuerzo estimado con los minutos de preparación de la Fase 5 (parcial si faltan). Aviso fijo: la media semanal no compensa todos los desequilibrios diarios.
- Arrastrar y soltar con `@dnd-kit` (ya era dependencia), con alternativas por botón: elegir comida y «+», subir/bajar, intercambiar, copiar a fecha, duplicar, raciones, omitir, completar/deshacer.

## Limitaciones
- No hay registro de comidas no planificadas ni con cantidades distintas a la versión (comida libre): pendiente de fases posteriores.
- El objetivo vigente por fecha compara `created_at` (UTC) con el final del día como UTC: aproximado en zonas horarias lejanas.
- Sin probar en ventana Tauri real.
