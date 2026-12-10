// Componentes compartidos por el generador y «Optimizar esta comida».
import type { Conflict, GenStatus } from '@/lib/generator';
import { STATUS } from '@/lib/generator';
import { cn } from '@/lib/utils';

export function StatusBadge({ status }: { status: GenStatus }) {
  const tone = status === 'optimal' ? 'bg-brand-soft text-brand' : status === 'feasible' ? 'bg-warn-soft text-warn' : 'bg-danger-soft text-danger';
  return <span className={cn('rounded-full px-2.5 py-0.5 text-xs font-semibold', tone)}>{STATUS[status]}</span>;
}

export function Conflicts({ items }: { items: Conflict[] }) {
  if (items.length === 0) return null;
  return (
    <div role="alert" className="rounded-xl bg-danger-soft px-3.5 py-3 text-sm text-danger">
      <p className="font-semibold">Por qué no hay solución</p>
      <ul className="mt-1 list-disc space-y-0.5 pl-5">
        {items.map((c, k) => <li key={k}>{c.message}</li>)}
      </ul>
    </div>
  );
}

