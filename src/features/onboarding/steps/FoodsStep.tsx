import { useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Search, ShieldAlert } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { CATEGORIES, PREFERENCES } from '@/lib/labels';
import type { FoodView, PreferenceLevel } from '@/lib/types';
import { filterFoods } from '@/lib/foods';
import { cn } from '@/lib/utils';
import { StepLayout } from '../StepLayout';
import type { StepProps } from '../useStep';

export function FoodsStep({ next, back, editing }: StepProps) {
  const qc = useQueryClient();
  const foods = useQuery({ queryKey: qk.foods, queryFn: api.listFoods });
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<string | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const visible = useMemo(() => filterFoods(foods.data ?? [], query, category), [foods.data, query, category]);
  const apply = useMutation({
    mutationFn: ({ ids, level }: { ids: string[]; level: PreferenceLevel }) => api.setFoodPreferences(ids, level),
    onSuccess: (data) => {
      qc.setQueryData(qk.foods, data);
      void qc.invalidateQueries({ queryKey: qk.state });
      setSelected(new Set());
      setError(null);
    },
    onError: (e) => setError(errorMessage(e)),
  });
  const toggle = (id: string) => setSelected((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  const counts = useMemo(() => {
    const c: Record<string, number> = {};
    for (const f of foods.data ?? []) if (f.preference === 'love' || f.preference === 'like') c[f.preference] = (c[f.preference] ?? 0) + 1;
    return c;
  }, [foods.data]);

  return (
    <StepLayout
      title="¿Qué alimentos te gustan?"
      subtitle="Selecciona uno o varios y valóralos. Puedes buscar y filtrar por categoría."
      onBack={back}
      onSubmit={() => void next()}
      submitLabel={editing ? 'Hecho' : 'Siguiente'}
      error={error}
    >
      <div className="sticky top-0 z-10 -mx-2 flex flex-col gap-3 bg-paper/95 px-2 pb-3 backdrop-blur">
        <div className="relative">
          <Search className="pointer-events-none absolute left-3.5 top-1/2 size-4 -translate-y-1/2 text-muted" />
          <Input aria-label="Buscar alimentos" className="pl-10" placeholder="Buscar: arroz, platano, salmón…" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
        <div className="flex gap-2 overflow-x-auto pb-1" role="tablist" aria-label="Categorías">
          <CatChip active={category === null} onClick={() => setCategory(null)}>Todas</CatChip>
          {Object.entries(CATEGORIES).map(([k, c]) => (
            <CatChip key={k} active={category === k} onClick={() => setCategory(k)}>{c.emoji} {c.label}</CatChip>
          ))}
        </div>
        <Card className="flex flex-wrap items-center gap-2 p-3" aria-label="Acciones de valoración">
          <span className="mr-2 text-sm">{selected.size ? <strong>{selected.size} seleccionados</strong> : <span className="text-muted">Selecciona alimentos para valorarlos</span>}</span>
          {(Object.keys(PREFERENCES) as PreferenceLevel[]).map((l) => (
            <Button key={l} size="sm" variant="outline" disabled={!selected.size || apply.isPending} onClick={() => apply.mutate({ ids: [...selected], level: l })}>
              <span aria-hidden>{PREFERENCES[l].emoji}</span> {PREFERENCES[l].label}
            </Button>
          ))}
          <div className="flex-1" />
          <Button size="sm" variant="ghost" onClick={() => setSelected(new Set(visible.map((f) => f.id)))}>Seleccionar visibles</Button>
          {selected.size > 0 && <Button size="sm" variant="ghost" onClick={() => setSelected(new Set())}>Limpiar</Button>}
        </Card>
        <p className="text-xs text-muted">😍 {counts.love ?? 0} · 🙂 {counts.like ?? 0}. Las imágenes son emojis del sistema.</p>
      </div>

      {foods.error && <Notice tone="danger">{errorMessage(foods.error)}</Notice>}
      <ul className="grid grid-cols-3 gap-3 lg:grid-cols-4 2xl:grid-cols-6" aria-label="Alimentos">
        {visible.map((f) => <FoodCard key={f.id} food={f} selected={selected.has(f.id)} onToggle={() => toggle(f.id)} />)}
      </ul>
      {foods.data && visible.length === 0 && <p className="text-muted">No hay alimentos que coincidan.</p>}
    </StepLayout>
  );
}

function CatChip({ active, onClick, children }: { active: boolean; onClick: () => void; children: React.ReactNode }) {
  return (
    <button type="button" role="tab" aria-selected={active} onClick={onClick}
      className={cn('h-9 shrink-0 rounded-full border px-3.5 text-sm cursor-pointer', active ? 'border-brand bg-brand text-white' : 'border-line bg-card hover:border-brand/40')}>
      {children}
    </button>
  );
}

function FoodCard({ food, selected, onToggle }: { food: FoodView; selected: boolean; onToggle: () => void }) {
  const pref = PREFERENCES[food.preference];
  const allergy = food.status.blocks.find((b) => b.kind === 'allergy');
  const other = food.status.blocks.find((b) => b.kind !== 'allergy');
  return (
    <li>
      <button
        type="button"
        role="checkbox"
        aria-checked={selected}
        aria-label={food.name}
        onClick={onToggle}
        className={cn(
          'relative flex h-full w-full flex-col items-center gap-2 rounded-2xl border bg-card p-4 text-center transition-all cursor-pointer',
          selected ? 'border-brand ring-2 ring-brand/20' : 'border-line hover:-translate-y-0.5 hover:border-brand/40',
          allergy && 'border-danger/40 bg-danger-soft/40',
          !allergy && other && 'opacity-60',
        )}
      >
        <span className="text-5xl leading-none" aria-hidden>{food.emoji}</span>
        <span className="text-sm font-medium">{food.name}</span>
        {food.preference !== 'neutral' && <span className={cn('rounded-full px-2 py-0.5 text-[11px]', pref.className)}>{pref.emoji} {pref.label}</span>}
        {allergy && <span className="flex items-center gap-1 text-[11px] font-medium text-danger"><ShieldAlert className="size-3" />{allergy.message}</span>}
        {!allergy && other && other.kind === 'pattern' && <span className="text-[11px] text-muted">{other.message}</span>}
        {food.status.warnings.map((w) => <span key={w.message} className="text-[11px] text-warn">⚠ {w.message}</span>)}
      </button>
    </li>
  );
}
