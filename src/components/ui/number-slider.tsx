import { Input } from './input';
import { Slider } from './slider';

/** Valor numérico con campo editable y slider. `null` = sin fijar. */
export function NumberSlider({
  id, label, unit, value, onChange, min, max, step = 1, hint, optional,
}: {
  id: string; label: string; unit: string; value: number | null; onChange: (v: number | null) => void;
  min: number; max: number; step?: number; hint?: string; optional?: boolean;
}) {
  return (
    <div className="flex flex-col gap-1.5">
      <label htmlFor={id} className="text-sm font-medium">
        {label} {optional && <span className="font-normal text-muted">(opcional)</span>}
      </label>
      <div className="flex items-center gap-3">
        <Slider className="flex-1" label={label} min={min} max={max} step={step} value={[value ?? min]} onValueChange={([v]) => onChange(v)} />
        <Input
          id={id}
          inputMode="decimal"
          className="h-9 w-20 text-right"
          value={value == null ? '' : String(Math.round(value * 10) / 10)}
          placeholder="—"
          onChange={(e) => {
            const s = e.target.value.replace(',', '.').trim();
            if (s === '') return onChange(null);
            const n = Number(s);
            if (Number.isFinite(n)) onChange(n);
          }}
        />
        <span className="w-7 text-sm text-muted">{unit}</span>
      </div>
      {hint && <p className="text-xs text-muted">{hint}</p>}
    </div>
  );
}
