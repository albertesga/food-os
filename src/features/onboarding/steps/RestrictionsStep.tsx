import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, Trash2, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { ChoiceCard, Segmented } from '@/components/ui/choice';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { api, qk } from '@/lib/ipc';
import { ALLERGENS, PATTERNS, SEVERITY } from '@/lib/labels';
import type { Allergen, DietaryPattern, FoodView, Intolerance, Restrictions, Severity } from '@/lib/types';
import { cn, normalize } from '@/lib/utils';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

export function RestrictionsStep({ initial, next, back, editing }: StepProps & { initial: Restrictions }) {
  const [r, setR] = useState<Restrictions>(initial);
  const foods = useQuery({ queryKey: qk.foods, queryFn: api.listFoods });
  const qc = useQueryClient();
  const { busy, error, run } = useSaveStep(async () => {
    await qc.invalidateQueries({ queryKey: qk.foods });
    await next();
  });
  const byId = new Map((foods.data ?? []).map((f) => [f.id, f]));

  const toggleAllergen = (a: Allergen) =>
    setR((p) => ({ ...p, allergies: { ...p.allergies, allergens: p.allergies.allergens.includes(a) ? p.allergies.allergens.filter((x) => x !== a) : [...p.allergies.allergens, a] } }));
  const setIntol = (i: number, patch: Partial<Intolerance>) => setR((p) => ({ ...p, intolerances: p.intolerances.map((x, j) => (j === i ? { ...x, ...patch } : x)) }));

  return (
    <StepLayout
      title="Alergias y restricciones"
      subtitle="Separamos lo que no puedes comer de lo que prefieres no comer."
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
      onSubmit={() => void run(() => api.saveRestrictions(r))}
    >
      <Card className="flex flex-col gap-3 border-danger/30">
        <CardTitle>Alergias</CardTitle>
        <Notice tone="danger">
          Una alergia es una <strong>exclusión estricta</strong>: FOOD OS bloqueará cualquier alimento que la contenga y nunca te lo propondrá. Revisa siempre la etiqueta de los productos: pueden contener trazas.
        </Notice>
        <div className="grid grid-cols-2 gap-2 lg:grid-cols-4" role="group" aria-label="Alérgenos">
          {(Object.keys(ALLERGENS) as Allergen[]).map((a) => (
            <ChoiceCard key={a} role="checkbox" selected={r.allergies.allergens.includes(a)} onClick={() => toggleAllergen(a)} emoji={ALLERGENS[a].emoji} title={ALLERGENS[a].label}
              className={r.allergies.allergens.includes(a) ? 'border-danger bg-danger-soft ring-danger/20' : ''} />
          ))}
        </div>
        <p className="text-xs text-muted">Los 14 alérgenos de declaración obligatoria en la UE (Reglamento 1169/2011, anexo II).</p>
        <div className="flex flex-col gap-2">
          <span className="text-sm font-medium">Alergia a un alimento concreto</span>
          <div className="flex flex-wrap gap-2">
            {r.allergies.foodIds.map((id) => (
              <span key={id} className="inline-flex items-center gap-1.5 rounded-full bg-danger-soft px-3 py-1.5 text-sm text-danger">
                {byId.get(id)?.emoji} {byId.get(id)?.name ?? id}
                <button type="button" aria-label={`Quitar alergia a ${byId.get(id)?.name ?? id}`} onClick={() => setR((p) => ({ ...p, allergies: { ...p.allergies, foodIds: p.allergies.foodIds.filter((x) => x !== id) } }))}><X className="size-3.5" /></button>
              </span>
            ))}
          </div>
          <FoodPicker foods={foods.data ?? []} label="Buscar alimento para alergia" onPick={(id) => setR((p) => ({ ...p, allergies: { ...p.allergies, foodIds: p.allergies.foodIds.includes(id) ? p.allergies.foodIds : [...p.allergies.foodIds, id] } }))} />
        </div>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>Intolerancias</CardTitle>
        <CardHint>No se bloquean: te avisamos en los alimentos afectados según la gravedad que indiques.</CardHint>
        {r.intolerances.map((it, i) => (
          <div key={i} className="flex flex-wrap items-center gap-3 rounded-xl bg-paper p-3">
            <select aria-label="Tipo de intolerancia" className="h-10 rounded-xl border border-line bg-card px-3 text-sm"
              value={it.allergen ? `a:${it.allergen}` : it.foodId ? `f:${it.foodId}` : 'label'}
              onChange={(e) => {
                const v = e.target.value;
                if (v.startsWith('a:')) setIntol(i, { allergen: v.slice(2) as Allergen, foodId: null, label: null });
                else if (v.startsWith('f:')) setIntol(i, { allergen: null, foodId: v.slice(2), label: null });
                else setIntol(i, { allergen: null, foodId: null, label: it.label ?? '' });
              }}>
              <optgroup label="Alérgeno / componente">
                {(Object.keys(ALLERGENS) as Allergen[]).map((a) => <option key={a} value={`a:${a}`}>{ALLERGENS[a].label}</option>)}
              </optgroup>
              <optgroup label="Alimento">
                {(foods.data ?? []).map((f) => <option key={f.id} value={`f:${f.id}`}>{f.name}</option>)}
              </optgroup>
              <option value="label">Otra (texto libre)</option>
            </select>
            {!it.allergen && !it.foodId && (
              <Input aria-label="Describe la intolerancia" className="h-10 w-56" placeholder="p. ej. fructosa" value={it.label ?? ''} onChange={(e) => setIntol(i, { label: e.target.value })} />
            )}
            <Segmented<Severity> label="Gravedad" value={it.severity} onChange={(s) => setIntol(i, { severity: s })} options={(Object.keys(SEVERITY) as Severity[]).map((s) => ({ value: s, label: SEVERITY[s] }))} />
            <Button variant="ghost" size="icon" aria-label="Quitar intolerancia" onClick={() => setR((p) => ({ ...p, intolerances: p.intolerances.filter((_, j) => j !== i) }))}><Trash2 /></Button>
          </div>
        ))}
        <Button variant="outline" size="sm" className="self-start" onClick={() => setR((p) => ({ ...p, intolerances: [...p.intolerances, { allergen: 'milk', foodId: null, label: null, severity: 'mild' }] }))}>
          <Plus /> Añadir intolerancia
        </Button>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>Patrón de alimentación</CardTitle>
        <div className="grid grid-cols-2 gap-3 lg:grid-cols-5" role="radiogroup" aria-label="Patrón de alimentación">
          {(Object.keys(PATTERNS) as DietaryPattern[]).map((p) => (
            <ChoiceCard key={p} selected={r.pattern.pattern === p} onClick={() => setR((x) => ({ ...x, pattern: { pattern: p, customLabel: p === 'other' ? x.pattern.customLabel : null } }))} emoji={PATTERNS[p].emoji} title={PATTERNS[p].label} hint={PATTERNS[p].hint} />
          ))}
        </div>
        {r.pattern.pattern === 'other' && (
          <Input aria-label="Describe tu patrón" placeholder="p. ej. flexitariano, sin cerdo…" value={r.pattern.customLabel ?? ''} onChange={(e) => setR((x) => ({ ...x, pattern: { ...x.pattern, customLabel: e.target.value } }))} />
        )}
      </Card>

      <Notice>Los alimentos que simplemente no te gustan se marcan en el siguiente paso. No gustar ≠ alergia.</Notice>
    </StepLayout>
  );
}

export function FoodPicker({ foods, onPick, label }: { foods: FoodView[]; onPick: (id: string) => void; label: string }) {
  const [q, setQ] = useState('');
  const hits = q.trim() ? foods.filter((f) => normalize(f.name).includes(normalize(q))).slice(0, 8) : [];
  return (
    <div className="relative max-w-sm">
      <Input aria-label={label} placeholder="Buscar alimento…" value={q} onChange={(e) => setQ(e.target.value)} />
      {hits.length > 0 && (
        <ul className="absolute z-20 mt-1 w-full overflow-hidden rounded-xl border border-line bg-card shadow-lg" role="listbox">
          {hits.map((f) => (
            <li key={f.id}>
              <button type="button" role="option" aria-selected={false} className={cn('flex w-full items-center gap-2 px-3 py-2 text-left text-sm hover:bg-brand-soft')} onClick={() => { onPick(f.id); setQ(''); }}>
                <span aria-hidden>{f.emoji}</span> {f.name}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
