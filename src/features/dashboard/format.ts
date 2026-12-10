import type { Total, TotalStatus } from '@/lib/engine';
import { fmt } from '@/lib/utils';

/** Texto de un total calculado por el backend. Sin dato nunca se muestra como 0. */
export function totalText(t: Pick<Total, 'value' | 'status'> | null | undefined, unit: string, digits = 0): string {
  if (!t || t.value == null || t.status === 'missing' || t.status === 'trace') return t?.status === 'trace' ? 'Trazas' : 'Sin dato';
  const v = `${fmt(t.value, digits)} ${unit}`;
  return t.status === 'partial' ? `≥ ${v} (parcial)` : v;
}

export function isPartial(s: TotalStatus): boolean {
  return s !== 'complete' && s !== 'empty';
}

export function todayIso(d = new Date()): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}
