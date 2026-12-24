import { useEffect, useMemo, useRef, useState } from 'react';
import { useMutation, useQuery } from '@tanstack/react-query';
import { ArrowLeft, ArrowRight, Check, Loader2, Pause, Play, Timer, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { mealApi, mk } from '@/lib/meals';
import { plannerApi } from '@/lib/planner';
import { recipeApi, rk } from '@/lib/recipes';
import { nowHhmm } from '@/lib/tracking';
import { nearestSlot, servingsText, todayIso } from '@/lib/week';
import { cn, fmt } from '@/lib/utils';
import { RecipeImage } from '@/features/recipes/RecipeImage';
import { RecipeVideo } from '@/features/recipes/RecipeVideo';
import { addToPlan, useRecipes, useRefreshPlan } from '@/features/recipes/queries';
import { clock, parseInstructions, stepMinutes } from './steps';
import { useCook, type CookSession } from './store';

function StepTimer({ minutes }: { minutes: number }) {
  const [end, setEnd] = useState<number | null>(null);
  const [left, setLeft] = useState(minutes * 60);
  const running = end != null;
  useEffect(() => {
    if (end == null) return;
    const id = setInterval(() => {
      const s = (end - Date.now()) / 1000;
      setLeft(Math.max(0, s));
      if (s <= 0) setEnd(null);
    }, 250);
    return () => clearInterval(id);
  }, [end]);
  const over = left <= 0;
  return (
    <div className={cn('inline-flex items-center gap-4 rounded-2xl px-5 py-3', over ? 'bg-accent text-white' : 'bg-brand-soft')}>
      <Timer className="size-6" aria-hidden />
      <span role="timer" aria-label="Temporizador" className="font-display text-4xl font-bold tabular-nums">{clock(left)}</span>
      <span aria-live="assertive" className="text-sm">{over ? '¡Tiempo!' : ''}</span>
      <Button variant={over ? 'outline' : 'default'} className={over ? 'text-ink' : ''} onClick={() => {
        if (over) setLeft(minutes * 60);
        else setEnd(running ? null : Date.now() + left * 1000);
      }}>
        {over ? 'Reiniciar' : running ? <><Pause /> Pausar</> : <><Play /> {left < minutes * 60 ? 'Seguir' : 'Empezar'}</>}
      </Button>
    </div>
  );
}

interface CookData { steps: string[]; ingredients: { key: string; name: string; text: string }[] }

/** Pasos e ingredientes: de la receta si la comida no se ha editado; si no, de la versión guardada. */
function useCookData(s: CookSession): { data: CookData | null; error: unknown } {
  const fromRecipe = s.recipeId != null && (s.versionNo ?? 1) === 1;
  const subs = s.substitutions ?? [];
  const recipe = useQuery({ queryKey: rk.detail(s.recipeId ?? '', subs), queryFn: () => recipeApi.get(s.recipeId!, subs), enabled: fromRecipe });
  const meal = useQuery({ queryKey: mk.meal(s.mealId ?? 0, s.versionNo ?? null), queryFn: () => mealApi.get(s.mealId!, s.versionNo ?? null), enabled: !fromRecipe && s.mealId != null });
  const data = useMemo<CookData | null>(() => {
    if (recipe.data) {
      const k = s.servings / recipe.data.recipe.servings;
      return { steps: recipe.data.recipe.steps, ingredients: recipe.data.ingredients.map((i) => ({ key: `${i.position}`, name: i.name, text: `${fmt(i.grams * k)} g` })) };
    }
    if (meal.data) {
      const v = meal.data.version;
      const k = s.servings / v.draft.servings;
      return {
        steps: parseInstructions(meal.data.instructions),
        ingredients: v.snapshot.result.ingredients.map((i) => ({ key: `${i.position}`, name: i.food.name, text: `${fmt(i.edibleAsWeighed * k)} ${i.food.basis === 'per_100ml' ? 'ml' : 'g'}` })),
      };
    }
    return null;
  }, [recipe.data, meal.data, s.servings]);
  return { data, error: recipe.error ?? meal.error };
}

/** Modo cocina a pantalla completa: ingredientes, un paso cada vez y registro al terminar. */
export function CookMode({ session: s }: { session: CookSession }) {
  const stop = useCook((c) => c.stop);
  const refresh = useRefreshPlan();
  const { byId } = useRecipes();
  const recipe = s.recipeId ? byId.get(s.recipeId) : undefined;
  const { data, error } = useCookData(s);
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const [step, setStep] = useState(0);
  const [picked, setPicked] = useState<string[]>([]);
  const ref = useRef<HTMLDivElement>(null);
  const steps = data?.steps ?? [];
  const last = steps.length + 1;
  const log = useMutation({
    mutationFn: async () => {
      if (s.entryId != null) return plannerApi.complete(s.entryId);
      const today = todayIso();
      const slot = nearestSlot((state.data?.mealPlan?.meals ?? []).map((m) => ({ position: m.position, name: m.name, timeHhmm: m.timeHhmm, targets: m.targets })), nowHhmm());
      const id = await addToPlan({ date: today, slotPosition: slot?.position ?? 0, recipeId: s.recipeId!, substitutions: s.substitutions, servings: s.servings });
      return plannerApi.complete(id);
    },
    onSuccess: async () => { await refresh(); stop(); },
  });

  useEffect(() => { ref.current?.focus(); }, []);
  useEffect(() => {
    function onKey(e: KeyboardEvent) {
      if (e.key === 'Escape') stop();
      if ((e.target as HTMLElement).closest?.('video, input')) return;
      if (e.key === 'ArrowRight') setStep((x) => Math.min(last, x + 1));
      if (e.key === 'ArrowLeft') setStep((x) => Math.max(0, x - 1));
    }
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [last, stop]);

  const minutes = step > 0 && step < last ? stepMinutes(steps[step - 1]) : null;
  const ingredients = (
    <ul className="space-y-1">
      {data?.ingredients.map((i) => {
        const on = picked.includes(i.key);
        return (
          <li key={i.key}>
            <label className={cn('flex cursor-pointer items-center gap-3 rounded-xl px-2 py-2 hover:bg-brand-soft/60', on && 'text-muted')}>
              <input type="checkbox" className="size-5 accent-brand" checked={on} onChange={() => setPicked((p) => (on ? p.filter((x) => x !== i.key) : [...p, i.key]))} />
              <span className={cn('flex-1', on && 'line-through')}>{i.name}</span>
              <span className="font-semibold tabular-nums">{i.text}</span>
            </label>
          </li>
        );
      })}
    </ul>
  );

  return (
    <div ref={ref} role="dialog" aria-modal="true" aria-label={`Cocinar ${s.title}`} tabIndex={-1} className="fixed inset-0 z-50 flex flex-col bg-paper outline-none">
      <header className="flex items-center gap-4 border-b border-line bg-card px-6 py-3">
        <div className="min-w-0 flex-1">
          <h1 className="truncate text-lg font-bold">{s.title}</h1>
          <p className="text-xs text-muted">{servingsText(s.servings)}{recipe && ` · ${recipe.minutes} min`}</p>
        </div>
        <div className="flex gap-1.5" aria-hidden>{Array.from({ length: last + 1 }, (_, i) => <span key={i} className={cn('h-1.5 w-8 rounded-full', i <= step ? 'bg-brand' : 'bg-line')} />)}</div>
        <Button variant="ghost" onClick={stop}><X /> Salir</Button>
      </header>

      {error ? <div className="p-8"><Notice tone="danger">{errorMessage(error)}</Notice></div> : !data ? <div className="flex flex-1 items-center justify-center text-muted"><Loader2 className="animate-spin" /></div> : (
        <main className="grid min-h-0 flex-1 lg:grid-cols-[1fr_1.25fr]">
          <div className="hidden min-h-0 overflow-y-auto bg-card lg:block">
            {recipe && <RecipeImage photo={recipe.photo} plate={recipe.plate} format={recipe.format} className={cn('w-full', recipe.video || step > 0 ? 'aspect-[16/10]' : 'h-full')} eager />}
            <div className="space-y-5 p-6">
              {recipe?.video && <RecipeVideo video={recipe.video} />}
              {step > 0 && step < last && <section aria-label="Ingredientes"><h2 className="mb-2 text-lg font-bold">Ingredientes</h2>{ingredients}</section>}
            </div>
          </div>
          <div className="flex min-h-0 flex-col justify-center overflow-y-auto px-10 py-8" aria-live="polite">
            {step === 0 && (
              <div className="mx-auto w-full max-w-xl">
                <h2 className="mb-4 text-4xl font-extrabold">Saca esto</h2>
                {ingredients}
                {steps.length === 0 && <Notice className="mt-4">Esta comida no tiene pasos guardados.</Notice>}
              </div>
            )}
            {step > 0 && step < last && (
              <div className="max-w-2xl space-y-8">
                <p className="font-display text-xl font-bold text-brand">Paso {step} de {steps.length}</p>
                <p className="font-display text-[2.6rem] leading-[1.15] font-bold text-balance">{steps[step - 1]}</p>
                {minutes != null && <StepTimer key={step} minutes={minutes} />}
              </div>
            )}
            {step === last && (
              <div className="max-w-xl space-y-5">
                <h2 className="text-5xl font-extrabold">¡A comer!</h2>
                <p className="text-lg text-muted">{s.logged ? 'Ya la tenías registrada.' : 'Regístrala ahora y tu día se actualiza solo.'}</p>
                <div className="flex flex-wrap gap-3">
                  {!s.logged && <Button size="lg" variant="accent" disabled={log.isPending} onClick={() => log.mutate()}>{log.isPending ? <Loader2 className="animate-spin" /> : <Check />} Me lo he comido</Button>}
                  <Button size="lg" variant="outline" onClick={stop}>{s.logged ? 'Terminar' : 'Lo registro luego'}</Button>
                </div>
                {log.error && <Notice tone="danger">{errorMessage(log.error)}</Notice>}
              </div>
            )}
          </div>
        </main>
      )}

      <footer className="flex items-center justify-between border-t border-line bg-card px-6 py-4">
        <Button size="lg" variant="ghost" disabled={step === 0} onClick={() => setStep(step - 1)}><ArrowLeft /> Atrás</Button>
        <p className="hidden text-xs text-muted md:block">También con las flechas del teclado</p>
        {step === last ? <span /> : <Button size="lg" disabled={!data} onClick={() => setStep(step + 1)}>{step === 0 ? 'Empezar a cocinar' : step === last - 1 ? 'Terminado' : 'Siguiente'} <ArrowRight /></Button>}
      </footer>
    </div>
  );
}
