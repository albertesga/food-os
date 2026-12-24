import { useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, Plus, Search, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { MAX_FOCUS, MIN_FOCUS_HINT, RECIPE_KINDS, recipeApi, rk, type RecipeKind, type RecipeSummary } from '@/lib/recipes';
import { cn, normalize } from '@/lib/utils';
import { useNav } from '@/lib/nav';
import { useRecipes } from './queries';
import { RecipeCard } from './RecipeCard';
import { RecipeImage } from './RecipeImage';

type Tab = 'library' | 'advisor';

function matches(r: RecipeSummary, text: string): boolean {
  if (!text) return true;
  const t = normalize(text);
  return normalize(r.name).includes(t) || r.ingredientNames.some((n) => normalize(n).includes(t)) || r.tags.some((g) => normalize(g).includes(t));
}
/** Más afines primero; a igualdad, las que tienen foto. */
function byAffinity(a: RecipeSummary, b: RecipeSummary): number {
  return (b.fit.affinityPct ?? -1) - (a.fit.affinityPct ?? -1) || Number(!!b.photo) - Number(!!a.photo) || a.name.localeCompare(b.name);
}

/** Fila horizontal con unas pocas recetas y acceso al resto. */
function Shelf({ title, items, onAll }: { title: string; items: RecipeSummary[]; onAll?: () => void }) {
  const open = useNav((s) => s.openRecipe);
  if (items.length === 0) return null;
  return (
    <section aria-label={title}>
      <div className="mb-3 flex items-baseline justify-between">
        <h2 className="text-xl font-bold">{title}</h2>
        {onAll && <button type="button" onClick={onAll} className="cursor-pointer text-sm text-brand underline-offset-4 hover:underline">Ver todas</button>}
      </div>
      <div className="grid grid-cols-2 gap-x-4 gap-y-6 md:grid-cols-4">
        {items.slice(0, 4).map((r) => <RecipeCard key={r.id} r={r} onOpen={() => open({ id: r.id })} />)}
      </div>
    </section>
  );
}

type Quick = 'favorite' | 'fast' | 'simple' | 'asian' | 'video' | 'dislike';
const QUICK: [Quick, string, (r: RecipeSummary) => boolean][] = [
  ['favorite', 'Preferidas', (r) => r.preference === 'favorite'],
  ['fast', '15 min', (r) => r.minutes <= 15],
  ['simple', 'Pocos ingredientes', (r) => r.ingredientNames.length <= 5],
  ['asian', 'Súper chino', (r) => r.tags.includes('súper-chino')],
  ['video', 'Con vídeo', (r) => r.video != null],
];
/** Solo se ofrece si hay alguna: es la forma de recuperarlas. */
const DISLIKED: (typeof QUICK)[number] = ['dislike', 'Descartadas', (r) => r.preference === 'dislike'];

function Library() {
  const list = useRecipes();
  const open = useNav((s) => s.openRecipe);
  const [text, setText] = useState('');
  const [kind, setKind] = useState<RecipeKind | null>(null);
  const [quick, setQuick] = useState<Quick | null>(null);
  const [all, setAll] = useState(false);
  const [blocked, setBlocked] = useState(false);
  const { ok, hidden } = useMemo(() => {
    const data = [...(list.data ?? [])].sort(byAffinity);
    return { ok: data.filter((r) => r.fit.blocks.length === 0), hidden: data.filter((r) => r.fit.blocks.length > 0) };
  }, [list.data]);
  const pool = blocked ? [...ok, ...hidden] : ok;
  const liked = ok.filter((r) => r.preference !== 'dislike');
  const quicks = pool.some(DISLIKED[2]) || quick === 'dislike' ? [...QUICK, DISLIKED] : QUICK;
  const quickMatch = quicks.find(([q]) => q === quick)?.[2];
  const items = pool.filter((r) => (kind == null || r.kind === kind) && (quick === 'dislike' || r.preference !== 'dislike') && (!quickMatch || quickMatch(r)) && matches(r, text));
  const browsing = !text && kind == null && quick == null && !all;

  if (list.error) return <Notice tone="danger">{errorMessage(list.error)}</Notice>;
  if (!list.data) return <div className="flex h-60 items-center justify-center text-muted"><Loader2 className="animate-spin" /> <span className="ml-2 text-sm">Calculando recetas…</span></div>;
  const chip = (on: boolean) => cn('h-9 cursor-pointer rounded-full border px-3 text-sm transition-colors', on ? 'border-brand bg-brand text-white' : 'border-line bg-card hover:border-brand/50');
  return (
    <div className="space-y-7">
      <div className="space-y-3">
        <div className="relative">
          <Search className="absolute top-4 left-4 size-5 text-muted" aria-hidden />
          <Input aria-label="Buscar recetas" placeholder="Busca un plato o un ingrediente: salmón, lentejas, aguacate…" value={text} onChange={(e) => setText(e.target.value)} className="h-13 rounded-2xl pl-12 text-base" />
        </div>
        <div role="group" aria-label="Filtros" className="flex flex-wrap gap-2">
          {quicks.map(([q, label]) => (
            <button key={q} type="button" aria-pressed={quick === q} onClick={() => setQuick(quick === q ? null : q)} className={chip(quick === q)}>{label}</button>
          ))}
          {(Object.keys(RECIPE_KINDS) as RecipeKind[]).map((k) => (
            <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(kind === k ? null : k)} className={chip(kind === k)}>{RECIPE_KINDS[k]}</button>
          ))}
        </div>
      </div>
      {browsing ? (
        <>
          <Shelf title="Tus preferidas" items={liked.filter((r) => r.preference === 'favorite')} onAll={() => setQuick('favorite')} />
          <Shelf title="Para ti" items={liked.filter((r) => r.kind !== 'breakfast' && r.kind !== 'snack')} onAll={() => setAll(true)} />
          <Shelf title="Aprende la técnica en vídeo" items={liked.filter((r) => r.video)} onAll={() => setQuick('video')} />
          <Shelf title="Listas en 15 minutos" items={liked.filter((r) => r.minutes <= 15 && r.kind !== 'breakfast' && r.kind !== 'snack').sort((a, b) => Number(!!b.photo) - Number(!!a.photo))} onAll={() => setQuick('fast')} />
          <Shelf title="Para empezar el día" items={liked.filter((r) => r.kind === 'breakfast')} onAll={() => setKind('breakfast')} />
          <Shelf title="Para merendar" items={liked.filter((r) => r.kind === 'snack')} onAll={() => setKind('snack')} />
          <Shelf title="Del súper chino" items={liked.filter((r) => r.tags.includes('súper-chino'))} onAll={() => setQuick('asian')} />
          <Shelf title="De cuchara" items={liked.filter((r) => r.kind === 'spoon')} onAll={() => setKind('spoon')} />
          <Button variant="outline" size="lg" onClick={() => setAll(true)}>Ver las {liked.length} recetas</Button>
        </>
      ) : (
        <section aria-label="Resultados">
          <p className="mb-3 text-sm text-muted" aria-live="polite">{items.length} {items.length === 1 ? 'receta' : 'recetas'}{all && <button type="button" onClick={() => setAll(false)} className="ml-3 cursor-pointer text-brand underline-offset-4 hover:underline">Volver a la portada</button>}</p>
          <div className="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-x-4 gap-y-6">
            {items.map((r) => <RecipeCard key={r.id} r={r} onOpen={() => open({ id: r.id })} />)}
          </div>
          {items.length === 0 && <Notice>{quick === 'favorite' && !text && kind == null ? 'Aún no tienes preferidas: toca el corazón de una receta.' : 'Nada con esos filtros. Prueba con otro ingrediente.'}</Notice>}
        </section>
      )}
      {hidden.length > 0 && (
        <p className="text-sm text-muted">
          {blocked ? 'Se muestran también' : 'Ocultas:'} {hidden.length} {hidden.length === 1 ? 'receta que no encaja' : 'recetas que no encajan'} con tus restricciones.{' '}
          <button type="button" onClick={() => { setBlocked(!blocked); if (!blocked) setAll(true); }} className="cursor-pointer text-brand underline-offset-4 hover:underline">{blocked ? 'Ocultarlas' : 'Mostrarlas'}</button>
        </p>
      )}
    </div>
  );
}

