import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { ArrowLeftRight, ChevronDown, Lock, LockOpen, X } from 'lucide-react';
import { Slider } from '@/components/ui/slider';
import type { CulinaryRole, IngredientResult } from '@/lib/engine';
import { fmt, foodApi, PREP_STATES, type PreparationState } from '@/lib/foodDb';
import { ROLES, ROLE_ORDER, type MealDraft } from '@/lib/meals';
import { prefApi, type Verdict } from '@/lib/preferences';
import { VerdictBadges } from '@/features/preferences/shared';
import { SubstitutePanel } from './SubstitutePanel';
import { cn } from '@/lib/utils';
import { fk } from '@/features/food-db/queries';
import { lookFor } from './plate/look';
import { useBuilder, type DraftItem } from './store';
import { portionLabelEs } from '@/lib/portionLabel';

const RAW_LIKE: PreparationState[] = ['raw'];
const COOKED_LIKE: PreparationState[] = ['cooked', 'boiled', 'grilled', 'roasted', 'fried'];

function value(r: IngredientResult | undefined, ...codes: string[]): number | null {
  for (const c of codes) {
    const a = r?.nutrients.find((n) => n.code === c);
    if (a && a.status !== 'missing' && a.value != null) return a.value;
  }
  return null;
}

function parse(s: string): number | null {
  const n = Number(s.replace(',', '.').trim());
  return s.trim() === '' || !Number.isFinite(n) ? null : n;
}

/** Campo numérico con texto local: se puede vaciar y reescribir; solo confirma valores > 0. */
function AmountInput({ label, value, disabled, onCommit }: { label: string; value: number; disabled: boolean; onCommit: (n: number) => void }) {
  const shown = String(Math.round(value * 100) / 100).replace('.', ',');
  const [text, setText] = useState<string | null>(null);
  // Si el valor cambió desde fuera (p. ej. «Aplicar» una optimización) con el campo aún enfocado,
  // manda el valor nuevo y no el texto antiguo.
  const typed = text != null ? parse(text) : null;
  const display = text != null && typed != null && Math.abs(typed - value) < 1e-9 ? text : text != null && typed == null ? text : shown;
  return (
    <input
      aria-label={label}
      inputMode="decimal"
      disabled={disabled}
      className="h-9 w-20 rounded-lg border border-line bg-card px-2 text-right text-sm tabular-nums disabled:bg-transparent"
      value={display}
      onFocus={() => setText(shown)}
      onBlur={() => setText(null)}
      onChange={(e) => {
        setText(e.target.value);
        const n = parse(e.target.value);
        if (n != null && n > 0) onCommit(n);
      }}
    />
  );
}

