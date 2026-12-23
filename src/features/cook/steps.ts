/** Minutos de un paso: «hornea 10-12 min» → 12 (el máximo del rango). `null` si no los dice. */
export function stepMinutes(step: string): number | null {
  const m = /(\d+)(?:\s*(?:-|–|a)\s*(\d+))?\s*min(?:utos?)?\b/i.exec(step);
  if (!m) return null;
  const n = Number(m[2] ?? m[1]);
  return n > 0 && n <= 240 ? n : null;
}

/** Pasos guardados en una comida («1. …» por línea) sin la numeración. */
export function parseInstructions(text: string | null): string[] {
  return (text ?? '').split('\n').map((l) => l.replace(/^\s*\d+[.)]\s*/, '').trim()).filter(Boolean);
}

export function clock(seconds: number): string {
  const s = Math.max(0, Math.ceil(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}
