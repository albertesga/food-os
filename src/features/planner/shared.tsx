import { cn } from '@/lib/utils';
import { fmt } from '@/lib/foodDb';
import { ROLES } from '@/lib/meals';
import { METRIC_ORDER, PLAN_METRICS, STATE_LABEL, type AllocationRow, type AllocationState, type EntryValues } from '@/lib/planner';

const STATE_CLASS: Record<AllocationState, string> = {
  under: 'bg-warn-soft text-warn',
  ok: 'bg-brand-soft text-brand',
  over: 'bg-danger-soft text-danger',
  no_target: 'text-muted',
  unknown: 'text-muted',
};

export function StateBadge({ state }: { state: AllocationState }) {
  return <span className={cn('whitespace-nowrap rounded-full px-2 py-0.5 text-[11px] font-medium', STATE_CLASS[state])}>{STATE_LABEL[state]}</span>;
}

/** kcal · P · HC · G · fibra de una entrada (valores ya calculados por el backend). */
export function EntryMacros({ values }: { values: EntryValues }) {
  const v = (k: number) => values.metrics[k];
  const show = (k: number, unit: string) => {
    const t = v(k);
    if (t?.value == null) return 's/d';
    return `${fmt(t.value, 0)}${unit}${t.status === 'partial' ? '*' : ''}`;
  };
  return (
    <p className="text-[11px] tabular-nums text-muted">
      {show(0, ' kcal')} · P {show(1, ' g')} · HC {show(2, ' g')} · G {show(3, ' g')} · Fibra {show(4, ' g')}
    </p>
  );
}

/** Composición por rol culinario, medida en peso comestible (no superficie del plato). */
export function Composition({ values }: { values: EntryValues }) {
  const groups = values.composition.filter((g) => g.grams > 0);
  if (groups.length === 0) return null;
  return (
    <p className="text-[11px] text-muted" title="Peso comestible (g), tal como se pesó">
      {groups.map((g) => `${ROLES[g.role]} ${fmt(g.grams, 0)} g`).join(' · ')}
    </p>
  );
}

export function AllocationTable({ rows, compact = false }: { rows: AllocationRow[]; compact?: boolean }) {
  return (
    <table className="w-full text-xs">
      <thead>
        <tr className="text-left text-muted">
          <th className="py-1 pr-3 font-medium">Nutriente</th>
          <th className="py-1 pl-3 text-right font-medium">Planificado</th>
          <th className="py-1 pl-3 text-right font-medium">Objetivo</th>
          {!compact && <th className="py-1 pl-3 text-right font-medium">Diferencia</th>}
          <th className="py-1 pl-3 text-right font-medium">Estado</th>
        </tr>
      </thead>
      <tbody>
        {METRIC_ORDER.map((m, k) => {
          const r = rows[k];
          if (!r) return null;
          const u = PLAN_METRICS[m].unit;
          return (
            <tr key={m} className="border-t border-line/60">
              <td className="py-1">{PLAN_METRICS[m].label}</td>
              <td className="py-1 text-right tabular-nums">
                {r.planned.value == null ? 's/d' : `${fmt(r.planned.value, 0)} ${u}`}
                {r.partial && <span title="Faltan datos de algún alimento: valor parcial"> *</span>}
                {r.servings != null && <span className="text-muted"> ({fmt(r.servings, 1)} rac.)</span>}
              </td>
              <td className="py-1 text-right tabular-nums">
                {r.target == null ? '—' : `${fmt(r.target, 0)} ${u}`}
                {r.target != null && r.baseTarget != null && r.target !== r.baseTarget && <span className="text-muted" title="Ajustado por una regla tuya"> ✎</span>}
              </td>
              {!compact && (
                <td className="py-1 text-right tabular-nums">
                  {r.delta == null ? '—' : `${r.delta > 0 ? '+' : ''}${fmt(r.delta, 0)} ${u}`}
                  {r.pct != null && <span className="text-muted"> ({fmt(r.pct, 0)} %)</span>}
                </td>
              )}
              <td className="py-1 text-right"><StateBadge state={r.state} /></td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
