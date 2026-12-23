import type { MetricRow } from '@/lib/tracking';
import { fmt } from '@/lib/utils';

/** Energía registrada frente al objetivo. El arco se detiene en el 100 %; el texto da el valor real. */
export function EnergyRing({ row }: { row: MetricRow | undefined }) {
  const value = row?.registered.value ?? 0;
  const pct = row?.target ? Math.min(100, Math.max(0, row.pct ?? 0)) : 0;
  const R = 52;
  const len = 2 * Math.PI * R;
  const text = row?.target ? `${fmt(value)} de ${fmt(row.target)} kcal registradas` : `${fmt(value)} kcal registradas`;
  return (
    <div className="relative size-36 shrink-0">
      <svg viewBox="0 0 120 120" role="img" aria-label={text} className="size-full -rotate-90">
        <circle cx="60" cy="60" r={R} fill="none" stroke="var(--color-line)" strokeWidth="11" />
        {pct > 0 && <circle cx="60" cy="60" r={R} fill="none" stroke="var(--color-brand)" strokeWidth="11" strokeLinecap="round" strokeDasharray={`${(pct / 100) * len} ${len}`} />}
      </svg>
      <div aria-hidden className="absolute inset-0 flex flex-col items-center justify-center">
        <span className="font-display text-2xl font-extrabold tabular-nums">{fmt(value)}</span>
        <span className="text-[11px] text-muted">{row?.target ? `de ${fmt(row.target)} kcal` : 'kcal'}</span>
      </div>
    </div>
  );
}

export function MacroBar({ label, row, color }: { label: string; row: MetricRow | undefined; color: string }) {
  const value = row?.registered.value ?? 0;
  const pct = row?.target ? Math.min(100, Math.max(0, row.pct ?? 0)) : 0;
  return (
    <div>
      <div className="flex justify-between text-sm">
        <span>{label}</span>
        <span className="tabular-nums text-muted">{fmt(value)}{row?.target ? ` / ${fmt(row.target)}` : ''} g</span>
      </div>
      <div role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pct)} className="mt-1 h-2 overflow-hidden rounded-full bg-line">
        <div className="h-full rounded-full" style={{ width: `${pct}%`, background: color }} />
      </div>
    </div>
  );
}
