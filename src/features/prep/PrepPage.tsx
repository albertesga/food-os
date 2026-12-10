// Pantalla «Preparación» (Fase 8): batch cooking a partir del plan, registro de lotes y fichas
// oficiales de conservación con su fuente. La app no calcula caducidades ni inventa plazos.
import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ExternalLink, Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { isoDate } from '@/lib/planner';
import {
  batchSchema, METHOD_LABEL, prepApi, qtyText, shk, STORAGE_LABEL, type BatchTask, type BatchView, type GuidanceEntry, type PlanScope, type SafetyGuide, type Storage,
} from '@/lib/shopping';

function useGuide() {
  return useQuery({ queryKey: shk.guide, queryFn: prepApi.guide, staleTime: Infinity });
}

/** Ficha de conservación con procedencia. Sin plazo en la fuente → sin número. */
export function SafetyCard({ guide, entryId, preparedOn }: { guide: SafetyGuide; entryId: string | null; preparedOn?: string }) {
  const entry: GuidanceEntry | undefined = entryId ? guide.entries.find((e) => e.id === entryId) : undefined;
  const src = (id: string) => guide.sources.find((s) => s.id === id);
  const cite = (id: string) => {
    const s = src(id);
    return s ? `${s.publisher}, «${s.name}», consultado el ${s.retrievedOn}` : id;
  };
  return (
    <div className="space-y-2 rounded-xl bg-brand-soft/50 p-3 text-sm" role="region" aria-label="Conservación">
      {preparedOn && <p>Preparado el <strong>{preparedOn}</strong>.</p>}
      {entry ? (
        <>
          <p className="font-medium">{entry.titleEs}</p>
          {entry.fridge || entry.freezer ? (
            <ul>
              {entry.fridge && <li>Nevera: {entry.fridge}</li>}
              {entry.freezer && <li>Congelador: {entry.freezer}</li>}
            </ul>
          ) : (
            <p data-testid="no-duration">La fuente no indica un plazo de conservación para este alimento. No se muestra ningún valor genérico: sigue las reglas de manipulación.</p>
          )}
          {entry.handling.map((h) => <p key={h} className="text-xs">{h}</p>)}
          <p className="text-xs text-muted">Fuente: {cite(entry.sourceId)}.</p>
        </>
      ) : (
        <p>No hay ficha específica para este alimento: solo se aplican las reglas generales.</p>
      )}
      <p className="text-xs">{guide.conditions.fridge} {guide.conditions.freezer}</p>
      <details className="text-xs">
        <summary className="cursor-pointer">Manipulación segura</summary>
        <ul className="mt-1 list-disc space-y-0.5 pl-4">
          {guide.general.map((g) => <li key={g.text}>{g.text} <span className="text-muted">({src(g.sourceId)?.publisher.split(' (')[0] ?? g.sourceId})</span></li>)}
        </ul>
      </details>
    </div>
  );
}

