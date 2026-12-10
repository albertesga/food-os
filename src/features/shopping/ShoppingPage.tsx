// Pantalla «Compra» (Fase 8): generar listas desde el plan, despensa, edición, favoritas, actualizar,
// copiar/exportar y costes estimados. Todas las cantidades y costes llegan calculados del backend.
import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Archive, ChevronDown, ChevronRight, ClipboardCopy, Copy, Download, Loader2, RefreshCw, Star, Trash2, Undo2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { cn } from '@/lib/utils';
import { errorMessage } from '@/lib/ipc';
import { mealApi } from '@/lib/meals';
import { addDays, isoDate, plannerApi, weekStart } from '@/lib/planner';
import {
  costText, GROUP_LABEL, GROUPS, manualItemSchema, MEASURE_HINT, MEASURE_LABEL, money, PRICE_SOURCE_LABEL, priceSchema, qtyText,
  shk, shoppingApi, STATUS_LABEL, type ExportFormat, type ItemStatus, type ItemView, type ListView, type PlanScope, type RefreshPreview, type ShoppingGroup,
} from '@/lib/shopping';

type ScopeKind = PlanScope['kind'];
const SCOPES: [ScopeKind, string][] = [['day', 'Día'], ['week', 'Semana'], ['entries', 'Comidas elegidas'], ['plan', 'Plan entero']];

function useInvalidate() {
  const qc = useQueryClient();
  return () => void qc.invalidateQueries({ queryKey: shk.all });
}

function num(s: string): number | null {
  const v = Number(s.replace(',', '.'));
  return s.trim() === '' || !Number.isFinite(v) ? null : v;
}

/** Copia texto: API del portapapeles y, si falla, selección + copiar. */
async function copyText(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const ta = document.createElement('textarea');
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand('copy');
    ta.remove();
  }
}

// ── Generar ────────────────────────────────────────────────────────────────

function GeneratePanel({ onCreated }: { onCreated: (id: number) => void }) {
  const invalidate = useInvalidate();
  const [kind, setKind] = useState<ScopeKind>('week');
  const [date, setDate] = useState(isoDate(new Date()));
  const [picked, setPicked] = useState<number[]>([]);
  const from = weekStart(date);
  const to = addDays(from, 6);
  const week = useQuery({ queryKey: ['planner', 'plan', from, to], queryFn: () => plannerApi.plan(from, to), enabled: kind === 'entries' });
  const entries = (week.data?.days ?? []).flatMap((d) => d.entries.filter((e) => e.status === 'planned'));
  const gen = useMutation({
    mutationFn: () => {
      const scope: PlanScope = kind === 'entries' ? { kind, ids: picked } : kind === 'plan' ? { kind, from: date } : { kind, date };
      return shoppingApi.generate(scope);
    },
    onSuccess: (id) => { invalidate(); onCreated(id); },
  });
  return (
    <Card className="space-y-3">
      <CardTitle>Nueva lista desde el plan</CardTitle>
      <div role="radiogroup" aria-label="Alcance" className="flex flex-wrap gap-2">
        {SCOPES.map(([k, l]) => (
          <Button key={k} role="radio" aria-checked={kind === k} size="sm" variant={kind === k ? 'default' : 'outline'} onClick={() => setKind(k)}>{l}</Button>
        ))}
      </div>
      <Field label={kind === 'plan' ? 'Desde' : kind === 'day' ? 'Día' : 'Semana que contiene'} htmlFor="scope-date">
        <Input id="scope-date" type="date" value={date} onChange={(e) => setDate(e.target.value)} />
      </Field>
      {kind === 'plan' && <CardHint>Plan entero: 12 semanas desde esa fecha.</CardHint>}
      {kind === 'entries' && (
        <fieldset className="max-h-48 space-y-1 overflow-auto text-sm">
          <legend className="mb-1 text-xs text-muted">Comidas planificadas de la semana {from} → {to}</legend>
          {entries.length === 0 && <p className="text-muted">No hay comidas planificadas pendientes esa semana.</p>}
          {entries.map((e) => (
            <label key={e.id} className="flex items-center gap-2">
              <input type="checkbox" checked={picked.includes(e.id)} onChange={(ev) => setPicked((p) => (ev.target.checked ? [...p, e.id] : p.filter((x) => x !== e.id)))} />
              {e.date} · {e.slotName} · {e.mealName}
            </label>
          ))}
        </fieldset>
      )}
      <CardHint>Solo comidas planificadas: las omitidas y completadas no cuentan. Generar la lista no cambia el plan.</CardHint>
      {gen.error && <Notice tone="warn">{errorMessage(gen.error)}</Notice>}
      <Button onClick={() => gen.mutate()} disabled={gen.isPending || (kind === 'entries' && picked.length === 0)}>
        {gen.isPending && <Loader2 className="animate-spin" />}Generar lista
      </Button>
    </Card>
  );
}

