import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Copy, History, Search, Star, ThumbsDown, UtensilsCrossed } from 'lucide-react';
import { prefApi, pk } from '@/lib/preferences';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { fmt } from '@/lib/foodDb';
import { errorMessage } from '@/lib/ipc';
import { mealApi, mk, PLATE_FORMATS, type MealDetail, type MealQuery, type MealSummary } from '@/lib/meals';
import { cn } from '@/lib/utils';
import { useBuilder, type DraftItem } from './store';

/** Datos de presentación de los alimentos a partir de la instantánea guardada. */
function foodsOf(m: MealDetail): Record<string, DraftItem['food']> {
  return Object.fromEntries(
    m.version.snapshot.result.ingredients.map((i) => [
      i.food.id,
      { id: i.food.id, name: i.food.name, preparationState: i.food.preparationState, basis: i.food.basis, category: null, foodGroup: null, sourceName: i.food.sourceId },
    ]),
  );
}

function MealCard({ m, onOpen }: { m: MealSummary; onOpen: (id: number, version: number | null) => void }) {
  const qc = useQueryClient();
  const [open, setOpen] = useState(false);
  const detail = useQuery({ queryKey: mk.meal(m.id, null), queryFn: () => mealApi.get(m.id), enabled: open || m.hasImage });
  const fav = useMutation({ mutationFn: () => mealApi.setFavorite(m.id, !m.favorite), onSuccess: () => qc.invalidateQueries({ queryKey: mk.all }) });
  const dup = useMutation({ mutationFn: () => mealApi.duplicate(m.id), onSuccess: () => qc.invalidateQueries({ queryKey: mk.all }) });
  // Solo alimenta el aprendizaje (si está activado): la comida no cambia.
  const dislike = useMutation({ mutationFn: () => prefApi.dislikeMeal(m.id), onSuccess: () => qc.invalidateQueries({ queryKey: pk.all }) });
  return (
    <li className="flex flex-col overflow-hidden rounded-2xl border border-line bg-card">
      <div className="flex h-28 items-center justify-center bg-brand-soft/50">
        {detail.data?.image ? (
          <img src={detail.data.image} alt={`Foto de ${m.name}`} className="h-full w-full object-cover" />
        ) : (
          <UtensilsCrossed className="size-8 text-brand/40" aria-hidden />
        )}
      </div>
      <div className="flex flex-1 flex-col gap-1 p-3">
        <div className="flex items-start gap-2">
          <h3 className="flex-1 text-sm font-semibold">{m.name}</h3>
          <button type="button" aria-label={m.favorite ? `Quitar ${m.name} de favoritas` : `Marcar ${m.name} como favorita`} aria-pressed={m.favorite} onClick={() => fav.mutate()}>
            <Star className={cn('size-4', m.favorite ? 'fill-accent text-accent' : 'text-muted')} />
          </button>
        </div>
        <p className="text-xs text-muted">
          {PLATE_FORMATS[m.format]} · {m.ingredientCount} ingredientes · {fmt(m.servings, 2)} {m.servings === 1 ? 'ración' : 'raciones'} · v{m.versionNo}
        </p>
        <p className="text-sm tabular-nums">
          <b>{fmt(m.energyKcalPerServing, 0)}</b> kcal · P {fmt(m.proteinGPerServing, 1)} g <span className="text-xs text-muted">por ración</span>
        </p>
        {m.tags.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {m.tags.map((t) => <span key={t} className="rounded-full bg-paper px-2 py-0.5 text-[11px] text-muted">{t}</span>)}
          </div>
        )}
        <div className="mt-auto flex flex-wrap gap-1.5 pt-2">
          <Button size="sm" onClick={() => onOpen(m.id, null)}>Abrir</Button>
          <Button size="sm" variant="outline" onClick={() => dup.mutate()} disabled={dup.isPending}><Copy /> Duplicar</Button>
          {m.versionNo > 1 && <Button size="sm" variant="ghost" aria-expanded={open} onClick={() => setOpen((o) => !o)}><History /> Versiones</Button>}
          <Button size="sm" variant="ghost" disabled={dislike.isPending || dislike.isSuccess} onClick={() => dislike.mutate()} title="Se usa para sugerirte cambios de preferencia; nunca cambia nada sin tu confirmación">
            <ThumbsDown /> {dislike.isSuccess ? 'Anotado' : 'No me gustó'}
          </Button>
        </div>
        {open && detail.data && (
          <ul className="mt-2 space-y-1 border-t border-line pt-2 text-xs">
            {detail.data.versions.map((v) => (
              <li key={v.id} className="flex items-center gap-2">
                <span className="w-8 font-medium">v{v.versionNo}</span>
                <span className="flex-1 text-muted">{new Date(v.createdAt).toLocaleString('es-ES')} · {fmt(v.energyKcalPerServing, 0)} kcal</span>
                <button type="button" className="text-brand underline" onClick={() => onOpen(m.id, v.versionNo)}>Abrir</button>
              </li>
            ))}
          </ul>
        )}
        {(dup.error || fav.error || dislike.error) && <p role="alert" className="text-xs text-danger">{errorMessage(dup.error ?? fav.error ?? dislike.error)}</p>}
      </div>
    </li>
  );
}

export function MyMeals({ onOpen }: { onOpen: () => void }) {
  const qc = useQueryClient();
  const [text, setText] = useState('');
  const [tag, setTag] = useState('');
  const [favoritesOnly, setFav] = useState(false);
  const q: MealQuery = { text: text.trim() || null, tag: tag || null, favoritesOnly };
  const list = useQuery({ queryKey: mk.list(q), queryFn: () => mealApi.list(q), staleTime: 0, placeholderData: (p) => p });
  const tags = useQuery({ queryKey: mk.tags, queryFn: mealApi.tags, staleTime: 0 });
  const [err, setErr] = useState<string | null>(null);

  async function open(id: number, version: number | null) {
    try {
      const m = await qc.fetchQuery({ queryKey: mk.meal(id, version), queryFn: () => mealApi.get(id, version) });
      useBuilder.getState().loadMeal(m, foodsOf(m));
      onOpen();
    } catch (e) {
      setErr(errorMessage(e));
    }
  }

  return (
    <div className="h-full overflow-y-auto p-6">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <div className="relative w-72">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" />
          <Input aria-label="Buscar comida" placeholder="Buscar por nombre…" className="h-10 pl-9" value={text} onChange={(e) => setText(e.target.value)} />
        </div>
        <select aria-label="Etiqueta" className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={tag} onChange={(e) => setTag(e.target.value)}>
          <option value="">Todas las etiquetas</option>
          {tags.data?.map((t) => <option key={t} value={t}>{t}</option>)}
        </select>
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={favoritesOnly} onChange={(e) => setFav(e.target.checked)} /> Solo favoritas</label>
      </div>
      {(err || list.error) && <p role="alert" className="mb-3 text-sm text-danger">{err ?? errorMessage(list.error)}</p>}
      {list.data?.length === 0 ? (
        <p className="py-16 text-center text-sm text-muted">No hay comidas guardadas{favoritesOnly || tag || text ? ' con esos filtros' : ''}. Monta un plato en el constructor y guárdalo.</p>
      ) : (
        <ul className="grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-4">
          {list.data?.map((m) => <MealCard key={m.id} m={m} onOpen={open} />)}
        </ul>
      )}
    </div>
  );
}
