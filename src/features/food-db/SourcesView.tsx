import { useQuery } from '@tanstack/react-query';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { SOURCE_TYPES } from '@/lib/foodDb';
import { sourcesQuery } from './queries';

/** Fuentes, licencias y atribuciones registradas (también visibles en cada ficha). */
export function SourcesView() {
  const { data } = useQuery(sourcesQuery);
  return (
    <div className="flex flex-col gap-3">
      <p className="text-sm text-muted">Prioridad de fuentes (menor número = mayor prioridad). Una elección del usuario siempre prevalece.</p>
      {(data ?? []).map((s) => (
        <Card key={s.id}>
          <CardTitle>{s.name}</CardTitle>
          <CardHint>{SOURCE_TYPES[s.sourceType]} · prioridad {s.priority} · {s.foodCount.toLocaleString('es-ES')} alimentos</CardHint>
          <dl className="mt-2 text-sm">
            <dt className="font-medium">Licencia</dt><dd>{s.license}{s.licenseUrl ? <> · <span className="text-muted">{s.licenseUrl}</span></> : null}</dd>
            <dt className="mt-1 font-medium">Atribución</dt><dd>{s.attribution}</dd>
            <dt className="mt-1 font-medium">Redistribución</dt><dd>{s.redistribution}</dd>
          </dl>
        </Card>
      ))}
    </div>
  );
}
