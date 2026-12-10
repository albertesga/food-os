# Fase 10 — Informes, exportación e integraciones

Estado: implementada. Especificación en `openspec/specs/` (nutrition-reports, data-export, import-preview, data-import, integration-connectors, apple-health-import, bodyos-connector, privacy-controls; food-import y body-measurements modificadas). Migración `0009_reports_interop`. Decisiones en ADR 0004.

- **Informe mensual**: días con registro y completos, registros por tipo (pesado, estimado, importado), medias diarias de energía, macronutrientes, fibra, fruta y verdura (solo días con registro; «≥» si hay datos parciales), regularidad por franja, comidas más repetidas (favoritas marcadas), ingredientes más usados, variedad (alimentos distintos, por semana y grupos), planificado frente a registrado y días dentro de la tolerancia, peso (media móvil de 7 valores) y cambios de objetivos.
- **Informe semanal**: desviación por día frente al objetivo (unidad y %), días provisionales, franjas y días sin registro, medias, comidas más comunes, compra (listas, artículos marcados) y preparación (lotes, g preparados, comidas enlazadas).
- Avisos fijos: no es una valoración médica; cumplir objetivos de energía o macros no implica una dieta adecuada; la ingesta de un día no explica una fluctuación concreta del peso.
- **Exportar**: informes en PDF, CSV o JSON; conjuntos (base de alimentos, alimentos propios, comidas, planes, registros, objetivos, medidas) en CSV o JSON con unidades, estado y procedencia; copia completa en ZIP. Aviso antes de exportar datos de salud.
- **Importar con vista previa**: alimentos (plantilla, USDA FDC, OFF CSV/JSONL/producto JSON, etiquetas propias por ración, datasets incluidos), comidas y registros (JSON/CSV de FOOD OS o CSV simple `date,time,slot,food,amount,unit,state`). Los registros importados se recalculan con la base local (tipo «importado») y avisan si difieren > 1 % de los totales del fichero. Duplicados omitidos; días con datos omitidos salvo que el usuario los marque.
- **Conectores** (desactivados por defecto, consentimiento con historial): Apple Health (fichero de exportación del iPhone: peso, cintura y entrenos como sugerencias) y BODY OS (`bodyos.training.v1`: solo sugiere etiquetas de día). Ninguno añade calorías ni cambia objetivos.
- **Privacidad**: pantalla «Datos y privacidad» con la ruta de la BD, sin red ni IA externa, conectores, copia completa y borrado total («BORRAR»).

## Limitaciones
- Lector de Apple Health probado solo con un fichero sintético; pendiente de una exportación real.
- BODY OS no existe aún: el contrato puede cambiar.
- Sin probar en ventana Tauri real.
