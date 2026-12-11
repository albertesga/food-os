import type { CulinaryRole } from '@/lib/engine';
import { ROLES } from '@/lib/meals';
import type { RecipePhoto, RoleGrams } from '@/lib/recipes';
import { ROLE_COLORS } from '@/features/meal-builder/colors';
import { cn } from '@/lib/utils';

/** Orden fijo de dibujo; condimentos y «otros» no se dibujan. */
const DRAWN: CulinaryRole[] = ['carbohydrate', 'protein', 'legume_mixed', 'vegetable', 'fruit', 'added_fat'];

/**
 * Ilustración del plato: un sector del mismo tamaño por cada rol presente. No representa
 * proporciones ni superficie del plato (instrucciones permanentes): solo qué grupos lleva.
 */
export function RecipeIllustration({ roles, names, className }: { roles: RoleGrams[]; names: string[]; className?: string }) {
  const present = DRAWN.filter((r) => roles.some((g) => g.role === r && g.grams > 0));
  const n = Math.max(present.length, 1);
  const arc = (i: number) => {
    const a0 = (i / n) * 2 * Math.PI - Math.PI / 2;
    const a1 = ((i + 1) / n) * 2 * Math.PI - Math.PI / 2;
    const r = 34;
    const [x0, y0, x1, y1] = [50 + r * Math.cos(a0), 50 + r * Math.sin(a0), 50 + r * Math.cos(a1), 50 + r * Math.sin(a1)];
    return n === 1 ? `M50 16 A34 34 0 1 1 49.99 16 Z` : `M50 50 L${x0} ${y0} A${r} ${r} 0 ${a1 - a0 > Math.PI ? 1 : 0} 1 ${x1} ${y1} Z`;
  };
  const alt = `Ilustración con ${present.map((r) => ROLES[r].toLowerCase()).join(', ')}: ${names.join(', ')}`;
  return (
    <svg viewBox="0 0 100 100" role="img" aria-label={alt} className={cn('bg-[#f4efe6]', className)} preserveAspectRatio="xMidYMid slice">
      <title>{alt}</title>
      <circle cx="50" cy="50" r="42" fill="#fff" stroke="#e4ddd0" strokeWidth="1.5" />
      <circle cx="50" cy="50" r="36" fill="#faf7f1" />
      {present.map((role, i) => (
        <path key={role} d={arc(i)} fill={ROLE_COLORS[role]} opacity={0.85} stroke="#faf7f1" strokeWidth="1.2" />
      ))}
    </svg>
  );
}

export function RecipeImage({ photo, roles, names, className, showCredit = false }: {
  photo: RecipePhoto | null; roles: RoleGrams[]; names: string[]; className?: string; showCredit?: boolean;
}) {
  if (!photo) {
    return (
      <figure className={cn('relative overflow-hidden', className)}>
        <RecipeIllustration roles={roles} names={names} className="size-full" />
        <figcaption className="absolute bottom-1.5 left-2 rounded-full bg-card/85 px-2 py-0.5 text-[10px] text-muted">Ilustración</figcaption>
      </figure>
    );
  }
  return (
    <figure className={cn('relative overflow-hidden', className)}>
      <img src={`/recipe-photos/${photo.file}`} alt={photo.title} loading="lazy" className="size-full object-cover" />
      {showCredit ? (
        <figcaption className="absolute inset-x-0 bottom-0 bg-ink/60 px-2 py-1 text-[10px] text-white">
          Foto: {photo.author} · {photo.license} · Wikimedia Commons
        </figcaption>
      ) : (
        <figcaption className="sr-only">Foto de {photo.author}, licencia {photo.license}</figcaption>
      )}
    </figure>
  );
}
