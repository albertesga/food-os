import * as React from 'react';
import { ArrowLeft, ArrowRight, Loader2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { Notice } from '@/components/ui/notice';

export function StepLayout({
  title, subtitle, children, onSubmit, onBack, submitLabel = 'Siguiente', busy, error, aside,
}: {
  title: string; subtitle?: string; children: React.ReactNode; onSubmit: () => void; onBack?: () => void;
  submitLabel?: string; busy?: boolean; error?: string | null; aside?: React.ReactNode;
}) {
  return (
    <form
      className="flex min-h-0 flex-1 flex-col"
      onSubmit={(e) => {
        e.preventDefault();
        onSubmit();
      }}
      noValidate
    >
      <div className="flex-1 overflow-y-auto px-10 py-8">
        <header className="mb-6 max-w-3xl">
          <h1 className="text-3xl font-semibold tracking-tight">{title}</h1>
          {subtitle && <p className="mt-2 text-muted">{subtitle}</p>}
        </header>
        <div className="flex gap-8">
          <div className="flex min-w-0 max-w-4xl flex-1 flex-col gap-6">{children}</div>
          {aside && <aside className="hidden w-80 shrink-0 xl:block">{aside}</aside>}
        </div>
      </div>
      <footer className="flex items-center gap-3 border-t border-line bg-card/80 px-10 py-4 backdrop-blur">
        {onBack ? (
          <Button variant="ghost" onClick={onBack}>
            <ArrowLeft /> Atrás
          </Button>
        ) : <span />}
        <div className="flex-1">{error && <Notice tone="danger">{error}</Notice>}</div>
        <Button type="submit" size="lg" disabled={busy}>
          {busy ? <Loader2 className="animate-spin" /> : null}
          {submitLabel} {!busy && <ArrowRight />}
        </Button>
      </footer>
    </form>
  );
}
