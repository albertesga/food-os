import { useMemo } from 'react';
import type { PlateFormat } from '@/lib/meals';
import { mediaSite, type PlateBit, type RecipePhoto } from '@/lib/recipes';
import { PlateIllustration, type PlateItem } from '@/features/meal-builder/plate/PlateIllustration';
import { cn } from '@/lib/utils';

/** Foto real si la hay; si no, el plato dibujado con sus ingredientes (marcado como ilustración). */
export function RecipeImage({ photo, plate, format, className, showCredit = false, eager = false, thumb = false }: {
  photo: RecipePhoto | null; plate: PlateBit[]; format: PlateFormat; className?: string; showCredit?: boolean; eager?: boolean;
  /** Miniatura: la etiqueta «Ilustración» solo va en el texto alternativo. */
  thumb?: boolean;
}) {
  const items: PlateItem[] = useMemo(
    () => plate.map((b, i) => ({ key: `${i}`, foodId: `${b.name}:${i}`, name: b.name, role: b.role, grams: b.grams })),
    [plate],
  );
  if (!photo) {
    return (
      <figure className={cn('relative flex items-center justify-center overflow-hidden bg-[#dfe9dc]', className)}>
        <div className="h-[92%] max-w-full"><PlateIllustration items={items} format={format} /></div>
        {!thumb && <figcaption className="absolute bottom-2 left-2 rounded-full bg-card/90 px-2 py-0.5 text-[10px] text-muted">Ilustración</figcaption>}
      </figure>
    );
  }
  return (
    <figure className={cn('relative overflow-hidden bg-line', className)}>
      <img src={`/recipe-photos/${photo.file}`} alt={photo.title} loading={eager ? 'eager' : 'lazy'} className="size-full object-cover" />
      {showCredit ? (
        <figcaption className="absolute inset-x-0 bottom-0 bg-ink/65 px-3 py-1.5 text-[11px] text-white">
          Foto orientativa: {photo.author} · {photo.license} · {mediaSite(photo.sourceUrl)}
        </figcaption>
      ) : (
        <figcaption className="sr-only">Foto de {photo.author}, licencia {photo.license}</figcaption>
      )}
    </figure>
  );
}
