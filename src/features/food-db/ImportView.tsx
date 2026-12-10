import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import {
  fmt, FORMATS, foodApi, ISSUE_KINDS, sourcesFor, type ConflictPolicy, type FoodSource, type ImportFormat, type ImportJob, type IssueKind,
} from '@/lib/foodDb';
import { fk, sourcesQuery } from './queries';

function LicenseBox({ s, accepted, onChange }: { s: FoodSource; accepted: boolean; onChange: (v: boolean) => void }) {
  return (
    <div className="mt-2 rounded-md border border-line bg-paper p-3 text-sm">
      <p><strong>Licencia:</strong> {s.license}</p>
      <p><strong>Atribución:</strong> {s.attribution}</p>
      <p><strong>Redistribución:</strong> {s.redistribution}</p>
      <label className="mt-2 flex items-center gap-2">
        <input type="checkbox" checked={accepted} onChange={(e) => onChange(e.target.checked)} />
        He leído y acepto las condiciones de uso de esta fuente
      </label>
    </div>
  );
}

function PolicyPicker({ value, onChange }: { value: ConflictPolicy; onChange: (p: ConflictPolicy) => void }) {
  return (
    <label className="flex items-center gap-2 text-sm">
      Si un alimento ya existe con distintos valores:
      <select aria-label="Política de conflictos" className="h-9 rounded-md border border-line bg-white px-2" value={value} onChange={(e) => onChange(e.target.value as ConflictPolicy)}>
        <option value="skip">Conservar el existente (no importar)</option>
        <option value="new_version">Guardar como versión nueva</option>
      </select>
    </label>
  );
}

export function ImportReport({ jobId }: { jobId: number }) {
  const [kind, setKind] = useState<IssueKind | null>(null);
  const job = useQuery({
    queryKey: fk.job(jobId),
    queryFn: () => foodApi.job(jobId),
    refetchInterval: (q) => (q.state.data?.status === 'running' ? 500 : false),
  });
  const issues = useQuery({ queryKey: fk.issues(jobId, kind), queryFn: () => foodApi.issues(jobId, kind), enabled: job.data?.status !== 'running' && !!job.data });
  const j: ImportJob | undefined = job.data;
  if (!j) return null;
  const counts: [string, number][] = [
    ['Leídos', j.recordsRead], ['Importados', j.imported], ['Omitidos', j.skipped], ['Errores', j.errors], ['Avisos', j.warnings],
    ['Duplicados', j.duplicates], ['Conflictos', j.conflicts], ['Posibles duplicados', j.possibleDuplicates],
  ];
  const missing = Object.entries(j.missingNutrients).sort((a, b) => b[1] - a[1]).slice(0, 8);
  return (
    <Card>
      <CardTitle>Informe de importación · {j.fileName}</CardTitle>
      <CardHint>
        {j.status === 'running' ? 'Importando…' : j.status === 'failed' ? 'Falló' : 'Completada'}
        {j.failure ? `: ${j.failure}` : ''}
      </CardHint>
      <dl className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
        {counts.map(([k, v]) => (
          <div key={k} className="rounded-md bg-paper p-2"><dt className="text-xs text-muted">{k}</dt><dd className="text-lg font-semibold">{v.toLocaleString('es-ES')}</dd></div>
        ))}
      </dl>
      {missing.length > 0 && (
        <p className="mt-3 text-sm text-muted">
          Nutrientes sin dato (registros afectados): {missing.map(([c, n]) => `${c} ${fmt(n, 0)}`).join(' · ')}. Faltar no significa 0.
        </p>
      )}
      {j.status !== 'running' && (
        <>
          <div className="mt-3 flex flex-wrap gap-2">
            <Button size="sm" variant={kind === null ? 'default' : 'outline'} onClick={() => setKind(null)}>Todas</Button>
            {(Object.keys(ISSUE_KINDS) as IssueKind[]).map((k) => (
              <Button key={k} size="sm" variant={kind === k ? 'default' : 'outline'} onClick={() => setKind(k)}>{ISSUE_KINDS[k]}</Button>
            ))}
          </div>
          <ul className="mt-3 max-h-72 divide-y divide-line overflow-auto text-sm">
            {(issues.data ?? []).map((i, n) => (
              <li key={n} className="py-1.5"><span className="text-muted">[{ISSUE_KINDS[i.kind]}] {i.rowRef}{i.field ? ` · ${i.field}` : ''}:</span> {i.message}</li>
            ))}
            {issues.data?.length === 0 && <li className="py-2 text-muted">Sin incidencias en esta categoría.</li>}
          </ul>
        </>
      )}
    </Card>
  );
}

