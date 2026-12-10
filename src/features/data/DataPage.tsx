import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Download, FileUp, ShieldCheck } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Segmented } from '@/components/ui/choice';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { ACTIVITIES } from '@/lib/planner';
import {
  CLASSIFICATION_LABEL, DATA_KIND, DELETE_WORD, ISSUE_LABEL, ik, interopApi, rangeSchema,
  type ConnectorView, type DataImportJob, type DataKind, type DataPreviewResult, type Dataset, type ExportRequest,
} from '@/lib/interop';
import { todayIso } from '@/features/dashboard/format';
import { Badge } from '@/features/dashboard/shared';

function ExportTab() {
  const info = useQuery({ queryKey: ik.exportInfo, queryFn: interopApi.exportInfo });
  const [dataset, setDataset] = useState<Dataset>('intake');
  const [format, setFormat] = useState<ExportRequest['format']>('json');
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const [msg, setMsg] = useState<string | null>(null);
  const current = info.data?.datasets.find((d) => d.dataset === dataset);
  const range = rangeSchema.safeParse({ from: from || null, to: to || null });
  const exp = useMutation({
    mutationFn: () => interopApi.exportDataset({ dataset, format, from: current?.dated ? from || null : null, to: current?.dated ? to || null : null }),
    onSuccess: (r) => setMsg(r ? `Exportados ${r.records} registros en ${r.fileName}.` : null),
  });
  const backup = useMutation({
    mutationFn: interopApi.exportBackup,
    onSuccess: (r) => setMsg(r ? `Copia completa guardada (${r.counts.map(([k, n]) => `${k}: ${n}`).join(', ')}).` : null),
  });
  if (!info.data) return null;
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardTitle>Exportar un conjunto de datos</CardTitle>
        <CardHint>CSV o JSON con unidades, estado del alimento y procedencia. Los PDF están en «Informes».</CardHint>
        <div className="mt-3 flex flex-wrap items-end gap-3 text-sm">
          <label>Datos{' '}
            <select aria-label="Conjunto de datos" className="h-9 rounded-md border border-line bg-white px-2" value={dataset} onChange={(e) => setDataset(e.target.value as Dataset)}>
              {info.data.datasets.map((d) => <option key={d.dataset} value={d.dataset}>{d.label}</option>)}
            </select>
          </label>
          <label>Formato{' '}
            <select aria-label="Formato de exportación" className="h-9 rounded-md border border-line bg-white px-2" value={format} onChange={(e) => setFormat(e.target.value as ExportRequest['format'])}>
              <option value="json">JSON</option><option value="csv">CSV</option>
            </select>
          </label>
          {current?.dated && (
            <>
              <label>Desde <input aria-label="Desde" type="date" className="h-9 rounded-md border border-line px-2" value={from} onChange={(e) => setFrom(e.target.value)} /></label>
              <label>Hasta <input aria-label="Hasta" type="date" className="h-9 rounded-md border border-line px-2" value={to} onChange={(e) => setTo(e.target.value)} /></label>
            </>
          )}
          <Button disabled={exp.isPending || !range.success} onClick={() => { setMsg(null); exp.mutate(); }}><Download /> Exportar</Button>
        </div>
        {!range.success && <p className="mt-2 text-sm text-danger">{range.error.issues[0]?.message}</p>}
        {current?.healthData && <Notice tone="warn" className="mt-3">{info.data.healthNotice}</Notice>}
      </Card>
      <Card>
        <CardTitle>Copia completa</CardTitle>
        <CardHint>Un ZIP con todos los conjuntos en JSON y un manifiesto. Incluye {info.data.intakeEntries} registros de ingesta y {info.data.bodyMeasurements} medidas corporales.</CardHint>
        <Notice tone="warn" className="mt-3">{info.data.healthNotice}</Notice>
        <Button className="mt-3" variant="outline" disabled={backup.isPending} onClick={() => { setMsg(null); backup.mutate(); }}><Download /> Guardar copia completa</Button>
      </Card>
      {msg && <Notice>{msg}</Notice>}
      {(exp.error || backup.error) && <Notice tone="danger">{errorMessage(exp.error ?? backup.error)}</Notice>}
    </div>
  );
}

