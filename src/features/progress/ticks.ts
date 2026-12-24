/** Marcas redondas (1, 2, 2,5 o 5 × 10ⁿ) desde cero hasta cubrir el máximo. */
export function niceTicks(max: number, count = 4): number[] {
  if (!(max > 0)) return [0, 1];
  const raw = max / count;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].find((m) => m * pow >= raw)! * pow;
  return Array.from({ length: Math.ceil(max / step) + 1 }, (_, i) => i * step);
}
