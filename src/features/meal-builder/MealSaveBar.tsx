import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Copy, ImagePlus, Save, Star, Trash2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { errorMessage } from '@/lib/ipc';
import { mealApi, mk, type MealDetail, type MealDraft } from '@/lib/meals';
import { cn } from '@/lib/utils';
import { shrinkImage } from './image';
import { useBuilder } from './store';
import { usePlanner } from '@/features/planner/store';
import { plannerApi, plk } from '@/lib/planner';

function TagInput({ tags, onChange }: { tags: string[]; onChange: (t: string[]) => void }) {
  const [text, setText] = useState('');
  const add = () => {
    const t = text.trim().toLowerCase();
    if (t && !tags.includes(t)) onChange([...tags, t]);
    setText('');
  };
  return (
    <div className="flex flex-wrap items-center gap-1.5 rounded-xl border border-line bg-card px-2 py-1.5">
      {tags.map((t) => (
        <span key={t} className="flex items-center gap-1 rounded-full bg-brand-soft px-2 py-0.5 text-xs text-brand">
          {t}
          <button type="button" aria-label={`Quitar etiqueta ${t}`} onClick={() => onChange(tags.filter((x) => x !== t))}><X className="size-3" /></button>
        </span>
      ))}
      <input
        aria-label="Nueva etiqueta"
        placeholder="Añadir etiqueta…"
        className="min-w-24 flex-1 bg-transparent text-sm outline-none"
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ',') { e.preventDefault(); add(); } }}
        onBlur={add}
      />
    </div>
  );
}

