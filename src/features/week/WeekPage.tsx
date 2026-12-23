import { useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { Check, ChevronLeft, ChevronRight, Loader2, Plus, Shuffle, ShoppingBasket } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { Sheet } from '@/components/ui/sheet';
import { errorMessage } from '@/lib/ipc';
import { useNav } from '@/lib/nav';
import { addDays, metricValue, parseIso, plannerApi, plk, weekStart, WEEKDAYS, type DayView, type EntryView } from '@/lib/planner';
import { recipeApi } from '@/lib/recipes';
import { newSeed, servingsText, todayIso, weekLabel } from '@/lib/week';
import { cn, fmt } from '@/lib/utils';
import { useRecipes, useRefreshPlan } from '@/features/recipes/queries';
import { CreateWeekButton } from './CreateWeekButton';
import { EntryImage } from './EntryImage';
import { EntrySheet, RecipePicker, type SlotTarget } from './EntrySheet';

function EntryCard({ e, past, onOpen }: { e: EntryView; past: boolean; onOpen: () => void }) {
  const { byId } = useRecipes();
  const recipe = e.recipeId ? byId.get(e.recipeId) : undefined;
  const done = e.status === 'completed';
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-label={`${e.mealName}, ${e.slotName}${done ? ', registrada' : ''}`}
      className={cn('group w-full cursor-pointer overflow-hidden rounded-2xl bg-card text-left shadow-[0_1px_3px_rgba(22,33,27,0.12)] transition-shadow hover:shadow-lg', past && !done && 'opacity-60', e.blockedFoods.length > 0 && 'ring-2 ring-danger')}
    >
      <span className="relative block">
        <EntryImage entry={e} recipe={recipe} className="aspect-[4/3] w-full" />
        {done && <span className="absolute top-2 right-2 flex size-6 items-center justify-center rounded-full bg-brand text-white"><Check className="size-4" aria-hidden /></span>}
      </span>
      <span className="block px-2.5 pt-2 pb-2.5">
        <span className="line-clamp-2 min-h-9 text-[13px] leading-snug font-semibold">{e.mealName}</span>
        <span className="mt-1 block text-[11px] text-muted">
          {e.status === 'skipped' ? 'Saltada' : <>{e.servings !== 1 && `${servingsText(e.servings)} · `}{fmt(metricValue(e.values, 'energy_kcal'))} kcal</>}
        </span>
      </span>
    </button>
  );
}

function Shuffler({ date, count }: { date: string; count: number }) {
  const refresh = useRefreshPlan();
  const [asking, setAsking] = useState(false);
  const again = useMutation({
    mutationFn: () => recipeApi.planWeek(date, todayIso(), true, newSeed()),
    onSuccess: async () => { await refresh(); setAsking(false); },
  });
  if (!asking) return <Button variant="outline" onClick={() => setAsking(true)}><Shuffle /> Otra propuesta</Button>;
  return (
    <div role="group" aria-label="Confirmar otra propuesta" className="flex items-center gap-2 rounded-full border border-line bg-card py-1 pr-1 pl-4 text-sm">
      <span>{again.error ? errorMessage(again.error) : `Cambia ${count === 1 ? 'la comida propuesta' : `las ${count} comidas propuestas`}; las que elegiste tú se quedan.`}</span>
      <Button size="sm" disabled={again.isPending} onClick={() => again.mutate()}>{again.isPending && <Loader2 className="animate-spin" />} Cambiar</Button>
      <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>Cancelar</Button>
    </div>
  );
}

