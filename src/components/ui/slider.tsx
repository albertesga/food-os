import * as SliderPrimitive from '@radix-ui/react-slider';
import { cn } from '@/lib/utils';

// Patrón de shadcn/ui (Slider) sobre Radix: accesible por teclado.
export function Slider({ className, label, ...props }: SliderPrimitive.SliderProps & { label: string }) {
  return (
    <SliderPrimitive.Root className={cn('relative flex w-full touch-none select-none items-center py-2', className)} {...props}>
      <SliderPrimitive.Track className="relative h-1.5 w-full grow overflow-hidden rounded-full bg-line">
        <SliderPrimitive.Range className="absolute h-full bg-brand" />
      </SliderPrimitive.Track>
      <SliderPrimitive.Thumb aria-label={label} className="block size-5 rounded-full border-2 border-brand bg-card shadow transition-transform hover:scale-110" />
    </SliderPrimitive.Root>
  );
}
