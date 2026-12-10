import { useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { DndContext, KeyboardSensor, PointerSensor, closestCenter, useSensor, useSensors, type DragEndEvent } from '@dnd-kit/core';
import { SortableContext, arrayMove, sortableKeyboardCoordinates, useSortable, verticalListSortingStrategy } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import { ChevronDown, GripVertical, Minus, Plus, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Card, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { Slider } from '@/components/ui/slider';
import { api, errorMessage } from '@/lib/ipc';
import { MEAL_TYPES } from '@/lib/labels';
import { NUTRIENT_KEYS, type MealInput, type MealPlan, type MealType, type NutrientKey, type NutrientValues } from '@/lib/types';
import { fmt } from '@/lib/utils';
import { StepLayout } from '../StepLayout';
import { useSaveStep, type StepProps } from '../useStep';

const MIN_MEALS = 2;
const MAX_MEALS = 6;
const EMPTY: NutrientValues = { energyKcal: null, proteinG: null, carbsG: null, fatG: null, fiberG: null, vegetablesG: null, fruitG: null };
const NUTRIENT_LABEL: Record<NutrientKey, [string, string]> = {
  energyKcal: ['Energía', 'kcal'], proteinG: ['Proteína', 'g'], carbsG: ['HC', 'g'], fatG: ['Grasa', 'g'],
  fiberG: ['Fibra', 'g'], vegetablesG: ['Verdura', 'g'], fruitG: ['Fruta', 'g'],
};

type Row = MealInput & { key: string };
let seq = 0;
const key = () => `m${++seq}`;

/** Plantillas de partida por número de comidas; reparto vacío: lo decide el usuario. */
const TEMPLATE: [string, string, MealType][] = [
  ['Desayuno', '08:00', 'breakfast'],
  ['Comida principal', '13:00', 'main_meal'],
  ['Snack', '16:30', 'snack'],
  ['Cena', '19:00', 'dinner'],
  ['Pre-entreno', '18:00', 'pre_workout'],
  ['Post-entreno', '20:30', 'post_workout'],
];
function newRow(i: number): Row {
  const [name, timeHhmm, mealType] = TEMPLATE[i % TEMPLATE.length];
  return { key: key(), name, timeHhmm, mealType, energySharePct: null, manual: { ...EMPTY } };
}
/** Siguiente plantilla cuyo tipo aún no está en el día (si están todos, la primera). */
function nextRow(rows: Row[]): Row {
  const used = new Set(rows.map((r) => r.mealType));
  const i = TEMPLATE.findIndex(([, , t]) => !used.has(t));
  return newRow(i < 0 ? 0 : i);
}
/** Mismo % del día para cada comida, con un decimal; la última recibe el resto hasta 100 %. */
function equalShares(n: number): number[] {
  const each = Math.floor(1000 / n) / 10;
  return Array.from({ length: n }, (_, i) => (i === n - 1 ? Math.round((100 - each * (n - 1)) * 10) / 10 : each));
}
/** Horario por defecto: desayuno, comida principal y cena. */
const DEFAULT_ROWS = [0, 1, 3];

export function MealsStep({ initial, hasTargets, next, back, editing }: StepProps & { initial: MealPlan | null; hasTargets: boolean }) {
  const [rows, setRows] = useState<Row[]>(() =>
    initial?.meals.length
      ? initial.meals.map(({ name, timeHhmm, mealType, energySharePct, manual }) => ({ key: key(), name, timeHhmm, mealType, energySharePct, manual }))
      : DEFAULT_ROWS.map(newRow),
  );
  const { busy, error, run } = useSaveStep(next);
  const meals: MealInput[] = useMemo(() => rows.map((r) => ({ name: r.name, timeHhmm: r.timeHhmm, mealType: r.mealType, energySharePct: r.energySharePct, manual: r.manual })), [rows]);
  const preview = useQuery({
    queryKey: ['meal-preview', meals],
    queryFn: () => api.previewMealPlan(meals),
    retry: false,
    placeholderData: (p) => p,
  });
  const sensors = useSensors(useSensor(PointerSensor), useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }));

  const update = (k: string, patch: Partial<MealInput>) => setRows((rs) => rs.map((r) => (r.key === k ? { ...r, ...patch } : r)));
  function onDragEnd(e: DragEndEvent) {
    if (!e.over || e.active.id === e.over.id) return;
    setRows((rs) => arrayMove(rs, rs.findIndex((r) => r.key === e.active.id), rs.findIndex((r) => r.key === e.over!.id)));
  }
  const plan = preview.data;
  const previewError = preview.error ? errorMessage(preview.error) : null;

  return (
    <StepLayout
      title="¿Cuántas comidas haces al día?"
      subtitle="Entre 2 y 6. Ordénalas arrastrando y reparte tus objetivos diarios entre ellas; lo que no asignes queda libre."
      onBack={back}
      busy={busy}
      error={error}
      submitLabel={editing ? 'Guardar' : 'Siguiente'}
      onSubmit={() => void run(() => api.saveMealSchedule(meals))}
    >
      <Card className="flex items-center gap-4">
        <span className="font-medium">Comidas al día</span>
        <Button variant="outline" size="icon" aria-label="Quitar comida" disabled={rows.length <= MIN_MEALS} onClick={() => setRows((r) => r.slice(0, -1))}><Minus /></Button>
        <span className="w-8 text-center text-2xl font-semibold tabular-nums" aria-live="polite">{rows.length}</span>
        <Button variant="outline" size="icon" aria-label="Añadir comida" disabled={rows.length >= MAX_MEALS} onClick={() => setRows((r) => [...r, nextRow(r)])}><Plus /></Button>
        {rows.length >= MAX_MEALS && <span className="text-sm text-muted">Máximo 6 comidas.</span>}
        {hasTargets && (
          <Button
            variant="outline"
            size="sm"
            className="ml-auto"
            onClick={() => {
              const shares = equalShares(rows.length);
              setRows((rs) => rs.map((r, i) => ({ ...r, energySharePct: shares[i] })));
            }}
          >
            Repartir por igual
          </Button>
        )}
      </Card>

      {!hasTargets && <Notice>Aún no tienes objetivos diarios: podrás repartirlos cuando los definas.</Notice>}

      <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={onDragEnd}>
        <SortableContext items={rows.map((r) => r.key)} strategy={verticalListSortingStrategy}>
          <ol className="flex flex-col gap-3" aria-label="Comidas del día">
            {rows.map((r, i) => (
              <MealRow key={r.key} row={r} computed={plan?.meals[i]?.targets} canRemove={rows.length > MIN_MEALS} hasTargets={hasTargets}
                onChange={(p) => update(r.key, p)} onRemove={() => setRows((rs) => rs.filter((x) => x.key !== r.key))} />
            ))}
          </ol>
        </SortableContext>
      </DndContext>

      {previewError && <Notice tone="danger">{previewError}</Notice>}
      {hasTargets && plan && (
        <Card>
          <CardTitle className="mb-2">Sin asignar</CardTitle>
          <p className="mb-3 text-sm text-muted">Repartido: {fmt(plan.allocatedSharePct, 1)} % del día.</p>
          <dl className="grid grid-cols-4 gap-3 text-sm lg:grid-cols-7">
            {NUTRIENT_KEYS.filter((k) => plan.unallocated[k] != null).map((k) => (
              <div key={k} className="rounded-xl bg-paper px-3 py-2">
                <dt className="text-xs text-muted">{NUTRIENT_LABEL[k][0]}</dt>
                <dd className="font-semibold tabular-nums">{fmt(plan.unallocated[k])} {NUTRIENT_LABEL[k][1]}</dd>
              </div>
            ))}
          </dl>
        </Card>
      )}
    </StepLayout>
  );
}

