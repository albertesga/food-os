import { useEffect, useRef, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useDraggable } from '@dnd-kit/core';
import { Clock, GripVertical, Loader2, Plus, Search, SlidersHorizontal, Star } from 'lucide-react';
import { pk, prefApi, type PreferenceFoodView, type PreferenceSearch } from '@/lib/preferences';
import { VerdictBadges } from '@/features/preferences/shared';
import { Input } from '@/components/ui/input';
import { fmt, foodApi, groupOptions, PREP_STATES, type FoodSummary, type PreparationState } from '@/lib/foodDb';
import { errorMessage } from '@/lib/ipc';
import { mealApi, mk } from '@/lib/meals';
import { cn } from '@/lib/utils';
import { fk, sourcesQuery } from '@/features/food-db/queries';

type Tab = 'search' | 'favorites' | 'recent';

type LibraryFood = FoodSummary & { verdict?: PreferenceFoodView['verdict'] };

function FoodRow({ food, onAdd }: { food: LibraryFood; onAdd: (f: LibraryFood) => void }) {
  const blocked = food.verdict != null && !food.verdict.allowed;
  const { attributes, listeners, setNodeRef, isDragging } = useDraggable({ id: `food:${food.id}`, data: { food }, disabled: blocked });
  return (
    <li
      ref={setNodeRef}
      className={cn('group flex items-center gap-2 rounded-xl border border-transparent px-2 py-2 hover:border-line hover:bg-card', isDragging && 'opacity-40', blocked && 'opacity-60')}
    >
      <button
        type="button"
        className="cursor-grab touch-none text-muted/60 hover:text-muted active:cursor-grabbing"
        aria-label={`Arrastrar ${food.name} al plato`}
        {...listeners}
        {...attributes}
      >
        <GripVertical className="size-4" />
      </button>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium" title={food.name}>{food.conceptName ?? food.name}</p>
        {food.conceptName && <p className="truncate text-xs text-muted/80" title={food.name}>{food.name}</p>}
        <p className="truncate text-xs text-muted">
          {PREP_STATES[food.preparationState]} · {fmt(food.energyKcal, 0)} kcal · P {fmt(food.protein)} g
          <span className="text-muted/70"> /100 {food.basis === 'per_100ml' ? 'ml' : 'g'}</span>
        </p>
        {food.verdict && (blocked || food.verdict.level !== 'neutral' || food.verdict.inPantry || food.verdict.availability) && <VerdictBadges v={food.verdict} compact />}
      </div>
      <button
        type="button"
        disabled={blocked}
        onClick={() => onAdd(food)}
        className="flex size-7 shrink-0 items-center justify-center rounded-full bg-brand-soft text-brand opacity-70 transition group-hover:opacity-100 hover:bg-brand hover:text-white disabled:pointer-events-none disabled:opacity-30"
        aria-label={blocked ? `${food.name} no permitido` : `Añadir ${food.name}`}
      >
        <Plus className="size-4" />
      </button>
    </li>
  );
}

