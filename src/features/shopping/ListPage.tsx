import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Check, ClipboardCopy, Loader2, Plus, RefreshCw, SlidersHorizontal } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { useNav } from '@/lib/nav';
import { addDays, plannerApi, plk, weekStart } from '@/lib/planner';
import { GROUP_LABEL, GROUPS, qtyText, shk, shoppingApi, type ItemView, type ShoppingGroup } from '@/lib/shopping';
import { todayIso, weekLabel } from '@/lib/week';
import { cn } from '@/lib/utils';
import { copyText } from './copy';
import { currentList, isDone } from './list';

const AISLE_EMOJI: Record<ShoppingGroup, string> = {
  vegetables: '🥦', fruit: '🍎', meat_poultry: '🍗', fish_seafood: '🐟', dairy: '🧀', grains: '🌾', legumes: '🫘', oils_fats: '🫒', other: '🧺',
};

function Item({ i, onToggle, busy }: { i: ItemView; onToggle: () => void; busy: boolean }) {
  const done = isDone(i);
  const name = i.shortName ?? i.label;
  return (
    <li>
      <label className={cn('flex cursor-pointer items-center gap-3 rounded-xl px-2 py-2.5 hover:bg-brand-soft/60', done && 'text-muted')} title={i.label}>
        <input type="checkbox" checked={done} disabled={busy || (done && !i.checked)} onChange={onToggle} aria-label={name} className="peer sr-only" />
        <span aria-hidden className={cn('flex size-6 shrink-0 items-center justify-center rounded-full border-2 peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-brand', done ? 'border-brand bg-brand text-white' : 'border-muted/50')}>{done && <Check className="size-4" />}</span>
        <span className="w-6 shrink-0 text-center text-lg" aria-hidden>{i.emoji ?? AISLE_EMOJI[i.group]}</span>
        <span className={cn('min-w-0 flex-1 text-[15px]', done && 'line-through')}>{name}</span>
        <span className="shrink-0 text-sm tabular-nums text-muted">
          {i.status === 'available' || (i.remaining.toBuy === 0 && !i.checked) ? 'En casa' : i.displayQty != null ? qtyText(i.displayQty, i.displayUnit, 1) : 'Sin cantidad'}
        </span>
      </label>
    </li>
  );
}

