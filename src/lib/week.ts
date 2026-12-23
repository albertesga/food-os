// Ayudas de presentación de la semana y del día (sin cálculos nutricionales).
import { addDays, isoDate, parseIso, weekStart, type DayView, type EntryView, type SlotDef } from './planner';
import type { CookSession } from '@/features/cook/store';

export function todayIso(): string {
  return isoDate(new Date());
}
export function longDay(s: string): string {
  const t = parseIso(s).toLocaleDateString('es-ES', { weekday: 'long', day: 'numeric', month: 'long' });
  return t.charAt(0).toUpperCase() + t.slice(1);
}
export function weekLabel(monday: string): string {
  const [a, b] = [parseIso(monday), parseIso(addDays(monday, 6))];
  const month = (d: Date) => d.toLocaleDateString('es-ES', { month: 'long' });
  return a.getMonth() === b.getMonth() ? `${a.getDate()} al ${b.getDate()} de ${month(b)}` : `${a.getDate()} de ${month(a)} al ${b.getDate()} de ${month(b)}`;
}
/** Desde el sábado se propone también la semana siguiente. */
export function weeksToPlan(today: string): string[] {
  const monday = weekStart(today);
  return parseIso(today).getDay() % 6 === 0 ? [monday, addDays(monday, 7)] : [monday];
}
export function servingsText(n: number): string {
  return `${n.toLocaleString('es-ES', { maximumFractionDigits: 2 })} ${n === 1 ? 'ración' : 'raciones'}`;
}
/** Próxima comida sin registrar: la primera que no haya pasado hace más de 90 min; si no, la primera pendiente. */
export function nextEntry(day: DayView | undefined, nowHhmm: string): EntryView | null {
  const pending = (day?.entries ?? []).filter((e) => e.status === 'planned');
  const mins = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
  return pending.find((e) => mins(e.timeHhmm) >= mins(nowHhmm) - 90) ?? pending[0] ?? null;
}
/** Franja más cercana a la hora actual, para registrar algo que no estaba en el plan. */
export function nearestSlot(slots: SlotDef[], nowHhmm: string): SlotDef | null {
  const mins = (t: string) => Number(t.slice(0, 2)) * 60 + Number(t.slice(3, 5));
  const now = mins(nowHhmm);
  return slots.reduce<SlotDef | null>((best, s) => (best == null || Math.abs(mins(s.timeHhmm) - now) < Math.abs(mins(best.timeHhmm) - now) ? s : best), null);
}
export function cookSession(e: EntryView): CookSession {
  return { title: e.mealName, servings: e.servings, recipeId: e.recipeId, mealId: e.mealId, versionNo: e.versionNo, entryId: e.id, logged: e.status === 'completed' };
}
export function newSeed(): number {
  return Math.floor(Math.random() * 2 ** 31);
}
