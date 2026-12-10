import { useState } from 'react';
import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { AlertTriangle, Search, Star } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import {
  basisLabel, fmt, foodApi, KINDS, PREP_STATES, type FoodKind, type FoodSummary, type NutritionFilter,
  type PreparationState, type SearchQuery,
} from '@/lib/foodDb';
import { cn } from '@/lib/utils';
import { fk, sourcesQuery } from './queries';

const PAGE = 30;

/** Filtros con su umbral explícito (Reglamento (CE) 1924/2006). No son juicios de salud. */
const TOGGLES: { key: keyof Pick<NutritionFilter, 'highProtein' | 'highFiber' | 'lowSaturatedFat' | 'lowSugars'>; label: string; hint: string }[] = [
  { key: 'highProtein', label: 'Alto en proteínas', hint: '≥ 20 % de la energía de proteínas' },
  { key: 'highFiber', label: 'Alto en fibra', hint: '≥ 6 g/100 g o ≥ 3 g/100 kcal' },
  { key: 'lowSaturatedFat', label: 'Bajo en saturadas', hint: '≤ 1,5 g/100 g (0,75 g/100 ml) y ≤ 10 % de la energía; suma trans si hay dato' },
  { key: 'lowSugars', label: 'Bajo en azúcares', hint: '≤ 5 g/100 g (2,5 g/100 ml)' },
];

function num(v: string): number | null {
  const n = Number(v.replace(',', '.'));
  return v.trim() === '' || !Number.isFinite(n) ? null : n;
}

