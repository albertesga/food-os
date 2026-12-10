import { cn } from '@/lib/utils';
/** Barra de progreso visual (se recorta al 100 %; el texto muestra el % real). */
export function Progress({ pct, muted, label }: { pct: number | null; muted?: boolean; label: string }) {
  const w = pct == null ? 0 : Math.max(0, Math.min(100, pct));
  return (
    <div role="progressbar" aria-label={label} aria-valuenow={pct == null ? undefined : Math.round(pct)} aria-valuemin={0} aria-valuemax={100} className="h-2 w-full overflow-hidden rounded-full bg-line">
      <div className={cn('h-full rounded-full', muted ? 'bg-muted/50' : pct != null && pct > 100 ? 'bg-accent' : 'bg-brand')} style={{ width: `${w}%` }} />
    </div>
  );
}

export function Badge({ children, tone = 'muted' }: { children: React.ReactNode; tone?: 'muted' | 'brand' | 'warn' | 'accent' }) {
  const cls = { muted: 'bg-line/60 text-muted', brand: 'bg-brand-soft text-brand', warn: 'bg-warn-soft text-warn', accent: 'bg-accent-soft text-accent' }[tone];
  return <span className={cn('rounded-full px-2 py-0.5 text-[11px] font-medium', cls)}>{children}</span>;
}
