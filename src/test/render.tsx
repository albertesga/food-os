import type { ReactElement } from 'react';
import { render } from '@testing-library/react';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { mockIPC } from '@tauri-apps/api/mocks';
import { useCook } from '@/features/cook/store';
import { useWizard } from '@/features/onboarding/store';
import { useNav } from '@/lib/nav';

export type Handler = (cmd: string, args: Record<string, unknown>) => unknown;

/** Renderiza con React Query y un backend IPC simulado. Registra las llamadas. */
export function setup(ui: ReactElement, handler: Handler) {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    return handler(cmd, a);
  });
  useWizard.getState().reset();
  useNav.setState({ view: 'home', recipe: null });
  useCook.setState({ session: null });
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false, staleTime: Infinity } } });
  return { calls, ...render(<QueryClientProvider client={qc}>{ui}</QueryClientProvider>) };
}
