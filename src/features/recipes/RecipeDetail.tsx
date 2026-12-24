import { useState, type ReactNode } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CalendarPlus, Check, ChefHat, ChevronDown, Clock, Heart, Loader2, Minus, Plus, Save, SlidersHorizontal, ThumbsDown, Undo2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { Sheet } from '@/components/ui/sheet';
import type { Total } from '@/lib/engine';
import { api, errorMessage, qk } from '@/lib/ipc';
import { mk, ROLES } from '@/lib/meals';
import { PREFERENCES } from '@/lib/labels';
import { useNav, type OpenRecipe } from '@/lib/nav';
import { addDays } from '@/lib/planner';
import { mediaSite, RECIPE_KINDS, recipeApi, rk, type RecipeAdaptation, type RecipeDetail as Detail, type Substitution } from '@/lib/recipes';
import { longDay, servingsText, todayIso } from '@/lib/week';
import { cn, fmt } from '@/lib/utils';
import { NutritionPanel } from '@/features/meal-builder/NutritionPanel';
import { useBuilder } from '@/features/meal-builder/store';
import { loadFoods } from '@/features/generator/format';
import { useCook } from '@/features/cook/store';
import { ReviewPanel } from '@/features/week/ReviewPanel';
import { AffinityBadge } from './RecipeCard';
import { addToPlan, useRecipePreference, useRefreshPlan } from './queries';
import { RecipeImage } from './RecipeImage';
import { RecipeVideo } from './RecipeVideo';

const SOURCE_SHORT: Record<string, string> = { 'usda-fdc-foundation': 'USDA Foundation', 'usda-fdc-sr-legacy': 'USDA SR Legacy' };

/** Bloque plegado: lo que no hace falta para cocinar. */
function More({ title, children }: { title: string; children: ReactNode }) {
  return (
    <details className="group rounded-2xl border border-line">
      <summary className="flex cursor-pointer list-none items-center justify-between px-4 py-3 text-sm font-semibold">{title}<ChevronDown className="size-4 transition-transform group-open:rotate-180" aria-hidden /></summary>
      <div className="border-t border-line p-4">{children}</div>
    </details>
  );
}

function Adaptations({ items, subs, onToggle }: { items: RecipeAdaptation[]; subs: Substitution[]; onToggle: (a: RecipeAdaptation) => void }) {
  return (
    <>
      <p className="mb-2 text-xs text-muted">Cambios por un ingrediente tuyo del mismo grupo y con la misma cantidad. No se aplican hasta que los aceptes y los valores se recalculan.</p>
      <ul className="space-y-1.5">
        {items.map((a) => {
          const on = subs.some((s) => s.position === a.position);
          return (
            <li key={`${a.position}-${a.toConceptId}`} className="flex items-center justify-between gap-2 text-sm">
              <span>Sustituir <b>{a.fromName}</b> por <b>{a.toName}</b> ({Math.round(a.grams)} g)</span>
              {a.toFoodId ? (
                <Button size="sm" variant={on ? 'default' : 'outline'} onClick={() => onToggle(a)} aria-pressed={on}>
                  {on ? <><Check /> Aplicada</> : 'Aplicar'}
                </Button>
              ) : <span className="text-xs text-muted">Sin datos importados</span>}
            </li>
          );
        })}
      </ul>
    </>
  );
}

function FitNotes({ d, onReview }: { d: Detail; onReview: () => void }) {
  const f = d.fit;
  return (
    <>
      {f.blocks.length > 0 && <Notice tone="danger">No apta: {f.blocks.map((b) => `${b.ingredient} (${b.message})`).join('; ')}.</Notice>}
      {f.blocks.length === 0 && f.needsReview.length > 0 && (
        <Notice tone="warn">
          Confirma antes los alérgenos de {[...new Set(f.needsReview.map((b) => b.ingredient))].join(', ')}: tus restricciones lo exigen.
          <Button size="sm" variant="outline" className="mt-2 block" onClick={onReview}>Revisar ingredientes</Button>
        </Notice>
      )}
      {f.warnings.length > 0 && <Notice tone="warn">{f.warnings.map((w) => `${w.ingredient}: ${w.message}`).join('; ')}</Notice>}
    </>
  );
}

