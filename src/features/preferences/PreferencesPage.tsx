import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Ban, Brain, ChefHat, Home, ListFilter, Utensils } from 'lucide-react';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import { pk, prefApi } from '@/lib/preferences';
import { cn } from '@/lib/utils';
import { FoodsTab } from './FoodsTab';
import { ExclusionsTab, LearningTab, PantryTab, PrepTab, RulesTab } from './Tabs';

type Tab = 'foods' | 'rules' | 'exclusions' | 'pantry' | 'prep' | 'learning';

/** Gestor de preferencias (Fase 5): todo lo que decide qué alimentos se usan, editable a mano. */
export function PreferencesPage() {
  const [tab, setTab] = useState<Tab>('foods');
  const ov = useQuery({ queryKey: pk.overview, queryFn: prefApi.overview, staleTime: 0 });
  const tabs: { id: Tab; label: string; icon: typeof Utensils; badge?: number }[] = [
    { id: 'foods', label: 'Alimentos', icon: Utensils },
    { id: 'rules', label: 'Categorías y marcas', icon: ListFilter },
    { id: 'exclusions', label: 'Exclusiones', icon: Ban, badge: ov.data?.exclusions.length },
    { id: 'pantry', label: 'Despensa', icon: Home, badge: ov.data?.pantry.length },
    { id: 'prep', label: 'Preparación', icon: ChefHat },
    { id: 'learning', label: 'Aprendizaje', icon: Brain, badge: ov.data?.pendingSuggestions },
  ];
  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-4 p-6">
      <header>
        <h1 className="text-xl font-semibold">Preferencias alimentarias</h1>
        <p className="text-sm text-muted">Decide qué alimentos puede usar el constructor de platos. Las exclusiones estrictas se aplican siempre; las preferencias solo ordenan.</p>
      </header>
      {ov.data?.needsReview && (
        <Notice tone="warn">Tienes alergias, un patrón dietético o exclusiones por alérgeno u origen. Los registros importados sin revisar quedan bloqueados hasta que revises sus alérgenos (Alimentos → seleccionar → «Revisar alérgenos»).</Notice>
      )}
      <div role="tablist" aria-label="Secciones de preferencias" className="flex flex-wrap gap-1 border-b border-line pb-2">
        {tabs.map((t) => (
          <button
            key={t.id}
            role="tab"
            aria-selected={tab === t.id}
            onClick={() => setTab(t.id)}
            className={cn('flex items-center gap-1.5 rounded-full px-3 py-1.5 text-sm', tab === t.id ? 'bg-brand-soft font-semibold text-brand' : 'text-muted hover:text-ink')}
          >
            <t.icon className="size-4" /> {t.label}
            {!!t.badge && <span className="rounded-full bg-accent px-1.5 text-[10px] text-white">{t.badge}</span>}
          </button>
        ))}
      </div>
      {ov.error && <Notice tone="danger">{errorMessage(ov.error)}</Notice>}
      {tab === 'foods' ? <FoodsTab /> : ov.data && (
        tab === 'rules' ? <RulesTab ov={ov.data} />
          : tab === 'exclusions' ? <ExclusionsTab ov={ov.data} />
            : tab === 'pantry' ? <PantryTab ov={ov.data} />
              : tab === 'prep' ? <PrepTab ov={ov.data} />
                : <LearningTab ov={ov.data} />
      )}
    </div>
  );
}
