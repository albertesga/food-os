// «Optimizar esta comida» (Fase 6): el optimizador en Rust devuelve una PROPUESTA con antes/después
// calculados por el motor. Nada cambia en el constructor hasta que el usuario pulsa «Aplicar».
import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, Wand2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { errorMessage } from '@/lib/ipc';
import { CHANGE, genApi, type OptimizationPreview, type OptimizeAction } from '@/lib/generator';
import type { MealDraft } from '@/lib/meals';
import { pk, prefApi } from '@/lib/preferences';
import { fmt, loadFoods, numbersOf, NUMBER_ROWS } from '@/features/generator/format';
import { Conflicts, StatusBadge } from '@/features/generator/shared';
import { useBuilder } from './store';

type Kind = OptimizeAction['kind'];
const ACTIONS: { kind: Kind; label: string; needs?: 'position' | 'replace' | 'macros'; value?: string }[] = [
  { kind: 'rebalance', label: 'Optimizar las cantidades restantes' },
  { kind: 'increase_protein', label: 'Aumentar proteína', value: 'Proteína objetivo (g/ración, opcional)' },
  { kind: 'reduce_energy', label: 'Reducir energía', value: 'Energía objetivo (kcal/ración, opcional)' },
  { kind: 'add_fiber', label: 'Añadir fibra', value: 'Fibra objetivo (g/ración, opcional)' },
  { kind: 'set_macros', label: 'Cambiar el reparto de macros', needs: 'macros' },
  { kind: 'reduce', label: 'Reducir un ingrediente', needs: 'position', value: 'Gramos menos (opcional)' },
  { kind: 'increase', label: 'Aumentar un ingrediente', needs: 'position', value: 'Gramos más (opcional)' },
  { kind: 'replace', label: 'Sustituir un ingrediente', needs: 'replace' },
];

