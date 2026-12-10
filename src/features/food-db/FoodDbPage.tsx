import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { Plus } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Segmented } from '@/components/ui/choice';
import { foodApi } from '@/lib/foodDb';
import { CustomFoodForm } from './CustomFoodForm';
import { FoodDetailPanel } from './FoodDetailPanel';
import { ImportView } from './ImportView';
import { fk } from './queries';
import { SearchView } from './SearchView';
import { SourcesView } from './SourcesView';

type Tab = 'search' | 'mine' | 'import' | 'sources';

export function FoodDbPage() {
  const qc = useQueryClient();
  const [tab, setTab] = useState<Tab>('search');
  const [openId, setOpenId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  const list = (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
      <div>
        {tab === 'search' && <SearchView key="s" onOpen={setOpenId} />}
        {tab === 'mine' && (
          <div className="flex flex-col gap-3">
            <div><Button variant="accent" onClick={() => setCreating(true)}><Plus size={16} /> Nuevo alimento</Button></div>
            <SearchView key="m" onOpen={setOpenId} kinds={['custom']} />
          </div>
        )}
      </div>
      <div>{openId && <FoodDetailPanel id={openId} onClose={() => setOpenId(null)} onOpen={setOpenId} />}</div>
    </div>
  );

  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-4 p-6">
      <h1 className="text-xl font-semibold">Base de alimentos</h1>
      <Segmented<Tab>
        label="Sección"
        value={tab}
        onChange={(t) => { setTab(t); setCreating(false); }}
        options={[
          { value: 'search', label: 'Buscar' },
          { value: 'mine', label: 'Mis alimentos' },
          { value: 'import', label: 'Importar' },
          { value: 'sources', label: 'Fuentes' },
        ]}
      />
      {creating ? (
        <CustomFoodForm
          title="Nuevo alimento personalizado"
          onCancel={() => setCreating(false)}
          onSubmit={(i) => foodApi.createCustom(i)}
          onSaved={(d) => { setCreating(false); setOpenId(d.id); void qc.invalidateQueries({ queryKey: fk.all }); }}
        />
      ) : tab === 'import' ? <ImportView /> : tab === 'sources' ? <SourcesView /> : list}
    </div>
  );
}
