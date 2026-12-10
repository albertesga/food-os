import { useState } from 'react';
import { Input } from './input';
import { Slider } from './slider';

const show = (v: number | null) => (v == null ? '' : (Math.round(v * 10) / 10).toLocaleString('es-ES', { useGrouping: false, maximumFractionDigits: 1 }));

/** Valor numérico con campo editable y slider. `null` = sin fijar. */
export function NumberSlider({
  id, label, unit, value, onChange, min, max, step = 1, hint, optional,
}: {
  id: string; label: string; unit: string; value: number | null; onChange: (v: number | null) => void;
  min: number; max: number; step?: number; hint?: string; optional?: boolean;
}) {
  // Texto en edición: permite escribir «12,» sin que el valor redondeado borre la coma.
  const [text, setText] = useState<string | null>(null);
  const typed = text == null ? null : Number(text.replace(',', '.').trim());
  const display = text != null && typed != null && Number.isFinite(typed) && Math.abs(typed - (value ?? NaN)) < 1e-9 ? text : show(value);
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-center justify-between gap-3">
        <label htmlFor={id} className="text-sm font-medium">
          {label} {optional && <span className="font-normal text-muted">(opcional)</span>}
        </label>
        <div className="flex shrink-0 items-center gap-1.5">
          <Input
            id={id}
            inputMode="decimal"
            className="h-9 w-24 text-right tabular-nums"
            value={display}
            placeholder="—"
            onFocus={() => setText(show(value))}
            onBlur={() => setText(null)}
            onChange={(e) => {
              setText(e.target.value);
              const s = e.target.value.replace(',', '.').trim();
              if (s === '') return onChange(null);
              const n = Number(s);
              if (Number.isFinite(n)) onChange(n);
            }}
          />
          <span className="w-8 text-sm text-muted">{unit}</span>
        </div>
      </div>
      <Slider className="min-w-32" label={label} min={min} max={max} step={step} value={[Math.min(max, Math.max(min, value ?? min))]} onValueChange={([v]) => onChange(v)} />
      {hint && <p className="text-xs text-muted">{hint}</p>}
    </div>
  );
}
