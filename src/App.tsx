import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { Wizard } from '@/features/onboarding/Wizard';

export function App() {
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  if (state.error) return <div className="p-10"><Notice tone="danger">No se pudo abrir la base de datos local: {errorMessage(state.error)}</Notice></div>;
  if (!state.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  return <Wizard state={state.data} />;
}
