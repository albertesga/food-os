import { useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { ArrowRight, CalendarDays, Check, ChefHat, Clock, Loader2, ShoppingBasket } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { useNav } from '@/lib/nav';
import { addDays, metricValue, plannerApi, plk, weekStart, type EntryView } from '@/lib/planner';
import { shk, shoppingApi } from '@/lib/shopping';
import { nowHhmm, tk, trackingApi, type MetricRow } from '@/lib/tracking';
import { cookSession, longDay, nextEntry, servingsText, todayIso } from '@/lib/week';
import { cn, fmt } from '@/lib/utils';
import { useCook } from '@/features/cook/store';
import { useRecipes, useRefreshPlan } from '@/features/recipes/queries';
import { currentList } from '@/features/shopping/list';
import { CreateWeekButton } from '@/features/week/CreateWeekButton';
import { EntryImage } from '@/features/week/EntryImage';
import { EntrySheet } from '@/features/week/EntrySheet';
import { EnergyRing, MacroBar } from './rings';

function Hero({ e, onDetails }: { e: EntryView; onDetails: () => void }) {
  const refresh = useRefreshPlan();
  const { byId } = useRecipes();
  const start = useCook((s) => s.start);
  const recipe = e.recipeId ? byId.get(e.recipeId) : undefined;
  const eat = useMutation({ mutationFn: () => plannerApi.complete(e.id), onSuccess: refresh });
  return (
    <section aria-label="Próxima comida" className="grid overflow-hidden rounded-3xl bg-card shadow-[0_2px_16px_rgba(22,33,27,0.08)] lg:grid-cols-[1.15fr_1fr]">
      <div className="relative h-72 lg:h-80"><EntryImage entry={e} recipe={recipe} className="absolute inset-0 size-full" eager /></div>
      <div className="flex flex-col justify-center gap-4 p-8">
        <p className="text-sm font-medium text-muted">{e.slotName} · {e.timeHhmm}</p>
        <h2 className="text-3xl leading-[1.1] font-bold">{e.mealName}</h2>
        <p className="flex flex-wrap gap-x-4 text-sm text-muted">
          {recipe && <span className="inline-flex items-center gap-1"><Clock className="size-4" aria-hidden /> {recipe.minutes} min</span>}
          <span>{servingsText(e.servings)}</span>
          <span>{fmt(metricValue(e.values, 'energy_kcal'))} kcal</span>
          <span>{fmt(metricValue(e.values, 'protein_g'))} g de proteína</span>
        </p>
        {e.blockedFoods.length > 0 && <Notice tone="danger">Lleva {e.blockedFoods.join(', ')}, que no encaja con tus restricciones. Cámbiala.</Notice>}
        <div className="flex flex-wrap items-center gap-2 pt-1">
          <Button size="lg" variant="accent" onClick={() => start(cookSession(e))}><ChefHat /> Cocinar</Button>
          <Button size="lg" variant="outline" disabled={eat.isPending} onClick={() => eat.mutate()}>{eat.isPending ? <Loader2 className="animate-spin" /> : <Check />} Me lo he comido</Button>
        </div>
        <button type="button" onClick={onDetails} className="cursor-pointer self-start text-sm text-brand underline-offset-4 hover:underline">Ver detalles o cambiarla</button>
        {eat.error && <p role="alert" className="text-sm text-danger">{errorMessage(eat.error)}</p>}
      </div>
    </section>
  );
}

/** Recorrido de la semana: qué está hecho y cuál es el siguiente paso. */
function Path({ planned, list, next }: { planned: number; list: { items: number; pending: number } | null; next: EntryView | null }) {
  const go = useNav((s) => s.go);
  const start = useCook((s) => s.start);
  const bought = list ? list.items - list.pending : 0;
  const steps: { icon: LucideIcon; title: string; text: string; done: boolean; onClick: () => void }[] = [
    { icon: CalendarDays, title: 'Planifica', text: planned ? `${planned} comidas esta semana` : 'Crea tu semana', done: planned > 0, onClick: () => go('week') },
    { icon: ShoppingBasket, title: 'Compra', text: list ? (list.pending ? `${bought} de ${list.items} en el carro` : 'Compra hecha') : 'Prepara la lista', done: !!list && list.pending === 0, onClick: () => go('list') },
    { icon: ChefHat, title: 'Cocina', text: next ? `Ahora: ${next.slotName.toLowerCase()}` : 'Nada pendiente hoy', done: planned > 0 && !next, onClick: () => (next ? start(cookSession(next)) : go('recipes')) },
  ];
  const current = steps.findIndex((s) => !s.done);
  return (
    <ol aria-label="Tu semana paso a paso" className="grid gap-3 sm:grid-cols-3">
      {steps.map(({ icon: Icon, ...s }, i) => (
        <li key={s.title}>
          <button type="button" onClick={s.onClick} className={cn('flex w-full cursor-pointer items-center gap-3 rounded-2xl px-4 py-3.5 text-left transition-colors', i === current ? 'bg-brand text-white' : 'bg-card hover:bg-brand-soft')}>
            <span className={cn('flex size-10 shrink-0 items-center justify-center rounded-full', i === current ? 'bg-white/15' : 'bg-brand-soft text-brand')}>{s.done ? <Check className="size-5" aria-label="Hecho" /> : <Icon className="size-5" aria-hidden />}</span>
            <span className="min-w-0 flex-1">
              <span className="block font-display font-bold">{s.title}</span>
              <span className={cn('block truncate text-xs', i === current ? 'text-white/85' : 'text-muted')}>{s.text}</span>
            </span>
            <ArrowRight className="size-4 shrink-0 opacity-60" aria-hidden />
          </button>
        </li>
      ))}
    </ol>
  );
}

export function HomePage() {
  const today = todayIso();
  const monday = weekStart(today);
  const now = nowHhmm();
  const [open, setOpen] = useState<number | null>(null);
  const { byId } = useRecipes();
  const go = useNav((s) => s.go);
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const plan = useQuery({ queryKey: plk.plan(monday, addDays(monday, 6)), queryFn: () => plannerApi.plan(monday, addDays(monday, 6)) });
  const day = useQuery({ queryKey: tk.day(today), queryFn: () => trackingApi.day(today, now) });
  const lists = useQuery({ queryKey: shk.lists, queryFn: shoppingApi.lists });

  if (plan.error) return <div className="p-8"><Notice tone="danger">{errorMessage(plan.error)}</Notice></div>;
  if (!plan.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  const todayView = plan.data.days.find((d) => d.date === today);
  const planned = plan.data.days.reduce((n, d) => n + d.entries.length, 0);
  const next = nextEntry(todayView, now);
  const rest = (todayView?.entries ?? []).filter((e) => e.id !== next?.id);
  const selected = todayView?.entries.find((e) => e.id === open);
  const row = (m: MetricRow['metric']) => day.data?.report.rows.find((r) => r.metric === m);
  const name = state.data?.profile?.nickname;

  return (
    <div className="mx-auto max-w-6xl space-y-6 px-8 py-7">
      <header>
        <p className="text-sm text-muted">{longDay(today)}</p>
        <h1 className="text-4xl font-extrabold">Hola{name ? `, ${name}` : ''}</h1>
      </header>

      {planned === 0 ? (
        <section aria-label="Crear la semana" className="relative overflow-hidden rounded-3xl bg-ink text-white">
          <img src="/recipe-photos/salmon-poke-bowl.jpg" alt="" className="absolute inset-0 size-full object-cover" />
          <div className="relative max-w-xl space-y-4 bg-gradient-to-r from-ink/90 via-ink/75 to-transparent p-10 pr-24">
            <h2 className="text-4xl leading-[1.05] font-extrabold">¿Qué comemos esta semana?</h2>
            <p className="text-white/90">Un botón y tienes todas las comidas, con sus recetas y las cantidades ajustadas a tu objetivo. Después, la lista de la compra sale sola.</p>
            <CreateWeekButton onDone={() => go('week')} />
          </div>
        </section>
      ) : next ? (
        <Hero key={next.id} e={next} onDetails={() => setOpen(next.id)} />
      ) : (
        <section className="flex flex-wrap items-center justify-between gap-4 rounded-3xl bg-brand-soft p-8">
          <div>
            <h2 className="text-2xl font-bold">{rest.length > 0 ? 'Todo registrado por hoy' : 'Hoy no hay nada planificado'}</h2>
            <p className="mt-1 text-sm text-muted">{rest.length > 0 ? 'Mañana seguimos con lo que hay en tu semana.' : 'Añade una receta a tu semana o rellena los huecos de una vez.'}</p>
          </div>
          <Button size="lg" onClick={() => go('week')}><CalendarDays /> Ver mi semana</Button>
        </section>
      )}

      <Path planned={planned} list={currentList(lists.data, monday) ?? null} next={next} />

      <div className="grid gap-6 lg:grid-cols-[1.4fr_1fr]">
        <section aria-label="Comidas de hoy">
          <h2 className="mb-3 text-xl font-bold">Hoy también</h2>
          {rest.length === 0 ? <p className="text-sm text-muted">No hay más comidas para hoy.</p> : (
            <ul className="grid gap-3 sm:grid-cols-2">
              {rest.map((e) => (
                <li key={e.id}>
                  <button type="button" onClick={() => setOpen(e.id)} className="flex w-full cursor-pointer items-center gap-3 rounded-2xl bg-card p-2.5 text-left hover:shadow-md">
                    <EntryImage entry={e} recipe={e.recipeId ? byId.get(e.recipeId) : undefined} className="size-20 shrink-0 rounded-xl" thumb />
                    <span className="min-w-0">
                      <span className="block text-xs text-muted">{e.slotName} · {e.timeHhmm}</span>
                      <span className="line-clamp-2 text-sm leading-snug font-semibold">{e.mealName}</span>
                      <span className={cn('mt-0.5 flex items-center gap-1 text-xs', e.status === 'completed' ? 'text-brand' : 'text-muted')}>
                        {e.status === 'completed' ? <><Check className="size-3.5" aria-hidden /> Registrada</> : e.status === 'skipped' ? 'Saltada' : `${fmt(metricValue(e.values, 'energy_kcal'))} kcal`}
                      </span>
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </section>

        <section aria-label="Lo que llevas hoy" className="rounded-3xl bg-card p-6">
          <h2 className="mb-4 text-xl font-bold">Lo que llevas hoy</h2>
          <div className="flex items-center gap-6">
            <EnergyRing row={row('energy_kcal')} />
            <div className="min-w-0 flex-1 space-y-3">
              <MacroBar label="Proteína" row={row('protein_g')} color="var(--color-protein)" />
              <MacroBar label="Hidratos" row={row('carbs_g')} color="var(--color-carbs)" />
              <MacroBar label="Grasa" row={row('fat_g')} color="var(--color-fat)" />
            </div>
          </div>
        </section>
      </div>
      {selected && <EntrySheet entry={selected} onClose={() => setOpen(null)} />}
    </div>
  );
}
