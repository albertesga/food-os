# Proposal

## Why

La Fase 10 (prompt 10 de Tito, 2026-12-10) es la última: una capa de informes, exportación, importación y arquitectura de integraciones externas. Hoy FOOD OS tiene analítica en pantalla (Fase 9) pero no genera informes semanales ni mensuales, no exporta nada salvo la lista de la compra, solo importa alimentos (sin vista previa) y no tiene ningún marco para fuentes externas ni para consentimiento, exportación completa o borrado de datos.

## What Changes

- **Informe mensual** (mes natural): resumen, kcal medias diarias, proteína/HC/grasa medias, fibra (con cobertura), fruta y verdura (g de peso comestible), regularidad de comidas por franja, comidas favoritas y más registradas, ingredientes más usados, variedad (alimentos y grupos distintos), plan vs real, tendencia de peso si hay medidas y cambios de objetivos nutricionales en el mes. Medias solo sobre días con registro, con días incompletos marcados. Texto fijo: sin conclusiones médicas y «cumplir objetivos de kcal o macros no implica una dieta nutricionalmente adecuada».
- **Informe semanal** (lunes–domingo): resumen por día, medias de la semana, desviación frente a objetivo por día y nutriente, registros que faltan (franjas sin registrar ni omitir), comidas más comunes y resumen de compra (listas, artículos comprados) y preparación (lotes registrados).
- Los informes se generan bajo demanda a partir de registros inmutables (Fases 7–9) y del motor de la Fase 3; no se guardan ni recalculan valores pasados.
- **Exportación** a CSV, JSON y PDF de: base de alimentos, alimentos personalizados, comidas (versiones e ingredientes), planes (rango de fechas), registros de ingesta (con anulaciones y correcciones), objetivos (todas las versiones), medidas corporales e informes. Cada fichero conserva unidades, estado de preparación, base (100 g/100 ml), estado del valor y procedencia (fuente, ID de origen, licencia, trabajo de importación). El CSV de alimentos usa la plantilla canónica de la Fase 2 (reimportable). **Copia completa** de todos los datos en un ZIP de JSON con manifiesto.
- **PDF** con un generador propio en Rust (PDF 1.4, texto y tablas, fuente estándar Helvetica con WinAnsi), sin dependencia nueva. Gráficas fuera del PDF (se ven en la app).
- **Importación con vista previa**: todo importador pasa por analizar → vista previa (recuentos, muestra de filas, errores, duplicados y conflictos, sin escribir nada) → confirmar. Se aplica a los importadores de alimentos existentes (CSV/JSON canónico, FoodData Central, Open Food Facts) y a los nuevos: producto suelto de Open Food Facts (JSON de la API v2 guardado por el usuario), etiquetas propias (CSV por ración), comidas y registros de ingesta desde una exportación JSON de FOOD OS. Los registros importados entran con tipo «importado» y enlace a su trabajo de importación; nunca sustituyen ni anulan registros existentes (un día con registros solo admite «añadir» u «omitir», elegido en la vista previa).
- **Conectores** (arquitectura de adaptadores): registro de conectores con fuente, autenticación, permisos, campos importados, última actualización, errores y procedencia. Todos desactivados por defecto; activar uno exige consentimiento explícito (campos y finalidad) que se guarda y se puede revocar. En esta fase solo hay conectores **de fichero** (sin red):
  - **Apple Health (exportación del iPhone)**: importa el ZIP/XML de «Exportar todos los datos de salud» (peso y cintura como medidas; entrenos como sugerencia de etiqueta de día). HealthKit no tiene almacén en macOS (`isHealthDataAvailable()` devuelve `false`), así que no hay acceso directo desde escritorio. Apple Watch sincroniza con el iPhone: entra por la misma exportación.
  - **BODY OS**: contrato JSON versionado (`bodyos.training.v1`) para entreno planificado y realizado, clasificación del día, volumen e intensidad de sesión. Se guarda como dato externo y solo **sugiere** la etiqueta de día de entrenamiento; el usuario la aplica y sus reglas de la Fase 7 deciden el reparto de HC. Nunca se añaden kcal por gasto estimado del entreno.
- **Privacidad**: pantalla «Datos y privacidad» con: almacenamiento solo local, conectores y consentimientos, exportación completa, revocar conector (anula sus datos importados sin borrar históricos) y **borrar todos los datos** (con confirmación escrita y oferta previa de exportar). Ninguna credencial se guarda: los conectores de fichero no la necesitan y un futuro conector de red debe usar el Llavero de macOS (ADR 0004).
- **ADR 0004** (integraciones y privacidad) con la investigación de Apple Health/Apple Watch/BODY OS/otras apps y sus fuentes oficiales.

**Sensible** según la política: migración `0009_reports_interop` (conectores, consentimientos, procedencia de importados, sugerencias de entreno), **exportación de datos de salud** (registros y medidas corporales, que en la Fase 9 no se exportaban), **dependencia nueva** `quick-xml` (lector XML en streaming para la exportación de Apple Health, que puede ocupar varios GB) y más de 8 tareas. No toca capabilities, permisos ni CSP (los diálogos de fichero ya se abren desde Rust) y no añade ninguna llamada de red.

## Fuera de alcance

- Conectores de red (APIs de Garmin, Strava, Fitbit, Google Health Connect…), app iOS compañera con HealthKit y sincronización: solo investigación y diseño.
- Implementar BODY OS (no existe todavía): solo el contrato y el adaptador de fichero.
- Enviar datos a una IA o servicio externo.
- Gráficas dentro del PDF, informes programados o por correo.
- Importar planes futuros, objetivos o preferencias desde ficheros (se exportan, pero los objetivos se calculan en la app).
- Escribir en Apple Health.
- Borrado parcial por categoría de datos históricos (contradice la inmutabilidad; ver design).
- Builds o pruebas en Windows/Linux: solo macOS.
