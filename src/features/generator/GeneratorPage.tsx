// Pantalla «Generador» (Fase 6): objetivos con nivel, ingredientes, modo y restricciones → el
// optimizador en Rust devuelve alternativas con valores del motor. «Enviar al constructor» carga la
// solución para editarla y guardarla.
import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Ban, Loader2, Lock, Send, Sparkles, Star, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';
import type { CulinaryRole } from '@/lib/engine';
import { api, errorMessage, qk } from '@/lib/ipc';
import { genApi, LEVELS, MODES, type GenerationRequest, type GenerationResult, type Level, type Mode, type Solution, type Weights } from '@/lib/generator';
import { DEVIATION, METRICS, PLATE_FORMATS, ROLES, ROLE_ORDER, type PlateFormat, type TargetMetric } from '@/lib/meals';
import { pk, prefApi } from '@/lib/preferences';
import { cn } from '@/lib/utils';
import { useBuilder } from '@/features/meal-builder/store';
import { fmt, loadFoods, numbersOf, NUMBER_ROWS } from './format';
import { Conflicts, StatusBadge } from './shared';
import { useGenerator } from './store';

const ALL: TargetMetric[] = ['energy_kcal', 'protein_g', 'carbohydrate_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'];
const num = (s: string) => {
  const v = Number(s.replace(',', '.'));
  return s.trim() === '' || !Number.isFinite(v) ? null : v;
};
const inputCls = 'h-8 w-20 rounded-lg border border-line bg-card px-2 text-sm tabular-nums';

function LevelSelect({ value, onChange, label }: { value: Level; onChange: (l: Level) => void; label: string }) {
  return (
    <select aria-label={label} className="h-8 rounded-lg border border-line bg-card px-1.5 text-xs" value={value} onChange={(e) => onChange(e.target.value as Level)}>
      {(Object.keys(LEVELS) as Level[]).map((l) => <option key={l} value={l}>{LEVELS[l]}</option>)}
    </select>
  );
}

function Section({ title, hint, children }: { title: string; hint?: string; children: React.ReactNode }) {
  return (
    <section className="border-b border-line px-4 py-4" aria-label={title}>
      <h2 className="text-sm font-semibold">{title}</h2>
      {hint && <p className="mb-2 text-xs text-muted">{hint}</p>}
      {children}
    </section>
  );
}

const PLAN_FIELD: Record<TargetMetric, 'energyKcal' | 'proteinG' | 'carbsG' | 'fatG' | 'fiberG' | 'vegetablesG' | 'fruitG'> = {
  energy_kcal: 'energyKcal', protein_g: 'proteinG', carbohydrate_g: 'carbsG', fat_g: 'fatG', fiber_g: 'fiberG', vegetables_g: 'vegetablesG', fruit_g: 'fruitG',
};

function TargetsSection() {
  const g = useGenerator();
  const builderTargets = useBuilder((s) => s.targets);
  const state = useQuery({ queryKey: qk.state, queryFn: api.getState });
  const plan = (state.data?.mealPlan?.meals ?? []).filter((m) => (m.targets.energyKcal ?? 0) > 0);
  return (
    <Section title="Objetivos por ración" hint="Obligatorio = el optimizador lo exige dentro del margen. Preferido y opcional se acercan según su peso. Son tus objetivos, no una pauta de FOOD OS.">
      {plan.length > 0 && (
        <label className="mb-2 flex items-center gap-2 text-xs text-muted">
          Cargar de tu plan
          <select
            className="h-8 flex-1 rounded-lg border border-line bg-card px-2 text-sm text-ink"
            value=""
            onChange={(e) => {
              const m = plan[Number(e.target.value)];
              if (!m) return;
              g.setTargets(ALL.flatMap((metric) => {
                const v = m.targets[PLAN_FIELD[metric]];
                return v != null && v > 0 ? [{ metric, value: Math.round(v), level: g.targets.find((t) => t.metric === metric)?.level ?? 'preferred' }] : [];
              }));
            }}
          >
            <option value="">Elegir comida…</option>
            {plan.map((m, k) => <option key={k} value={k}>{m.name}</option>)}
          </select>
        </label>
      )}
      {builderTargets.length > 0 && (
        <Button size="sm" variant="ghost" className="mb-2" onClick={() => g.setTargets(builderTargets.map((t) => ({ metric: t.metric, value: t.value, level: t.priority === 'mandatory' ? 'hard' : 'preferred' })))}>
          Usar los objetivos del constructor
        </Button>
      )}
      <ul className="space-y-1.5">
        {ALL.map((m) => {
          const t = g.targets.find((x) => x.metric === m);
          return (
            <li key={m} className="flex items-center gap-2 text-sm">
              <span className="w-20">{METRICS[m].label}</span>
              <input aria-label={`Objetivo de ${METRICS[m].label}`} inputMode="decimal" className={inputCls} value={t?.value ?? ''} onChange={(e) => g.setTarget(m, num(e.target.value))} />
              <span className="w-8 text-xs text-muted">{METRICS[m].unit}</span>
              {t && <LevelSelect label={`Nivel de ${METRICS[m].label}`} value={t.level} onChange={(l) => g.setTarget(m, t.value, l)} />}
            </li>
          );
        })}
      </ul>
      <label className="mt-2 flex items-center gap-2 text-xs text-muted">
        Margen de los obligatorios ±
        <input aria-label="Margen" inputMode="decimal" className={inputCls} value={g.marginPct} onChange={(e) => g.set({ marginPct: num(e.target.value) ?? 0 })} /> %
      </label>
    </Section>
  );
}

