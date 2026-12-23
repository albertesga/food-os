// Navegación de la app: cinco destinos principales, «Más» y las herramientas que cuelgan de él.
import { create } from 'zustand';

export type MainView = 'home' | 'recipes' | 'week' | 'list' | 'progress';
export type ToolView = 'meals' | 'generator' | 'planner' | 'shopping' | 'prep' | 'foods' | 'prefs' | 'dashboard' | 'reports' | 'onboarding' | 'data';
export type View = MainView | 'more' | ToolView;

/** Receta abierta en la ficha; `entryId` si se abrió desde una comida del plan. */
export interface OpenRecipe { id: string; servings?: number; entryId?: number; meal?: string }

interface NavState {
  view: View;
  recipe: OpenRecipe | null;
  go: (view: View) => void;
  openRecipe: (r: OpenRecipe) => void;
  closeRecipe: () => void;
}

export const useNav = create<NavState>((set) => ({
  view: 'home',
  recipe: null,
  go: (view) => set({ view, recipe: null }),
  openRecipe: (recipe) => set({ recipe }),
  closeRecipe: () => set({ recipe: null }),
}));
