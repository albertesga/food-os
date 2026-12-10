import { useState } from 'react';
import { Card, CardHint } from '@/components/ui/card';
import { api } from '@/lib/ipc';
import { GOALS } from '@/lib/labels';
import type { Goal, Goals } from '@/lib/types';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

export function GoalsStep({ initial, next, back, editing }: StepProps & { initial: Goals | null }) {
  const [primary, setPrimary] = useState<Goal | null>(initial?.primary ?? null);
  const [secondary, setSecondary] = useState<Goal[]>(initial?.secondary ?? []);
  const { busy, error, setError, run } = useSaveStep(next);

  function choosePrimary(g: Goal) {
    setPrimary(g);
    setSecondary((s) => s.filter((x) => x !== g));
  }
  function toggleSecondary(g: Goal) {
    if (g === primary) return;
    setSecondary((s) => (s.includes(g) ? s.filter((x) => x !== g) : [...s, g]));
  }

  return (
    <StepLayout
      title="¿Qué quieres conseguir?"
      subtitle="Elige un objetivo principal y, si quieres, otros secundarios."
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
      onSubmit={() => {
        if (!primary) return setError('Elige un objetivo principal.');
        void run(() => api.saveGoals({ primary, secondary }));
      }}
    >
      <Card className="flex flex-col gap-3">
        <h2 className="font-semibold">Objetivo principal</h2>
        <div role="radiogroup" aria-label="Objetivo principal" className="grid grid-cols-2 gap-3 lg:grid-cols-4">
          {(Object.keys(GOALS) as Goal[]).map((g) => (
            <ChoiceCardLarge key={g} goal={g} selected={primary === g} onClick={() => choosePrimary(g)} />
          ))}
        </div>
      </Card>
      <Card className="flex flex-col gap-3">
        <h2 className="font-semibold">Objetivos secundarios</h2>
        <CardHint>Opcional. Puedes marcar varios.</CardHint>
        <div className="flex flex-wrap gap-2">
          {(Object.keys(GOALS) as Goal[]).filter((g) => g !== primary).map((g) => (
            <button
              key={g}
              type="button"
              role="checkbox"
              aria-checked={secondary.includes(g)}
              onClick={() => toggleSecondary(g)}
              className={`inline-flex h-9 items-center gap-1.5 rounded-full border px-3.5 text-sm cursor-pointer ${secondary.includes(g) ? 'border-brand bg-brand text-white' : 'border-line bg-card hover:border-brand/40'}`}
            >
              <span aria-hidden>{GOALS[g].emoji}</span> {GOALS[g].label}
            </button>
          ))}
        </div>
      </Card>
    </StepLayout>
  );
}

function ChoiceCardLarge({ goal, selected, onClick }: { goal: Goal; selected: boolean; onClick: () => void }) {
  const g = GOALS[goal];
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onClick}
      className={`flex h-full flex-col gap-2 rounded-2xl border p-4 text-left transition-all cursor-pointer ${selected ? 'border-brand bg-brand text-white shadow-md' : 'border-line bg-card hover:-translate-y-0.5 hover:border-brand/40'}`}
    >
      <span className="text-3xl" aria-hidden>{g.emoji}</span>
      <span className="font-semibold">{g.label}</span>
      <span className={`text-xs ${selected ? 'text-white/80' : 'text-muted'}`}>{g.hint}</span>
    </button>
  );
}
