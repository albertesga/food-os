# ADR 0004 — Integraciones opcionales, exportación e importación (Fase 10)

- Estado: aceptado (Tito aprobó la propuesta `add-reports-export-integrations` «tal cual» el 2026-12-10)
- Fecha: 2026-12-10

## Contexto

La Fase 10 pide informes, exportación (PDF/CSV/JSON), importación con vista previa y preparar integraciones con Apple Health, Apple Watch y BODY OS sin que el núcleo dependa de APIs externas ni envíe datos personales fuera del equipo. FOOD OS es una app de escritorio solo para macOS, 100 % offline (sin capability de red).

## Investigación (2026-12-10)

- **HealthKit en macOS**: el framework existe desde macOS 13, pero el Mac no tiene almacén de Salud: `HKHealthStore.isHealthDataAvailable()` devuelve `false` y no se pueden leer ni escribir datos. Fuentes: Apple, «About the HealthKit framework» (https://developer.apple.com/documentation/healthkit/about-the-healthkit-framework); respuesta de Apple DTS en los foros de desarrolladores (https://developer.apple.com/forums/thread/798780).
- **iOS / watchOS**: HealthKit requiere una app con el entitlement de HealthKit y autorización del usuario por tipo de dato. El Apple Watch sincroniza con el almacén del iPhone; no hay vía directa desde el Mac.
- **Vía oficial disponible hoy**: app Salud del iPhone → perfil → «Exportar todos los datos de salud», que genera un ZIP con `export.xml` (Guía del usuario del iPhone, https://support.apple.com/guide/iphone/iph27f6325b2/ios). Apple no publica un esquema formal más allá del DTD incluido en el propio fichero.
- **BODY OS**: no es un producto público; no hay API ni formato que verificar. Se define un contrato propio por fichero.
- **Open Food Facts**: la API v2 devuelve `{code, status, product: {nutriments: …}}` (https://openfoodfacts.github.io/openfoodfacts-server/api/); FOOD OS no la llama: el usuario guarda el JSON y lo importa.

## Decisión

1. **Conectores por fichero, desactivados por defecto.** Catálogo estático (`domain/interop/connectors.rs`) que declara para cada conector fuente, autenticación (ninguna), permisos (leer el fichero elegido), campos que importa y que nunca importa, destino, etiqueta de procedencia y finalidad. Activarlo registra un consentimiento explícito (historial append-only); revocarlo puede anular (no borrar) lo importado.
2. **Apple Health**: solo se importa el fichero «Exportar todos los datos de salud» (ZIP o XML): peso y cintura → medidas corporales; entrenos → sugerencias de etiqueta de día. Nunca energía activa/basal ni alimentación. Lector en streaming con `quick-xml` 0.42 (MIT, Rust puro): el fichero puede ocupar varios GB y usa entidades y DTD. Pendiente de verificar con una exportación real.
3. **BODY OS**: contrato `bodyos.training.v1` (JSON: días con clasificación, sesiones planificadas y realizadas, volumen, intensidad). Solo sugiere la etiqueta del día del planificador; **nunca añade kcal por gasto estimado** ni cambia objetivos.
4. **Credenciales**: ningún conector actual usa red ni credenciales. Un conector de red futuro exigirá ADR propio, capability explícita y guardar secretos en el Llavero de macOS, nunca en SQLite ni en logs.
5. **PDF propio** (`domain/export/pdf.rs`): PDF 1.4 con Helvetica Core 14 sin incrustar y `WinAnsiEncoding`, anchos AFM para maquetar. Sin dependencias nuevas. Alternativas descartadas: `printpdf`/`genpdf` (dependencias y tamaño), impresión del webview (no testeable ni determinista).
6. **Exportación** con esquema `foodos.export.v1` (JSON) y CSV con unidades, estado del alimento y procedencia; reimportable. Copia completa en ZIP con manifiesto.
7. **Importación en dos pasos** (vista previa sin escribir → confirmación con token de un solo uso), nunca sobrescribe: duplicados omitidos por clave externa, días con datos omitidos salvo decisión explícita.
8. **Borrado total**: escribir «BORRAR» borra el fichero de la BD y crea uno nuevo. No hay borrado parcial de históricos (son inmutables por diseño).

## Consecuencias

- (+) El núcleo sigue sin red; los datos de salud no salen del equipo salvo que el usuario exporte un fichero (con aviso).
- (+) Añadir un conector = una entrada del catálogo + un `DataKind` con su lector.
- (−) Sin sincronización automática con Salud: el usuario exporta desde el iPhone cuando quiera.
- (−) El formato de Apple puede cambiar sin aviso; el lector ignora lo desconocido.
- (−) El PDF no representa glifos fuera de WinAnsi (se sustituyen por «?»).
