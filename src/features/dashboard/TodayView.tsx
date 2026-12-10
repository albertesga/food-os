import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Bar, BarChart, Cell, Pie, PieChart, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { ChevronLeft, ChevronRight, Loader2, NotebookPen, Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { addDays, dayLabel, PLAN_METRICS, plannerApi, plk } from '@/lib/planner';
import {
  CHANGE_LABEL, GROUP_LABEL, MICRO_LABEL, nowHhmm, PLAN_STATE_LABEL, SOURCE_LABEL, tk, trackingApi,
  type DayReport, type IntakeBrief, type MetricRow, type TrackingDay,
} from '@/lib/tracking';
import { fmt } from '@/lib/utils';
import { LogEditor, type EditorMode } from './LogEditor';
import { Badge, Progress } from './shared';
import { isPartial, todayIso, totalText } from './format';

const MACRO_COLORS = { protein: 'var(--color-protein)', carbohydrate: 'var(--color-carbs)', fat: 'var(--color-fat)' };
const MACRO_LABELS = { protein: 'Proteína', carbohydrate: 'Hidratos', fat: 'Grasa' };

function MetricCard({ row }: { row: MetricRow }) {
  const meta = PLAN_METRICS[row.metric];
  const hasEst = (row.estimated.value ?? 0) > 0 || (row.imported.value ?? 0) > 0;
  return (
    <Card className="flex flex-col gap-2 p-4" aria-label={meta.label}>
      <div className="flex items-baseline justify-between gap-2">
        <span className="text-sm font-medium">{meta.label}</span>
        {row.provisional && <Badge tone="warn">Provisional</Badge>}
      </div>
      <p className="text-xl font-semibold tabular-nums">{totalText(row.registered, row.unit)}</p>
      <Progress pct={row.target == null ? null : row.pct} muted={row.provisional} label={`Progreso de ${meta.label}`} />
      <p className="text-xs text-muted">
        {row.target == null ? 'Sin objetivo' : `Objetivo ${fmt(row.target)} ${row.unit} · ${row.pct == null ? '—' : `${fmt(row.pct)} %`}`}
      </p>
      <p className="text-[11px] text-muted">
        Pesado {totalText(row.consumed, row.unit)}
        {hasEst && <> · Estimado {totalText(row.estimated, row.unit)}</>}
        {(row.imported.value ?? 0) > 0 && <> · Importado {totalText(row.imported, row.unit)}</>}
        {' · '}Planificado pendiente {totalText(row.pending, row.unit)}
      </p>
    </Card>
  );
}

function MacroCard({ report }: { report: DayReport }) {
  const m = report.macros;
  const rows = (['protein', 'carbohydrate', 'fat'] as const).map((k) => ({ key: k, ...m[k] }));
  const pie = rows.filter((r) => (r.kcal ?? 0) > 0);
  return (
    <Card className="flex flex-col gap-3" aria-label="Distribución de macros">
      <CardTitle>Distribución de macros</CardTitle>
      <CardHint>% de la energía de proteína + hidratos + grasa registrados (4 / 4 / 9 kcal/g, Reglamento UE 1169/2011 anexo XIV). Independiente de la composición por grupos.</CardHint>
      <div className="flex items-center gap-4">
        {m.complete && pie.length > 0 && (
          <PieChart width={110} height={110}>
            <Pie data={pie} dataKey="kcal" nameKey="key" innerRadius={34} outerRadius={52} isAnimationActive={false}>
              {pie.map((r) => <Cell key={r.key} fill={MACRO_COLORS[r.key]} />)}
            </Pie>
          </PieChart>
        )}
        <table className="w-full text-sm">
          <thead className="text-xs text-muted"><tr><th className="text-left font-normal">Macro</th><th className="text-right font-normal">g</th><th className="text-right font-normal">kcal</th><th className="text-right font-normal">%</th></tr></thead>
          <tbody>
            {rows.map((r) => (
              <tr key={r.key}>
                <td><span className="mr-2 inline-block size-2.5 rounded-full" style={{ background: MACRO_COLORS[r.key] }} />{MACRO_LABELS[r.key]}</td>
                <td className="text-right tabular-nums">{totalText(r.grams, '')}</td>
                <td className="text-right tabular-nums">{fmt(r.kcal)}</td>
                <td className="text-right tabular-nums">{r.pct == null ? '—' : `${fmt(r.pct)} %`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {!m.complete && report.entries.length > 0 && <Notice tone="warn">Algún alimento no tiene dato de proteína, hidratos o grasa: no se calculan porcentajes.</Notice>}
    </Card>
  );
}

function GroupsCard({ report }: { report: DayReport }) {
  const qc = useQueryClient();
  const mark = useMutation({
    mutationFn: (foodId: string) => trackingApi.setWholeGrain(foodId, true),
    onSuccess: () => void qc.invalidateQueries({ queryKey: tk.all }),
  });
  const g = report.groups;
  const data = g.groups.map((r) => ({ name: GROUP_LABEL[r.group], grams: r.grams }));
  return (
    <Card className="flex flex-col gap-3" aria-label="Grupos de alimentos">
      <CardTitle>Grupos de alimentos</CardTitle>
      <CardHint>Gramos de peso comestible tal como se pesó. Cada grupo se muestra por separado; no es un % de superficie del plato.</CardHint>
      <div className="h-48">
        <ResponsiveContainer width="100%" height="100%">
          <BarChart data={data} layout="vertical" margin={{ left: 40 }}>
            <XAxis type="number" unit=" g" fontSize={11} />
            <YAxis type="category" dataKey="name" width={130} fontSize={11} />
            <Tooltip formatter={(v) => `${fmt(Number(v))} g`} />
            <Bar dataKey="grams" fill="var(--color-brand)" isAnimationActive={false} />
          </BarChart>
        </ResponsiveContainer>
      </div>
      <ul className="grid grid-cols-2 gap-1 text-sm">
        {g.groups.map((r) => <li key={r.group} className="flex justify-between"><span>{GROUP_LABEL[r.group]}</span><span className="tabular-nums">{fmt(r.grams)} g</span></li>)}
      </ul>
      {g.unclassifiedCarbG > 0 && (
        <Notice>
          {fmt(g.unclassifiedCarbG)} g de bases de hidratos sin clasificar como integrales (no cuentan como integrales ni como refinadas). La marca se aplica a los registros nuevos.
          <span className="mt-1 flex flex-wrap gap-1">
            {g.unclassifiedCarbFoods.map((f) => <Button key={f.foodId} size="sm" variant="outline" onClick={() => mark.mutate(f.foodId)}>Marcar «{f.name}» como integral</Button>)}
          </span>
        </Notice>
      )}
      {g.volumeItems > 0 && <p className="text-xs text-muted">{g.volumeItems} alimento(s) medidos en ml no se suman a los gramos.</p>}
    </Card>
  );
}

function MicroCard({ report }: { report: DayReport }) {
  return (
    <Card className="flex flex-col gap-2" aria-label="Micronutrientes">
      <CardTitle>Micronutrientes</CardTitle>
      <CardHint>Suma de los alimentos registrados con dato. «Parcial» = algún alimento no tiene ese dato: el total es un mínimo. FOOD OS no deduce carencias de estos totales.</CardHint>
      <table className="w-full text-sm">
        <thead className="text-xs text-muted"><tr><th className="text-left font-normal">Nutriente</th><th className="text-right font-normal">Total</th><th className="text-right font-normal">Alimentos con dato</th><th className="text-right font-normal">Objetivo</th></tr></thead>
        <tbody>
          {report.micronutrients.map((m) => (
            <tr key={m.code} className="border-t border-line/60">
              <td className="py-1">{MICRO_LABEL[m.code] ?? m.code}</td>
              <td className="text-right tabular-nums">{m.status === 'empty' ? '—' : totalText(m, m.unit, 1)}</td>
              <td className="text-right tabular-nums text-muted">{m.items === 0 ? '—' : `${m.itemsWithData} de ${m.items}`}</td>
              <td className="text-right tabular-nums">
                {m.target == null ? <span className="text-muted">Sin objetivo</span> : `${fmt(m.target, 1)} ${m.unit}${m.pct == null ? '' : ` · ${m.pctLowerBound ? '≥ ' : ''}${fmt(m.pct)} %`}`}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </Card>
  );
}

function EntryRow({ e, onCorrect, notes }: { e: IntakeBrief; onCorrect: () => void; notes: TrackingDay['notes'] }) {
  const qc = useQueryClient();
  const [noteOpen, setNoteOpen] = useState(false);
  const [text, setText] = useState('');
  const voidIt = useMutation({
    mutationFn: () => trackingApi.void(e.id, null),
    onSuccess: () => { void qc.invalidateQueries({ queryKey: tk.all }); void qc.invalidateQueries({ queryKey: plk.all }); },
  });
  const addNote = useMutation({
    mutationFn: () => trackingApi.addNote({ entryId: e.id, text }),
    onSuccess: () => { setText(''); setNoteOpen(false); void qc.invalidateQueries({ queryKey: tk.all }); },
  });
  const changes = e.items.filter((i) => i.change !== 'as_planned' && i.change !== 'none');
  return (
    <li className="flex flex-col gap-1 rounded-xl border border-line p-3 text-sm">
      <div className="flex flex-wrap items-center gap-2">
        <span className="tabular-nums text-muted">{e.timeHhmm}</span>
        <span className="font-medium">{e.label}</span>
        {e.slotName && <Badge>{e.slotName}</Badge>}
        <Badge tone="brand">{SOURCE_LABEL[e.source]}</Badge>
        {e.valueKind !== 'consumed' && <Badge tone="warn">{e.valueKind === 'estimated' ? 'Estimado' : 'Importado'}</Badge>}
        <span className="ml-auto tabular-nums">{totalText({ value: e.kcal, status: e.kcalStatus }, 'kcal')}</span>
      </div>
      {changes.length > 0 && (
        <p className="text-xs text-muted">
          {changes.map((c) => c.change === 'substituted' ? `${c.plannedFoodName} → ${c.foodName}` : c.change === 'removed' ? `Sin ${c.foodName}` : `${CHANGE_LABEL[c.change]}: ${c.foodName}`).join(' · ')}
        </p>
      )}
      {notes.filter((n) => n.entryId === e.id).map((n) => <p key={n.id} className="text-xs italic text-muted">“{n.text}”</p>)}
      {e.legacy ? (
        <p className="text-xs text-muted">Registrado antes del panel: se gestiona desde el planificador.</p>
      ) : (
        <div className="flex flex-wrap gap-1">
          <Button size="sm" variant="ghost" onClick={onCorrect}>Corregir</Button>
          <Button size="sm" variant="ghost" onClick={() => voidIt.mutate()} disabled={voidIt.isPending}>Anular</Button>
          <Button size="sm" variant="ghost" onClick={() => setNoteOpen((o) => !o)}><NotebookPen /> Nota</Button>
        </div>
      )}
      {noteOpen && (
        <div className="flex gap-2">
          <Input aria-label="Nota del registro" value={text} maxLength={1000} onChange={(ev) => setText(ev.target.value)} />
          <Button size="sm" onClick={() => addNote.mutate()} disabled={!text.trim()}>Añadir</Button>
        </div>
      )}
    </li>
  );
}

export function TodayView({ date, onDate }: { date: string; onDate: (d: string) => void }) {
  const qc = useQueryClient();
  const today = todayIso();
  const q = useQuery({ queryKey: tk.day(date), queryFn: () => trackingApi.day(date, date === today ? nowHhmm() : null) });
  const [editor, setEditor] = useState<EditorMode | null>(null);
  const [dayNote, setDayNote] = useState('');
  const [error, setError] = useState<string | null>(null);
  const done = () => { void qc.invalidateQueries({ queryKey: tk.all }); void qc.invalidateQueries({ queryKey: plk.all }); };
  const skip = useMutation({
    mutationFn: ({ id, skipped }: { id: number; skipped: boolean }) => plannerApi.update(id, { skipped }),
    onSuccess: done,
    onError: (e) => setError(errorMessage(e)),
  });
  const note = useMutation({
    mutationFn: () => trackingApi.addNote({ date, text: dayNote }),
    onSuccess: () => { setDayNote(''); done(); },
    onError: (e) => setError(errorMessage(e)),
  });

  if (q.error) return <Notice tone="danger">{errorMessage(q.error)}</Notice>;
  if (!q.data) return <Loader2 className="animate-spin text-muted" />;
  const { report, slots, notes, hasTargets } = q.data;
  const energy = report.rows[0];

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <Button variant="ghost" size="icon" aria-label="Día anterior" onClick={() => onDate(addDays(date, -1))}><ChevronLeft /></Button>
        <h2 className="text-lg font-semibold first-letter:uppercase">{date === today ? 'Hoy' : dayLabel(date)}</h2>
        <Button variant="ghost" size="icon" aria-label="Día siguiente" onClick={() => onDate(addDays(date, 1))}><ChevronRight /></Button>
        {date !== today && <Button variant="outline" size="sm" onClick={() => onDate(today)}>Hoy</Button>}
        <span className="ml-auto text-sm text-muted">
          Objetivo de energía: <strong className="text-ink">{energy.target == null ? 'sin objetivo' : `${fmt(energy.target)} kcal`}</strong>
        </span>
      </div>
      {!hasTargets && <Notice>No hay objetivos configurados: se muestran los valores registrados sin porcentaje.</Notice>}
      {!report.complete && (
        <Notice tone="warn">
          Día incompleto: {report.openSlots.length} franja(s) sin registrar ni omitir ({report.openSlots.map((s) => slots[s]?.name).join(', ')}). Los restantes y porcentajes son provisionales.
        </Notice>
      )}
      {error && <Notice tone="danger">{error}</Notice>}

      <section aria-label="Objetivos del día" className="grid grid-cols-2 gap-3 md:grid-cols-4">
        {report.rows.map((r) => <MetricCard key={r.metric} row={r} />)}
        <Card className="flex flex-col gap-1 p-4" aria-label="Comidas">
          <span className="text-sm font-medium">Comidas</span>
          <p className="text-xl font-semibold tabular-nums">{report.plan.filter((p) => p.state === 'completed').length} / {report.plan.length}</p>
          <p className="text-xs text-muted">registradas del plan · {report.plan.filter((p) => p.state === 'upcoming').length} próximas · {report.entries.filter((e) => e.planEntryId == null).length} sin plan</p>
        </Card>
      </section>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card className="flex flex-col gap-3" aria-label="Plan del día">
          <CardTitle>Plan del día</CardTitle>
          <CardHint>Lo planificado no cuenta como consumido hasta que lo registras.</CardHint>
          {report.plan.length === 0 && <p className="text-sm text-muted">Sin comidas planificadas.</p>}
          <ul className="flex flex-col gap-2">
            {report.plan.map((p) => (
              <li key={p.entryId} className="flex flex-wrap items-center gap-2 rounded-xl border border-line p-2 text-sm">
                <span className="tabular-nums text-muted">{p.timeHhmm}</span>
                <span className="font-medium">{p.mealName}</span>
                <Badge>{p.slotName}</Badge>
                <Badge tone={p.state === 'completed' ? 'brand' : p.state === 'skipped' ? 'muted' : 'accent'}>{PLAN_STATE_LABEL[p.state]}</Badge>
                <span className="ml-auto text-xs tabular-nums text-muted">{p.plannedKcal == null ? 's/d' : `${fmt(p.plannedKcal)} kcal plan`}</span>
                {(p.state === 'pending' || p.state === 'upcoming') && (
                  <span className="flex w-full gap-1">
                    <Button size="sm" onClick={() => setEditor({ mode: 'plan', planEntryId: p.entryId })}>Registrar</Button>
                    <Button size="sm" variant="ghost" onClick={() => skip.mutate({ id: p.entryId, skipped: true })}>Omitir</Button>
                  </span>
                )}
                {p.state === 'skipped' && <Button size="sm" variant="ghost" onClick={() => skip.mutate({ id: p.entryId, skipped: false })}>Quitar omisión</Button>}
              </li>
            ))}
          </ul>
        </Card>

        <Card className="flex flex-col gap-3" aria-label="Registrado">
          <div className="flex flex-wrap items-center gap-2">
            <CardTitle>Registrado</CardTitle>
            <span className="ml-auto flex flex-wrap gap-1">
              <Button size="sm" variant="outline" onClick={() => setEditor({ mode: 'saved' })}><Plus /> Comida guardada</Button>
              <Button size="sm" variant="outline" onClick={() => setEditor({ mode: 'built' })}><Plus /> Construir comida</Button>
              <Button size="sm" variant="outline" onClick={() => setEditor({ mode: 'food' })}><Plus /> Alimento</Button>
            </span>
          </div>
          {report.entries.length === 0 && <p className="text-sm text-muted">Nada registrado este día.</p>}
          <ul className="flex flex-col gap-2">
            {report.entries.map((e) => <EntryRow key={e.id} e={e} notes={notes} onCorrect={() => setEditor({ mode: 'correct', intakeId: e.id })} />)}
          </ul>
          <div className="flex flex-col gap-1">
            {notes.filter((n) => n.entryId == null).map((n) => <p key={n.id} className="text-xs italic text-muted">“{n.text}”</p>)}
            <div className="flex gap-2">
              <Input aria-label="Nota del día" placeholder="Nota del día" value={dayNote} maxLength={1000} onChange={(e) => setDayNote(e.target.value)} />
              <Button size="sm" variant="outline" disabled={!dayNote.trim()} onClick={() => note.mutate()}>Añadir nota</Button>
            </div>
          </div>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <MacroCard report={report} />
        <GroupsCard report={report} />
      </div>
      <MicroCard report={report} />
      {report.entries.some((e) => isPartial(e.kcalStatus)) && <Notice tone="warn">Algún registro tiene datos incompletos: sus totales se marcan como parciales.</Notice>}

      {editor && (
        <LogEditor
          target={editor}
          date={date}
          slots={slots}
          defaultTime={date === today ? nowHhmm() : '12:00'}
          onClose={() => setEditor(null)}
        />
      )}
    </div>
  );
}
