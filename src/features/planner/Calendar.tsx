import { useState } from 'react';
import { useDraggable, useDroppable } from '@dnd-kit/core';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import {
  ArrowDown, ArrowLeftRight, ArrowUp, Check, Copy, CopyPlus, GripVertical, Minus, Plus, SkipForward, Trash2, Undo2, Wand2,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import { errorMessage } from '@/lib/ipc';
import { fmt } from '@/lib/foodDb';
import {
  ACTIVITIES, PLAN_METRICS, STATUS, WEEKDAYS, dayLabel, plannerApi, plk, type Activity, type DayView, type EntryView, type PlanView, type SlotDef,
} from '@/lib/planner';
import { usePlanner } from './store';
import { AllocationTable, Composition, EntryMacros, StateBadge } from './shared';

function useAction() {
  const qc = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const m = useMutation({
    mutationFn: (fn: () => Promise<unknown>) => fn(),
    onSuccess: () => {
      setError(null);
      void qc.invalidateQueries({ queryKey: plk.all });
    },
    onError: (e) => setError(errorMessage(e)),
  });
  return { run: (fn: () => Promise<unknown>) => m.mutate(fn), pending: m.isPending, error };
}

export function EntryCard({ entry, siblings, compact }: { entry: EntryView; siblings: EntryView[]; compact?: boolean }) {
  const p = usePlanner();
  const { run, pending, error } = useAction();
  const done = entry.status === 'completed';
  const [copyTo, setCopyTo] = useState('');
  const { attributes, listeners, setNodeRef, isDragging } = useDraggable({ id: `entry:${entry.id}`, data: { entry }, disabled: done });
  const idx = siblings.findIndex((s) => s.id === entry.id);
  const reorder = (dir: -1 | 1) => {
    const ids = siblings.map((s) => s.id);
    const j = idx + dir;
    [ids[idx], ids[j]] = [ids[j], ids[idx]];
    run(() => plannerApi.reorder(entry.date, entry.slotPosition, ids));
  };
  const swapping = p.swapFrom != null && p.swapFrom !== entry.id;
  return (
    <div
      ref={setNodeRef}
      data-testid={`entry-${entry.id}`}
      className={cn(
        'rounded-xl border bg-card p-2 text-xs',
        done ? 'border-brand/40 bg-brand-soft/40' : 'border-line',
        entry.status === 'skipped' && 'opacity-60',
        isDragging && 'opacity-40',
        p.swapFrom === entry.id && 'ring-2 ring-accent',
      )}
    >
      <div className="flex items-start gap-1">
        {!done && (
          <button aria-label={`Arrastrar ${entry.mealName}`} className="mt-0.5 cursor-grab text-muted" {...listeners} {...attributes}>
            <GripVertical className="size-3.5" />
          </button>
        )}
        <div className="min-w-0 flex-1">
          <p className="truncate font-medium">{entry.mealName}</p>
          <p className="text-[11px] text-muted">
            {entry.timeHhmm} · {fmt(entry.servings, 2)} rac. · {STATUS[entry.status]} · v{entry.versionNo}
          </p>
        </div>
      </div>
      <EntryMacros values={entry.values} />
      {!compact && <Composition values={entry.values} />}
      {entry.blockedFoods.length > 0 && (
        <p role="alert" className="text-[11px] text-danger">Contiene {entry.blockedFoods.join(', ')}, que ahora excluyes.</p>
      )}
      {!done && entry.latestVersionNo > entry.versionNo && (
        <div className="mt-1 flex flex-wrap items-center gap-1 text-[11px] text-warn">
          Hay versión nueva (v{entry.latestVersionNo}).
          <button className="underline" onClick={() => run(() => plannerApi.useLatest(entry.id))}>Usar v{entry.latestVersionNo}</button>
          <button className="underline" onClick={() => run(() => plannerApi.useLatest(entry.id, entry.date))}>en todas las planificadas desde aquí</button>
        </div>
      )}
      <div className="mt-1 flex flex-wrap gap-0.5">
        {done ? (
          <IconBtn label="Deshacer completada" onClick={() => run(() => plannerApi.undo(entry.id))}><Undo2 /></IconBtn>
        ) : (
          <>
            <IconBtn label="Marcar completada" onClick={() => run(() => plannerApi.complete(entry.id))}><Check /></IconBtn>
            <IconBtn label={entry.status === 'skipped' ? 'Volver a planificar' : 'Omitir'} onClick={() => run(() => plannerApi.update(entry.id, { skipped: entry.status !== 'skipped' }))}><SkipForward /></IconBtn>
            <IconBtn label="Menos raciones" disabled={entry.servings <= 0.5} onClick={() => run(() => plannerApi.update(entry.id, { servings: Math.max(0.5, entry.servings - 0.5) }))}><Minus /></IconBtn>
            <IconBtn label="Más raciones" disabled={entry.servings >= 20} onClick={() => run(() => plannerApi.update(entry.id, { servings: Math.min(20, entry.servings + 0.5) }))}><Plus /></IconBtn>
            {idx > 0 && <IconBtn label="Subir" onClick={() => reorder(-1)}><ArrowUp /></IconBtn>}
            {idx < siblings.length - 1 && <IconBtn label="Bajar" onClick={() => reorder(1)}><ArrowDown /></IconBtn>}
            <IconBtn
              label={swapping ? 'Intercambiar con la elegida' : p.swapFrom === entry.id ? 'Cancelar intercambio' : 'Intercambiar'}
              onClick={() => {
                if (swapping) {
                  const a = p.swapFrom!;
                  p.set({ swapFrom: null });
                  run(() => plannerApi.swap(a, entry.id));
                } else p.set({ swapFrom: p.swapFrom === entry.id ? null : entry.id });
              }}
            ><ArrowLeftRight /></IconBtn>
            <IconBtn label="Quitar" onClick={() => run(() => plannerApi.remove(entry.id))}><Trash2 /></IconBtn>
          </>
        )}
        <IconBtn label="Duplicar" onClick={() => run(() => plannerApi.duplicate(entry.id))}><CopyPlus /></IconBtn>
        {!compact && (
          <span className="inline-flex items-center gap-0.5">
            <input aria-label="Copiar a fecha" type="date" value={copyTo} onChange={(e) => setCopyTo(e.target.value)} className="h-6 rounded border border-line px-1 text-[11px]" />
            <IconBtn label="Copiar a otro día" disabled={!copyTo} onClick={() => run(() => plannerApi.copy(entry.id, copyTo))}><Copy /></IconBtn>
          </span>
        )}
      </div>
      {pending && <p className="text-[11px] text-muted">Guardando…</p>}
      {error && <p role="alert" className="text-[11px] text-danger">{error}</p>}
    </div>
  );
}

function IconBtn({ label, children, ...props }: React.ButtonHTMLAttributes<HTMLButtonElement> & { label: string }) {
  return (
    <button aria-label={label} title={label} className="rounded p-1 text-muted hover:bg-brand-soft hover:text-brand disabled:opacity-30 [&_svg]:size-3.5" {...props}>
      {children}
    </button>
  );
}

export function SlotCell({ day, slot, entries, compact, onGenerate }: { day: string; slot: SlotDef; entries: EntryView[]; compact?: boolean; onGenerate?: (date: string, slot: SlotDef) => void }) {
  const { isOver, setNodeRef } = useDroppable({ id: `slot:${day}:${slot.position}`, data: { date: day, slotPosition: slot.position } });
  const p = usePlanner();
  const { run, error } = useAction();
  return (
    <div ref={setNodeRef} data-testid={`slot-${day}-${slot.position}`} className={cn('flex min-h-16 flex-col gap-1 rounded-xl border border-dashed p-1.5', isOver ? 'border-brand bg-brand-soft' : 'border-line/70')}>
      <div className="flex items-center justify-between text-[11px] text-muted">
        <span>{slot.name} · {slot.timeHhmm}{slot.targets.energyKcal != null && ` · obj. ${fmt(slot.targets.energyKcal, 0)} kcal`}</span>
        <span className="flex gap-0.5">
          {p.selectedMealId != null && (
            <IconBtn label={`Añadir a ${slot.name}`} onClick={() => run(() => plannerApi.add({ date: day, slotPosition: slot.position, mealId: p.selectedMealId! }))}><Plus /></IconBtn>
          )}
          {entries.length === 0 && onGenerate && (
            <IconBtn label={`Generar con el optimizador para ${slot.name}`} onClick={() => onGenerate(day, slot)}><Wand2 /></IconBtn>
          )}
        </span>
      </div>
      {entries.map((e) => <EntryCard key={e.id} entry={e} siblings={entries} compact={compact} />)}
      {error && <p role="alert" className="text-[11px] text-danger">{error}</p>}
    </div>
  );
}

const ALL_ACTIVITIES: Activity[] = ['strength', 'padel', 'running', 'rest', 'other_sport'];

export function ActivityChips({ day, compact = false }: { day: DayView; compact?: boolean }) {
  const { run } = useAction();
  const has = (a: Activity) => day.activities.some((x) => x.activity === a);
  const toggle = (a: Activity) =>
    run(() => plannerApi.setActivities(day.date, has(a) ? day.activities.filter((x) => x.activity !== a) : [...day.activities, { activity: a }]));
  const chips = (
    <div className="flex flex-wrap gap-1" aria-label={`Entrenamiento ${day.date}`}>
      {ALL_ACTIVITIES.map((a) => (
        <button key={a} aria-pressed={has(a)} onClick={() => toggle(a)} className={cn('rounded-full border px-2 py-0.5 text-[11px]', has(a) ? 'border-accent bg-accent text-white' : 'border-line text-muted')}>
          {ACTIVITIES[a]}
        </button>
      ))}
    </div>
  );
  // En la semana, un desplegable por día: los cinco chips ocupaban media columna.
  if (!compact) return chips;
  const chosen = day.activities.map((x) => ACTIVITIES[x.activity]).join(', ');
  return (
    <details className="group text-[11px]">
      <summary className="flex cursor-pointer list-none items-center gap-1 rounded-lg px-1 py-0.5 text-muted hover:bg-line/50 [&::-webkit-details-marker]:hidden">
        <span className="truncate">{chosen ? <span className="font-medium text-accent">{chosen}</span> : 'Entreno'}</span>
        <span aria-hidden className="ml-auto text-[9px] transition group-open:rotate-180">▾</span>
      </summary>
      <div className="mt-1">{chips}</div>
    </details>
  );
}

function DayColumn({ plan, day, compact, onGenerate }: { plan: PlanView; day: DayView; compact?: boolean; onGenerate?: (date: string, slot: SlotDef) => void }) {
  const energy = day.totals.rows[0];
  const orphan = day.entries.filter((e) => e.slotPosition >= plan.slots.length);
  return (
    <section aria-label={dayLabel(day.date)} className="flex min-w-0 flex-col gap-1.5">
      <header className="flex flex-col gap-1">
        <div className="flex items-center justify-between gap-1">
          <h3 className="text-sm font-semibold first-letter:uppercase">{dayLabel(day.date)}</h3>
          {energy && <StateBadge state={energy.state} />}
        </div>
        <p className="text-[11px] tabular-nums text-muted">
          {energy?.planned.value == null ? 's/d' : fmt(energy.planned.value, 0)} / {energy?.target == null ? '—' : fmt(energy.target, 0)} kcal
          {day.totals.targets.adjustment && ` · regla tuya: ${ACTIVITIES[day.totals.targets.adjustment.activity]}`}
        </p>
        <ActivityChips day={day} compact={compact} />
      </header>
      {plan.slots.map((s) => (
        <SlotCell key={s.position} day={day.date} slot={s} entries={day.entries.filter((e) => e.slotPosition === s.position)} compact={compact} onGenerate={onGenerate} />
      ))}
      {orphan.length > 0 && (
        <div className="rounded-xl border border-warn p-1.5 text-[11px]">
          <p className="text-warn">Franjas que ya no están en tu horario:</p>
          {orphan.map((e) => <EntryCard key={e.id} entry={e} siblings={[e]} compact />)}
        </div>
      )}
    </section>
  );
}

export function WeekGrid({ plan, onGenerate }: { plan: PlanView; onGenerate?: (date: string, slot: SlotDef) => void }) {
  return (
    <div className="grid grid-cols-[repeat(7,minmax(7rem,1fr))] gap-2 overflow-x-auto pb-1">
      {plan.days.map((d) => <DayColumn key={d.date} plan={plan} day={d} compact onGenerate={onGenerate} />)}
    </div>
  );
}

export function DayDetail({ plan, onGenerate }: { plan: PlanView; onGenerate?: (date: string, slot: SlotDef) => void }) {
  const day = plan.days[0];
  if (!day) return null;
  return (
    <div className="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,22rem)]">
      <DayColumn plan={plan} day={day} onGenerate={onGenerate} />
      <div className="flex flex-col gap-3">
        <div className="rounded-2xl border border-line bg-card p-3">
          <h3 className="mb-1 text-sm font-semibold">Reparto del día frente a objetivos</h3>
          <AllocationTable rows={day.totals.rows} />
          <p className="mt-2 text-[11px] text-muted">
            Tolerancia ±{fmt(plan.settings.tolerancePct, 0)} % (ajustable; criterio de FOOD OS, no una recomendación). * = faltan datos de algún alimento.
            {plan.settings.fruitServingG == null && ' Define tu ración de fruta en Ajustes para verla en raciones.'}
          </p>
        </div>
        <SlotTargets plan={plan} />
      </div>
    </div>
  );
}

export function SlotTargets({ plan }: { plan: PlanView }) {
  const rows = plan.slotTargets.filter((r) => r.daily != null);
  if (rows.length === 0) return null;
  return (
    <div className="rounded-2xl border border-line bg-card p-3 text-xs">
      <h3 className="mb-1 text-sm font-semibold">Objetivos por comida frente al diario</h3>
      <p className="mb-1 text-[11px] text-muted">Las comidas no tienen por qué tener objetivos iguales; solo se señala lo que queda sin asignar o sobra.</p>
      {rows.map((r) => (
        <p key={r.metric} className="flex justify-between tabular-nums">
          <span>{PLAN_METRICS[r.metric].label}</span>
          <span>
            {r.slotsSum == null ? '—' : fmt(r.slotsSum, 0)} / {fmt(r.daily!, 0)}
            {r.unallocated != null && Math.abs(r.unallocated) > 0.5 && (r.unallocated > 0 ? ` · sin asignar ${fmt(r.unallocated, 0)}` : ` · sobreasignado ${fmt(-r.unallocated, 0)}`)}
            {' '}<StateBadge state={r.state} />
          </span>
        </p>
      ))}
    </div>
  );
}

export function MonthGrid({ plan, month, onOpenDay }: { plan: PlanView; month: number; onOpenDay: (d: string) => void }) {
  return (
    <div>
      <div className="mb-1 grid grid-cols-7 gap-1 text-center text-xs text-muted">{WEEKDAYS.map((w) => <span key={w}>{w}</span>)}</div>
      <div className="grid grid-cols-7 gap-1">
        {plan.days.map((d) => {
          const e = d.totals.rows[0];
          const inMonth = Number(d.date.slice(5, 7)) === month;
          return (
            <button key={d.date} onClick={() => onOpenDay(d.date)} aria-label={`Abrir ${d.date}`} className={cn('flex min-h-20 flex-col items-start gap-0.5 rounded-xl border border-line p-1.5 text-left text-[11px]', !inMonth && 'opacity-40')}>
              <span className="font-semibold">{Number(d.date.slice(8))}</span>
              {d.entries.length > 0 && (
                <span className="tabular-nums">
                  {e?.planned.value == null ? 's/d' : fmt(e.planned.value, 0)}{e?.target != null && ` / ${fmt(e.target, 0)}`} kcal
                </span>
              )}
              <span className="text-muted">{d.totals.plannedCount + d.totals.completedCount} comidas · {d.totals.completedCount} hechas</span>
              {e && d.entries.length > 0 && <StateBadge state={e.state} />}
              {d.activities.length > 0 && <span className="text-accent">{d.activities.map((a) => ACTIVITIES[a.activity]).join(', ')}</span>}
            </button>
          );
        })}
      </div>
    </div>
  );
}

