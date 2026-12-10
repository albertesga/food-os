import { useQuery } from '@tanstack/react-query';
import { ArrowDown, ArrowUp, Equal, Info, Minus } from 'lucide-react';
import type { CulinaryRole, MealResult, Total } from '@/lib/engine';
import { fmt } from '@/lib/foodDb';
import { api, qk } from '@/lib/ipc';
import { DEVIATION, METRICS, ROLES, type DeviationStatus, type MealEvaluation, type TargetMetric } from '@/lib/meals';
import { cn } from '@/lib/utils';
import { ROLE_COLORS } from './colors';
import { useBuilder } from './store';

const MACRO_COLORS = { protein: 'var(--color-protein)', carbohydrate: 'var(--color-carbs)', fat: 'var(--color-fat)' } as const;
const MACRO_LABELS = { protein: 'Proteína', carbohydrate: 'Hidratos', fat: 'Grasa' } as const;

function find(list: Total[], ...codes: string[]): Total | undefined {
  for (const c of codes) {
    const t = list.find((x) => x.code === c);
    if (t && t.status !== 'missing') return t;
  }
  return list.find((x) => x.code === codes[0]);
}

function Partial({ t }: { t?: Total }) {
  if (!t || t.status !== 'partial') return null;
  return <span className="ml-1 text-[10px] text-warn" title={`Sin dato en ${t.missingIn.length} ingrediente(s): suma parcial`}>parcial</span>;
}

function Section({ title, hint, children, label }: { title: string; hint?: string; children: React.ReactNode; label: string }) {
  return (
    <section aria-label={label} className="rounded-2xl border border-line bg-card p-4">
      <h3 className="text-sm font-semibold">{title}</h3>
      {hint && <p className="mb-3 text-xs text-muted">{hint}</p>}
      {children}
    </section>
  );
}

function Totals({ r }: { r: MealResult }) {
  const ps = r.perServing;
  const kcal = find(ps, 'energy_kcal');
  const rows: [string, Total | undefined][] = [
    ['Proteína', find(ps, 'protein')],
    ['Hidratos', find(ps, 'carbohydrate_available', 'carbohydrate_label', 'carbohydrate_total')],
    ['Grasa', find(ps, 'fat_total')],
    ['Fibra', find(ps, 'fiber')],
  ];
  return (
    <div className="rounded-2xl bg-brand p-4 text-white">
      <p className="text-xs uppercase tracking-wide text-white/70">{r.servings > 1 ? `Por ración (de ${fmt(r.servings, 2)})` : 'Total del plato'}</p>
      <p className="text-4xl font-semibold tabular-nums">
        {fmt(kcal?.value, 0)} <span className="text-base font-normal text-white/70">kcal</span>
        {kcal?.status === 'partial' && <span className="ml-2 align-middle text-xs font-normal text-accent-soft">suma parcial</span>}
      </p>
      <dl className="mt-3 grid grid-cols-4 gap-2 text-center">
        {rows.map(([label, t]) => (
          <div key={label} className="rounded-xl bg-white/10 px-1 py-2">
            <dt className="text-[11px] text-white/70">{label}</dt>
            <dd className="text-sm font-semibold tabular-nums">{fmt(t?.value, 1)} g{t?.status === 'partial' && '*'}</dd>
          </div>
        ))}
      </dl>
      {rows.some(([, t]) => t?.status === 'partial') && <p className="mt-2 text-[11px] text-white/70">* Algún ingrediente no tiene dato: suma parcial (nunca se cuenta como 0).</p>}
    </div>
  );
}

