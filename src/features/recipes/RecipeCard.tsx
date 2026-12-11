import { Clock, ShieldAlert } from 'lucide-react';
import { affinityLabel, RECIPE_KINDS, type RecipeSummary } from '@/lib/recipes';
import { cn } from '@/lib/utils';
import { RecipeImage } from './RecipeImage';

export function AffinityBadge({ fit, className }: { fit: RecipeSummary['fit']; className?: string }) {
  const blocked = fit.blocks.length > 0;
  const pct = fit.affinityPct;
  const tone = blocked ? 'bg-danger-soft text-danger' : pct == null ? 'bg-line text-ink' : pct >= 70 ? 'bg-accent text-white' : pct >= 50 ? 'bg-brand text-white' : 'bg-warn-soft text-warn';
  return (
    <span className={cn('inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-semibold', tone, className)} title="Afinidad estimada por FOOD OS según tus preferencias">
      {blocked && <ShieldAlert className="size-3" aria-hidden />}
      {blocked ? 'No apta' : `Afinidad ${affinityLabel(fit)}`}
    </span>
  );
}

const fmt0 = (v: number | null | undefined) => (v == null ? '—' : Math.round(v).toString());

export function RecipeCard({ r, selected, onOpen }: { r: RecipeSummary; selected: boolean; onOpen: () => void }) {
  return (
    <button
      type="button"
      onClick={onOpen}
      aria-pressed={selected}
      aria-label={`${r.name}, ${r.fit.blocks.length ? 'no apta' : `afinidad ${affinityLabel(r.fit)}`}`}
      className={cn('flex flex-col overflow-hidden rounded-2xl border bg-card text-left transition-shadow hover:shadow-md', selected ? 'border-brand ring-2 ring-brand/30' : 'border-line')}
    >
      <RecipeImage photo={r.photo} roles={r.roles} names={r.ingredientNames} className="aspect-[4/3] w-full" />
      <div className="flex flex-1 flex-col gap-1.5 p-3">
        <div className="flex items-center justify-between gap-2 text-[11px] text-muted">
          <span>{RECIPE_KINDS[r.kind]}</span>
          <span className="inline-flex items-center gap-1"><Clock className="size-3" aria-hidden />{r.minutes} min</span>
        </div>
        <h3 className="line-clamp-2 text-sm font-semibold leading-snug">{r.name}</h3>
        <div className="mt-auto flex flex-wrap items-center gap-1.5 pt-1">
          <AffinityBadge fit={r.fit} />
          {r.perServing ? (
            <span className="text-xs text-muted">{fmt0(r.perServing.energyKcal)} kcal · {fmt0(r.perServing.proteinG)} g prot.</span>
          ) : (
            <span className="text-xs text-muted">Sin calcular</span>
          )}
        </div>
        {r.focusUses.length > 0 && <p className="text-[11px] text-brand">Usa {r.focusUses.length} de tus ingredientes</p>}
      </div>
    </button>
  );
}