function RecordForm({ task, guide, onDone }: { task: BatchTask | null; guide: SafetyGuide; onDone: () => void }) {
  const qc = useQueryClient();
  const [label, setLabel] = useState(task ? `${task.label} · ${METHOD_LABEL[task.method].toLowerCase()}` : '');
  const [preparedOn, setPreparedOn] = useState(isoDate(new Date()));
  const [qty, setQty] = useState(task?.cookedG != null ? String(Math.round(task.cookedG)) : task?.rawG != null ? String(Math.round(task.rawG)) : '');
  const [storage, setStorage] = useState<Storage>('fridge');
  const [expires, setExpires] = useState('');
  const [guidanceId, setGuidanceId] = useState<string>(task?.guidanceId ?? '');
  const [notes, setNotes] = useState('');
  const [err, setErr] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: () => {
      const p = batchSchema.safeParse({ label, preparedOn, quantityG: Number(qty.replace(',', '.')), expiresOn: expires || null });
      if (!p.success) throw new Error(p.error.issues[0]?.message ?? 'Datos no válidos.');
      return prepApi.record({
        foodId: task?.foodId ?? null,
        label: p.data.label,
        method: task?.method ?? 'cooked',
        preparedOn: p.data.preparedOn,
        quantityG: p.data.quantityG,
        storage,
        expiresOn: p.data.expiresOn,
        guidanceId: guidanceId || null,
        notes: notes.trim() || null,
        meals: (task?.uses ?? []).map((u) => ({ planEntryId: u.origin.entryId, mealId: null, label: `${u.origin.date} · ${u.origin.slotName} · ${u.origin.mealName}` })),
      });
    },
    onSuccess: () => { void qc.invalidateQueries({ queryKey: shk.prep }); onDone(); },
    onError: (e) => setErr(errorMessage(e)),
  });
  return (
    <Card className="space-y-3" role="form" aria-label="Registrar preparación">
      <CardTitle>Registrar preparación</CardTitle>
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label="Qué has preparado" htmlFor="b-label"><Input id="b-label" value={label} onChange={(e) => setLabel(e.target.value)} /></Field>
        <Field label="Fecha de preparación" htmlFor="b-date"><Input id="b-date" type="date" value={preparedOn} onChange={(e) => setPreparedOn(e.target.value)} /></Field>
        <Field label="Cantidad cocinada (g)" htmlFor="b-qty"><Input id="b-qty" inputMode="decimal" value={qty} onChange={(e) => setQty(e.target.value)} /></Field>
        <Field label="Dónde se guarda" htmlFor="b-storage">
          <select id="b-storage" className="h-11 rounded-xl border border-line bg-card px-3 text-sm" value={storage} onChange={(e) => setStorage(e.target.value as Storage)}>
            {(Object.keys(STORAGE_LABEL) as Storage[]).map((s) => <option key={s} value={s}>{STORAGE_LABEL[s]}</option>)}
          </select>
        </Field>
        <Field label="Caducidad (solo si la conoces)" hint="La app no la calcula." htmlFor="b-exp"><Input id="b-exp" type="date" value={expires} onChange={(e) => setExpires(e.target.value)} /></Field>
        <Field label="Ficha de conservación" htmlFor="b-guide">
          <select id="b-guide" className="h-11 rounded-xl border border-line bg-card px-3 text-sm" value={guidanceId} onChange={(e) => setGuidanceId(e.target.value)}>
            <option value="">Sin ficha específica</option>
            {guide.entries.map((g) => <option key={g.id} value={g.id}>{g.titleEs}</option>)}
          </select>
        </Field>
      </div>
      <Field label="Notas" htmlFor="b-notes"><Input id="b-notes" value={notes} onChange={(e) => setNotes(e.target.value)} /></Field>
      {task && task.uses.length > 0 && <CardHint>Comidas destino: {task.uses.map((u) => `${u.origin.date} ${u.origin.mealName}`).join(' · ')}</CardHint>}
      <SafetyCard guide={guide} entryId={guidanceId || null} preparedOn={preparedOn} />
      {err && <Notice tone="warn">{err}</Notice>}
      <div className="flex gap-2">
        <Button onClick={() => save.mutate()} disabled={save.isPending}>Guardar lote</Button>
        <Button variant="ghost" onClick={onDone}>Cancelar</Button>
      </div>
    </Card>
  );
}

function BatchPlanner({ guide, onRecord }: { guide: SafetyGuide; onRecord: (t: BatchTask | null) => void }) {
  const [date, setDate] = useState(isoDate(new Date()));
  const [kind, setKind] = useState<'week' | 'day'>('week');
  const scope: PlanScope = { kind, date };
  const q = useQuery({ queryKey: shk.batchPlan(`${kind}:${date}`), queryFn: () => prepApi.plan(scope) });
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-2">
        <Field label={kind === 'week' ? 'Semana que contiene' : 'Día'} htmlFor="bp-date"><Input id="bp-date" type="date" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
        <Button size="sm" variant={kind === 'week' ? 'default' : 'outline'} onClick={() => setKind('week')}>Semana</Button>
        <Button size="sm" variant={kind === 'day' ? 'default' : 'outline'} onClick={() => setKind('day')}>Día</Button>
        <Button size="sm" variant="outline" className="ml-auto" onClick={() => onRecord(null)}>Registrar otra preparación</Button>
      </div>
      {q.isLoading && <Loader2 className="animate-spin text-muted" />}
      {q.error && <Notice tone="warn">{errorMessage(q.error)}</Notice>}
      {q.data && q.data.groups.length === 0 && <CardHint>No hay ingredientes para cocinar en {q.data.entries} comidas planificadas pendientes.</CardHint>}
      {q.data?.groups.map((g) => (
        <Card key={g.method} className="space-y-2" role="region" aria-label={METHOD_LABEL[g.method]}>
          <CardTitle>{METHOD_LABEL[g.method]}</CardTitle>
          <CardHint>
            {g.minutes > 0 ? `≈ ${g.minutes} min con tus tiempos de preparación` : 'Sin tiempos de preparación'}
            {g.withoutMinutes > 0 ? ` · ${g.withoutMinutes} sin dato (no cuentan como 0)` : ''}
          </CardHint>
          <ul className="space-y-2">
            {g.tasks.map((t) => (
              <li key={`${t.key}-${t.method}`} className="rounded-xl border border-line p-2 text-sm">
                <div className="flex flex-wrap items-center gap-2">
                  <strong>{t.label}</strong>
                  {t.cookedG != null && <span>{qtyText(t.cookedG, 'g', 0)} cocinados{t.cookedPartial ? ' (parcial)' : ''}</span>}
                  {t.rawG != null && <span className="text-muted">≈ {qtyText(t.rawG, 'g', 0)} en crudo{t.rawPartial ? ' (parcial: falta rendimiento en algún uso)' : ''}</span>}
                  {t.rawG == null && t.cookedG != null && <span className="text-xs text-warn">Sin rendimiento: no se calcula el crudo.</span>}
                  <span className="text-xs text-muted">{t.minutes != null ? `${t.minutes} min` : 'tiempo sin dato'}</span>
                  <Button size="sm" variant="outline" className="ml-auto" onClick={() => onRecord(t)}>Registrar lote</Button>
                </div>
                <p className="text-xs text-muted">Para: {t.uses.map((u) => `${u.origin.date} ${u.origin.slotName} (${u.origin.mealName})`).join(' · ')}</p>
                <details className="mt-1"><summary className="cursor-pointer text-xs">Conservación</summary><SafetyCard guide={guide} entryId={t.guidanceId} /></details>
              </li>
            ))}
          </ul>
        </Card>
      ))}
    </div>
  );
}