/** Zona izquierda: buscar, favoritos, recientes y filtros. Añadir con «+» o arrastrando al plato. */
export function FoodLibrary({ onAdd }: { onAdd: (f: LibraryFood) => void }) {
  const [tab, setTab] = useState<Tab>('search');
  const [text, setText] = useState('');
  const [group, setGroup] = useState('');
  const [state, setState] = useState<PreparationState | ''>('');
  const [source, setSource] = useState('');
  const [highProtein, setHighProtein] = useState(false);
  const [highFiber, setHighFiber] = useState(false);
  const [showFilters, setShowFilters] = useState(false);
  const [showBlocked, setShowBlocked] = useState(false);
  const qc = useQueryClient();
  // Importación en curso (p. ej., la del primer arranque): aviso y refresco al terminar.
  const jobs = useQuery({
    queryKey: fk.jobs,
    queryFn: foodApi.jobs,
    staleTime: 0,
    refetchInterval: (q) => (q.state.data?.some((j) => j.status === 'running') ? 2000 : false),
  });
  const importing = jobs.data?.filter((j) => j.status === 'running') ?? [];
  const wasImporting = useRef(false);
  useEffect(() => {
    if (wasImporting.current && importing.length === 0) { void qc.invalidateQueries({ queryKey: fk.all }); void qc.invalidateQueries({ queryKey: pk.all }); }
    wasImporting.current = importing.length > 0;
  }, [importing.length, qc]);
  const groups = useQuery({ queryKey: fk.groups, queryFn: foodApi.groups });
  const sources = useQuery(sourcesQuery);

  // Fase 5: ordena por preferencia y disponibilidad y oculta lo excluido (salvo que se pida verlo).
  const query: PreferenceSearch = {
    text: text.trim() || undefined,
    foodGroupId: group || null,
    preparationState: state || null,
    sourceId: source || null,
    favoritesOnly: tab === 'favorites',
    nutrition: { highProtein, highFiber },
    limit: 60,
    rank: true,
    blocked: showBlocked ? 'show' : 'hide',
  };
  const results = useQuery({
    queryKey: pk.search(query),
    queryFn: () => prefApi.search(query),
    enabled: tab !== 'recent',
    placeholderData: (p) => p,
    staleTime: 0,
  });
  const recent = useQuery({ queryKey: mk.recent, queryFn: () => mealApi.recentFoods(40), enabled: tab === 'recent' });
  const recentIds = (recent.data ?? []).map((f) => f.id);
  const recentVerdicts = useQuery({ queryKey: pk.verdicts(recentIds), queryFn: () => prefApi.verdicts(recentIds), enabled: tab === 'recent' && recentIds.length > 0 });
  const list = tab === 'recent' ? recent : results;
  const recentItems: LibraryFood[] = ((recentVerdicts.data ?? recent.data ?? []) as LibraryFood[]).filter((f) => showBlocked || !f.verdict || f.verdict.allowed);
  const items: LibraryFood[] = (tab === 'recent' ? recentItems : results.data?.items) ?? [];
  const filters = [group, state, source].filter(Boolean).length + Number(highProtein) + Number(highFiber);

  const tabs: { id: Tab; label: string; icon: typeof Search }[] = [
    { id: 'search', label: 'Todos', icon: Search },
    { id: 'favorites', label: 'Favoritos', icon: Star },
    { id: 'recent', label: 'Recientes', icon: Clock },
  ];

  return (
    <aside aria-label="Biblioteca de alimentos" className="flex min-h-0 flex-col gap-3 border-r border-line bg-paper/60 p-4">
      <div role="tablist" aria-label="Origen" className="grid grid-cols-3 gap-1 rounded-full bg-line/50 p-1 text-xs">
        {tabs.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={cn('flex items-center justify-center gap-1 rounded-full px-2 py-1.5 font-medium', tab === t.id ? 'bg-card text-brand shadow-sm' : 'text-muted')}
          >
            <t.icon className="size-3.5" />
            {t.label}
          </button>
        ))}
      </div>
      {tab !== 'recent' && (
        <>
          <div className="flex gap-2">
            <div className="relative flex-1">
              <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" />
              <Input aria-label="Buscar alimento" placeholder="Buscar: arroz, pollo, broccoli…" className="h-10 pl-9" value={text} onChange={(e) => setText(e.target.value)} />
            </div>
            <button
              type="button"
              aria-expanded={showFilters}
              aria-label="Filtros"
              onClick={() => setShowFilters((v) => !v)}
              className={cn('relative flex size-10 items-center justify-center rounded-xl border border-line bg-card', showFilters && 'border-brand text-brand')}
            >
              <SlidersHorizontal className="size-4" />
              {filters > 0 && <span className="absolute -right-1 -top-1 flex size-4 items-center justify-center rounded-full bg-accent text-[10px] text-white">{filters}</span>}
            </button>
          </div>
          <label className="flex flex-col gap-1 text-xs text-muted">
            Categoría
            <select className="h-9 rounded-lg border border-line bg-card px-2 text-sm text-ink" value={group} onChange={(e) => setGroup(e.target.value)}>
              <option value="">Todas</option>
              {groupOptions(groups.data).map((g) => <option key={g.id} value={g.id}>{g.label}</option>)}
            </select>
          </label>
          {showFilters && (
            <div className="flex flex-col gap-2 rounded-xl border border-line bg-card p-3 text-xs">
              <label className="flex flex-col gap-1 text-muted">
                Estado
                <select className="h-8 rounded-lg border border-line bg-card px-2 text-sm text-ink" value={state} onChange={(e) => setState(e.target.value as PreparationState | '')}>
                  <option value="">Cualquiera</option>
                  {Object.entries(PREP_STATES).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                </select>
              </label>
              <label className="flex flex-col gap-1 text-muted">
                Fuente
                <select className="h-8 rounded-lg border border-line bg-card px-2 text-sm text-ink" value={source} onChange={(e) => setSource(e.target.value)}>
                  <option value="">Todas</option>
                  {sources.data?.filter((s) => s.id !== 'foodos-catalog').map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                </select>
              </label>
              <label className="flex items-center gap-2"><input type="checkbox" checked={highProtein} onChange={(e) => setHighProtein(e.target.checked)} /> Alto en proteínas (umbral Reglamento CE 1924/2006: ≥ 20 % de la energía)</label>
              <label className="flex items-center gap-2"><input type="checkbox" checked={highFiber} onChange={(e) => setHighFiber(e.target.checked)} /> Alto en fibra (umbral Reglamento CE 1924/2006: ≥ 6 g/100 g o ≥ 3 g/100 kcal)</label>
              <label className="flex items-center gap-2"><input type="checkbox" checked={showBlocked} onChange={(e) => setShowBlocked(e.target.checked)} /> Mostrar alimentos bloqueados por tus exclusiones (no se pueden añadir)</label>
            </div>
          )}
        </>
      )}
      {importing.length > 0 && (
        <p role="status" className="flex items-center gap-2 rounded-xl bg-brand-soft px-3 py-2 text-xs text-brand">
          <Loader2 className="size-3.5 animate-spin" /> Importando la base de alimentos USDA (dominio público)… La lista se actualiza al terminar.
        </p>
      )}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {list.error ? (
          <p role="alert" className="text-sm text-danger">{errorMessage(list.error)}</p>
        ) : items.length === 0 && !list.isFetching ? (
          <p className="px-2 py-6 text-center text-sm text-muted">
            {tab === 'recent' ? 'Aún no hay comidas guardadas.' : tab === 'favorites' ? 'Marca alimentos como Favorito en Preferencias o en la base de alimentos.' : 'Sin resultados. Si la base está vacía, importa un dataset en «Base de alimentos».'}
          </p>
        ) : (
          <ul className="flex flex-col">
            {items.map((f) => <FoodRow key={f.id} food={f} onAdd={onAdd} />)}
          </ul>
        )}
      </div>
      <p className="text-[11px] leading-snug text-muted">Arrastra un alimento al plato o pulsa «+». Valores por 100 g (o 100 ml) de la fuente.</p>
    </aside>
  );
}