// ── Línea ──────────────────────────────────────────────────────────────────

function pantryText(i: ItemView): string | null {
  if (i.pantry.kind === 'none') return null;
  if (i.pantry.kind === 'unknown') return 'En despensa (cantidad desconocida): no se descuenta sola.';
  if (i.remaining.pantryNotApplied) return `En despensa ${qtyText(i.pantry.qty, 'g')}: no se descuenta de una cantidad en cocinado.`;
  return `Despensa: ${qtyText(i.pantry.qty, i.measure === 'ml' ? 'ml' : 'g')} (se descuentan ${qtyText(i.remaining.fromPantry, i.measure === 'ml' ? 'ml' : 'g')}).`;
}

function ItemRow({ item, currency }: { item: ItemView; currency: string }) {
  const invalidate = useInvalidate();
  const [open, setOpen] = useState(false);
  const [qty, setQty] = useState('');
  const [price, setPrice] = useState('');
  const [per, setPer] = useState<'kg' | 'l'>(item.measure === 'ml' ? 'l' : 'kg');
  const [note, setNote] = useState('');
  const [pantryToo, setPantryToo] = useState(true);
  const [err, setErr] = useState<string | null>(null);
  const run = useMutation({
    mutationFn: (fn: () => Promise<unknown>) => fn(),
    onSuccess: () => { setErr(null); invalidate(); },
    onError: (e) => setErr(errorMessage(e)),
  });
  const base = item.measure === 'ml' ? 'ml' : item.measure === 'free' ? item.freeUnit ?? '' : 'g';

  function changeStatus(s: ItemStatus) {
    run.mutate(() => shoppingApi.setStatus(item.id, s, null, (s === 'purchased' || s === 'used') && pantryToo));
  }
  function savePrice() {
    const parsed = priceSchema.safeParse({ price: num(price), per, sourceNote: note.trim() || null });
    if (!parsed.success || !item.foodId) return setErr(parsed.error?.issues[0]?.message ?? 'Precio no válido.');
    const foodId = item.foodId;
    run.mutate(() => shoppingApi.addPrice({ foodId, ...parsed.data }));
    setPrice('');
    setNote('');
  }

  return (
    <li className={cn('rounded-xl border border-line px-3 py-2', item.checked && 'opacity-60')} aria-label={item.label}>
      <div className="flex flex-wrap items-center gap-3">
        <input type="checkbox" aria-label={`Marcar ${item.label}`} checked={item.checked} onChange={(e) => run.mutate(() => shoppingApi.setChecked(item.id, e.target.checked))} />
        <button className="flex items-center gap-1 text-left font-medium" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
          {open ? <ChevronDown className="size-4" /> : <ChevronRight className="size-4" />}{item.label}
        </button>
        <span className="text-sm" data-testid="to-buy">{qtyText(item.displayQty, item.displayUnit)}</span>
        <span className="rounded-full bg-brand-soft px-2 py-0.5 text-xs text-brand" title={MEASURE_HINT[item.measure]}>{MEASURE_LABEL[item.measure]}</span>
        {item.uses > 0 && <span className="text-xs text-muted">{item.uses} {item.uses === 1 ? 'uso' : 'usos'}</span>}
        {item.cost != null && item.price && <span className="text-xs text-muted">≈ {money(item.cost, item.price.currency)} (estimación, {PRICE_SOURCE_LABEL[item.price.source]})</span>}
        <select aria-label={`Estado de ${item.label}`} className="ml-auto rounded-lg border border-line bg-card px-2 py-1 text-xs" value={item.status} onChange={(e) => changeStatus(e.target.value as ItemStatus)}>
          {(Object.keys(STATUS_LABEL) as ItemStatus[]).map((s) => <option key={s} value={s}>{STATUS_LABEL[s]}</option>)}
        </select>
        <Button size="icon" variant="ghost" aria-label={`Quitar ${item.label}`} onClick={() => run.mutate(() => shoppingApi.setRemoved(item.id, true))}><Trash2 /></Button>
      </div>
      {item.warnings.map((w) => <p key={w} className="mt-1 text-xs text-warn">{w}</p>)}
      {pantryText(item) && <p className="mt-1 text-xs text-muted">{pantryText(item)}</p>}
      {item.manualQty != null && item.requiredQty != null && <p className="mt-1 text-xs text-muted">Cantidad fijada por ti; calculada {qtyText(item.requiredQty, base)}.</p>}
      {err && <p role="alert" className="mt-1 text-xs text-danger">{err}</p>}
      {open && (
        <div className="mt-2 space-y-3 border-t border-line pt-2 text-sm">
          {item.useDetails.length > 0 && (
            <ul className="space-y-1" aria-label="Usos planificados">
              {item.useDetails.map((u, k) => (
                <li key={k}>
                  {u.origin.date} · {u.origin.slotName} · {u.origin.mealName}: <strong>{qtyText(u.qty, base)}</strong>
                  {u.origin.factor !== 1 && <span className="text-muted"> (× {qtyText(u.origin.factor, '', 2)} raciones)</span>}
                  {u.steps.map((s, j) => <span key={j} className="block text-xs text-muted">{s.note} Origen: {s.origin}.</span>)}
                </li>
              ))}
            </ul>
          )}
          <div className="flex flex-wrap items-end gap-2">
            <Field label={`Cantidad (${base || 'unidades'})`} htmlFor={`qty-${item.id}`}>
              <Input id={`qty-${item.id}`} className="h-9 w-32" inputMode="decimal" value={qty} onChange={(e) => setQty(e.target.value)} placeholder={String(Math.round((item.manualQty ?? item.requiredQty ?? 0) * 10) / 10)} />
            </Field>
            <Button size="sm" variant="outline" onClick={() => { const v = num(qty); if (v != null) run.mutate(() => shoppingApi.setQty(item.id, v)); setQty(''); }}>Fijar cantidad</Button>
            {item.manualQty != null && item.origin === 'plan' && <Button size="sm" variant="ghost" onClick={() => run.mutate(() => shoppingApi.setQty(item.id, null))}>Volver a la calculada</Button>}
            {item.foodId && (
              <label className="flex items-center gap-1 text-xs">
                <input type="checkbox" checked={pantryToo} onChange={(e) => setPantryToo(e.target.checked)} />
                Al marcar comprada/usada, actualizar la despensa
              </label>
            )}
          </div>
          {item.foodId && item.measure !== 'free' && (
            <div className="flex flex-wrap items-end gap-2">
              <Field label={`Precio (${currency})`} htmlFor={`price-${item.id}`}>
                <Input id={`price-${item.id}`} className="h-9 w-28" inputMode="decimal" value={price} onChange={(e) => setPrice(e.target.value)} />
              </Field>
              <select aria-label="Precio por" className="h-9 rounded-lg border border-line bg-card px-2 text-xs" value={per} onChange={(e) => setPer(e.target.value as 'kg' | 'l')}>
                <option value="kg">por kg</option><option value="l">por litro</option>
              </select>
              <Field label="Origen (opcional)" htmlFor={`note-${item.id}`}>
                <Input id={`note-${item.id}`} className="h-9 w-40" value={note} onChange={(e) => setNote(e.target.value)} placeholder="Tienda, folleto…" />
              </Field>
              <Button size="sm" variant="outline" onClick={savePrice}>Guardar precio</Button>
              {item.price && <span className="text-xs text-muted">Actual: {money(item.price.value, item.price.currency)}/{item.price.per} · {PRICE_SOURCE_LABEL[item.price.source]}{item.price.recordedOn ? ` · ${item.price.recordedOn}` : ''}{item.price.sourceNote ? ` · ${item.price.sourceNote}` : ''}</span>}
            </div>
          )}
          {item.foodId && (
            <label className="flex items-center gap-2 text-xs">
              Grupo de este alimento
              <select aria-label="Grupo del alimento" className="rounded-lg border border-line bg-card px-2 py-1" value={item.group} onChange={(e) => { const foodId = item.foodId!; run.mutate(() => shoppingApi.setFoodPref(foodId, e.target.value as ShoppingGroup, item.preferredUnit)); }}>
                {GROUPS.map((g) => <option key={g} value={g}>{GROUP_LABEL[g]}</option>)}
              </select>
              Unidad
              <select aria-label="Unidad preferida" className="rounded-lg border border-line bg-card px-2 py-1" value={item.preferredUnit ?? ''} onChange={(e) => { const foodId = item.foodId!; run.mutate(() => shoppingApi.setFoodPref(foodId, item.group, (e.target.value || null) as never)); }}>
                <option value="">{item.measure === 'ml' ? 'ml' : 'g'}</option>
                <option value={item.measure === 'ml' ? 'l' : 'kg'}>{item.measure === 'ml' ? 'l' : 'kg'}</option>
              </select>
            </label>
          )}
        </div>
      )}
    </li>
  );
}

