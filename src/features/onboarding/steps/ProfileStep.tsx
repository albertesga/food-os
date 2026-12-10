import { useState } from 'react';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { ChoiceCard, Chip, Segmented } from '@/components/ui/choice';
import { Field, Input } from '@/components/ui/input';
import { Slider } from '@/components/ui/slider';
import { api } from '@/lib/ipc';
import { ACTIVITY, DAILY_ACTIVITY, WEIGHT_GOAL } from '@/lib/labels';
import type { ActivityLevel, DailyActivity, Profile, Sex, WeightGoal } from '@/lib/types';
import { fromCm, fromKg, toCm, toKg, type LengthUnit, type MassUnit } from '@/lib/units';
import { profileSchema } from '../schemas';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

const num = (s: string) => (s.trim() === '' ? null : Number(s.replace(',', '.')));
const show = (v: number | null | undefined) => (v == null ? '' : String(Math.round(v * 10) / 10));

export function ProfileStep({ initial, next, back, editing }: StepProps & { initial: Profile | null }) {
  const [massUnit, setMassUnit] = useState<MassUnit>(initial?.massUnit ?? 'kg');
  const [lengthUnit, setLengthUnit] = useState<LengthUnit>(initial?.lengthUnit ?? 'cm');
  const [f, setF] = useState({
    nickname: initial?.nickname ?? '',
    age: show(initial?.ageYears),
    height: show(initial ? fromCm(initial.heightCm, initial.lengthUnit) : null),
    weight: show(initial ? fromKg(initial.weightKg, initial.massUnit) : null),
    target: show(initial?.targetWeightKg != null ? fromKg(initial.targetWeightKg, initial.massUnit) : null),
    waist: show(initial?.waistCm != null ? fromCm(initial.waistCm, initial.lengthUnit) : null),
    occupation: initial?.occupation ?? '',
  });
  const [sex, setSex] = useState<Sex | null>(initial?.sex ?? null);
  const [activity, setActivity] = useState<ActivityLevel>(initial?.activityLevel ?? 'sedentary_light');
  const [daily, setDaily] = useState<DailyActivity>(initial?.dailyActivity ?? 'mixed');
  const [days, setDays] = useState(initial?.trainingDaysPerWeek ?? 0);
  const [strength, setStrength] = useState(initial?.strengthTraining ?? false);
  const [goal, setGoal] = useState<WeightGoal>(initial?.weightGoal ?? 'maintain');
  const { busy, error, fieldErrors, setFieldErrors, run } = useSaveStep(next);

  // Al cambiar de unidad se convierten los valores escritos para no perderlos.
  function switchMass(u: MassUnit) {
    const conv = (s: string) => { const v = num(s); return v == null || Number.isNaN(v) ? s : show(fromKg(toKg(v, massUnit), u)); };
    setF((p) => ({ ...p, weight: conv(p.weight), target: conv(p.target) }));
    setMassUnit(u);
  }
  function switchLength(u: LengthUnit) {
    const conv = (s: string) => { const v = num(s); return v == null || Number.isNaN(v) ? s : show(fromCm(toCm(v, lengthUnit), u)); };
    setF((p) => ({ ...p, height: conv(p.height), waist: conv(p.waist) }));
    setLengthUnit(u);
  }

  function submit() {
    const kg = (s: string) => { const v = num(s); return v == null ? null : toKg(v, massUnit); };
    const cm = (s: string) => { const v = num(s); return v == null ? null : toCm(v, lengthUnit); };
    const draft = {
      nickname: f.nickname,
      ageYears: num(f.age),
      heightCm: cm(f.height),
      weightKg: kg(f.weight),
      targetWeightKg: kg(f.target),
      waistCm: cm(f.waist),
    };
    const parsed = profileSchema.safeParse(draft);
    if (!parsed.success) {
      const errs: Record<string, string> = {};
      for (const i of parsed.error.issues) errs[String(i.path[0])] ??= i.message;
      setFieldErrors(errs);
      return;
    }
    const profile: Profile = {
      ...parsed.data,
      sex,
      activityLevel: activity,
      occupation: f.occupation.trim() || null,
      dailyActivity: daily,
      trainingDaysPerWeek: days,
      strengthTraining: strength,
      weightGoal: goal,
      massUnit,
      lengthUnit,
    };
    void run(() => api.saveProfile(profile));
  }

  const set = (k: keyof typeof f) => (e: React.ChangeEvent<HTMLInputElement>) => setF((p) => ({ ...p, [k]: e.target.value }));

  return (
    <StepLayout
      title="Cuéntanos sobre ti"
      subtitle="Usamos estos datos para estimar tus necesidades. Todo se guarda solo en este ordenador y puedes cambiarlo cuando quieras."
      onSubmit={submit}
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
    >
      <Card className="grid grid-cols-2 gap-5">
        <Field label="Nombre o apodo" htmlFor="nickname" error={fieldErrors.nickname}>
          <Input id="nickname" value={f.nickname} onChange={set('nickname')} aria-invalid={!!fieldErrors.nickname} autoFocus />
        </Field>
        <Field label="Edad" htmlFor="age" error={fieldErrors.ageYears}>
          <Input id="age" inputMode="numeric" value={f.age} onChange={set('age')} aria-invalid={!!fieldErrors.ageYears} />
        </Field>
        <div className="col-span-2 flex flex-wrap items-center gap-3">
          <span className="text-sm font-medium">Sexo <span className="font-normal text-muted">(opcional, mejora la estimación)</span></span>
          <Segmented<'female' | 'male' | 'none'>
            label="Sexo"
            value={sex ?? 'none'}
            onChange={(v) => setSex(v === 'none' ? null : v)}
            options={[{ value: 'female', label: 'Mujer' }, { value: 'male', label: 'Hombre' }, { value: 'none', label: 'Prefiero no decirlo' }]}
          />
        </div>
      </Card>

      <Card className="flex flex-col gap-5">
        <div className="flex items-center justify-between">
          <CardTitle>Medidas</CardTitle>
          <div className="flex gap-2">
            <Segmented<MassUnit> label="Unidad de masa" value={massUnit} onChange={switchMass} options={[{ value: 'kg', label: 'kg' }, { value: 'lb', label: 'lb' }]} />
            <Segmented<LengthUnit> label="Unidad de longitud" value={lengthUnit} onChange={switchLength} options={[{ value: 'cm', label: 'cm' }, { value: 'in', label: 'in' }]} />
          </div>
        </div>
        <div className="grid grid-cols-2 gap-5">
          <Field label={`Altura (${lengthUnit})`} htmlFor="height" error={fieldErrors.heightCm}>
            <Input id="height" inputMode="decimal" value={f.height} onChange={set('height')} aria-invalid={!!fieldErrors.heightCm} />
          </Field>
          <Field label={`Peso actual (${massUnit})`} htmlFor="weight" error={fieldErrors.weightKg}>
            <Input id="weight" inputMode="decimal" value={f.weight} onChange={set('weight')} aria-invalid={!!fieldErrors.weightKg} />
          </Field>
          <Field label={`Peso objetivo (${massUnit}, opcional)`} htmlFor="target" error={fieldErrors.targetWeightKg}>
            <Input id="target" inputMode="decimal" value={f.target} onChange={set('target')} />
          </Field>
          <Field label={`Cintura (${lengthUnit}, opcional)`} htmlFor="waist" error={fieldErrors.waistCm}>
            <Input id="waist" inputMode="decimal" value={f.waist} onChange={set('waist')} />
          </Field>
        </div>
      </Card>

      <Card className="flex flex-col gap-4">
        <CardTitle>Actividad física</CardTitle>
        <div className="grid grid-cols-3 gap-3">
          {(Object.keys(ACTIVITY) as ActivityLevel[]).map((k) => (
            <ChoiceCard key={k} selected={activity === k} onClick={() => setActivity(k)} title={ACTIVITY[k].label} hint={ACTIVITY[k].hint} />
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="mr-1 text-sm font-medium">Tu día a día:</span>
          {(Object.keys(DAILY_ACTIVITY) as DailyActivity[]).map((k) => (
            <Chip key={k} selected={daily === k} onClick={() => setDaily(k)}>{DAILY_ACTIVITY[k]}</Chip>
          ))}
        </div>
        <Field label="Ocupación (opcional)" htmlFor="occupation">
          <Input id="occupation" value={f.occupation} onChange={set('occupation')} placeholder="p. ej. oficina, enfermería, reparto…" />
        </Field>
        <div className="grid grid-cols-[1fr_auto] items-center gap-4">
          <div>
            <p className="text-sm font-medium">Días de entrenamiento por semana: <span className="text-brand">{days}</span></p>
            <Slider label="Días de entrenamiento por semana" min={0} max={7} step={1} value={[days]} onValueChange={([v]) => setDays(v)} />
          </div>
          <Chip selected={strength} onClick={() => setStrength(!strength)}>🏋️ Incluye fuerza</Chip>
        </div>
      </Card>

      <Card className="flex flex-col gap-3">
        <CardTitle>¿Qué quieres hacer con tu peso?</CardTitle>
        <CardHint>Lo usamos para proponerte un ajuste de energía prudente; siempre podrás cambiarlo.</CardHint>
        <div className="grid grid-cols-3 gap-3">
          {(Object.keys(WEIGHT_GOAL) as WeightGoal[]).map((k) => (
            <ChoiceCard key={k} selected={goal === k} onClick={() => setGoal(k)} emoji={WEIGHT_GOAL[k].emoji} title={WEIGHT_GOAL[k].label} />
          ))}
        </div>
      </Card>
    </StepLayout>
  );
}
