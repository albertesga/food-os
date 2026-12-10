import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Chip, Segmented } from '@/components/ui/choice';
import { Notice } from '@/components/ui/notice';
import { foodApi } from '@/lib/foodDb';
import { api, errorMessage, qk } from '@/lib/ipc';
import { ALLERGENS, CATEGORIES, PREFERENCES, SEVERITY } from '@/lib/labels';
import {
  AVAILABILITY, COMPLEXITY, EXCLUSION_KINDS, EXCLUSION_SCOPES, LEVELS, ORIGINS, pk, prefApi, PREP_STYLES, RULE_SCOPES,
  STYLES_WITH_DATA, TEXTURES, type Complexity, type ExclusionKind, type ExclusionRule, type ExclusionScope,
  type PreferenceOverview, type PreferenceRule, type PrepStyle, type RuleScope, type SoftLevel, type Texture,
} from '@/lib/preferences';
import type { Allergen, Origin } from '@/lib/types';
import { fk } from '@/features/food-db/queries';
import { VerdictBadges } from './shared';

function useGroups() {
  return useQuery({ queryKey: fk.groups, queryFn: foodApi.groups });
}

/** Opciones de valor para un ámbito (alimento y marca se escriben; el resto se elige). */
function useValueOptions(scope: ExclusionScope | RuleScope): { value: string; label: string }[] | null {
  const groups = useGroups();
  switch (scope) {
    case 'category': return Object.entries(CATEGORIES).map(([value, c]) => ({ value, label: c.label }));
    case 'food_group': return (groups.data ?? []).map((g) => ({ value: g.id, label: g.name }));
    case 'preparation': return (Object.keys(PREP_STYLES) as PrepStyle[]).map((value) => ({ value, label: PREP_STYLES[value] }));
    case 'allergen': return (Object.keys(ALLERGENS) as Allergen[]).map((value) => ({ value, label: ALLERGENS[value].label }));
    case 'origin': return (Object.keys(ORIGINS) as Origin[]).map((value) => ({ value, label: ORIGINS[value] }));
    default: return null;
  }
}

function useValueLabel() {
  const groups = useGroups();
  return (scope: string, value: string): string => {
    switch (scope) {
      case 'category': return CATEGORIES[value]?.label ?? value;
      case 'food_group': return groups.data?.find((g) => g.id === value)?.name ?? value;
      case 'preparation': return PREP_STYLES[value as PrepStyle] ?? value;
      case 'allergen': return ALLERGENS[value as Allergen]?.label ?? value;
      case 'origin': return ORIGINS[value as Origin] ?? value;
      default: return value;
    }
  };
}