// ── Añadir a mano ──────────────────────────────────────────────────────────

function AddItem({ listId }: { listId: number }) {
  const invalidate = useInvalidate();
  const [label, setLabel] = useState('');
  const [qty, setQty] = useState('');
  const [unit, setUnit] = useState('');
  const [group, setGroup] = useState<ShoppingGroup>('other');
  const [err, setErr] = useState<string | null>(null);
  const add = useMutation({
    mutationFn: () => {
      const p = manualItemSchema.safeParse({ label, qty: num(qty), freeUnit: unit.trim() || null, group });
      if (!p.success) throw new Error(p.error.issues[0]?.message ?? 'Datos no válidos.');
      const isG = p.data.freeUnit === 'g';
      return shoppingApi.addItem(listId, { label: p.data.label, qty: p.data.qty, group: p.data.group, measure: isG ? 'as_purchased' : 'free', freeUnit: isG ? null : p.data.freeUnit });
    },
    onSuccess: () => { setLabel(''); setQty(''); setUnit(''); setErr(null); invalidate(); },
    onError: (e) => setErr(errorMessage(e)),
  });
  return (
    <form className="flex flex-wrap items-end gap-2" onSubmit={(e) => { e.preventDefault(); add.mutate(); }} aria-label="Añadir producto">
      <Field label="Producto" htmlFor="add-label"><Input id="add-label" className="h-9 w-48" value={label} onChange={(e) => setLabel(e.target.value)} /></Field>
      <Field label="Cantidad" htmlFor="add-qty"><Input id="add-qty" className="h-9 w-24" inputMode="decimal" value={qty} onChange={(e) => setQty(e.target.value)} /></Field>
      <Field label="Unidad" htmlFor="add-unit"><Input id="add-unit" className="h-9 w-24" value={unit} onChange={(e) => setUnit(e.target.value)} placeholder="g, uds…" /></Field>
      <select aria-label="Grupo" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={group} onChange={(e) => setGroup(e.target.value as ShoppingGroup)}>
        {GROUPS.map((g) => <option key={g} value={g}>{GROUP_LABEL[g]}</option>)}
      </select>
      <Button size="sm" type="submit">Añadir</Button>
      {err && <p role="alert" className="w-full text-xs text-danger">{err}</p>}
    </form>
  );
}

