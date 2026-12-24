import { useState, type ReactNode } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowLeft, ArrowRight, Check, Loader2, Minus, Plus, Sparkles } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { ChoiceCard, Chip, Segmented } from '@/components/ui/choice';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { NumberSlider } from '@/components/ui/number-slider';
import { Sheet } from '@/components/ui/sheet';
import { api, errorMessage, isAppError } from '@/lib/ipc';
import { ALLERGENS } from '@/lib/labels';
import { useNav } from '@/lib/nav';
import { recipeApi, rk } from '@/lib/recipes';
import type { ActivityLevel, Allergen, CookingPreferences, DietaryPattern, Goal, OnboardingState, PrepTime, Sex, WeightGoal } from '@/lib/types';
import { cn, fmt } from '@/lib/utils';
import { profileSchema } from '@/features/onboarding/schemas';
import { ReviewPanel } from '@/features/week/ReviewPanel';
import { useCreateWeek, useFoodDataReady } from '@/features/week/queries';
import { MEAL_COUNTS, mealSchedule, type MealCount } from './schedule';

const GOALS: { goal: Goal; weight: WeightGoal; title: string; hint: string }[] = [
  { goal: 'fat_loss', weight: 'lose', title: 'Perder grasa', hint: 'Un poco menos de energía, sin pasar hambre' },
  { goal: 'weight_maintenance', weight: 'maintain', title: 'Mantenerme', hint: 'Comer bien sin cambiar de peso' },
  { goal: 'muscle_gain', weight: 'gain', title: 'Ganar músculo', hint: 'Más energía y proteína para entrenar' },
  { goal: 'meal_organization', weight: 'maintain', title: 'Organizarme mejor', hint: 'Saber qué como y dejar de improvisar' },
];
const MOVES: { value: ActivityLevel; label: string }[] = [
  { value: 'sedentary_light', label: 'Poco' }, { value: 'active_moderate', label: 'Bastante' }, { value: 'vigorous', label: 'Muchísimo' },
];
const PATTERNS: { value: DietaryPattern; label: string }[] = [
  { value: 'omnivore', label: 'De todo' }, { value: 'pescatarian', label: 'Pescado, sin carne' }, { value: 'vegetarian', label: 'Vegetariano' }, { value: 'vegan', label: 'Vegano' },
];
const TIMES: { value: PrepTime; label: string }[] = [
  { value: 'under10', label: '10 min' }, { value: 'from10_to20', label: '20 min' }, { value: 'from20_to40', label: '40 min' }, { value: 'over40', label: 'Sin prisa' },
];
const SCREENS = [
  { title: '¿Qué quieres conseguir?', photo: 'salmon-poke-bowl', line: 'Come lo que toca sin pensarlo cada día.' },
  { title: 'Cuéntanos de ti', photo: 'greek-salad-chickpeas', line: 'Con esto calculamos tus cantidades.' },
  { title: '¿Hay algo que no comas?', photo: 'minestrone', line: 'Lo que marques no aparecerá en tu semana.' },
  { title: '¿Cómo comes y cocinas?', photo: 'chicken-fajitas-plate', line: 'Último paso y tienes tu semana.' },
];
const num = (s: string) => (s.trim() === '' ? NaN : Number(s.replace(',', '.')));

function Screen({ step, children, footer }: { step: number; children: ReactNode; footer: ReactNode }) {
  const s = SCREENS[step];
  return (
    <div className="grid h-full lg:grid-cols-[0.85fr_1fr]">
      <aside className="relative hidden overflow-hidden bg-ink text-white lg:block">
        <img src={`/recipe-photos/${s.photo}.jpg`} alt="" className="absolute inset-0 size-full object-cover" />
        <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-ink via-ink/70 to-transparent p-10 pt-40">
          <p className="max-w-sm font-display text-4xl leading-[1.05] font-extrabold">{s.line}</p>
          <p className="mt-4 text-sm text-white/85">Todo se queda en este ordenador. FOOD OS no da consejo médico.</p>
        </div>
      </aside>
      <main className="flex min-h-0 flex-col bg-card">
        <div className="flex items-center gap-4 px-12 pt-9">
          <p className="font-display text-lg font-extrabold tracking-tight">FOOD <span className="text-accent">OS</span></p>
          <div role="progressbar" aria-label="Progreso" aria-valuemin={1} aria-valuemax={SCREENS.length} aria-valuenow={step + 1} className="ml-auto flex gap-1.5">
            {SCREENS.map((x, i) => <span key={x.photo} className={cn('h-1.5 w-9 rounded-full', i <= step ? 'bg-brand' : 'bg-line')} />)}
          </div>
        </div>
        <div className="min-h-0 flex-1 overflow-y-auto px-12 py-8">
          <h1 className="mb-6 text-4xl font-extrabold">{s.title}</h1>
          <div className="max-w-xl space-y-6">{children}</div>
        </div>
        <div className="border-t border-line px-12 py-5">{footer}</div>
      </main>
    </div>
  );
}

