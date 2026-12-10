# Design

## Context

Fases 1–9 en `main`. Datos relevantes: `intake_entry` (+ ítems, nutrientes, anulaciones; inmutable), `meal_log` (Fase 7), `plan_entry`, `daily_nutrition_target` (versionado, solo INSERT), `body_measurement` (inmutable con anulación), `meal`/`meal_version`, `food` + `food_nutrient` con fuente y trabajo de importación, listas de compra y lotes de preparación (Fase 8). La analítica de la Fase 9 (`tracking_repo::get_analytics`) ya calcula `DayPoint`, medias, SMA 7, adherencia, frecuencia y variedad por periodo fijo terminando hoy. Los ficheros se eligen con `tauri-plugin-dialog` desde Rust (sin permisos de webview).

## Goals / Non-Goals

Goals: informes semanal y mensual reproducibles; exportación con unidades, estado y procedencia; importación en dos pasos (vista previa → confirmar) que nunca sobrescribe; conectores opcionales de fichero con consentimiento; borrado total; contrato BODY OS. Non-goals: red, credenciales, app iOS, BODY OS real, gráficas en PDF.

## Decisions

### D1. Capas
| Pieza | Capa |
|---|---|
| Ensamblado de informes (medias, desviaciones, rankings, variedad, peso, objetivos) | `domain/reports/` (puro, tests) |
| Filas/serialización CSV y JSON, escritor PDF, maquetación de informes | `domain/export/` (puro, tests) |
| Catálogo de conectores, consentimiento, mapeos Apple Health y BODY OS | `domain/interop/` (puro, tests) |
| Lectores de fichero en streaming (Apple Health XML, BODY OS JSON, producto OFF, etiquetas, exportación FOOD OS) | `import/` |
| Consultas y escritura | `db/reports_repo.rs`, `db/export_repo.rs`, `db/interop_repo.rs` |
| IPC fina (diálogos de fichero, tokens de vista previa) | `commands/reports.rs`, `commands/export.rs`, `commands/interop.rs` |
| Pantallas «Informes», «Exportar / importar», «Datos y privacidad» | `src/features/reports/`, `src/features/data/` |
| Capabilities / CSP | sin cambios |

### D2. Informes sin estado
Se generan bajo demanda; `get_analytics` se refactoriza para aceptar un rango explícito (`analytics_range(conn, from, to)`) y los periodos de la Fase 9 lo llaman. Medias solo sobre días con registro y dato; días incompletos y valores parciales marcados («≥»). Mensual = mes natural; semanal = lunes–domingo (como la Fase 9). Cada informe lleva `generatedAt`, rango, versión de la app y los avisos fijos:
- «Este informe resume tus registros. No es una valoración médica ni diagnostica nada.»
- «Cumplir objetivos de energía o macronutrientes no implica que la dieta sea nutricionalmente adecuada.»
- Peso: «La ingesta de un día no explica una fluctuación concreta del peso» (Fase 9).

Métricas (sin puntuaciones ni etiquetas de bueno/malo):
- Regularidad: por franja, días con registro / días del mes; días completos; días con algún registro.
- Favoritas: comidas más registradas (top 10) con marca de favorita.
- Ingredientes más usados: top 15 por nº de registros y g comestibles totales.
- Variedad: alimentos distintos en el periodo, media semanal (Fase 9) y grupos de la Fase 9 presentes.
- Fruta y verdura: media diaria en g de peso comestible (métricas de la Fase 7/9).
- Plan vs real: `plan_vs_actual` de la Fase 9 sobre el rango (≤ 31 días).
- Peso: nº de medidas, primer y último valor de la serie y de la SMA 7 (performance-analytics, metrics.md «Media móvil simple 7 d»), sin atribución causal.
- Objetivos: versión vigente al inicio y versiones creadas dentro del rango, con método (manual/estimado) y diferencias por métrica.
- Semanal: desviación por día = registrado − objetivo y % (solo con objetivo; provisional si el día está incompleto); registros que faltan = franjas sin registro ni «omitida» y días sin registros; compra = listas creadas, artículos y artículos marcados; preparación = lotes registrados, cantidad preparada (g) y comidas enlazadas.

