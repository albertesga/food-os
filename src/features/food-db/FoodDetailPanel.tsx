import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { AlertTriangle, Copy, ExternalLink, Link2, Pencil, Star, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardTitle } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import {
  basisLabel, CONFIDENCE, fmt, foodApi, KINDS, PREP_STATES, SOURCE_TYPES, VALUE_STATUS, type FoodDetail, type NutrientRow,
} from '@/lib/foodDb';
import { fk } from './queries';
import { CustomFoodForm } from './CustomFoodForm';
import { portionLabelEs } from '@/lib/portionLabel';

const GROUPS: { id: NutrientRow['group']; label: string }[] = [
  { id: 'energy', label: 'Energía' },
  { id: 'macro', label: 'Macronutrientes' },
  { id: 'carbohydrate', label: 'Carbohidratos' },
  { id: 'fat', label: 'Grasas' },
  { id: 'other', label: 'Otros' },
  { id: 'mineral', label: 'Minerales' },
  { id: 'vitamin', label: 'Vitaminas' },
];

export function FoodDetailPanel({ id, onClose, onOpen }: { id: string; onClose: () => void; onOpen: (id: string) => void }) {
  const qc = useQueryClient();
  const food = useQuery({ queryKey: fk.food(id), queryFn: () => foodApi.get(id) });
  const [editing, setEditing] = useState(false);
  const refresh = () => qc.invalidateQueries({ queryKey: fk.all });
  const fav = useMutation({ mutationFn: (v: boolean) => foodApi.setFavorite(id, v), onSuccess: refresh });
  const dup = useMutation({ mutationFn: () => foodApi.duplicate(id), onSuccess: (d) => { void refresh(); onOpen(d.id); } });

  if (food.error) return <Notice tone="danger">{errorMessage(food.error)}</Notice>;
  const f = food.data;
  if (!f) return null;
  if (editing) {
    return (
      <CustomFoodForm
        title={`Corregir «${f.name}»`}
        intro="Se creará una versión nueva vinculada a este registro. El original no cambia y queda marcado como sustituido."
        initial={f}
        onCancel={() => setEditing(false)}
        onSubmit={(input) => foodApi.correct(id, input)}
        onSaved={(d) => { setEditing(false); void refresh(); onOpen(d.id); }}
      />
    );
  }
  const hasValues = f.kind !== 'concept';
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-start gap-3">
        <div className="flex-1">
          <h2 className="text-xl font-semibold tracking-tight">{f.name}</h2>
          {f.nameOriginal && <p className="mt-0.5 text-xs text-muted">Nombre original en la fuente: {f.nameOriginal}</p>}
          <p className="mt-1 flex flex-wrap gap-2 text-sm text-muted">
            <span className="rounded-full bg-brand-soft px-2 text-brand">{PREP_STATES[f.preparationState]}</span>
            <span>{KINDS[f.kind]}</span>
            {f.brand && <span>· {f.brand}</span>}
            {f.foodGroup && <span>· {f.foodGroup}</span>}
          </p>
        </div>
        <Button size="icon" variant="ghost" aria-label="Cerrar" onClick={onClose}><X /></Button>
      </div>

      {f.verificationStatus === 'unverified' && (
        <Notice tone="warn">Datos colaborativos, no verificados de forma independiente.</Notice>
      )}
      {f.supersededBy && (
        <Notice tone="warn">
          Este registro está sustituido por <button type="button" className="underline" onClick={() => onOpen(f.supersededBy!.id)}>{f.supersededBy.name}</button>. Se conserva como histórico.
        </Notice>
      )}
      {f.derivedFrom && (
        <Notice>Derivado de <button type="button" className="underline" onClick={() => onOpen(f.derivedFrom!.id)}>{f.derivedFrom.name}</button>.</Notice>
      )}

      {hasValues && (
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" size="sm" onClick={() => fav.mutate(!f.favorite)}>
            <Star className={f.favorite ? 'fill-accent text-accent' : ''} /> {f.favorite ? 'Quitar de favoritos' : 'Marcar favorito'}
          </Button>
          <Button variant="outline" size="sm" onClick={() => dup.mutate()}><Copy /> Duplicar</Button>
          <Button variant="outline" size="sm" onClick={() => setEditing(true)}><Pencil /> Corregir</Button>
        </div>
      )}
      {(fav.error || dup.error) && <Notice tone="danger">{errorMessage(fav.error ?? dup.error)}</Notice>}

      {hasValues ? <NutrientTable f={f} /> : <Notice>Alimento del catálogo: no tiene valores propios. Vincula un registro con datos desde su ficha.</Notice>}
      {hasValues && <ConceptLink f={f} />}
      {f.portions.length > 0 && (
        <Card>
          <CardTitle>Porciones</CardTitle>
          <ul className="mt-2 text-sm">{f.portions.map((p, i) => <li key={i} title={p.label}>{portionLabelEs(p.label)} = {fmt(p.gramWeight)} g</li>)}</ul>
        </Card>
      )}
      <Provenance f={f} />
    </div>
  );
}

