import { useState } from 'react';
import { DndContext, PointerSensor, useSensor, useSensors, type DragEndEvent } from '@dnd-kit/core';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ChevronLeft, ChevronRight, Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { cn } from '@/lib/utils';
import { errorMessage } from '@/lib/ipc';
import { useGenerator } from '@/features/generator/store';
import type { GenTarget } from '@/lib/generator';
import type { TargetMetric } from '@/lib/meals';
import { addDays, isoDate, monthGrid, parseIso, plannerApi, plk, weekStart, type SlotDef } from '@/lib/planner';
import { usePlanner, type PlannerView, type SideTab } from './store';
import { DayDetail, MonthGrid, SlotTargets, WeekGrid } from './Calendar';
import { LogPanel, MealLibrary, SettingsPanel, SummaryPanel, TemplatesPanel } from './Panels';

function range(view: PlannerView, date: string) {
  if (view === 'day') return { from: date, to: date };
  if (view === 'week') return { from: weekStart(date), to: addDays(weekStart(date), 6) };
  return monthGrid(date);
}

const TABS: [SideTab, string][] = [['meals', 'Comidas'], ['summary', 'Resumen'], ['templates', 'Plantillas'], ['settings', 'Ajustes'], ['log', 'Consumido']];
const VIEWS: [PlannerView, string][] = [['day', 'Día'], ['week', 'Semana'], ['month', 'Mes']];

/** Objetivos de una franja → objetivos del generador (preferidos; el usuario puede cambiarlos). */
function slotTargets(slot: SlotDef): GenTarget[] {
  const map: [keyof SlotDef['targets'], TargetMetric][] = [
    ['energyKcal', 'energy_kcal'], ['proteinG', 'protein_g'], ['carbsG', 'carbohydrate_g'], ['fatG', 'fat_g'], ['fiberG', 'fiber_g'], ['vegetablesG', 'vegetables_g'], ['fruitG', 'fruit_g'],
  ];
  return map.flatMap(([k, metric]) => {
    const v = slot.targets[k];
    return v != null && v > 0 ? [{ metric, value: v, level: 'preferred' as const }] : [];
  });
}

