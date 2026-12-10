import { describe, expect, it } from 'vitest';
import { mockIPC } from '@tauri-apps/api/mocks';
import { engineApi } from '@/lib/engine';

describe('cliente IPC del motor', () => {
  it('envía los argumentos con los nombres que esperan los comandos', async () => {
    const calls: [string, unknown][] = [];
    mockIPC((cmd, args) => {
      calls.push([cmd, args]);
      return null;
    });
    await engineApi.calculateMeal({ ingredients: [{ foodId: 'x', quantity: { amount: 75, unit: 'g' } }], servings: 2 });
    await engineApi.summarizeDay([{ name: 'Cena', mealType: 'dinner', status: 'not_logged' }]);
    await engineApi.distributeMealTargets('equal', [{ name: 'A', mealType: 'other' }]);
    await engineApi.generateTargets(10);
    expect(calls.map((c) => c[0])).toEqual(['calculate_meal', 'summarize_day', 'distribute_meal_targets', 'generate_targets']);
    expect(calls[0][1]).toMatchObject({ meal: { servings: 2 } });
    expect(calls[1][1]).toMatchObject({ targets: null });
    expect(calls[2][1]).toMatchObject({ mode: 'equal', daily: null });
    expect(calls[3][1]).toMatchObject({ adjustmentPct: 10, manual: null });
  });
});
