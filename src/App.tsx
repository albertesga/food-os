import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { AppNav, type View } from '@/components/AppNav';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { Wizard } from '@/features/onboarding/Wizard';
import { FoodDbPage } from '@/features/food-db/FoodDbPage';
import { MealBuilderPage } from '@/features/meal-builder/MealBuilderPage';
import { PreferencesPage } from '@/features/preferences/PreferencesPage';
import { RecipesPage } from '@/features/recipes/RecipesPage';
import { GeneratorPage } from '@/features/generator/GeneratorPage';
import { PlannerPage } from '@/features/planner/PlannerPage';
import { ShoppingPage } from '@/features/shopping/ShoppingPage';
import { PrepPage } from '@/features/prep/PrepPage';
import { DashboardPage } from '@/features/dashboard/DashboardPage';
import { ReportsPage } from '@/features/reports/ReportsPage';
import { DataPage } from '@/features/data/DataPage';

export function App() {
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const [view, setView] = useState<View | null>(null);
  if (state.error) return <div className="p-10"><Notice tone="danger">No se pudo abrir la base de datos local: {errorMessage(state.error)}</Notice></div>;
  if (!state.data) return <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;
  // Con el onboarding completo, la app abre en el constructor de platos.
  const current = view ?? (state.data.completedAt ? 'meals' : 'onboarding');
  return (
    <div className="flex h-full flex-col">
      <AppNav current={current} onSelect={setView} />
      <div className="min-h-0 flex-1 overflow-auto">
        {current === 'onboarding' ? <Wizard state={state.data} /> : current === 'foods' ? <FoodDbPage /> : current === 'prefs' ? <PreferencesPage /> : current === 'recipes' ? <RecipesPage onOpenBuilder={() => setView('meals')} onOpenPlanner={() => setView('planner')} /> : current === 'generator' ? <GeneratorPage onOpenBuilder={() => setView('meals')} /> : current === 'planner' ? <PlannerPage onOpenGenerator={() => setView('generator')} /> : current === 'shopping' ? <ShoppingPage /> : current === 'prep' ? <PrepPage /> : current === 'dashboard' ? <DashboardPage /> : current === 'reports' ? <ReportsPage /> : current === 'data' ? <DataPage onReset={() => setView('onboarding')} /> : <MealBuilderPage />}
      </div>
    </div>
  );
}
