import { create } from 'zustand';
import type { Substitution } from '@/lib/recipes';

/** Receta o comida que se está cocinando. */
export interface CookSession {
  title: string;
  servings: number;
  recipeId: string | null;
  /** Sustituciones aceptadas en la ficha. */
  substitutions?: Substitution[];
  /** Comida guardada y versión, si viene del plan. */
  mealId?: number;
  versionNo?: number;
  entryId?: number;
  /** Ya registrada: al terminar no se vuelve a registrar. */
  logged?: boolean;
}

interface CookState { session: CookSession | null; start: (s: CookSession) => void; stop: () => void }

export const useCook = create<CookState>((set) => ({
  session: null,
  start: (session) => set({ session }),
  stop: () => set({ session: null }),
}));
