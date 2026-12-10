import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ChevronDown, Search } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { fmt, foodApi, groupOptions, PREP_STATES, type PreparationState } from '@/lib/foodDb';
import { errorMessage } from '@/lib/ipc';
import { PREFERENCES } from '@/lib/labels';
import {
  AVAILABILITY, pk, prefApi, type Availability, type BlockedFilter, type ListFilter, type PreferenceFoodView,
  type PreferenceSearch, type SoftLevel, type UserAttributes,
} from '@/lib/preferences';
import type { PreferenceLevel } from '@/lib/types';
import { cn } from '@/lib/utils';
import { fk } from '@/features/food-db/queries';
import { ReviewPanel, VerdictBadges } from './shared';

const LISTS: Record<ListFilter, string> = {
  favorites: 'Favoritos', preferred: 'Preferidos', disliked: 'No me gusta', excluded_foods: 'Excluidos (por alimento)',
  pantry: 'En la despensa', unavailable: 'No disponibles', always: 'Siempre en casa', reviewed: 'Alérgenos revisados',
};

function parseNum(s: string): number | null {
  const n = Number(s.replace(',', '.').trim());
  return s.trim() === '' || !Number.isFinite(n) ? null : n;
}

/** Detalle de un alimento: preferencia por estado de preparación, precio y tiempo propios. */
function FoodDetail({ food }: { food: PreferenceFoodView }) {
  const qc = useQueryClient();
  const attrs = useQuery({ queryKey: pk.attributes(food.id), queryFn: () => prefApi.attributes(food.id) });
  const [state, setState] = useState<PreparationState>('fried');
  const [level, setLevel] = useState<SoftLevel>('dislike');
  const [price, setPrice] = useState<string | null>(null);
  const [minutes, setMinutes] = useState<string | null>(null);
  const rule = useMutation({
    mutationFn: () => prefApi.setRule({ scope: 'food_preparation', value: food.id, qualifier: state, level }),
    onSuccess: () => qc.invalidateQueries({ queryKey: pk.all }),
  });
  const saveAttrs = useMutation({
    mutationFn: (a: UserAttributes) => prefApi.setAttributes(food.id, a),
    onSuccess: () => qc.invalidateQueries({ queryKey: pk.all }),
  });
  const a = attrs.data;
  return (
    <div className="mt-2 grid gap-3 rounded-xl bg-paper p-3 text-xs md:grid-cols-2">
      <div className="space-y-1.5">
        <p className="font-medium">Preferencia según la preparación</p>
        <p className="text-muted">Por ejemplo: te gusta el pollo pero no el pollo frito. Se aplica a este alimento{food.kind === 'concept' ? ' y a los registros vinculados a él' : ''} en ese estado.</p>
        <div className="flex flex-wrap items-center gap-1.5">
          <select aria-label="Estado de preparación" className="h-8 rounded-lg border border-line bg-card px-2" value={state} onChange={(e) => setState(e.target.value as PreparationState)}>
            {(Object.keys(PREP_STATES) as PreparationState[]).filter((s) => s !== 'unspecified').map((s) => <option key={s} value={s}>{PREP_STATES[s]}</option>)}
          </select>
          <select aria-label="Nivel para esa preparación" className="h-8 rounded-lg border border-line bg-card px-2" value={level} onChange={(e) => setLevel(e.target.value as SoftLevel)}>
            {(['love', 'like', 'neutral', 'dislike'] as SoftLevel[]).map((l) => <option key={l} value={l}>{PREFERENCES[l].label}</option>)}
          </select>
          <Button size="sm" variant="outline" onClick={() => rule.mutate()} disabled={rule.isPending}>Guardar</Button>
        </div>
        {food.verdict.levelSource && <p className="text-muted">Preferencia actual decidida por: {food.verdict.levelSource.scope}{food.verdict.levelSource.qualifier ? ` (${food.verdict.levelSource.qualifier})` : ''}.</p>}
        {rule.error && <p role="alert" className="text-danger">{errorMessage(rule.error)}</p>}
      </div>
      <div className="space-y-1.5">
        <p className="font-medium">Tus datos (opcional, para ordenar sustituciones)</p>
        <div className="flex flex-wrap items-end gap-2">
          <label className="flex flex-col gap-0.5 text-muted">Precio (€/kg)
            <input aria-label="Precio por kg" inputMode="decimal" className="h-8 w-24 rounded-lg border border-line bg-card px-2 text-ink" value={price ?? (a?.pricePerKg != null ? String(a.pricePerKg) : '')} onChange={(e) => setPrice(e.target.value)} />
          </label>
          <label className="flex flex-col gap-0.5 text-muted">Preparación (min)
            <input aria-label="Minutos de preparación" inputMode="numeric" className="h-8 w-24 rounded-lg border border-line bg-card px-2 text-ink" value={minutes ?? (a?.prepMinutes != null ? String(a.prepMinutes) : '')} onChange={(e) => setMinutes(e.target.value)} />
          </label>
          <Button size="sm" variant="outline" disabled={saveAttrs.isPending} onClick={() => saveAttrs.mutate({
            pricePerKg: price != null ? parseNum(price) : (a?.pricePerKg ?? null),
            prepMinutes: minutes != null ? (parseNum(minutes) != null ? Math.round(parseNum(minutes)!) : null) : (a?.prepMinutes ?? null),
          })}>Guardar</Button>
        </div>
        {saveAttrs.error && <p role="alert" className="text-danger">{errorMessage(saveAttrs.error)}</p>}
      </div>
    </div>
  );
}

