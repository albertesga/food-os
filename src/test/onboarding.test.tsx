import { describe, expect, it } from 'vitest';
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '@/App';
import { Wizard } from '@/features/onboarding/Wizard';
import { TargetsStep } from '@/features/onboarding/steps/TargetsStep';
import { MealsStep } from '@/features/onboarding/steps/MealsStep';
import { FoodsStep } from '@/features/onboarding/steps/FoodsStep';
import { useNav } from '@/lib/nav';
import type { MealPlan } from '@/lib/types';
import { banana, completeState, emptyState, mealPlan, walnuts } from './fixtures';
import { setup } from './render';

const noop = async () => {};

// El asistente completo vive en Más › Perfil y objetivos; el primer arranque usa QuickStart (ver happyPath.test).
describe('asistente', () => {
  it('empieza en el paso 1 de 8', async () => {
    setup(<Wizard state={emptyState} />, () => null);
    expect(await screen.findByText('Paso 1 de 8')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Cuéntanos sobre ti' })).toBeInTheDocument();
  });

  it('reanuda en el paso guardado', async () => {
    setup(<Wizard state={{ ...emptyState, step: 3 }} />, (cmd) => (cmd === 'preview_meal_plan' ? mealPlan : null));
    expect(await screen.findByText('Paso 4 de 8')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: '¿Cuántas comidas haces al día?' })).toBeInTheDocument();
  });

  it('rechaza menores de edad sin llamar al backend', async () => {
    const { calls } = setup(<Wizard state={emptyState} />, () => null);
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText('Nombre o apodo'), 'Tito');
    await user.type(screen.getByLabelText('Edad'), '16');
    await user.type(screen.getByLabelText('Altura (cm)'), '178');
    await user.type(screen.getByLabelText('Peso actual (kg)'), '82');
    await user.click(screen.getByRole('button', { name: /Siguiente/ }));
    expect(await screen.findByText(/pensado para adultos/)).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === 'save_profile')).toBe(false);
  });

  it('guarda el perfil convertido a kg si se usa lb', async () => {
    const { calls } = setup(<Wizard state={emptyState} />, (cmd, a) => (cmd === 'save_profile' ? a.profile : cmd === 'set_onboarding_step' ? a.step : null));
    const user = userEvent.setup();
    await user.click(await screen.findByRole('radio', { name: 'lb' }));
    await user.type(screen.getByLabelText('Nombre o apodo'), 'Tito');
    await user.type(screen.getByLabelText('Edad'), '35');
    await user.type(screen.getByLabelText('Altura (cm)'), '178');
    await user.type(screen.getByLabelText('Peso actual (lb)'), '180');
    await user.click(screen.getByRole('button', { name: /Siguiente/ }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'save_profile')).toBeTruthy());
    const p = calls.find((c) => c.cmd === 'save_profile')!.args.profile as { weightKg: number; massUnit: string };
    expect(p.weightKg).toBeCloseTo(81.6466266, 6);
    expect(p.massUnit).toBe('lb');
  });

  it('desde el resumen se edita una sección y se vuelve al resumen', async () => {
    const { calls } = setup(<App />, (cmd, a) => {
      if (cmd === 'get_onboarding_state') return completeState;
      if (cmd === 'list_foods') return [banana, walnuts];
      if (cmd === 'energy_distribution') return dist(140, 220, 70, 2000);
      if (cmd === 'preview_meal_plan' || cmd === 'save_meal_schedule') return { ...mealPlan, meals: mealPlan.meals.map((m, i) => ({ ...m, ...(a.meals as MealPlan['meals'])[i] })) };
      return null;
    });
    const user = userEvent.setup();
    act(() => useNav.setState({ view: 'onboarding' }));
    await user.click(await screen.findByRole('button', { name: 'Editar Comidas (2)' }));
    expect(await screen.findByRole('heading', { name: '¿Cuántas comidas haces al día?' })).toBeInTheDocument();
    const time = screen.getByLabelText('Hora de Cena');
    await user.clear(time);
    await user.type(time, '20:30');
    await user.click(screen.getByRole('button', { name: /Guardar/ }));
    expect(await screen.findByRole('heading', { name: /Tu configuración/ })).toBeInTheDocument();
    const saved = calls.find((c) => c.cmd === 'save_meal_schedule')!.args.meals as { timeHhmm: string }[];
    expect(saved[1].timeHhmm).toBe('20:30');
    expect(screen.getByTitle('Plátano')).toBeInTheDocument();
  });
});