function IngredientsSection() {
  const g = useGenerator();
  const [text, setText] = useState('');
  const search = useQuery({
    queryKey: pk.search({ text, gen: true }),
    queryFn: () => prefApi.search({ text, limit: 10, blocked: 'hide', rank: true }),
    enabled: text.trim().length >= 2,
  });
  return (
    <Section title="Ingredientes disponibles" hint="Si no eliges ninguno, FOOD OS usa tus preferidos, la despensa y lo que sueles tener. Tus exclusiones estrictas y alergias se aplican siempre.">
      <input aria-label="Buscar ingrediente" placeholder="Buscar alimento…" className="h-9 w-full rounded-lg border border-line bg-card px-2.5 text-sm" value={text} onChange={(e) => setText(e.target.value)} />
      {(search.data?.items ?? []).length > 0 && (
        <ul className="mt-1 max-h-48 overflow-y-auto rounded-lg border border-line">
          {search.data!.items.map((f) => (
            <li key={f.id} className="flex items-center justify-between gap-2 px-2 py-1 text-xs">
              <span className="truncate">{f.name}</span>
              <span className="flex shrink-0 gap-1">
                <Button size="sm" variant="ghost" aria-label={`Elegir ${f.name}`} onClick={() => g.pick({ foodId: f.id, name: f.name })}>Elegir</Button>
                <Button size="sm" variant="ghost" aria-label={`Excluir ${f.name}`} onClick={() => g.toggleExcluded(f.id, f.name)}><Ban /></Button>
              </span>
            </li>
          ))}
        </ul>
      )}
      <ul className="mt-3 space-y-2">
        {g.picked.map((p) => (
          <li key={p.foodId} className="rounded-xl border border-line/70 px-2.5 py-2 text-sm">
            <div className="flex items-center gap-2">
              <span className="flex-1 truncate font-medium">{p.name}</span>
              <button type="button" aria-label={`Preferir ${p.name}`} aria-pressed={!!p.preferred} onClick={() => g.updatePick(p.foodId, { preferred: !p.preferred })} className={cn('rounded p-1', p.preferred ? 'text-accent' : 'text-muted')}><Star className="size-4" /></button>
              <button type="button" aria-label={`Bloquear ${p.name}`} aria-pressed={p.lockedG != null} onClick={() => g.updatePick(p.foodId, { lockedG: p.lockedG != null ? null : 100 })} className={cn('rounded p-1', p.lockedG != null ? 'text-brand' : 'text-muted')}><Lock className="size-4" /></button>
              <button type="button" aria-label={`Quitar ${p.name}`} onClick={() => g.unpick(p.foodId)} className="rounded p-1 text-muted"><Trash2 className="size-4" /></button>
            </div>
            <div className="mt-1.5 flex flex-wrap items-center gap-2 text-xs text-muted">
              <select aria-label={`Rol de ${p.name}`} className="h-8 rounded-lg border border-line bg-card px-1.5" value={p.role ?? ''} onChange={(e) => g.updatePick(p.foodId, { role: (e.target.value || null) as CulinaryRole | null })}>
                <option value="">Rol automático</option>
                {ROLE_ORDER.map((r) => <option key={r} value={r}>{ROLES[r]}</option>)}
              </select>
              {p.lockedG != null ? (
                <label className="flex items-center gap-1">Fijo <input aria-label={`Cantidad fija de ${p.name}`} className={inputCls} value={p.lockedG} onChange={(e) => g.updatePick(p.foodId, { lockedG: num(e.target.value) ?? 0 })} /> g</label>
              ) : (
                <>
                  <label className="flex items-center gap-1">Mín <input aria-label={`Mínimo de ${p.name}`} className={inputCls} value={p.minG ?? ''} onChange={(e) => g.updatePick(p.foodId, { minG: num(e.target.value) })} /> g</label>
                  <label className="flex items-center gap-1">Máx <input aria-label={`Máximo de ${p.name}`} className={inputCls} value={p.maxG ?? ''} onChange={(e) => g.updatePick(p.foodId, { maxG: num(e.target.value) })} /> g</label>
                </>
              )}
            </div>
          </li>
        ))}
      </ul>
      {g.excluded.length > 0 && (
        <p className="mt-2 text-xs text-muted">
          Excluidos en esta generación:{' '}
          {g.excluded.map((e) => (
            <button key={e.foodId} type="button" className="mr-1 underline" onClick={() => g.toggleExcluded(e.foodId, e.name)} aria-label={`Volver a permitir ${e.name}`}>{e.name}</button>
          ))}
        </p>
      )}
    </Section>
  );
}

