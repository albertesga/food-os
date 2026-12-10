// Estado de la pantalla «Generador» (solo en memoria; nada se guarda hasta pasar al constructor).
import { create } from 'zustand';
import type { CulinaryRole } from '@/lib/engine';
import type { CandidateInput, GenTarget, Level, Mode, Weights } from '@/lib/generator';
import type { PlateFormat, TargetMetric } from '@/lib/meals';

export interface Picked extends CandidateInput { name: string }

interface GenState {
  targets: GenTarget[];
  marginPct: number;
  picked: Picked[];
  excluded: { foodId: string; name: string }[];
  structure: CulinaryRole[];
  maxIngredients: number | null;
  maxPrep: { value: number; level: Level } | null;
  maxCost: { value: number; level: Level } | null;
  format: PlateFormat;
  mode: Mode;
  weights: Weights | null;
  alternatives: number;
  minDifference: number;
  setTarget: (metric: TargetMetric, value: number | null, level?: Level) => void;
  setTargets: (t: GenTarget[]) => void;
  pick: (p: Picked) => void;
  unpick: (foodId: string) => void;
  updatePick: (foodId: string, patch: Partial<Picked>) => void;
  toggleExcluded: (foodId: string, name: string) => void;
  set: (patch: Partial<Omit<GenState, 'set'>>) => void;
  reset: () => void;
}

const initial = {
  targets: [] as GenTarget[],
  marginPct: 5,
  picked: [] as Picked[],
  excluded: [] as { foodId: string; name: string }[],
  structure: ['carbohydrate', 'protein', 'vegetable'] as CulinaryRole[],
  maxIngredients: 5 as number | null,
  maxPrep: null as { value: number; level: Level } | null,
  maxCost: null as { value: number; level: Level } | null,
  format: 'plate' as PlateFormat,
  mode: 'balanced' as Mode,
  weights: null as Weights | null,
  alternatives: 5,
  minDifference: 1,
};

export const useGenerator = create<GenState>()((set) => ({
  ...initial,
  setTarget: (metric, value, level) =>
    set((s) => {
      const prev = s.targets.find((t) => t.metric === metric);
      const rest = s.targets.filter((t) => t.metric !== metric);
      if (value == null || !(value > 0)) return { targets: rest };
      return { targets: [...rest, { metric, value, level: level ?? prev?.level ?? 'preferred' }] };
    }),
  setTargets: (targets) => set({ targets }),
  pick: (p) => set((s) => (s.picked.some((x) => x.foodId === p.foodId) ? s : { picked: [...s.picked, p], excluded: s.excluded.filter((e) => e.foodId !== p.foodId) })),
  unpick: (foodId) => set((s) => ({ picked: s.picked.filter((p) => p.foodId !== foodId) })),
  updatePick: (foodId, patch) => set((s) => ({ picked: s.picked.map((p) => (p.foodId === foodId ? { ...p, ...patch } : p)) })),
  toggleExcluded: (foodId, name) =>
    set((s) =>
      s.excluded.some((e) => e.foodId === foodId)
        ? { excluded: s.excluded.filter((e) => e.foodId !== foodId) }
        : { excluded: [...s.excluded, { foodId, name }], picked: s.picked.filter((p) => p.foodId !== foodId) },
    ),
  set: (patch) => set(patch),
  reset: () => set(initial),
}));