// ── Detalle de lista ───────────────────────────────────────────────────────

function RefreshPanel({ list, onClose }: { list: ListView; onClose: () => void }) {
  const invalidate = useInvalidate();
  const pv = useQuery({ queryKey: ['shopping', 'refresh', list.id, list.updatedAt], queryFn: () => shoppingApi.previewRefresh(list.id) });
  const apply = useMutation({ mutationFn: () => shoppingApi.applyRefresh(list.id), onSuccess: () => { invalidate(); onClose(); } });
  const p: RefreshPreview | undefined = pv.data;
  const unit = (m: string) => (m === 'ml' ? 'ml' : 'g');
  return (
    <Card className="space-y-2" role="region" aria-label="Actualizar desde el plan">
      <CardTitle>Cambios respecto al plan actual</CardTitle>
      {pv.error && <Notice tone="warn">{errorMessage(pv.error)}</Notice>}
      {p && (
        <>
          <CardHint>{p.entries} comidas planificadas en el alcance. Se conservan tus cantidades fijadas, productos manuales y marcas; el plan no cambia.</CardHint>
          {p.added.length + p.changed.length + p.gone.length === 0 ? <p className="text-sm">La lista ya coincide con el plan.</p> : (
            <ul className="space-y-1 text-sm">
              {p.added.map((c) => <li key={`a${c.foodId}${c.measure}`}>+ {c.label}: {qtyText(c.newQty, unit(c.measure))}</li>)}
              {p.changed.map((c) => <li key={`c${c.itemId}`}>~ {c.label}: {qtyText(c.oldQty, unit(c.measure))} → {qtyText(c.newQty, unit(c.measure))}</li>)}
              {p.gone.map((c) => <li key={`g${c.itemId}`}>− {c.label}: ya no está en el plan (queda con 0 calculado)</li>)}
            </ul>
          )}
          <div className="flex gap-2">
            <Button size="sm" onClick={() => apply.mutate()} disabled={apply.isPending}>Aplicar</Button>
            <Button size="sm" variant="ghost" onClick={onClose}>Cancelar</Button>
          </div>
        </>
      )}
    </Card>
  );
}