function Batches({ guide }: { guide: SafetyGuide }) {
  const qc = useQueryClient();
  const [all, setAll] = useState(false);
  const q = useQuery({ queryKey: shk.batches(all), queryFn: () => prepApi.batches(all) });
  const ev = useMutation({
    mutationFn: ({ b, kind }: { b: BatchView; kind: 'consumed' | 'discarded' }) => prepApi.addEvent(b.id, kind),
    onSuccess: () => void qc.invalidateQueries({ queryKey: shk.prep }),
  });
  return (
    <div className="space-y-3">
      <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={all} onChange={(e) => setAll(e.target.checked)} />Mostrar también consumidos y descartados</label>
      {(q.data ?? []).length === 0 && <CardHint>No hay lotes registrados.</CardHint>}
      {q.data?.map((b) => (
        <Card key={b.id} className="space-y-2" aria-label={b.label}>
          <div className="flex flex-wrap items-center gap-2">
            <CardTitle>{b.label}</CardTitle>
            <span className="text-sm">{qtyText(b.quantityG, 'g', 0)} · {STORAGE_LABEL[b.storage]}</span>
            <span className="text-sm text-muted">{b.expiresOn ? `Caducidad indicada por ti: ${b.expiresOn}` : 'Sin caducidad indicada'}</span>
            {b.active ? (
              <div className="ml-auto flex gap-2">
                <Button size="sm" variant="outline" onClick={() => ev.mutate({ b, kind: 'consumed' })}>Consumido</Button>
                <Button size="sm" variant="ghost" onClick={() => ev.mutate({ b, kind: 'discarded' })}>Descartado</Button>
              </div>
            ) : <span className="ml-auto text-xs text-muted">{b.events.find((e) => e.kind !== 'note')?.kind === 'consumed' ? 'Consumido' : 'Descartado'}</span>}
          </div>
          {b.meals.length > 0 && <CardHint>Para: {b.meals.map((m) => m.label).join(' · ')}</CardHint>}
          {b.notes && <p className="text-sm">{b.notes}</p>}
          <SafetyCard guide={guide} entryId={b.guidanceId} preparedOn={b.preparedOn} />
        </Card>
      ))}
    </div>
  );
}

function GuidePanel({ guide }: { guide: SafetyGuide }) {
  return (
    <div className="space-y-3">
      <Notice>{guide.note}</Notice>
      {guide.entries.map((e) => (
        <Card key={e.id}><SafetyCard guide={guide} entryId={e.id} /></Card>
      ))}
      <Card className="space-y-1">
        <CardTitle>Fuentes</CardTitle>
        <ul className="text-sm">
          {guide.sources.map((s) => (
            <li key={s.id}>{s.publisher}: «{s.name}» · consultado el {s.retrievedOn} · <span className="inline-flex items-center gap-1 break-all text-muted">{s.url}<ExternalLink className="size-3" /></span></li>
          ))}
        </ul>
      </Card>
    </div>
  );
}

export function PrepPage() {
  const guide = useGuide();
  const [tab, setTab] = useState<'plan' | 'batches' | 'guide'>('plan');
  const [recording, setRecording] = useState<{ task: BatchTask | null } | null>(null);
  if (guide.error) return <div className="p-6"><Notice tone="danger">{errorMessage(guide.error)}</Notice></div>;
  if (!guide.data) return <div className="p-6"><Loader2 className="animate-spin text-muted" /></div>;
  const tabs: [typeof tab, string][] = [['plan', 'Batch cooking'], ['batches', 'Lotes preparados'], ['guide', 'Seguridad alimentaria']];
  return (
    <div className="mx-auto max-w-5xl space-y-4 p-6">
      <div className="flex items-center gap-3">
        <h1 className="text-xl font-semibold">Preparación</h1>
        <div role="tablist" className="flex gap-2">
          {tabs.map(([k, l]) => <Button key={k} role="tab" aria-selected={tab === k} size="sm" variant={tab === k ? 'default' : 'outline'} onClick={() => setTab(k)}>{l}</Button>)}
        </div>
      </div>
      {recording ? (
        <RecordForm task={recording.task} guide={guide.data} onDone={() => { setRecording(null); setTab('batches'); }} />
      ) : tab === 'plan' ? (
        <BatchPlanner guide={guide.data} onRecord={(t) => setRecording({ task: t })} />
      ) : tab === 'batches' ? <Batches guide={guide.data} /> : <GuidePanel guide={guide.data} />}
    </div>
  );
}
