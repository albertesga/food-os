import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Bar, BarChart, CartesianGrid, Legend, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { ChevronLeft, ChevronRight, Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { addDays, dayLabel, PLAN_METRICS, weekStart } from '@/lib/planner';
import { CHANGE_LABEL, tk, trackingApi, type CompareMetric } from '@/lib/tracking';
import { fmt } from '@/lib/utils';
import { todayIso } from './format';

const cell = (v: number | null, partial: boolean) => (v == null ? 'Sin dato' : `${fmt(v)}${partial ? '*' : ''}`);

/** Plan vs real: planificado (plan) frente a registrado, por día de una semana. */
export function CompareView() {
  const [from, setFrom] = useState(weekStart(todayIso()));
  const to = addDays(from, 6);
  const q = useQuery({ queryKey: tk.compare(from, to), queryFn: () => trackingApi.planVsActual(from, to) });
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-2">
        <Button variant="ghost" size="icon" aria-label="Semana anterior" onClick={() => setFrom(addDays(from, -7))}><ChevronLeft /></Button>
        <h2 className="text-lg font-semibold">Semana del {dayLabel(from)}</h2>
        <Button variant="ghost" size="icon" aria-label="Semana siguiente" onClick={() => setFrom(addDays(from, 7))}><ChevronRight /></Button>
      </div>
      {q.error && <Notice tone="danger">{errorMessage(q.error)}</Notice>}
      {!q.data ? <Loader2 className="animate-spin text-muted" /> : (
        <>
          <Card className="flex flex-col gap-2" aria-label="Energía planificada y registrada">
            <CardTitle>Energía: planificada vs registrada</CardTitle>
            <CardHint>Planificado = todas las comidas del plan del día. Registrado = consumido + estimado. * = datos parciales.</CardHint>
            <div className="h-52">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={q.data.days.map((d) => ({ day: d.date.slice(5), planned: d.metrics[0].planned, registered: d.metrics[0].registered }))}>
                  <CartesianGrid stroke="var(--color-line)" />
                  <XAxis dataKey="day" fontSize={11} />
                  <YAxis fontSize={11} unit=" kcal" width={70} />
                  <Tooltip />
                  <Legend />
                  <Bar name="Planificado" dataKey="planned" fill="var(--color-muted)" isAnimationActive={false} />
                  <Bar name="Registrado" dataKey="registered" fill="var(--color-brand)" isAnimationActive={false} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </Card>
          <Card className="flex flex-col gap-2 overflow-auto" aria-label="Macros planificados y registrados">
            <CardTitle>Calorías y macros por día</CardTitle>
            <table className="w-full text-sm">
              <thead className="text-xs text-muted">
                <tr><th className="text-left font-normal">Día</th>{q.data.totals.slice(0, 4).map((m) => <th key={m.metric} className="text-right font-normal">{PLAN_METRICS[m.metric].label} plan / real</th>)}<th className="text-right font-normal">Comidas</th></tr>
              </thead>
              <tbody>
                {q.data.days.map((d) => (
                  <tr key={d.date} className="border-t border-line/60">
                    <td className="py-1 first-letter:uppercase">{dayLabel(d.date)}</td>
                    {d.metrics.slice(0, 4).map((m: CompareMetric) => <td key={m.metric} className="text-right tabular-nums">{cell(m.planned, m.plannedPartial)} / {cell(m.registered, m.registeredPartial)}</td>)}
                    <td className="text-right text-xs text-muted">{d.meals.consumed}/{d.meals.planned} registradas · {d.meals.skipped} omitidas · {d.meals.pending} pendientes · {d.meals.unplanned} sin plan</td>
                  </tr>
                ))}
                <tr className="border-t border-line font-medium">
                  <td className="py-1">Semana</td>
                  {q.data.totals.slice(0, 4).map((m) => <td key={m.metric} className="text-right tabular-nums">{cell(m.planned, m.plannedPartial)} / {cell(m.registered, m.registeredPartial)}</td>)}
                  <td className="text-right text-xs">{q.data.meals.consumed}/{q.data.meals.planned} registradas · {q.data.meals.skipped} omitidas · {q.data.meals.unplanned} sin plan</td>
                </tr>
              </tbody>
            </table>
          </Card>
          <Card className="flex flex-col gap-2" aria-label="Ingredientes planificados y reales">
            <CardTitle>Ingredientes: planificado vs real</CardTitle>
            <CardHint>Gramos de peso comestible.</CardHint>
            {q.data.changes.length === 0 ? <p className="text-sm text-muted">Sin cambios respecto al plan.</p> : (
              <table className="w-full text-sm">
                <thead className="text-xs text-muted"><tr><th className="text-left font-normal">Día</th><th className="text-left font-normal">Comida</th><th className="text-left font-normal">Cambio</th><th className="text-left font-normal">Plan</th><th className="text-left font-normal">Real</th></tr></thead>
                <tbody>
                  {q.data.changes.map((c, k) => (
                    <tr key={k} className="border-t border-line/60">
                      <td className="py-1">{c.date.slice(5)}</td>
                      <td>{c.meal}</td>
                      <td>{CHANGE_LABEL[c.change]}</td>
                      <td>{c.plannedFood ? `${c.plannedFood} ${fmt(c.plannedG)} g` : '—'}</td>
                      <td>{c.actualFood ? `${c.actualFood} ${fmt(c.actualG)} g` : '—'}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </Card>
        </>
      )}
    </div>
  );
}
