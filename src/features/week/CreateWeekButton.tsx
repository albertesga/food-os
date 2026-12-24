import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Loader2, Sparkles } from 'lucide-react';
import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import { Sheet } from '@/components/ui/sheet';
import { errorMessage } from '@/lib/ipc';
import { recipeApi, rk } from '@/lib/recipes';
import { ReviewPanel } from './ReviewPanel';
import { useCreateWeek, useFoodDataReady } from './queries';

/** Botón principal del recorrido. Si faltan alérgenos por confirmar, abre la revisión antes. */
export function CreateWeekButton({ weeks, label = 'Crear mi semana', onDone }: { weeks?: string[]; label?: string; onDone?: () => void }) {
  const qc = useQueryClient();
  const ready = useFoodDataReady();
  const create = useCreateWeek();
  const reviews = useQuery({ queryKey: rk.reviews, queryFn: recipeApi.reviews, enabled: ready });
  const [reviewing, setReviewing] = useState(false);
  const run = () => create.mutate(weeks, { onSuccess: (created) => { if (created > 0) onDone?.(); } });
  async function click() {
    const list = await qc.fetchQuery({ queryKey: rk.list, queryFn: recipeApi.list, staleTime: 0 });
    const usable = list.some((r) => r.fit.suitable && r.fit.needsReview.length === 0);
    if (!usable && (reviews.data?.length ?? 0) > 0) setReviewing(true);
    else run();
  }
  return (
    <div className="flex flex-col items-start gap-3">
      <Button size="lg" variant="accent" disabled={!ready || create.isPending} onClick={() => void click()}>
        {create.isPending || !ready ? <Loader2 className="animate-spin" /> : <Sparkles />}
        {!ready ? 'Preparando los alimentos…' : create.isPending ? 'Creando tu semana…' : label}
      </Button>
      {create.error && <Notice tone="danger">{errorMessage(create.error)}</Notice>}
      {create.data === 0 && (
        <Notice tone="warn">
          No hay más recetas que encajen con tus restricciones y tu tiempo.
          {(reviews.data?.length ?? 0) > 0 && <Button size="sm" variant="outline" className="mt-2 block" onClick={() => setReviewing(true)}>Confirmar más ingredientes</Button>}
        </Notice>
      )}
      {reviewing && (
        <Sheet label="Confirmar ingredientes" onClose={() => setReviewing(false)} className="flex h-full max-w-3xl flex-col">
          <ReviewPanel onDone={() => { setReviewing(false); run(); }} />
        </Sheet>
      )}
    </div>
  );
}