/** Ingrediente del plato: cantidad, unidad, estado pesado, rol, candado y detalle del motor. */
export function IngredientCard({ item, result, error, verdict, draft, position }: {
  item: DraftItem; result?: IngredientResult; error?: string; verdict?: Verdict; draft: MealDraft; position: number;
}) {
  const { setQuantity, setRole, toggleLock, remove } = useBuilder();
  const [open, setOpen] = useState(false);
  const [subs, setSubs] = useState(false);
  const blocked = verdict != null && !verdict.allowed;
  const unavailable = verdict?.availability === 'unavailable';
  const detail = useQuery({ queryKey: fk.food(item.food.id), queryFn: () => foodApi.get(item.food.id) });
  const portions = detail.data?.portions ?? [];
  const q = item.quantity;
  const isPortion = q.unit === 'portion';
  const locked = item.locked;
  const look = lookFor(item.food.name, item.role, item.food.id);
  const unitValue = isPortion ? `portion:${q.portionLabel ?? ''}` : q.unit;
  const max = isPortion ? Math.max(5, q.amount * 2) : Math.max(500, Math.ceil((q.amount * 2) / 50) * 50);
  const step = isPortion ? 0.25 : 5;
  const recordState = item.food.preparationState;
  const altState: PreparationState | null = RAW_LIKE.includes(recordState) ? 'cooked' : COOKED_LIKE.includes(recordState) ? 'raw' : null;
  const weighedOther = q.weighedState != null && q.weighedState !== recordState;
  const unitLabel = isPortion ? (q.portionLabel ? portionLabelEs(q.portionLabel) : 'ración') : q.unit;

  return (
    <li
      className={cn(
        'rounded-2xl border bg-card p-3 shadow-[0_1px_2px_rgba(28,36,32,0.04)] transition',
        locked ? 'border-brand/40 bg-brand-soft/40' : 'border-line',
        error && 'border-warn',
        blocked && 'border-danger/50',
      )}
      aria-label={item.food.name}
    >
      <div className="flex items-start gap-2.5">
        <span className="mt-1 size-3.5 shrink-0 rounded-full ring-2 ring-white" style={{ background: look.color }} aria-hidden />
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-semibold" title={item.food.name}>{item.food.name}</p>
          <p className="truncate text-xs text-muted">
            Registro {PREP_STATES[recordState].toLowerCase()} · {item.food.sourceName}
          </p>
          {verdict && (blocked || unavailable || verdict.level !== 'neutral' || verdict.inPantry || verdict.warnings.length > 0) && (
            <div className="mt-1"><VerdictBadges v={verdict} compact /></div>
          )}
        </div>
        <button
          type="button"
          disabled={locked}
          onClick={() => setSubs((o) => !o)}
          aria-expanded={subs}
          aria-label={`Sustituir ${item.food.name}`}
          title="Ver alternativas"
          className={cn('flex size-8 shrink-0 items-center justify-center rounded-full disabled:opacity-30', blocked || unavailable ? 'bg-warn-soft text-warn' : 'text-muted hover:bg-brand-soft')}
        >
          <ArrowLeftRight className="size-4" />
        </button>
        <button
          type="button"
          onClick={() => toggleLock(item.key)}
          aria-pressed={locked}
          aria-label={locked ? `Desbloquear ${item.food.name}` : `Bloquear ${item.food.name}`}
          title={locked ? 'Bloqueado: la cantidad no cambia' : 'Bloquear ingrediente y cantidad'}
          className={cn('flex size-8 shrink-0 items-center justify-center rounded-full', locked ? 'bg-brand text-white' : 'text-muted hover:bg-brand-soft')}
        >
          {locked ? <Lock className="size-4" /> : <LockOpen className="size-4" />}
        </button>
        <button
          type="button"
          disabled={locked}
          onClick={() => {
            remove(item.key);
            // Aprendizaje (si está activado en Preferencias); sin efecto si no.
            void prefApi.recordEvent('food_removed', item.food.id).catch(() => {});
          }}
          aria-label={`Quitar ${item.food.name}`}
          className="flex size-8 shrink-0 items-center justify-center rounded-full text-muted hover:bg-danger-soft hover:text-danger disabled:opacity-30"
        >
          <X className="size-4" />
        </button>
      </div>

      {blocked && (
        <p role="alert" className="mt-2 rounded-lg bg-danger-soft px-2 py-1.5 text-xs text-danger">
          Este ingrediente no está permitido por tus exclusiones: no se podrá guardar el plato. Sustitúyelo o quítalo.
        </p>
      )}
      {subs && <SubstitutePanel item={item} draft={draft} position={position} onClose={() => setSubs(false)} />}

      <div className="mt-3 flex items-center gap-2">
        <AmountInput
          label={`Cantidad de ${item.food.name}`}
          disabled={locked}
          value={q.amount}
          onCommit={(n) => setQuantity(item.key, { amount: n })}
        />
        <select
          aria-label={`Unidad de ${item.food.name}`}
          disabled={locked}
          className="h-9 max-w-[9rem] rounded-lg border border-line bg-card px-2 text-sm disabled:bg-transparent"
          value={unitValue}
          onChange={(e) => {
            const v = e.target.value;
            if (v.startsWith('portion:')) setQuantity(item.key, { unit: 'portion', portionLabel: v.slice(8), amount: 1 });
            else setQuantity(item.key, { unit: v as 'g' | 'ml', portionLabel: null, amount: 100 });
          }}
        >
          <option value={item.food.basis === 'per_100ml' ? 'ml' : 'g'}>{item.food.basis === 'per_100ml' ? 'ml' : 'g'}</option>
          {portions.map((p) => (
            <option key={p.label} value={`portion:${p.label}`}>{portionLabelEs(p.label)} ({fmt(p.gramWeight)} g)</option>
          ))}
        </select>
        <Slider
          className="flex-1"
          label={`Ajustar ${item.food.name}`}
          min={isPortion ? 0.25 : 5}
          max={max}
          step={step}
          disabled={locked}
          value={[q.amount]}
          onValueChange={([v]) => setQuantity(item.key, { amount: v })}
        />
      </div>

      <div className="mt-2 flex flex-wrap items-center gap-1.5">
        {(isPortion ? [0.5, 1, 2] : [50, 100, 150, 200]).map((v) => (
          <button
            key={v}
            type="button"
            disabled={locked}
            onClick={() => setQuantity(item.key, { amount: v })}
            className={cn('rounded-full border px-2.5 py-0.5 text-xs disabled:opacity-40', q.amount === v ? 'border-brand bg-brand-soft text-brand' : 'border-line text-muted hover:border-brand/40')}
          >
            {isPortion ? `${fmt(v, 2)} ${unitLabel}` : `${v} g`}
          </button>
        ))}
        {!isPortion && portions.slice(0, 2).map((p) => (
          <button
            key={p.label}
            type="button"
            disabled={locked}
            onClick={() => setQuantity(item.key, { unit: 'portion', portionLabel: p.label, amount: 1 })}
            className="rounded-full border border-dashed border-line px-2.5 py-0.5 text-xs text-muted hover:border-brand/40 disabled:opacity-40"
          >
            1 {portionLabelEs(p.label)}
          </button>
        ))}
      </div>

      <div className="mt-2 grid grid-cols-[1fr_auto] items-center gap-2 text-xs">
        <label className="flex items-center gap-1.5 text-muted">
          Rol
          <select
            aria-label={`Rol culinario de ${item.food.name}`}
            className="h-7 rounded-md border border-line bg-card px-1.5 text-xs text-ink"
            value={item.role ?? ''}
            onChange={(e) => setRole(item.key, (e.target.value || null) as CulinaryRole | null)}
          >
            <option value="">Sin clasificar</option>
            {ROLE_ORDER.map((r) => <option key={r} value={r}>{ROLES[r]}</option>)}
          </select>
          {item.roleSuggested && <span className="rounded bg-line/60 px-1 text-[10px]">sugerido</span>}
        </label>
        {altState && (
          <label className="flex items-center gap-1.5 text-muted">
            <input
              type="checkbox"
              disabled={locked}
              checked={weighedOther}
              onChange={(e) => setQuantity(item.key, { weighedState: e.target.checked ? altState : null, userYieldPct: e.target.checked ? q.userYieldPct : null })}
            />
            Pesado {PREP_STATES[altState].toLowerCase()}
          </label>
        )}
      </div>
      {weighedOther && (
        <label className="mt-2 flex items-center gap-2 text-xs text-muted">
          Tu rendimiento de cocción (opcional)
          <input
            inputMode="decimal"
            disabled={locked}
            placeholder="%"
            className="h-7 w-16 rounded-md border border-line bg-card px-1.5 text-right text-xs"
            value={q.userYieldPct ?? ''}
            onChange={(e) => setQuantity(item.key, { userYieldPct: parse(e.target.value) })}
          />
          <span>masa cocinada / cruda × 100</span>
        </label>
      )}

      {error ? (
        <p role="alert" className="mt-2 rounded-lg bg-warn-soft px-2 py-1.5 text-xs text-warn">{error}</p>
      ) : (
        <button type="button" onClick={() => setOpen((o) => !o)} className="mt-2 flex w-full items-center gap-2 text-left text-xs text-muted" aria-expanded={open}>
          <span className="tabular-nums">
            <b className="font-semibold text-ink">{fmt(result?.edibleAsWeighed)} {item.food.basis === 'per_100ml' ? 'ml' : 'g'}</b> comestibles · {fmt(value(result, 'energy_kcal'))} kcal · P {fmt(value(result, 'protein'), 1)} · HC {fmt(value(result, 'carbohydrate_available', 'carbohydrate_label', 'carbohydrate_total'), 1)} · G {fmt(value(result, 'fat_total'), 1)} · F {fmt(value(result, 'fiber'), 1)} g
          </span>
          <ChevronDown className={cn('ml-auto size-3.5 shrink-0 transition', open && 'rotate-180')} />
        </button>
      )}
      {open && result && (
        <div className="mt-2 space-y-1 rounded-lg bg-paper px-2 py-1.5 text-[11px] text-muted">
          <p>Registro: {result.food.name} ({result.food.sourceId}{result.food.sourceFoodId ? ` · ${result.food.sourceFoodId}` : ''})</p>
          {result.steps.map((s, k) => <p key={k}>· {s.note} <span className="text-muted/70">({s.origin})</span></p>)}
          {result.warnings.map((w, k) => <p key={`w${k}`} className="text-warn">· {w}</p>)}
          {value(result, 'energy_kcal') == null && <p>Sin dato de energía en el registro: no cuenta como 0.</p>}
        </div>
      )}
    </li>
  );
}