export function ImportView() {
  const qc = useQueryClient();
  const sources = useQuery(sourcesQuery);
  const bundled = useQuery({ queryKey: fk.bundled, queryFn: foodApi.bundled });
  const [policy, setPolicy] = useState<ConflictPolicy>('skip');
  const [accepted, setAccepted] = useState<Record<string, boolean>>({});
  const [format, setFormat] = useState<ImportFormat>('canonical_csv');
  const [fileSource, setFileSource] = useState('');
  const [jobId, setJobId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const done = (id: number | null) => {
    if (id !== null) setJobId(id);
    void qc.invalidateQueries({ queryKey: fk.all });
  };
  const bundledImport = useMutation({
    mutationFn: ({ id, ok }: { id: string; ok: boolean }) => foodApi.importBundled(id, policy, ok),
    onSuccess: done, onError: (e) => setError(errorMessage(e)),
  });
  const fileImport = useMutation({
    mutationFn: () => foodApi.importFile(fileSource, format, policy, !!accepted[fileSource]),
    onSuccess: done, onError: (e) => setError(errorMessage(e)),
  });

  const srcById = (id: string) => sources.data?.find((s) => s.id === id);
  const candidates = sourcesFor(format, sources.data ?? []);
  const selected = srcById(fileSource);

  return (
    <div className="flex flex-col gap-4">
      <Notice tone="info">La importación es siempre desde ficheros locales: FOOD OS no accede a Internet. Los datos existentes nunca se sobrescriben.</Notice>
      <Card>
        <CardTitle>Datasets incluidos (USDA FoodData Central)</CardTitle>
        <CardHint>Dominio público (CC0). Se importan desde el propio instalador, sin red.</CardHint>
        <div className="mt-2"><PolicyPicker value={policy} onChange={setPolicy} /></div>
        <ul className="mt-3 flex flex-col gap-3">
          {(bundled.data ?? []).map((d) => {
            const s = srcById(d.sourceId);
            const ok = accepted[d.sourceId] ?? false;
            return (
              <li key={d.id} className="rounded-md border border-line p-3">
                <div className="flex items-center justify-between gap-3">
                  <div><p className="font-medium">{d.name}</p><p className="text-sm text-muted">{d.release} · {d.records.toLocaleString('es-ES')} registros</p></div>
                  <Button disabled={!ok || bundledImport.isPending} onClick={() => bundledImport.mutate({ id: d.id, ok })} aria-label={`Importar ${d.name}`}>Importar</Button>
                </div>
                {s && <LicenseBox s={s} accepted={ok} onChange={(v) => setAccepted({ ...accepted, [d.sourceId]: v })} />}
              </li>
            );
          })}
        </ul>
      </Card>

      <Card>
        <CardTitle>Importar un fichero</CardTitle>
        <CardHint>Abre un selector de ficheros del sistema; la app no recibe rutas desde la interfaz.</CardHint>
        <div className="mt-3 flex flex-wrap gap-3">
          <label className="text-sm">Formato{' '}
            <select aria-label="Formato" className="h-9 rounded-md border border-line bg-white px-2" value={format} onChange={(e) => { setFormat(e.target.value as ImportFormat); setFileSource(''); }}>
              {(Object.keys(FORMATS) as ImportFormat[]).map((f) => <option key={f} value={f}>{FORMATS[f].label}</option>)}
            </select>
          </label>
          <label className="text-sm">Fuente{' '}
            <select aria-label="Fuente" className="h-9 rounded-md border border-line bg-white px-2" value={fileSource} onChange={(e) => setFileSource(e.target.value)}>
              <option value="">Elige…</option>
              {candidates.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
            </select>
          </label>
        </div>
        <p className="mt-2 text-sm text-muted">{FORMATS[format].hint}</p>
        {selected && <LicenseBox s={selected} accepted={!!accepted[selected.id]} onChange={(v) => setAccepted({ ...accepted, [selected.id]: v })} />}
        <div className="mt-3">
          <Button disabled={!selected || !accepted[fileSource] || fileImport.isPending} onClick={() => fileImport.mutate()}>Elegir fichero e importar</Button>
        </div>
      </Card>

      {error && <Notice tone="danger">{error}</Notice>}
      {jobId !== null && <ImportReport jobId={jobId} />}
    </div>
  );
}