/** Nombre, guardar (nueva comida o nueva versión) y detalles: notas, preparación, etiquetas, imagen, favorito, duplicar. */
export function MealSaveBar({ draft }: { draft: MealDraft }) {
  const qc = useQueryClient();
  const s = useBuilder();
  const [open, setOpen] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const saved = s.saved;
  const detail = useQuery({ queryKey: mk.meal(saved?.id ?? 0, null), queryFn: () => mealApi.get(saved!.id), enabled: !!saved });

  const done = (m: MealDetail, text: string) => {
    s.markSaved(m);
    qc.setQueryData(mk.meal(m.id, null), m);
    void qc.invalidateQueries({ queryKey: mk.all, predicate: (q) => q.queryKey[1] !== 'evaluate' && q.queryKey[1] !== 'meal' });
    setMsg(text);
  };
  const save = useMutation({
    mutationFn: (asNew: boolean) =>
      mealApi.save({ mealId: asNew ? null : saved?.id ?? null, name: s.name, draft, notes: s.notes || null, instructions: s.instructions || null, tags: s.tags }),
    onSuccess: async (m) => {
      done(m, m.version.versionNo > 1 ? `Guardada la versión ${m.version.versionNo}. Las anteriores se conservan.` : 'Comida guardada.');
      // Comida nueva pedida desde una franja del planificador: se asigna a esa franja.
      const pending = usePlanner.getState().pendingAssign;
      if (pending && m.version.versionNo === 1) {
        try {
          await plannerApi.add({ date: pending.date, slotPosition: pending.slotPosition, mealId: m.id });
          usePlanner.getState().set({ pendingAssign: null });
          void qc.invalidateQueries({ queryKey: plk.all });
          setMsg(`Comida guardada y asignada a ${pending.slotName} del ${pending.date}.`);
        } catch (e) {
          setMsg(`Comida guardada, pero no se pudo asignar al plan: ${errorMessage(e)}`);
        }
      }
    },
  });
  const details = useMutation({
    mutationFn: async () => {
      const id = saved!.id;
      await mealApi.rename(id, s.name);
      await mealApi.setTags(id, s.tags);
      return mealApi.updateDetails(id, s.notes || null, s.instructions || null);
    },
    onSuccess: (m) => done(m, 'Detalles guardados (sin crear versión nueva).'),
  });
  const fav = useMutation({
    mutationFn: (v: boolean) => mealApi.setFavorite(saved!.id, v),
    onSuccess: () => void qc.invalidateQueries({ queryKey: mk.all }),
  });
  const dup = useMutation({
    mutationFn: () => mealApi.duplicate(saved!.id),
    onSuccess: (m) => {
      s.setMeta({ name: m.name });
      done(m, `Duplicada como «${m.name}». Ahora editas la copia.`);
    },
  });
  const image = useMutation({
    mutationFn: (url: string | null) => mealApi.setImage(saved!.id, url),
    onSuccess: () => void qc.invalidateQueries({ queryKey: mk.all }),
  });
  const err = save.error ?? details.error ?? dup.error ?? image.error ?? fav.error;
  const canSave = s.items.length > 0 && s.name.trim().length > 0;

  return (
    <div className="border-b border-line bg-card/70 px-6 py-3">
      <div className="flex items-center gap-2">
        <input
          aria-label="Nombre de la comida"
          placeholder="Nombre del plato…"
          className="h-10 min-w-0 flex-1 rounded-xl border border-transparent bg-transparent px-2 text-lg font-semibold hover:border-line focus:border-brand focus:outline-none"
          value={s.name}
          maxLength={120}
          onChange={(e) => s.setMeta({ name: e.target.value })}
        />
        {saved && <span className="text-xs text-muted">v{saved.versionNo}</span>}
        {saved && (
          <button
            type="button"
            aria-label={detail.data?.favorite ? 'Quitar de favoritas' : 'Marcar como favorita'}
            aria-pressed={!!detail.data?.favorite}
            onClick={() => fav.mutate(!detail.data?.favorite)}
            className="flex size-9 items-center justify-center rounded-full hover:bg-brand-soft"
          >
            <Star className={cn('size-4', detail.data?.favorite ? 'fill-accent text-accent' : 'text-muted')} />
          </button>
        )}
        <Button variant="outline" size="sm" onClick={() => setOpen((o) => !o)} aria-expanded={open}>Detalles</Button>
        {saved && <Button variant="outline" size="sm" onClick={() => dup.mutate()} disabled={dup.isPending}><Copy /> Duplicar</Button>}
        {saved && <Button variant="outline" size="sm" disabled={!canSave || save.isPending} onClick={() => save.mutate(true)}>Guardar como nueva</Button>}
        <Button size="sm" disabled={!canSave || save.isPending} onClick={() => save.mutate(false)}>
          <Save /> {saved ? 'Guardar versión' : 'Guardar comida'}
        </Button>
      </div>
      {!s.name.trim() && s.items.length > 0 && <p className="mt-1 px-2 text-xs text-muted">Pon un nombre para poder guardar.</p>}
      {err && <p role="alert" className="mt-1 px-2 text-xs text-danger">{errorMessage(err)}</p>}
      {msg && !err && <p role="status" className="mt-1 px-2 text-xs text-brand">{msg}</p>}
      {open && (
        <div className="mt-3 grid gap-3 rounded-2xl border border-line bg-card p-4 md:grid-cols-2">
          <label className="flex flex-col gap-1 text-xs font-medium">
            Notas
            <textarea className="min-h-20 rounded-xl border border-line p-2 text-sm font-normal" value={s.notes} onChange={(e) => s.setMeta({ notes: e.target.value })} />
          </label>
          <label className="flex flex-col gap-1 text-xs font-medium">
            Preparación
            <textarea className="min-h-20 rounded-xl border border-line p-2 text-sm font-normal" value={s.instructions} onChange={(e) => s.setMeta({ instructions: e.target.value })} />
          </label>
          <div className="flex flex-col gap-1 text-xs font-medium">
            Etiquetas
            <TagInput tags={s.tags} onChange={(tags) => s.setMeta({ tags })} />
          </div>
          <div className="flex flex-col gap-1 text-xs font-medium">
            Imagen
            {saved ? (
              <div className="flex items-center gap-2">
                {detail.data?.image && <img src={detail.data.image} alt={`Foto de ${s.name}`} className="size-14 rounded-lg object-cover" />}
                <label className="flex cursor-pointer items-center gap-1.5 rounded-full border border-line px-3 py-1.5 text-xs font-normal hover:bg-brand-soft">
                  <ImagePlus className="size-4" /> {detail.data?.image ? 'Cambiar' : 'Añadir imagen'}
                  <input
                    type="file"
                    accept="image/jpeg,image/png,image/webp"
                    className="sr-only"
                    onChange={async (e) => {
                      const f = e.target.files?.[0];
                      if (f) image.mutate(await shrinkImage(f));
                      e.target.value = '';
                    }}
                  />
                </label>
                {detail.data?.image && <Button size="sm" variant="ghost" onClick={() => image.mutate(null)}><Trash2 /> Quitar</Button>}
              </div>
            ) : (
              <p className="text-xs font-normal text-muted">Guarda la comida para añadir una imagen.</p>
            )}
          </div>
          {saved && (
            <div className="flex justify-end md:col-span-2">
              <Button size="sm" variant="outline" disabled={!s.name.trim() || details.isPending} onClick={() => details.mutate()}>Guardar detalles</Button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
