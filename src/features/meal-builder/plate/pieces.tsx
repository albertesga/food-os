// Piezas procedimentales (SVG) por textura. Cada pieza se dibuja centrada en (0,0) con tamaño `s`.
import type { ReactElement } from 'react';
import { shade, type Look, type Texture } from './look';

/** Tamaño base de pieza (px del viewBox de 400) por textura. */
export const PIECE_SIZE: Record<Texture, number> = {
  grains: 4.2, pasta: 7, cubes: 8.5, slices: 10, florets: 11, leaves: 13, rounds: 11, egg: 15, beans: 5,
  wedges: 10, drizzle: 4, sprinkle: 2.2, chunks: 8.5,
};

export function piece(t: Texture, look: Look, s: number, rnd: () => number): ReactElement {
  const { color: c, accent: a } = look;
  const light = shade(c, 0.35);
  switch (t) {
    case 'grains':
      return <ellipse rx={s * 0.6} ry={s * 0.27} fill={c} stroke={a} strokeWidth={0.35} />;
    case 'pasta':
      return (
        <g fill="none" strokeLinecap="round">
          <path d={`M ${-s} 0 Q 0 ${-s * 0.9} ${s} 0`} stroke={a} strokeWidth={s * 0.55} />
          <path d={`M ${-s} 0 Q 0 ${-s * 0.9} ${s} 0`} stroke={c} strokeWidth={s * 0.4} />
        </g>
      );
    case 'cubes':
      return (
        <g>
          <rect x={-s / 2} y={-s / 2} width={s} height={s} rx={s * 0.2} fill={c} stroke={a} strokeWidth={0.5} />
          <rect x={-s / 2 + s * 0.12} y={-s / 2 + s * 0.12} width={s * 0.45} height={s * 0.3} rx={s * 0.12} fill={light} opacity={0.6} />
        </g>
      );
    case 'slices':
      return (
        <g>
          <rect x={-s * 1.1} y={-s * 0.5} width={s * 2.2} height={s} rx={s * 0.45} fill={c} stroke={a} strokeWidth={0.6} />
          <path d={`M ${-s * 0.6} ${-s * 0.35} l ${s * 0.4} ${s * 0.7} M ${-s * 0.05} ${-s * 0.35} l ${s * 0.4} ${s * 0.7} M ${s * 0.5} ${-s * 0.35} l ${s * 0.3} ${s * 0.55}`} stroke={a} strokeWidth={s * 0.12} opacity={0.45} strokeLinecap="round" />
        </g>
      );
    case 'florets':
      return (
        <g>
          <rect x={-s * 0.12} y={0} width={s * 0.24} height={s * 0.7} rx={s * 0.1} fill={shade(c, 0.45)} />
          {[[-0.35, -0.05], [0.35, -0.05], [0, -0.35], [-0.2, 0.2], [0.2, 0.2]].map(([dx, dy], k) => (
            <circle key={k} cx={dx * s} cy={dy * s} r={s * 0.34} fill={k % 2 ? c : a} />
          ))}
        </g>
      );
    case 'leaves':
      return (
        <g>
          <path d={`M ${-s} 0 Q 0 ${-s * 0.75} ${s} 0 Q 0 ${s * 0.75} ${-s} 0 Z`} fill={c} stroke={a} strokeWidth={0.5} opacity={0.95} />
          <path d={`M ${-s * 0.85} 0 L ${s * 0.85} 0`} stroke={light} strokeWidth={0.6} />
        </g>
      );
    case 'rounds':
      return (
        <g>
          <circle r={s * 0.6} fill={c} stroke={a} strokeWidth={0.6} />
          <circle r={s * 0.4} fill={light} opacity={0.55} />
          {[0, 1, 2].map((k) => (
            <circle key={k} cx={Math.cos(k * 2.1) * s * 0.22} cy={Math.sin(k * 2.1) * s * 0.22} r={s * 0.07} fill={a} />
          ))}
        </g>
      );
    case 'egg':
      return (
        <g>
          <path d={`M ${-s} 0 C ${-s} ${-s * 0.9} ${s * 0.8} ${-s} ${s} ${-s * 0.1} C ${s * 1.1} ${s * 0.8} ${-s * 0.6} ${s} ${-s} 0 Z`} fill={c} stroke="#e8dcc4" strokeWidth={0.6} />
          <circle cx={s * 0.05} cy={-s * 0.05} r={s * 0.42} fill="#f4b235" />
          <circle cx={-s * 0.08} cy={-s * 0.18} r={s * 0.12} fill="#fbd27a" />
        </g>
      );
    case 'beans':
      return (
        <g>
          <ellipse rx={s * 0.55} ry={s * 0.4} fill={c} stroke={a} strokeWidth={0.4} />
          <ellipse cx={-s * 0.15} cy={-s * 0.12} rx={s * 0.18} ry={s * 0.1} fill={light} opacity={0.6} />
        </g>
      );
    case 'wedges':
      return (
        <g>
          <path d={`M ${-s} 0 A ${s} ${s} 0 0 1 ${s} 0 Z`} fill={c} stroke={a} strokeWidth={0.6} />
          <path d={`M ${-s * 0.75} 0 A ${s * 0.75} ${s * 0.75} 0 0 1 ${s * 0.75} 0`} fill="none" stroke={light} strokeWidth={s * 0.12} opacity={0.7} />
        </g>
      );
    case 'sprinkle':
      return <circle r={s} fill={c} />;
    case 'drizzle':
      return <circle r={s} fill={c} opacity={0.8} />;
    case 'chunks':
    default: {
      const pts = Array.from({ length: 6 }, (_, k) => {
        const ang = (k / 6) * Math.PI * 2;
        const r = s * (0.45 + rnd() * 0.25);
        return `${(Math.cos(ang) * r).toFixed(2)},${(Math.sin(ang) * r).toFixed(2)}`;
      });
      return <polygon points={pts.join(' ')} fill={c} stroke={a} strokeWidth={0.5} strokeLinejoin="round" />;
    }
  }
}
