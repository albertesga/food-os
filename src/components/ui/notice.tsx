import * as React from 'react';
import { AlertTriangle, Info, ShieldAlert } from 'lucide-react';
import { cn } from '@/lib/utils';

const styles = {
  info: ['bg-brand-soft text-brand', Info],
  warn: ['bg-warn-soft text-warn', AlertTriangle],
  danger: ['bg-danger-soft text-danger', ShieldAlert],
} as const;

export function Notice({ tone = 'info', children, className }: { tone?: keyof typeof styles; children: React.ReactNode; className?: string }) {
  const [cls, Icon] = styles[tone];
  return (
    <div role={tone === 'info' ? 'note' : 'alert'} className={cn('flex gap-2.5 rounded-xl px-3.5 py-3 text-sm', cls, className)}>
      <Icon className="mt-0.5 size-4 shrink-0" />
      <div className="flex-1">{children}</div>
    </div>
  );
}
