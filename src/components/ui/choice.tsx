import * as React from 'react';
import { Check } from 'lucide-react';
import { cn } from '@/lib/utils';

/** Tarjeta seleccionable grande (radio o checkbox visual). */
export function ChoiceCard({
  selected, onClick, emoji, title, hint, className, role = 'radio', badge, disabled,
}: {
  selected: boolean; onClick: () => void; emoji?: string; title: string; hint?: string; className?: string;
  role?: 'radio' | 'checkbox'; badge?: React.ReactNode; disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role={role}
      aria-checked={selected}
      disabled={disabled}
      onClick={onClick}
      className={cn(
        'group relative flex items-start gap-3 rounded-2xl border bg-card p-4 text-left transition-all cursor-pointer disabled:cursor-not-allowed disabled:opacity-50',
        selected ? 'border-brand ring-2 ring-brand/15 bg-brand-soft/60' : 'border-line hover:border-brand/40 hover:-translate-y-0.5',
        className,
      )}
    >
      {emoji && <span className="text-2xl leading-none" aria-hidden>{emoji}</span>}
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="text-sm font-semibold">{title}</span>
        {hint && <span className="text-xs text-muted">{hint}</span>}
      </span>
      {badge}
      <span className={cn('flex size-5 shrink-0 items-center justify-center rounded-full border', selected ? 'border-brand bg-brand text-white' : 'border-line')}>
        {selected && <Check className="size-3" />}
      </span>
    </button>
  );
}

/** Chip conmutador para selección múltiple compacta. */
export function Chip({ selected, onClick, children, className }: { selected: boolean; onClick: () => void; children: React.ReactNode; className?: string }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={selected}
      onClick={onClick}
      className={cn(
        'inline-flex h-9 items-center gap-1.5 rounded-full border px-3.5 text-sm transition-colors cursor-pointer',
        selected ? 'border-brand bg-brand text-white' : 'border-line bg-card hover:border-brand/40',
        className,
      )}
    >
      {children}
    </button>
  );
}

/** Control segmentado (una opción). */
export function Segmented<T extends string>({ value, onChange, options, label }: { value: T; onChange: (v: T) => void; options: { value: T; label: string }[]; label: string }) {
  return (
    <div role="radiogroup" aria-label={label} className="inline-flex rounded-full border border-line bg-card p-1">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={value === o.value}
          onClick={() => onChange(o.value)}
          className={cn('h-8 rounded-full px-3.5 text-sm transition-colors cursor-pointer', value === o.value ? 'bg-brand text-white' : 'hover:bg-brand-soft')}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
