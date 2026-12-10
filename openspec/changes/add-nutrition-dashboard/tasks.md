# Tasks

## 1. Documentación
- [ ] 1.1 `docs/product/phase-9-nutrition-dashboard.md`, estado en CLAUDE.md

## 2. Datos
- [ ] 2.1 Migración `0008_nutrition_tracking.sql` (ingesta, ítems, nutrientes, anulaciones, notas, medidas, integral) con triggers; tests de inmutabilidad

## 3. Dominio (`domain/tracking/`)
- [ ] 3.1 Registro: modelo, validaciones y diff plan↔real por ingrediente; tests
- [ ] 3.2 Día: consumido/estimado/importado/planificado, grupos e integral, micronutrientes con cobertura, completitud; tests
- [ ] 3.3 Analítica: periodos, medias semanales/mensuales, SMA 7, frecuencia, favoritas, variedad, adherencia; tests
- [ ] 3.4 Medidas corporales: validación, serie diaria y SMA 7; tests

## 4. Repositorio e IPC
- [ ] 4.1 `db/tracking_repo.rs`: registrar (plan/guardada/construida/alimento), corregir, anular, notas, enlace con `meal_log` (y `complete_entry` de la Fase 7 vía este camino); tests
- [ ] 4.2 Consultas de día, periodo, plan vs real, medidas y marca integral; tests
- [ ] 4.3 `commands/tracking.rs` + `lib.rs` + `src/lib/tracking.ts` (tipos y Zod)

## 5. Interfaz (`src/features/dashboard/`)
- [ ] 5.1 Panel de hoy: objetivos, consumido/estimado/planificado, comidas, macros y grupos
- [ ] 5.2 Registro: desde plan (ajustar, sustituir, añadir, quitar), comida guardada, construida, alimento suelto, corregir, omitir, notas
- [ ] 5.3 Historial y analítica (periodos, gráficas Recharts), micronutrientes y plan vs real
- [ ] 5.4 Medidas corporales con gráfica y aviso
- [ ] 5.5 Tests Vitest + mockIPC

## 6. Verificación
- [ ] 6.1 Revisión con `tauri-security-reviewer` y `science-reviewer`
- [ ] 6.2 Verificar con scripts/check.sh en verde
