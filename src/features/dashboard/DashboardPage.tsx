import { useState } from 'react';
import { Segmented } from '@/components/ui/choice';
import { BodyView } from './BodyView';
import { CompareView } from './CompareView';
import { HistoryView } from './HistoryView';
import { TodayView } from './TodayView';
import { todayIso } from './format';

type Tab = 'today' | 'history' | 'compare' | 'body';
const TABS: { value: Tab; label: string }[] = [
  { value: 'today', label: 'Día' },
  { value: 'history', label: 'Historial' },
  { value: 'compare', label: 'Plan vs real' },
  { value: 'body', label: 'Medidas' },
];

/** Panel de nutrición (Fase 9): planificado frente a lo realmente registrado. */
export function DashboardPage() {
  const [tab, setTab] = useState<Tab>('today');
  const [date, setDate] = useState(todayIso());
  return (
    <div className="mx-auto flex max-w-6xl flex-col gap-4 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-semibold">Panel de nutrición</h1>
        <Segmented<Tab> label="Sección del panel" value={tab} onChange={setTab} options={TABS} />
      </div>
      {tab === 'today' && <TodayView date={date} onDate={setDate} />}
      {tab === 'history' && <HistoryView />}
      {tab === 'compare' && <CompareView />}
      {tab === 'body' && <BodyView />}
    </div>
  );
}