export function ListPage() {
  const qc = useQueryClient();
  const go = useNav((s) => s.go);
  const today = todayIso();
  const [monday, setMonday] = useState(() => weekStart(today));
  const thisWeek = weekStart(today);
  const lists = useQuery({ queryKey: shk.lists, queryFn: shoppingApi.lists });
  const plan = useQuery({ queryKey: plk.plan(monday, addDays(monday, 6)), queryFn: () => plannerApi.plan(monday, addDays(monday, 6)) });
  const summary = currentList(lists.data, monday);
  const list = useQuery({ queryKey: shk.list(summary?.id ?? 0), queryFn: () => shoppingApi.get(summary!.id), enabled: !!summary });
  const changes = useQuery({ queryKey: ['shopping', 'refresh', summary?.id ?? 0], queryFn: () => shoppingApi.previewRefresh(summary!.id), enabled: !!summary });
  const refresh = () => qc.invalidateQueries({ queryKey: shk.all });
  const act = useMutation({ mutationFn: (f: () => Promise<unknown>) => f(), onSuccess: refresh });
  const [extra, setExtra] = useState('');
  const [copied, setCopied] = useState(false);

  const planned = plan.data?.days.some((d) => d.entries.some((e) => e.status === 'planned')) ?? false;
  const items = (list.data?.items ?? []).filter((i) => !i.removed);
  const done = items.filter(isDone).length;
  const stale = changes.data ? changes.data.added.length + changes.data.changed.length + changes.data.gone.length : 0;
  const error = lists.error ?? list.error ?? act.error;

  return (
    <div className="mx-auto max-w-5xl px-8 py-7">
      <header className="mb-5 flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-3xl font-bold">La compra</h1>
          <p className="text-sm text-muted">Semana del {weekLabel(monday)}</p>
        </div>
        <div role="group" aria-label="Semana" className="flex rounded-full bg-line/60 p-1">
          {[[thisWeek, 'Esta semana'], [addDays(thisWeek, 7), 'La próxima']].map(([m, l]) => (
            <button key={m} type="button" aria-pressed={monday === m} onClick={() => setMonday(m)} className={cn('h-8 cursor-pointer rounded-full px-4 text-sm', monday === m ? 'bg-card font-semibold shadow-sm' : 'text-muted')}>{l}</button>
          ))}
        </div>
      </header>
      {error && <Notice tone="danger" className="mb-4">{errorMessage(error)}</Notice>}

      {!summary && lists.data && (
        <section className="flex flex-col items-start gap-4 rounded-3xl bg-brand-soft p-8">
          <h2 className="text-2xl font-bold">{planned ? 'Tu lista sale de tu semana' : 'Todavía no hay comidas que comprar'}</h2>
          <p className="max-w-lg text-sm text-muted">{planned ? 'Sumamos los ingredientes de todas las comidas pendientes, descontamos lo que tengas en la despensa y lo ordenamos por pasillos.' : 'Crea primero tu semana y aquí aparecerá la lista ya hecha.'}</p>
          {planned ? (
            <Button size="lg" variant="accent" disabled={act.isPending} onClick={() => act.mutate(() => shoppingApi.generate({ kind: 'week', date: monday }))}>{act.isPending && <Loader2 className="animate-spin" />} Preparar la lista</Button>
          ) : <Button size="lg" onClick={() => go('week')}>Ir a la semana</Button>}
        </section>
      )}
      {(lists.isLoading || (summary && !list.data && !list.error)) && <Loader2 className="mx-auto mt-10 animate-spin text-muted" />}

      {summary && list.data && (
        <>
          <div className="mb-5 flex flex-wrap items-center gap-4 rounded-3xl bg-card p-5">
            <div className="min-w-60 flex-1">
              <p className="font-display text-lg font-bold">{done === items.length && items.length > 0 ? 'Compra hecha' : `${done} de ${items.length} en el carro`}</p>
              <div role="progressbar" aria-label="Progreso de la compra" aria-valuemin={0} aria-valuemax={items.length} aria-valuenow={done} className="mt-2 h-2.5 overflow-hidden rounded-full bg-line">
                <div className="h-full rounded-full bg-brand transition-[width]" style={{ width: `${items.length ? (done / items.length) * 100 : 0}%` }} />
              </div>
            </div>
            <Button variant="outline" onClick={() => void shoppingApi.text(summary.id, 'markdown').then(copyText).then(() => setCopied(true))}>{copied ? <><Check /> Copiada</> : <><ClipboardCopy /> Copiar lista</>}</Button>
            <Button variant="ghost" onClick={() => go('shopping')}><SlidersHorizontal /> Precios, despensa y más</Button>
          </div>
          {stale > 0 && (
            <div className="mb-5 flex flex-wrap items-center justify-between gap-3 rounded-2xl bg-warn-soft px-5 py-3 text-sm text-warn">
              <span>Has cambiado tu semana desde que hiciste esta lista.</span>
              <Button size="sm" variant="outline" disabled={act.isPending} onClick={() => act.mutate(() => shoppingApi.applyRefresh(summary.id))}><RefreshCw /> Actualizar lista</Button>
            </div>
          )}
          <div className="columns-1 gap-5 md:columns-2">
            {GROUPS.map((g) => {
              const group = items.filter((i) => i.group === g);
              if (group.length === 0) return null;
              return (
                <div key={g} className="break-inside-avoid pb-5">
                <section aria-label={GROUP_LABEL[g]} className="rounded-3xl bg-card p-4">
                  <h2 className="mb-1 flex items-baseline justify-between px-2 text-lg font-bold">{GROUP_LABEL[g]} <span className="font-sans text-xs font-normal text-muted">{group.filter(isDone).length}/{group.length}</span></h2>
                  <ul>{[...group].sort((a, b) => Number(isDone(a)) - Number(isDone(b))).map((i) => <Item key={i.id} i={i} busy={act.isPending} onToggle={() => act.mutate(() => shoppingApi.setChecked(i.id, !i.checked))} />)}</ul>
                </section>
                </div>
              );
            })}
          </div>
          <form className="flex gap-2" onSubmit={(e) => { e.preventDefault(); if (extra.trim()) act.mutate(() => shoppingApi.addItem(summary.id, { label: extra.trim(), group: 'other' }), { onSuccess: () => setExtra('') }); }}>
            <Input aria-label="Añadir algo más" placeholder="Añadir algo más (café, servilletas…)" value={extra} maxLength={120} onChange={(e) => setExtra(e.target.value)} />
            <Button type="submit" variant="outline" className="h-11" disabled={!extra.trim() || act.isPending}><Plus /> Añadir</Button>
          </form>
          <p className="mt-4 text-xs text-muted">Cantidades calculadas para tus raciones planificadas. Lo que pone «cocido» es el peso ya cocinado: el arroz, la pasta y las legumbres en seco pesan bastante menos. Pasa el cursor por un producto para ver el alimento exacto.</p>
        </>
      )}
    </div>
  );
}