function Row({ food, selected, onToggle }: { food: PreferenceFoodView; selected: boolean; onToggle: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <li className={cn('rounded-xl border px-3 py-2', selected ? 'border-brand bg-brand-soft/40' : 'border-line bg-card')}>
      <div className="flex items-start gap-3">
        <input type="checkbox" className="mt-1" aria-label={`Seleccionar ${food.name}`} checked={selected} onChange={onToggle} />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-medium" title={food.name}>{food.name}</p>
          <p className="text-xs text-muted">
            {food.kind === 'concept' ? 'Catálogo FOOD OS' : food.sourceName} · {PREP_STATES[food.preparationState]}
            {food.brand && ` · ${food.brand}`}{food.foodGroup && ` · ${food.foodGroup}`}
            {food.energyKcal != null && ` · ${fmt(food.energyKcal, 0)} kcal/100 ${food.basis === 'per_100ml' ? 'ml' : 'g'}`}
          </p>
          <div className="mt-1"><VerdictBadges v={food.verdict} /></div>
          {open && <FoodDetail food={food} />}
        </div>
        <button type="button" aria-expanded={open} aria-label={`Más opciones de ${food.name}`} onClick={() => setOpen((o) => !o)} className="text-muted">
          <ChevronDown className={cn('size-4 transition', open && 'rotate-180')} />
        </button>
      </div>
    </li>
  );
}