/** Visualización A: % de la energía de proteína + HC + grasa, con g y kcal. */
function Macros({ r }: { r: MealResult }) {
  const e = r.energy;
  const keys = ['carbohydrate', 'protein', 'fat'] as const;
  const known = keys.every((k) => e[k].pctOfMacroEnergy != null);
  return (
    <Section label="Distribución de macronutrientes" title="A · Distribución de macros" hint={`% de la ${e.denominatorLabel.toLowerCase()} (${fmt(e.denominatorKcal)} kcal${r.servings > 1 ? ', comida completa' : ''}).`}>
      <div className="flex h-3 overflow-hidden rounded-full bg-line" aria-hidden>
        {known && keys.map((k) => <div key={k} style={{ width: `${e[k].pctOfMacroEnergy}%`, background: MACRO_COLORS[k] }} />)}
      </div>
      <table className="mt-3 w-full text-sm">
        <thead className="text-xs text-muted">
          <tr><th className="text-left font-normal">Macro</th><th className="text-right font-normal">g</th><th className="text-right font-normal">kcal</th><th className="text-right font-normal">% energía</th></tr>
        </thead>
        <tbody>
          {keys.map((k) => (
            <tr key={k}>
              <td className="py-0.5"><span className="mr-2 inline-block size-2.5 rounded-full" style={{ background: MACRO_COLORS[k] }} />{MACRO_LABELS[k]}</td>
              <td className="text-right tabular-nums">{fmt(e[k].grams.value, 1)}<Partial t={e[k].grams} /></td>
              <td className="text-right tabular-nums">{fmt(e[k].kcal)}</td>
              <td className="text-right tabular-nums">{e[k].pctOfMacroEnergy == null ? '—' : `${fmt(e[k].pctOfMacroEnergy, 1)} %`}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="mt-2 text-[11px] text-muted">
        Factores 4 / 4 / 9 kcal/g (Reglamento UE 1169/2011, anexo XIV). Energía declarada por las fuentes: {fmt(e.declaredEnergyKcal.value)} kcal
        {e.differenceKcal != null && Math.abs(e.differenceKcal) >= 1 && ` (diferencia ${fmt(e.differenceKcal)} kcal: fibra, alcohol o factores propios de la fuente)`}.
        No existe un reparto universalmente óptimo.
      </p>
      {e.carbBasis.includes('total') && <p className="mt-1 text-[11px] text-muted">Algunos registros solo traen HC totales (incluyen fibra).</p>}
    </Section>
  );
}

/** Visualización B: composición por rol culinario principal, en peso comestible. */
function Composition({ r }: { r: MealResult }) {
  const p = r.plate;
  const rows = [
    ...p.groups.map((g) => ({ key: g.role as CulinaryRole | 'unclassified', grams: g.grams, pct: g.pct })),
    ...(p.unclassifiedIngredients.length ? [{ key: 'unclassified' as const, grams: p.unclassifiedG, pct: p.unclassifiedPct }] : []),
  ];
  return (
    <Section label="Composición del plato" title="B · Composición por grupo" hint={`% del peso comestible total (${fmt(p.denominatorG)} g). No es % de superficie del plato ni de energía.`}>
      <div className="flex h-3 overflow-hidden rounded-full bg-line" aria-hidden>
        {rows.map((g) => <div key={g.key} style={{ width: `${g.pct ?? 0}%`, background: ROLE_COLORS[g.key] }} />)}
      </div>
      <ul className="mt-3 space-y-1 text-sm">
        {rows.map((g) => (
          <li key={g.key} className="flex items-center gap-2">
            <span className="size-2.5 rounded-full" style={{ background: ROLE_COLORS[g.key] }} />
            <span className="flex-1">{ROLES[g.key]}</span>
            <span className="tabular-nums">{fmt(g.grams)} g</span>
            <span className="w-14 text-right tabular-nums text-muted">{g.pct == null ? '—' : `${fmt(g.pct, 1)} %`}</span>
          </li>
        ))}
        {rows.length === 0 && <li className="text-xs text-muted">Sin ingredientes.</li>}
      </ul>
      <p className="mt-2 text-[11px] text-muted">Cada ingrediente cuenta una sola vez, en su rol principal; sus nutrientes siguen contando todos en A.</p>
      {p.excludedVolumeIngredients.length > 0 && <p className="mt-1 text-[11px] text-muted">{p.excludedVolumeIngredients.length} ingrediente(s) medidos en ml no se suman al peso.</p>}
    </Section>
  );
}

const STATUS_ICON: Record<DeviationStatus, typeof Equal> = { below: ArrowDown, within: Equal, above: ArrowUp, no_data: Minus };
const ALL: TargetMetric[] = ['energy_kcal', 'protein_g', 'carbohydrate_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'];
const PLAN_FIELD: Record<TargetMetric, 'energyKcal' | 'proteinG' | 'carbsG' | 'fatG' | 'fiberG' | 'vegetablesG' | 'fruitG'> = {
  energy_kcal: 'energyKcal', protein_g: 'proteinG', carbohydrate_g: 'carbsG', fat_g: 'fatG', fiber_g: 'fiberG', vegetables_g: 'vegetablesG', fruit_g: 'fruitG',
};

/** Modo objetivo: objetivos por ración, obligatorio/preferencia y desviaciones (calculadas en Rust). */
function Targets({ ev }: { ev?: MealEvaluation }) {
  const { targets, setTarget, setTargets, marginPct, setMargin } = useBuilder();
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const plan = state.data?.mealPlan?.meals ?? [];
  const dev = (m: TargetMetric) => ev?.targets.deviations.find((d) => d.metric === m);
  return (
    <Section label="Objetivos de la comida" title="Objetivos de esta comida" hint="Por ración. Marca cuáles son obligatorios y cuáles preferencias.">
      {plan.length > 0 && (
        <label className="mb-3 flex items-center gap-2 text-xs text-muted">
          Cargar de tu plan
          <select
            className="h-8 flex-1 rounded-lg border border-line bg-card px-2 text-sm text-ink"
            value=""
            onChange={(e) => {
              const m = plan[Number(e.target.value)];
              if (!m) return;
              setTargets(
                ALL.flatMap((metric) => {
                  const v = m.targets[PLAN_FIELD[metric]];
                  return v != null && v > 0 ? [{ metric, value: Math.round(v), priority: targets.find((t) => t.metric === metric)?.priority ?? 'preference' }] : [];
                }),
              );
            }}
          >
            <option value="">Elegir comida…</option>
            {plan.map((m, k) => <option key={k} value={k}>{m.name}</option>)}
          </select>
        </label>
      )}
      <ul className="space-y-2">
        {ALL.map((metric) => {
          const t = targets.find((x) => x.metric === metric);
          const d = t ? dev(metric) : undefined;
          const Icon = d ? STATUS_ICON[d.status] : null;
          const unit = METRICS[metric].unit;
          const fill = d?.actual != null && t ? Math.min(100, (d.actual / t.value) * 100 / 1.5) : 0;
          return (
            <li key={metric} className="rounded-xl border border-line/70 px-2.5 py-2">
              <div className="flex items-center gap-2 text-sm">
                <span className="w-16 shrink-0 font-medium">{METRICS[metric].label}</span>
                <input
                  inputMode="decimal"
                  aria-label={`Objetivo de ${METRICS[metric].label.toLowerCase()}`}
                  placeholder="—"
                  className="h-8 w-16 rounded-md border border-line bg-card px-1.5 text-right text-sm tabular-nums"
                  value={t ? String(t.value).replace('.', ',') : ''}
                  onChange={(e) => {
                    const n = Number(e.target.value.replace(',', '.'));
                    setTarget(metric, e.target.value.trim() === '' || !Number.isFinite(n) ? null : n);
                  }}
                />
                <span className="w-7 text-xs text-muted">{unit}</span>
                {t && (
                  <button
                    type="button"
                    onClick={() => setTarget(metric, t.value, t.priority === 'mandatory' ? 'preference' : 'mandatory')}
                    className={cn('ml-auto rounded-full border px-2 py-0.5 text-[11px]', t.priority === 'mandatory' ? 'border-ink bg-ink text-white' : 'border-line text-muted')}
                    aria-pressed={t.priority === 'mandatory'}
                  >
                    {t.priority === 'mandatory' ? 'Obligatorio' : 'Preferencia'}
                  </button>
                )}
              </div>
              {t && d && (
                <div className="mt-1.5">
                  <div className="relative h-1.5 rounded-full bg-line" aria-hidden>
                    <div className="absolute inset-y-0 left-0 rounded-full bg-ink/50" style={{ width: `${fill}%` }} />
                    <div className="absolute -top-0.5 h-2.5 w-0.5 bg-ink" style={{ left: `${100 / 1.5}%` }} />
                  </div>
                  <p className="mt-1 flex items-center gap-1 text-xs">
                    {Icon && <Icon className="size-3.5 text-muted" />}
                    <span className="font-medium">{DEVIATION[d.status]}</span>
                    {d.partial && <span className="text-warn">· suma parcial</span>}
                  </p>
                  {d.actual != null && (
                    <p className="text-xs tabular-nums text-muted">
                      {fmt(d.actual, 1)} de {fmt(d.target, 1)} {unit} · {d.diff! >= 0 ? '+' : '−'}{fmt(Math.abs(d.diff!), 1)} {unit}
                      {d.diffKcal != null && metric !== 'energy_kcal' && ` (${d.diffKcal >= 0 ? '+' : '−'}${fmt(Math.abs(d.diffKcal))} kcal)`}
                      {' '}· {d.diffPct! >= 0 ? '+' : '−'}{fmt(Math.abs(d.diffPct!), 1)} %
                    </p>
                  )}
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <div className="mt-3 flex items-center gap-2 text-xs text-muted">
        <Info className="size-3.5 shrink-0" />
        <span>Margen «dentro»: ±</span>
        <input
          inputMode="decimal"
          aria-label="Margen en porcentaje"
          className="h-7 w-12 rounded-md border border-line bg-card px-1 text-right text-xs"
          value={marginPct}
          onChange={(e) => {
            const n = Number(e.target.value.replace(',', '.'));
            if (Number.isFinite(n) && n >= 0 && n <= 50) setMargin(n);
          }}
        />
        <span>%. Criterio de FOOD OS, no una recomendación.</span>
      </div>
      {ev && ev.targets.mandatoryTotal > 0 && (
        <p className="mt-2 rounded-lg bg-paper px-2.5 py-1.5 text-xs">
          Obligatorios dentro del margen: <b className="tabular-nums">{ev.targets.mandatoryWithin} de {ev.targets.mandatoryTotal}</b>
        </p>
      )}
    </Section>
  );
}

export function NutritionPanel({ ev }: { ev?: MealEvaluation }) {
  const r = ev?.result;
  return (
    <aside aria-label="Panel nutricional" className="flex min-h-0 flex-col gap-3 overflow-y-auto border-l border-line bg-paper/60 p-4">
      {r && r.ingredients.length > 0 ? (
        <>
          <Totals r={r} />
          <Macros r={r} />
          <Composition r={r} />
        </>
      ) : (
        <div className="rounded-2xl border border-dashed border-line p-6 text-center text-sm text-muted">Añade ingredientes para ver la nutrición. Todo lo calcula el motor con valores de la base de composición.</div>
      )}
      <Targets ev={ev} />
    </aside>
  );
}