function JobRow({ j }: { j: DataImportJob }) {
  const [open, setOpen] = useState(false);
  const issues = useQuery({ queryKey: ik.issues(j.id), queryFn: () => interopApi.dataIssues(j.id), enabled: open });
  return (
    <li className="py-2">
      <button className="text-left" onClick={() => setOpen(!open)}>
        <span className="font-medium">{j.fileName}</span> · {DATA_KIND[j.kind].label} · {j.startedAt.slice(0, 16).replace('T', ' ')} ·{' '}
        {j.status === 'failed' ? <Badge tone="warn">Falló</Badge> : `${j.imported} importados, ${j.duplicates} duplicados, ${j.skipped} omitidos, ${j.errors} errores`}
      </button>
      {j.failure && <p className="text-sm text-danger">{j.failure}</p>}
      {open && (
        <ul className="mt-1 max-h-48 overflow-auto pl-4 text-sm">
          {(issues.data ?? []).map((i, n) => <li key={n}><span className="text-muted">[{ISSUE_LABEL[i.kind]}] {i.rowRef}{i.field ? ` · ${i.field}` : ''}:</span> {i.message}</li>)}
          {issues.data?.length === 0 && <li className="text-muted">Sin incidencias.</li>}
        </ul>
      )}
    </li>
  );
}

function PreviewCard({ p, onDone, onCancel }: { p: DataPreviewResult; onDone: (j: DataImportJob) => void; onCancel: () => void }) {
  const [include, setInclude] = useState<string[]>([]);
  const confirm = useMutation({ mutationFn: () => interopApi.confirmData(p.token, include), onSuccess: onDone });
  const v = p.preview;
  const counts: [string, number][] = [['Leídos', v.recordsRead], ['Se importarán', v.toImport + include.length], ['Duplicados', v.duplicates], ['Errores', v.errors], ['Avisos', v.warnings]];
  return (
    <Card aria-label="Vista previa de la importación">
      <CardTitle>Vista previa · {v.fileName}</CardTitle>
      <CardHint>Todavía no se ha guardado nada. Revisa y confirma.</CardHint>
      <dl className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-5">
        {counts.map(([k, n]) => <div key={k} className="rounded-md bg-paper p-2"><dt className="text-xs text-muted">{k}</dt><dd className="text-lg font-semibold">{n}</dd></div>)}
      </dl>
      {v.conflictDays.length > 0 && (
        <div className="mt-3 rounded-md border border-line p-3 text-sm">
          <p className="font-medium">Días que ya tienen datos ({v.conflictDays.length})</p>
          <p className="text-muted">Por defecto se omiten. Marca los que quieras añadir igualmente; lo existente nunca se modifica.</p>
          <div className="mt-2 flex flex-wrap gap-3">
            {v.conflictDays.map((d) => (
              <label key={d} className="flex items-center gap-1">
                <input type="checkbox" checked={include.includes(d)} onChange={(e) => setInclude(e.target.checked ? [...include, d] : include.filter((x) => x !== d))} /> {d}
              </label>
            ))}
          </div>
        </div>
      )}
      {v.issues.length > 0 && (
        <ul className="mt-3 max-h-48 divide-y divide-line overflow-auto text-sm">
          {v.issues.map((i, n) => <li key={n} className="py-1"><span className="text-muted">[{ISSUE_LABEL[i.kind]}] {i.rowRef}{i.field ? ` · ${i.field}` : ''}:</span> {i.message}</li>)}
        </ul>
      )}
      {v.sample.length > 0 && (
        <details className="mt-3 text-sm">
          <summary className="cursor-pointer">Muestra ({v.sample.length})</summary>
          <pre className="mt-2 max-h-60 overflow-auto rounded-md bg-paper p-2 text-xs">{JSON.stringify(v.sample, null, 2)}</pre>
        </details>
      )}
      {v.ignored.length > 0 && <p className="mt-2 text-xs text-muted">Tipos ignorados (no se importan): {v.ignored.map(([t, n]) => `${t} (${n})`).join(', ')}</p>}
      <div className="mt-3 flex gap-2">
        <Button disabled={confirm.isPending || v.toImport + include.length === 0} onClick={() => confirm.mutate()}>Importar</Button>
        <Button variant="outline" onClick={onCancel}>Cancelar</Button>
      </div>
      {confirm.error && <Notice tone="danger" className="mt-3">{errorMessage(confirm.error)}</Notice>}
    </Card>
  );
}

