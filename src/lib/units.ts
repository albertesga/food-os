// Conversión de unidades SOLO para la UI (CLAUDE.md: unidades internas SI).
// Factores exactos por definición: 1 lb = 0,45359237 kg; 1 in = 2,54 cm.
export const KG_PER_LB = 0.45359237;
export const CM_PER_IN = 2.54;

export type MassUnit = 'kg' | 'lb';
export type LengthUnit = 'cm' | 'in';

export const toKg = (v: number, u: MassUnit) => (u === 'kg' ? v : v * KG_PER_LB);
export const fromKg = (kg: number, u: MassUnit) => (u === 'kg' ? kg : kg / KG_PER_LB);
export const toCm = (v: number, u: LengthUnit) => (u === 'cm' ? v : v * CM_PER_IN);
export const fromCm = (cm: number, u: LengthUnit) => (u === 'cm' ? cm : cm / CM_PER_IN);
