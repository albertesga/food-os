import { addDays } from '@/lib/planner';
import type { ItemView, ListSummary } from '@/lib/shopping';

/** Lista más reciente (sin archivar) de la semana indicada. */
export function currentList(lists: ListSummary[] | undefined, monday: string): ListSummary | undefined {
  return (lists ?? [])
    .filter((l) => !l.archived && l.scope === 'week' && l.dateFrom != null && l.dateFrom >= monday && l.dateFrom <= addDays(monday, 6))
    .sort((a, b) => b.id - a.id)[0];
}
/** Ya no hace falta comprarlo: marcado, comprado, usado o en casa. */
export function isDone(i: ItemView): boolean {
  return i.checked || i.status !== 'need' || i.remaining.toBuy === 0;
}
