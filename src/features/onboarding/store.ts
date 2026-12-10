import { create } from 'zustand';

export const STEPS = [
  { id: 'profile', title: 'Tu perfil', short: 'Perfil' },
  { id: 'goals', title: 'Tus objetivos', short: 'Objetivos' },
  { id: 'targets', title: 'Objetivos diarios', short: 'Nutrición diaria' },
  { id: 'meals', title: 'Tus comidas', short: 'Comidas' },
  { id: 'restrictions', title: 'Alergias y restricciones', short: 'Restricciones' },
  { id: 'foods', title: 'Alimentos que te gustan', short: 'Alimentos' },
  { id: 'cooking', title: 'Cómo cocinas', short: 'Cocina' },
  { id: 'summary', title: 'Tu configuración', short: 'Resumen' },
] as const;
export const SUMMARY_STEP = STEPS.length - 1;

interface WizardState {
  /** null hasta sincronizar con el paso guardado en la BD. */
  step: number | null;
  /** true si se editó una sección desde el resumen: al guardar se vuelve al resumen. */
  fromSummary: boolean;
  setStep: (s: number) => void;
  editFromSummary: (s: number) => void;
  reset: () => void;
}

export const useWizard = create<WizardState>((set) => ({
  step: null,
  fromSummary: false,
  setStep: (step) => set({ step }),
  editFromSummary: (step) => set({ step, fromSummary: true }),
  reset: () => set({ step: null, fromSummary: false }),
}));
