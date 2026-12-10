import { useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight, Download, Loader2, Star } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Segmented } from '@/components/ui/choice';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { fmt } from '@/lib/utils';
import { METRIC_ORDER, PLAN_METRICS } from '@/lib/planner';
import { GROUP_LABEL } from '@/lib/tracking';
import {
  DEVIATION_LABEL, ik, interopApi, mondayOf, shiftDays, shiftMonth,
  type AverageRow, type ExportFormat, type MealRank, type MonthlyReport, type ReportKind, type Summary, type WeeklyReport,
} from '@/lib/interop';
import { todayIso } from '@/features/dashboard/format';
import { Badge } from '@/features/dashboard/shared';

const v = (x: number | null | undefined, unit: string, partial = false, digits = 0) =>
  x == null ? 'Sin dato' : `${partial ? '≥ ' : ''}${fmt(x, digits)} ${unit}`;

function Notices({ items }: { items: string[] }) {
  return <Notice tone="info"><ul className="list-disc pl-4">{items.map((n) => <li key={n}>{n}</li>)}</ul></Notice>;
}

function ExportBar({ kind, keyValue }: { kind: ReportKind; keyValue: string }) {
  const [done, setDone] = useState<string | null>(null);
  const m = useMutation({ mutationFn: (f: ExportFormat) => interopApi.exportReport(kind, keyValue, f), onSuccess: (name) => setDone(name) });
  return (
    <div className="flex flex-wrap items-center gap-2">
      {(['pdf', 'csv', 'json'] as ExportFormat[]).map((f) => (
        <Button key={f} size="sm" variant="outline" disabled={m.isPending} onClick={() => { setDone(null); m.mutate(f); }}>
          <Download /> {f.toUpperCase()}
        </Button>
      ))}
      {done && <span className="text-xs text-muted">Guardado: {done}</span>}
      {m.error && <span className="text-xs text-danger">{errorMessage(m.error)}</span>}
    </div>
  );
}

function SummaryCard({ s, title }: { s: Summary; title: string }) {
  const items: [string, string][] = [
    ['Días con registro', `${s.daysLogged} de ${s.daysInRange}`],
    ['Días completos', String(s.daysComplete)],
    ['Registros', String(s.entries)],
    ['Pesados / estimados / importados', `${s.consumed} / ${s.estimated} / ${s.imported}`],
  ];
  return (
    <Card>
      <CardTitle>{title}</CardTitle>
      <dl className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-4">
        {items.map(([k, val]) => <div key={k} className="rounded-md bg-paper p-2"><dt className="text-xs text-muted">{k}</dt><dd className="text-lg font-semibold">{val}</dd></div>)}
      </dl>
    </Card>
  );
}

function AveragesTable({ rows }: { rows: AverageRow[] }) {
  return (
    <Card>
      <CardTitle>Medias diarias</CardTitle>
      <CardHint>Solo días con registros. Energía, macronutrientes, fibra, fruta y verdura (g de porción comestible).</CardHint>
      <table className="mt-3 w-full text-sm">
        <thead><tr className="text-left text-muted"><th className="py-1">Métrica</th><th>Media</th><th>Objetivo medio</th><th>Días con dato</th></tr></thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.metric} className="border-t border-line">
              <td className="py-1.5">{PLAN_METRICS[r.metric].label}</td>
              <td>{v(r.value, r.unit, r.partial)}</td>
              <td>{r.target == null ? '—' : v(r.target, r.unit)}</td>
              <td>{r.daysWithData}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  );
}

function TopMeals({ rows }: { rows: MealRank[] }) {
  return (
    <Card>
      <CardTitle>Comidas más repetidas</CardTitle>
      {rows.length === 0 ? <CardHint>Sin registros en el periodo.</CardHint> : (
        <ol className="mt-2 list-decimal pl-5 text-sm">
          {rows.map((r) => <li key={`${r.mealId}-${r.name}`} className="py-0.5">{r.name} · {r.count} {r.count === 1 ? 'vez' : 'veces'} {r.favorite && <Star className="inline size-3.5 text-accent" aria-label="Favorita" />}</li>)}
        </ol>
      )}
    </Card>
  );
}