export function WeekPage() {
  const today = todayIso();
  const [monday, setMonday] = useState(() => weekStart(today));
  const [open, setOpen] = useState<number | null>(null);
  const [adding, setAdding] = useState<SlotTarget | null>(null);
  const go = useNav((s) => s.go);
  const to = addDays(monday, 6);
  const plan = useQuery({ queryKey: plk.plan(monday, to), queryFn: () => plannerApi.plan(monday, to) });
  if (plan.error) return <div className="p-8"><Notice tone="danger">{errorMessage(plan.error)}</Notice></div>;
  if (!plan.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;

  const { days, slots } = plan.data;
  const entries = days.flatMap((d) => d.entries);
  const selected = entries.find((e) => e.id === open);
  const isPast = to < today;
  const generated = entries.filter((e) => e.date >= today && e.origin === 'generated' && e.status === 'planned').length;
  const gaps = days.some((d) => d.date >= today && slots.some((s) => !d.entries.some((e) => e.slotPosition === s.position)));
  // Un día pasado sin comidas no aporta nada: se pliega para dar sitio al resto.
  const folded = (d: DayView) => !isPast && d.date < today && d.entries.length === 0;
  const kcal = (d: DayView) => d.totals.rows.find((r) => r.metric === 'energy_kcal');

  return (
    <div className="flex h-full flex-col">
      <header className="flex flex-wrap items-center gap-3 px-7 pt-6 pb-4">
        <div className="mr-auto">
          <h1 className="text-3xl font-bold">{monday === weekStart(today) ? 'Tu semana' : 'Semana'}</h1>
          <div className="mt-1 flex items-center gap-1 text-sm text-muted">
            <Button variant="ghost" size="icon" className="size-7" aria-label="Semana anterior" onClick={() => setMonday(addDays(monday, -7))}><ChevronLeft /></Button>
            <span aria-live="polite">Del {weekLabel(monday)}</span>
            <Button variant="ghost" size="icon" className="size-7" aria-label="Semana siguiente" onClick={() => setMonday(addDays(monday, 7))}><ChevronRight /></Button>
            {monday !== weekStart(today) && <Button variant="ghost" size="sm" onClick={() => setMonday(weekStart(today))}>Ir a esta semana</Button>}
          </div>
        </div>
        {generated > 0 && <Shuffler key={monday} date={monday} count={generated} />}
        {entries.length > 0 && !isPast && <Button variant="accent" onClick={() => go('list')}><ShoppingBasket /> Hacer la compra</Button>}
      </header>

      {!isPast && gaps && (
        <div className="mx-7 mb-4 flex flex-wrap items-center justify-between gap-4 rounded-2xl bg-brand-soft px-5 py-4">
          <p className="max-w-xl text-sm">{entries.length === 0 ? 'Rellenamos la semana con recetas que encajan con tu objetivo, tus gustos y tu tiempo. Luego cambias lo que quieras.' : 'Hay huecos sin comida. Puedes rellenarlos de una vez o añadir recetas una a una.'}</p>
          <CreateWeekButton weeks={[monday]} label={entries.length === 0 ? 'Crear mi semana' : 'Rellenar huecos'} />
        </div>
      )}

      <div className="min-h-0 flex-1 overflow-auto px-7 pb-7">
        <div className="grid min-w-[920px] gap-3" style={{ gridTemplateColumns: days.map((d) => (folded(d) ? '2.75rem' : 'minmax(0, 1fr)')).join(' ') }}>
          {days.map((d, i) => {
            const isToday = d.date === today;
            const e = kcal(d);
            if (folded(d)) {
              return (
                <section key={d.date} aria-label={`${WEEKDAYS[i]} ${parseIso(d.date).getDate()}, sin comidas`} className="rounded-2xl bg-line/40 py-2 text-center text-muted">
                  <span className="block text-[11px]">{WEEKDAYS[i]}</span>
                  <span className="font-display font-bold">{parseIso(d.date).getDate()}</span>
                </section>
              );
            }
            return (
              <section key={d.date} aria-label={`${WEEKDAYS[i]} ${parseIso(d.date).getDate()}`} className="flex flex-col gap-3">
                <div className={cn('sticky top-0 z-10 flex items-baseline justify-between rounded-xl px-2.5 py-1.5', isToday ? 'bg-brand text-white' : 'bg-paper')}>
                  <span className="font-display font-bold">{isToday ? 'Hoy' : WEEKDAYS[i]} {parseIso(d.date).getDate()}</span>
                  <span className={cn('text-[11px] tabular-nums', isToday ? 'text-white/85' : 'text-muted')}>{d.entries.length > 0 && `${fmt(e?.planned.value)} kcal`}</span>
                </div>
                {slots.map((s) => {
                  const here = d.entries.filter((x) => x.slotPosition === s.position);
                  return (
                    <div key={s.position} className="space-y-1.5">
                      <p className="px-1 text-[11px] font-medium text-muted">{s.name}</p>
                      {here.map((x) => <EntryCard key={x.id} e={x} past={d.date < today} onOpen={() => setOpen(x.id)} />)}
                      {here.length === 0 && (d.date >= today ? (
                        <button type="button" onClick={() => setAdding({ date: d.date, slotPosition: s.position, slotName: s.name })} aria-label={`Añadir ${s.name} el ${WEEKDAYS[i]}`} className="relative block w-full cursor-pointer rounded-2xl border-2 border-dashed border-line text-muted hover:border-brand hover:text-brand">
                          <span className="block aspect-[4/3]" /><span className="block h-[70px]" />
                          <Plus className="absolute inset-0 m-auto size-5" aria-hidden />
                        </button>
                      ) : <div className="rounded-2xl bg-line/40" aria-hidden><div className="aspect-[4/3]" /><div className="h-[74px]" /></div>)}
                    </div>
                  );
                })}
              </section>
            );
          })}
        </div>
      </div>
      {selected && <EntrySheet entry={selected} onClose={() => setOpen(null)} />}
      {adding && <Sheet label="Elegir receta" side="right" onClose={() => setAdding(null)}><RecipePicker target={adding} onDone={() => setAdding(null)} /></Sheet>}
    </div>
  );
}