function ListDetail({ id, onSelect }: { id: number; onSelect: (id: number | null) => void }) {
  const invalidate = useInvalidate();
  const q = useQuery({ queryKey: shk.list(id), queryFn: () => shoppingApi.get(id) });
  const [refresh, setRefresh] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [name, setName] = useState<string | null>(null);
  const run = useMutation({
    mutationFn: (fn: () => Promise<unknown>) => fn(),
    onSuccess: () => invalidate(),
    onError: (e) => setMsg(errorMessage(e)),
  });
  if (q.error) return <Notice tone="danger">{errorMessage(q.error)}</Notice>;
  if (!q.data) return <Loader2 className="animate-spin text-muted" />;
  const l = q.data;
  const visible = l.items.filter((i) => !i.removed);
  const removed = l.items.filter((i) => i.removed);

  async function copy(format: ExportFormat) {
    try {
      await copyText(await shoppingApi.text(l.id, format));
      setMsg('Lista copiada al portapapeles.');
    } catch (e) { setMsg(errorMessage(e)); }
  }
  async function exportFile(format: ExportFormat) {
    try {
      const f = await shoppingApi.exportFile(l.id, format);
      setMsg(f ? `Exportada: ${f}` : null);
    } catch (e) { setMsg(errorMessage(e)); }
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2">
        {name == null ? (
          <h2 className="text-lg font-semibold"><button onClick={() => setName(l.name)} title="Renombrar">{l.name}</button></h2>
        ) : (
          <form onSubmit={(e) => { e.preventDefault(); run.mutate(() => shoppingApi.rename(l.id, name)); setName(null); }}>
            <Input aria-label="Nombre de la lista" className="h-9" value={name} onChange={(e) => setName(e.target.value)} autoFocus />
          </form>
        )}
        <Button size="icon" variant="ghost" aria-label={l.favorite ? 'Quitar de favoritas' : 'Guardar como favorita'} aria-pressed={l.favorite} onClick={() => run.mutate(() => shoppingApi.setFlags(l.id, { favorite: !l.favorite }))}>
          <Star className={l.favorite ? 'fill-accent text-accent' : ''} />
        </Button>
        <div className="ml-auto flex flex-wrap gap-2">
          {l.scope !== 'manual' && <Button size="sm" variant="outline" onClick={() => setRefresh(true)}><RefreshCw />Actualizar desde el plan</Button>}
          <Button size="sm" variant="outline" onClick={() => void copy('markdown')}><ClipboardCopy />Copiar</Button>
          <Button size="sm" variant="outline" onClick={() => void exportFile('markdown')}><Download />Markdown</Button>
          <Button size="sm" variant="outline" onClick={() => void exportFile('csv')}><Download />CSV</Button>
          <Button size="sm" variant="outline" onClick={() => run.mutate(async () => onSelect(await shoppingApi.copy(l.id)))}><Copy />Nueva lista desde esta</Button>
          <Button size="sm" variant="ghost" onClick={() => run.mutate(() => shoppingApi.setFlags(l.id, { archived: !l.archived }))}><Archive />{l.archived ? 'Desarchivar' : 'Archivar'}</Button>
        </div>
      </div>
      <p className="text-sm text-muted">
        {l.dateFrom ? `${l.dateFrom}${l.dateTo && l.dateTo !== l.dateFrom ? ` → ${l.dateTo}` : ''} · ` : ''}
        {l.sourceEntries > 0 ? `${l.sourceEntries} comidas del plan · ` : ''}Coste de lo pendiente: {costText(l.cost)}
      </p>
      {l.cost.priced > 0 && <CardHint>Costes estimados con los precios que has introducido; no son precios de tienda.</CardHint>}
      {msg && <Notice>{msg}</Notice>}
      {refresh && <RefreshPanel list={l} onClose={() => setRefresh(false)} />}
      {GROUPS.map((g) => {
        const items = visible.filter((i) => i.group === g);
        if (items.length === 0) return null;
        return (
          <section key={g} aria-label={GROUP_LABEL[g]}>
            <h3 className="mb-1 text-sm font-semibold">{GROUP_LABEL[g]}</h3>
            <ul className="space-y-1.5">{items.map((i) => <ItemRow key={i.id} item={i} currency={l.currency} />)}</ul>
          </section>
        );
      })}
      {visible.length === 0 && <p className="text-sm text-muted">La lista está vacía.</p>}
      <Card><AddItem listId={l.id} /></Card>
      {removed.length > 0 && (
        <section aria-label="Quitados">
          <h3 className="mb-1 text-sm font-semibold text-muted">Quitados</h3>
          <ul className="space-y-1 text-sm">
            {removed.map((i) => (
              <li key={i.id} className="flex items-center gap-2">{i.label}
                <Button size="sm" variant="ghost" onClick={() => run.mutate(() => shoppingApi.setRemoved(i.id, false))}><Undo2 />Recuperar</Button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

// ── Costes ─────────────────────────────────────────────────────────────────

function CostsPanel() {
  const [date, setDate] = useState(isoDate(new Date()));
  const [ids, setIds] = useState<number[]>([]);
  const cost = useQuery({ queryKey: shk.planCost(`week:${date}`), queryFn: () => shoppingApi.planCost({ kind: 'week', date }) });
  const meals = useQuery({ queryKey: ['meals', 'list', 'cost'], queryFn: () => mealApi.list({}) });
  const cmp = useQuery({ queryKey: shk.compare(ids), queryFn: () => shoppingApi.compareMeals(ids), enabled: ids.length > 0 });
  const cur = cost.data?.currency ?? '';
  return (
    <div className="space-y-4">
      <Notice>Estimaciones con los precios que introduces (por kg o litro) o el precio de Preferencias. Un producto sin precio deja el total como parcial; nunca cuenta como 0.</Notice>
      <Card className="space-y-2">
        <CardTitle>Coste del plan por día y semana</CardTitle>
        <Field label="Semana que contiene" htmlFor="cost-date"><Input id="cost-date" type="date" value={date} onChange={(e) => setDate(e.target.value)} /></Field>
        {cost.error && <Notice tone="warn">{errorMessage(cost.error)}</Notice>}
        {cost.data && (
          <table className="w-full text-sm" aria-label="Coste por día">
            <thead><tr className="text-left text-muted"><th>Día</th><th>Comidas</th><th>Coste</th></tr></thead>
            <tbody>
              {cost.data.days.map((d) => (
                <tr key={d.date}><td>{d.date}</td><td>{d.entries.map((e) => `${e.slotName}: ${e.mealName}`).join(' · ')}</td><td>{costText(d.cost)}</td></tr>
              ))}
              <tr className="font-semibold"><td>Semana</td><td /><td>{costText(cost.data.total)}</td></tr>
            </tbody>
          </table>
        )}
        {cost.data && cost.data.days.length === 0 && <p className="text-sm text-muted">Sin comidas planificadas pendientes esa semana.</p>}
      </Card>
      <Card className="space-y-2">
        <CardTitle>Comparar comidas</CardTitle>
        <CardHint>Elige hasta 10 comidas guardadas (última versión).</CardHint>
        <div className="flex max-h-40 flex-col gap-1 overflow-auto text-sm">
          {(meals.data ?? []).map((m) => (
            <label key={m.id} className="flex items-center gap-2">
              <input type="checkbox" checked={ids.includes(m.id)} disabled={!ids.includes(m.id) && ids.length >= 10} onChange={(e) => setIds((p) => (e.target.checked ? [...p, m.id] : p.filter((x) => x !== m.id)))} />
              {m.name}
            </label>
          ))}
        </div>
        {cmp.data && (
          <table className="w-full text-sm" aria-label="Comparación de costes">
            <thead><tr className="text-left text-muted"><th>Comida</th><th>Coste</th><th>Por ración</th><th>Por 100 kcal</th><th>Por 10 g proteína</th></tr></thead>
            <tbody>
              {cmp.data.map((c) => (
                <tr key={c.mealId}>
                  <td>{c.mealName} (v{c.versionNo})</td><td>{costText(c.cost)}</td>
                  <td>{c.perServing != null ? money(c.perServing, cur) : '—'}</td>
                  <td>{c.per100Kcal != null ? money(c.per100Kcal, cur) : '—'}</td>
                  <td>{c.per10gProtein != null ? money(c.per10gProtein, cur) : '—'}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <CardHint>Por ración, por 100 kcal y por 10 g de proteína solo con coste completo; si falta algún precio se muestra «—».</CardHint>
      </Card>
    </div>
  );
}

function PantryHistory() {
  const q = useQuery({ queryKey: shk.movements, queryFn: () => shoppingApi.movements(30) });
  const kind = { purchase: 'Compra', use: 'Uso', adjust: 'Ajuste' } as const;
  return (
    <Card className="space-y-1">
      <CardTitle>Movimientos de despensa</CardTitle>
      <CardHint>Historial: no se edita ni se borra. La despensa nunca quita comidas del plan.</CardHint>
      {(q.data ?? []).length === 0 && <p className="text-sm text-muted">Sin movimientos.</p>}
      <ul className="text-sm">
        {(q.data ?? []).map((m) => <li key={m.id}>{m.createdAt.slice(0, 10)} · {kind[m.kind]} · {m.foodName}: {m.deltaG > 0 ? '+' : ''}{qtyText(m.deltaG, 'g')}</li>)}
      </ul>
    </Card>
  );
}

export function ShoppingPage() {
  const [tab, setTab] = useState<'lists' | 'costs'>('lists');
  const [selected, setSelected] = useState<number | null>(null);
  const lists = useQuery({ queryKey: shk.lists, queryFn: shoppingApi.lists });
  const current = selected ?? lists.data?.find((l) => !l.archived)?.id ?? null;
  return (
    <div className="mx-auto max-w-6xl space-y-4 p-6">
      <div className="flex items-center gap-3">
        <h1 className="text-xl font-semibold">Compra</h1>
        <div role="tablist" className="flex gap-2">
          <Button role="tab" aria-selected={tab === 'lists'} size="sm" variant={tab === 'lists' ? 'default' : 'outline'} onClick={() => setTab('lists')}>Listas</Button>
          <Button role="tab" aria-selected={tab === 'costs'} size="sm" variant={tab === 'costs' ? 'default' : 'outline'} onClick={() => setTab('costs')}>Costes</Button>
        </div>
      </div>
      {tab === 'costs' ? <CostsPanel /> : (
        <div className="grid gap-4 md:grid-cols-[300px_1fr]">
          <div className="space-y-4">
            <GeneratePanel onCreated={setSelected} />
            <Card className="space-y-1">
              <CardTitle>Listas</CardTitle>
              {lists.error && <Notice tone="danger">{errorMessage(lists.error)}</Notice>}
              {(lists.data ?? []).length === 0 && <CardHint>Aún no hay listas.</CardHint>}
              <ul className="text-sm">
                {(lists.data ?? []).map((l) => (
                  <li key={l.id}>
                    <button className={cn('flex w-full items-center gap-1 rounded-lg px-2 py-1 text-left hover:bg-brand-soft', current === l.id && 'bg-brand-soft font-semibold', l.archived && 'text-muted')} onClick={() => setSelected(l.id)}>
                      {l.favorite && <Star className="size-3 fill-accent text-accent" aria-label="Favorita" />}
                      <span className="flex-1">{l.name}</span>
                      <span className="text-xs text-muted">{l.pending}/{l.items}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </Card>
            <PantryHistory />
          </div>
          <div>{current != null ? <ListDetail key={current} id={current} onSelect={setSelected} /> : <CardHint>Genera una lista desde el plan o elige una.</CardHint>}</div>
        </div>
      )}
    </div>
  );
}
