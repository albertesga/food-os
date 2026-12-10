import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CartesianGrid, Legend, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Segmented } from '@/components/ui/choice';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { MEASUREMENT_LABEL, measurementSchema, PERIOD_LABEL, tk, trackingApi, type MeasurementKind, type Period } from '@/lib/tracking';
import { cn, fmt } from '@/lib/utils';
import { todayIso } from './format';

const KINDS = Object.keys(MEASUREMENT_LABEL) as MeasurementKind[];
const PERIODS = (Object.keys(PERIOD_LABEL) as Period[]).map((p) => ({ value: p, label: PERIOD_LABEL[p] }));

/** Medidas corporales opcionales: separadas de los registros de nutrición. Solo en local. */
export function BodyView() {
  const qc = useQueryClient();
  const today = todayIso();
  const [period, setPeriod] = useState<Period>('days90');
  const [form, setForm] = useState({ date: today, kind: 'weight' as MeasurementKind, label: '', value: '', note: '' });
  const [error, setError] = useState<string | null>(null);
  const q = useQuery({ queryKey: tk.body(period, today), queryFn: () => trackingApi.measurements(period, today) });
  const add = useMutation({
    mutationFn: () => {
      const parsed = measurementSchema.safeParse({
        date: form.date, kind: form.kind, label: form.kind === 'other' ? form.label.trim() || null : null,
        value: Number(form.value.replace(',', '.')), note: form.note.trim() || null,
      });
      if (!parsed.success) throw new Error(parsed.error.issues[0]?.message ?? 'Datos no válidos.');
      return trackingApi.addMeasurement(parsed.data);
    },
    onSuccess: () => { setForm((f) => ({ ...f, value: '', note: '' })); setError(null); void qc.invalidateQueries({ queryKey: tk.all }); },
    onError: (e) => setError(errorMessage(e)),
  });
  const voidIt = useMutation({ mutationFn: (id: number) => trackingApi.voidMeasurement(id), onSuccess: () => void qc.invalidateQueries({ queryKey: tk.all }) });

  return (
    <div className="flex flex-col gap-4">
      <Notice>Medidas opcionales. Se guardan solo en este equipo, separadas de los registros de comida.</Notice>
      <Card className="flex flex-col gap-3" aria-label="Nueva medida">
        <CardTitle>Nueva medida</CardTitle>
        <div className="grid gap-3 sm:grid-cols-5">
          <Field label="Fecha" htmlFor="m-date"><Input id="m-date" type="date" value={form.date} onChange={(e) => setForm({ ...form, date: e.target.value })} /></Field>
          <Field label="Medida" htmlFor="m-kind">
            <select id="m-kind" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={form.kind} onChange={(e) => setForm({ ...form, kind: e.target.value as MeasurementKind })}>
              {KINDS.map((k) => <option key={k} value={k}>{MEASUREMENT_LABEL[k]}</option>)}
            </select>
          </Field>
          {form.kind === 'other' && <Field label="Cuál" htmlFor="m-label"><Input id="m-label" value={form.label} maxLength={40} onChange={(e) => setForm({ ...form, label: e.target.value })} /></Field>}
          <Field label={`Valor (${form.kind === 'weight' ? 'kg' : 'cm'})`} htmlFor="m-value"><Input id="m-value" inputMode="decimal" value={form.value} onChange={(e) => setForm({ ...form, value: e.target.value })} /></Field>
          <Field label="Nota" htmlFor="m-note"><Input id="m-note" value={form.note} maxLength={500} onChange={(e) => setForm({ ...form, note: e.target.value })} /></Field>
        </div>
        {error && <Notice tone="danger">{error}</Notice>}
        <Button className="self-start" onClick={() => add.mutate()} disabled={!form.value || add.isPending}>Guardar medida</Button>
      </Card>

      <Segmented<Period> label="Periodo" value={period} onChange={setPeriod} options={PERIODS} />
      {!q.data ? <Loader2 className="animate-spin text-muted" /> : (
        <>
          <Notice tone="warn">{q.data.notice}</Notice>
          {q.data.series.length === 0 && <p className="text-sm text-muted">Sin medidas en el periodo.</p>}
          {q.data.series.map((s) => (
            <Card key={`${s.kind}-${s.label ?? ''}`} className="flex flex-col gap-2" aria-label={`Serie ${s.label ?? MEASUREMENT_LABEL[s.kind]}`}>
              <CardTitle>{s.label ?? MEASUREMENT_LABEL[s.kind]} ({s.unit})</CardTitle>
              <CardHint>Valor medido (último del día) y media móvil de los últimos 7 valores.</CardHint>
              <div className="h-48">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart data={s.points.map((p) => ({ ...p, label: p.date.slice(5) }))}>
                    <CartesianGrid stroke="var(--color-line)" />
                    <XAxis dataKey="label" fontSize={11} />
                    <YAxis domain={['auto', 'auto']} fontSize={11} width={50} />
                    <Tooltip />
                    <Legend />
                    <Line name="Medido" dataKey="value" stroke="var(--color-brand)" isAnimationActive={false} />
                    <Line name="Media móvil 7" dataKey="sma7" stroke="var(--color-accent)" dot={false} connectNulls isAnimationActive={false} />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </Card>
          ))}
          {q.data.measurements.length > 0 && (
            <Card className="flex flex-col gap-2" aria-label="Medidas registradas">
              <CardTitle>Medidas registradas</CardTitle>
              <ul className="text-sm">
                {q.data.measurements.map((m) => (
                  <li key={m.id} className={cn('flex items-center gap-2 border-t border-line/60 py-1', m.voided && 'text-muted line-through')}>
                    <span className="tabular-nums">{m.date}</span>
                    <span>{m.label ?? MEASUREMENT_LABEL[m.kind]}</span>
                    <span className="tabular-nums">{fmt(m.value, 1)} {m.unit}</span>
                    {m.note && <span className="text-xs text-muted">{m.note}</span>}
                    {!m.voided && <Button size="sm" variant="ghost" className="ml-auto" onClick={() => voidIt.mutate(m.id)}>Anular</Button>}
                  </li>
                ))}
              </ul>
            </Card>
          )}
        </>
      )}
    </div>
  );
}