function ImportTab() {
  const qc = useQueryClient();
  const [kind, setKind] = useState<DataKind>('intake');
  const [preview, setPreview] = useState<DataPreviewResult | null>(null);
  const [result, setResult] = useState<DataImportJob | null>(null);
  const jobs = useQuery({ queryKey: ik.jobs, queryFn: interopApi.dataJobs });
  const connectors = useQuery({ queryKey: ik.connectors, queryFn: interopApi.connectors });
  const pick = useMutation({
    mutationFn: () => interopApi.previewData(kind),
    onSuccess: (p) => { setResult(null); setPreview(p); void qc.invalidateQueries({ queryKey: ik.jobs }); },
  });
  const needs = DATA_KIND[kind].connector;
  const enabled = !needs || connectors.data?.find((c) => c.id === needs)?.enabled;
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardTitle>Importar datos personales</CardTitle>
        <CardHint>Dos pasos: vista previa sin escribir y confirmación. Nunca se sobrescriben registros; los duplicados se omiten.</CardHint>
        <div className="mt-3 flex flex-wrap items-center gap-3 text-sm">
          <select aria-label="Qué importar" className="h-9 rounded-md border border-line bg-white px-2" value={kind} onChange={(e) => { setKind(e.target.value as DataKind); setPreview(null); }}>
            {(Object.keys(DATA_KIND) as DataKind[]).map((k) => <option key={k} value={k}>{DATA_KIND[k].label}</option>)}
          </select>
          <Button disabled={!enabled || pick.isPending} onClick={() => pick.mutate()}><FileUp /> Elegir fichero y ver vista previa</Button>
        </div>
        <p className="mt-2 text-sm text-muted">{DATA_KIND[kind].hint}</p>
        {!enabled && <Notice tone="warn" className="mt-2">Este conector está desactivado. Actívalo en la pestaña «Conectores».</Notice>}
        {pick.error && <Notice tone="danger" className="mt-2">{errorMessage(pick.error)}</Notice>}
      </Card>
      {preview && <PreviewCard p={preview} onCancel={() => setPreview(null)} onDone={(j) => { setPreview(null); setResult(j); void qc.invalidateQueries(); }} />}
      {result && <Notice>Importación terminada: {result.imported} importados, {result.duplicates} duplicados, {result.skipped} omitidos, {result.errors} errores.</Notice>}
      <Card>
        <CardTitle>Historial de importaciones</CardTitle>
        <ul className="mt-2 divide-y divide-line text-sm">
          {(jobs.data ?? []).map((j) => <JobRow key={j.id} j={j} />)}
          {jobs.data?.length === 0 && <li className="py-2 text-muted">Aún no has importado datos.</li>}
        </ul>
      </Card>
    </div>
  );
}

