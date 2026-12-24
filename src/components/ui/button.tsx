import * as React from 'react';
import { Slot } from '@radix-ui/react-slot';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

// Patrón de shadcn/ui (Button) adaptado al tema de FOOD OS.
const buttonVariants = cva(
  'inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-full text-sm font-medium transition-colors disabled:pointer-events-none disabled:opacity-40 [&_svg]:size-4 [&_svg]:shrink-0 cursor-pointer',
  {
    variants: {
      variant: {
        default: 'bg-brand text-white hover:brightness-110 shadow-sm',
        accent: 'bg-accent text-white hover:brightness-92 shadow-sm',
        outline: 'border border-line bg-card hover:bg-brand-soft',
        ghost: 'hover:bg-brand-soft',
        danger: 'bg-danger text-white hover:bg-danger/90',
      },
      size: { default: 'h-10 px-5', sm: 'h-8 px-3 text-xs', lg: 'h-12 px-7 text-base', icon: 'size-9' },
    },
    defaultVariants: { variant: 'default', size: 'default' },
  },
);

export interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {
  asChild?: boolean;
}

export function Button({ className, variant, size, asChild = false, type = 'button', ...props }: ButtonProps) {
  const Comp = asChild ? Slot : 'button';
  return <Comp type={type} className={cn(buttonVariants({ variant, size, className }))} {...props} />;
}