function NutrientTable({ f }: { f: FoodDetail }) {
  const [all, setAll] = useState(false);
  const rows = all ? f.nutrients : f.nutrients.filter((n) => n.value !== null || n.status !== null || ['energy', 'macro', 'carbohydrate', 'fat'].includes(n.group));
  return (
    <Card>
      <div className="flex items-baseline justify-between">
        <CardTitle>Composición {basisLabel(f.basis)} de porción comestible</CardTitle>
        <button type="button" className="text-xs text-brand underline" onClick={() => setAll(!all)}>{all ? 'Ver menos' : 'Ver todos los nutrientes'}</button>
      </div>
      <p className="mt-1 text-xs text-muted">«Sin dato» significa que la fuente no lo informa: no es cero.</p>
      {GROUPS.map((g) => {
        const list = rows.filter((n) => n.group === g.id);
        if (!list.length) return null;
        return (
          <table key={g.id} className="mt-3 w-full text-sm">
            <caption className="text-left text-xs font-semibold uppercase tracking-wide text-muted">{g.label}</caption>
            <tbody>
              {list.map((n) => (
                <tr key={n.code} className="border-b border-line/60 last:border-0" title={n.derivation ?? undefined}>
                  <td className="py-1.5">{n.name}</td>
                  <td className="py-1.5 text-right tabular-nums">
                    {n.value !== null ? `${fmt(n.value, 2)} ${n.unit}` : n.status && n.status !== 'not_available' ? VALUE_STATUS[n.status] : <span className="text-muted">Sin dato</span>}
                  </td>
                  <td className="w-28 py-1.5 pl-3 text-right text-xs text-muted">{n.status === 'calculated' ? 'Calculado' : n.status === 'label' ? 'Etiqueta' : ''}</td>
                </tr>
              ))}
            </tbody>
          </table>
        );
      })}
    </Card>
  );
}

function ConceptLink({ f }: { f: FoodDetail }) {
  const qc = useQueryClient();
  const concepts = useQuery({ queryKey: qk.foods, queryFn: api.listFoods });
  const link = useMutation({
    mutationFn: (conceptId: string | null) => foodApi.linkConcept(f.id, conceptId),
    onSuccess: () => qc.invalidateQueries({ queryKey: fk.all }),
  });
  return (
    <Card>
      <CardTitle className="flex items-center gap-2"><Link2 className="size-4" /> Alimento del catálogo</CardTitle>
      <p className="mt-1 text-xs text-muted">El vínculo lo decides tú: nunca se hace automáticamente por nombre parecido.</p>
      <select
        aria-label="Vincular a un alimento del catálogo"
        className="mt-2 h-10 w-full rounded-xl border border-line bg-card px-2 text-sm"
        value={f.concept?.id ?? ''}
        onChange={(e) => link.mutate(e.target.value || null)}
      >
        <option value="">Sin vincular</option>
        {concepts.data?.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
      </select>
      {link.error && <Notice tone="danger" className="mt-2">{errorMessage(link.error)}</Notice>}
    </Card>
  );
}

function Provenance({ f }: { f: FoodDetail }) {
  const s = f.source;
  return (
    <Card>
      <CardTitle>Procedencia</CardTitle>
      <dl className="mt-2 grid grid-cols-[10rem_1fr] gap-x-3 gap-y-1 text-sm">
        <dt className="text-muted">Fuente</dt><dd>{s.name} <span className="text-muted">({SOURCE_TYPES[s.sourceType]})</span></dd>
        {f.sourceFoodId && (<><dt className="text-muted">ID en la fuente</dt><dd>{f.sourceFoodId}</dd></>)}
        {f.originalName && f.originalName !== f.name && (<><dt className="text-muted">Nombre original</dt><dd>{f.originalName}</dd></>)}
        <dt className="text-muted">Obtenido</dt><dd>{f.obtainedAt?.slice(0, 10) ?? '—'}</dd>
        <dt className="text-muted">Actualizado en la fuente</dt><dd>{f.sourceUpdatedAt ?? '—'}</dd>
        <dt className="text-muted">Verificación</dt><dd>{f.verificationStatus === 'unverified' ? <span className="flex items-center gap-1 text-warn"><AlertTriangle className="size-3.5" /> No verificado</span> : f.verificationStatus === 'official' ? 'Fuente oficial' : f.verificationStatus === 'user_entered' ? 'Introducido por ti' : '—'}</dd>
        <dt className="text-muted">Calidad / confianza</dt><dd>{f.quality ?? '—'} / {f.confidence ? CONFIDENCE[f.confidence] : '—'}</dd>
        <dt className="text-muted">Licencia</dt>
        <dd>{s.licenseUrl ? <a className="inline-flex items-center gap-1 underline" href={s.licenseUrl} target="_blank" rel="noreferrer">{s.license} <ExternalLink className="size-3" /></a> : s.license}</dd>
        <dt className="text-muted">Atribución</dt><dd>{s.attribution}</dd>
        {f.barcodes.length > 0 && (<><dt className="text-muted">Código de barras</dt><dd>{f.barcodes.join(', ')}</dd></>)}
        {f.aliases.length > 0 && (<><dt className="text-muted">Alias</dt><dd>{f.aliases.join(', ')}</dd></>)}
        {f.notes && (<><dt className="text-muted">Notas</dt><dd>{f.notes}</dd></>)}
      </dl>
    </Card>
  );
}