function Monthly({ r }: { r: MonthlyReport }) {
  return (
    <div className="flex flex-col gap-4">
      <Notices items={r.notices} />
      <SummaryCard s={r.summary} title={`Resumen · ${r.from} a ${r.to}`} />
      <AveragesTable rows={r.averages} />
      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardTitle>Regularidad por franja</CardTitle>
          <table className="mt-2 w-full text-sm"><tbody>
            {r.slotRegularity.map((s) => <tr key={s.slot} className="border-t border-line"><td className="py-1">{s.slot}</td><td>{s.daysLogged}/{s.daysInRange} días ({fmt(s.pctLogged, 0)} %)</td><td className="text-muted">{s.daysSkipped > 0 ? `${s.daysSkipped} omitidas` : ''}</td></tr>)}
          </tbody></table>
        </Card>
        <TopMeals rows={r.topMeals} />
        <Card>
          <CardTitle>Ingredientes más usados</CardTitle>
          <ol className="mt-2 list-decimal pl-5 text-sm">
            {r.topIngredients.map((i) => <li key={i.foodId}>{i.name} · {i.entries} registros · {i.grams > 0 ? `${fmt(i.grams, 0)} g` : ''}{i.ml > 0 ? ` ${fmt(i.ml, 0)} ml` : ''}</li>)}
          </ol>
        </Card>
        <Card>
          <CardTitle>Variedad</CardTitle>
          <CardHint>{r.variety.distinctFoods} alimentos distintos · {r.variety.groupsPresent} de {r.variety.groupsTotal} grupos · medida: {r.variety.measure}</CardHint>
          <ul className="mt-2 text-sm">{r.variety.groups.map((g) => <li key={g.group}>{GROUP_LABEL[g.group]}: {fmt(g.grams, 0)} g</li>)}</ul>
          <p className="mt-2 text-xs text-muted">Por semana: {r.variety.weekly.map((w) => `${w.weekStart}: ${w.distinctFoods}`).join(' · ')}</p>
        </Card>
      </div>
      <Card>
        <CardTitle>Planificado frente a registrado</CardTitle>
        <CardHint>{r.planVsActual.plannedMeals} comidas planificadas · {r.planVsActual.consumed} registradas · {r.planVsActual.skipped} omitidas · {r.planVsActual.pending} sin registrar · {r.planVsActual.unplanned} fuera de plan · {r.planVsActual.ingredientChanges} cambios de ingrediente</CardHint>
        <table className="mt-2 w-full text-sm">
          <thead><tr className="text-left text-muted"><th>Métrica</th><th>Planificado</th><th>Registrado</th><th>Días en tolerancia (±{fmt(r.tolerancePct, 0)} %)</th></tr></thead>
          <tbody>
            {r.planVsActual.metrics.map((m) => {
              const a = r.adherence.find((x) => x.metric === m.metric);
              return (
                <tr key={m.metric} className="border-t border-line">
                  <td className="py-1">{PLAN_METRICS[m.metric].label}</td>
                  <td>{v(m.planned, m.unit, m.plannedPartial)}</td>
                  <td>{v(m.registered, m.unit, m.registeredPartial)}</td>
                  <td>{a && a.daysEvaluated > 0 ? `${a.daysWithin}/${a.daysEvaluated}` : '—'}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Card>
      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardTitle>Peso</CardTitle>
          {!r.weight ? <CardHint>Sin mediciones de peso en el mes.</CardHint> : (
            <p className="mt-2 text-sm">
              {r.weight.measurements} mediciones · primera {r.weight.first ? `${fmt(r.weight.first.value, 1)} kg (${r.weight.first.date})` : '—'} · última {r.weight.last ? `${fmt(r.weight.last.value, 1)} kg (${r.weight.last.date})` : '—'}
              {r.weight.sma7Change != null && <> · cambio de la media móvil de 7: {fmt(r.weight.sma7Change, 1)} kg</>}
            </p>
          )}
        </Card>
        <Card>
          <CardTitle>Objetivos nutricionales</CardTitle>
          {r.targets.changes.length === 0 ? <CardHint>Sin cambios en el mes{r.targets.atStart ? '' : ' (no hay objetivos guardados)'}.</CardHint> : (
            <ul className="mt-2 text-sm">
              {r.targets.changes.map((c) => (
                <li key={c.version.id}>{c.version.createdAt.slice(0, 10)}: {METRIC_ORDER.map((m, k) => (c.diff[k] == null ? null : `${PLAN_METRICS[m].label} ${c.diff[k]! > 0 ? '+' : ''}${fmt(c.diff[k], 0)} ${PLAN_METRICS[m].unit}`)).filter(Boolean).join(' · ') || 'nueva versión'}</li>
              ))}
            </ul>
          )}
        </Card>
      </div>
    </div>
  );
}

function Weekly({ r }: { r: WeeklyReport }) {
  return (
    <div className="flex flex-col gap-4">
      <Notices items={r.notices} />
      <SummaryCard s={r.summary} title={`Semana ${r.from} a ${r.to}`} />
      <Card>
        <CardTitle>Resumen diario</CardTitle>
        <CardHint>Desviación respecto al objetivo de cada día (tolerancia ±{fmt(r.tolerancePct, 0)} %).</CardHint>
        <div className="mt-2 overflow-auto">
          <table className="w-full text-sm">
            <thead><tr className="text-left text-muted"><th className="py-1">Día</th>{METRIC_ORDER.map((m) => <th key={m}>{PLAN_METRICS[m].label}</th>)}</tr></thead>
            <tbody>
              {r.days.map((d) => (
                <tr key={d.date} className="border-t border-line align-top">
                  <td className="py-1.5">
                    {d.date}
                    {d.provisional && <> <Badge tone="warn">Provisional</Badge></>}
                    {d.missingSlots.length > 0 && <p className="text-xs text-muted">Sin registro: {d.missingSlots.join(', ')}</p>}
                  </td>
                  {d.deviations.map((x) => (
                    <td key={x.metric}>
                      {x.status === 'ok' ? (
                        <>
                          {v(x.registered.value, PLAN_METRICS[x.metric].unit, x.registered.partial)}
                          {x.diff != null && <span className="block text-xs text-muted">{x.diff > 0 ? '+' : ''}{fmt(x.diff, 0)} ({x.pct != null ? `${x.pct > 0 ? '+' : ''}${fmt(x.pct, 0)} %` : '—'})</span>}
                        </>
                      ) : <span className="text-muted">{x.status === 'no_target' ? v(x.registered.value, PLAN_METRICS[x.metric].unit, x.registered.partial) : DEVIATION_LABEL[x.status]}</span>}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {r.daysWithoutLogs.length > 0 && <p className="mt-2 text-sm text-muted">Días sin registros: {r.daysWithoutLogs.join(', ')}</p>}
      </Card>
      <AveragesTable rows={r.averages} />
      <div className="grid gap-4 md:grid-cols-3">
        <TopMeals rows={r.topMeals} />
        <Card>
          <CardTitle>Compra</CardTitle>
          <p className="mt-2 text-sm">{r.shopping.listsCreated} listas · {r.shopping.itemsChecked}/{r.shopping.items} artículos marcados</p>
        </Card>
        <Card>
          <CardTitle>Preparación</CardTitle>
          <p className="mt-2 text-sm">{r.prep.batches} lotes · {fmt(r.prep.grams, 0)} g preparados · {r.prep.linkedMeals} comidas enlazadas</p>
        </Card>
      </div>
    </div>
  );
}

/** Informes semanal y mensual (Fase 10). Sin conclusiones médicas. */
export function ReportsPage() {
  const [tab, setTab] = useState<ReportKind>('weekly');
  const [week, setWeek] = useState(mondayOf(todayIso()));
  const [month, setMonth] = useState(todayIso().slice(0, 7));
  const weekly = useQuery({ queryKey: ik.weekly(week), queryFn: () => interopApi.weekly(week), enabled: tab === 'weekly' });
  const monthly = useQuery({ queryKey: ik.monthly(month), queryFn: () => interopApi.monthly(month), enabled: tab === 'monthly' });
  const q = tab === 'weekly' ? weekly : monthly;
  const label = tab === 'weekly' ? `Semana del ${week}` : month;
  const shift = (n: number) => (tab === 'weekly' ? setWeek(shiftDays(week, 7 * n)) : setMonth(shiftMonth(month, n)));
  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-4 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-semibold">Informes</h1>
        <Segmented<ReportKind> label="Tipo de informe" value={tab} onChange={setTab} options={[{ value: 'weekly', label: 'Semanal' }, { value: 'monthly', label: 'Mensual' }]} />
      </div>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <Button size="icon" variant="outline" aria-label="Anterior" onClick={() => shift(-1)}><ChevronLeft /></Button>
          <span className="min-w-40 text-center font-medium">{label}</span>
          <Button size="icon" variant="outline" aria-label="Siguiente" onClick={() => shift(1)}><ChevronRight /></Button>
        </div>
        <ExportBar kind={tab} keyValue={tab === 'weekly' ? week : month} />
      </div>
      {q.isLoading && <Loader2 className="animate-spin text-muted" />}
      {q.error && <Notice tone="danger">{errorMessage(q.error)}</Notice>}
      {tab === 'weekly' && weekly.data && <Weekly r={weekly.data} />}
      {tab === 'monthly' && monthly.data && <Monthly r={monthly.data} />}
    </div>
  );
}
