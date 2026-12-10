# Tasks

## 1. Documentación
- [x] 1.1 ADR 0004 (integraciones, Apple Health, BODY OS, credenciales, PDF propio), `docs/product/phase-10-reports-interop.md`, estado en CLAUDE.md

## 2. Datos
- [x] 2.1 Migración `0009_reports_interop.sql` (trabajos e incidencias de importación, procedencia, conectores, consentimientos, sugerencias de entreno) con triggers append-only; tests

## 3. Informes
- [x] 3.1 Refactor de `get_analytics` a rango explícito; `domain/reports/` mensual y semanal (regularidad, favoritas, ingredientes, variedad, desviaciones, faltantes, peso, objetivos); tests
- [x] 3.2 `db/reports_repo.rs` (incluye compra y preparación de la semana) + comandos; tests

## 4. Exportación
- [x] 4.1 `domain/export/`: filas CSV/JSON con unidades, estado y procedencia para cada conjunto; tests
- [x] 4.2 Escritor PDF propio (Helvetica, WinAnsi, tablas, saltos de página) y maquetación de informes; tests
- [x] 4.3 `db/export_repo.rs` en streaming + copia completa ZIP + comandos con diálogo; tests

## 5. Importación
- [x] 5.1 Vista previa (tokens en estado, comprobación de fichero) para importadores de alimentos existentes; tests
- [x] 5.2 Producto OFF suelto, etiquetas por ración, comidas e ingesta desde exportación FOOD OS / CSV; tests

## 6. Conectores y privacidad
- [x] 6.1 `domain/interop/`: catálogo de conectores (fuente, autenticación, permisos, campos, procedencia), consentimiento; contrato BODY OS y mapeos; tests
- [x] 6.2 Lector Apple Health en streaming (`quick-xml`, ZIP/XML), conversión de unidades, sugerencias de entreno; tests con fixture sintético
- [x] 6.3 `db/interop_repo.rs` + comandos: activar/revocar, vista previa/importación, sugerencias, borrar todo; tests

## 7. Interfaz
- [x] 7.1 `src/lib/` tipos y Zod; pantalla «Informes» (semanal/mensual, exportar)
- [x] 7.2 «Exportar / importar» con vista previa y decisiones; sugerencias de etiqueta de día en «Datos y privacidad › Conectores» (se aplican al planificador)
- [x] 7.3 «Datos y privacidad» (conectores, consentimiento, copia, borrar); tests Vitest + mockIPC

## 8. Verificación
- [x] 8.1 Revisión con `tauri-security-reviewer` y `science-reviewer`
- [x] 8.2 Verificar con scripts/check.sh en verde
