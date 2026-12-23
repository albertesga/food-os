import { useEffect, useRef, useState } from 'react';
import { Loader2, Play } from 'lucide-react';
import type { RecipeVideo as Video } from '@/lib/recipes';
import { cn } from '@/lib/utils';

/**
 * Vídeo local de la técnica (ADR 0005). Se descarga entero a un `blob:` porque el protocolo de
 * recursos de la app no garantiza peticiones por rangos, que WebKit exige para reproducir.
 */
export function RecipeVideo({ video, className }: { video: Video; className?: string }) {
  const [src, setSrc] = useState<string | null>(null);
  const [state, setState] = useState<'idle' | 'loading' | 'ready' | 'error'>('idle');
  const alive = useRef(true);
  useEffect(() => { alive.current = true; return () => { alive.current = false; }; }, []);
  useEffect(() => () => { if (src) URL.revokeObjectURL(src); }, [src]);

  async function play() {
    setState('loading');
    try {
      const res = await fetch(`/recipe-videos/${video.file}`);
      if (!res.ok) throw new Error(String(res.status));
      const blob = new Blob([await res.arrayBuffer()], { type: 'video/mp4' });
      if (!alive.current) return;
      setSrc(URL.createObjectURL(blob));
      setState('ready');
    } catch {
      if (alive.current) setState('error');
    }
  }

  return (
    <figure className={cn('overflow-hidden rounded-2xl bg-ink text-white', className)}>
      <div className="relative aspect-video">
        {state === 'ready' && src ? (
          <video src={src} controls autoPlay loop muted playsInline aria-label={video.title} className="size-full object-contain" onError={() => setState('error')} />
        ) : (
          <button type="button" onClick={() => void play()} disabled={state === 'loading'} aria-label={`Ver vídeo: ${video.title}`} className="group size-full cursor-pointer">
            <img src={`/recipe-videos/${video.poster}`} alt="" className="size-full object-cover opacity-90 transition-opacity group-hover:opacity-100" />
            <span className="absolute inset-0 m-auto flex size-14 items-center justify-center rounded-full bg-accent text-white shadow-lg transition-transform group-hover:scale-105">
              {state === 'loading' ? <Loader2 className="size-6 animate-spin" /> : <Play className="ml-0.5 size-6 fill-current" />}
            </span>
          </button>
        )}
      </div>
      <figcaption className="px-3.5 py-2.5 text-xs">
        <span className="block text-sm font-medium">{video.title}</span>
        {state === 'error' && <span role="alert" className="block">No se ha podido reproducir este vídeo.</span>}
        <span className="text-white/75">Vídeo de una técnica parecida: {video.author} · {video.license} · Wikimedia Commons (recortado, sin audio)</span>
      </figcaption>
    </figure>
  );
}
