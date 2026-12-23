import { useEffect, useRef, type ReactNode } from 'react';
import { cn } from '@/lib/utils';

const FOCUSABLE = 'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary, video[controls], [tabindex]:not([tabindex="-1"])';

/** Panel modal: atrapa el foco, se cierra con Escape o al pulsar fuera y devuelve el foco al cerrar. */
export function Sheet({ label, onClose, children, className, side = 'center' }: {
  label: string; onClose: () => void; children: ReactNode; className?: string; side?: 'center' | 'right';
}) {
  const ref = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => { close.current = onClose; });
  useEffect(() => {
    const previous = document.activeElement as HTMLElement | null;
    ref.current?.focus();
    function onKey(e: KeyboardEvent) {
      if (e.key === 'Escape') { e.stopPropagation(); close.current(); return; }
      if (e.key !== 'Tab' || !ref.current) return;
      const items = [...ref.current.querySelectorAll<HTMLElement>(FOCUSABLE)];
      if (items.length === 0) return;
      const [first, last] = [items[0], items[items.length - 1]];
      const at = document.activeElement;
      if (e.shiftKey && (at === first || at === ref.current)) { e.preventDefault(); last.focus(); }
      else if (!e.shiftKey && at === last) { e.preventDefault(); first.focus(); }
    }
    document.addEventListener('keydown', onKey);
    return () => { document.removeEventListener('keydown', onKey); previous?.focus?.(); };
  }, []);
  return (
    <div className={cn('fixed inset-0 z-40 flex bg-ink/45', side === 'center' ? 'items-center justify-center p-6' : 'justify-end')} onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div
        ref={ref}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        tabIndex={-1}
        className={cn('bg-card shadow-2xl outline-none', side === 'center' ? 'max-h-full w-full max-w-5xl overflow-hidden rounded-3xl' : 'h-full w-full max-w-md overflow-y-auto', className)}
      >
        {children}
      </div>
    </div>
  );
}