function ValueInput({ scope, value, onChange }: { scope: ExclusionScope | RuleScope; value: string; onChange: (v: string) => void }) {
  const opts = useValueOptions(scope);
  if (opts) {
    return (
      <select aria-label="Valor" className="h-9 min-w-48 rounded-lg border border-line bg-card px-2 text-sm" value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">Elige…</option>
        {opts.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    );
  }
  return <input aria-label="Valor" className="h-9 min-w-48 rounded-lg border border-line bg-card px-2 text-sm" placeholder={scope === 'brand' ? 'Nombre de la marca' : 'Identificador'} value={value} onChange={(e) => onChange(e.target.value)} />;
}

// ── Reglas por ámbito ───────────────────────────────────────────────────────

export function RulesTab({ ov }: { ov: PreferenceOverview }) {
  const qc = useQueryClient();
  const label = useValueLabel();
  const [scope, setScope] = useState<Exclude<RuleScope, 'food_preparation'>>('category');
  const [value, setValue] = useState('');
  const [level, setLevel] = useState<SoftLevel>('like');
  const done = () => qc.invalidateQueries({ queryKey: pk.all });
  const add = useMutation({ mutationFn: () => prefApi.setRule({ scope, value, level }), onSuccess: () => { setValue(''); void done(); } });
  const del = useMutation({ mutationFn: (r: PreferenceRule) => prefApi.deleteRule(r.scope, r.value, r.qualifier ?? null), onSuccess: done });
  return (
    <div className="space-y-4">
      <Notice>Gana siempre la preferencia más específica: alimento + preparación → alimento → marca → grupo → categoría → estilo. Las exclusiones estrictas mandan sobre todas.</Notice>
      <div className="flex flex-wrap items-end gap-2 rounded-2xl border border-line bg-card p-3" aria-label="Nueva regla">
        <select aria-label="Ámbito" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={scope} onChange={(e) => { setScope(e.target.value as typeof scope); setValue(''); }}>
          {(['category', 'food_group', 'brand', 'preparation'] as const).map((s) => <option key={s} value={s}>{RULE_SCOPES[s]}</option>)}
        </select>
        <ValueInput scope={scope} value={value} onChange={setValue} />
        <select aria-label="Nivel" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={level} onChange={(e) => setLevel(e.target.value as SoftLevel)}>
          {LEVELS.map((l) => <option key={l} value={l}>{PREFERENCES[l].label}</option>)}
        </select>
        <Button size="sm" disabled={!value.trim() || add.isPending} onClick={() => add.mutate()}>Añadir regla</Button>
        <span className="text-xs text-muted">Para excluir, usa la pestaña «Exclusiones».</span>
      </div>
      {(add.error || del.error) && <p role="alert" className="text-sm text-danger">{errorMessage(add.error ?? del.error)}</p>}
      {ov.rules.length === 0 ? <p className="text-sm text-muted">Aún no hay reglas por categoría, grupo, marca o preparación.</p> : (
        <ul className="divide-y divide-line rounded-2xl border border-line bg-card" aria-label="Reglas">
          {ov.rules.map((r) => (
            <li key={`${r.scope}:${r.value}:${r.qualifier ?? ''}`} className="flex items-center gap-3 px-3 py-2 text-sm">
              <span className="w-44 text-xs text-muted">{RULE_SCOPES[r.scope]}</span>
              <span className="flex-1">{r.scope === 'food_preparation' ? `${r.value} · ${r.qualifier}` : label(r.scope, r.value)}</span>
              <span className={`rounded-full px-2 py-0.5 text-[11px] ${PREFERENCES[r.level].className}`}>{PREFERENCES[r.level].emoji} {PREFERENCES[r.level].label}</span>
              <button type="button" aria-label={`Borrar regla ${r.value}`} onClick={() => del.mutate(r)} className="text-muted hover:text-danger"><Trash2 className="size-4" /></button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

// ── Exclusiones estrictas ───────────────────────────────────────────────────

export function ExclusionsTab({ ov }: { ov: PreferenceOverview }) {
  const qc = useQueryClient();
  const label = useValueLabel();
  const [kind, setKind] = useState<ExclusionKind>('medical');
  const [scope, setScope] = useState<Exclude<ExclusionScope, 'food'>>('allergen');
  const [value, setValue] = useState('');
  const [note, setNote] = useState('');
  const [endsOn, setEndsOn] = useState('');
  const done = () => { void qc.invalidateQueries({ queryKey: pk.all }); void qc.invalidateQueries({ queryKey: qk.state }); };
  const add = useMutation({
    mutationFn: () => prefApi.addExclusions([{ kind, scope, value, note: note || null, endsOn: kind === 'temporary' ? endsOn : null }]),
    onSuccess: () => { setValue(''); setNote(''); done(); },
  });
  const del = useMutation({ mutationFn: (id: number) => prefApi.removeExclusion(id), onSuccess: done });
  const strict = useMutation({
    mutationFn: (i: number) => api.saveRestrictions({
      ...ov.restrictions,
      intolerances: ov.restrictions.intolerances.map((x, k) => (k === i ? { ...x, strict: !x.strict } : x)),
    }),
    onSuccess: done,
  });
  const r = ov.restrictions;
  const active = (e: ExclusionRule) => !e.endsOn || ov.today <= e.endsOn;
  return (
    <div className="space-y-5">
      <Notice tone="warn">Las exclusiones estrictas nunca se tratan como preferencias: el constructor no deja usar esos alimentos y no se puede guardar un plato que los contenga. FOOD OS no diagnostica; ante dudas médicas, consulta a un profesional sanitario.</Notice>
      <section className="space-y-2" aria-label="Alergias e intolerancias">
        <h3 className="text-sm font-semibold">Alergias, intolerancias y patrón</h3>
        <p className="text-xs text-muted">Se editan en «Perfil y preferencias». Aquí puedes hacer estricta una intolerancia.</p>
        <div className="flex flex-wrap gap-1.5 text-xs">
          {r.allergies.allergens.map((a) => <span key={a} className="rounded-full bg-danger-soft px-2 py-1 text-danger">Alergia: {ALLERGENS[a].label}</span>)}
          {r.allergies.foodIds.map((f) => <span key={f} className="rounded-full bg-danger-soft px-2 py-1 text-danger">Alergia: {f}</span>)}
          <span className="rounded-full bg-paper px-2 py-1">Patrón: {r.pattern.customLabel ?? r.pattern.pattern}</span>
        </div>
        <ul className="space-y-1">
          {r.intolerances.map((it, k) => (
            <li key={k} className="flex items-center gap-2 text-sm">
              <span className="flex-1">Intolerancia {SEVERITY[it.severity].toLowerCase()} a {it.allergen ? ALLERGENS[it.allergen].label : (it.foodId ?? it.label)}</span>
              <label className="flex items-center gap-1.5 text-xs"><input type="checkbox" checked={!!it.strict} onChange={() => strict.mutate(k)} /> Estricta (bloquear)</label>
            </li>
          ))}
        </ul>
      </section>

      <section className="space-y-2">
        <h3 className="text-sm font-semibold">Añadir exclusión</h3>
        <div className="flex flex-wrap items-end gap-2 rounded-2xl border border-line bg-card p-3" aria-label="Nueva exclusión">
          <select aria-label="Tipo" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={kind} onChange={(e) => setKind(e.target.value as ExclusionKind)}>
            {(Object.keys(EXCLUSION_KINDS) as ExclusionKind[]).map((k) => <option key={k} value={k}>{EXCLUSION_KINDS[k].label}</option>)}
          </select>
          <select aria-label="Se aplica a" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={scope} onChange={(e) => { setScope(e.target.value as typeof scope); setValue(''); }}>
            {(Object.keys(EXCLUSION_SCOPES) as ExclusionScope[]).filter((s) => s !== 'food').map((s) => <option key={s} value={s}>{EXCLUSION_SCOPES[s]}</option>)}
          </select>
          <ValueInput scope={scope} value={value} onChange={setValue} />
          <input aria-label="Nota" maxLength={500} className="h-9 w-56 rounded-lg border border-line bg-card px-2 text-sm" placeholder="Nota (opcional)" value={note} onChange={(e) => setNote(e.target.value)} />
          {kind === 'temporary' && <input aria-label="Hasta" type="date" className="h-9 rounded-lg border border-line bg-card px-2 text-sm" value={endsOn} onChange={(e) => setEndsOn(e.target.value)} />}
          <Button size="sm" disabled={!value.trim() || (kind === 'temporary' && !endsOn) || add.isPending} onClick={() => add.mutate()}>Añadir</Button>
        </div>
        <p className="text-xs text-muted">{EXCLUSION_KINDS[kind].hint} Para excluir alimentos concretos, selecciónalos en «Alimentos».</p>
        {(add.error || del.error || strict.error) && <p role="alert" className="text-sm text-danger">{errorMessage(add.error ?? del.error ?? strict.error)}</p>}
      </section>

      <ul className="divide-y divide-line rounded-2xl border border-line bg-card" aria-label="Exclusiones">
        {ov.exclusions.length === 0 && <li className="px-3 py-3 text-sm text-muted">Sin exclusiones.</li>}
        {ov.exclusions.map((e) => (
          <li key={e.id} className="flex items-center gap-3 px-3 py-2 text-sm">
            <span className="w-40 text-xs font-medium">{EXCLUSION_KINDS[e.kind].label}</span>
            <span className="w-36 text-xs text-muted">{EXCLUSION_SCOPES[e.scope]}</span>
            <span className="flex-1">{label(e.scope, e.value)}{e.note && <span className="text-muted"> · {e.note}</span>}</span>
            {e.endsOn && <span className={active(e) ? 'text-xs' : 'text-xs text-muted line-through'}>hasta {e.endsOn}</span>}
            {!active(e) && <span className="text-[11px] text-muted">caducada</span>}
            <button type="button" aria-label={`Quitar exclusión ${e.value}`} onClick={() => e.id != null && del.mutate(e.id)} className="text-muted hover:text-danger"><Trash2 className="size-4" /></button>
          </li>
        ))}
      </ul>
    </div>
  );
}

// ── Despensa ────────────────────────────────────────────────────────────────

export function PantryTab({ ov }: { ov: PreferenceOverview }) {
  const qc = useQueryClient();
  const pantry = useQuery({ queryKey: pk.search({ list: 'pantry' }), queryFn: () => prefApi.search({ list: 'pantry', limit: 200 }) });
  const unavailable = useQuery({ queryKey: pk.search({ list: 'unavailable' }), queryFn: () => prefApi.search({ list: 'unavailable', limit: 200 }) });
  const done = () => qc.invalidateQueries({ queryKey: pk.all });
  const save = useMutation({ mutationFn: (p: { foodId: string; quantityG: number | null; note: string | null }) => prefApi.upsertPantry([p]), onSuccess: done });
  const remove = useMutation({ mutationFn: (id: string) => prefApi.removePantry([id]), onSuccess: done });
  const avail = useMutation({ mutationFn: (id: string) => prefApi.setAvailability([id], null), onSuccess: done });
  const byId = new Map(ov.pantry.map((p) => [p.foodId, p]));
  return (
    <div className="space-y-5">
      <Notice>Los alimentos de la despensa y los marcados «siempre en casa» se priorizan al proponer alternativas y en el generador. Añádelos desde «Alimentos».</Notice>
      <section aria-label="Despensa" className="space-y-2">
        <h3 className="text-sm font-semibold">En la despensa ({ov.pantry.length})</h3>
        <ul className="grid gap-2">
          {pantry.data?.items.map((f) => {
            const p = byId.get(f.id);
            return (
              <li key={f.id} className="flex flex-wrap items-center gap-2 rounded-xl border border-line bg-card px-3 py-2 text-sm">
                <span className="min-w-0 flex-1 truncate" title={f.name}>{f.name}</span>
                <label className="flex items-center gap-1 text-xs text-muted">g
                  <input aria-label={`Cantidad de ${f.name}`} inputMode="decimal" className="h-8 w-20 rounded-lg border border-line px-2 text-ink" defaultValue={p?.quantityG ?? ''}
                    onBlur={(e) => { const n = Number(e.target.value.replace(',', '.')); save.mutate({ foodId: f.id, quantityG: e.target.value.trim() && n > 0 ? n : null, note: p?.note ?? null }); }} />
                </label>
                <input aria-label={`Nota de ${f.name}`} maxLength={200} className="h-8 w-48 rounded-lg border border-line px-2 text-xs" placeholder="Nota" defaultValue={p?.note ?? ''}
                  onBlur={(e) => save.mutate({ foodId: f.id, quantityG: p?.quantityG ?? null, note: e.target.value || null })} />
                <button type="button" aria-label={`Quitar ${f.name} de la despensa`} onClick={() => remove.mutate(f.id)} className="text-muted hover:text-danger"><Trash2 className="size-4" /></button>
              </li>
            );
          })}
        </ul>
        {ov.pantry.length === 0 && <p className="text-sm text-muted">La despensa está vacía.</p>}
      </section>
      <section aria-label="No disponibles" className="space-y-2">
        <h3 className="text-sm font-semibold">{AVAILABILITY.unavailable.label}</h3>
        <ul className="grid gap-2">
          {unavailable.data?.items.map((f) => (
            <li key={f.id} className="flex items-center gap-2 rounded-xl border border-line bg-card px-3 py-2 text-sm">
              <span className="min-w-0 flex-1 truncate">{f.name}</span>
              <VerdictBadges v={f.verdict} compact />
              <Button size="sm" variant="ghost" onClick={() => avail.mutate(f.id)}>Vuelve a estar disponible</Button>
            </li>
          ))}
        </ul>
        {unavailable.data?.items.length === 0 && <p className="text-sm text-muted">Nada marcado como no disponible.</p>}
      </section>
      {(save.error || remove.error || avail.error) && <p role="alert" className="text-sm text-danger">{errorMessage(save.error ?? remove.error ?? avail.error)}</p>}
    </div>
  );
}

// ── Preparación y textura ───────────────────────────────────────────────────

export function PrepTab({ ov }: { ov: PreferenceOverview }) {
  const qc = useQueryClient();
  const done = () => qc.invalidateQueries({ queryKey: pk.all });
  const styleLevel = (s: PrepStyle): SoftLevel | 'none' =>
    ov.rules.find((r) => r.scope === 'preparation' && r.value === s)?.level ?? 'none';
  const setStyle = useMutation({
    mutationFn: ({ s, l }: { s: PrepStyle; l: SoftLevel | 'none' }) =>
      l === 'none' ? prefApi.deleteRule('preparation', s, null) : prefApi.setRule({ scope: 'preparation', value: s, level: l }),
    onSuccess: done,
  });
  const savePrep = useMutation({ mutationFn: prefApi.savePrep, onSuccess: done });
  const textures = new Set(ov.prep.textures);
  const toggleTexture = (t: Texture) => {
    const n = new Set(textures);
    if (n.has(t)) n.delete(t); else n.add(t);
    savePrep.mutate({ ...ov.prep, textures: [...n] });
  };
  return (
    <div className="space-y-5">
      <section aria-label="Estilos de preparación" className="space-y-2">
        <h3 className="text-sm font-semibold">Estilos de preparación</h3>
        <p className="text-xs text-muted">Crudo, cocinado, plancha, hervido y asado se aplican a los registros en ese estado. Horneado, vapor, frío y templado no figuran como estado en los registros: se guardan como preferencia, sin filtrar registros.</p>
        <ul className="grid gap-2 md:grid-cols-2">
          {(Object.keys(PREP_STYLES) as PrepStyle[]).map((s) => (
            <li key={s} className="flex items-center gap-2 rounded-xl border border-line bg-card px-3 py-2 text-sm">
              <span className="flex-1">{PREP_STYLES[s]}{!STYLES_WITH_DATA.includes(s) && <span className="text-[11px] text-muted"> · sin dato en registros</span>}</span>
              <select aria-label={`Preferencia ${PREP_STYLES[s]}`} className="h-8 rounded-lg border border-line bg-card px-2 text-xs" value={styleLevel(s)} onChange={(e) => setStyle.mutate({ s, l: e.target.value as SoftLevel | 'none' })}>
                <option value="none">Sin preferencia</option>
                {LEVELS.map((l) => <option key={l} value={l}>{PREFERENCES[l].label}</option>)}
              </select>
            </li>
          ))}
        </ul>
      </section>
      <section className="space-y-2">
        <h3 className="text-sm font-semibold">Complejidad máxima de preparación</h3>
        <Segmented<Complexity | 'none'>
          label="Complejidad máxima"
          value={ov.prep.maxComplexity ?? 'none'}
          onChange={(v) => savePrep.mutate({ ...ov.prep, maxComplexity: v === 'none' ? null : v })}
          options={[{ value: 'none', label: 'Sin límite' }, ...(Object.keys(COMPLEXITY) as Complexity[]).map((c) => ({ value: c, label: COMPLEXITY[c] }))]}
        />
        <p className="text-xs text-muted">El tiempo máximo de preparación se edita en «Perfil y preferencias» (cocina).</p>
      </section>
      <section className="space-y-2" aria-label="Texturas preferidas">
        <h3 className="text-sm font-semibold">Texturas preferidas</h3>
        <div className="flex flex-wrap gap-1.5">
          {(Object.keys(TEXTURES) as Texture[]).map((t) => <Chip key={t} selected={textures.has(t)} onClick={() => toggleTexture(t)}>{TEXTURES[t]}</Chip>)}
        </div>
      </section>
      {(setStyle.error || savePrep.error) && <p role="alert" className="text-sm text-danger">{errorMessage(setStyle.error ?? savePrep.error)}</p>}
    </div>
  );
}

// ── Aprendizaje ─────────────────────────────────────────────────────────────

export function LearningTab({ ov }: { ov: PreferenceOverview }) {
  const qc = useQueryClient();
  const list = useQuery({ queryKey: pk.suggestions, queryFn: prefApi.suggestions, staleTime: 0 });
  const done = () => qc.invalidateQueries({ queryKey: pk.all });
  const toggle = useMutation({ mutationFn: (e: boolean) => prefApi.setLearning(e), onSuccess: done });
  const clear = useMutation({ mutationFn: prefApi.clearLearning, onSuccess: done });
  const decide = useMutation({ mutationFn: ({ id, accept }: { id: number; accept: boolean }) => prefApi.decide(id, accept), onSuccess: () => { void done(); void qc.invalidateQueries({ queryKey: fk.all }); } });
  return (
    <div className="space-y-4">
      <label className="flex items-center gap-2 text-sm font-medium">
        <input type="checkbox" checked={ov.learningEnabled} onChange={(e) => toggle.mutate(e.target.checked)} /> Aprender de mis acciones
      </label>
      <p className="text-xs text-muted">Con esto activado, FOOD OS registra en este equipo las comidas que guardas, repites o marcas «no me gustó» y los alimentos que quitas o sustituyes, y te propone cambios de preferencia. Nunca cambia nada sin que lo aceptes y nunca toca alergias ni exclusiones.</p>
      <Button size="sm" variant="ghost" onClick={() => clear.mutate()} disabled={clear.isPending}><Trash2 /> Borrar historial de acciones</Button>
      <section aria-label="Sugerencias" className="space-y-2">
        <h3 className="text-sm font-semibold">Sugerencias pendientes ({list.data?.length ?? 0})</h3>
        {list.data?.length === 0 && <p className="text-sm text-muted">No hay sugerencias.</p>}
        <ul className="grid gap-2">
          {list.data?.map((s) => (
            <li key={s.id} className="flex flex-wrap items-center gap-2 rounded-xl border border-line bg-card px-3 py-2 text-sm">
              <div className="min-w-0 flex-1">
                <p className="truncate font-medium">{s.food.name}: {PREFERENCES[s.currentLevel].label} → {PREFERENCES[s.proposedLevel].label}</p>
                <p className="text-xs text-muted">{s.reason}</p>
              </div>
              <Button size="sm" onClick={() => decide.mutate({ id: s.id, accept: true })}>Aceptar</Button>
              <Button size="sm" variant="outline" onClick={() => decide.mutate({ id: s.id, accept: false })}>Rechazar</Button>
            </li>
          ))}
        </ul>
      </section>
      {(toggle.error || clear.error || decide.error) && <p role="alert" className="text-sm text-danger">{errorMessage(toggle.error ?? clear.error ?? decide.error)}</p>}
    </div>
  );
}
