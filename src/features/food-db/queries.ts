import { foodApi } from '@/lib/foodDb';

export const fk = {
  all: ['food-db'] as const,
  search: (q: unknown) => ['food-db', 'search', q] as const,
  food: (id: string) => ['food-db', 'food', id] as const,
  sources: ['food-db', 'sources'] as const,
  groups: ['food-db', 'groups'] as const,
  bundled: ['food-db', 'bundled'] as const,
  jobs: ['food-db', 'jobs'] as const,
  job: (id: number) => ['food-db', 'job', id] as const,
  issues: (id: number, kind: string | null) => ['food-db', 'issues', id, kind] as const,
};

export const sourcesQuery = { queryKey: fk.sources, queryFn: foodApi.sources };
