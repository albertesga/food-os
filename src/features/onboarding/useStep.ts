import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { errorMessage, isAppError } from '@/lib/ipc';

export interface StepProps {
  next: () => Promise<void>;
  back?: () => void;
  /** true si se edita desde el resumen o ajustes. */
  editing: boolean;
}

/** Ejecuta el guardado; si va bien, refresca el estado y avanza. Errores de validación por campo. */
export function useSaveStep(next: () => Promise<void>) {
  const qc = useQueryClient();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});

  async function run(save: () => Promise<unknown>) {
    setBusy(true);
    setError(null);
    setFieldErrors({});
    try {
      await save();
      // Todo es local y barato: se refresca todo (estado, estimaciones, alimentos).
      await qc.invalidateQueries();
      await next();
    } catch (e) {
      if (isAppError(e) && e.field) setFieldErrors({ [e.field]: e.message });
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }
  return { busy, error, fieldErrors, setFieldErrors, setError, run };
}