/** Añadir a la semana: día (hoy y los seis siguientes) y comida. */
function AddToWeek({ recipeId, substitutions, servings }: { recipeId: string; substitutions: Substitution[]; servings: number }) {
  const refresh = useRefreshPlan();
  const today = todayIso();
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const slots = state.data?.mealPlan?.meals ?? [];
  const [date, setDate] = useState(today);
  const [slot, setSlot] = useState(0);
  const add = useMutation({ mutationFn: () => addToPlan({ date, slotPosition: slot, recipeId, substitutions, servings }), onSuccess: refresh });
  const cls = 'h-10 rounded-xl border border-line bg-card px-3 text-sm';
  return (
    <div className="flex flex-wrap items-center gap-2 rounded-2xl bg-brand-soft p-3">
      <select aria-label="Día" className={cls} value={date} onChange={(e) => { setDate(e.target.value); add.reset(); }}>
        {Array.from({ length: 7 }, (_, i) => addDays(today, i)).map((d, i) => <option key={d} value={d}>{i === 0 ? 'Hoy' : i === 1 ? 'Mañana' : longDay(d)}</option>)}
      </select>
      <select aria-label="Comida" className={cls} value={slot} onChange={(e) => { setSlot(Number(e.target.value)); add.reset(); }}>
        {slots.map((s) => <option key={s.position} value={s.position}>{s.name}</option>)}
      </select>
      <Button disabled={add.isPending || add.isSuccess || slots.length === 0} onClick={() => add.mutate()}>{add.isSuccess ? <><Check /> Añadida</> : 'Añadir'}</Button>
      {add.error && <p role="alert" className="w-full text-sm text-danger">{errorMessage(add.error)}</p>}
    </div>
  );
}

const PER_SERVING: [string, string[], string][] = [['kcal', ['energy_kcal'], ''], ['proteína', ['protein'], ' g'], ['hidratos', ['carbohydrate_available', 'carbohydrate_label', 'carbohydrate_total'], ' g'], ['grasa', ['fat_total'], ' g'], ['fibra', ['fiber'], ' g']];

/** Lo esencial de una ración, calculado por el motor. Sin dato, no se inventa: se marca. */
function PerServing({ totals }: { totals: Total[] }) {
  return (
    <section aria-label="Por ración" className="rounded-2xl bg-card p-4">
      <h3 className="mb-2 text-sm font-semibold">Por ración</h3>
      <dl className="grid grid-cols-5 gap-2 text-center">
        {PER_SERVING.map(([label, codes, unit]) => {
          const t = codes.map((c) => totals.find((x) => x.code === c)).find((x) => x && x.status !== 'missing');
          return (
            <div key={label} className="flex flex-col-reverse">
              <dt className="text-xs text-muted">{label}</dt>
              <dd className="font-display text-lg font-bold tabular-nums">{t ? `${fmt(t.value)}${unit}${t.status === 'partial' ? '*' : ''}` : '—'}</dd>
            </div>
          );
        })}
      </dl>
      {totals.some((t) => t.status === 'partial' && PER_SERVING.some(([, c]) => c.includes(t.code))) && <p className="mt-2 text-[11px] text-muted">* Suma parcial: falta el dato de algún ingrediente.</p>}
    </section>
  );
}

/** El usuario decide si la receta es de sus preferidas o no quiere que se le proponga. */
function PreferenceButtons({ d }: { d: Detail }) {
  const mark = useRecipePreference(d.recipe.id);
  const options = [['favorite', 'Preferida', Heart], ['dislike', 'No me gusta', ThumbsDown]] as const;
  return (
    <div role="group" aria-label="Tu opinión" className="flex flex-wrap items-center gap-2">
      {options.map(([level, label, Icon]) => {
        const on = d.preference === level;
        return (
          <Button key={level} size="sm" variant="outline" aria-pressed={on} disabled={mark.isPending} onClick={() => mark.mutate(on ? null : level)} className={cn(on && 'border-brand bg-brand-soft')}>
            <Icon className={cn(on && level === 'favorite' && 'fill-accent text-accent', on && level === 'dislike' && 'fill-current')} /> {label}
          </Button>
        );
      })}
      {d.preference && <span className="text-xs text-muted">{d.preference === 'favorite' ? 'Saldrá más en tu semana.' : 'No te la propondremos.'}</span>}
      {mark.error && <p role="alert" className="w-full text-sm text-danger">{errorMessage(mark.error)}</p>}
    </div>
  );
}

