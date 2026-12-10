import { describe, expect, it } from 'vitest';
import { filterFoods } from '@/lib/foods';
import { fromCm, fromKg, toCm, toKg } from '@/lib/units';
import { banana, walnuts } from './fixtures';

describe('unidades', () => {
  it('convierte libras y pulgadas con factores exactos', () => {
    expect(toKg(180, 'lb')).toBeCloseTo(81.6466266, 6);
    expect(fromKg(toKg(180, 'lb'), 'lb')).toBeCloseTo(180, 9);
    expect(toCm(70, 'in')).toBeCloseTo(177.8, 9);
    expect(fromCm(177.8, 'in')).toBeCloseTo(70, 9);
    expect(toKg(80, 'kg')).toBe(80);
  });
});

describe('búsqueda de alimentos', () => {
  it('ignora tildes y mayúsculas', () => {
    expect(filterFoods([banana, walnuts], 'PLATANO', null).map((f) => f.id)).toEqual(['banana']);
  });
  it('filtra por categoría', () => {
    expect(filterFoods([banana, walnuts], '', 'nuts_seeds').map((f) => f.id)).toEqual(['walnuts']);
  });
});

describe('groupOptions', () => {
  it('distingue por fuente solo los nombres repetidos', async () => {
    const { groupOptions } = await import('@/lib/foodDb');
    const o = groupOptions([
      { id: 'a:x', name: 'Beef Products', sourceId: 'usda-fdc-foundation' },
      { id: 'b:x', name: 'Beef Products', sourceId: 'usda-fdc-sr-legacy' },
      { id: 'a:y', name: 'Fruits', sourceId: 'usda-fdc-foundation' },
    ]);
    expect(o.map((x) => x.label)).toEqual(['Beef Products · Foundation', 'Beef Products · SR Legacy', 'Fruits']);
  });
});
