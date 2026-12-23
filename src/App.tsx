import { lazy, Suspense, type ReactElement } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Loader2 } from 'lucide-react';
import { AppNav } from '@/components/AppNav';
import { Notice } from '@/components/ui/notice';
import { api, errorMessage, qk } from '@/lib/ipc';
import { useNav, type ToolView, type View } from '@/lib/nav';
import type { OnboardingState } from '@/lib/types';
import { CookMode } from '@/features/cook/CookMode';
import { useCook } from '@/features/cook/store';
import { HomePage } from '@/features/home/HomePage';
import { MorePage, ToolHeader } from '@/features/more/MorePage';
import { ProgressPage } from '@/features/progress/ProgressPage';
import { RecipeDetail } from '@/features/recipes/RecipeDetail';
import { RecipesPage } from '@/features/recipes/RecipesPage';
import { ListPage } from '@/features/shopping/ListPage';
import { QuickStart } from '@/features/start/QuickStart';
import { WeekPage } from '@/features/week/WeekPage';

// Herramientas de «Más»: se cargan al abrirlas.
const Wizard = lazy(() => import('@/features/onboarding/Wizard').then((m) => ({ default: m.Wizard })));
const FoodDbPage = lazy(() => import('@/features/food-db/FoodDbPage').then((m) => ({ default: m.FoodDbPage })));
const MealBuilderPage = lazy(() => import('@/features/meal-builder/MealBuilderPage').then((m) => ({ default: m.MealBuilderPage })));
const PreferencesPage = lazy(() => import('@/features/preferences/PreferencesPage').then((m) => ({ default: m.PreferencesPage })));
const GeneratorPage = lazy(() => import('@/features/generator/GeneratorPage').then((m) => ({ default: m.GeneratorPage })));
const PlannerPage = lazy(() => import('@/features/planner/PlannerPage').then((m) => ({ default: m.PlannerPage })));
const ShoppingPage = lazy(() => import('@/features/shopping/ShoppingPage').then((m) => ({ default: m.ShoppingPage })));
const PrepPage = lazy(() => import('@/features/prep/PrepPage').then((m) => ({ default: m.PrepPage })));
const DashboardPage = lazy(() => import('@/features/dashboard/DashboardPage').then((m) => ({ default: m.DashboardPage })));
const ReportsPage = lazy(() => import('@/features/reports/ReportsPage').then((m) => ({ default: m.ReportsPage })));
const DataPage = lazy(() => import('@/features/data/DataPage').then((m) => ({ default: m.DataPage })));

const Spinner = () => <div className="flex h-full items-center justify-center text-muted"><Loader2 className="animate-spin" /></div>;

function tool(view: ToolView, state: OnboardingState, go: (v: View) => void): ReactElement {
  switch (view) {
    case 'onboarding': return <Wizard state={state} />;
    case 'foods': return <FoodDbPage />;
    case 'prefs': return <PreferencesPage />;
    case 'meals': return <MealBuilderPage />;
    case 'generator': return <GeneratorPage onOpenBuilder={() => go('meals')} />;
    case 'planner': return <PlannerPage onOpenGenerator={() => go('generator')} />;
    case 'shopping': return <ShoppingPage />;
    case 'prep': return <PrepPage />;
    case 'dashboard': return <DashboardPage />;
    case 'reports': return <ReportsPage />;
    case 'data': return <DataPage onReset={() => go('home')} />;
  }
}

function Screen({ view, state }: { view: View; state: OnboardingState }) {
  const go = useNav((s) => s.go);
  switch (view) {
    case 'home': return <main className="h-full"><HomePage /></main>;
    case 'recipes': return <main className="h-full"><RecipesPage /></main>;
    case 'week': return <main className="h-full"><WeekPage /></main>;
    case 'list': return <main className="h-full"><ListPage /></main>;
    case 'progress': return <main className="h-full"><ProgressPage /></main>;
    case 'more': return <main className="h-full"><MorePage /></main>;
    default:
      // Las herramientas marcan su propia zona principal.
      return (
        <div className="flex h-full flex-col">
          <ToolHeader view={view} />
          <div className="min-h-0 flex-1 overflow-auto"><Suspense fallback={<Spinner />}>{tool(view, state, go)}</Suspense></div>
        </div>
      );
  }
}

export function App() {
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const { view, recipe, go, closeRecipe } = useNav();
  const cooking = useCook((s) => s.session);
  if (state.error) return <div className="p-10"><Notice tone="danger">No se pudo abrir la base de datos local: {errorMessage(state.error)}</Notice></div>;
  if (!state.data) return <Spinner />;
  if (!state.data.completedAt) return <QuickStart state={state.data} />;
  return (
    <div className="flex h-full">
      <AppNav current={view} onSelect={go} />
      <div className="min-w-0 flex-1 overflow-auto"><Screen view={view} state={state.data} /></div>
      {recipe && <RecipeDetail key={recipe.id} open={recipe} onClose={closeRecipe} />}
      {cooking && <CookMode key={`${cooking.recipeId}-${cooking.entryId}`} session={cooking} />}
    </div>
  );
}