export function PlannerPage({ onOpenGenerator }: { onOpenGenerator?: () => void }) {
  const p = usePlanner();
  const qc = useQueryClient();
  const r = range(p.view, p.date);
  const plan = useQuery({ queryKey: plk.plan(r.from, r.to), queryFn: () => plannerApi.plan(r.from, r.to) });
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));
  const [dropError, setDropError] = useState<string | null>(null);
  const drop = useMutation({
    mutationFn: (fn: () => Promise<unknown>) => fn(),
    onSuccess: () => { setDropError(null); void qc.invalidateQueries({ queryKey: plk.all }); },
    onError: (e) => setDropError(errorMessage(e)),
  });

  function onDragEnd(e: DragEndEvent) {
    const target = e.over?.data.current as { date: string; slotPosition: number } | undefined;
    const id = String(e.active.id);
    if (!target) return;
    if (id.startsWith('meal:')) {
      const mealId = Number(id.slice(5));
      drop.mutate(() => plannerApi.add({ date: target.date, slotPosition: target.slotPosition, mealId }));
    } else if (id.startsWith('entry:')) {
      drop.mutate(() => plannerApi.move(Number(id.slice(6)), target.date, target.slotPosition));
    }
  }

  const step = (dir: -1 | 1) => {
    if (p.view === 'day') return p.set({ date: addDays(p.date, dir) });
    if (p.view === 'week') return p.set({ date: addDays(p.date, dir * 7) });
    const d = parseIso(p.date);
    p.set({ date: isoDate(new Date(d.getFullYear(), d.getMonth() + dir, 1)) });
  };

  const generate = onOpenGenerator
    ? (date: string, slot: SlotDef) => {
        useGenerator.getState().setTargets(slotTargets(slot));
        p.set({ pendingAssign: { date, slotPosition: slot.position, slotName: slot.name } });
        onOpenGenerator();
      }
    : undefined;

  const title =
    p.view === 'month'
      ? parseIso(p.date).toLocaleDateString('es-ES', { month: 'long', year: 'numeric' })
      : p.view === 'week'
        ? `Semana del ${parseIso(weekStart(p.date)).toLocaleDateString('es-ES', { day: 'numeric', month: 'long' })}`
        : parseIso(p.date).toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });

  return (
    <DndContext sensors={sensors} onDragEnd={onDragEnd}>
      <div className="grid h-full grid-cols-[minmax(0,1fr)_22rem] gap-4 p-4">
        <main className="flex min-w-0 flex-col gap-3">
          <header className="flex flex-wrap items-center gap-2">
            <h1 className="mr-auto text-lg font-semibold first-letter:uppercase">{title}</h1>
            <div role="tablist" aria-label="Vista" className="flex rounded-full border border-line p-0.5 text-sm">
              {VIEWS.map(([v, l]) => (
                <button key={v} role="tab" aria-selected={p.view === v} onClick={() => p.set({ view: v })} className={cn('rounded-full px-3 py-1', p.view === v && 'bg-brand text-white')}>{l}</button>
              ))}
            </div>
            <Button variant="outline" size="icon" aria-label="Anterior" onClick={() => step(-1)}><ChevronLeft /></Button>
            <Button variant="outline" size="sm" onClick={() => p.set({ date: isoDate(new Date()) })}>Hoy</Button>
            <Button variant="outline" size="icon" aria-label="Siguiente" onClick={() => step(1)}><ChevronRight /></Button>
            <input aria-label="Ir a fecha" type="date" value={p.date} onChange={(e) => e.target.value && p.set({ date: e.target.value })} className="h-9 rounded-full border border-line px-3 text-sm" />
          </header>
          <Notice>Lo planificado es editable. Al marcar una comida como completada se guarda en tu registro de consumido, que no se modifica: editar una comida guardada crea una versión nueva y no cambia lo ya registrado.</Notice>
          {p.pendingAssign && (
            <Notice tone="warn">
              Al guardar una comida nueva en «Platos» se asignará a {p.pendingAssign.slotName} del {p.pendingAssign.date}.{' '}
              <button className="underline" onClick={() => p.set({ pendingAssign: null })}>Cancelar</button>
            </Notice>
          )}
          {dropError && <Notice tone="danger">{dropError}</Notice>}
          {plan.isLoading && <Loader2 className="animate-spin text-muted" />}
          {plan.error && <Notice tone="danger">{errorMessage(plan.error)}</Notice>}
          {plan.data && plan.data.slots.length === 0 && <Notice tone="warn">Configura tu horario de comidas en «Perfil y preferencias» para planificar.</Notice>}
          {plan.data && (
            <div className="min-h-0 flex-1 overflow-auto">
              {p.view === 'day' && <DayDetail plan={plan.data} onGenerate={generate} />}
              {p.view === 'week' && (
                <div className="flex flex-col gap-3">
                  <WeekGrid plan={plan.data} onGenerate={generate} />
                  <SlotTargets plan={plan.data} />
                </div>
              )}
              {p.view === 'month' && <MonthGrid plan={plan.data} month={parseIso(p.date).getMonth() + 1} onOpenDay={(d) => p.set({ view: 'day', date: d })} />}
            </div>
          )}
        </main>
        <aside className="flex min-h-0 flex-col gap-3 overflow-auto rounded-2xl border border-line bg-card p-3">
          <div role="tablist" aria-label="Panel" className="flex flex-wrap gap-1 text-xs">
            {TABS.map(([t, l]) => (
              <button key={t} role="tab" aria-selected={p.tab === t} onClick={() => p.set({ tab: t })} className={cn('rounded-full px-2.5 py-1', p.tab === t ? 'bg-brand text-white' : 'text-muted hover:bg-brand-soft')}>{l}</button>
            ))}
          </div>
          {p.tab === 'meals' && <MealLibrary />}
          {p.tab === 'summary' && <SummaryPanel date={p.date} />}
          {p.tab === 'templates' && <TemplatesPanel date={p.date} />}
          {p.tab === 'settings' && <SettingsPanel />}
          {p.tab === 'log' && <LogPanel date={p.date} />}
        </aside>
      </div>
    </DndContext>
  );
}
