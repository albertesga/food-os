import { useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { ArrowLeft, BookOpen, Check, ChefHat, Clock, Loader2, Minus, Plus, RefreshCw, Trash2, Undo2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { Sheet } from '@/components/ui/sheet';
import { errorMessage } from '@/lib/ipc';
import { useNav } from '@/lib/nav';
import { metricValue, plannerApi, type EntryView, type PlanMetric } from '@/lib/planner';
import { recipeApi, rk } from '@/lib/recipes';
import { cookSession, longDay, servingsText } from '@/lib/week';
import { fmt } from '@/lib/utils';
import { useCook } from '@/features/cook/store';
import { RecipeImage } from '@/features/recipes/RecipeImage';
import { useRecipes, useRefreshPlan } from '@/features/recipes/queries';
import { EntryImage } from './EntryImage';

export interface SlotTarget { date: string; slotPosition: number; slotName: string }

/** Elegir receta para una franja: las que mejor encajan, con foto y raciones ya calculadas. */
export function RecipePicker({ target, replaceEntryId, onDone, onBack }: { target: SlotTarget; replaceEntryId?: number; onDone: () => void; onBack?: () => void }) {
  const refresh = useRefreshPlan();
  const options = useQuery({ queryKey: rk.options(target.slotPosition), queryFn: () => recipeApi.options(target.slotPosition) });
  const plan = useMutation({
    mutationFn: (recipeId: string) => recipeApi.plan({ date: target.date, slotPosition: target.slotPosition, recipeId, replaceEntryId }),
    onSuccess: async () => { await refresh(); onDone(); },
  });
  return (
    <div className="p-5">
      <div className="mb-4 flex items-center gap-2">
        {onBack && <Button variant="ghost" size="icon" aria-label="Volver" onClick={onBack}><ArrowLeft /></Button>}
        <div>
          <h2 className="text-xl font-bold">Elige una receta</h2>
          <p className="text-sm text-muted">{target.slotName} · {longDay(target.date)}</p>
        </div>
      </div>
      {(options.error || plan.error) && <Notice tone="danger" className="mb-3">{errorMessage(options.error ?? plan.error)}</Notice>}
      {!options.data && !options.error && <Loader2 className="mx-auto animate-spin text-muted" />}
      {options.data?.length === 0 && <Notice>No hay recetas disponibles para esta comida con tus restricciones.</Notice>}
      <ul className="space-y-2">
        {options.data?.map(({ recipe: r, servings, energyKcal }) => (
          <li key={r.id}>
            <button type="button" disabled={plan.isPending} onClick={() => plan.mutate(r.id)} className="flex w-full cursor-pointer items-center gap-3 rounded-2xl p-2 text-left hover:bg-brand-soft disabled:opacity-60">
              <RecipeImage photo={r.photo} plate={r.plate} format={r.format} className="h-20 w-24 shrink-0 rounded-xl" thumb />
              <span className="min-w-0">
                <span className="block text-sm leading-snug font-semibold">{r.name}</span>
                <span className="mt-0.5 block text-xs text-muted">{r.minutes} min · {servingsText(servings)} · {fmt(energyKcal)} kcal</span>
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

const FACTS: [PlanMetric, string, string][] = [['energy_kcal', 'Energía', 'kcal'], ['protein_g', 'Proteína', 'g'], ['carbs_g', 'Hidratos', 'g'], ['fat_g', 'Grasa', 'g']];

export function EntrySheet({ entry: e, onClose }: { entry: EntryView; onClose: () => void }) {
  const refresh = useRefreshPlan();
  const { byId } = useRecipes();
  const [picking, setPicking] = useState(false);
  const start = useCook((s) => s.start);
  const openRecipe = useNav((s) => s.openRecipe);
  const recipe = e.recipeId ? byId.get(e.recipeId) : undefined;
  const done = e.status === 'completed';
  const act = useMutation({ mutationFn: (f: () => Promise<unknown>) => f(), onSuccess: refresh });
  const andClose = (f: () => Promise<unknown>) => act.mutate(f, { onSuccess: onClose });
  const servings = (d: number) => act.mutate(() => plannerApi.update(e.id, { servings: Math.min(20, Math.max(0.5, e.servings + d)) }));

  return (
    <Sheet label={e.mealName} side="right" onClose={onClose}>
      {picking ? (
        <RecipePicker target={e} replaceEntryId={e.id} onDone={onClose} onBack={() => setPicking(false)} />
      ) : (
        <>
          <div className="relative">
            <EntryImage entry={e} recipe={recipe} className="aspect-[4/3] w-full" eager />
            <Button variant="outline" size="icon" aria-label="Cerrar" onClick={onClose} className="absolute top-3 right-3 border-0 shadow-md"><X /></Button>
          </div>
          <div className="space-y-5 p-5">
            <div>
              <p className="text-sm text-muted">{e.slotName} · {longDay(e.date)}{recipe && <> · <Clock className="inline size-3.5" aria-hidden /> {recipe.minutes} min</>}</p>
              <h2 className="mt-1 text-2xl leading-tight font-bold">{e.mealName}</h2>
            </div>
            {e.blockedFoods.length > 0 && <Notice tone="danger">Con tus restricciones actuales no deberías tomar: {e.blockedFoods.join(', ')}. Cambia esta comida.</Notice>}
            {act.error && <Notice tone="danger">{errorMessage(act.error)}</Notice>}
            <div className="flex flex-wrap gap-2">
              <Button variant="accent" size="lg" onClick={() => { start(cookSession(e)); onClose(); }}><ChefHat /> Cocinar</Button>
              {done ? (
                <Button size="lg" variant="outline" disabled={act.isPending} onClick={() => act.mutate(() => plannerApi.undo(e.id))}><Undo2 /> Deshacer registro</Button>
              ) : (
                <Button size="lg" variant="outline" disabled={act.isPending} onClick={() => andClose(() => plannerApi.complete(e.id))}><Check /> Me lo he comido</Button>
              )}
            </div>
            <div className="flex items-center justify-between rounded-2xl bg-paper px-4 py-3">
              <span className="text-sm font-medium">Tu cantidad</span>
              <span className="flex items-center gap-2">
                <Button size="icon" variant="outline" aria-label="Menos raciones" disabled={done || act.isPending || e.servings <= 0.5} onClick={() => servings(-0.5)}><Minus /></Button>
                <span className="w-24 text-center font-semibold tabular-nums" aria-live="polite">{servingsText(e.servings)}</span>
                <Button size="icon" variant="outline" aria-label="Más raciones" disabled={done || act.isPending} onClick={() => servings(0.5)}><Plus /></Button>
              </span>
            </div>
            <dl className="grid grid-cols-4 gap-2 text-center">
              {FACTS.map(([m, l, u]) => (
                <div key={m}><dt className="text-xs text-muted">{l}</dt><dd className="font-semibold tabular-nums">{fmt(metricValue(e.values, m))} {u}</dd></div>
              ))}
            </dl>
            <div className="flex flex-wrap gap-1 border-t border-line pt-3">
              {e.recipeId && <Button variant="ghost" size="sm" onClick={() => { openRecipe({ id: e.recipeId!, servings: e.servings, entryId: e.id }); onClose(); }}><BookOpen /> Ver receta</Button>}
              {!done && <Button variant="ghost" size="sm" onClick={() => setPicking(true)}><RefreshCw /> Cambiar</Button>}
              {!done && <Button variant="ghost" size="sm" disabled={act.isPending} onClick={() => andClose(() => plannerApi.remove(e.id))}><Trash2 /> Quitar</Button>}
            </div>
          </div>
        </>
      )}
    </Sheet>
  );
}