function ConnectorCard({ c }: { c: ConnectorView }) {
  const qc = useQueryClient();
  const [consent, setConsent] = useState(false);
  const [voidData, setVoidData] = useState(false);
  const refresh = () => void qc.invalidateQueries({ queryKey: ik.all });
  const grant = useMutation({ mutationFn: () => interopApi.grant(c.id), onSuccess: () => { setConsent(false); refresh(); } });
  const revoke = useMutation({ mutationFn: () => interopApi.revoke(c.id, voidData), onSuccess: refresh });
  return (
    <Card>
      <div className="flex items-start justify-between gap-3">
        <div><CardTitle>{c.name}</CardTitle><CardHint>{c.source}</CardHint></div>
        <Badge tone={c.enabled ? 'brand' : 'muted'}>{c.enabled ? 'Activado' : 'Desactivado'}</Badge>
      </div>
      <dl className="mt-3 grid gap-1 text-sm sm:grid-cols-2">
        <div><dt className="text-muted">Autenticación</dt><dd>{c.authentication}</dd></div>
        <div><dt className="text-muted">Permisos</dt><dd>{c.permissions.join('; ')}</dd></div>
        <div><dt className="text-muted">Importa</dt><dd>{c.fields.join('; ')}</dd></div>
        <div><dt className="text-muted">Nunca importa</dt><dd>{c.neverImports.join('; ')}</dd></div>
        <div><dt className="text-muted">Destino</dt><dd>{c.destination}</dd></div>
        <div><dt className="text-muted">Última importación</dt><dd>{c.lastImportAt ? c.lastImportAt.slice(0, 16).replace('T', ' ') : '—'}{c.lastError ? ` · ${c.lastError}` : ''}</dd></div>
      </dl>
      <ol className="mt-2 list-decimal pl-5 text-sm text-muted">{c.instructions.map((i) => <li key={i}>{i}</li>)}</ol>
      {c.notes.map((n) => <p key={n} className="mt-1 text-xs text-muted">{n}</p>)}
      {!c.enabled ? (
        <div className="mt-3 rounded-md border border-line p-3 text-sm">
          <p><strong>Finalidad:</strong> {c.purpose}</p>
          <label className="mt-2 flex items-center gap-2">
            <input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />
            Doy mi consentimiento para importar estos datos de salud en este equipo
          </label>
          <Button className="mt-2" size="sm" disabled={!consent || grant.isPending} onClick={() => grant.mutate()}>Activar</Button>
        </div>
      ) : (
        <div className="mt-3 flex flex-wrap items-center gap-3 text-sm">
          <label className="flex items-center gap-2"><input type="checkbox" checked={voidData} onChange={(e) => setVoidData(e.target.checked)} /> Anular también las medidas importadas y las sugerencias pendientes</label>
          <Button size="sm" variant="outline" disabled={revoke.isPending} onClick={() => revoke.mutate()}>Desactivar y retirar consentimiento</Button>
        </div>
      )}
      {c.consent.length > 0 && (
        <details className="mt-2 text-xs text-muted">
          <summary className="cursor-pointer">Historial de consentimiento ({c.consent.length})</summary>
          <ul>{c.consent.map((e, k) => <li key={k}>{e.at.slice(0, 16).replace('T', ' ')} · {e.action === 'grant' ? 'Concedido' : 'Retirado'}{e.voidedData ? ' (datos anulados)' : ''}</li>)}</ul>
        </details>
      )}
      {(grant.error || revoke.error) && <Notice tone="danger" className="mt-2">{errorMessage(grant.error ?? revoke.error)}</Notice>}
    </Card>
  );
}

function Suggestions() {
  const qc = useQueryClient();
  const from = `${todayIso().slice(0, 4)}-01-01`;
  const to = `${Number(todayIso().slice(0, 4)) + 1}-12-31`;
  const list = useQuery({ queryKey: ik.suggestions(from, to), queryFn: () => interopApi.suggestions(from, to, true) });
  const refresh = () => void qc.invalidateQueries();
  const apply = useMutation({ mutationFn: interopApi.applySuggestion, onSuccess: refresh });
  const dismiss = useMutation({ mutationFn: interopApi.dismissSuggestion, onSuccess: refresh });
  const items = list.data ?? [];
  return (
    <Card>
      <CardTitle>Sugerencias de etiqueta de día</CardTitle>
      <CardHint>Los entrenos importados solo sugieren la etiqueta del día en el planificador. Nunca añaden calorías ni cambian objetivos.</CardHint>
      <ul className="mt-2 divide-y divide-line text-sm">
        {items.map((s) => (
          <li key={s.id} className="flex flex-wrap items-center justify-between gap-2 py-2">
            <span>
              <strong>{s.date}</strong> · {s.activities.map((a) => a.label ?? ACTIVITIES[a.activity]).join(', ') || 'Sin actividad'}
              {s.classification && <> · intensidad {CLASSIFICATION_LABEL[s.classification].toLowerCase()}</>}
              <span className="text-muted"> · ahora: {s.current.map((a) => ACTIVITIES[a.activity]).join(', ') || 'sin etiqueta'}</span>
            </span>
            <span className="flex gap-2">
              <Button size="sm" onClick={() => apply.mutate(s.id)} aria-label={`Aplicar sugerencia del ${s.date}`}>Aplicar</Button>
              <Button size="sm" variant="outline" onClick={() => dismiss.mutate(s.id)} aria-label={`Descartar sugerencia del ${s.date}`}>Descartar</Button>
            </span>
          </li>
        ))}
        {items.length === 0 && <li className="py-2 text-muted">No hay sugerencias pendientes.</li>}
      </ul>
    </Card>
  );
}

