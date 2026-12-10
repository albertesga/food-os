import { useState } from 'react';
import { useDraggable } from '@dnd-kit/core';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { GripVertical, Loader2, Search, Star } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { cn } from '@/lib/utils';
import { errorMessage } from '@/lib/ipc';
import { fmt } from '@/lib/foodDb';
import { mealApi, mk, ROLES, type MealSummary } from '@/lib/meals';
import {
  ACTIVITIES, CATEGORIES, METRIC_ORDER, PLAN_METRICS, WEEKDAYS, addDays, dayLabel, plannerApi, plk, settingsSchema, weekStart,
  type Activity, type DayCategory, type PlannerSettings, type TemplateKind, type VarietyWarning, type WeekPreview, type WeekSummary,
} from '@/lib/planner';
import { usePlanner } from './store';

// ── Biblioteca de comidas guardadas ─────────────────────────────────────────

function MealItem({ meal }: { meal: MealSummary }) {
  const p = usePlanner();
  const { attributes, listeners, setNodeRef, isDragging } = useDraggable({ id: `meal:${meal.id}`, data: { meal } });
  const selected = p.selectedMealId === meal.id;
  return (
    <li ref={setNodeRef} className={cn('flex items-center gap-2 rounded-xl border px-2 py-1.5 text-sm', selected ? 'border-brand bg-brand-soft' : 'border-transparent hover:border-line', isDragging && 'opacity-40')}>
      <button aria-label={`Arrastrar ${meal.name}`} className="cursor-grab text-muted" {...listeners} {...attributes}><GripVertical className="size-4" /></button>
      <button className="min-w-0 flex-1 text-left" aria-pressed={selected} onClick={() => p.set({ selectedMealId: selected ? null : meal.id })}>
        <span className="block truncate font-medium">{meal.favorite && <Star className="mr-1 inline size-3 fill-current text-accent" />}{meal.name}</span>
        <span className="text-xs text-muted">
          {meal.energyKcalPerServing == null ? 's/d' : `${fmt(meal.energyKcalPerServing, 0)} kcal`} · P {meal.proteinGPerServing == null ? 's/d' : `${fmt(meal.proteinGPerServing, 0)} g`} por ración · v{meal.versionNo}
        </span>
      </button>
    </li>
  );
}

export function MealLibrary() {
  const [text, setText] = useState('');
  const [fav, setFav] = useState(false);
  const p = usePlanner();
  const q = { text: text || null, favoritesOnly: fav };
  const meals = useQuery({ queryKey: mk.list(q), queryFn: () => mealApi.list(q) });
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-muted">Arrastra una comida a una franja, o elígela y pulsa «+» en la franja.</p>
      <div className="relative">
        <Search className="absolute left-3 top-3.5 size-4 text-muted" />
        <Input aria-label="Buscar comidas" className="pl-9" placeholder="Buscar comidas guardadas" value={text} onChange={(e) => setText(e.target.value)} />
      </div>
      <label className="flex items-center gap-2 text-xs"><input type="checkbox" checked={fav} onChange={(e) => setFav(e.target.checked)} /> Solo favoritas</label>
      {p.selectedMealId != null && <Notice>Comida elegida: pulsa «+» en una franja para añadirla.</Notice>}
      {meals.isLoading && <Loader2 className="animate-spin text-muted" />}
      {meals.error && <Notice tone="danger">{errorMessage(meals.error)}</Notice>}
      {meals.data?.length === 0 && <p className="text-sm text-muted">No hay comidas guardadas. Créalas en «Platos» o en el «Generador».</p>}
      <ul className="flex flex-col gap-1">{meals.data?.map((m) => <MealItem key={m.id} meal={m} />)}</ul>
    </div>
  );
}

// ── Resumen semanal ─────────────────────────────────────────────────────────

