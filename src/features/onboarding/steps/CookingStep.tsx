import { useState } from 'react';
import { Card, CardTitle } from '@/components/ui/card';
import { ChoiceCard, Chip, Segmented } from '@/components/ui/choice';
import { Slider } from '@/components/ui/slider';
import { api } from '@/lib/ipc';
import { EQUIPMENT, METHODS, PREP_TIME } from '@/lib/labels';
import type { CookingMethod, CookingPreferences, Equipment, PrepTime } from '@/lib/types';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

const DEFAULTS: CookingPreferences = {
  maxPrepTime: 'from10_to20', methods: [], batchCooking: 'sometimes', temperature: 'both',
  equipment: [], budget: 'medium', ingredientsPerMeal: 5, repeatMealsOk: true,
};

function toggle<T>(list: T[], v: T): T[] {
  return list.includes(v) ? list.filter((x) => x !== v) : [...list, v];
}

export function CookingStep({ initial, next, back, editing }: StepProps & { initial: CookingPreferences | null }) {
  const [c, setC] = useState<CookingPreferences>(initial ?? DEFAULTS);
  const { busy, error, run } = useSaveStep(next);
  const set = <K extends keyof CookingPreferences>(k: K, v: CookingPreferences[K]) => setC((p) => ({ ...p, [k]: v }));

  return (
    <StepLayout
      title="¿Cómo te gusta cocinar?"
      subtitle="Así los platos se adaptarán a tu tiempo, tu cocina y tu bolsillo."
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
      onSubmit={() => void run(() => api.saveCooking(c))}
    >
      <Card className="flex flex-col gap-3">
        <CardTitle>Tiempo máximo de preparación</CardTitle>
        <div className="grid grid-cols-5 gap-3" role="radiogroup" aria-label="Tiempo máximo de preparación">
          {(Object.keys(PREP_TIME) as PrepTime[]).map((t) => (
            <ChoiceCard key={t} selected={c.maxPrepTime === t} onClick={() => set('maxPrepTime', t)} emoji={PREP_TIME[t].emoji} title={PREP_TIME[t].label} />
          ))}
        </div>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>Métodos de cocción preferidos</CardTitle>
        <div className="flex flex-wrap gap-2">
          {(Object.keys(METHODS) as CookingMethod[]).map((m) => (
            <Chip key={m} selected={c.methods.includes(m)} onClick={() => set('methods', toggle(c.methods, m))}>{METHODS[m]}</Chip>
          ))}
        </div>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>Equipamiento disponible</CardTitle>
        <div className="flex flex-wrap gap-2">
          {(Object.keys(EQUIPMENT) as Equipment[]).map((q) => (
            <Chip key={q} selected={c.equipment.includes(q)} onClick={() => set('equipment', toggle(c.equipment, q))}>{EQUIPMENT[q]}</Chip>
          ))}
        </div>
      </Card>

      <Card className="grid grid-cols-2 gap-6">
        <Row label="Batch cooking">
          <Segmented label="Batch cooking" value={c.batchCooking} onChange={(v) => set('batchCooking', v)} options={[{ value: 'no', label: 'No' }, { value: 'sometimes', label: 'A veces' }, { value: 'yes', label: 'Sí' }]} />
        </Row>
        <Row label="Platos fríos o calientes">
          <Segmented label="Platos fríos o calientes" value={c.temperature} onChange={(v) => set('temperature', v)} options={[{ value: 'cold', label: 'Fríos' }, { value: 'hot', label: 'Calientes' }, { value: 'both', label: 'Ambos' }]} />
        </Row>
        <Row label="Presupuesto">
          <Segmented label="Presupuesto" value={c.budget} onChange={(v) => set('budget', v)} options={[{ value: 'tight', label: 'Ajustado' }, { value: 'medium', label: 'Medio' }, { value: 'flexible', label: 'Flexible' }]} />
        </Row>
        <Row label="¿Te importa repetir comidas?">
          <Segmented label="Repetir comidas" value={c.repeatMealsOk ? 'yes' : 'no'} onChange={(v) => set('repeatMealsOk', v === 'yes')} options={[{ value: 'yes', label: 'Me vale repetir' }, { value: 'no', label: 'Prefiero variar' }]} />
        </Row>
        <div className="col-span-2">
          <p className="text-sm font-medium">Ingredientes por comida: <span className="text-brand">{c.ingredientsPerMeal}</span></p>
          <Slider label="Ingredientes por comida" min={2} max={12} step={1} value={[c.ingredientsPerMeal]} onValueChange={([v]) => set('ingredientsPerMeal', v)} />
        </div>
      </Card>
    </StepLayout>
  );
}

function Row({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="flex flex-col items-start gap-2">
      <span className="text-sm font-medium">{label}</span>
      {children}
    </div>
  );
}