export function SearchView({ onOpen, favoritesOnly = false, kinds }: { onOpen: (id: string) => void; favoritesOnly?: boolean; kinds?: FoodKind[] }) {
  const [text, setText] = useState('');
  const [state, setState] = useState<PreparationState | ''>('');
  const [sourceId, setSourceId] = useState('');
  const [kind, setKind] = useState<FoodKind | ''>('');
  const [brand, setBrand] = useState('');
  const [favs, setFavs] = useState(favoritesOnly);
  const [toggles, setToggles] = useState<NutritionFilter>({});
  const [eMin, setEMin] = useState('');
  const [eMax, setEMax] = useState('');
  const [cMin, setCMin] = useState('');
  const sources = useQuery(sourcesQuery);

  const query: SearchQuery = {
    text: text.trim() || undefined,
    preparationState: state || null,
    sourceId: sourceId || null,
    kinds: kind ? [kind] : kinds,
    brand: brand.trim() || null,
    favoritesOnly: favs,
    nutrition: { ...toggles, energyMinKcal: num(eMin), energyMaxKcal: num(eMax), carbohydrateMinG: num(cMin) },
    limit: PAGE,
  };
  const results = useInfiniteQuery({
    queryKey: fk.search(query),
    queryFn: ({ pageParam }) => foodApi.search({ ...query, offset: pageParam }),
    initialPageParam: 0,
    getNextPageParam: (last, pages) => (last.hasMore ? pages.length * PAGE : undefined),
    staleTime: 0,
  });
  const items = results.data?.pages.flatMap((p) => p.items) ?? [];

  return (
    <div className="flex flex-col gap-4">
      <div className="relative">
        <Search className="pointer-events-none absolute left-3.5 top-3.5 size-4 text-muted" />
        <Input aria-label="Buscar alimentos" placeholder="Nombre, alias, marca o código de barras" className="pl-10" value={text} onChange={(e) => setText(e.target.value)} />
      </div>
      <div className="flex flex-wrap gap-2 text-sm">
        <select aria-label="Estado de preparación" className="h-9 rounded-xl border border-line bg-card px-2" value={state} onChange={(e) => setState(e.target.value as PreparationState | '')}>
          <option value="">Cualquier estado</option>
          {Object.entries(PREP_STATES).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
        </select>
        <select aria-label="Fuente" className="h-9 rounded-xl border border-line bg-card px-2" value={sourceId} onChange={(e) => setSourceId(e.target.value)}>
          <option value="">Todas las fuentes</option>
          {sources.data?.filter((s) => s.id !== 'foodos-catalog').map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
        </select>
        {!kinds && (
          <select aria-label="Tipo" className="h-9 rounded-xl border border-line bg-card px-2" value={kind} onChange={(e) => setKind(e.target.value as FoodKind | '')}>
            <option value="">Todos los tipos</option>
            {(['generic', 'branded', 'custom', 'concept'] as FoodKind[]).map((k) => <option key={k} value={k}>{KINDS[k]}</option>)}
          </select>
        )}
        <Input aria-label="Marca" placeholder="Marca" className="h-9 w-36" value={brand} onChange={(e) => setBrand(e.target.value)} />
        <label className="flex items-center gap-1.5 px-1"><input type="checkbox" checked={favs} onChange={(e) => setFavs(e.target.checked)} /> Favoritos</label>
      </div>
      <div className="flex flex-wrap items-center gap-2 text-sm">
        {TOGGLES.map((t) => (
          <button
            key={t.key}
            type="button"
            title={t.hint}
            aria-pressed={!!toggles[t.key]}
            onClick={() => setToggles((s) => ({ ...s, [t.key]: !s[t.key] }))}
            className={cn('rounded-full border px-3 py-1.5', toggles[t.key] ? 'border-brand bg-brand-soft text-brand' : 'border-line bg-card')}
          >
            {t.label} <span className="text-xs text-muted">({t.hint})</span>
          </button>
        ))}
        <span className="flex items-center gap-1">kcal/100
          <Input aria-label="Energía mínima (kcal/100)" className="h-9 w-20" inputMode="decimal" value={eMin} onChange={(e) => setEMin(e.target.value)} placeholder="mín" />
          <Input aria-label="Energía máxima (kcal/100)" className="h-9 w-20" inputMode="decimal" value={eMax} onChange={(e) => setEMax(e.target.value)} placeholder="máx" />
        </span>
        <span className="flex items-center gap-1" title="No hay umbral oficial de «alto en carbohidratos»: elige el mínimo. Usa HC disponibles; si no hay, según etiqueta o totales.">HC ≥
          <Input aria-label="Carbohidratos mínimos (g/100)" className="h-9 w-20" inputMode="decimal" value={cMin} onChange={(e) => setCMin(e.target.value)} placeholder="g/100" />
        </span>
      </div>
      <p className="text-xs text-muted">Los filtros aplican umbrales por 100 g o 100 ml. Un alimento sin el dato necesario no cumple el filtro. No califican un alimento de sano o no sano.</p>

      {results.error && <Notice tone="danger">{errorMessage(results.error)}</Notice>}
      {results.isSuccess && items.length === 0 && (
        <Notice>Sin resultados. Si aún no has importado datos, ve a «Importar»: los datasets oficiales de USDA vienen incluidos y se importan sin conexión.</Notice>
      )}
      <ul className="flex flex-col divide-y divide-line rounded-2xl border border-line bg-card" aria-label="Resultados">
        {items.map((f) => <ResultRow key={f.id} f={f} onOpen={onOpen} />)}
      </ul>
      {results.hasNextPage && (
        <Button variant="outline" onClick={() => void results.fetchNextPage()} disabled={results.isFetchingNextPage}>Cargar más</Button>
      )}
    </div>
  );
}

function ResultRow({ f, onOpen }: { f: FoodSummary; onOpen: (id: string) => void }) {
  return (
    <li>
      <button type="button" onClick={() => onOpen(f.id)} className="flex w-full items-start gap-3 px-4 py-3 text-left hover:bg-brand-soft/50">
        <div className="min-w-0 flex-1">
          <p className="flex items-center gap-1.5 font-medium">
            {f.favorite && <Star className="size-3.5 fill-accent text-accent" aria-label="Favorito" />}
            <span className="truncate">{f.name}</span>
          </p>
          <p className="mt-0.5 flex flex-wrap gap-1.5 text-xs text-muted">
            <span className="rounded-full bg-brand-soft px-2 text-brand">{PREP_STATES[f.preparationState]}</span>
            <span>{KINDS[f.kind]}</span>
            {f.brand && <span>· {f.brand}</span>}
            <span>· {f.sourceName}</span>
            {f.verificationStatus === 'unverified' && (
              <span className="flex items-center gap-0.5 text-warn"><AlertTriangle className="size-3" /> no verificado</span>
            )}
            {f.superseded && <span className="text-warn">· sustituido</span>}
          </p>
        </div>
        <div className="grid shrink-0 grid-cols-4 gap-3 text-right text-xs tabular-nums" aria-label={`Valores ${basisLabel(f.basis)}`}>
          <span><span className="block text-muted">kcal</span>{fmt(f.energyKcal, 0)}</span>
          <span><span className="block text-muted">Prot.</span>{fmt(f.protein)}</span>
          <span><span className="block text-muted">HC</span>{fmt(f.carbohydrate)}</span>
          <span><span className="block text-muted">Grasa</span>{fmt(f.fatTotal)}</span>
        </div>
      </button>
    </li>
  );
}
