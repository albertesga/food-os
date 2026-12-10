import { useEffect, useMemo, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { DndContext, DragOverlay, PointerSensor, useDroppable, useSensor, useSensors, type DragEndEvent } from '@dnd-kit/core';
import { BookOpen, ChefHat, Plus, Minus, RotateCcw, Wand2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { foodApi, type FoodSummary } from '@/lib/foodDb';
import { isAppError } from '@/lib/ipc';
import { mealApi, mk, PLATE_FORMATS, ROLES, ROLE_ORDER, type PlateFormat } from '@/lib/meals';
import { pk, prefApi } from '@/lib/preferences';
import { cn } from '@/lib/utils';
import { fk } from '@/features/food-db/queries';
import { FoodLibrary } from './FoodLibrary';
import { IngredientCard } from './IngredientCard';
import { MealSaveBar } from './MealSaveBar';
import { MyMeals } from './MyMeals';
import { NutritionPanel } from './NutritionPanel';
import { OptimizePanel } from './OptimizePanel';
import { PlateIllustration, type PlateItem } from './plate/PlateIllustration';
import { grams, toDraft, useBuilder } from './store';

function useDebounced<T>(value: T, ms: number): T {
  const [v, setV] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setV(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return v;
}

const FORMATS = Object.keys(PLATE_FORMATS) as PlateFormat[];

function PlateDrop({ children }: { children: React.ReactNode }) {
  const { isOver, setNodeRef } = useDroppable({ id: 'plate' });
  return (
    <div ref={setNodeRef} data-testid="plate-drop" className={cn('relative rounded-[2rem] transition', isOver && 'bg-brand-soft/70 ring-2 ring-brand/30')}>
      {children}
    </div>
  );
}

function Builder() {
  const qc = useQueryClient();
  const s = useBuilder();
  const { items: dItems, format, servings, targets, marginPct } = s;
  const draft = useMemo(() => toDraft({ items: dItems, format, servings, targets, marginPct }), [dItems, format, servings, targets, marginPct]);
  const debounced = useDebounced(draft, 120);
  const ev = useQuery({
    queryKey: mk.evaluate(debounced),
    queryFn: () => mealApi.evaluate(debounced),
    enabled: debounced.ingredients.length > 0 || debounced.targets.length > 0,
    placeholderData: (p) => p,
    staleTime: Infinity,
  });
  // Fase 5: estado de preferencias y exclusiones de cada ingrediente (regla única en Rust).
  const ids = useMemo(() => [...new Set(dItems.map((i) => i.food.id))].sort(), [dItems]);
  const verdicts = useQuery({ queryKey: pk.verdicts(ids), queryFn: () => prefApi.verdicts(ids), enabled: ids.length > 0, placeholderData: (p) => p, staleTime: 0 });
  const verdictOf = new Map((verdicts.data ?? []).map((v) => [v.id, v.verdict]));
  const [dragging, setDragging] = useState<FoodSummary | null>(null);
  const [optimizing, setOptimizing] = useState(false);
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 4 } }));

  // Error de un ingrediente (campo `ingredients.N…`): se marca ese ingrediente y se conserva el último resultado.
  const errorAt = new Map<number, string>();
  if (ev.error && isAppError(ev.error)) {
    const m = /^ingredients\.(\d+)/.exec(ev.error.field ?? '');
    if (m) errorAt.set(Number(m[1]), ev.error.message);
  }
  const globalError = ev.error && errorAt.size === 0 ? (isAppError(ev.error) ? ev.error.message : String(ev.error)) : null;
  const result = ev.data && debounced.ingredients.length > 0 ? ev.data : undefined;

  async function add(food: FoodSummary & { verdict?: { allowed: boolean } }) {
    if (food.verdict && !food.verdict.allowed) return;
    let q = grams(100);
    try {
      const d = await qc.fetchQuery({ queryKey: fk.food(food.id), queryFn: () => foodApi.get(food.id) });
      if (d.portions.length > 0) q = { amount: 1, unit: 'portion', portionLabel: d.portions[0].label, measuredAs: 'edible' };
      else if (d.basis === 'per_100ml') q = { amount: 100, unit: 'ml', measuredAs: 'edible' };
    } catch {
      // Sin ficha: 100 g por defecto.
    }
    s.addFood(food, q);
  }

  function onDragEnd(e: DragEndEvent) {
    setDragging(null);
    const food = e.active.data.current?.food as FoodSummary | undefined;
    if (food && e.over?.id === 'plate') void add(food);
  }

  const items: PlateItem[] = s.items.map((i, k) => ({
    key: i.key,
    foodId: i.food.id,
    name: i.food.name,
    role: i.role,
    grams: result?.result.ingredients[k]?.edibleAsWeighed ?? (i.quantity.unit === 'g' || i.quantity.unit === 'ml' ? i.quantity.amount : 100),
  }));
  const groups = [...ROLE_ORDER, null].map((role) => ({ role, entries: s.items.map((it, k) => ({ it, k })).filter(({ it }) => it.role === role) })).filter((g) => g.entries.length);

  return (
    <DndContext sensors={sensors} onDragStart={(e) => setDragging((e.active.data.current?.food as FoodSummary) ?? null)} onDragEnd={onDragEnd} onDragCancel={() => setDragging(null)}>
      <div className="grid h-full min-h-0 grid-cols-[300px_minmax(0,1fr)_380px]">
        <FoodLibrary onAdd={(f) => void add(f)} />
        <main className="flex min-h-0 flex-col overflow-y-auto" aria-label="Plato">
          <MealSaveBar draft={draft} />
          <div className="flex flex-wrap justify-center gap-1.5 px-6 pt-4" role="radiogroup" aria-label="Formato del plato">
            {FORMATS.map((f) => (
              <button
                key={f}
                role="radio"
                aria-checked={s.format === f}
                onClick={() => s.setFormat(f)}
                className={cn('rounded-full border px-3 py-1 text-xs font-medium transition', s.format === f ? 'border-brand bg-brand text-white' : 'border-line bg-card text-muted hover:border-brand/40')}
              >
                {PLATE_FORMATS[f]}
              </button>
            ))}
          </div>
          <div className="px-6 pt-2">
            <PlateDrop>
              <div className="mx-auto aspect-square w-full max-w-[460px]">
                <PlateIllustration items={items} format={s.format} />
              </div>
              {s.items.length === 0 && (
                <p className="pointer-events-none absolute inset-x-0 top-1/2 -translate-y-1/2 text-center text-sm font-medium text-muted">Arrastra alimentos aquí o pulsa «+»</p>
              )}
            </PlateDrop>
            <p className="mx-auto max-w-[460px] text-center text-[11px] text-muted">
              Ilustración orientativa generada con tus ingredientes: el tamaño sigue el peso comestible y no representa % de superficie. Los % están en el panel de composición.
            </p>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 px-6 pt-4">
            <h2 className="text-sm font-semibold">Ingredientes <span className="font-normal text-muted">({s.items.length})</span></h2>
            <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
              Raciones
              <button type="button" aria-label="Menos raciones" className="flex size-7 items-center justify-center rounded-full border border-line" onClick={() => s.setServings(Math.max(1, s.servings - 1))}><Minus className="size-3.5" /></button>
              <span className="w-5 text-center text-sm font-semibold tabular-nums text-ink" aria-label="Raciones">{s.servings}</span>
              <button type="button" aria-label="Más raciones" className="flex size-7 items-center justify-center rounded-full border border-line" onClick={() => s.setServings(Math.min(100, s.servings + 1))}><Plus className="size-3.5" /></button>
              {s.items.length > 0 && (
                <>
                  <Button size="sm" variant="outline" onClick={() => setOptimizing(true)}><Wand2 /> Optimizar esta comida</Button>
                  <Button size="sm" variant="ghost" onClick={() => s.reset()}><RotateCcw /> Empezar de nuevo</Button>
                </>
              )}
            </div>
          </div>
          {globalError && <p role="alert" className="mx-6 mt-2 rounded-lg bg-warn-soft px-3 py-2 text-sm text-warn">{globalError}</p>}
          <div className="space-y-4 px-6 pb-8 pt-3">
            {groups.map((g) => (
              <section key={g.role ?? 'none'} aria-label={g.role ? ROLES[g.role] : ROLES.unclassified}>
                <h3 className="mb-1.5 text-xs font-semibold uppercase tracking-wide text-muted">{g.role ? ROLES[g.role] : ROLES.unclassified}</h3>
                <ul className="grid gap-2 2xl:grid-cols-2">
                  {g.entries.map(({ it, k }) => (
                    <IngredientCard key={it.key} item={it} result={result?.result.ingredients[k]} error={errorAt.get(k)} verdict={verdictOf.get(it.food.id)} draft={draft} position={k} />
                  ))}
                </ul>
              </section>
            ))}
          </div>
        </main>
        <NutritionPanel ev={ev.data && (debounced.ingredients.length > 0 || debounced.targets.length > 0) ? ev.data : undefined} />
      </div>
      {optimizing && <OptimizePanel draft={draft} onClose={() => setOptimizing(false)} />}
      <DragOverlay dropAnimation={null}>
        {dragging && <div className="rounded-xl border border-brand bg-card px-3 py-2 text-sm font-medium shadow-lg">{dragging.name}</div>}
      </DragOverlay>
    </DndContext>
  );
}

export function MealBuilderPage() {
  const [view, setView] = useState<'builder' | 'meals'>('builder');
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex gap-1 border-b border-line bg-card px-4 py-1.5 text-sm" role="tablist" aria-label="Platos">
        <button role="tab" aria-selected={view === 'builder'} onClick={() => setView('builder')} className={cn('flex items-center gap-1.5 rounded-full px-3 py-1', view === 'builder' ? 'bg-brand-soft font-semibold text-brand' : 'text-muted')}>
          <ChefHat className="size-4" /> Constructor
        </button>
        <button role="tab" aria-selected={view === 'meals'} onClick={() => setView('meals')} className={cn('flex items-center gap-1.5 rounded-full px-3 py-1', view === 'meals' ? 'bg-brand-soft font-semibold text-brand' : 'text-muted')}>
          <BookOpen className="size-4" /> Mis comidas
        </button>
      </div>
      <div className="min-h-0 flex-1">
        {view === 'builder' ? <Builder /> : <MyMeals onOpen={() => setView('builder')} />}
      </div>
    </div>
  );
}
