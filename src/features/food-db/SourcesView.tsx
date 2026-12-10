import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { foodApi, SOURCE_TYPES } from '@/lib/foodDb';
import { sourcesQuery } from './queries';

/** Fuentes, licencias y atribuciones registradas (también visibles en cada ficha). */
export function SourcesView() {
  const { data } = useQuery(sourcesQuery);
  const qc = useQueryClient();
  const [done, setDone] = useState<string | null>(null);
  const link = useMutation({
    mutationFn: foodApi.applyCatalogLinks,
    onSuccess: (n) => {
      setDone(n === 0 ? 'No había registros nuevos que vincular.' : `${n.toLocaleString('es-ES')} registros vinculados a su alimento del catálogo.`);
      void qc.invalidateQueries();
    },
  });
  return (
    <div className="flex flex-col gap-3">
      <Card>
        <CardTitle>Catálogo FOOD OS ↔ USDA</CardTitle>
        <CardHint>
          Los alimentos del catálogo (los que eliges en el onboarding) se vinculan con registros USDA mediante un mapeo curado por FDC ID, nunca por parecido de nombre.
          Se aplica solo al importar; si tu base es anterior, aplícalo aquí. No cambia los vínculos que hayas fijado o quitado tú.
        </CardHint>
        <div className="mt-3 flex items-center gap-3">
          <Button variant="outline" size="sm" disabled={link.isPending} onClick={() => link.mutate()}><Link2 /> Vincular con el catálogo</Button>
          {done && <span className="text-sm text-muted" role="status">{done}</span>}
        </div>
        {link.error && <Notice tone="danger" className="mt-2">{errorMessage(link.error)}</Notice>}
      </Card>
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
