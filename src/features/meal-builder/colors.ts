import type { CulinaryRole } from '@/lib/engine';

/** Colores de la composición por grupo (distintos de los de macros para no confundir A y B). */
export const ROLE_COLORS: Record<CulinaryRole | 'unclassified', string> = {
  carbohydrate: '#e2bd6a',
  protein: '#b5654d',
  vegetable: '#5e9b4c',
  fruit: '#e58a5a',
  added_fat: '#cdb23a',
  legume_mixed: '#8f6a43',
  condiment: '#9c8f86',
  other: '#b9b2a5',
  unclassified: '#d9d4cb',
};