export function OptimizePanel({ draft, onClose }: { draft: MealDraft; onClose: () => void }) {
  const qc = useQueryClient();
  const s = useBuilder();
  const [kind, setKind] = useState<Kind>('rebalance');
  const [position, setPosition] = useState(() => Math.max(0, draft.ingredients.findIndex((i) => !i.locked && i.quantity.unit === 'g')));
  const [value, setValue] = useState('');
  const [macros, setMacros] = useState({ p: 30, c: 40, f: 30 });
  const [text, setText] = useState('');
  const [replacement, setReplacement] = useState<string | null>(null);
  const [extra, setExtra] = useState<string[]>([]);
  const def = ACTIONS.find((a) => a.kind === kind)!;
  const search = useQuery({
    queryKey: pk.search({ text, opt: true }),
    queryFn: () => prefApi.search({ text, limit: 8, blocked: 'hide', rank: true }),
    enabled: text.trim().length >= 2,
  });
  const run = useMutation({
    mutationFn: () => {
      const action: OptimizeAction =
        kind === 'reduce' || kind === 'increase' ? { kind, position }
        : kind === 'replace' ? { kind, position, foodId: replacement ?? '' }
        : kind === 'set_macros' ? { kind, proteinPct: macros.p, carbohydratePct: macros.c, fatPct: macros.f }
        : { kind } as OptimizeAction;
      const v = Number(value.replace(',', '.'));
      return genApi.optimize({ draft, action, value: value && v > 0 ? v : null, extraFoodIds: extra });
    },
  });
  const p: OptimizationPreview | undefined = run.data;
  const names = new Map(s.items.map((i) => [i.food.id, i.food.name]));
  const adjustable = draft.ingredients.map((i, k) => ({ i, k })).filter(({ i }) => !i.locked && i.quantity.unit === 'g');

  async function apply() {
    if (!p?.proposed) return;
    const foods = await loadFoods(qc, p.proposed.ingredients.map((i) => i.foodId).filter((id) => !names.has(id)));
    s.applyProposal(p.proposed, foods);
    onClose();
  }

  const before = numbersOf(p?.before);
  const after = numbersOf(p?.after);
  return (
    <div role="dialog" aria-modal="true" aria-label="Optimizar esta comida" className="fixed inset-0 z-40 flex items-start justify-center overflow-y-auto bg-ink/30 p-6">
      <div className="w-full max-w-3xl rounded-2xl border border-line bg-card p-5 shadow-xl">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-base font-semibold"><Wand2 className="size-4 text-brand" /> Optimizar esta comida</h2>
          <button type="button" aria-label="Cerrar" onClick={onClose} className="rounded-full p-1 hover:bg-brand-soft"><X className="size-4" /></button>
        </div>
        <p className="mt-1 text-xs text-muted">Los ingredientes bloqueados no cambian. Verás una vista previa antes de aplicar nada; las cantidades salen del optimizador y los valores del motor de cálculo.</p>
        <div className="mt-4 grid gap-4 md:grid-cols-2">
          <fieldset className="space-y-1">
            <legend className="mb-1 text-sm font-medium">Acción</legend>
            {ACTIONS.map((a) => (
              <label key={a.kind} className="flex items-center gap-2 text-sm">
                <input type="radio" name="opt-action" checked={kind === a.kind} onChange={() => { setKind(a.kind); run.reset(); }} />
                {a.label}
              </label>
            ))}
          </fieldset>
          <div className="space-y-3 text-sm">
            {(def.needs === 'position' || def.needs === 'replace') && (
              <label className="flex flex-col gap-1">
                Ingrediente
                <select aria-label="Ingrediente a cambiar" className="h-9 rounded-lg border border-line bg-card px-2" value={position} onChange={(e) => setPosition(Number(e.target.value))}>
                  {adjustable.map(({ i, k }) => <option key={k} value={k}>{names.get(i.foodId) ?? i.foodId}</option>)}
                </select>
                {adjustable.length === 0 && <span className="text-xs text-warn">No hay ingredientes desbloqueados medidos en gramos.</span>}
              </label>
            )}
            {(def.needs === 'replace' || kind === 'add_fiber') && (
              <div className="flex flex-col gap-1">
                <label htmlFor="opt-search">{def.needs === 'replace' ? 'Sustituto' : 'Alimentos que puede añadir (opcional)'}</label>
                <input id="opt-search" className="h-9 rounded-lg border border-line px-2" placeholder="Buscar alimento…" value={text} onChange={(e) => setText(e.target.value)} />
                <ul className="max-h-40 overflow-y-auto">
                  {(search.data?.items ?? []).map((f) => {
                    const chosen = def.needs === 'replace' ? replacement === f.id : extra.includes(f.id);
                    return (
                      <li key={f.id}>
                        <button
                          type="button"
                          aria-pressed={chosen}
                          className={`w-full rounded px-2 py-1 text-left text-xs ${chosen ? 'bg-brand-soft font-semibold text-brand' : 'hover:bg-brand-soft/60'}`}
                          onClick={() => (def.needs === 'replace' ? setReplacement(f.id) : setExtra((x) => (x.includes(f.id) ? x.filter((y) => y !== f.id) : [...x, f.id].slice(0, 5))))}
                        >
                          {f.name}
                        </button>
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}
            {def.needs === 'macros' && (
              <div className="grid grid-cols-3 gap-2">
                {([['p', 'Proteína %'], ['c', 'Hidratos %'], ['f', 'Grasa %']] as const).map(([k, label]) => (
                  <label key={k} className="flex flex-col gap-1 text-xs">
                    {label}
                    <input type="number" aria-label={label} className="h-9 rounded-lg border border-line px-2" value={macros[k]} onChange={(e) => setMacros((m) => ({ ...m, [k]: Number(e.target.value) }))} />
                  </label>
                ))}
                <p className="col-span-3 text-[11px] text-muted">Deben sumar 100. Los valores iniciales son solo un punto de partida, no una recomendación: no existe un reparto óptimo universal.</p>
              </div>
            )}
            {def.value && (
              <label className="flex flex-col gap-1">
                {def.value}
                <input aria-label={def.value} inputMode="decimal" className="h-9 rounded-lg border border-line px-2" value={value} onChange={(e) => setValue(e.target.value)} />
              </label>
            )}
            <Button onClick={() => run.mutate()} disabled={run.isPending || (def.needs === 'replace' && !replacement)}>
              {run.isPending ? <Loader2 className="animate-spin" /> : <Wand2 />} Calcular propuesta
            </Button>
            {run.error && <p role="alert" className="text-xs text-danger">{errorMessage(run.error)}</p>}
          </div>
        </div>

        {p && (
          <section aria-label="Vista previa" className="mt-5 space-y-3 border-t border-line pt-4">
            <div className="flex items-center gap-2"><h3 className="text-sm font-semibold">Vista previa</h3><StatusBadge status={p.status} /></div>
            <Conflicts items={p.conflicts} />
            {p.proposed && (
              <>
                <table className="w-full text-sm">
                  <thead><tr className="text-left text-xs text-muted"><th>Ingrediente</th><th className="text-right">Antes</th><th className="text-right">Después</th><th className="pl-3">Cambio</th></tr></thead>
                  <tbody>
                    {p.changes.map((c) => (
                      <tr key={c.position} className="border-t border-line/60">
                        <td className="py-1">{c.name}{c.locked && <span className="ml-1 text-xs text-muted">(bloqueado)</span>}</td>
                        <td className="text-right tabular-nums">{c.before == null ? '—' : `${fmt(c.before)} ${c.unit}`}</td>
                        <td className="text-right font-semibold tabular-nums">{fmt(c.after)} {c.unit}</td>
                        <td className="pl-3 text-xs text-muted">{CHANGE[c.kind]}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
                <table className="w-full text-sm">
                  <thead><tr className="text-left text-xs text-muted"><th>Por ración</th><th className="text-right">Antes</th><th className="text-right">Después</th></tr></thead>
                  <tbody>
                    {NUMBER_ROWS.map(([k, label, unit, d]) => (
                      <tr key={k} className="border-t border-line/60">
                        <td className="py-1">{label}</td>
                        <td className="text-right tabular-nums">{fmt(before[k], d)} {before[k] == null ? '' : unit}</td>
                        <td className="text-right font-semibold tabular-nums">{fmt(after[k], d)} {after[k] == null ? '' : unit}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </>
            )}
            {p.notes.length > 0 && <ul className="space-y-0.5 text-[11px] text-muted">{p.notes.map((n, k) => <li key={k}>{n}</li>)}</ul>}
            <div className="flex justify-end gap-2">
              <Button variant="outline" onClick={onClose}>Descartar</Button>
              <Button onClick={() => void apply()} disabled={!p.proposed}>Aplicar</Button>
            </div>
          </section>
        )}
      </div>
    </div>
  );
}
