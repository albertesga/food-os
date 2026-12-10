import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { Wizard } from '@/features/onboarding/Wizard';
import { FoodDbPage } from '@/features/food-db/FoodDbPage';
import { MealBuilderPage } from '@/features/meal-builder/MealBuilderPage';
import { PreferencesPage } from '@/features/preferences/PreferencesPage';
import { GeneratorPage } from '@/features/generator/GeneratorPage';
import { PlannerPage } from '@/features/planner/PlannerPage';
import { ShoppingPage } from '@/features/shopping/ShoppingPage';
import { PrepPage } from '@/features/prep/PrepPage';
import { DashboardPage } from '@/features/dashboard/DashboardPage';
import { ReportsPage } from '@/features/reports/ReportsPage';
import { DataPage } from '@/features/data/DataPage';

export function App() {
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const [view, setView] = useState<'dashboard' | 'onboarding' | 'foods' | 'meals' | 'generator' | 'planner' | 'shopping' | 'prep' | 'prefs' | 'reports' | 'data' | null>(null);
  if (state.error) return <div className="p-10"><Notice tone="danger">No se pudo abrir la base de datos local: {errorMessage(state.error)}</Notice></div>;
  if (!state.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  // Con el onboarding completo, la app abre en el constructor de platos.
  const current = view ?? (state.data.completedAt ? 'meals' : 'onboarding');
  return (
    <div className="flex h-full flex-col">
      <nav aria-label="Navegación principal" className="flex gap-2 border-b border-line px-4 py-2 text-sm">
        <button className={current === 'dashboard' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('dashboard')}>Panel</button>
        <button className={current === 'reports' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('reports')}>Informes</button>
        <button className={current === 'meals' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('meals')}>Platos</button>
        <button className={current === 'generator' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('generator')}>Generador</button>
        <button className={current === 'planner' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('planner')}>Planificador</button>
        <button className={current === 'shopping' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('shopping')}>Compra</button>
        <button className={current === 'prep' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('prep')}>Preparación</button>
        <button className={current === 'prefs' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('prefs')}>Preferencias alimentarias</button>
        <button className={current === 'onboarding' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('onboarding')}>Perfil y preferencias</button>
        <button className={current === 'foods' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('foods')}>Base de alimentos</button>
        <button className={current === 'data' ? 'font-semibold text-brand' : 'text-muted'} onClick={() => setView('data')}>Datos y privacidad</button>
      </nav>
      <div className="min-h-0 flex-1 overflow-auto">
        {current === 'onboarding' ? <Wizard state={state.data} /> : current === 'foods' ? <FoodDbPage /> : current === 'prefs' ? <PreferencesPage /> : current === 'generator' ? <GeneratorPage onOpenBuilder={() => setView('meals')} /> : current === 'planner' ? <PlannerPage onOpenGenerator={() => setView('generator')} /> : current === 'shopping' ? <ShoppingPage /> : current === 'prep' ? <PrepPage /> : current === 'dashboard' ? <DashboardPage /> : current === 'reports' ? <ReportsPage /> : current === 'data' ? <DataPage onReset={() => setView('onboarding')} /> : <MealBuilderPage />}
      </div>
    </div>
  );
}