/** Alimentos: búsqueda, categorías, filtros y edición masiva. */
export function FoodsTab() {
  const qc = useQueryClient();
  const [text, setText] = useState('');
  const [group, setGroup] = useState('');
  const [list, setList] = useState<ListFilter | ''>('');
  const [blocked, setBlocked] = useState<BlockedFilter>('show');
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [reviewing, setReviewing] = useState<string[] | null>(null);
  const [until, setUntil] = useState('');
  const groups = useQuery({ queryKey: fk.groups, queryFn: foodApi.groups });
  const q: PreferenceSearch = {
    text: text.trim() || undefined,
    foodGroupId: group || null,
    kinds: ['concept', 'generic', 'branded', 'custom'],
    blocked,
    list: list || null,
    limit: 80,
  };
  const results = useQuery({ queryKey: pk.search(q), queryFn: () => prefApi.search(q), placeholderData: (p) => p, staleTime: 0 });
  const items = results.data?.items ?? [];
  const ids = [...selected];
  const done = () => { void qc.invalidateQueries({ queryKey: pk.all }); void qc.invalidateQueries({ queryKey: fk.all }); };
  const level = useMutation({ mutationFn: (l: PreferenceLevel) => prefApi.setLevels(ids, l), onSuccess: done });
  const avail = useMutation({ mutationFn: (s: Availability | null) => prefApi.setAvailability(ids, s), onSuccess: done });
  const pantry = useMutation({ mutationFn: (add: boolean) => (add ? prefApi.upsertPantry(ids.map((foodId) => ({ foodId }))) : prefApi.removePantry(ids)), onSuccess: done });
  const temp = useMutation({
    mutationFn: () => prefApi.addExclusions(ids.map((value) => ({ kind: 'temporary', scope: 'food', value, endsOn: until }))),
    onSuccess: done,
  });
  const error = level.error ?? avail.error ?? pantry.error ?? temp.error;
  const busy = level.isPending || avail.isPending || pantry.isPending || temp.isPending;
  const toggle = (id: string) => setSelected((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-2">
        <div className="relative w-72">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" />
          <Input aria-label="Buscar alimentos" placeholder="Buscar: pollo, chicken, arroz…" className="h-10 pl-9" value={text} onChange={(e) => setText(e.target.value)} disabled={!!list} />
        </div>
        <select aria-label="Categoría" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={group} onChange={(e) => setGroup(e.target.value)} disabled={!!list}>
          <option value="">Todas las categorías</option>
          {groupOptions(groups.data).map((g) => <option key={g.id} value={g.id}>{g.label}</option>)}
        </select>
        <select aria-label="Mostrar" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={list} onChange={(e) => setList(e.target.value as ListFilter | '')}>
          <option value="">Todos (búsqueda)</option>
          {(Object.keys(LISTS) as ListFilter[]).map((l) => <option key={l} value={l}>{LISTS[l]}</option>)}
        </select>
        <select aria-label="Bloqueados" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={blocked} onChange={(e) => setBlocked(e.target.value as BlockedFilter)} disabled={!!list}>
          <option value="show">Con bloqueados</option>
          <option value="hide">Ocultar bloqueados</option>
          <option value="only">Solo bloqueados</option>
        </select>
      </div>

      <div className="sticky top-0 z-10 flex flex-wrap items-center gap-1.5 rounded-2xl border border-line bg-card p-2" aria-label="Edición masiva">
        <span className="mr-1 text-sm">{ids.length ? <strong>{ids.length} seleccionados</strong> : <span className="text-muted">Selecciona alimentos</span>}</span>
        {(Object.keys(PREFERENCES) as PreferenceLevel[]).map((l) => (
          <Button key={l} size="sm" variant="outline" disabled={!ids.length || busy} onClick={() => level.mutate(l)}>
            <span aria-hidden>{PREFERENCES[l].emoji}</span> {PREFERENCES[l].label}
          </Button>
        ))}
        <select aria-label="Disponibilidad" className="h-8 rounded-full border border-line bg-card px-2 text-xs" disabled={!ids.length || busy} value="" onChange={(e) => avail.mutate(e.target.value === 'none' ? null : (e.target.value as Availability))}>
          <option value="">Disponibilidad…</option>
          {(Object.keys(AVAILABILITY) as Availability[]).map((s) => <option key={s} value={s}>{AVAILABILITY[s].label}</option>)}
          <option value="none">Sin indicar</option>
        </select>
        <Button size="sm" variant="outline" disabled={!ids.length || busy} onClick={() => pantry.mutate(true)}>A la despensa</Button>
        <Button size="sm" variant="ghost" disabled={!ids.length || busy} onClick={() => pantry.mutate(false)}>Quitar de la despensa</Button>
        <Button size="sm" variant="outline" disabled={!ids.length} onClick={() => setReviewing(ids)}>Revisar alérgenos</Button>
        <span className="flex items-center gap-1 text-xs">
          <input aria-label="Excluir hasta" type="date" className="h-8 rounded-lg border border-line bg-card px-2" value={until} onChange={(e) => setUntil(e.target.value)} />
          <Button size="sm" variant="outline" disabled={!ids.length || !until || busy} onClick={() => temp.mutate()}>Excluir temporalmente</Button>
        </span>
        <div className="flex-1" />
        <Button size="sm" variant="ghost" onClick={() => setSelected(new Set(items.map((f) => f.id)))}>Seleccionar visibles</Button>
        {ids.length > 0 && <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>Limpiar</Button>}
      </div>
      {error && <p role="alert" className="rounded-lg bg-danger-soft px-3 py-2 text-sm text-danger">{errorMessage(error)}</p>}
      {reviewing && <ReviewPanel foodIds={reviewing} onDone={() => setReviewing(null)} />}

      {results.error ? (
        <p role="alert" className="text-sm text-danger">{errorMessage(results.error)}</p>
      ) : items.length === 0 && !results.isFetching ? (
        <p className="py-10 text-center text-sm text-muted">No hay alimentos con esos filtros.</p>
      ) : (
        <ul className="grid gap-2" aria-label="Alimentos">
          {items.map((f) => <Row key={f.id} food={f} selected={selected.has(f.id)} onToggle={() => toggle(f.id)} />)}
        </ul>
      )}
      {results.data?.hasMore && <p className="text-center text-xs text-muted">Hay más resultados: afina la búsqueda.</p>}
    </div>
  );
}
