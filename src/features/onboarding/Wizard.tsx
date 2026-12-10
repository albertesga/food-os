import { useEffect } from 'react';
import { Check } from 'lucide-react';
import { api } from '@/lib/ipc';
import type { OnboardingState } from '@/lib/types';
import { cn } from '@/lib/utils';
import { STEPS, SUMMARY_STEP, useWizard } from './store';
import { CookingStep } from './steps/CookingStep';
import { FoodsStep } from './steps/FoodsStep';
import { GoalsStep } from './steps/GoalsStep';
import { MealsStep } from './steps/MealsStep';
import { ProfileStep } from './steps/ProfileStep';
import { RestrictionsStep } from './steps/RestrictionsStep';
import { SummaryStep } from './steps/SummaryStep';
import { TargetsStep } from './steps/TargetsStep';

export function Wizard({ state }: { state: OnboardingState }) {
  const { step, fromSummary, setStep, editFromSummary } = useWizard();
  const completed = !!state.completedAt;

  // Sincroniza con el paso guardado (reanudar tras reiniciar). Completado → resumen/ajustes.
  useEffect(() => {
    if (step === null) setStep(completed ? SUMMARY_STEP : Math.min(state.step, SUMMARY_STEP));
  }, [step, completed, state.step, setStep]);
  if (step === null) return null;

  const editing = fromSummary || completed;
  async function go(to: number) {
    if (!completed) await api.setStep(to);
    useWizard.setState({ step: to, fromSummary: false });
  }
  const next = () => go(editing ? SUMMARY_STEP : step + 1);
  const back = editing ? () => void go(SUMMARY_STEP) : step > 0 ? () => void go(step - 1) : undefined;
  const props = { next, back, editing };

  return (
    <div className="flex h-full">
      <nav className="flex w-64 shrink-0 flex-col gap-6 border-r border-line bg-card px-6 py-8" aria-label="Pasos del onboarding">
        <div>
          <p className="text-lg font-semibold tracking-tight">FOOD <span className="text-accent">OS</span></p>
          <p className="text-xs text-muted">{completed ? 'Tu configuración' : 'Configuración inicial'}</p>
        </div>
        {!completed && (
          <div>
            <p className="mb-2 text-sm font-medium">Paso {step + 1} de {STEPS.length}</p>
            <div className="h-1.5 overflow-hidden rounded-full bg-line" role="progressbar" aria-valuemin={1} aria-valuemax={STEPS.length} aria-valuenow={step + 1} aria-label="Progreso">
              <div className="h-full rounded-full bg-accent transition-all" style={{ width: `${((step + 1) / STEPS.length) * 100}%` }} />
            </div>
          </div>
        )}
        <ol className="flex flex-col gap-1">
          {STEPS.map((s, i) => {
            const reachable = completed || i <= state.step || i <= step;
            return (
              <li key={s.id}>
                <button
                  type="button"
                  disabled={!reachable}
                  aria-current={i === step ? 'step' : undefined}
                  onClick={() => (completed || fromSummary ? editFromSummary(i) : void go(i))}
                  className={cn(
                    'flex w-full items-center gap-3 rounded-xl px-3 py-2 text-left text-sm transition-colors cursor-pointer disabled:cursor-default disabled:opacity-40',
                    i === step ? 'bg-brand text-white' : 'hover:bg-brand-soft',
                  )}
                >
                  <span className={cn('flex size-6 items-center justify-center rounded-full border text-xs', i === step ? 'border-white/40' : i < step || completed ? 'border-brand bg-brand-soft text-brand' : 'border-line')}>
                    {(i < step || completed) && i !== step ? <Check className="size-3.5" /> : i + 1}
                  </span>
                  {s.short}
                </button>
              </li>
            );
          })}
        </ol>
        <p className="mt-auto text-[11px] leading-snug text-muted">Tus datos se guardan solo en este ordenador. FOOD OS no ofrece consejo médico.</p>
      </nav>
      <main className="flex min-w-0 flex-1 flex-col">
        {step === 0 && <ProfileStep {...props} initial={state.profile} />}
        {step === 1 && <GoalsStep {...props} initial={state.goals} />}
        {step === 2 && <TargetsStep {...props} initial={state.targets} />}
        {step === 3 && <MealsStep {...props} initial={state.mealPlan} hasTargets={!!state.targets} />}
        {step === 4 && <RestrictionsStep {...props} initial={state.restrictions} />}
        {step === 5 && <FoodsStep {...props} />}
        {step === 6 && <CookingStep {...props} initial={state.cooking} />}
        {step === 7 && <SummaryStep state={state} back={back} onEdit={editFromSummary} />}
      </main>
    </div>
  );
}
