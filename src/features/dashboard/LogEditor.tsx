import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, Replace, Trash2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardTitle } from '@/components/ui/card';
import { Segmented } from '@/components/ui/choice';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { mealApi } from '@/lib/meals';
import { plk } from '@/lib/planner';
import {
  SOURCE_LABEL, timeSchema, tk, trackingApi,
  type IntakeSource, type LogDraft, type LogInput, type LogItem, type SlotBrief, type ValueKind,
} from '@/lib/tracking';
import { fmt } from '@/lib/utils';
import { FoodSearch } from './FoodSearch';
import { portionLabelEs } from '@/lib/portionLabel';

export type EditorMode =
  | { mode: 'plan'; planEntryId: number }
  | { mode: 'saved' }
  | { mode: 'built' }
  | { mode: 'food' }
  | { mode: 'correct'; intakeId: number };

interface Row { item: LogItem; name: string }

const TITLES: Record<EditorMode['mode'], string> = {
  plan: 'Registrar comida del plan',
  saved: 'Registrar comida guardada',
  built: 'Construir comida',
  food: 'Añadir alimento',
  correct: 'Corregir registro',
};

function sourceOf(m: EditorMode, draft: LogDraft | null): IntakeSource {
  if (m.mode === 'correct') return draft?.source ?? 'built';
  return ({ plan: 'plan', saved: 'saved_meal', built: 'built', food: 'food' } as const)[m.mode];
}