function FocusEditor() {
  const qc = useQueryClient();
  const focus = useQuery({ queryKey: rk.focus, queryFn: recipeApi.listFocus });
  const foods = useQuery({ queryKey: qk.foods, queryFn: api.listFoods });
  const [text, setText] = useState('');
  const set = useMutation({
    mutationFn: (ids: string[]) => recipeApi.setFocus(ids),
    onSuccess: (data) => { qc.setQueryData(rk.focus, data); void qc.invalidateQueries({ queryKey: rk.all }); },
  });
  const ids = (focus.data ?? []).map((f) => f.conceptId);
  const options = useMemo(() => {
    const t = normalize(text);
    return (foods.data ?? []).filter((f) => f.status.allowed && !ids.includes(f.id) && (!t || normalize(f.name).includes(t))).slice(0, 24);
  }, [foods.data, text, ids]);
  const full = ids.length >= MAX_FOCUS;
  return (
    <section aria-label="Mis ingredientes" className="space-y-3 rounded-2xl border border-line bg-card p-4">
      <div>
        <h2 className="text-base font-semibold">Mis ingredientes ({ids.length}/{MAX_FOCUS})</h2>
        <p className="text-sm text-muted">Elige entre {MIN_FOCUS_HINT} y {MAX_FOCUS} ingredientes que te apetezcan o tengas a mano. FOOD OS te dirá qué preparar con ellos y cómo.</p>
      </div>
      {ids.length > 0 && ids.length < MIN_FOCUS_HINT && <Notice tone="warn">Con menos de {MIN_FOCUS_HINT} ingredientes las recomendaciones son menos precisas.</Notice>}
      <ul className="flex flex-wrap gap-1.5" aria-label="Ingredientes elegidos">
        {(focus.data ?? []).map((f) => (
          <li key={f.conceptId} className={cn('flex items-center gap-1 rounded-full bg-brand-soft px-2.5 py-1 text-sm text-brand', !f.allowed && 'bg-danger-soft text-danger')}>
            {f.emoji} {f.name}
            <button type="button" aria-label={`Quitar ${f.name}`} onClick={() => set.mutate(ids.filter((x) => x !== f.conceptId))} className="ml-0.5 rounded-full hover:bg-white/60"><X className="size-3.5" /></button>
          </li>
        ))}
      </ul>
      <Input aria-label="Buscar ingrediente" placeholder={full ? 'Has llegado al máximo de 20' : 'Añadir ingrediente…'} value={text} disabled={full} onChange={(e) => setText(e.target.value)} />
      {!full && (
        <div className="flex flex-wrap gap-1.5">
          {options.map((f) => (
            <button key={f.id} type="button" onClick={() => { set.mutate([...ids, f.id]); setText(''); }} className="flex items-center gap-1 rounded-full border border-line px-2.5 py-1 text-xs hover:bg-brand-soft">
              <Plus className="size-3" aria-hidden /> {f.emoji} {f.name}
            </button>
          ))}
        </div>
      )}
      {set.error && <p role="alert" className="text-sm text-danger">{errorMessage(set.error)}</p>}
    </section>
  );
}

