import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Bar, BarChart, CartesianGrid, Cell, Line, LineChart, ReferenceLine, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { ArrowRight, Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { useNav } from '@/lib/nav';
import { METRIC_ORDER, parseIso, WEEKDAYS } from '@/lib/planner';
import { measurementSchema, tk, trackingApi, type DayPoint } from '@/lib/tracking';
import { longDay, todayIso } from '@/lib/week';
import { fmt } from '@/lib/utils';
import { niceTicks } from './ticks';

const ENERGY = METRIC_ORDER.indexOf('energy_kcal');
const PROTEIN = METRIC_ORDER.indexOf('protein_g');
const AXIS = { fontSize: 12, fill: 'var(--color-muted)' };
const dayName = (date: string) => WEEKDAYS[(parseIso(date).getDay() + 6) % 7];

function Tip({ active, payload, unit }: { active?: boolean; payload?: { payload: { date: string; value: number | null } }[]; unit: string }) {
  const p = active ? payload?.[0]?.payload : null;
  if (!p) return null;
  return (
    <div className="rounded-xl bg-ink px-3 py-2 text-xs text-white shadow-lg">
      <p className="font-semibold tabular-nums">{p.value == null ? 'Sin registros' : `${fmt(p.value, unit === 'kg' ? 1 : 0)} ${unit}`}</p>
      <p className="text-white/75">{longDay(p.date)}</p>
    </div>
  );
}

/** Siete días de una métrica con su objetivo. Días sin registro: hueco, nunca cero. */
function WeekBars({ days, metric, unit, title, color }: { days: DayPoint[]; metric: number; unit: string; title: string; color: string }) {
  const today = todayIso();
  const data = days.map((d) => ({ date: d.date, value: d.hasLog ? d.registered[metric]?.value ?? null : null }));
  const target = days[days.length - 1]?.targets[metric] ?? null;
  const logged = data.filter((d) => d.value != null);
  const ticks = niceTicks(Math.max(target ?? 0, ...logged.map((d) => d.value!)) * 1.02);
  return (
    <section aria-label={title} className="rounded-3xl bg-card p-6">
      <h2 className="text-xl font-bold">{title}</h2>
      <p className="mb-3 text-sm text-muted">{target != null ? `Línea: tu objetivo, ${fmt(target)} ${unit} al día` : 'Sin objetivo definido'}</p>
      {logged.length === 0 ? <p className="py-14 text-center text-sm text-muted">Registra tus comidas y aquí verás la semana.</p> : (
        <div className="h-56" role="img" aria-label={`${title}: ${data.map((d) => `${dayName(d.date)} ${d.value == null ? 'sin registros' : `${fmt(d.value)} ${unit}`}`).join(', ')}`}>
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={data} margin={{ top: 12, right: 4, bottom: 0, left: 4 }}>
              <CartesianGrid vertical={false} stroke="var(--color-line)" />
              <XAxis dataKey="date" tickFormatter={dayName} tick={AXIS} tickLine={false} axisLine={{ stroke: 'var(--color-line)' }} />
              <YAxis tick={AXIS} tickLine={false} axisLine={false} width={44} domain={[0, ticks[ticks.length - 1]]} ticks={ticks} tickFormatter={(v: number) => fmt(v)} />
              <Tooltip cursor={{ fill: 'var(--color-brand-soft)', opacity: 0.6 }} content={<Tip unit={unit} />} />
              <Bar dataKey="value" maxBarSize={28} radius={[4, 4, 0, 0]} isAnimationActive={false}>
                {data.map((d) => <Cell key={d.date} fill={color} fillOpacity={d.date === today ? 0.45 : 1} />)}
              </Bar>
              {target != null && <ReferenceLine y={target} stroke="var(--color-ink)" strokeDasharray="4 4" strokeWidth={1.5} />}
            </BarChart>
          </ResponsiveContainer>
        </div>
      )}
      <p className="mt-2 text-xs text-muted">Solo lo registrado. El día de hoy, más claro, aún no ha terminado.</p>
    </section>
  );
}

function Weight() {
  const qc = useQueryClient();
  const today = todayIso();
  const q = useQuery({ queryKey: tk.body('days90', today), queryFn: () => trackingApi.measurements('days90', today) });
  const [value, setValue] = useState('');
  const add = useMutation({
    mutationFn: () => {
      const m = measurementSchema.safeParse({ date: today, kind: 'weight', label: null, value: Number(value.replace(',', '.')), note: null });
      if (!m.success) throw new Error(m.error.issues[0]?.message ?? 'Peso no válido.');
      return trackingApi.addMeasurement(m.data);
    },
    onSuccess: () => { setValue(''); void qc.invalidateQueries({ queryKey: tk.all }); },
  });
  const points = q.data?.series.find((s) => s.kind === 'weight')?.points ?? [];
  const last = points[points.length - 1];
  return (
    <section aria-label="Tu peso" className="rounded-3xl bg-card p-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 className="text-xl font-bold">Tu peso</h2>
          <p className="text-sm text-muted">{last ? `Último: ${fmt(last.value, 1)} kg, ${longDay(last.date).toLowerCase()}` : 'Opcional. Se guarda solo en este equipo.'}</p>
        </div>
        <form className="flex items-center gap-2" onSubmit={(e) => { e.preventDefault(); if (value) add.mutate(); }}>
          <Input aria-label="Peso de hoy en kg" inputMode="decimal" placeholder="Hoy, kg" value={value} onChange={(e) => setValue(e.target.value)} className="h-10 w-28" />
          <Button type="submit" variant="outline" disabled={!value || add.isPending}>Apuntar</Button>
        </form>
      </div>
      {add.error && <p role="alert" className="mt-2 text-sm text-danger">{errorMessage(add.error)}</p>}
      {points.length >= 2 && (
        <div className="mt-4 h-48" role="img" aria-label={`Peso de los últimos 90 días: de ${fmt(points[0].value, 1)} a ${fmt(last.value, 1)} kg`}>
          <ResponsiveContainer width="100%" height="100%">
            <LineChart data={points.map((p) => ({ date: p.date, value: p.value }))} margin={{ top: 8, right: 12, bottom: 0, left: 4 }}>
              <CartesianGrid vertical={false} stroke="var(--color-line)" />
              <XAxis dataKey="date" tickFormatter={(d: string) => parseIso(d).toLocaleDateString('es-ES', { day: 'numeric', month: 'short' })} tick={AXIS} tickLine={false} axisLine={{ stroke: 'var(--color-line)' }} minTickGap={40} />
              <YAxis domain={['dataMin - 1', 'dataMax + 1']} tick={AXIS} tickLine={false} axisLine={false} width={44} tickFormatter={(v: number) => fmt(v)} tickCount={4} />
              <Tooltip cursor={{ stroke: 'var(--color-muted)' }} content={<Tip unit="kg" />} />
              <Line dataKey="value" stroke="var(--color-brand)" strokeWidth={2} dot={{ r: 4, fill: 'var(--color-brand)', stroke: 'var(--color-card)', strokeWidth: 2 }} isAnimationActive={false} />
            </LineChart>
          </ResponsiveContainer>
        </div>
      )}
    </section>
  );
}

export function ProgressPage() {
  const today = todayIso();
  const go = useNav((s) => s.go);
  const q = useQuery({ queryKey: tk.analytics('days7', today), queryFn: () => trackingApi.analytics('days7', today) });
  if (q.error) return <div className="p-8"><Notice tone="danger">{errorMessage(q.error)}</Notice></div>;
  if (!q.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  const a = q.data;
  return (
    <div className="mx-auto max-w-6xl space-y-6 px-8 py-7">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-4xl font-extrabold">Tu progreso</h1>
          <p className="mt-1 text-muted">Últimos 7 días: {a.daysLogged === 0 ? 'sin registros todavía' : `${a.daysLogged} ${a.daysLogged === 1 ? 'día' : 'días'} con comidas registradas`}.</p>
        </div>
        <Button variant="ghost" onClick={() => go('dashboard')}>Ver todo el detalle <ArrowRight /></Button>
      </header>
      <div className="grid gap-6 lg:grid-cols-2">
        <WeekBars days={a.days} metric={ENERGY} unit="kcal" title="Energía" color="var(--color-brand)" />
        <WeekBars days={a.days} metric={PROTEIN} unit="g" title="Proteína" color="var(--color-protein)" />
      </div>
      <Weight />
    </div>
  );
}
