import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Pencil } from 'lucide-react';
import { MacroDistribution } from '@/components/nutrition/MacroDistribution';
import { Button } from '@/components/ui/button';
import { Card } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { ACTIVITY, ALLERGENS, EQUIPMENT, GOALS, MEAL_TYPES, METHODS, PATTERNS, PREP_TIME, SEVERITY, WEIGHT_GOAL } from '@/lib/labels';
import type { OnboardingState } from '@/lib/types';
import { fromCm, fromKg } from '@/lib/units';
import { fmt } from '@/lib/utils';
import { STEPS } from '../store';
import { StepLayout } from '../StepLayout';

const stepIndex = (id: (typeof STEPS)[number]['id']) => STEPS.findIndex((s) => s.id === id);

export function SummaryStep({ state, onEdit, back }: { state: OnboardingState; onEdit: (step: number) => void; back?: () => void }) {
  const qc = useQueryClient();
  const foods = useQuery({ queryKey: qk.foods, queryFn: api.listFoods });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const done = !!state.completedAt;
  const { profile: p, goals, targets: t, mealPlan, restrictions: r, cooking: c } = state;
  const all = foods.data ?? [];
  const favorites = all.filter((f) => (f.preference === 'love' || f.preference === 'like') && f.status.allowed);
  const excluded = all.filter((f) => f.preference === 'exclude' || f.preference === 'dislike');
  const allergyBlocked = all.filter((f) => f.status.allergyBlocked);

  return (
    <StepLayout
      title={done ? `Tu configuración${p ? `, ${p.nickname}` : ''}` : 'Revisa tu configuración'}
      subtitle={done ? 'Puedes editar cualquier sección cuando quieras. Los cambios se guardan al momento.' : 'Comprueba que todo está bien. Puedes editar cualquier sección antes de confirmar.'}
      onBack={done ? undefined : back}
      busy={busy}
      error={error}
      submitLabel={done ? 'Listo' : 'Confirmar configuración'}
      onSubmit={async () => {
        if (done) return;
        setBusy(true);
        try {
          await api.complete();
          await qc.invalidateQueries({ queryKey: qk.state });
        } catch (e) {
          setError(errorMessage(e));
        } finally {
          setBusy(false);
        }
      }}
    >
      {done && <Notice>Configuración inicial completada. Ya puedes montar platos en «Platos» o pedir propuestas al «Generador».</Notice>}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Section title="Perfil" onEdit={() => onEdit(stepIndex('profile'))}>
          {p ? (
            <ul className="space-y-1 text-sm">
              <li><strong>{p.nickname}</strong>, {p.ageYears} años</li>
              <li>{fmt(fromCm(p.heightCm, p.lengthUnit))} {p.lengthUnit} · {fmt(fromKg(p.weightKg, p.massUnit), 1)} {p.massUnit}{p.targetWeightKg != null && ` → objetivo ${fmt(fromKg(p.targetWeightKg, p.massUnit), 1)} ${p.massUnit}`}</li>
              <li>Actividad {ACTIVITY[p.activityLevel].label.toLowerCase()} · entrena {p.trainingDaysPerWeek} días/semana{p.strengthTraining ? ' (con fuerza)' : ''}</li>
              <li>Peso: {WEIGHT_GOAL[p.weightGoal].label.toLowerCase()}</li>
            </ul>
          ) : <Missing />}
        </Section>

        <Section title="Objetivos" onEdit={() => onEdit(stepIndex('goals'))}>
          {goals ? (
            <div className="flex flex-wrap gap-2 text-sm">
              <span className="rounded-full bg-brand px-3 py-1 text-white">{GOALS[goals.primary].emoji} {GOALS[goals.primary].label}</span>
              {goals.secondary.map((g) => <span key={g} className="rounded-full bg-brand-soft px-3 py-1">{GOALS[g].label}</span>)}
            </div>
          ) : <Missing />}
        </Section>

        <Section title="Energía y macros diarios" onEdit={() => onEdit(stepIndex('targets'))}>
          {t ? (
            <div className="flex flex-col gap-3">
              <p className="text-3xl font-semibold">{fmt(t.energyKcal)} <span className="text-base font-normal text-muted">kcal/día</span></p>
              <p className="text-xs text-muted">{t.method === 'estimated' ? 'Partiendo de una estimación (no es una prescripción médica).' : 'Valores fijados por ti.'} Versión {state.targetVersions}.</p>
              <MacroDistribution proteinG={t.proteinG} carbsG={t.carbsG} fatG={t.fatG} targetKcal={t.energyKcal} />
              <p className="text-sm">Fibra {fmt(t.fiberG)} g · Verdura {fmt(t.vegetablesG)} g · Fruta {fmt(t.fruitG)} g</p>
              {t.micronutrients.length > 0 && <p className="text-sm">{t.micronutrients.map((m) => `${m.nutrient} ${fmt(m.amount, 1)} ${m.unit}`).join(' · ')}</p>}
            </div>
          ) : <Missing />}
        </Section>

        <Section title={`Comidas (${mealPlan?.meals.length ?? 0})`} onEdit={() => onEdit(stepIndex('meals'))}>
          {mealPlan ? (
            <ol className="flex flex-col gap-2 text-sm">
              {mealPlan.meals.map((m) => (
                <li key={m.position} className="flex items-center gap-3 rounded-xl bg-paper px-3 py-2">
                  <span className="w-12 font-semibold tabular-nums">{m.timeHhmm}</span>
                  <span className="flex-1">{m.name}{m.name !== MEAL_TYPES[m.mealType] && <span className="text-muted"> · {MEAL_TYPES[m.mealType]}</span>}</span>
                  <span className="tabular-nums text-muted">{m.targets.energyKcal != null ? `${fmt(m.targets.energyKcal)} kcal` : 'sin asignar'}</span>
                </li>
              ))}
              {mealPlan.unallocated.energyKcal != null && mealPlan.unallocated.energyKcal > 0 && <li className="text-xs text-muted">Sin asignar: {fmt(mealPlan.unallocated.energyKcal)} kcal</li>}
            </ol>
          ) : <Missing />}
        </Section>

        <Section title="Restricciones" onEdit={() => onEdit(stepIndex('restrictions'))}>
          <ul className="space-y-1 text-sm">
            <li>Patrón: {r.pattern.pattern === 'other' ? r.pattern.customLabel : PATTERNS[r.pattern.pattern].label}</li>
            <li className={r.allergies.allergens.length || r.allergies.foodIds.length ? 'font-medium text-danger' : ''}>
              Alergias: {[...r.allergies.allergens.map((a) => ALLERGENS[a].label), ...r.allergies.foodIds.map((id) => all.find((f) => f.id === id)?.name ?? id)].join(', ') || 'ninguna'}
            </li>
            <li>Intolerancias: {r.intolerances.map((i) => `${i.allergen ? ALLERGENS[i.allergen].label : i.foodId ? all.find((f) => f.id === i.foodId)?.name ?? i.foodId : i.label} (${SEVERITY[i.severity].toLowerCase()})`).join(', ') || 'ninguna'}</li>
            {allergyBlocked.length > 0 && <li className="text-xs text-muted">{allergyBlocked.length} alimentos bloqueados por alergia.</li>}
          </ul>
        </Section>

        <Section title="Alimentos" onEdit={() => onEdit(stepIndex('foods'))}>
          <p className="mb-1 text-xs uppercase tracking-wide text-muted">Favoritos y preferidos ({favorites.length})</p>
          <p className="mb-3 text-2xl leading-relaxed" aria-label="Favoritos y preferidos">{favorites.length ? favorites.map((f) => <span key={f.id} title={f.name}>{f.emoji}</span>) : <span className="text-sm text-muted">Aún ninguno</span>}</p>
          <p className="mb-1 text-xs uppercase tracking-wide text-muted">Excluidos o que no te gustan ({excluded.length})</p>
          <p className="text-sm">{excluded.map((f) => f.name).join(', ') || 'Ninguno'}</p>
        </Section>

        <Section title="Cocina" onEdit={() => onEdit(stepIndex('cooking'))}>
          {c ? (
            <ul className="space-y-1 text-sm">
              <li>{PREP_TIME[c.maxPrepTime].emoji} {PREP_TIME[c.maxPrepTime].label} · {c.ingredientsPerMeal} ingredientes por comida</li>
              <li>Métodos: {c.methods.map((m) => METHODS[m]).join(', ') || '—'}</li>
              <li>Equipamiento: {c.equipment.map((q) => EQUIPMENT[q]).join(', ') || '—'}</li>
              <li>Batch cooking: {{ no: 'no', sometimes: 'a veces', yes: 'sí' }[c.batchCooking]} · {{ cold: 'fríos', hot: 'calientes', both: 'fríos y calientes' }[c.temperature]} · presupuesto {{ tight: 'ajustado', medium: 'medio', flexible: 'flexible' }[c.budget]} · {c.repeatMealsOk ? 'repetir está bien' : 'prefiere variar'}</li>
            </ul>
          ) : <Missing />}
        </Section>
      </div>
    </StepLayout>
  );
}

function Section({ title, onEdit, children }: { title: string; onEdit: () => void; children: React.ReactNode }) {
  return (
    <Card className="flex flex-col gap-3">
      <div className="flex items-center justify-between">
        <h2 className="font-semibold">{title}</h2>
        <Button variant="ghost" size="sm" onClick={onEdit} aria-label={`Editar ${title}`}><Pencil /> Editar</Button>
      </div>
      {children}
    </Card>
  );
}

function Missing() {
  return <p className="text-sm text-warn">Falta completar esta sección.</p>;
}
