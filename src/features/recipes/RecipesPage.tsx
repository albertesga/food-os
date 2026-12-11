import { useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, Plus, Search, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { MAX_FOCUS, MIN_FOCUS_HINT, RECIPE_KINDS, recipeApi, rk, type RecipeKind, type RecipeSummary } from '@/lib/recipes';
import { cn, normalize } from '@/lib/utils';
import { RecipeCard } from './RecipeCard';
import { RecipeDetail } from './RecipeDetail';

type Tab = 'library' | 'advisor';
type Sort = 'affinity' | 'time' | 'kcal' | 'name';

function matches(r: RecipeSummary, text: string): boolean {
  if (!text) return true;
  const t = normalize(text);
  return normalize(r.name).includes(t) || r.ingredientNames.some((n) => normalize(n).includes(t)) || r.tags.some((g) => normalize(g).includes(t));
}

function Library({ selected, onOpen }: { selected: string | null; onOpen: (id: string) => void }) {
  const list = useQuery({ queryKey: rk.list, queryFn: recipeApi.list });
  const [text, setText] = useState('');
  const [kind, setKind] = useState<RecipeKind | 'all'>('all');
  const [onlySuitable, setOnlySuitable] = useState(false);
  const [maxMin, setMaxMin] = useState<number | null>(null);
  const [sort, setSort] = useState<Sort>('affinity');
  const items = useMemo(() => {
    const out = (list.data ?? []).filter((r) => (kind === 'all' || r.kind === kind) && (!onlySuitable || r.fit.suitable) && (maxMin == null || r.minutes <= maxMin) && matches(r, text));
    const aff = (r: RecipeSummary) => (r.fit.blocks.length ? -1 : r.fit.affinityPct ?? 0);
    return out.sort((a, b) =>
      sort === 'affinity' ? aff(b) - aff(a) || a.name.localeCompare(b.name)
        : sort === 'time' ? a.minutes - b.minutes
          : sort === 'kcal' ? (a.perServing?.energyKcal ?? 1e9) - (b.perServing?.energyKcal ?? 1e9)
            : a.name.localeCompare(b.name));
  }, [list.data, kind, onlySuitable, maxMin, text, sort]);

  if (list.error) return <Notice tone="danger">{errorMessage(list.error)}</Notice>;
  if (!list.data) return <div className="flex h-40 items-center justify-center text-muted"><Loader2 className="animate-spin" /> <span className="ml-2 text-sm">Calculando recetas…</span></div>;
  const missing = list.data.some((r) => r.missingSources.length > 0);
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative min-w-56 flex-1">
          <Search className="absolute left-3 top-3 size-4 text-muted" aria-hidden />
          <Input aria-label="Buscar recetas" placeholder="Buscar por nombre, ingrediente o etiqueta" value={text} onChange={(e) => setText(e.target.value)} className="pl-9" />
        </div>
        <select aria-label="Tiempo máximo" className="h-11 rounded-xl border border-line bg-card px-3 text-sm" value={maxMin ?? ''} onChange={(e) => setMaxMin(e.target.value ? Number(e.target.value) : null)}>
          <option value="">Cualquier tiempo</option>
          <option value="15">≤ 15 min</option>
          <option value="30">≤ 30 min</option>
          <option value="45">≤ 45 min</option>
        </select>
        <select aria-label="Ordenar" className="h-11 rounded-xl border border-line bg-card px-3 text-sm" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          <option value="affinity">Más afines primero</option>
          <option value="time">Más rápidas</option>
          <option value="kcal">Menos energía</option>
          <option value="name">Nombre</option>
        </select>
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={onlySuitable} onChange={(e) => setOnlySuitable(e.target.checked)} /> Solo aptas</label>
      </div>
      <div role="group" aria-label="Tipo de receta" className="flex flex-wrap gap-1.5">
        {(['all', ...Object.keys(RECIPE_KINDS)] as (RecipeKind | 'all')[]).map((k) => (
          <button key={k} type="button" aria-pressed={kind === k} onClick={() => setKind(k)} className={cn('rounded-full border px-3 py-1 text-xs', kind === k ? 'border-brand bg-brand-soft font-semibold text-brand' : 'border-line hover:bg-line/40')}>
            {k === 'all' ? `Todas (${list.data.length})` : RECIPE_KINDS[k]}
          </button>
        ))}
      </div>
      {missing && <Notice>Algunas recetas no muestran energía porque falta importar USDA Foundation o SR Legacy (Alimentos › Fuentes).</Notice>}
      <p className="text-xs text-muted">{items.length} recetas. Afinidad = estimación de FOOD OS según tus preferencias; no es una valoración nutricional.</p>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-3">
        {items.map((r) => <RecipeCard key={r.id} r={r} selected={selected === r.id} onOpen={() => onOpen(r.id)} />)}
      </div>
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

function Advisor({ selected, onOpen }: { selected: string | null; onOpen: (id: string) => void }) {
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
          <p className="text-xs text-muted">Orden de FOOD OS: 60 % cuánto de la receta (en peso, sin condimentos) son tus ingredientes y 40 % afinidad con tus preferencias. Abre una receta para ver los pasos y las adaptaciones propuestas.</p>
          {recs.data.length === 0 && <Notice>No hay recetas aptas con estos ingredientes.</Notice>}
          <ol className="space-y-2">
            {recs.data.map((x, i) => (
              <li key={x.recipe.id}>
                <button type="button" onClick={() => onOpen(x.recipe.id)} aria-pressed={selected === x.recipe.id} className={cn('flex w-full items-start gap-3 rounded-2xl border bg-card p-3 text-left hover:shadow-sm', selected === x.recipe.id ? 'border-brand' : 'border-line')}>
                  <span className="mt-0.5 w-5 text-right text-sm font-semibold text-muted">{i + 1}</span>
                  <div className="min-w-0 flex-1">
                    <p className="font-semibold">{x.recipe.name}</p>
                    <p className="text-xs text-muted">
                      {Math.round(x.coverage * 100)} % de la receta con tus ingredientes · Afinidad {x.recipe.fit.affinityPct == null ? '—' : `${Math.round(x.recipe.fit.affinityPct)} %`} · {x.recipe.minutes} min
                    </p>
                    {x.recipe.focusUses.length > 0 && <p className="text-xs text-brand">Usa: {x.recipe.focusUses.join(', ')}</p>}
                    {x.adaptations.length > 0 && <p className="text-xs text-muted">Puedes adaptarla: {x.adaptations.map((a) => `${a.fromName} → ${a.toName}`).join('; ')}</p>}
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

export function RecipesPage({ onOpenBuilder, onOpenPlanner }: { onOpenBuilder: () => void; onOpenPlanner: () => void }) {
  const [tab, setTab] = useState<Tab>('library');
  const [selected, setSelected] = useState<string | null>(null);
  return (
    <div className={cn('grid h-full min-h-0', selected ? 'grid-cols-[minmax(0,1fr)_minmax(380px,520px)]' : 'grid-cols-1')}>
      <div className="min-h-0 space-y-4 overflow-y-auto p-5">
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <h1 className="text-xl font-semibold">Recetas</h1>
            <p className="text-sm text-muted">Bowls, ensaladas, platos de cuchara y más, con valores del motor nutricional y tu afinidad.</p>
          </div>
          <div role="tablist" aria-label="Vista de recetas" className="flex gap-1 rounded-full bg-line/50 p-1">
            {([['library', 'Biblioteca'], ['advisor', 'Qué preparo']] as const).map(([t, l]) => (
              <Button key={t} role="tab" aria-selected={tab === t} size="sm" variant={tab === t ? 'default' : 'ghost'} onClick={() => setTab(t)}>{l}</Button>
            ))}
          </div>
        </div>
        {tab === 'library' ? <Library selected={selected} onOpen={setSelected} /> : <Advisor selected={selected} onOpen={setSelected} />}
      </div>
      {selected && (
        <aside className="min-h-0 overflow-y-auto border-l border-line bg-card" aria-label="Receta seleccionada">
          <RecipeDetail key={selected} id={selected} onClose={() => setSelected(null)} onOpenBuilder={onOpenBuilder} onOpenPlanner={onOpenPlanner} />
        </aside>
      )}
    </div>
  );
}
