import { Clock, Heart, Play, ShieldAlert } from 'lucide-react';
import { affinityLabel, type RecipeSummary } from '@/lib/recipes';
import { cn, fmt } from '@/lib/utils';
import { useRecipePreference } from './queries';
import { RecipeImage } from './RecipeImage';

export function AffinityBadge({ fit, className }: { fit: RecipeSummary['fit']; className?: string }) {
  const blocked = fit.blocks.length > 0;
  const pct = fit.affinityPct;
  const tone = blocked ? 'bg-danger-soft text-danger' : pct != null && pct >= 60 ? 'bg-brand text-white' : 'bg-line text-ink';
  return (
    <span className={cn('inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-semibold', tone, className)} title="Afinidad estimada por FOOD OS según tus preferencias">
      {blocked && <ShieldAlert className="size-3" aria-hidden />}
      {blocked ? 'No apta' : `Afinidad ${affinityLabel(fit)}`}
    </span>
  );
}

/** Corazón sobre la foto: marca o desmarca la receta como preferida. */
function FavoriteButton({ r }: { r: RecipeSummary }) {
  const mark = useRecipePreference(r.id);
  const on = r.preference === 'favorite';
  return (
    <button
      type="button"
      aria-pressed={on}
      aria-label={on ? `Quitar ${r.name} de preferidas` : `Marcar ${r.name} como preferida`}
      disabled={mark.isPending}
      onClick={() => mark.mutate(on ? null : 'favorite')}
      className="absolute top-2 right-2 flex size-9 cursor-pointer items-center justify-center rounded-full bg-card/90 shadow-sm transition-transform hover:scale-105 motion-reduce:transform-none"
    >
      <Heart className={cn('size-[18px]', mark.isError ? 'text-danger' : on ? 'fill-accent text-accent' : 'text-ink')} aria-hidden />
    </button>
  );
}

/** Tarjeta de receta: foto grande, nombre y los dos datos que ayudan a elegir (tiempo y energía). */
export function RecipeCard({ r, onOpen, className }: { r: RecipeSummary; onOpen: () => void; className?: string }) {
  return (
    <div className={cn('relative', className)}>
      <button
        type="button"
        onClick={onOpen}
        aria-label={`${r.name}, ${r.minutes} min, ${r.fit.blocks.length ? 'no apta' : `afinidad ${affinityLabel(r.fit)}`}`}
        className="group flex w-full cursor-pointer flex-col text-left"
      >
        <span className="relative block w-full overflow-hidden rounded-2xl">
          <RecipeImage photo={r.photo} plate={r.plate} format={r.format} className="aspect-[4/3] w-full transition-transform duration-300 group-hover:scale-[1.03] motion-reduce:transform-none" />
          {r.video && <span className="absolute right-2 bottom-2 flex items-center gap-1 rounded-full bg-ink/75 px-2 py-1 text-[11px] font-medium text-white"><Play className="size-3 fill-current" aria-hidden /> Vídeo</span>}
          {r.fit.blocks.length > 0 && <AffinityBadge fit={r.fit} className="absolute top-2 left-2" />}
        </span>
        <span className="mt-2.5 line-clamp-2 text-[15px] leading-snug font-semibold">{r.name}</span>
        <span className="mt-1 flex items-center gap-1 text-xs text-muted">
          <Clock className="size-3.5" aria-hidden /> {r.minutes} min{r.perServing && ` · ${fmt(r.perServing.energyKcal)} kcal`}
        </span>
      </button>
      <FavoriteButton r={r} />
    </div>
  );
}