function ConnectorsTab() {
  const list = useQuery({ queryKey: ik.connectors, queryFn: interopApi.connectors });
  return (
    <div className="flex flex-col gap-4">
      <Notice>Los conectores son opcionales y están desactivados por defecto. Leen ficheros que eliges tú: no usan Internet ni guardan contraseñas.</Notice>
      {(list.data ?? []).map((c) => <ConnectorCard key={c.id} c={c} />)}
      <Suggestions />
    </div>
  );
}

function PrivacyTab({ onReset }: { onReset?: () => void }) {
  const qc = useQueryClient();
  const info = useQuery({ queryKey: ik.privacy, queryFn: interopApi.privacy });
  const [word, setWord] = useState('');
  const del = useMutation({ mutationFn: () => interopApi.deleteAll(word), onSuccess: () => { setWord(''); void qc.invalidateQueries(); onReset?.(); } });
  if (!info.data) return null;
  return (
    <div className="flex flex-col gap-4">
      <Card>
        <CardTitle><ShieldCheck className="mr-1 inline size-4" /> Dónde están tus datos</CardTitle>
        <ul className="mt-2 list-disc pl-5 text-sm">
          <li>Solo en este equipo: <code className="break-all">{info.data.dbPath ?? 'memoria'}</code></li>
          <li>FOOD OS no tiene acceso a Internet y no envía datos a ningún servicio ni IA externa.</li>
          <li>{info.data.intakeEntries} registros de ingesta y {info.data.bodyMeasurements} medidas corporales.</li>
          <li>Conectores activados: {info.data.enabledConnectors.length ? info.data.enabledConnectors.join(', ') : 'ninguno'}.</li>
        </ul>
      </Card>
      <Card>
        <CardTitle>Borrar todos mis datos</CardTitle>
        <CardHint>Elimina la base de datos completa (perfil, comidas, planes, registros, medidas, importaciones y consentimientos) y empieza de cero. No se puede deshacer. Haz antes una copia completa si la quieres conservar. Las copias y exportaciones que ya hayas guardado no se borran, y el sistema puede conservar restos del fichero en el disco hasta que se reutilice el espacio.</CardHint>
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <Input aria-label={`Escribe ${DELETE_WORD} para confirmar`} placeholder={DELETE_WORD} className="max-w-48" value={word} onChange={(e) => setWord(e.target.value)} />
          <Button variant="danger" disabled={word !== DELETE_WORD || del.isPending} onClick={() => del.mutate()}>Borrar todo</Button>
        </div>
        {del.isSuccess && <Notice className="mt-3">Datos borrados. La app ha empezado de cero.</Notice>}
        {del.error && <Notice tone="danger" className="mt-3">{errorMessage(del.error)}</Notice>}
      </Card>
    </div>
  );
}

type Tab = 'export' | 'import' | 'connectors' | 'privacy';
/** Exportar, importar, conectores opcionales y privacidad (Fase 10). */
export function DataPage({ onReset }: { onReset?: () => void } = {}) {
  const [tab, setTab] = useState<Tab>('export');
  return (
    <div className="mx-auto flex max-w-5xl flex-col gap-4 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-semibold">Datos y privacidad</h1>
        <Segmented<Tab> label="Sección de datos" value={tab} onChange={setTab} options={[
          { value: 'export', label: 'Exportar' }, { value: 'import', label: 'Importar' }, { value: 'connectors', label: 'Conectores' }, { value: 'privacy', label: 'Privacidad' },
        ]} />
      </div>
      {tab === 'export' && <ExportTab />}
      {tab === 'import' && <ImportTab />}
      {tab === 'connectors' && <ConnectorsTab />}
      {tab === 'privacy' && <PrivacyTab onReset={onReset} />}
    </div>
  );
}
