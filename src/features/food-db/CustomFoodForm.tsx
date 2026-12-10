import { useState } from 'react';
import { Button } from '@/components/ui/button';
import { Card, CardHint, CardTitle } from '@/components/ui/card';
import { Field, Input } from '@/components/ui/input';
import { Notice } from '@/components/ui/notice';
import { errorMessage } from '@/lib/ipc';
import {
  FORM_MAIN, PREP_STATES, type Basis, type CustomFoodInput, type FoodDetail, type PreparationState,
} from '@/lib/foodDb';

const LABELS: Record<string, { name: string; unit: string }> = {
  energy_kcal: { name: 'Energía', unit: 'kcal' },
  energy_kj: { name: 'Energía', unit: 'kJ' },
  protein: { name: 'Proteínas', unit: 'g' },
  carbohydrate_available: { name: 'Carbohidratos disponibles', unit: 'g' },
  carbohydrate_total: { name: 'Carbohidratos totales', unit: 'g' },
  sugars: { name: 'Azúcares', unit: 'g' },
  fiber: { name: 'Fibra', unit: 'g' },
  fat_total: { name: 'Grasas', unit: 'g' },
  fat_saturated: { name: 'Saturadas', unit: 'g' },
  fat_monounsaturated: { name: 'Monoinsaturadas', unit: 'g' },
  fat_polyunsaturated: { name: 'Poliinsaturadas', unit: 'g' },
  salt: { name: 'Sal', unit: 'g' },
  sodium: { name: 'Sodio', unit: 'mg' },
};

function num(v: string): number | null {
  const n = Number(v.replace(',', '.'));
  return v.trim() === '' || !Number.isFinite(n) ? null : n;
}

interface Props {
  title: string;
  intro?: string;
  initial?: FoodDetail;
  onCancel: () => void;
  onSubmit: (input: CustomFoodInput) => Promise<FoodDetail>;
  onSaved: (d: FoodDetail) => void;
}

