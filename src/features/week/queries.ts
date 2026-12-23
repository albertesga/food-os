import { useMutation, useQuery } from '@tanstack/react-query';
import { foodApi } from '@/lib/foodDb';
import { recipeApi } from '@/lib/recipes';
import { newSeed, todayIso, weeksToPlan } from '@/lib/week';
import { useRefreshPlan } from '@/features/recipes/queries';

/** ¿Siguen importándose los datos de alimentos del primer arranque? Se consulta hasta que terminan. */
export function useFoodDataReady() {
  const jobs = useQuery({
    queryKey: ['import-jobs', 'ready'],
    queryFn: foodApi.jobs,
    staleTime: 0,
    refetchInterval: (q) => (q.state.data?.some((j) => j.status === 'running') || q.state.data?.length === 0 ? 1500 : false),
  });
  return jobs.data != null && jobs.data.length > 0 && !jobs.data.some((j) => j.status === 'running');
}

/** Crea las comidas que falten en las semanas indicadas (por defecto, la actual y, en fin de semana, la próxima). */
export function useCreateWeek() {
  const refresh = useRefreshPlan();
  return useMutation({
    mutationFn: async (weeks?: string[]) => {
      const today = todayIso();
      let created = 0;
      for (const date of weeks ?? weeksToPlan(today)) created += (await recipeApi.planWeek(date, today, false, newSeed())).created;
      return created;
    },
    onSuccess: refresh,
  });
}