### D3. Exportación
- Diálogo «Guardar» desde Rust (patrón de `export_shopping_list`). El frontend nunca recibe el contenido completo.
- JSON: `{"schema":"foodos.export.v1","dataset":…,"generatedAt":…,"appVersion":…,"units":{…},"records":[…]}`. Cada valor nutricional lleva `code`, `value`, `unit`, `status`, `basis` (100 g/100 ml); cada alimento `preparationState`, `sourceId`, `sourceFoodId`, `license`, `importJobId`, `createdAt`.
- CSV UTF-8 con cabecera y columna de unidad explícita; alimentos en la plantilla canónica de la Fase 2 (reimportable); conjuntos anidados (comidas, registros) se aplanan a una fila por ingrediente con las columnas de la cabecera repetidas.
- Escritura en streaming (la base de alimentos USDA tiene decenas de miles de filas).
- Registros de ingesta: incluye anulados con `voidedAt` y `replacesId`; nunca se omite historia.
- Copia completa: ZIP (crate `zip` existente) con un JSON por conjunto + `manifest.json` (esquema, versión de migración, recuentos). Medidas corporales incluidas. Antes de exportar datos de salud se muestra: «El fichero contendrá datos de salud sin cifrar».
- PDF: solo informes. Escritor propio (`domain/export/pdf.rs`): PDF 1.4, A4, Helvetica/Helvetica-Bold estándar (sin incrustar), `WinAnsiEncoding` (cubre español), anchos de glifo de las métricas AFM Core14 de Adobe para ajustar texto, tablas y salto de página, pie con página n/m. Caracteres fuera de WinAnsi → «?». Determinista (la fecha de creación es la de generación del informe). Alternativas descartadas: `printpdf`/`genpdf` (dependencia y tamaño), `window.print()` (no genera fichero sin diálogo del sistema ni es testeable).

### D4. Importación en dos pasos
`preview_*` abre el diálogo, analiza sin escribir y devuelve un resumen + `token`; el backend guarda `{token → ruta, tamaño, mtime, opciones o lo ya analizado}` en un estado propio `PreviewStore` (máx. 5, un solo uso, caducan a los 30 min). `confirm_import(token, decisiones)` comprueba que el fichero no cambió (tamaño y mtime) y escribe en una transacción por lote. El análisis no retiene el bloqueo de la BD salvo para consultas de duplicados.
- Vista previa: leídos, válidos, errores (fila, campo, motivo), avisos, duplicados, conflictos, muestra de 20 filas normalizadas (con unidades y estado). Ficheros de alimentos > 50 MB y datasets incluidos: se analizan los primeros 5.000 registros; si el análisis supera 2 min se corta. En ambos casos se indica «vista previa parcial». El análisis de alimentos corre dentro de una transacción que se deshace (`BEGIN … ROLLBACK`) con la misma validación que la importación real.
- Alimentos: reutiliza `import::read` + validación de la Fase 2 con un `Sink` que no escribe; misma lógica de duplicado/conflicto.
- Producto OFF suelto: JSON `{code, product:{…, nutriments:{…}}}` de la API v2 guardado por el usuario; se desempaqueta `product` y se usa `off::draft` (mismo `FIELD_MAP`), licencia ODbL.
- Etiquetas propias: CSV con `name, brand, barcode, preparation_state, serving_g|serving_ml, serving_label` y una columna por nutriente (`protein[g]`) con el valor por ración; se convierte a 100 g/100 ml con la regla de `custom-foods` y se guarda la ración como porción. Fuente: «Etiqueta del usuario».
- Comidas (JSON de FOOD OS): siempre crean comidas nuevas (nunca sustituyen una existente); nombre repetido → sufijo «(importada)». Ingredientes resueltos por `foodId` o (`sourceId`, `sourceFoodId`); sin resolver = error de fila.
- Registros de ingesta (JSON de FOOD OS o CSV `fecha, hora, franja, alimento, cantidad, unidad, estado`): se registran por la ruta de la Fase 9 (`LogInput` con `source=built`, `value_kind=imported`), calculados con el motor y la base local; si el fichero trae totales y difieren > 1 % de lo recalculado, aviso. Duplicado = misma clave externa ya importada. Día con registros existentes: la vista previa lo marca y por defecto **omitir**; el usuario puede elegir «añadir». Nunca se anula ni corrige un registro existente. Los anulados del fichero no se importan.
- Procedencia: tabla `imported_record(job_id, target_kind, target_id, source, external_key)` con `UNIQUE(source, external_key)`.