function MealRow({ row, computed, canRemove, hasTargets, onChange, onRemove }: {
  row: Row; computed?: NutrientValues; canRemove: boolean; hasTargets: boolean; onChange: (p: Partial<MealInput>) => void; onRemove: () => void;
}) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({ id: row.key });
  const [open, setOpen] = useState(false);
  return (
    <li ref={setNodeRef} style={{ transform: CSS.Transform.toString(transform), transition }} className={isDragging ? 'z-10 opacity-80' : ''}>
      <Card className="flex flex-col gap-3 p-4">
        <div className="flex items-center gap-3">
          <button type="button" className="cursor-grab rounded-lg p-1.5 text-muted hover:bg-brand-soft" aria-label={`Mover ${row.name}`} {...attributes} {...listeners}>
            <GripVertical className="size-5" />
          </button>
          <Input aria-label="Nombre de la comida" className="h-10 max-w-56 font-medium" value={row.name} onChange={(e) => onChange({ name: e.target.value })} />
          <Input aria-label={`Hora de ${row.name}`} type="time" className="h-10 w-32" value={row.timeHhmm} onChange={(e) => onChange({ timeHhmm: e.target.value })} />
          <select aria-label={`Tipo de ${row.name}`} className="h-10 rounded-xl border border-line bg-card px-3 text-sm" value={row.mealType} onChange={(e) => onChange({ mealType: e.target.value as MealType })}>
            {(Object.keys(MEAL_TYPES) as MealType[]).map((t) => <option key={t} value={t}>{MEAL_TYPES[t]}</option>)}
          </select>
          <div className="flex-1" />
          {computed?.energyKcal != null && <span className="text-sm font-semibold tabular-nums">{fmt(computed.energyKcal)} kcal</span>}
          <Button variant="ghost" size="icon" aria-label={`Eliminar ${row.name}`} disabled={!canRemove} onClick={onRemove}><Trash2 /></Button>
        </div>
        {hasTargets && (
          <div className="flex items-center gap-4 pl-11">
            <span className="w-40 text-sm text-muted">Del día: <strong className="text-ink">{row.energySharePct == null ? 'sin asignar' : `${fmt(row.energySharePct, 1)} %`}</strong></span>
            <Slider className="max-w-sm" label={`Porcentaje del día para ${row.name}`} min={0} max={100} step={5} value={[row.energySharePct ?? 0]} onValueChange={([v]) => onChange({ energySharePct: v === 0 ? null : v })} />
            <button type="button" className="ml-auto flex items-center gap-1 text-xs text-muted hover:text-ink" aria-expanded={open} onClick={() => setOpen(!open)}>
              Ajustar a mano <ChevronDown className={`size-3.5 transition-transform ${open ? 'rotate-180' : ''}`} />
            </button>
          </div>
        )}
        {hasTargets && open && (
          <div className="grid grid-cols-4 gap-2 pl-11 lg:grid-cols-7">
            {NUTRIENT_KEYS.map((k) => (
              <label key={k} className="flex flex-col gap-1 text-xs text-muted">
                {NUTRIENT_LABEL[k][0]} ({NUTRIENT_LABEL[k][1]})
                <Input className="h-9" inputMode="decimal" placeholder={computed?.[k] != null ? fmt(computed[k]) : 'por %'}
                  value={row.manual[k] == null ? '' : String(row.manual[k])}
                  onChange={(e) => {
                    const s = e.target.value.replace(',', '.').trim();
                    const n = s === '' ? null : Number(s);
                    if (n === null || Number.isFinite(n)) onChange({ manual: { ...row.manual, [k]: n } });
                  }} />
              </label>
            ))}
            <p className="col-span-full text-xs text-muted">Vacío = se calcula con el porcentaje. Un valor escrito tiene prioridad.</p>
          </div>
        )}
      </Card>
    </li>
  );
}
