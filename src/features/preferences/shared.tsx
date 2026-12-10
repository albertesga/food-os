import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { ShieldAlert, ShieldCheck, Home, PackageX } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Chip } from '@/components/ui/choice';
import { errorMessage } from '@/lib/ipc';
import { ALLERGENS, PREFERENCES } from '@/lib/labels';
import { AVAILABILITY, ORIGINS, pk, prefApi, type Verdict } from '@/lib/preferences';
import type { Allergen, Origin } from '@/lib/types';
import { cn } from '@/lib/utils';

/** Insignias del veredicto: bloqueos estrictos primero, después preferencia y disponibilidad. */
export function VerdictBadges({ v, compact = false }: { v: Verdict; compact?: boolean }) {
  const pref = PREFERENCES[v.level];
  return (
    <span className="flex flex-wrap items-center gap-1">
      {v.blocks.map((b) => (
        <span key={b.message} className={cn('inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium', b.kind === 'allergy' || b.kind === 'unverified_data' ? 'bg-danger-soft text-danger' : 'bg-ink/10 text-ink')}>
          <ShieldAlert className="size-3" aria-hidden />
          {compact ? b.message.split(':')[0] : b.message}
        </span>
      ))}
      {v.level !== 'neutral' && <span className={cn('rounded-full px-2 py-0.5 text-[11px]', pref.className)}>{pref.emoji} {pref.label}</span>}
      {v.inPantry && <span className="inline-flex items-center gap-1 rounded-full bg-brand-soft px-2 py-0.5 text-[11px] text-brand"><Home className="size-3" aria-hidden />En la despensa</span>}
      {v.availability && !v.inPantry && (
        <span className={cn('inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px]', v.availability === 'unavailable' ? 'bg-warn-soft text-warn' : 'bg-paper text-muted')}>
          {v.availability === 'unavailable' && <PackageX className="size-3" aria-hidden />}
          {AVAILABILITY[v.availability].short}
        </span>
      )}
      {v.dataStatus === 'reviewed' && !compact && <span className="inline-flex items-center gap-1 rounded-full bg-paper px-2 py-0.5 text-[11px] text-muted"><ShieldCheck className="size-3" aria-hidden />Alérgenos revisados</span>}
      {v.warnings.map((w) => <span key={w.message} className="text-[11px] text-warn">⚠ {w.message}</span>)}
    </span>
  );
}

/**
 * Revisión de alérgenos y origen de uno o varios registros (decisión de Tito, opción A). La
 * propuesta prerrellenada sale del concepto vinculado y del grupo de la fuente; el usuario confirma.
 */
export function ReviewPanel({ foodIds, onDone }: { foodIds: string[]; onDone: () => void }) {
  const qc = useQueryClient();
  const first = foodIds[0];
  const hint = useQuery({ queryKey: pk.hint(first), queryFn: () => prefApi.reviewHint(first), enabled: !!first });
  const [origin, setOrigin] = useState<Origin | ''>('');
  const [allergens, setAllergens] = useState<Set<Allergen>>(new Set());
  const save = useMutation({
    mutationFn: () => prefApi.review(foodIds, origin as Origin, [...allergens]),
    onSuccess: () => { void qc.invalidateQueries({ queryKey: pk.all }); onDone(); },
  });
  const toggle = (a: Allergen) => setAllergens((s) => { const n = new Set(s); if (n.has(a)) n.delete(a); else n.add(a); return n; });
  return (
    <section aria-label="Revisar alérgenos" className="space-y-3 rounded-2xl border border-line bg-card p-4">
      <h3 className="text-sm font-semibold">Revisar alérgenos y origen ({foodIds.length} {foodIds.length === 1 ? 'alimento' : 'alimentos'})</h3>
      <p className="text-xs text-muted">Compruébalo en el envase o la etiqueta. Lo que confirmes se aplica a tus alergias y a tu patrón dietético.</p>
      {hint.data && hint.data.reasons.length > 0 && (
        <div className="rounded-xl bg-paper p-3 text-xs">
          <p className="font-medium">Propuesta (no se aplica sola):</p>
          <ul className="list-disc pl-4 text-muted">{hint.data.reasons.map((r) => <li key={r}>{r}</li>)}</ul>
          <Button size="sm" variant="outline" className="mt-2" onClick={() => { setOrigin(hint.data.origin ?? ''); setAllergens(new Set(hint.data.allergens)); }}>Usar propuesta</Button>
        </div>
      )}
      <label className="flex flex-col gap-1 text-xs text-muted">
        Origen
        <select aria-label="Origen" className="h-9 rounded-lg border border-line bg-card px-2 text-sm text-ink" value={origin} onChange={(e) => setOrigin(e.target.value as Origin | '')}>
          <option value="">Elige…</option>
          {(Object.keys(ORIGINS) as Origin[]).map((o) => <option key={o} value={o}>{ORIGINS[o]}</option>)}
        </select>
      </label>
      <div className="flex flex-wrap gap-1.5" aria-label="Alérgenos que contiene">
        {(Object.keys(ALLERGENS) as Allergen[]).map((a) => (
          <Chip key={a} selected={allergens.has(a)} onClick={() => toggle(a)} className="h-8 px-3 text-xs">{ALLERGENS[a].emoji} {ALLERGENS[a].label}</Chip>
        ))}
      </div>
      <div className="flex gap-2">
        <Button size="sm" disabled={!origin || save.isPending} onClick={() => save.mutate()}>Confirmar revisión</Button>
        <Button size="sm" variant="ghost" onClick={onDone}>Cancelar</Button>
      </div>
      {!origin && <p className="text-[11px] text-muted">Indica el origen. Si no contiene ningún alérgeno, deja todos sin marcar.</p>}
      {save.error && <p role="alert" className="text-xs text-danger">{errorMessage(save.error)}</p>}
    </section>
  );
}