/** Ficha de receta: foto, vídeo, ingredientes y pasos. Nutrición, adaptaciones y fuentes, plegadas. */
export function RecipeDetail({ open, onClose }: { open: OpenRecipe; onClose: () => void }) {
  const id = open.id;
  const qc = useQueryClient();
  const go = useNav((s) => s.go);
  const start = useCook((s) => s.start);
  const [subs, setSubs] = useState<Substitution[]>([]);
  const [servings, setServings] = useState(open.servings ?? 1);
  const [adding, setAdding] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  const q = useQuery({ queryKey: rk.detail(id, subs), queryFn: () => recipeApi.get(id, subs), placeholderData: (p) => p });
  const loadDraft = useBuilder((s) => s.loadDraft);
  const save = useMutation({
    mutationFn: () => recipeApi.saveAsMeal({ recipeId: id, substitutions: subs }),
    onSuccess: () => { void qc.invalidateQueries({ queryKey: mk.all }); },
  });
  const builder = useMutation({
    mutationFn: async () => {
      const draft = await recipeApi.builderDraft(id, subs);
      loadDraft(draft, await loadFoods(qc, draft.ingredients.map((i) => i.foodId)));
    },
    onSuccess: () => go('meals'),
  });

  function toggle(a: RecipeAdaptation) {
    save.reset();
    setSubs((s) => (s.some((x) => x.position === a.position) ? s.filter((x) => x.position !== a.position) : [...s, { position: a.position, foodId: a.toFoodId! }]));
  }

  const d = q.data;
  if (reviewing) return <Sheet label="Confirmar ingredientes" onClose={() => setReviewing(false)} className="flex h-full max-w-3xl flex-col"><ReviewPanel onDone={() => setReviewing(false)} /></Sheet>;
  if (!d) {
    return (
      <Sheet label="Receta" onClose={onClose}>
        <div className="flex h-60 items-center justify-center p-6 text-muted">{q.error ? <Notice tone="danger">{errorMessage(q.error)}</Notice> : <Loader2 className="animate-spin" />}</div>
      </Sheet>
    );
  }
  const r = d.recipe;
  const usable = d.evaluation != null && d.fit.suitable && d.fit.needsReview.length === 0;
  const scale = servings / r.servings;
  const kcal = d.evaluation?.result.perServing.find((t) => t.code === 'energy_kcal')?.value;

  return (
    <Sheet label={r.name} onClose={onClose} className="relative h-full max-w-6xl">
      <Button variant="outline" size="icon" onClick={onClose} aria-label="Cerrar receta" className="absolute top-4 right-4 z-10 border-0 shadow-md"><X /></Button>
      <div className="grid h-full lg:grid-cols-[1fr_1.1fr]">
        <div className="min-h-0 space-y-4 overflow-y-auto bg-paper p-5">
          <RecipeImage photo={d.photo} plate={d.ingredients.map((i) => ({ name: i.name, role: i.role, grams: i.grams }))} format={r.format} className="aspect-[4/3] w-full rounded-2xl" showCredit eager />
          {d.video && <RecipeVideo video={d.video} />}
          {d.evaluation && <PerServing totals={d.evaluation.result.perServing} />}
        </div>
        <div className="min-h-0 space-y-5 overflow-y-auto p-7">
          <header className="pr-10">
            <p className="text-sm text-muted">{RECIPE_KINDS[r.kind]} · <Clock className="inline size-3.5" aria-hidden /> {r.minutes} min · {r.difficulty === 'easy' ? 'Fácil' : 'Media'}{kcal != null && ` · ${fmt(kcal)} kcal por ración`}</p>
            <h2 className="mt-1 text-3xl leading-[1.1] font-extrabold">{r.name}</h2>
            <div className="mt-3"><PreferenceButtons d={d} /></div>
          </header>
          <FitNotes d={d} onReview={() => setReviewing(true)} />
          {d.missingSources.length > 0 && <Notice>Los valores aparecerán cuando termine de prepararse {d.missingSources.join(' y ')}.</Notice>}
          <div className="flex flex-wrap gap-2">
            <Button size="lg" variant="accent" onClick={() => { start({ title: r.name, servings, recipeId: r.id, substitutions: subs, entryId: subs.length ? undefined : open.entryId }); onClose(); }}><ChefHat /> Cocinar</Button>
            {open.entryId == null && <Button size="lg" variant="outline" disabled={!usable} aria-expanded={adding} onClick={() => setAdding((a) => !a)}><CalendarPlus /> Añadir a mi semana</Button>}
          </div>
          {adding && <AddToWeek key={JSON.stringify(subs)} recipeId={r.id} substitutions={subs} servings={servings} />}

          <section aria-label="Ingredientes">
            <div className="mb-2 flex items-center justify-between">
              <h3 className="font-display text-xl font-bold">Ingredientes</h3>
              <span className="flex items-center gap-1.5">
                <Button size="icon" variant="outline" aria-label="Menos raciones" disabled={servings <= 0.5} onClick={() => setServings(servings - 0.5)}><Minus /></Button>
                <span className="w-20 text-center text-sm font-semibold" aria-live="polite">{servingsText(servings)}</span>
                <Button size="icon" variant="outline" aria-label="Más raciones" disabled={servings >= 12} onClick={() => setServings(servings + 0.5)}><Plus /></Button>
              </span>
            </div>
            <ul className="divide-y divide-line">
              {d.ingredients.map((i) => (
                <li key={i.position} className="flex justify-between gap-3 py-2">
                  <span className={i.substituted ? 'font-medium text-brand' : ''}>{i.name}{i.substituted && ' (sustituido)'}</span>
                  <span className="shrink-0 font-semibold tabular-nums">{fmt(i.grams * scale)} g</span>
                </li>
              ))}
            </ul>
          </section>

          <section aria-label="Preparación">
            <h3 className="mb-3 font-display text-xl font-bold">Cómo se hace</h3>
            <ol className="space-y-3">
              {r.steps.map((s, i) => (
                <li key={i} className="flex gap-3"><span aria-hidden className="flex size-7 shrink-0 items-center justify-center rounded-full bg-brand-soft font-display text-sm font-bold text-brand">{i + 1}</span><span className="pt-0.5 leading-relaxed">{s}</span></li>
              ))}
            </ol>
          </section>

          <div className="space-y-2">
            {d.evaluation && <More title="Valores nutricionales"><NutritionPanel ev={d.evaluation} /></More>}
            {d.adaptations.length > 0 && <More title={`Adáptala con tus ingredientes (${d.adaptations.length})`}><Adaptations items={d.adaptations} subs={subs} onToggle={toggle} /></More>}
            <More title="Guardar una versión propia">
              <p className="mb-3 text-xs text-muted">Guárdala en tus comidas o ábrela en el constructor para cambiar ingredientes y cantidades.</p>
              <div className="flex flex-wrap items-center gap-2">
                <Button size="sm" onClick={() => save.mutate()} disabled={!usable || save.isPending || save.isSuccess}>{save.isSuccess ? <><Check /> Guardada en Mis comidas</> : <><Save /> Guardar como comida</>}</Button>
                <Button size="sm" variant="outline" onClick={() => builder.mutate()} disabled={d.evaluation == null || builder.isPending}><SlidersHorizontal /> Abrir en el constructor</Button>
                {subs.length > 0 && <Button size="sm" variant="ghost" onClick={() => { setSubs([]); save.reset(); }}><Undo2 /> Receta original</Button>}
              </div>
              {(save.error || builder.error) && <p role="alert" className="mt-2 text-sm text-danger">{errorMessage(save.error ?? builder.error)}</p>}
            </More>
            <More title="Afinidad, fuentes y licencias">
              <div className="space-y-3 text-xs text-muted">
                <p><AffinityBadge fit={d.fit} /> Estimación de FOOD OS según tus preferencias por ingrediente, ponderadas por cantidad.{d.fit.raises.length > 0 && <> Suben: {d.fit.raises.join(', ')}.</>}{d.fit.lowers.length > 0 && <> Bajan: {d.fit.lowers.join(', ')}.</>}</p>
                {d.focusUses.length > 0 && <p>Usa tus ingredientes: {d.focusUses.join(', ')}.</p>}
                <ul className="space-y-1">
                  {d.ingredients.map((i) => (
                    <li key={i.position}><b>{i.name}</b>: {ROLES[i.role]} · {i.sourceDescription ?? 'no importado'} · {SOURCE_SHORT[i.sourceId] ?? i.sourceId} FDC {i.fdcId}{i.level !== 'neutral' && ` · ${PREFERENCES[i.level].label}`}</li>
                  ))}
                </ul>
                <p>Cantidades en gramos de porción comestible, en el estado indicado (cocido, crudo…).</p>
                {d.photo && (
                  <p>Foto de un plato similar: «{d.photo.title}», de {d.photo.author}, {d.photo.license}, vía {mediaSite(d.photo.sourceUrl)}; recortada. <span className="break-all select-all">{d.photo.sourceUrl}</span>{d.photo.licenseUrl && <> · <span className="break-all select-all">{d.photo.licenseUrl}</span></>}</p>
                )}
                {d.video && (
                  <p>Vídeo: «{d.video.title}», de {d.video.author}, {d.video.license}, vía Wikimedia Commons; recortado y sin audio. <span className="break-all select-all">{d.video.sourceUrl}</span>{d.video.licenseUrl && <> · <span className="break-all select-all">{d.video.licenseUrl}</span></>}</p>
                )}
              </div>
            </More>
          </div>
        </div>
      </div>
    </Sheet>
  );
}