function dist(p: number, c: number, f: number, t: number | null) {
  const k = { protein: p * 4, carbs: c * 4, fat: f * 9 };
  const total = k.protein + k.carbs + k.fat;
  const m = (g: number, kcal: number) => ({ grams: g, kcal, pctEnergy: total ? (kcal / total) * 100 : null });
  return { protein: m(p, k.protein), carbs: m(c, k.carbs), fat: m(f, k.fat), macrosKcal: total, targetKcal: t, diffKcal: t == null ? null : total - t };
}

describe('objetivos diarios', () => {
  it('muestra el desajuste de kcal sin corregirlo y el aviso no médico', async () => {
    const initial = { ...completeState.targets!, energyKcal: 2000, proteinG: 150, carbsG: 200, fatG: 100 };
    const { calls } = setup(<TargetsStep initial={initial} next={noop} editing={false} />, (cmd, a) =>
      cmd === 'energy_distribution' ? dist(a.proteinG as number, a.carbsG as number, a.fatG as number, a.targetKcal as number) : null,
    );
    expect((await screen.findAllByText(/\+300 kcal respecto al objetivo/)).length).toBeGreaterThan(0);
    expect(screen.getByText(/no una prescripción médica/)).toBeInTheDocument();
    expect(calls.every((c) => c.cmd !== 'save_daily_targets')).toBe(true);
  });
});

describe('comidas', () => {
  it('no permite más de 6 y muestra lo no asignado', async () => {
    const six: MealPlan = { ...mealPlan, meals: Array.from({ length: 6 }, (_, i) => ({ ...mealPlan.meals[0], position: i, name: `Comida ${i + 1}` })) };
    setup(<MealsStep initial={six} hasTargets next={noop} editing={false} />, (cmd) => (cmd === 'preview_meal_plan' ? mealPlan : null));
    expect(screen.getByRole('button', { name: 'Añadir comida' })).toBeDisabled();
    expect(screen.getByText('Máximo 6 comidas.')).toBeInTheDocument();
    expect(await screen.findByText('Sin asignar')).toBeInTheDocument();
    expect(screen.getAllByText('600 kcal').length).toBeGreaterThan(0);
  });

  it('horario por defecto con desayuno y reparto a partes iguales', async () => {
    setup(<MealsStep initial={null} hasTargets next={noop} editing={false} />, () => mealPlan);
    const names = screen.getAllByRole('textbox').map((e) => (e as HTMLInputElement).value);
    expect(names).toEqual(['Desayuno', 'Comida principal', 'Cena']);
    await userEvent.click(screen.getByRole('button', { name: 'Repartir por igual' }));
    expect(screen.getAllByText('33,3 %')).toHaveLength(2);
    expect(screen.getByText('33,4 %')).toBeInTheDocument();
  });

  it('no permite menos de 2', () => {
    setup(<MealsStep initial={mealPlan} hasTargets next={noop} editing={false} />, () => mealPlan);
    expect(screen.getByRole('button', { name: 'Quitar comida' })).toBeDisabled();
  });
});

describe('alimentos', () => {
  it('muestra el bloqueo por alergia y el error al intentar marcarlo como favorito', async () => {
    setup(<FoodsStep next={noop} editing={false} />, (cmd) => {
      if (cmd === 'list_foods') return [banana, walnuts];
      if (cmd === 'set_food_preferences') throw { kind: 'validation', field: 'food.walnuts', message: 'Nueces: Contiene frutos de cáscara (alergia). No se puede marcar como preferido.' };
      return null;
    });
    const user = userEvent.setup();
    expect(await screen.findByText('Contiene frutos de cáscara (alergia)')).toBeInTheDocument();
    await user.click(screen.getByRole('checkbox', { name: 'Nueces' }));
    await user.click(screen.getByRole('button', { name: /Favorito/ }));
    expect(await screen.findByText(/No se puede marcar como preferido/)).toBeInTheDocument();
  });

  it('busca sin tildes', async () => {
    setup(<FoodsStep next={noop} editing={false} />, (cmd) => (cmd === 'list_foods' ? [banana, walnuts] : null));
    const user = userEvent.setup();
    await user.type(await screen.findByLabelText('Buscar alimentos'), 'platano');
    expect(screen.getByRole('checkbox', { name: 'Plátano' })).toBeInTheDocument();
    expect(screen.queryByRole('checkbox', { name: 'Nueces' })).toBeNull();
  });
});
