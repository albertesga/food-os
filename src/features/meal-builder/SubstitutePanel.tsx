import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { fmt } from '@/lib/foodDb';
import { errorMessage } from '@/lib/ipc';
import type { MealDraft } from '@/lib/meals';
import { METRIC_LABELS, pk, prefApi, type Consequence, type ScoreBreakdown, type SubstitutionView } from '@/lib/preferences';
import { cn } from '@/lib/utils';
import { VerdictBadges } from '@/features/preferences/shared';
import { useBuilder, type DraftItem } from './store';

const pct = (v: number | null) => (v == null ? 'sin dato' : `${Math.round(v * 100)} %`);

function signed(v: number | null | undefined, digits: number): string {
  if (v == null) return 'sin dato';
  const r = fmt(Math.abs(v), digits);
  return `${v > 0 ? '+' : v < 0 ? '−' : '±'}${r}`;
}

function Score({ s }: { s: ScoreBreakdown }) {
  return (
    <p className="text-[11px] text-muted">
      Puntuación {pct(s.total)}: similitud nutricional {pct(s.similarity)} · preferencia {pct(s.preference)} · mismo grupo {pct(s.group)} · disponibilidad {pct(s.availability)} · precio {pct(s.price)} · tiempo {pct(s.prepTime)}
    </p>
  );
}

function Deltas({ c, label }: { c: Consequence; label: string }) {
  const m = (k: 'protein' | 'carbohydrate' | 'fat') => `${fmt(c.macroPctBefore[k], 0)} → ${fmt(c.macroPctAfter[k], 0)} %`;
  return (
    <div className="rounded-lg bg-paper px-2 py-1.5">
      <p className="text-[11px] font-medium">{label}: {fmt(c.amount, 0)} {c.unit}</p>
      <p className="text-[11px] tabular-nums text-muted">
        {c.deltas.map((d) => `${METRIC_LABELS[d.metric]?.label ?? d.metric} ${signed(d.diff, d.metric === 'energy_kcal' ? 0 : 1)} ${METRIC_LABELS[d.metric]?.unit ?? ''}`).join(' · ')}
      </p>
      <p className="text-[11px] text-muted">% energía de macros: P {m('protein')} · HC {m('carbohydrate')} · G {m('fat')}</p>
    </div>
  );
}

/**
 * Alternativas para un ingrediente, con consecuencias calculadas por el motor (Rust). Nada cambia
 * hasta que el usuario elige una alternativa y una cantidad.
 */
export function SubstitutePanel({ item, draft, position, onClose }: { item: DraftItem; draft: MealDraft; position: number; onClose: () => void }) {
  const qc = useQueryClient();
  const replace = useBuilder((s) => s.replace);
  const key = { draft, position };
  const q = useQuery({ queryKey: pk.subs(key), queryFn: () => prefApi.substitutions(draft, position), staleTime: 0 });

  function apply(a: SubstitutionView, c: Consequence) {
    replace(item.key, {
      id: a.food.id, name: a.food.name, preparationState: a.food.preparationState, basis: a.food.basis,
      category: a.food.category, foodGroup: a.food.foodGroup, sourceName: a.food.sourceName,
    }, { amount: c.amount, unit: c.unit, measuredAs: 'edible' });
    void prefApi.recordEvent('food_replaced', item.food.id, a.food.id).catch(() => {});
    void qc.invalidateQueries({ queryKey: pk.all });
    onClose();
  }

  return (
    <section aria-label={`Alternativas a ${item.food.name}`} className="mt-3 space-y-2 rounded-xl border border-line bg-card p-2">
      <div className="flex items-center gap-2">
        <h4 className="flex-1 text-xs font-semibold">Alternativas permitidas</h4>
        <button type="button" aria-label="Cerrar alternativas" onClick={onClose} className="text-muted"><X className="size-4" /></button>
      </div>
      <p className="text-[11px] text-muted">
        Ordenadas por perfil nutricional por 100 g (nunca por el nombre), tus preferencias, grupo y disponibilidad. Las diferencias son por ración y las calcula el motor. «Misma cantidad» usa la cantidad pesada del original en el estado del registro sustituto.
      </p>
      {q.isLoading && <p className="flex items-center gap-2 text-xs text-muted"><Loader2 className="size-3.5 animate-spin" /> Buscando…</p>}
      {q.error && <p role="alert" className="text-xs text-danger">{errorMessage(q.error)}</p>}
      {q.data && q.data.originalProfile == null && <p className="text-xs text-muted">Este registro no tiene energía, proteína, HC o grasa: no se puede comparar.</p>}
      {q.data && q.data.originalProfile != null && q.data.alternatives.length === 0 && (
        <p className="text-xs text-muted">No hay alternativas permitidas y comparables. Si tienes alergias o patrón, revisa alérgenos de más alimentos en Preferencias.</p>
      )}
      <ul className="space-y-2">
        {q.data?.alternatives.map((a) => (
          <li key={a.food.id} className={cn('space-y-1 rounded-lg border border-line p-2')}>
            <div className="flex items-start gap-2">
              <div className="min-w-0 flex-1">
                <p className="truncate text-sm font-medium" title={a.food.name}>{a.food.name}</p>
                <p className="text-[11px] text-muted">{a.food.sourceName} · {fmt(a.profile.energyKcal, 0)} kcal · P {fmt(a.profile.protein)} · HC {fmt(a.profile.carbohydrate)} · G {fmt(a.profile.fat)} g /100</p>
                <VerdictBadges v={a.verdict} compact />
              </div>
            </div>
            <Score s={a.score} />
            <Deltas c={a.sameAmount} label="Misma cantidad" />
            {a.equalEnergy && <Deltas c={a.equalEnergy} label="Misma energía" />}
            <div className="flex flex-wrap gap-1.5">
              <Button size="sm" variant="outline" onClick={() => apply(a, a.sameAmount)}>Usar con {fmt(a.sameAmount.amount, 0)} {a.sameAmount.unit}</Button>
              {a.equalEnergy && <Button size="sm" variant="outline" onClick={() => apply(a, a.equalEnergy!)}>Usar con {fmt(a.equalEnergy.amount, 0)} {a.equalEnergy.unit} (misma energía)</Button>}
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
}