function Advisor() {
  const open = useNav((s) => s.openRecipe);
  const focus = useQuery({ queryKey: rk.focus, queryFn: recipeApi.listFocus });
  const recs = useQuery({ queryKey: [...rk.recommend, focus.data?.map((f) => f.conceptId).join(',')], queryFn: recipeApi.recommend, enabled: !!focus.data?.length });
  return (
    <div className="space-y-4">
      <FocusEditor />
      {focus.data && focus.data.length === 0 && <Notice>Añade tus ingredientes para ver qué puedes preparar.</Notice>}
      {recs.error && <Notice tone="danger">{errorMessage(recs.error)}</Notice>}
      {recs.isFetching && <p className="flex items-center gap-2 text-sm text-muted"><Loader2 className="size-4 animate-spin" /> Buscando recetas…</p>}
      {recs.data && (
        <section aria-label="Qué preparo" className="space-y-2">
          <h2 className="text-base font-semibold">Qué preparo</h2>
          <p className="text-xs text-muted">Primero las que más usan lo que has elegido (60 %) y más encajan con tus gustos (40 %).</p>
          {recs.data.length === 0 && <Notice>No hay recetas aptas con estos ingredientes.</Notice>}
          <ol className="grid gap-3 lg:grid-cols-2">
            {recs.data.map((x) => (
              <li key={x.recipe.id}>
                <button type="button" onClick={() => open({ id: x.recipe.id })} className="flex w-full cursor-pointer items-center gap-4 rounded-2xl bg-card p-3 text-left hover:shadow-md">
                  <RecipeImage photo={x.recipe.photo} plate={x.recipe.plate} format={x.recipe.format} className="h-24 w-28 shrink-0 rounded-xl" thumb />
                  <div className="min-w-0 flex-1">
                    <p className="leading-snug font-semibold">{x.recipe.name}</p>
                    <p className="mt-0.5 text-xs text-muted">{Math.round(x.coverage * 100)} % con tus ingredientes · {x.recipe.minutes} min</p>
                    {x.recipe.focusUses.length > 0 && <p className="mt-0.5 text-xs text-brand">Usa: {x.recipe.focusUses.join(', ')}</p>}
                    {x.adaptations.length > 0 && <p className="mt-0.5 text-xs text-muted">Puedes adaptarla: {x.adaptations.map((a) => `${a.toName} en vez de ${a.fromName.toLowerCase()}`).join('; ')}</p>}
                  </div>
                </button>
              </li>
            ))}
          </ol>
        </section>
      )}
    </div>
  );
}

export function RecipesPage() {
  const [tab, setTab] = useState<Tab>('library');
  return (
    <div className="mx-auto max-w-6xl space-y-6 px-8 py-7">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <h1 className="text-4xl font-extrabold">¿Qué te apetece?</h1>
        <div role="tablist" aria-label="Vista de recetas" className="flex rounded-full bg-line/60 p-1">
          {([['library', 'Recetas'], ['advisor', 'Con lo que tengo']] as const).map(([t, l]) => (
            <button key={t} type="button" role="tab" aria-selected={tab === t} onClick={() => setTab(t)} className={cn('h-9 cursor-pointer rounded-full px-5 text-sm', tab === t ? 'bg-card font-semibold shadow-sm' : 'text-muted')}>{l}</button>
          ))}
        </div>
      </div>
      {tab === 'library' ? <Library /> : <Advisor />}
    </div>
  );
}