### D5. Conectores (adaptadores)
`domain/interop/connectors.rs` define cada conector como dato estático:

| Campo | Apple Health (exportación) | BODY OS (fichero) |
|---|---|---|
| Fuente | «Exportar todos los datos de salud» de la app Salud del iPhone (ZIP/XML) | Fichero `bodyos.training.v1` exportado por BODY OS |
| Autenticación | Ninguna (fichero elegido por el usuario) | Ninguna |
| Permisos | Leer el fichero elegido | Leer el fichero elegido |
| Campos | Peso (`HKQuantityTypeIdentifierBodyMass`), cintura (`HKQuantityTypeIdentifierWaistCircumference`), entrenos (`Workout`: tipo, fecha, duración) | Entreno planificado y realizado, clasificación del día, volumen, intensidad |
| Destino | `body_measurement` (+ procedencia); entrenos → sugerencias de etiqueta | `training_suggestion` |
| Nunca importa | Energía activa/basal, alimentación, ningún otro tipo | Gasto estimado |

Estado en BD: `connector_state` (activado, última importación, último error) y `connector_consent` (solo INSERT: concesión/revocación, campos, finalidad, fecha). Todos desactivados por defecto; un conector desactivado rechaza importar (`AppError` de validación). Revocar = desactivar + opción de anular lo importado por ese conector (medidas vía `body_measurement_void`, sugerencias descartadas); nada se borra.

Interfaz común: cada conector es un `ConnectorDef` del catálogo y un tipo de importación (`DataKind`) que pasa por el mismo `parse_path → preview → commit` de `db::data_import_repo`; `preview` y `commit` exigen el conector activado. Un conector de red futuro implementaría otro trait con autenticación; su secreto iría en el Llavero de macOS (ADR 0004), nunca en SQLite ni en logs.

### D6. Apple Health
Investigación (fuentes en ADR 0004):
- HealthKit está disponible en iOS, watchOS, visionOS y iPadOS 17+; en macOS 13+ el framework existe pero **no hay almacén**: `isHealthDataAvailable()` devuelve `false` y no se pueden leer ni escribir datos (Apple, «About the HealthKit framework»; respuesta de DTS en los foros de desarrolladores).
- Apple Watch sincroniza con el almacén del iPhone; desde el Mac no hay vía directa.
- Vía oficial disponible hoy: Salud (iPhone) → perfil → «Exportar todos los datos de salud» → fichero en XML (Guía del usuario del iPhone).
- Integración iOS futura: app compañera iOS con el entitlement de HealthKit y autorización por tipo de dato (`requestAuthorization`), que exporte a FOOD OS por fichero o sincronización local; fuera de alcance.

Lector: streaming con `quick-xml` (MIT) sobre `export.xml` dentro del ZIP (`apple_health_export/export.xml`) o el XML suelto. Solo elementos `Record` de los dos tipos y `Workout`. Apple no publica un esquema del fichero más allá del DTD que incluye su cabecera: el lector es tolerante (ignora lo desconocido) y queda **pendiente de verificar con una exportación real**. Unidades aceptadas: kg, g, lb (× 0,45359237), st (14 lb); cm, m, mm, in (× 2,54), ft (12 in). Fecha: día local de `startDate`. Validación con los rangos de la Fase 9. Clave externa = tipo + `startDate` + valor + `sourceName`. Por defecto se omiten los días que ya tengan una medida manual del mismo tipo (elegible en la vista previa). Entrenos: `HKWorkoutActivityTypeTraditionalStrengthTraining`/`FunctionalStrengthTraining` → fuerza; `Running` → carrera; resto → «otro deporte» con el nombre del tipo; solo sugerencias.