const WEIGHT_FIELDS: [keyof Weights, string][] = [
  ['preference', 'Preferencia'], ['ingredientCount', 'Nº de ingredientes'], ['prepTime', 'Tiempo'], ['cost', 'Coste'],
  ['excessQuantity', 'Cantidad excesiva'], ['availability', 'Disponibilidad'], ['variety', 'Variedad'],
];
const METRIC_WEIGHTS: [keyof Weights, string][] = [
  ['energy', 'Energía'], ['protein', 'Proteína'], ['carbohydrate', 'Hidratos'], ['fat', 'Grasa'], ['fiber', 'Fibra'], ['vegetables', 'Verdura'], ['fruit', 'Fruta'],
];

function OptionsSection({ lastWeights }: { lastWeights?: Weights }) {
  const g = useGenerator();
  const weights = g.weights ?? lastWeights;
  return (
    <Section title="Modo y restricciones" hint="Los pesos son criterio de FOOD OS, no una recomendación científica.">
      <div role="radiogroup" aria-label="Modo de generación" className="flex flex-wrap gap-1.5">
        {(Object.keys(MODES) as Mode[]).map((m) => (
          <button key={m} role="radio" aria-checked={g.mode === m} title={MODES[m].hint} onClick={() => g.set({ mode: m })}
            className={cn('rounded-full border px-3 py-1 text-xs font-medium', g.mode === m ? 'border-brand bg-brand text-white' : 'border-line bg-card text-muted')}>
            {MODES[m].label}
          </button>
        ))}
      </div>
      <p className="mt-1 text-xs text-muted">{MODES[g.mode].hint}</p>
      {g.mode === 'custom' && weights && (
        <div className="mt-2 grid grid-cols-2 gap-x-3 gap-y-1 text-xs">
          {METRIC_WEIGHTS.map(([k, label]) => {
            const w = weights[k] as { below: number; above: number };
            return (
              <label key={k} className="flex items-center justify-between gap-1">
                {label} (por debajo / encima)
                <span className="flex gap-1">
                  <input aria-label={`Peso de ${label} por debajo`} className="h-7 w-12 rounded border border-line px-1" value={w.below} onChange={(e) => g.set({ weights: { ...weights, [k]: { ...w, below: num(e.target.value) ?? 0 } } })} />
                  <input aria-label={`Peso de ${label} por encima`} className="h-7 w-12 rounded border border-line px-1" value={w.above} onChange={(e) => g.set({ weights: { ...weights, [k]: { ...w, above: num(e.target.value) ?? 0 } } })} />
                </span>
              </label>
            );
          })}
          {WEIGHT_FIELDS.map(([k, label]) => (
            <label key={k} className="flex items-center justify-between gap-1">
              {label}
              <input aria-label={`Peso de ${label}`} className="h-7 w-14 rounded border border-line px-1" value={weights[k] as number} onChange={(e) => g.set({ weights: { ...weights, [k]: num(e.target.value) ?? 0 } })} />
            </label>
          ))}
        </div>
      )}
      <fieldset className="mt-3">
        <legend className="text-xs font-medium">Estructura del plato (roles que deben aparecer)</legend>
        <div className="mt-1 flex flex-wrap gap-2 text-xs">
          {ROLE_ORDER.filter((r) => r !== 'other').map((r) => (
            <label key={r} className="flex items-center gap-1">
              <input type="checkbox" checked={g.structure.includes(r)} onChange={(e) => g.set({ structure: e.target.checked ? [...g.structure, r] : g.structure.filter((x) => x !== r) })} />
              {ROLES[r]}
            </label>
          ))}
        </div>
      </fieldset>
      <div className="mt-3 grid grid-cols-2 gap-2 text-xs">
        <label className="flex items-center gap-1">Máx. ingredientes <input aria-label="Máximo de ingredientes" className={inputCls} value={g.maxIngredients ?? ''} onChange={(e) => g.set({ maxIngredients: num(e.target.value) })} /></label>
        <label className="flex items-center gap-1">Formato
          <select aria-label="Formato del plato" className="h-8 rounded-lg border border-line bg-card px-1.5" value={g.format} onChange={(e) => g.set({ format: e.target.value as PlateFormat })}>
            {(Object.keys(PLATE_FORMATS) as PlateFormat[]).map((f) => <option key={f} value={f}>{PLATE_FORMATS[f]}</option>)}
          </select>
        </label>
        <label className="flex items-center gap-1">Tiempo máx. <input aria-label="Tiempo máximo" className={inputCls} value={g.maxPrep?.value ?? ''} onChange={(e) => { const v = num(e.target.value); g.set({ maxPrep: v ? { value: v, level: g.maxPrep?.level ?? 'preferred' } : null }); }} /> min</label>
        {g.maxPrep && <LevelSelect label="Nivel del tiempo" value={g.maxPrep.level} onChange={(l) => g.set({ maxPrep: { ...g.maxPrep!, level: l } })} />}
        <label className="flex items-center gap-1">Coste máx. <input aria-label="Coste máximo" className={inputCls} value={g.maxCost?.value ?? ''} onChange={(e) => { const v = num(e.target.value); g.set({ maxCost: v ? { value: v, level: g.maxCost?.level ?? 'preferred' } : null }); }} /> €</label>
        {g.maxCost && <LevelSelect label="Nivel del coste" value={g.maxCost.level} onChange={(l) => g.set({ maxCost: { ...g.maxCost!, level: l } })} />}
        <label className="flex items-center gap-1">Alternativas <input aria-label="Número de alternativas" className={inputCls} value={g.alternatives} onChange={(e) => g.set({ alternatives: num(e.target.value) ?? 1 })} /></label>
        <label className="flex items-center gap-1">Distintas en ≥ <input aria-label="Diferencia mínima" className={inputCls} value={g.minDifference} onChange={(e) => g.set({ minDifference: num(e.target.value) ?? 1 })} /> ingr.</label>
      </div>
    </Section>
  );
}

