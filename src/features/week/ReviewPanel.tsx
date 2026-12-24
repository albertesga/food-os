import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ChevronDown, Loader2, ShieldCheck } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Chip } from '@/components/ui/choice';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { ALLERGENS } from '@/lib/labels';
import { ORIGINS, prefApi } from '@/lib/preferences';
import { recipeApi, rk, type RecipeReviewItem } from '@/lib/recipes';
import type { Allergen, Origin } from '@/lib/types';
import { cn } from '@/lib/utils';

interface Row { on: boolean; origin: Origin | null; allergens: Allergen[] }
const initial = (i: RecipeReviewItem): Row => ({ on: i.fromCatalog, origin: i.origin, allergens: i.allergens });

function ItemRow({ item, row, onChange }: { item: RecipeReviewItem; row: Row; onChange: (r: Row) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <li className="border-b border-line py-2.5 last:border-0">
      <div className="flex items-center gap-3">
        <input type="checkbox" className="size-5 shrink-0 accent-brand" checked={row.on} disabled={row.origin == null} aria-label={`Confirmar ${item.name}`} onChange={(e) => onChange({ ...row, on: e.target.checked })} />
        <span className="w-6 text-center text-lg" aria-hidden>{item.emoji ?? '·'}</span>
        <span className="min-w-0 flex-1">
          <span className="block text-sm font-medium">{item.name}</span>
          <span className="block text-xs text-muted">
            {row.origin ? ORIGINS[row.origin] : 'Origen sin indicar'} · {row.allergens.length ? `Contiene: ${row.allergens.map((a) => ALLERGENS[a].label.toLowerCase()).join(', ')}` : 'Sin alérgenos declarados'}
          </span>
        </span>
        <button type="button" aria-expanded={open} onClick={() => setOpen((o) => !o)} className="flex cursor-pointer items-center gap-1 rounded-full px-3 py-1.5 text-xs text-brand hover:bg-brand-soft">
          Corregir <ChevronDown className={cn('size-3.5 transition-transform', open && 'rotate-180')} aria-hidden />
        </button>
      </div>
      {open && (
        <div className="mt-2 ml-14 space-y-2">
          <label className="flex items-center gap-2 text-sm">Origen
            <select className="h-9 rounded-xl border border-line bg-card px-2 text-sm" value={row.origin ?? ''} onChange={(e) => onChange({ ...row, origin: (e.target.value || null) as Origin | null, on: e.target.value !== '' })}>
              <option value="">Elige…</option>
              {Object.entries(ORIGINS).map(([k, l]) => <option key={k} value={k}>{l}</option>)}
            </select>
          </label>
          <div role="group" aria-label={`Alérgenos de ${item.name}`} className="flex flex-wrap gap-1.5">
            {(Object.keys(ALLERGENS) as Allergen[]).map((a) => (
              <Chip key={a} className="h-8 px-3 text-xs" selected={row.allergens.includes(a)} onClick={() => onChange({ ...row, allergens: row.allergens.includes(a) ? row.allergens.filter((x) => x !== a) : [...row.allergens, a] })}>
                {ALLERGENS[a].label}
              </Chip>
            ))}
          </div>
        </div>
      )}
    </li>
  );
}

/**
 * Revisión de alérgenos del recetario (Fase 5, opción A): con alergias o patrón dietético, ningún
 * registro se usa hasta que el usuario confirma su origen y alérgenos.
 */
export function ReviewPanel({ onDone }: { onDone: () => void }) {
  const qc = useQueryClient();
  const q = useQuery({ queryKey: rk.reviews, queryFn: recipeApi.reviews });
  const [edits, setEdits] = useState<Record<string, Row>>({});
  const items = q.data ?? [];
  const rowOf = (i: RecipeReviewItem) => edits[i.foodId] ?? initial(i);
  const chosen = items.filter((i) => rowOf(i).on && rowOf(i).origin);
  const save = useMutation({
    mutationFn: async () => {
      // Se confirman juntos los que comparten origen y alérgenos.
      const groups = new Map<string, { ids: string[]; origin: Origin; allergens: Allergen[] }>();
      for (const i of chosen) {
        const r = rowOf(i);
        const key = `${r.origin}|${[...r.allergens].sort().join(',')}`;
        const g = groups.get(key) ?? { ids: [], origin: r.origin!, allergens: r.allergens };
        g.ids.push(i.foodId);
        groups.set(key, g);
      }
      for (const g of groups.values()) await prefApi.review(g.ids, g.origin, g.allergens);
    },
    onSuccess: async () => { await qc.invalidateQueries(); onDone(); },
  });
  if (q.error) return <div className="p-6"><Notice tone="danger">{errorMessage(q.error)}</Notice></div>;
  if (!q.data) return <div className="flex h-60 items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  const withAllergens = items.filter((i) => i.fromCatalog && i.allergens.length > 0);
  const without = items.filter((i) => i.fromCatalog && i.allergens.length === 0);
  const unsure = items.filter((i) => !i.fromCatalog);
  const list = (xs: RecipeReviewItem[]) => (
    <ul>{xs.map((i) => <ItemRow key={i.foodId} item={i} row={rowOf(i)} onChange={(r) => setEdits((e) => ({ ...e, [i.foodId]: r }))} />)}</ul>
  );
  return (
    <>
      <header className="space-y-3 border-b border-line p-6 pb-4">
        <h2 className="text-2xl font-bold">Confirma los ingredientes</h2>
        <p className="text-sm text-muted">Con tus restricciones, FOOD OS solo usa ingredientes que hayas revisado. Comprueba esta lista, corrige lo que no cuadre y quita la marca de lo que no puedas tomar. Se guarda y no tendrás que repetirlo.</p>
        <Notice tone="warn">Son datos orientativos por ingrediente genérico. El envase del producto que compres manda siempre, también por trazas.</Notice>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto px-6 py-3">
        {withAllergens.length > 0 && (
          <section aria-label="Con alérgenos">
            <h3 className="font-semibold">Llevan algún alérgeno ({withAllergens.length})</h3>
            {list(withAllergens)}
          </section>
        )}
        {without.length > 0 && (
          <section aria-label="Sin alérgenos" className="mt-5">
            <h3 className="font-semibold">Sin alérgenos propios ({without.length})</h3>
            {list(without)}
          </section>
        )}
        {unsure.length > 0 && (
          <section aria-label="Dependen de la marca" className="mt-5">
            <h3 className="font-semibold">Dependen de la marca ({unsure.length})</h3>
            <p className="text-sm text-muted">Mira el envase del que compres antes de marcarlos. Si los dejas sin marcar, las recetas que los llevan no se propondrán.</p>
            {list(unsure)}
          </section>
        )}
      </div>
      <footer className="flex items-center gap-4 border-t border-line p-5">
        <Button size="lg" variant="accent" disabled={chosen.length === 0 || save.isPending} onClick={() => save.mutate()}>
          {save.isPending ? <Loader2 className="animate-spin" /> : <ShieldCheck />} He comprobado {chosen.length === 1 ? 'este ingrediente' : `estos ${chosen.length} ingredientes`}
        </Button>
        {save.error && <p role="alert" className="text-sm text-danger">{errorMessage(save.error)}</p>}
      </footer>
    </>
  );
}
