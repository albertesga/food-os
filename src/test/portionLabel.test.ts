import { describe, expect, it } from 'vitest';
import { portionLabelEs } from '@/lib/portionLabel';

describe('portionLabelEs', () => {
  it('traduce unidades y modificadores frecuentes de USDA', () => {
    expect(portionLabelEs('1 cup')).toBe('1 taza');
    expect(portionLabelEs('1.0 cup, chopped')).toBe('1 taza, picado');
    expect(portionLabelEs('0.5 cup')).toBe('0,5 taza');
    expect(portionLabelEs('1 fl oz (no ice)')).toBe('1 onza líquida (sin hielo)');
    expect(portionLabelEs('Quantity not specified')).toBe('Cantidad sin especificar');
    expect(portionLabelEs('1 tablespoon')).toBe('1 cucharada');
  });

  it('devuelve la etiqueta original si algún término no está en el diccionario', () => {
    expect(portionLabelEs('1 Gerber Graduates Puffs')).toBe('1 Gerber Graduates Puffs');
    expect(portionLabelEs('1 ración')).toBe('1 ración');
  });

  it('tolera valores vacíos', () => {
    expect(portionLabelEs(null)).toBe('');
    expect(portionLabelEs('')).toBe('');
  });
});