function SolutionCard({ s, onSend }: { s: Solution; onSend: () => void }) {
  const n = numbersOf(s.evaluation);
  return (
    <article aria-label={`Alternativa ${s.rank}`} className="rounded-2xl border border-line bg-card p-4">
      <header className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-semibold">Alternativa {s.rank}</h3>
        <StatusBadge status={s.status} />
      </header>
      <ul className="mt-2 space-y-0.5 text-sm">
        {s.items.map((i) => (
          <li key={i.foodId} className="flex justify-between gap-2">
            <span className="truncate">{i.name} <span className="text-xs text-muted">· {i.role ? ROLES[i.role] : ROLES.unclassified}{i.locked ? ' · bloqueado' : ''}</span></span>
            <span className="shrink-0 font-semibold tabular-nums">{fmt(i.grams)} g</span>
          </li>
        ))}
      </ul>
      <dl className="mt-3 grid grid-cols-5 gap-1 text-center text-xs">
        {NUMBER_ROWS.map(([k, label, unit, d]) => (
          <div key={k} className="rounded-lg bg-brand-soft/50 px-1 py-1">
            <dt className="text-muted">{label}</dt>
            <dd className="font-semibold tabular-nums">{fmt(n[k], d)}{n[k] == null ? '' : ` ${unit}`}</dd>
          </div>
        ))}
      </dl>
      <ul className="mt-2 space-y-0.5 text-xs">
        {s.evaluation.targets.deviations.map((d) => (
          <li key={d.metric} className="flex justify-between">
            <span>{METRICS[d.metric].label}{d.priority === 'mandatory' ? ' (obligatorio)' : ''}</span>
            <span className={cn('tabular-nums', d.status === 'within' ? 'text-brand' : 'text-warn')}>
              {d.diff == null ? 'sin dato' : `${d.diff > 0 ? '+' : ''}${fmt(d.diff, 1)} ${d.unit} (${fmt(d.diffPct, 1)} %)`} · {DEVIATION[d.status]}
            </span>
          </li>
        ))}
      </ul>
      <p className="mt-2 text-xs text-muted">
        Preparación: {s.prepMinutes == null ? 'sin dato' : `${s.prepMinutes} min${s.prepPartial ? ' (faltan tiempos)' : ''}`} · Coste: {s.cost == null ? 'sin dato' : `${fmt(s.cost, 2)} €${s.costPartial ? ' (faltan precios)' : ''}`}
      </p>
      <Button size="sm" className="mt-3" onClick={onSend}><Send /> Enviar al constructor</Button>
    </article>
  );
}

