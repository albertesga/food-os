# Proposal

## Why

La Fase 7 (prompt 7 de Tito, 2026-12-10) pide organizar las comidas guardadas y generadas en un plan diario y semanal: calendario, asignación por franjas, comparación con objetivos, variedad configurable, resumen semanal, días de entrenamiento y plantillas. Hoy existen el horario y los objetivos por comida (Fase 1), las comidas guardadas con versiones inmutables (Fase 4), el motor (Fase 3) y el generador (Fase 6), pero nada las coloca en fechas ni separa lo planificado de lo consumido.

## What Changes

- **Plan (futuro, editable)**: entradas por fecha y franja del horario que apuntan a una **versión inmutable** de una comida guardada, con raciones, hora y orden. Se pueden mover, reordenar, copiar a otro día, duplicar, intercambiar y quitar mientras no estén completadas.
- **Registro consumido (histórico, inmutable)**: marcar una entrada como completada crea una fila en `meal_log` que copia fecha, franja, versión y raciones. La BD impide modificar o borrar el registro y la entrada completada; deshacer = anulación añadida, nunca borrado. Editar una comida crea una versión nueva y no cambia ni registros ni entradas; las entradas futuras muestran «hay versión nueva» con acción explícita para actualizar.
- **Calendario**: vistas día, semana y mes. Cada día muestra las franjas configuradas con nombre, hora, composición (rol culinario por peso comestible), kcal, proteína, HC, grasa, fibra y estado (planificada, completada, omitida).
- **Asignación**: arrastrar comidas guardadas a franjas (HTML5 drag and drop, más alternativa con botones/teclado), reordenar, copiar, duplicar, intercambiar, guardar un día recurrente (aplicar una plantilla de día a ciertos días de la semana durante N semanas) y repetir una plantilla semanal.
- **Reparto diario**: por día, energía, macros, fibra, raciones de fruta (con tamaño de ración que define el usuario) y gramos de verdura planificados frente al objetivo diario vigente; suma de objetivos por franja frente al objetivo diario; resalta falta o exceso según una tolerancia configurable. No obliga a que las comidas tengan objetivos iguales.
- **Variedad configurable** (todo opcional, desactivado por defecto salvo repetir favoritas): repetir favoritas, máximo de repeticiones por semana, mínimo de grupos de alimentos por día, rotar proteína, verdura y base de HC. Solo avisa o desempata; nunca descarta comidas por variedad ni se antepone a preferencias y practicidad.
- **Resumen semanal**: totales diarios, medias semanales, cobertura por nutriente (días dentro de tolerancia), comidas planificadas, alimentos repetidos y esfuerzo de preparación estimado (con los minutos que el usuario dio en la Fase 5; si faltan, «parcial»). Aviso fijo: la media semanal no compensa todos los desequilibrios diarios.
- **Días de entrenamiento**: etiquetas por día (fuerza, pádel, carrera, descanso, otro deporte). Solo cambian objetivos si el usuario configuró una regla por etiqueta (Δ kcal y/o Δ g de HC); sin regla, nada cambia. Las etiquetas pueden elegir plantilla al generar la semana.
- **Plantillas**: de día (general, laborable, entrenamiento, descanso) y de semana. Crear desde un día/semana del plan o desde cero, aplicar a fechas, y **generar semana**: rellena solo franjas vacías con plantillas por tipo de día y, si faltan, con comidas guardadas elegidas de forma determinista (cercanía al objetivo de la franja, favoritas, variedad configurada, sin alimentos bloqueados por la Fase 5). Siempre vista previa; nada se escribe sin «Aplicar». Para una franja sin comida adecuada, botón «Generar con el optimizador» (Fase 6) que crea una comida guardada al confirmar y la asigna.
- Comandos IPC del planificador y pantalla «Planificador».

**Sensible** según la política: añade la migración `0006_meal_planner` y guarda registros de lo consumido (datos de salud, solo en local). Más de 8 tareas. No añade dependencias, capabilities, permisos ni cambios de CSP.

## Fuera de alcance

- Fase 8 y siguientes (adherencia y analítica de progreso, lista de la compra, etc.).
- Registrar comidas no planificadas o con cantidades distintas a la versión (comida libre): solo se completa una entrada del plan con sus raciones; se deja preparado el modelo.
- Ajustes automáticos de calorías o macros por entrenamiento sin regla del usuario.
- Recurrencia infinita: las repeticiones se materializan en fechas concretas (máx. 12 semanas por operación).
- Exportación, sincronización o notificaciones.
- Builds o pruebas en Windows/Linux: solo macOS.