function varietyText(w: VarietyWarning, from: string): string {
  switch (w.kind) {
    case 'repeated':
      return `«${w.mealName}» aparece ${w.count} veces (máximo ${w.max}).`;
    case 'fewGroups':
      return `${dayLabel(addDays(from, w.day))}: ${w.groups} grupos de alimentos (mínimo ${w.min}).`;
    case 'rotation':
      return `${dayLabel(addDays(from, w.day))}: repite ${w.foodName} como ${ROLES[w.role].toLowerCase()} del día anterior.`;
  }
}

export function SummaryPanel({ date }: { date: string }) {
  const from = weekStart(date);
  const s = useQuery({ queryKey: plk.summary(from), queryFn: () => plannerApi.weekSummary(from) });
  if (s.isLoading) return <Loader2 className="animate-spin text-muted" />;
  if (s.error) return <Notice tone="danger">{errorMessage(s.error)}</Notice>;
  return s.data ? <Summary data={s.data} from={from} /> : null;
}

function Summary({ data, from }: { data: WeekSummary; from: string }) {
  return (
    <div className="flex flex-col gap-3 text-xs">
      <Notice tone="warn">{data.notes[0]}</Notice>
      <section>
        <h3 className="mb-1 text-sm font-semibold">Totales por día</h3>
        <table className="w-full tabular-nums">
          <thead><tr className="text-left text-muted"><th>Día</th><th className="text-right">kcal</th><th className="text-right">P</th><th className="text-right">HC</th><th className="text-right">G</th><th className="text-right">Fibra</th></tr></thead>
          <tbody>
            {data.days.map((d) => (
              <tr key={d.date} className="border-t border-line/60">
                <td className="first-letter:uppercase">{dayLabel(d.date)}</td>
                {[0, 1, 2, 3, 4].map((k) => (
                  <td key={k} className="text-right">{d.rows[k].planned.value == null ? 's/d' : fmt(d.rows[k].planned.value, 0)}{d.rows[k].partial && '*'}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </section>
      <section>
        <h3 className="mb-1 text-sm font-semibold">Medias y cobertura</h3>
        <p className="mb-1 text-muted">Media sobre los días con plan ({data.daysWithoutPlan} días sin plan). Cobertura = días en rango / con falta / con exceso.</p>
        {METRIC_ORDER.map((m, k) => {
          const a = data.averages[k];
          return (
            <p key={m} className="flex justify-between tabular-nums">
              <span>{PLAN_METRICS[m].label}</span>
              <span>
                {a.average == null ? 's/d' : `${fmt(a.average, 0)} ${a.unit}`}{a.partial && '*'} · {a.daysOk} en rango · {a.daysUnder} con falta · {a.daysOver} con exceso
              </span>
            </p>
          );
        })}
      </section>
      <section>
        <h3 className="mb-1 text-sm font-semibold">Comidas planificadas</h3>
        <p>{data.plannedEntries} planificadas · {data.completedEntries} completadas · {data.skippedEntries} omitidas</p>
      </section>
      <section>
        <h3 className="mb-1 text-sm font-semibold">Esfuerzo de preparación estimado</h3>
        <p>
          {data.effort.distinctMeals} comidas distintas · {fmt(data.effort.minutes, 0)} min
          {data.effort.partial && ` (parcial: ${data.effort.ingredientsWithMinutes} de ${data.effort.ingredientsTotal} ingredientes con tiempo)`}
        </p>
        <p className="text-muted">{data.notes[1]}</p>
      </section>
      <section>
        <h3 className="mb-1 text-sm font-semibold">Alimentos repetidos</h3>
        {data.repeatedFoods.length === 0 ? <p className="text-muted">Ninguno.</p> : (
          <ul>{data.repeatedFoods.slice(0, 15).map((f) => <li key={f.foodId}>{f.name}: {f.days} días, {f.entries} comidas</li>)}</ul>
        )}
      </section>
      {data.variety.length > 0 && (
        <section>
          <h3 className="mb-1 text-sm font-semibold">Variedad (tus reglas)</h3>
          <ul className="list-disc pl-4">{data.variety.map((w, i) => <li key={i}>{varietyText(w, from)}</li>)}</ul>
        </section>
      )}
    </div>
  );
}

// ── Plantillas y generar semana ─────────────────────────────────────────────

export function TemplatesPanel({ date }: { date: string }) {
  const qc = useQueryClient();
  const t = useQuery({ queryKey: plk.templates, queryFn: plannerApi.templates });
  const [name, setName] = useState('');
  const [kind, setKind] = useState<TemplateKind>('day');
  const [category, setCategory] = useState<DayCategory>('general');
  const [applyId, setApplyId] = useState<number | null>(null);
  const [weeks, setWeeks] = useState(1);
  const [weekdays, setWeekdays] = useState<number[]>([]);
  const [replace, setReplace] = useState(false);
  const [msg, setMsg] = useState<string[]>([]);
  const [preview, setPreview] = useState<WeekPreview | null>(null);
  const refresh = () => void qc.invalidateQueries({ queryKey: plk.all });
  const act = useMutation({
    mutationFn: (fn: () => Promise<string[]>) => fn(),
    onSuccess: (m) => { setMsg(m); refresh(); },
    onError: (e) => setMsg([errorMessage(e)]),
  });
  const selected = t.data?.find((x) => x.id === applyId) ?? null;
  return (
    <div className="flex flex-col gap-4 text-sm">
      <section className="flex flex-col gap-2">
        <h3 className="font-semibold">Generar semana</h3>
        <p className="text-xs text-muted">Rellena solo franjas vacías de la semana del {dayLabel(weekStart(date))}: primero con la plantilla de cada tipo de día (Ajustes) y después con tus comidas guardadas. Nada se guarda hasta que pulses «Aplicar».</p>
        <Button size="sm" variant="outline" disabled={act.isPending} onClick={() => act.mutate(async () => { setPreview(await plannerApi.previewWeek(weekStart(date))); return []; })}>Ver propuesta</Button>
        {preview && (
          <div className="rounded-xl border border-line p-2 text-xs">
            {preview.entries.length === 0 && <p>No hay franjas vacías que rellenar con tus comidas.</p>}
            <ul className="max-h-60 overflow-auto">
              {preview.entries.map((e, i) => (
                <li key={i}>{dayLabel(e.date)} · {e.slotName}: {e.mealName} ({e.energyKcal == null ? 's/d' : `${fmt(e.energyKcal, 0)} kcal`}){e.origin === 'template' && ' · plantilla'}</li>
              ))}
            </ul>
            {preview.empty.length > 0 && <p className="mt-1 text-warn">{preview.empty.length} franjas sin comida adecuada: usa el botón del optimizador en la franja.</p>}
            {[...preview.warnings].map((w) => <p key={w} className="text-warn">{w}</p>)}
            {preview.variety.map((w, i) => <p key={i} className="text-muted">{varietyText(w, weekStart(date))}</p>)}
            <div className="mt-2 flex gap-2">
              <Button size="sm" disabled={preview.entries.length === 0 || act.isPending} onClick={() => act.mutate(async () => { const n = await plannerApi.applyPreview(preview.entries); setPreview(null); return [`${n} comidas añadidas al plan.`]; })}>Aplicar</Button>
              <Button size="sm" variant="ghost" onClick={() => setPreview(null)}>Descartar</Button>
            </div>
          </div>
        )}
      </section>

      <section className="flex flex-col gap-2">
        <h3 className="font-semibold">Guardar como plantilla</h3>
        <Input aria-label="Nombre de la plantilla" placeholder="Nombre" value={name} onChange={(e) => setName(e.target.value)} />
        <div className="flex gap-2">
          <select aria-label="Tipo de plantilla" className="rounded-lg border border-line px-2 py-1" value={kind} onChange={(e) => setKind(e.target.value as TemplateKind)}>
            <option value="day">Día ({dayLabel(date)})</option>
            <option value="week">Semana</option>
          </select>
          {kind === 'day' && (
            <select aria-label="Categoría" className="rounded-lg border border-line px-2 py-1" value={category} onChange={(e) => setCategory(e.target.value as DayCategory)}>
              {(Object.keys(CATEGORIES) as DayCategory[]).map((c) => <option key={c} value={c}>{CATEGORIES[c]}</option>)}
            </select>
          )}
        </div>
        <Button size="sm" variant="outline" disabled={!name.trim() || act.isPending} onClick={() => act.mutate(async () => { await plannerApi.templateFromPlan(name, kind, kind === 'day' ? category : null, date); setName(''); return ['Plantilla guardada.']; })}>Guardar plantilla</Button>
      </section>

      <section className="flex flex-col gap-2">
        <h3 className="font-semibold">Tus plantillas</h3>
        {t.data?.length === 0 && <p className="text-xs text-muted">Aún no tienes plantillas.</p>}
        <ul className="flex flex-col gap-1">
          {t.data?.map((x) => (
            <li key={x.id} className={cn('rounded-xl border p-2 text-xs', applyId === x.id ? 'border-brand' : 'border-line')}>
              <div className="flex items-center justify-between gap-2">
                <button className="text-left font-medium" onClick={() => setApplyId(applyId === x.id ? null : x.id)}>
                  {x.name} <span className="text-muted">· {x.kind === 'week' ? 'Semana' : `Día ${CATEGORIES[x.category ?? 'general'].toLowerCase()}`} · {x.entries.length} comidas</span>
                </button>
                <button className="text-danger" aria-label={`Borrar ${x.name}`} onClick={() => act.mutate(async () => { await plannerApi.deleteTemplate(x.id); return ['Plantilla borrada.']; })}>Borrar</button>
              </div>
            </li>
          ))}
        </ul>
        {selected && (
          <div className="flex flex-col gap-2 rounded-xl border border-line p-2 text-xs">
            <p className="font-medium">Aplicar «{selected.name}» desde {dayLabel(date)}</p>
            {selected.kind === 'day' && (
              <div className="flex flex-wrap gap-1" aria-label="Repetir los días">
                {WEEKDAYS.map((w, i) => (
                  <button key={w} aria-pressed={weekdays.includes(i)} onClick={() => setWeekdays(weekdays.includes(i) ? weekdays.filter((x) => x !== i) : [...weekdays, i])} className={cn('rounded-full border px-2 py-0.5', weekdays.includes(i) ? 'border-brand bg-brand text-white' : 'border-line')}>{w}</button>
                ))}
              </div>
            )}
            {(selected.kind === 'week' || weekdays.length > 0) && (
              <label className="flex items-center gap-2">Semanas
                <input aria-label="Semanas" type="number" min={1} max={12} value={weeks} onChange={(e) => setWeeks(Math.max(1, Math.min(12, Number(e.target.value) || 1)))} className="w-16 rounded border border-line px-1" />
              </label>
            )}
            <label className="flex items-center gap-2"><input type="checkbox" checked={replace} onChange={(e) => setReplace(e.target.checked)} /> Reemplazar lo planificado en esas franjas (las completadas no cambian)</label>
            <Button size="sm" disabled={act.isPending} onClick={() => act.mutate(async () => {
              const r = await plannerApi.applyTemplate({ templateId: selected.id, startDate: date, weeks: selected.kind === 'week' || weekdays.length > 0 ? weeks : 1, weekdays: selected.kind === 'day' && weekdays.length > 0 ? weekdays : null, replace });
              return [`${r.created} comidas añadidas${r.replaced ? `, ${r.replaced} reemplazadas` : ''}.`, ...r.warnings];
            })}>Aplicar plantilla</Button>
          </div>
        )}
      </section>
      {msg.map((m) => <p key={m} role="status" className="text-xs">{m}</p>)}
    </div>
  );
}

// ── Ajustes ─────────────────────────────────────────────────────────────────

const RULE_ACTIVITIES: Activity[] = ['strength', 'padel', 'running', 'rest', 'other_sport'];

export function SettingsPanel() {
  const qc = useQueryClient();
  const s = useQuery({ queryKey: plk.settings, queryFn: plannerApi.settings });
  const t = useQuery({ queryKey: plk.templates, queryFn: plannerApi.templates });
  const [draft, setDraft] = useState<PlannerSettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: (x: PlannerSettings) => plannerApi.saveSettings(x),
    onSuccess: () => { setDraft(null); setError(null); void qc.invalidateQueries({ queryKey: plk.all }); },
    onError: (e) => setError(errorMessage(e)),
  });
  const cur = draft ?? s.data;
  if (!cur) return <Loader2 className="animate-spin text-muted" />;
  const set = (patch: Partial<PlannerSettings>) => setDraft({ ...cur, ...patch });
  const num = (v: string) => (v.trim() === '' ? null : Number(v));
  const rule = (a: Activity) => cur.trainingRules.find((r) => r.activity === a);
  const setRule = (a: Activity, patch: { energyDeltaKcal?: number | null; carbsDeltaG?: number | null }) => {
    const prev = rule(a) ?? { activity: a, energyDeltaKcal: null, carbsDeltaG: null };
    const next = { ...prev, ...patch };
    const rest = cur.trainingRules.filter((r) => r.activity !== a);
    set({ trainingRules: next.energyDeltaKcal == null && next.carbsDeltaG == null ? rest : [...rest, next] });
  };
  const dayTemplates = t.data?.filter((x) => x.kind === 'day') ?? [];
  const submit = () => {
    const parsed = settingsSchema.safeParse(cur);
    if (!parsed.success) return setError('Revisa los valores: alguno está fuera de rango.');
    save.mutate(cur);
  };
  return (
    <div className="flex flex-col gap-4 text-sm">
      <section className="flex flex-col gap-2">
        <h3 className="font-semibold">Comparación con objetivos</h3>
        <label className="flex items-center justify-between gap-2">Tolerancia «en rango» (%)
          <input aria-label="Tolerancia" type="number" min={0} max={50} value={cur.tolerancePct} onChange={(e) => set({ tolerancePct: Number(e.target.value) })} className="w-20 rounded border border-line px-1" />
        </label>
        <label className="flex items-center justify-between gap-2">Tu ración de fruta (g)
          <input aria-label="Ración de fruta" type="number" min={1} max={1000} value={cur.fruitServingG ?? ''} onChange={(e) => set({ fruitServingG: num(e.target.value) })} className="w-20 rounded border border-line px-1" />
        </label>
        <p className="text-xs text-muted">La tolerancia es un criterio de presentación de FOOD OS, no una recomendación. La ración de fruta la defines tú.</p>
      </section>
      <section className="flex flex-col gap-1.5">
        <h3 className="font-semibold">Variedad</h3>
        <p className="text-xs text-muted">Solo avisa y desempata al generar; nunca descarta tus comidas ni pasa por delante de tus preferencias.</p>
        {([['repeatFavorites', 'Repetir favoritas'], ['rotateProtein', 'Rotar fuente de proteína'], ['rotateVegetables', 'Rotar verduras'], ['rotateCarbBase', 'Rotar base de hidratos']] as const).map(([k, l]) => (
          <label key={k} className="flex items-center gap-2"><input type="checkbox" checked={cur.variety[k]} onChange={(e) => set({ variety: { ...cur.variety, [k]: e.target.checked } })} /> {l}</label>
        ))}
        <label className="flex items-center justify-between gap-2">Máx. repeticiones de una comida por semana
          <input aria-label="Máximo de repeticiones" type="number" min={1} max={84} value={cur.variety.maxRepeatsPerWeek ?? ''} onChange={(e) => set({ variety: { ...cur.variety, maxRepeatsPerWeek: num(e.target.value) } })} className="w-20 rounded border border-line px-1" />
        </label>
        <label className="flex items-center justify-between gap-2">Mín. grupos de alimentos por día
          <input aria-label="Mínimo de grupos" type="number" min={1} max={6} value={cur.variety.minFoodGroupsPerDay ?? ''} onChange={(e) => set({ variety: { ...cur.variety, minFoodGroupsPerDay: num(e.target.value) } })} className="w-20 rounded border border-line px-1" />
        </label>
      </section>
      <section className="flex flex-col gap-1.5">
        <h3 className="font-semibold">Reglas de días de entrenamiento</h3>
        <p className="text-xs text-muted">Marcar un entrenamiento no cambia calorías ni macros. Solo se aplican las reglas que escribas aquí, y solo a la comparación del día (tus objetivos guardados no cambian).</p>
        {RULE_ACTIVITIES.map((a) => (
          <div key={a} className="flex items-center justify-between gap-2 text-xs">
            <span className="w-24">{ACTIVITIES[a]}</span>
            <label className="flex items-center gap-1">Δ kcal<input aria-label={`Δ kcal ${ACTIVITIES[a]}`} type="number" value={rule(a)?.energyDeltaKcal ?? ''} onChange={(e) => setRule(a, { energyDeltaKcal: num(e.target.value) })} className="w-16 rounded border border-line px-1" /></label>
            <label className="flex items-center gap-1">Δ g HC<input aria-label={`Δ g HC ${ACTIVITIES[a]}`} type="number" value={rule(a)?.carbsDeltaG ?? ''} onChange={(e) => setRule(a, { carbsDeltaG: num(e.target.value) })} className="w-16 rounded border border-line px-1" /></label>
          </div>
        ))}
      </section>
      <section className="flex flex-col gap-1.5">
        <h3 className="font-semibold">Plantilla por tipo de día (al generar la semana)</h3>
        {(Object.keys(CATEGORIES) as DayCategory[]).map((c) => (
          <label key={c} className="flex items-center justify-between gap-2 text-xs">{CATEGORIES[c]}
            <select aria-label={`Plantilla ${CATEGORIES[c]}`} className="rounded border border-line px-1" value={cur.categoryTemplates[c] ?? ''} onChange={(e) => set({ categoryTemplates: { ...cur.categoryTemplates, [c]: e.target.value ? Number(e.target.value) : null } })}>
              <option value="">Ninguna</option>
              {dayTemplates.map((x) => <option key={x.id} value={x.id}>{x.name}</option>)}
            </select>
          </label>
        ))}
      </section>
      {error && <Notice tone="danger">{error}</Notice>}
      <div className="flex gap-2">
        <Button size="sm" disabled={!draft || save.isPending} onClick={submit}>Guardar ajustes</Button>
        {draft && <Button size="sm" variant="ghost" onClick={() => setDraft(null)}>Descartar</Button>}
      </div>
    </div>
  );
}

// ── Histórico de consumido ──────────────────────────────────────────────────

export function LogPanel({ date }: { date: string }) {
  const from = weekStart(date);
  const to = addDays(from, 6);
  const l = useQuery({ queryKey: [...plk.all, 'log', from], queryFn: () => plannerApi.log(from, to) });
  return (
    <div className="flex flex-col gap-2 text-xs">
      <p className="text-muted">Registro de lo consumido esta semana. Es histórico: no se edita ni se borra; deshacer añade una anulación.</p>
      {l.data?.length === 0 && <p className="text-muted">Sin registros.</p>}
      <ul className="flex flex-col gap-1">
        {l.data?.map((x) => (
          <li key={x.id} className={cn('rounded-lg border border-line p-1.5', x.voidedAt && 'line-through opacity-60')}>
            {dayLabel(x.date)} · {x.slotName} {x.timeHhmm} · {x.mealName} v{x.versionNo} · {fmt(x.servings, 2)} rac. · {x.values.metrics[0]?.value == null ? 's/d' : `${fmt(x.values.metrics[0].value, 0)} kcal`}
            {x.voidedAt && ' (anulado)'}
          </li>
        ))}
      </ul>
    </div>
  );
}

