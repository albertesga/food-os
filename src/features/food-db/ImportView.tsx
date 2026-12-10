import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import {
  basisLabel, fmt, FORMATS, foodApi, ISSUE_KINDS, PREP_STATES, sourcesFor, type ConflictPolicy, type FoodSource, type ImportFormat, type ImportJob, type IssueKind,
} from '@/lib/foodDb';
import { interopApi, type FoodPreviewResult } from '@/lib/interop';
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

function FoodPreviewCard({ r, source, onConfirm, onCancel, pending }: {
  r: FoodPreviewResult; source: FoodSource | undefined; pending: boolean; onConfirm: (accepted: boolean) => void; onCancel: () => void;
}) {
  const [accepted, setAccepted] = useState(false);
  const c = r.preview.counts;
  const counts: [string, number][] = [
    ['Leídos', c.recordsRead], ['Se importarían', c.imported], ['Errores', c.errors], ['Avisos', c.warnings],
    ['Duplicados', c.duplicates], ['Conflictos', c.conflicts], ['Posibles duplicados', c.possibleDuplicates],
  ];
  return (
    <Card aria-label="Vista previa de alimentos">
      <CardTitle>Vista previa · {r.fileName}</CardTitle>
      <CardHint>
        Todavía no se ha importado nada.
        {r.preview.partial && ` Análisis parcial: solo los primeros ${r.preview.recordsLimit?.toLocaleString('es-ES') ?? ''} registros (fichero grande o tiempo agotado).`}
      </CardHint>
      <dl className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
        {counts.map(([k, v]) => <div key={k} className="rounded-md bg-paper p-2"><dt className="text-xs text-muted">{k}</dt><dd className="text-lg font-semibold">{v.toLocaleString('es-ES')}</dd></div>)}
      </dl>
      {r.preview.issues.length > 0 && (
        <ul className="mt-3 max-h-48 divide-y divide-line overflow-auto text-sm">
          {r.preview.issues.map((i, n) => <li key={n} className="py-1"><span className="text-muted">[{ISSUE_KINDS[i.kind]}] {i.rowRef}{i.field ? ` · ${i.field}` : ''}:</span> {i.message}</li>)}
        </ul>
      )}
      {r.preview.sample.length > 0 && (
        <table className="mt-3 w-full text-sm">
          <thead><tr className="text-left text-muted"><th>Alimento</th><th>Estado</th><th>Base</th><th>Valores</th></tr></thead>
          <tbody>
            {r.preview.sample.map((f, k) => (
              <tr key={k} className="border-t border-line">
                <td className="py-1">{f.name}{f.brand ? ` · ${f.brand}` : ''}</td>
                <td>{PREP_STATES[f.preparationState as keyof typeof PREP_STATES] ?? f.preparationState}</td>
                <td>{basisLabel(f.basis as 'per_100g' | 'per_100ml')}</td>
                <td className="text-xs">{f.nutrients.map(([code, v, unit]) => `${code} ${v == null ? 'sin dato' : `${fmt(v)} ${unit}`}`).join(' · ')}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {source && <LicenseBox s={source} accepted={accepted} onChange={setAccepted} />}
      <div className="mt-3 flex gap-2">
        <Button disabled={!accepted || pending} onClick={() => onConfirm(accepted)}>Importar</Button>
        <Button variant="outline" onClick={onCancel}>Cancelar</Button>
      </div>
    </Card>
  );
}

export function ImportView() {
  const qc = useQueryClient();
  const sources = useQuery(sourcesQuery);
  const bundled = useQuery({ queryKey: fk.bundled, queryFn: foodApi.bundled });
  const [policy, setPolicy] = useState<ConflictPolicy>('skip');
  const [format, setFormat] = useState<ImportFormat>('canonical_csv');
  const [fileSource, setFileSource] = useState('');
  const [preview, setPreview] = useState<FoodPreviewResult | null>(null);
  const [jobId, setJobId] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  const previewed = (r: FoodPreviewResult | null) => { setError(null); setJobId(null); setPreview(r); };
  const bundledPreview = useMutation({ mutationFn: (id: string) => interopApi.previewBundled(id, policy), onSuccess: previewed, onError: (e) => setError(errorMessage(e)) });
  const filePreview = useMutation({ mutationFn: () => interopApi.previewFoodFile(fileSource, format, policy), onSuccess: previewed, onError: (e) => setError(errorMessage(e)) });
  const confirm = useMutation({
    mutationFn: ({ token, ok }: { token: string; ok: boolean }) => interopApi.confirmFoodImport(token, ok),
    onSuccess: (id) => { setPreview(null); setJobId(id); void qc.invalidateQueries({ queryKey: fk.all }); },
    onError: (e) => setError(errorMessage(e)),
  });

  const srcById = (id: string) => sources.data?.find((s) => s.id === id);
  const candidates = sourcesFor(format, sources.data ?? []);
  const busy = bundledPreview.isPending || filePreview.isPending;

  return (
    <div className="flex flex-col gap-4">
      <Notice tone="info">La importación es siempre desde ficheros locales: FOOD OS no accede a Internet. Primero verás una vista previa; los datos existentes nunca se sobrescriben.</Notice>
      <div className="flex"><PolicyPicker value={policy} onChange={setPolicy} /></div>
      <Card>
        <CardTitle>Datasets incluidos (USDA FoodData Central)</CardTitle>
        <CardHint>Dominio público (CC0). Se importan desde el propio instalador, sin red.</CardHint>
        <ul className="mt-3 flex flex-col gap-3">
          {(bundled.data ?? []).map((d) => (
            <li key={d.id} className="flex items-center justify-between gap-3 rounded-md border border-line p-3">
              <div><p className="font-medium">{d.name}</p><p className="text-sm text-muted">{d.release} · {d.records.toLocaleString('es-ES')} registros</p></div>
              <Button variant="outline" disabled={busy} onClick={() => bundledPreview.mutate(d.id)} aria-label={`Vista previa de ${d.name}`}>Vista previa</Button>
            </li>
          ))}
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
        <div className="mt-3">
          <Button disabled={!fileSource || busy} onClick={() => filePreview.mutate()}>Elegir fichero y ver vista previa</Button>
        </div>
      </Card>

      {error && <Notice tone="danger">{error}</Notice>}
      {preview && (
        <FoodPreviewCard r={preview} source={srcById(preview.sourceId)} pending={confirm.isPending}
          onCancel={() => setPreview(null)} onConfirm={(ok) => confirm.mutate({ token: preview.token, ok })} />
      )}
      {jobId !== null && <ImportReport jobId={jobId} />}
    </div>
  );
}
