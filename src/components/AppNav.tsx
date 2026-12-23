import { BookOpen, CalendarDays, LayoutGrid, ShoppingBasket, Sun, TrendingUp } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import type { View } from '@/lib/nav';
import { cn } from '@/lib/utils';

const ITEMS: { view: View; label: string; icon: LucideIcon }[] = [
  { view: 'home', label: 'Hoy', icon: Sun },
  { view: 'recipes', label: 'Recetas', icon: BookOpen },
  { view: 'week', label: 'Semana', icon: CalendarDays },
  { view: 'list', label: 'Compra', icon: ShoppingBasket },
  { view: 'progress', label: 'Progreso', icon: TrendingUp },
];
const MORE = { view: 'more' as View, label: 'Más', icon: LayoutGrid };
const MAIN = new Set<View>([...ITEMS.map((i) => i.view), 'more']);

/** Barra lateral con los cinco destinos y «Más». Las herramientas marcan «Más» como activa. */
export function AppNav({ current, onSelect }: { current: View; onSelect: (v: View) => void }) {
  const active = MAIN.has(current) ? current : 'more';
  const button = ({ view, label, icon: Icon }: (typeof ITEMS)[number]) => (
    <button
      key={view}
      type="button"
      aria-current={active === view ? 'page' : undefined}
      onClick={() => onSelect(view)}
      className={cn('group flex w-full cursor-pointer flex-col items-center gap-1 text-[11px] font-medium', active === view ? 'text-brand' : 'text-muted hover:text-ink')}
    >
      <span className={cn('flex h-9 w-14 items-center justify-center rounded-full transition-colors', active === view ? 'bg-brand text-white' : 'group-hover:bg-brand-soft')}>
        <Icon className="size-5" aria-hidden />
      </span>
      {label}
    </button>
  );
  return (
    <nav aria-label="Navegación principal" className="flex w-22 shrink-0 flex-col items-center gap-4 border-r border-line bg-card px-2 py-5">
      <p className="mb-2 text-center font-display text-[15px] leading-[0.9] font-extrabold tracking-tight" aria-label="FOOD OS">FOOD<br /><span className="text-accent">OS</span></p>
      {ITEMS.map(button)}
      <div className="mt-auto w-full">{button(MORE)}</div>
    </nav>
  );
}