const Label = ({ children }: { children: ReactNode }) => <p className="mb-2 text-sm font-medium">{children}</p>;

/** Configuración inicial en cuatro pantallas. El detalle (reparto, equipamiento…) queda en «Más». */
export function QuickStart({ state }: { state: OnboardingState }) {
  const qc = useQueryClient();
  const go = useNav((s) => s.go);
  const p = state.profile;
  const [step, setStep] = useState(0);
  const [goal, setGoal] = useState<Goal | null>(state.goals ? (GOALS.find((g) => g.goal === state.goals!.primary)?.goal ?? null) : null);
  const [f, setF] = useState({ nickname: p?.nickname ?? '', age: p ? String(p.ageYears) : '', height: p ? String(Math.round(p.heightCm)) : '', weight: p ? String(Math.round(p.weightKg * 10) / 10).replace('.', ',') : '' });
  const [sex, setSex] = useState<Sex | 'none'>(p?.sex ?? 'none');
  const [moves, setMoves] = useState<ActivityLevel>(p?.activityLevel ?? 'sedentary_light');
  const [training, setTraining] = useState(p?.trainingDaysPerWeek ?? 0);
  const [strength, setStrength] = useState(p?.strengthTraining ?? false);
  const [pattern, setPattern] = useState<DietaryPattern>(state.restrictions.pattern.pattern);
  const [allergens, setAllergens] = useState<Allergen[]>(state.restrictions.allergies.allergens);
  const [meals, setMeals] = useState<MealCount>(3);
  const [time, setTime] = useState<PrepTime>(state.cooking?.maxPrepTime ?? 'from20_to40');
  const [repeat, setRepeat] = useState(state.cooking?.repeatMealsOk ?? true);
  const [chosen, setChosen] = useState<number | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [reviewing, setReviewing] = useState(false);
  const [postponed, setPostponed] = useState(false);
  const ready = useFoodDataReady();
  const createWeek = useCreateWeek();

  // Cada pantalla guarda al avanzar: si la app se cierra, los datos siguen ahí. La estimación usa lo ya guardado.
  const estimate = useQuery({ queryKey: ['estimate', 'start'], queryFn: () => api.estimateEnergy(null), enabled: step === 3, staleTime: 0 });
  const range = estimate.data?.energyKcal;
  const energy = chosen ?? (range ? Math.round((range.low + range.high) / 20) * 10 : null);
  const macros = useQuery({ queryKey: ['macros', energy], queryFn: () => api.proposeMacros(energy!), enabled: step === 3 && energy != null, placeholderData: (x) => x });

  async function guard(f: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try { await f(); } catch (e) {
      if (isAppError(e) && e.field) setErrors({ [e.field]: e.message });
      setError(errorMessage(e));
    } finally { setBusy(false); }
  }

  async function saveProfile() {
    const parsed = profileSchema.safeParse({ nickname: f.nickname, ageYears: num(f.age), heightCm: num(f.height), weightKg: num(f.weight), targetWeightKg: p?.targetWeightKg ?? null, waistCm: p?.waistCm ?? null });
    if (!parsed.success) {
      setErrors(Object.fromEntries(parsed.error.issues.map((i) => [String(i.path[0]), i.message])));
      return;
    }
    setErrors({});
    const g = GOALS.find((x) => x.goal === goal)!;
    await guard(async () => {
      await api.saveProfile({
        ...parsed.data, sex: sex === 'none' ? null : sex, activityLevel: moves, occupation: p?.occupation ?? null, dailyActivity: p?.dailyActivity ?? 'mixed',
        trainingDaysPerWeek: training, strengthTraining: training > 0 && strength, weightGoal: g.weight, massUnit: p?.massUnit ?? 'kg', lengthUnit: p?.lengthUnit ?? 'cm',
      });
      setChosen(null);
      setStep(2);
    });
  }

  const saveGoal = () => guard(async () => {
    await api.saveGoals({ primary: goal!, secondary: state.goals?.secondary.filter((x) => x !== goal) ?? [] });
    setStep(1);
  });
  const saveRestrictions = () => guard(async () => {
    await api.saveRestrictions({ ...state.restrictions, allergies: { ...state.restrictions.allergies, allergens }, pattern: { pattern, customLabel: null } });
    setStep(3);
  });

  async function finish() {
    await qc.invalidateQueries({ queryKey: rk.all });
    await createWeek.mutateAsync(undefined);
    await done();
  }
  async function done() {
    await api.complete();
    go('week');
    await qc.invalidateQueries();
  }

  async function create() {
    if (energy == null || !macros.data) return;
    await guard(async () => {
      const m = macros.data!;
      await api.saveDailyTargets({
        energyKcal: m.energyKcal, proteinG: m.proteinG, carbsG: m.carbsG, fatG: m.fatG, fiberG: m.fiberG, vegetablesG: null, fruitG: null,
        micronutrients: [], method: 'estimated', estimate: { estimate: estimate.data, chosenEnergyKcal: energy, proposal: m },
      });
      await api.saveMealSchedule(mealSchedule(meals));
      const base: CookingPreferences = state.cooking ?? { maxPrepTime: time, methods: [], batchCooking: 'sometimes', temperature: 'both', equipment: [], budget: 'medium', ingredientsPerMeal: 5, repeatMealsOk: repeat };
      await api.saveCooking({ ...base, maxPrepTime: time, repeatMealsOk: repeat });
      const pending = await qc.fetchQuery({ queryKey: rk.reviews, queryFn: recipeApi.reviews, staleTime: 0 });
      if (pending.length > 0) setReviewing(true);
      else await finish();
    });
  }

  const back = step > 0 && <Button variant="ghost" size="lg" onClick={() => { setErrors({}); setError(null); setStep(step - 1); }}><ArrowLeft /> Atrás</Button>;
  const foot = (next: ReactNode) => (
    <div className="space-y-3">
      {error && <Notice tone="danger">{error}</Notice>}
      <div className="flex items-center justify-between gap-3">{back || <span />}{next}</div>
    </div>
  );

  if (step === 0) {
    return (
      <Screen step={0} footer={foot(<Button size="lg" disabled={!goal || busy} onClick={() => void saveGoal()}>Siguiente <ArrowRight /></Button>)}>
        <div role="radiogroup" aria-label="Objetivo" className="grid gap-3">
          {GOALS.map((g) => <ChoiceCard key={g.goal} selected={goal === g.goal} onClick={() => setGoal(g.goal)} title={g.title} hint={g.hint} className="items-center p-5" />)}
        </div>
      </Screen>
    );
  }
  if (step === 1) {
    const input = (k: keyof typeof f, field: string, label: string, numeric = true) => (
      <Field label={label} htmlFor={`q-${k}`} error={errors[field]}>
        <Input id={`q-${k}`} inputMode={numeric ? 'decimal' : undefined} value={f[k]} aria-invalid={!!errors[field]} onChange={(e) => setF({ ...f, [k]: e.target.value })} />
      </Field>
    );
    return (
      <Screen step={1} footer={foot(<Button size="lg" disabled={busy} onClick={() => void saveProfile()}>{busy && <Loader2 className="animate-spin" />} Siguiente <ArrowRight /></Button>)}>
        {input('nickname', 'nickname', 'Cómo te llamamos', false)}
        <div className="grid grid-cols-3 gap-3">{input('age', 'ageYears', 'Edad')}{input('height', 'heightCm', 'Altura (cm)')}{input('weight', 'weightKg', 'Peso (kg)')}</div>
        <div>
          <Label>Sexo, para la fórmula de gasto energético</Label>
          <Segmented<Sex | 'none'> label="Sexo" value={sex} onChange={setSex} options={[{ value: 'female', label: 'Mujer' }, { value: 'male', label: 'Hombre' }, { value: 'none', label: 'Prefiero no decirlo' }]} />
        </div>
        <div>
          <Label>¿Cuánto te mueves en un día normal?</Label>
          <Segmented<ActivityLevel> label="Movimiento" value={moves} onChange={setMoves} options={MOVES} />
        </div>
        <div>
          <Label>Días de entrenamiento a la semana</Label>
          <div className="flex items-center gap-3">
            <Button variant="outline" size="icon" aria-label="Menos días" disabled={training === 0} onClick={() => setTraining(training - 1)}><Minus /></Button>
            <span className="w-6 text-center text-xl font-semibold tabular-nums" aria-live="polite">{training}</span>
            <Button variant="outline" size="icon" aria-label="Más días" disabled={training === 7} onClick={() => setTraining(training + 1)}><Plus /></Button>
            {training > 0 && <Chip selected={strength} onClick={() => setStrength(!strength)}>Hago fuerza</Chip>}
          </div>
        </div>
      </Screen>
    );
  }
  if (step === 2) {
    return (
      <Screen step={2} footer={foot(<Button size="lg" disabled={busy} onClick={() => void saveRestrictions()}>{allergens.length === 0 && pattern === 'omnivore' ? 'Como de todo' : 'Siguiente'} <ArrowRight /></Button>)}>
        <div>
          <Label>Tu forma de comer</Label>
          <Segmented<DietaryPattern> label="Forma de comer" value={pattern} onChange={setPattern} options={PATTERNS} />
        </div>
        <div>
          <Label>Alergias</Label>
          <div role="group" aria-label="Alergias" className="flex flex-wrap gap-2">
            {(Object.keys(ALLERGENS) as Allergen[]).map((a) => (
              <Chip key={a} selected={allergens.includes(a)} onClick={() => setAllergens(allergens.includes(a) ? allergens.filter((x) => x !== a) : [...allergens, a])}>{ALLERGENS[a].emoji} {ALLERGENS[a].label}</Chip>
            ))}
          </div>
        </div>
        {(allergens.length > 0 || pattern !== 'omnivore') && <Notice>Antes de crear tu semana te pediremos que confirmes los ingredientes. Es solo una vez.</Notice>}
        <p className="text-sm text-muted">Intolerancias, alimentos que no te gustan y otras exclusiones se añaden cuando quieras en Más › Gustos y restricciones.</p>
      </Screen>
    );
  }
  return (
    <>
      <Screen step={3} footer={foot(
        <Button size="lg" variant="accent" disabled={busy || !ready || !macros.data} onClick={() => void create()}>
          {busy || !ready ? <Loader2 className="animate-spin" /> : <Sparkles />} {!ready ? 'Preparando los alimentos…' : busy ? 'Creando tu semana…' : 'Crear mi semana'}
        </Button>,
      )}>
        <div className="flex flex-wrap gap-x-10 gap-y-5">
          <div>
            <Label>Comidas al día</Label>
            <Segmented label="Comidas al día" value={String(meals)} onChange={(v) => setMeals(Number(v) as MealCount)} options={MEAL_COUNTS.map((n) => ({ value: String(n), label: String(n) }))} />
          </div>
          <div>
            <Label>Tiempo para cocinar</Label>
            <Segmented<PrepTime> label="Tiempo para cocinar" value={time} onChange={setTime} options={TIMES} />
          </div>
        </div>
        <label className="flex cursor-pointer items-center gap-3 text-sm"><input type="checkbox" className="size-5 accent-brand" checked={repeat} onChange={(e) => setRepeat(e.target.checked)} /> Cocinar una vez y comer dos: puedo repetir plato en la semana</label>
        <section aria-label="Tu objetivo diario" className="space-y-4 rounded-3xl bg-brand-soft p-6">
          {estimate.error ? <Notice tone="danger">{errorMessage(estimate.error)}</Notice> : energy == null || !range ? <Loader2 className="animate-spin text-muted" /> : (
            <>
              <div className="flex items-baseline justify-between gap-3">
                <p className="font-display text-4xl font-extrabold tabular-nums">{fmt(energy)} kcal</p>
                <p className="text-sm text-muted">tu objetivo diario estimado</p>
              </div>
              {macros.data && (
                <p className="flex flex-wrap gap-x-5 text-sm">
                  <span><b>{fmt(macros.data.proteinG)} g</b> proteína</span><span><b>{fmt(macros.data.carbsG)} g</b> hidratos</span><span><b>{fmt(macros.data.fatG)} g</b> grasa</span>
                </p>
              )}
              <details className="text-sm">
                <summary className="cursor-pointer text-brand">Ajustarlo</summary>
                <div className="pt-3"><NumberSlider id="q-energy" label="Energía diaria" unit="kcal" min={Math.min(1200, Math.round(range.low))} max={Math.max(4000, Math.round(range.high))} step={10} value={energy} onChange={(v) => { if (v != null && v >= 500 && v <= 6000) setChosen(v); }} /></div>
              </details>
              {macros.error && <Notice tone="danger">{errorMessage(macros.error)}</Notice>}
              {macros.data?.warnings.map((w) => <Notice key={w} tone="warn">{w}</Notice>)}
            </>
          )}
          <p className="text-xs text-muted">Es una estimación de partida con un margen de error grande, no una prescripción. Si estás embarazada o en lactancia, tienes una enfermedad o un trastorno de la conducta alimentaria, consulta a un profesional sanitario.</p>
        </section>
      </Screen>
      {reviewing && (
        <Sheet label="Confirmar ingredientes" onClose={() => { setReviewing(false); setPostponed(true); }} className="flex h-full max-w-3xl flex-col">
          <ReviewPanel onDone={() => { setReviewing(false); void guard(finish); }} />
        </Sheet>
      )}
      {((error && createWeek.error) || (postponed && !reviewing && !busy)) && (
        <div className="fixed inset-x-0 bottom-24 flex justify-center"><Button variant="outline" onClick={() => void guard(done)}><Check /> Entrar sin crear la semana</Button></div>
      )}
    </>
  );
}
