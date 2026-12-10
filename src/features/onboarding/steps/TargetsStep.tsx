import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Calculator, Plus, Trash2 } from 'lucide-react';
import { MacroDistribution } from '@/components/nutrition/MacroDistribution';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { NumberSlider } from '@/components/ui/number-slider';
import { Slider } from '@/components/ui/slider';
import { api, errorMessage } from '@/lib/ipc';
import { SOURCES } from '@/lib/labels';
import type { DailyTargets, DailyTargetsVersion, MacroProposal, Micronutrient, NutrientValues, TargetMethod } from '@/lib/types';
import { fmt } from '@/lib/utils';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

const EMPTY: NutrientValues = { energyKcal: null, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null };

export function TargetsStep({ initial, next, back, editing }: StepProps & { initial: DailyTargetsVersion | null }) {
  const [v, setV] = useState<NutrientValues>(() => (initial ? pick(initial) : EMPTY));
  const [micros, setMicros] = useState<Micronutrient[]>(initial?.micronutrients ?? []);
  const [method, setMethod] = useState<TargetMethod>(initial?.method ?? 'manual');
  const [estimate, setEstimate] = useState<unknown>(initial?.estimate ?? null);
  const [showEstimate, setShowEstimate] = useState(!initial);
  const { busy, error, setError, run } = useSaveStep(next);
  const set = (k: keyof NutrientValues) => (x: number | null) => {
    setV((p) => ({ ...p, [k]: x }));
    setMethod('manual');
  };
  const fv = (v.fruitG ?? 0) + (v.vegetablesG ?? 0);

  return (
    <StepLayout
      title="Tus objetivos diarios"
      subtitle="Puedes partir de una estimación o escribir tus propios valores. Todo es editable."
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
      onSubmit={() => {
        if (v.energyKcal == null) return setError('Indica un objetivo de energía diaria.');
        const t: DailyTargets = { ...v, micronutrients: micros.filter((m) => m.nutrient.trim()), method, estimate };
        void run(() => api.saveDailyTargets(t));
      }}
      aside={
        <Card className="sticky top-0">
          <CardTitle className="mb-3">Distribución de macros</CardTitle>
          <MacroDistribution proteinG={v.proteinG} carbsG={v.carbsG} fatG={v.fatG} targetKcal={v.energyKcal} />
        </Card>
      }
    >
      <Notice>
        Las cifras de FOOD OS son <strong>estimaciones poblacionales</strong>, no una prescripción médica. Si estás embarazada o en lactancia, tienes una enfermedad o un trastorno de la conducta alimentaria, consulta a un profesional sanitario.
      </Notice>

      {showEstimate ? (
        <EstimatePanel
          onApply={(p, est) => {
            setV((prev) => ({ ...prev, energyKcal: p.energyKcal, proteinG: p.proteinG, carbsG: p.carbsG, fatG: p.fatG, fiberG: p.fiberG }));
            setMethod('estimated');
            setEstimate(est);
            setShowEstimate(false);
          }}
          onClose={() => setShowEstimate(false)}
        />
      ) : (
        <Button variant="outline" className="self-start" onClick={() => setShowEstimate(true)}>
          <Calculator /> Calcular una estimación
        </Button>
      )}

      <Card className="flex flex-col gap-5">
        <div className="flex items-center justify-between">
          <CardTitle>Energía y macronutrientes</CardTitle>
          <span className="rounded-full bg-brand-soft px-2.5 py-1 text-xs text-brand">{method === 'estimated' ? 'Desde estimación' : 'Valores propios'}</span>
        </div>
        <NumberSlider id="energy" label="Energía diaria" unit="kcal" min={500} max={6000} step={10} value={v.energyKcal} onChange={set('energyKcal')} />
        <div className="grid grid-cols-3 gap-6">
          <NumberSlider id="protein" label="Proteína" unit="g" min={0} max={300} value={v.proteinG} onChange={set('proteinG')} optional />
          <NumberSlider id="carbs" label="Hidratos de carbono" unit="g" min={0} max={600} value={v.carbsG} onChange={set('carbsG')} optional />
          <NumberSlider id="fat" label="Grasa" unit="g" min={0} max={250} value={v.fatG} onChange={set('fatG')} optional />
        </div>
        <div className="xl:hidden">
          <MacroDistribution proteinG={v.proteinG} carbsG={v.carbsG} fatG={v.fatG} targetKcal={v.energyKcal} />
        </div>
      </Card>

      <Card className="flex flex-col gap-5">
        <CardTitle>Fibra, verdura y fruta</CardTitle>
        <div className="grid grid-cols-3 gap-6">
          <NumberSlider id="fiber" label="Fibra" unit="g" min={0} max={80} value={v.fiberG} onChange={set('fiberG')} optional hint="EFSA: 25 g/día es adecuado en adultos." />
          <NumberSlider id="vegetables" label="Verdura" unit="g" min={0} max={1000} step={10} value={v.vegetablesG} onChange={set('vegetablesG')} optional />
          <NumberSlider id="fruit" label="Fruta" unit="g" min={0} max={1000} step={10} value={v.fruitG} onChange={set('fruitG')} optional />
        </div>
        <p className="text-sm text-muted">
          OMS: al menos 400 g al día de fruta y verdura combinadas. Ahora: <strong className="text-ink">{fmt(fv)} g</strong>. El reparto entre ambas lo eliges tú.
        </p>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>Micronutrientes (opcional)</CardTitle>
        <CardHint>Añade solo los que quieras vigilar, con la cantidad y unidad que te haya indicado tu profesional o tu fuente.</CardHint>
        {micros.map((m, i) => (
          <div key={i} className="grid grid-cols-[1fr_8rem_6rem_auto] gap-2">
            <Input aria-label="Micronutriente" placeholder="p. ej. Hierro" value={m.nutrient} onChange={(e) => setMicros((l) => l.map((x, j) => (j === i ? { ...x, nutrient: e.target.value } : x)))} />
            <Input aria-label="Cantidad" inputMode="decimal" value={String(m.amount)} onChange={(e) => setMicros((l) => l.map((x, j) => (j === i ? { ...x, amount: Number(e.target.value.replace(',', '.')) || 0 } : x)))} />
            <Input aria-label="Unidad" placeholder="mg" value={m.unit} onChange={(e) => setMicros((l) => l.map((x, j) => (j === i ? { ...x, unit: e.target.value } : x)))} />
            <Button variant="ghost" size="icon" aria-label="Quitar" onClick={() => setMicros((l) => l.filter((_, j) => j !== i))}><Trash2 /></Button>
          </div>
        ))}
        <Button variant="outline" size="sm" className="self-start" onClick={() => setMicros((l) => [...l, { nutrient: '', amount: 0, unit: 'mg' }])}>
          <Plus /> Añadir micronutriente
        </Button>
      </Card>
    </StepLayout>
  );
}