/** Formulario de registro. Las cantidades se envían al backend, que calcula con el motor (Fase 3). */
export function LogEditor({ target, date, slots, defaultTime, onClose }: { target: EditorMode; date: string; slots: SlotBrief[]; defaultTime: string; onClose: () => void }) {
  const qc = useQueryClient();
  const [draft, setDraft] = useState<LogDraft | null>(null);
  const [rows, setRows] = useState<Row[]>([]);
  const [kind, setKind] = useState<ValueKind>('consumed');
  const [logDate, setLogDate] = useState(date);
  const [time, setTime] = useState(defaultTime);
  const [slot, setSlot] = useState<string>('');
  const [label, setLabel] = useState('');
  const [note, setNote] = useState('');
  const [saveAs, setSaveAs] = useState('');
  const [mealId, setMealId] = useState<number | null>(null);
  const [servings, setServings] = useState(1);
  const [replacing, setReplacing] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const source = sourceOf(target, draft);

  const meals = useQuery({ queryKey: ['tracking', 'meals'], queryFn: () => mealApi.list({}), enabled: target.mode === 'saved' });

  function applyDraft(d: LogDraft) {
    setDraft(d);
    setRows(d.items.map((item, k) => ({ item, name: d.itemNames[k] ?? item.foodId })));
    if (d.timeHhmm) setTime(d.timeHhmm);
    if (d.date) setLogDate(d.date);
    if (d.slotPosition != null) setSlot(String(d.slotPosition));
    if (d.valueKind) setKind(d.valueKind);
    if (d.source === 'built') setLabel(d.label);
    if (d.servings != null) setServings(d.servings);
  }

  const load = useMutation({
    mutationFn: () => {
      if (target.mode === 'plan') return trackingApi.draft({ planEntryId: target.planEntryId });
      if (target.mode === 'correct') return trackingApi.intakeDraft(target.intakeId);
      return trackingApi.draft({ mealId, servings });
    },
    onSuccess: applyDraft,
    onError: (e) => setError(errorMessage(e)),
  });
  useEffect(() => {
    if (target.mode === 'plan' || target.mode === 'correct') load.mutate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    if (target.mode === 'saved' && mealId != null) load.mutate();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mealId, servings]);

  const save = useMutation({
    mutationFn: () => {
      const t = timeSchema.safeParse(time);
      if (!t.success) throw new Error('Hora no válida (HH:MM).');
      if (rows.length === 0) throw new Error('Añade al menos un alimento.');
      const input: LogInput = {
        source,
        valueKind: kind,
        date: logDate,
        timeHhmm: time,
        slotPosition: source === 'plan' ? null : slot === '' ? null : Number(slot),
        planEntryId: source === 'plan' ? draft?.planEntryId ?? null : null,
        mealId: source === 'saved_meal' ? draft?.mealId ?? mealId : null,
        servings: source === 'saved_meal' ? servings : null,
        mealVersionId: source === 'saved_meal' ? draft?.versionId ?? null : null,
        label: source === 'built' ? label || null : null,
        items: rows.map((r) => r.item),
        note: note.trim() || null,
        saveAsMeal: (source === 'built' || source === 'food') && target.mode !== 'correct' && saveAs.trim() ? saveAs.trim() : null,
      };
      return target.mode === 'correct' ? trackingApi.correct(target.intakeId, input) : trackingApi.log(input);
    },
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: tk.all });
      void qc.invalidateQueries({ queryKey: plk.all });
      onClose();
    },
    onError: (e) => setError(errorMessage(e)),
  });

  const setAmount = (k: number, amount: number) =>
    setRows((rs) => rs.map((r, i) => (i === k ? { ...r, item: { ...r.item, quantity: { ...r.item.quantity, amount } } } : r)));
  const plannedName = (r: Row) => (r.item.plannedPosition != null ? draft?.planned[r.item.plannedPosition] : undefined);
  const onlyOne = source === 'food';

  return (
    <Card className="fixed inset-x-4 top-10 z-20 mx-auto flex max-h-[85vh] max-w-3xl flex-col gap-4 overflow-auto shadow-xl" role="dialog" aria-label={TITLES[target.mode]}>
      <div className="flex items-center justify-between">
        <CardTitle>{TITLES[target.mode]}{draft && source !== 'built' && source !== 'food' ? ` · ${draft.label}` : ''}</CardTitle>
        <Button variant="ghost" size="icon" aria-label="Cerrar" onClick={onClose}><X /></Button>
      </div>
      {target.mode === 'correct' && <Notice>El registro actual se anula (se conserva en el histórico) y se guarda uno nuevo con estos datos.</Notice>}
      {load.isPending && <Loader2 className="animate-spin text-muted" />}

      {target.mode === 'saved' && (
        <div className="grid gap-3 sm:grid-cols-[1fr_8rem]">
          <Field label="Comida guardada" htmlFor="log-meal">
            <select id="log-meal" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={mealId ?? ''} onChange={(e) => setMealId(e.target.value ? Number(e.target.value) : null)}>
              <option value="">Elige una comida…</option>
              {meals.data?.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}
            </select>
          </Field>
          <Field label="Raciones" htmlFor="log-servings">
            <Input id="log-servings" type="number" min={0.25} max={20} step={0.25} value={servings} onChange={(e) => setServings(Number(e.target.value) || 1)} />
          </Field>
        </div>
      )}

      <div className="grid gap-3 sm:grid-cols-3">
        {source !== 'plan' && (
          <Field label="Fecha" htmlFor="log-date"><Input id="log-date" type="date" value={logDate} onChange={(e) => setLogDate(e.target.value)} /></Field>
        )}
        <Field label="Hora" htmlFor="log-time"><Input id="log-time" value={time} onChange={(e) => setTime(e.target.value)} placeholder="HH:MM" /></Field>
        {source !== 'plan' && (
          <Field label="Franja" htmlFor="log-slot">
            <select id="log-slot" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={slot} onChange={(e) => setSlot(e.target.value)}>
              <option value="">Sin franja</option>
              {slots.map((s) => <option key={s.position} value={s.position}>{s.name}</option>)}
            </select>
          </Field>
        )}
      </div>

      <Segmented<ValueKind> label="Tipo de valor" value={kind} onChange={setKind} options={[{ value: 'consumed', label: 'Pesado' }, { value: 'estimated', label: 'Estimado (a ojo)' }]} />

      {source === 'built' && (
        <Field label="Nombre del registro (opcional)" htmlFor="log-label"><Input id="log-label" value={label} maxLength={120} onChange={(e) => setLabel(e.target.value)} placeholder="Comida libre" /></Field>
      )}

      <div className="flex flex-col gap-2">
        <p className="text-sm font-medium">Alimentos ({SOURCE_LABEL[source]})</p>
        {rows.length === 0 && <p className="text-sm text-muted">Sin alimentos todavía.</p>}
        <ul className="flex flex-col gap-2">
          {rows.map((r, k) => {
            const pl = plannedName(r);
            return (
              <li key={k} className="flex flex-wrap items-center gap-2 rounded-xl border border-line p-2 text-sm">
                <span className="min-w-40 flex-1">
                  {r.name}
                  {pl && pl.foodId !== r.item.foodId && <span className="block text-xs text-warn">Sustituye a {pl.foodName}</span>}
                  {pl && pl.foodId === r.item.foodId && <span className="block text-xs text-muted">Plan: {fmt(pl.edible)} g comestibles</span>}
                  {!pl && draft && draft.planned.length > 0 && <span className="block text-xs text-accent">Añadido</span>}
                </span>
                <span className="flex items-center gap-1">
                  <Input aria-label={`Cantidad de ${r.name}`} className="w-24" type="number" min={0.1} step={1} value={r.item.quantity.amount} onChange={(e) => setAmount(k, Number(e.target.value))} />
                  <span className="text-xs text-muted">{r.item.quantity.unit === 'portion' ? (r.item.quantity.portionLabel ? portionLabelEs(r.item.quantity.portionLabel) : 'ración') : r.item.quantity.unit}</span>
                </span>
                <Button variant="ghost" size="sm" onClick={() => setReplacing(replacing === k ? null : k)}><Replace /> Sustituir</Button>
                {!onlyOne && <Button variant="ghost" size="sm" aria-label={`Quitar ${r.name}`} onClick={() => setRows((rs) => rs.filter((_, i) => i !== k))}><Trash2 /></Button>}
                {replacing === k && (
                  <div className="w-full">
                    <FoodSearch label={`Sustituir ${r.name} por…`} onPick={(f) => {
                      setRows((rs) => rs.map((x, i) => (i === k ? { name: f.name, item: { ...x.item, foodId: f.id, role: null, allocation: [], quantity: { amount: x.item.quantity.unit === 'portion' ? 100 : x.item.quantity.amount, unit: f.basis === 'per_100ml' ? 'ml' : 'g' } } } : x)));
                      setReplacing(null);
                    }} />
                  </div>
                )}
              </li>
            );
          })}
        </ul>
        {!(onlyOne && rows.length >= 1) && (
          <FoodSearch label="Añadir alimento…" onPick={(f) => setRows((rs) => [...rs, { name: f.name, item: { foodId: f.id, quantity: { amount: 100, unit: f.basis === 'per_100ml' ? 'ml' : 'g' }, plannedPosition: null } }])} />
        )}
        {draft && draft.planned.some((_, p) => !rows.some((r) => r.item.plannedPosition === p)) && (
          <p className="text-xs text-muted">Quitados del plan: {draft.planned.filter((_, p) => !rows.some((r) => r.item.plannedPosition === p)).map((p) => p.foodName).join(', ')}</p>
        )}
      </div>

      {(source === 'built' || source === 'food') && target.mode !== 'correct' && (
        <Field label="Guardar también como comida (opcional)" htmlFor="log-save-as" hint="Se guarda en Platos para reutilizarla.">
          <Input id="log-save-as" value={saveAs} maxLength={120} onChange={(e) => setSaveAs(e.target.value)} placeholder="Nombre de la comida" />
        </Field>
      )}
      <Field label="Nota (opcional)" htmlFor="log-note"><Input id="log-note" value={note} maxLength={1000} onChange={(e) => setNote(e.target.value)} /></Field>
      {error && <Notice tone="danger">{error}</Notice>}
      <div className="flex justify-end gap-2">
        <Button variant="outline" onClick={onClose}>Cancelar</Button>
        <Button onClick={() => { setError(null); save.mutate(); }} disabled={save.isPending || rows.length === 0}>
          {save.isPending && <Loader2 className="animate-spin" />}{target.mode === 'correct' ? 'Guardar corrección' : 'Registrar'}
        </Button>
      </div>
    </Card>
  );
}
