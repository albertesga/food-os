// Estado de vista del planificador (solo en memoria).
import { create } from 'zustand';
import { isoDate } from '@/lib/planner';

export type PlannerView = 'day' | 'week' | 'month';
export type SideTab = 'meals' | 'summary' | 'templates' | 'settings' | 'log';

/** Franja pendiente de recibir una comida creada con el optimizador y guardada en el constructor. */
export interface PendingAssign { date: string; slotPosition: number; slotName: string }

interface PlannerState {
  view: PlannerView;
  date: string;
  tab: SideTab;
  /** Comida elegida para asignar con clic (alternativa a arrastrar). */
  selectedMealId: number | null;
  /** Primera entrada elegida para intercambiar. */
  swapFrom: number | null;
  pendingAssign: PendingAssign | null;
  set: (patch: Partial<Omit<PlannerState, 'set' | 'reset'>>) => void;
  reset: () => void;
}

const initial = () => ({
  view: 'week' as PlannerView,
  date: isoDate(new Date()),
  tab: 'meals' as SideTab,
  selectedMealId: null as number | null,
  swapFrom: null as number | null,
  pendingAssign: null as PendingAssign | null,
});

export const usePlanner = create<PlannerState>()((set) => ({
  ...initial(),
  set: (patch) => set(patch),
  reset: () => set(initial()),
}));
