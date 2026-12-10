# Tasks

## 1. Documentación
- [x] 1.1 `docs/product/phase-7-meal-planner.md`, tabla de fases y CLAUDE.md

## 2. Datos
- [x] 2.1 Migración `0006_meal_planner.sql` (plan, registro inmutable, anulaciones, días/etiquetas, plantillas, ajustes) con triggers; tests de inmutabilidad y bloqueo de completadas

## 3. Dominio (`domain/planner/`)
- [x] 3.1 Modelo, validaciones (fechas, franjas, raciones, ajustes) y reglas de entrenamiento; tests
- [x] 3.2 Totales por entrada y día desde la instantánea (escalado, parciales), comparación con objetivos y suma de objetivos por franja; tests
- [x] 3.3 Variedad (principales por rol, repeticiones, grupos/día) y resumen semanal (medias, cobertura, repetidos, esfuerzo); tests
- [x] 3.4 Generar semana determinista (plantillas por tipo de día + comidas guardadas puntuadas, exclusiones Fase 5); tests

## 4. Repositorio e IPC
- [x] 4.1 `db/planner_repo.rs`: CRUD de entradas (asignar, mover, reordenar, copiar, duplicar, intercambiar, omitir, quitar, actualizar versión), completar/deshacer, días y etiquetas, ajustes; tests con BD en memoria
- [x] 4.2 Plantillas (crear desde plan o desde cero, aplicar, recurrente, semanal ×N) y vista previa/aplicar de generar semana; tests
- [x] 4.3 `commands/planner.rs` + registro en `lib.rs` + `src/lib/planner.ts` (tipos y Zod)

## 5. Interfaz (`src/features/planner/`)
- [x] 5.1 Pantalla «Planificador»: vistas día/semana/mes, tarjetas de entrada, estados, etiquetas de entrenamiento
- [x] 5.2 Biblioteca de comidas con arrastrar y soltar + alternativas con botones (mover, copiar, duplicar, intercambiar, raciones, versión nueva, completar/deshacer)
- [x] 5.3 Reparto diario y resumen semanal con avisos
- [x] 5.4 Plantillas, generar semana (vista previa, optimizador por franja) y ajustes (variedad, reglas de entrenamiento, tolerancia, ración de fruta)
- [x] 5.5 Tests Vitest + mockIPC del planificador

## 6. Verificación
- [x] 6.1 Revisión con `tauri-security-reviewer` (sin fórmulas científicas nuevas: `science-reviewer` no aplica)
- [x] 6.2 Verificar con scripts/check.sh en verde
