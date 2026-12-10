import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { Wizard } from '@/features/onboarding/Wizard';
import { FoodDbPage } from '@/features/food-db/FoodDbPage';

export function App() {
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const [view, setView] = useState<'onboarding' | 'foods'>('onboarding');
  if (state.error) return <div className="p-10"><Notice tone="danger">No se pudo abrir la base de datos local: {errorMessage(state.error)}</Notice></div>;
  if (!state.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  return (
    <div className="flex h-full flex-col">
      <nav aria-label="Navegación principal" className="flex gap-2 border-b border-line px-4 py-2 text-sm">
        <button className={view === 'onboarding' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('onboarding')}>Perfil y preferencias</button>
        <button className={view === 'foods' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('foods')}>Base de alimentos</button>
      </nav>
      <div className="min-h-0 flex-1 overflow-auto">
        {view === 'onboarding' ? <Wizard state={state.data} /> : <FoodDbPage />}
      </div>
    </div>
  );
}
