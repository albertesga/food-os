import { BarChart3, BookOpen, CalendarDays, ChefHat, Database, FileText, Heart, Shield, ShoppingBasket, Sparkles, UserRound, UtensilsCrossed } from 'lucide-react';
import type { LucideIcon } from 'lucide-react';
import { cn } from '@/lib/utils';

export type View = 'dashboard' | 'onboarding' | 'foods' | 'meals' | 'recipes' | 'generator' | 'planner' | 'shopping' | 'prep' | 'prefs' | 'reports' | 'data';

type Item = { view: View; label: string; icon: LucideIcon };

/** Grupos por uso: seguimiento diario, cocina, alimentos y cuenta. */
const GROUPS: { name: string; items: Item[] }[] = [
  { name: 'Seguimiento', items: [
    { view: 'dashboard', label: 'Panel', icon: BarChart3 },
    { view: 'planner', label: 'Planificador', icon: CalendarDays },
    { view: 'reports', label: 'Informes', icon: FileText },
  ] },
  { name: 'Cocina', items: [
    { view: 'meals', label: 'Platos', icon: ChefHat },
    { view: 'recipes', label: 'Recetas', icon: BookOpen },
    { view: 'generator', label: 'Generador', icon: Sparkles },
    { view: 'shopping', label: 'Compra', icon: ShoppingBasket },
    { view: 'prep', label: 'Preparación', icon: UtensilsCrossed },
  ] },
  { name: 'Alimentos', items: [
    { view: 'foods', label: 'Alimentos', icon: Database },
    { view: 'prefs', label: 'Preferencias', icon: Heart },
  ] },
  { name: 'Cuenta', items: [
    { view: 'onboarding', label: 'Perfil', icon: UserRound },
    { view: 'data', label: 'Datos', icon: Shield },
  ] },
];

/** Barra superior agrupada: icono + nombre corto, grupo visible para lectores de pantalla. */
export function AppNav({ current, onSelect }: { current: View; onSelect: (v: View) => void }) {
  return (
    <nav aria-label="Navegación principal" className="flex items-center gap-1 overflow-x-auto border-b border-line bg-card/60 px-3 py-1.5 text-sm">
      <span className="mr-2 shrink-0 pl-1 text-sm font-bold tracking-tight">FOOD <span className="text-accent">OS</span></span>
      {GROUPS.map((g, gi) => (
        <div key={g.name} role="group" aria-label={g.name} className={cn('flex items-center gap-0.5', gi > 0 && 'ml-1.5 border-l border-line pl-1.5')}>
          {g.items.map(({ view, label, icon: Icon }) => (
            <button
              key={view}
              type="button"
              aria-current={current === view ? 'page' : undefined}
              onClick={() => onSelect(view)}
              className={cn(
                'flex shrink-0 items-center gap-1.5 rounded-full px-2 py-1.5 transition-colors',
                current === view ? 'bg-brand-soft font-semibold text-brand' : 'text-muted hover:bg-line/50 hover:text-ink',
              )}
            >
              <Icon className="size-4" aria-hidden />
              {label}
            </button>
          ))}
        </div>
      ))}
    </nav>
  );
}
