import { useNav, type ToolView } from '@/lib/nav';
import { CalendarCog, ChefHat, ClipboardList, Database, FileText, Heart, LineChart, Shield, ShoppingBasket, Sparkles, UserRound, UtensilsCrossed, type LucideIcon } from 'lucide-react';

interface Tool { view: ToolView; label: string; hint: string; icon: LucideIcon }
const GROUPS: { name: string; tools: Tool[] }[] = [
  { name: 'Tú', tools: [
    { view: 'onboarding', label: 'Perfil y objetivos', hint: 'Peso, meta, calorías, comidas y cocina', icon: UserRound },
    { view: 'prefs', label: 'Gustos y restricciones', hint: 'Lo que te encanta, lo que evitas y la despensa', icon: Heart },
    { view: 'data', label: 'Tus datos', hint: 'Copia de seguridad, importar y borrar', icon: Shield },
  ] },
  { name: 'Crear a tu medida', tools: [
    { view: 'meals', label: 'Constructor de platos', hint: 'Monta un plato ingrediente a ingrediente', icon: ChefHat },
    { view: 'generator', label: 'Generador de comidas', hint: 'Cantidades exactas para un objetivo', icon: Sparkles },
    { view: 'planner', label: 'Planificador avanzado', hint: 'Plantillas, mes, entrenos y variedad', icon: CalendarCog },
    { view: 'shopping', label: 'Compra avanzada', hint: 'Precios, despensa y listas guardadas', icon: ShoppingBasket },
    { view: 'prep', label: 'Cocinar por lotes', hint: 'Prepara varios días de una vez', icon: UtensilsCrossed },
  ] },
  { name: 'Datos y análisis', tools: [
    { view: 'dashboard', label: 'Seguimiento detallado', hint: 'Micronutrientes, historial y medidas', icon: LineChart },
    { view: 'reports', label: 'Informes', hint: 'Resúmenes para guardar o compartir', icon: FileText },
    { view: 'foods', label: 'Base de alimentos', hint: 'Buscar, crear y corregir alimentos', icon: Database },
  ] },
];
const LABELS = Object.fromEntries(GROUPS.flatMap((g) => g.tools.map((t) => [t.view, t.label]))) as Record<ToolView, string>;

export function MorePage() {
  const go = useNav((s) => s.go);
  return (
    <div className="mx-auto max-w-5xl space-y-8 px-8 py-7">
      <header>
        <h1 className="text-4xl font-extrabold">Más</h1>
        <p className="mt-1 text-muted">Herramientas para cuando quieras afinar. Para el día a día no te hacen falta.</p>
      </header>
      {GROUPS.map((g) => (
        <section key={g.name} aria-label={g.name}>
          <h2 className="mb-3 text-xl font-bold">{g.name}</h2>
          <ul className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {g.tools.map(({ view, label, hint, icon: Icon }) => (
              <li key={view}>
                <button type="button" onClick={() => go(view)} className="flex h-full w-full cursor-pointer items-start gap-3 rounded-2xl bg-card p-4 text-left hover:shadow-md">
                  <span className="flex size-10 shrink-0 items-center justify-center rounded-full bg-brand-soft text-brand"><Icon className="size-5" aria-hidden /></span>
                  <span><span className="block font-semibold">{label}</span><span className="block text-sm text-muted">{hint}</span></span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </div>
  );
}

/** Miga de vuelta a «Más» para las herramientas avanzadas. */
export function ToolHeader({ view }: { view: ToolView }) {
  const go = useNav((s) => s.go);
  return (
    <div className="flex shrink-0 items-center gap-2 border-b border-line bg-card px-6 py-2.5 text-sm">
      <button type="button" onClick={() => go('more')} className="flex cursor-pointer items-center gap-1.5 text-brand underline-offset-4 hover:underline"><ClipboardList className="size-4" aria-hidden /> Más</button>
      <span className="text-muted" aria-hidden>/</span>
      <span className="font-semibold">{LABELS[view]}</span>
    </div>
  );
}
