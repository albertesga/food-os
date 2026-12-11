import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { CalendarPlus, Check, ChefHat, Clock, Loader2, Save, Undo2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { mk, ROLES } from '@/lib/meals';
import { PREFERENCES } from '@/lib/labels';
import { RECIPE_KINDS, recipeApi, rk, type RecipeAdaptation, type RecipeDetail as Detail, type Substitution } from '@/lib/recipes';
import { NutritionPanel } from '@/features/meal-builder/NutritionPanel';
import { useBuilder } from '@/features/meal-builder/store';
import { loadFoods } from '@/features/generator/format';
import { AffinityBadge } from './RecipeCard';
import { RecipeImage } from './RecipeImage';

const SOURCE_SHORT: Record<string, string> = { 'usda-fdc-foundation': 'USDA Foundation', 'usda-fdc-sr-legacy': 'USDA SR Legacy' };

function Adaptations({ items, subs, onToggle }: { items: RecipeAdaptation[]; subs: Substitution[]; onToggle: (a: RecipeAdaptation) => void }) {
  if (items.length === 0) return null;
  return (
    <section aria-label="Adaptaciones con tus ingredientes" className="space-y-2">
      <h3 className="text-sm font-semibold">Adáptala con tus ingredientes</h3>
      <p className="text-xs text-muted">Propuestas de sustitución por un ingrediente tuyo del mismo grupo y con la misma cantidad. No se aplican hasta que las aceptes; el motor recalcula los valores.</p>
      <ul className="space-y-1.5">
        {items.map((a) => {
          const on = subs.some((s) => s.position === a.position);
          return (
            <li key={`${a.position}-${a.toConceptId}`} className="flex items-center justify-between gap-2 rounded-xl border border-line px-3 py-2 text-sm">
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
    </section>
  );
}

function FitNotes({ d }: { d: Detail }) {
  const f = d.fit;
  return (
    <div className="space-y-2">
      {f.blocks.length > 0 && (
        <Notice tone="danger">No apta: {f.blocks.map((b) => `${b.ingredient} (${b.message})`).join('; ')}.</Notice>
      )}
      {f.blocks.length === 0 && f.needsReview.length > 0 && (
        <Notice tone="warn">Revisa los alérgenos de {[...new Set(f.needsReview.map((b) => b.ingredient))].join(', ')} en Alimentos antes de guardarla (tus restricciones lo exigen).</Notice>
      )}
      {f.warnings.length > 0 && <Notice tone="warn">{f.warnings.map((w) => `${w.ingredient}: ${w.message}`).join('; ')}</Notice>}
      {f.affinityPct != null && (
        <p className="text-xs text-muted">
          Afinidad: estimación de FOOD OS a partir de tus preferencias por ingrediente (ponderadas por cantidad).
          {f.raises.length > 0 && <> Suben: {f.raises.join(', ')}.</>}
          {f.lowers.length > 0 && <> Bajan: {f.lowers.join(', ')}.</>}
        </p>
      )}
    </div>
  );
}

export function RecipeDetail({ id, onClose, onOpenBuilder, onOpenPlanner }: {
  id: string; onClose: () => void; onOpenBuilder: () => void; onOpenPlanner: () => void;
}) {
  const qc = useQueryClient();
  const [subs, setSubs] = useState<Substitution[]>([]);
  const q = useQuery({ queryKey: rk.detail(id, subs), queryFn: () => recipeApi.get(id, subs), placeholderData: (p) => p });
  const loadDraft = useBuilder((s) => s.loadDraft);
  const save = useMutation({
    mutationFn: () => recipeApi.saveAsMeal({ recipeId: id, substitutions: subs }),
    onSuccess: () => { void qc.invalidateQueries({ queryKey: mk.all }); },
  });
  const open = useMutation({
    mutationFn: async () => {
      const draft = await recipeApi.builderDraft(id, subs);
      loadDraft(draft, await loadFoods(qc, draft.ingredients.map((i) => i.foodId)));
    },
    onSuccess: onOpenBuilder,
  });

  function toggle(a: RecipeAdaptation) {
    save.reset();
    setSubs((s) => (s.some((x) => x.position === a.position) ? s.filter((x) => x.position !== a.position) : [...s, { position: a.position, foodId: a.toFoodId! }]));
  }

  if (q.error) return <div className="p-5"><Notice tone="danger">{errorMessage(q.error)}</Notice></div>;
  const d = q.data;
  if (!d) return <div className="flex h-40 items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  const r = d.recipe;
  const roles = d.ingredients.reduce<{ role: typeof d.ingredients[number]['role']; grams: number }[]>((acc, i) => {
    const g = acc.find((x) => x.role === i.role);
    if (g) g.grams += i.grams; else acc.push({ role: i.role, grams: i.grams });
    return acc;
  }, []);
  const canSave = d.evaluation != null && d.fit.suitable;

  return (
    <article aria-label={r.name} className="space-y-5 p-5">
      <div className="flex items-start justify-between gap-3">
        <div>
          <p className="text-xs text-muted">{RECIPE_KINDS[r.kind]} · <Clock className="inline size-3" aria-hidden /> {r.minutes} min · {r.difficulty === 'easy' ? 'Fácil' : 'Media'} · {r.servings} ración</p>
          <h2 className="text-lg font-semibold leading-tight">{r.name}</h2>
          <div className="mt-1.5 flex flex-wrap gap-1.5"><AffinityBadge fit={d.fit} />{r.tags.map((t) => <span key={t} className="rounded-full bg-line/60 px-2 py-0.5 text-[11px]">{t}</span>)}</div>
        </div>
        <Button variant="ghost" size="icon" onClick={onClose} aria-label="Cerrar receta"><X /></Button>
      </div>

      <RecipeImage photo={d.photo} roles={roles} names={d.ingredients.map((i) => i.name)} className="aspect-[16/10] w-full rounded-2xl" showCredit />
      {d.photo && (
        <p className="text-[11px] text-muted">
          Foto ilustrativa de un plato similar: «{d.photo.title}», de {d.photo.author}, licencia {d.photo.license}, vía Wikimedia Commons.
          {' '}Fuente: <span className="select-all break-all">{d.photo.sourceUrl}</span>
          {d.photo.licenseUrl && <> · Licencia: <span className="select-all break-all">{d.photo.licenseUrl}</span></>}
        </p>
      )}

      <FitNotes d={d} />
      {d.missingSources.length > 0 && <Notice>Importa {d.missingSources.join(' y ')} en Alimentos › Fuentes para calcular esta receta.</Notice>}
      {d.focusUses.length > 0 && <p className="text-sm text-brand">Usa tus ingredientes: {d.focusUses.join(', ')}.</p>}

      <Adaptations items={d.adaptations} subs={subs} onToggle={toggle} />

      <section aria-label="Ingredientes" className="space-y-2">
        <h3 className="text-sm font-semibold">Ingredientes</h3>
        <ul className="divide-y divide-line rounded-xl border border-line text-sm">
          {d.ingredients.map((i) => (
            <li key={i.position} className="flex items-start justify-between gap-3 px-3 py-2">
              <div className="min-w-0">
                <p className={i.substituted ? 'font-medium text-brand' : ''}>{i.name}{i.substituted && ' (sustituido)'}</p>
                <p className="truncate text-[11px] text-muted" title={i.sourceDescription ?? undefined}>
                  {ROLES[i.role]} · {SOURCE_SHORT[i.sourceId] ?? i.sourceId} FDC {i.fdcId}{!i.foodId && ' · no importado'}
                  {i.level !== 'neutral' && <> · {PREFERENCES[i.level].emoji} {PREFERENCES[i.level].label}</>}
                </p>
              </div>
              <span className="shrink-0 tabular-nums">{Math.round(i.grams)} g</span>
            </li>
          ))}
        </ul>
        <p className="text-[11px] text-muted">Cantidades en gramos de porción comestible, en el estado indicado (cocido, crudo…).</p>
      </section>

      <section aria-label="Preparación" className="space-y-2">
        <h3 className="text-sm font-semibold">Cómo prepararla</h3>
        <ol className="list-decimal space-y-1.5 pl-5 text-sm">{r.steps.map((s, i) => <li key={i}>{s}</li>)}</ol>
      </section>

      {d.evaluation && (
        <section aria-label="Valores nutricionales">
          <h3 className="mb-2 text-sm font-semibold">Valores calculados por el motor</h3>
          <NutritionPanel ev={d.evaluation} />
        </section>
      )}

      <div className="sticky bottom-0 -mx-5 flex flex-wrap items-center gap-2 border-t border-line bg-card/95 px-5 py-3">
        <Button onClick={() => save.mutate()} disabled={!canSave || save.isPending || save.isSuccess}>
          {save.isPending ? <Loader2 className="animate-spin" /> : <Save />} Guardar como comida
        </Button>
        <Button variant="outline" onClick={() => open.mutate()} disabled={d.evaluation == null || open.isPending}><ChefHat /> Abrir en el constructor</Button>
        {subs.length > 0 && <Button variant="ghost" onClick={() => { setSubs([]); save.reset(); }}><Undo2 /> Receta original</Button>}
        {save.isSuccess && (
          <span className="flex items-center gap-2 text-sm text-brand">
            Guardada en Mis comidas. <Button size="sm" variant="outline" onClick={onOpenPlanner}><CalendarPlus /> Planificar</Button>
          </span>
        )}
        {(save.error || open.error) && <p role="alert" className="w-full text-sm text-danger">{errorMessage(save.error ?? open.error)}</p>}
      </div>
    </article>
  );
}