¿Por qué `quick-xml` y no un lector a mano? El fichero puede ocupar varios GB, mezcla elementos con hijos, entidades y CDATA; un lector XML probado reduce el riesgo de leer mal datos de salud. Es pura Rust, sin red.

### D7. BODY OS (`bodyos.training.v1`)
```json
{
  "schema": "bodyos.training.v1",
  "generatedAt": "2027-01-10T08:00:00Z",
  "source": {"app": "BODY OS", "version": "x.y"},
  "days": [{
    "date": "2027-01-11",
    "classification": "rest | low | moderate | high",
    "planned":   [{"id": "s1", "name": "Pierna", "modality": "strength | running | padel | other", "durationS": 3600, "volume": {"sets": 18, "tonnageKg": 7200}, "intensity": {"rpe": 8, "srpeAu": 480}}],
    "completed": [{"id": "s1", "name": "Pierna", "modality": "strength", "completedAt": "2027-01-11T18:30:00Z", "durationS": 3400, "volume": {"sets": 17, "tonnageKg": 6900}, "intensity": {"rpe": 8.5, "srpeAu": 482}}]
  }]
}
```
Validación: fecha ISO, `classification` del enum, RPE 0–10 (sRPE = RPE CR-10 × min, performance-analytics metrics.md, ID FOS2001), números finitos ≥ 0; campos desconocidos ignorados con aviso. Se guarda tal cual (JSON) por día con procedencia. La app **sugiere** etiquetas (strength→fuerza, running→carrera, padel→pádel, `rest` sin sesiones→descanso, other→otro deporte) y el usuario las aplica con `set_day_activities`; las reglas del usuario de la Fase 7 hacen el resto. Ninguna kcal se añade por gasto estimado; volumen e intensidad solo se muestran. Reglas por clasificación (alto/bajo) quedan para cuando exista BODY OS.

### D8. Privacidad y borrado
- Pantalla «Datos y privacidad»: dónde está la BD (ruta local), que no hay red ni IA externa, conectores y consentimientos, exportación completa, revocar y borrar.
- Borrar todo: el usuario escribe «BORRAR»; se rechaza si hay una importación, vista previa o exportación en curso (contador de conexiones auxiliares; no se abren nuevas durante el borrado); se cierra la conexión, se borran `-wal`, `-shm` y después `food-os.sqlite3` (comprobando que no queda ninguno; si algo falla se reabre el fichero, nunca se sigue en memoria), se abre una BD nueva (migraciones) y se vuelve al onboarding. La importación de primer arranque se lanza de nuevo. Se ofrece antes la copia completa.
- No se ofrece borrado parcial de históricos: los triggers de inmutabilidad (Fases 1, 7, 9) lo impiden por diseño; la alternativa es anular (registros, medidas) o borrar todo.
- Las claves de procedencia de Apple Health guardan un resumen FNV del valor y la fuente, no el valor en claro.
- Ningún dato de salud se escribe en logs ni en mensajes de error (los errores de fila citan fila y campo, no el valor de salud).

### D9. Migración `0009_reports_interop`
`data_import_job`, `data_import_issue`, `imported_record`, `connector_state`, `connector_consent` (append-only con triggers), `training_suggestion` (+ `training_suggestion_decision` append-only). Sin cambios en tablas existentes.

## Risks / Trade-offs
- Formato de exportación de Apple Health no documentado formalmente → lector tolerante, tests con fixture sintético, pendiente de fichero real.
- PDF con fuentes estándar sin incrustar: correcto según PDF 1.4 (Core 14), pero sin glifos fuera de WinAnsi (emoji, CJK).
- Vista previa de ficheros de varios GB tarda lo mismo que importarlos (doble lectura); aceptable frente a importar sin validar.
- Borrar todo es irreversible: confirmación escrita y oferta de copia.
- La vista previa de alimentos mantiene abierta una transacción de escritura (que se deshace) mientras analiza: durante ese tiempo (≤ 2 min) otras escrituras esperan. Mitigación: límite de registros en ficheros grandes y en datasets incluidos.