function pick(t: NutrientValues): NutrientValues {
  const { energyKcal, proteinG, carbsG, fatG, fiberG, vegetablesG, fruitG } = t;
  return { energyKcal, proteinG, carbsG, fatG, fiberG, vegetablesG, fruitG };
}

function EstimatePanel({ onApply, onClose }: { onApply: (p: MacroProposal, estimate: unknown) => void; onClose: () => void }) {
  const [adj, setAdj] = useState<number | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const [applyError, setApplyError] = useState<string | null>(null);
  const q = useQuery({ queryKey: ['estimate', adj], queryFn: () => api.estimateEnergy(adj), placeholderData: (p) => p });
  const e = q.data;
  if (q.error) return <Notice tone="warn">{errorMessage(q.error)}</Notice>;
  if (!e) return null;
  const isRange = Math.round(e.energyKcal.low) !== Math.round(e.energyKcal.high);
  const energy = isRange ? (chosen ?? (e.energyKcal.low + e.energyKcal.high) / 2) : e.energyKcal.low;
  const r = (x: { low: number; high: number }) => (isRange ? `${fmt(x.low)}–${fmt(x.high)}` : fmt(x.low));

  return (
    <Card className="flex flex-col gap-4 border-brand/30 bg-brand-soft/40">
      <div className="flex items-start justify-between gap-4">
        <div>
          <span className="rounded-full bg-accent-soft px-2.5 py-1 text-xs font-medium text-accent">Estimación</span>
          <h2 className="mt-2 text-lg font-semibold">{fmt(energy)} kcal/día</h2>
          <p className="text-sm text-muted">{e.method}.</p>
        </div>
        <Button variant="ghost" size="sm" onClick={onClose}>Cerrar</Button>
      </div>
      <dl className="grid grid-cols-3 gap-3 text-sm">
        <div><dt className="text-muted">Metabolismo basal</dt><dd className="font-semibold">{r(e.bmrKcal)} kcal</dd></div>
        <div><dt className="text-muted">Factor de actividad (PAL)</dt><dd className="font-semibold">{fmt(e.pal, 2)}</dd></div>
        <div><dt className="text-muted">Gasto total estimado</dt><dd className="font-semibold">{r(e.tdeeKcal)} kcal</dd></div>
      </dl>
      {!e.sexKnown && (
        <Notice tone="warn">
          Sin el dato de sexo la ecuación da un rango ({r(e.energyKcal)} kcal). Elige tú el punto de partida:
          <Slider className="mt-2" label="Energía elegida dentro del rango" min={Math.round(e.energyKcal.low)} max={Math.round(e.energyKcal.high)} step={10} value={[Math.round(energy)]} onValueChange={([x]) => setChosen(x)} />
        </Notice>
      )}
      {e.adjustment.kind !== 'none' && (
        <div>
          <p className="text-sm font-medium">
            {e.adjustment.kind === 'deficit' ? 'Déficit' : 'Superávit'}: {fmt(e.adjustment.pct)} % <span className="font-normal text-muted">(por defecto {e.adjustment.defaultPct} %, máximo {e.adjustment.maxPct} %; criterio prudente de FOOD OS)</span>
          </p>
          <Slider label="Ajuste por objetivo" min={0} max={e.adjustment.maxPct} step={1} value={[e.adjustment.pct]} onValueChange={([x]) => setAdj(x)} />
        </div>
      )}
      {e.limitedToBmr && <Notice tone="warn">Limitado al metabolismo basal estimado: FOOD OS no propone ingestas por debajo de él.</Notice>}
      <p className="text-xs text-muted">
        Error individual grande: úsalo como punto de partida y ajústalo con la evolución de tu peso en 2–4 semanas. Fuentes: {e.sources.map((s) => SOURCES[s] ?? s).join('; ')}.
      </p>
      {applyError && <Notice tone="danger">{applyError}</Notice>}
      <Button
        className="self-start"
        onClick={async () => {
          try {
            const p = await api.proposeMacros(energy);
            onApply(p, { estimate: e, chosenEnergyKcal: energy, proposal: p });
          } catch (err) {
            setApplyError(errorMessage(err));
          }
        }}
      >
        Usar como punto de partida
      </Button>
      <p className="text-xs text-muted">
        Propondremos proteína según tu entrenamiento y objetivo (1,6 g/kg si entrenas fuerza ≥2 días o tu objetivo principal es ganar músculo o rendimiento; si no, 0,83 g/kg), grasa al 30 % de la energía, el resto en hidratos y 25 g de fibra. Podrás cambiarlo todo.
      </p>
    </Card>
  );
}