/** Alimento personalizado. Vacío = «sin dato» (nunca 0). Con ración, el backend convierte a 100 g/ml. */
export function CustomFoodForm({ title, intro, initial, onCancel, onSubmit, onSaved }: Props) {
  const init = (code: string) => {
    const v = initial?.nutrients.find((n) => n.code === code)?.value;
    return v === null || v === undefined ? '' : String(v);
  };
  const [name, setName] = useState(initial?.name ?? '');
  const [state, setState] = useState<PreparationState>(initial?.preparationState ?? 'unspecified');
  const [basis, setBasis] = useState<Basis>(initial?.basis ?? 'per_100g');
  const [brand, setBrand] = useState(initial?.brand ?? '');
  const [barcode, setBarcode] = useState(initial?.barcodes[0] ?? '');
  const [aliases, setAliases] = useState(initial?.aliases.join(', ') ?? '');
  const [notes, setNotes] = useState(initial?.notes ?? '');
  const [perServing, setPerServing] = useState(false);
  const [serving, setServing] = useState('');
  const [servingLabel, setServingLabel] = useState('');
  const [values, setValues] = useState<Record<string, string>>(() =>
    Object.fromEntries(FORM_MAIN.map((c) => [c, init(c)])),
  );
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const unit = basis === 'per_100ml' ? 'ml' : 'g';

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    if (!name.trim()) return setError('El nombre es obligatorio.');
    const s = perServing ? num(serving) : null;
    if (perServing && (s === null || s <= 0)) return setError('Indica el tamaño de la ración (mayor que 0).');
    const bad = FORM_MAIN.find((c) => values[c].trim() !== '' && (num(values[c]) === null || (num(values[c]) as number) < 0));
    if (bad) return setError(`${LABELS[bad].name}: valor no válido.`);
    setBusy(true);
    try {
      const d = await onSubmit({
        name: name.trim(),
        preparationState: state,
        basis,
        brand: brand.trim() || null,
        barcode: barcode.trim() || null,
        category: initial?.category ?? null,
        scientificName: initial?.scientificName ?? null,
        aliases: aliases.split(',').map((a) => a.trim()).filter(Boolean),
        servingSize: s,
        servingLabel: perServing ? servingLabel.trim() || null : null,
        nutrients: FORM_MAIN.filter((c) => values[c].trim() !== '').map((c) => ({ code: c, value: num(values[c]) })),
        notes: notes.trim() || null,
      });
      onSaved(d);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4" aria-label={title}>
      <Card>
        <CardTitle>{title}</CardTitle>
        {intro && <CardHint>{intro}</CardHint>}
        <div className="mt-3 grid gap-3 sm:grid-cols-2">
          <Field label="Nombre" htmlFor="cf-name"><Input id="cf-name" value={name} onChange={(e) => setName(e.target.value)} /></Field>
          <Field label="Estado de preparación" htmlFor="cf-state">
            <select id="cf-state" className="h-10 rounded-md border border-line bg-white px-2" value={state} onChange={(e) => setState(e.target.value as PreparationState)}>
              {Object.entries(PREP_STATES).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
            </select>
          </Field>
          <Field label="Marca (opcional)" htmlFor="cf-brand"><Input id="cf-brand" value={brand} onChange={(e) => setBrand(e.target.value)} /></Field>
          <Field label="Código de barras (opcional)" htmlFor="cf-barcode"><Input id="cf-barcode" inputMode="numeric" value={barcode} onChange={(e) => setBarcode(e.target.value)} /></Field>
          <Field label="Alias (separados por comas)" htmlFor="cf-aliases"><Input id="cf-aliases" value={aliases} onChange={(e) => setAliases(e.target.value)} /></Field>
          <Field label="Base de los valores" htmlFor="cf-basis">
            <select id="cf-basis" className="h-10 rounded-md border border-line bg-white px-2" value={basis} onChange={(e) => setBasis(e.target.value as Basis)}>
              <option value="per_100g">Por 100 g</option>
              <option value="per_100ml">Por 100 ml</option>
            </select>
          </Field>
        </div>
      </Card>

      <Card>
        <CardTitle>Valores nutricionales</CardTitle>
        <CardHint>Deja vacío lo que no sepas: se guarda como «sin dato», no como 0.</CardHint>
        <label className="mt-3 flex items-center gap-2 text-sm">
          <input type="checkbox" checked={perServing} onChange={(e) => setPerServing(e.target.checked)} />
          Los valores de la etiqueta son por ración (se convertirán a 100 {unit})
        </label>
        {perServing && (
          <div className="mt-2 grid gap-3 sm:grid-cols-2">
            <Field label={`Tamaño de la ración (${unit})`} htmlFor="cf-serving"><Input id="cf-serving" inputMode="decimal" value={serving} onChange={(e) => setServing(e.target.value)} /></Field>
            <Field label="Descripción (p. ej. 1 barrita)" htmlFor="cf-slabel"><Input id="cf-slabel" value={servingLabel} onChange={(e) => setServingLabel(e.target.value)} /></Field>
          </div>
        )}
        <div className="mt-3 grid gap-3 sm:grid-cols-3">
          {FORM_MAIN.map((c) => (
            <Field key={c} label={`${LABELS[c].name} (${LABELS[c].unit})`} htmlFor={`cf-${c}`}>
              <Input id={`cf-${c}`} inputMode="decimal" value={values[c]} onChange={(e) => setValues({ ...values, [c]: e.target.value })} />
            </Field>
          ))}
        </div>
        <Field label="Notas (opcional)" htmlFor="cf-notes"><Input id="cf-notes" value={notes} onChange={(e) => setNotes(e.target.value)} /></Field>
      </Card>

      {error && <Notice tone="danger">{error}</Notice>}
      <div className="flex gap-2">
        <Button type="submit" variant="accent" disabled={busy}>{busy ? 'Guardando…' : 'Guardar'}</Button>
        <Button variant="ghost" onClick={onCancel}>Cancelar</Button>
      </div>
    </form>
  );
}