function request(g: ReturnType<typeof useGenerator.getState>): GenerationRequest {
  return {
    targets: g.targets,
    candidates: g.picked.map((p) => ({ foodId: p.foodId, minG: p.minG, maxG: p.maxG, lockedG: p.lockedG, preferred: p.preferred, role: p.role })),
    excluded: g.excluded.map((e) => e.foodId),
    maxIngredients: g.maxIngredients,
    structure: g.structure,
    maxPrepMinutes: g.maxPrep,
    maxCost: g.maxCost,
    format: g.format,
    mode: g.mode,
    weights: g.mode === 'custom' ? g.weights : null,
    marginPct: g.marginPct,
    alternatives: g.alternatives,
    minDifference: g.minDifference,
  };
}

export function GeneratorPage({ onOpenBuilder }: { onOpenBuilder: () => void }) {
  const qc = useQueryClient();
  const g = useGenerator();
  const loadDraft = useBuilder((s) => s.loadDraft);
  const run = useMutation({ mutationFn: (r: GenerationRequest) => genApi.generate(r) });
  const res: GenerationResult | undefined = run.data;

  async function send(s: Solution) {
    loadDraft(s.draft, await loadFoods(qc, s.items.map((i) => i.foodId)));
    onOpenBuilder();
  }

  return (
    <div className="grid h-full min-h-0 grid-cols-[420px_minmax(0,1fr)]">
      <aside className="min-h-0 overflow-y-auto border-r border-line" aria-label="Configuración del generador">
        <TargetsSection />
        <IngredientsSection />
        <OptionsSection lastWeights={res?.weights} />
        <div className="px-4 py-4">
          <Button className="w-full" disabled={g.targets.length === 0 || run.isPending} onClick={() => run.mutate(request(useGenerator.getState()))}>
            {run.isPending ? <Loader2 className="animate-spin" /> : <Sparkles />} Generar comidas
          </Button>
          {g.targets.length === 0 && <p className="mt-1 text-center text-xs text-muted">Indica al menos un objetivo.</p>}
        </div>
      </aside>
      <main className="min-h-0 overflow-y-auto p-5" aria-label="Resultados">
        {!res && !run.error && (
          <Notice>Las cantidades se calculan con optimización matemática (sin IA) y los valores nutricionales con el motor de cálculo y tus registros de la base de alimentos.</Notice>
        )}
        {run.error && <Notice tone="danger">{errorMessage(run.error)}</Notice>}
        {res && (
          <div className="space-y-4">
            <div className="flex flex-wrap items-center gap-2">
              <StatusBadge status={res.status} />
              <span className="text-xs text-muted">{res.solutions.length} alternativa(s) · {MODES[res.mode].label} · solver {res.solver}</span>
            </div>
            <Conflicts items={res.conflicts} />
            {res.status === 'unreliable' && res.conflicts.length === 0 && <Notice tone="warn">No hay una solución fiable con estos datos. No se muestra ninguna comida para no dar valores incorrectos.</Notice>}
            <div className="grid gap-4 xl:grid-cols-2">
              {res.solutions.map((s) => <SolutionCard key={s.rank} s={s} onSend={() => void send(s)} />)}
            </div>
            {res.discarded.length > 0 && (
              <details className="text-xs text-muted">
                <summary>{res.discarded.length} ingrediente(s) no usados y por qué</summary>
                <ul className="mt-1 space-y-0.5">{res.discarded.map((d) => <li key={d.foodId}>{d.name}: {d.reasons.join('; ')}</li>)}</ul>
              </details>
            )}
            <ul className="space-y-0.5 text-[11px] text-muted">{res.notes.map((n, k) => <li key={k}>{n}</li>)}</ul>
          </div>
        )}
      </main>
    </div>
  );
}
