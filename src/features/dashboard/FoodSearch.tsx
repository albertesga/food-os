import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Search } from 'lucide-react';
import { Input } from '@/components/ui/input';
import { foodApi, type FoodSummary } from '@/lib/foodDb';
import { fmt } from '@/lib/utils';

/** Buscador de alimentos de la base (Fase 2). Devuelve el alimento elegido. */
export function FoodSearch({ onPick, label = 'Buscar alimento' }: { onPick: (f: FoodSummary) => void; label?: string }) {
  const [text, setText] = useState('');
  const q = useQuery({
    queryKey: ['tracking', 'food-search', text],
    queryFn: () => foodApi.search({ text, limit: 8 }),
    enabled: text.trim().length >= 2,
  });
  return (
    <div className="flex flex-col gap-1">
      <label className="relative">
        <span className="sr-only">{label}</span>
        <Search className="absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" />
        <Input className="pl-9" placeholder={label} value={text} onChange={(e) => setText(e.target.value)} />
      </label>
      {q.data && q.data.items.length > 0 && (
        <ul className="max-h-48 overflow-auto rounded-xl border border-line bg-card text-sm">
          {q.data.items.map((f) => (
            <li key={f.id}>
              <button type="button" className="flex w-full justify-between gap-2 px-3 py-1.5 text-left hover:bg-brand-soft" onClick={() => { onPick(f); setText(''); }}>
                <span>{f.name}</span>
                <span className="text-xs text-muted">{f.energyKcal == null ? 's/d' : `${fmt(f.energyKcal)} kcal/100`} · {f.sourceName}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      {q.data && q.data.items.length === 0 && <p className="text-xs text-muted">Sin resultados.</p>}
    </div>
  );
}
