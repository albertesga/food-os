import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Bar, BarChart, CartesianGrid, Legend, Line, LineChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { Loader2 } from 'lucide-react';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Segmented } from '@/components/ui/choice';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { METRIC_ORDER, PLAN_METRICS } from '@/lib/planner';
import { PERIOD_LABEL, tk, trackingApi, type BucketAverage, type Period } from '@/lib/tracking';
import { fmt } from '@/lib/utils';
import { todayIso } from './format';

const PERIODS = (Object.keys(PERIOD_LABEL) as Period[]).map((p) => ({ value: p, label: PERIOD_LABEL[p] }));

function BucketTable({ title, rows, keyLabel }: { title: string; rows: BucketAverage[]; keyLabel: string }) {
  const shown = rows.filter((r) => r.daysLogged > 0).reverse();
  return (
    <Card className="flex flex-col gap-2 overflow-auto" aria-label={title}>
      <CardTitle>{title}</CardTitle>
      <CardHint>Media sobre los días con registro. * = algún día con datos parciales.</CardHint>
      {shown.length === 0 ? <p className="text-sm text-muted">Sin registros en el periodo.</p> : (
        <table className="w-full text-sm">
          <thead className="text-xs text-muted">
            <tr><th className="text-left font-normal">{keyLabel}</th><th className="text-right font-normal">Días</th>{METRIC_ORDER.map((m) => <th key={m} className="text-right font-normal">{PLAN_METRICS[m].label}</th>)}</tr>
          </thead>
          <tbody>
            {shown.map((r) => (
              <tr key={r.key} className="border-t border-line/60">
                <td className="py-1">{r.key}</td>
                <td className="text-right tabular-nums" title={`${r.daysIncomplete} incompletos`}>{r.daysLogged}/{r.daysInRange}{r.daysIncomplete > 0 ? ` (${r.daysIncomplete} inc.)` : ''}</td>
                {METRIC_ORDER.map((m, k) => <td key={m} className="text-right tabular-nums">{r.averages[k] == null ? '—' : `${fmt(r.averages[k])}${r.partial[k] ? '*' : ''}`}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Card>
  );
}

export function HistoryView() {
  const [period, setPeriod] = useState<Period>('days30');
  const today = todayIso();
  const q = useQuery({ queryKey: tk.analytics(period, today), queryFn: () => trackingApi.analytics(period, today) });
  return (
    <div className="flex flex-col gap-4">
      <Segmented<Period> label="Periodo" value={period} onChange={setPeriod} options={PERIODS} />
      {q.error && <Notice tone="danger">{errorMessage(q.error)}</Notice>}
      {!q.data ? <Loader2 className="animate-spin text-muted" /> : (() => {
        const a = q.data;
        const trend = a.trend.map((t) => ({ ...t, label: t.date.slice(5) }));
        const logged = a.days.filter((d) => d.hasLog).reverse();
        return (
          <>
            <p className="text-sm text-muted">
              {a.from} → {a.to}: {a.daysLogged} día(s) con registro de {a.days.length}; {a.daysIncomplete} incompleto(s). Todas las gráficas usan solo valores registrados.
            </p>
            <Card className="flex flex-col gap-2" aria-label="Tendencia de energía">
              <CardTitle>Energía registrada y tendencia</CardTitle>
              <CardHint>Tendencia = media móvil de los últimos 7 valores registrados (aparece a partir del 7.º día con registro).</CardHint>
              <div className="h-56">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart data={trend}>
                    <CartesianGrid stroke="var(--color-line)" />
                    <XAxis dataKey="label" fontSize={11} />
                    <YAxis fontSize={11} unit=" kcal" width={70} />
                    <Tooltip />
                    <Legend />
                    <Line name="Registrado" dataKey="energyKcal" stroke="var(--color-brand)" dot connectNulls={false} isAnimationActive={false} />
                    <Line name="Media móvil 7" dataKey="energySma7" stroke="var(--color-accent)" dot={false} connectNulls isAnimationActive={false} />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </Card>
            <Card className="flex flex-col gap-2" aria-label="Tendencia de proteína">
              <CardTitle>Proteína registrada y tendencia</CardTitle>
              <div className="h-48">
                <ResponsiveContainer width="100%" height="100%">
                  <LineChart data={trend}>
                    <CartesianGrid stroke="var(--color-line)" />
                    <XAxis dataKey="label" fontSize={11} />
                    <YAxis fontSize={11} unit=" g" width={60} />
                    <Tooltip />
                    <Line name="Registrado" dataKey="proteinG" stroke="var(--color-protein)" dot connectNulls={false} isAnimationActive={false} />
                    <Line name="Media móvil 7" dataKey="proteinSma7" stroke="var(--color-accent)" dot={false} connectNulls isAnimationActive={false} />
                  </LineChart>
                </ResponsiveContainer>
              </div>
            </Card>
            <Card className="flex flex-col gap-2" aria-label="Adherencia">
              <CardTitle>Adherencia a los objetivos</CardTitle>
              <CardHint>Por objetivo, sin combinarlos: días completos dentro de ± {fmt(a.tolerancePct)} % del objetivo (tolerancia del planificador, criterio de FOOD OS) / días completos con objetivo y dato completo.</CardHint>
              <table className="w-full text-sm">
                <thead className="text-xs text-muted"><tr><th className="text-left font-normal">Objetivo</th><th className="text-right font-normal">En rango</th><th className="text-right font-normal">Por debajo</th><th className="text-right font-normal">Por encima</th><th className="text-right font-normal">%</th></tr></thead>
                <tbody>
                  {a.adherence.map((r) => (
                    <tr key={r.metric} className="border-t border-line/60">
                      <td className="py-1">{PLAN_METRICS[r.metric].label}</td>
                      <td className="text-right tabular-nums">{r.daysEvaluated === 0 ? '—' : `${r.daysWithin} de ${r.daysEvaluated}`}</td>
                      <td className="text-right tabular-nums">{r.daysEvaluated === 0 ? '—' : r.daysUnder}</td>
                      <td className="text-right tabular-nums">{r.daysEvaluated === 0 ? '—' : r.daysOver}</td>
                      <td className="text-right tabular-nums">{r.pctWithin == null ? 'Sin datos' : `${fmt(r.pctWithin)} %`}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </Card>
            <div className="grid gap-4 lg:grid-cols-2">
              <BucketTable title="Medias semanales" rows={a.weekly} keyLabel="Semana (lunes)" />
              <BucketTable title="Medias mensuales" rows={a.monthly} keyLabel="Mes" />
            </div>
            <div className="grid gap-4 lg:grid-cols-3">
              <Card className="flex flex-col gap-2" aria-label="Frecuencia por franja">
                <CardTitle>Frecuencia por franja</CardTitle>
                <ul className="text-sm">{a.slotFrequency.map((r) => <li key={r.key} className="flex justify-between"><span>{r.label}</span><span className="tabular-nums">{r.count}</span></li>)}</ul>
              </Card>
              <Card className="flex flex-col gap-2" aria-label="Comidas más registradas">
                <CardTitle>Comidas más registradas</CardTitle>
                {a.favoriteMeals.length === 0 ? <p className="text-sm text-muted">Sin comidas guardadas registradas.</p> : (
                  <ol className="text-sm">{a.favoriteMeals.map((r) => <li key={r.key} className="flex justify-between"><span>{r.label}</span><span className="tabular-nums">{r.count}</span></li>)}</ol>
                )}
              </Card>
              <Card className="flex flex-col gap-2" aria-label="Variedad">
                <CardTitle>Variedad</CardTitle>
                <CardHint>Alimentos distintos registrados por semana.</CardHint>
                <div className="h-36">
                  <ResponsiveContainer width="100%" height="100%">
                    <BarChart data={a.variety.map((v) => ({ week: v.weekStart.slice(5), n: v.distinctFoods }))}>
                      <XAxis dataKey="week" fontSize={11} />
                      <YAxis allowDecimals={false} fontSize={11} width={30} />
                      <Tooltip />
                      <Bar dataKey="n" name="Alimentos distintos" fill="var(--color-brand)" isAnimationActive={false} />
                    </BarChart>
                  </ResponsiveContainer>
                </div>
              </Card>
            </div>
            <Card className="flex flex-col gap-2 overflow-auto" aria-label="Historial diario">
              <CardTitle>Historial diario</CardTitle>
              {logged.length === 0 ? <p className="text-sm text-muted">Sin registros.</p> : (
                <table className="w-full text-sm">
                  <thead className="text-xs text-muted"><tr><th className="text-left font-normal">Día</th>{METRIC_ORDER.map((m) => <th key={m} className="text-right font-normal">{PLAN_METRICS[m].label}</th>)}<th className="text-right font-normal">Estado</th></tr></thead>
                  <tbody>
                    {logged.map((d) => (
                      <tr key={d.date} className="border-t border-line/60">
                        <td className="py-1">{d.date}</td>
                        {d.registered.map((v, k) => <td key={k} className="text-right tabular-nums">{v.value == null ? 'Sin dato' : `${fmt(v.value)}${v.partial ? '*' : ''}`}</td>)}
                        <td className="text-right text-xs text-muted">{d.complete ? 'Completo' : 'Incompleto'}{d.hasEstimated ? ' · con estimados' : ''}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </Card>
          </>
        );
      })()}
    </div>
  );
}
