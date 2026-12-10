// Ilustración del plato generada a partir de los ingredientes actuales. Determinista: la posición de
// cada pieza depende solo de (alimento, posición) y de su peso. Solo presentación: no calcula nutrientes.
import { useId, useMemo, type ReactElement } from 'react';
import type { CulinaryRole } from '@/lib/engine';
import { PLATE_FORMATS, ROLE_ORDER, type PlateFormat } from '@/lib/meals';
import { hash, lookFor, rng, shade, type Look } from './look';
import { piece, PIECE_SIZE } from './pieces';

export interface PlateItem {
  key: string;
  foodId: string;
  name: string;
  role: CulinaryRole | null;
  /** Peso comestible (g) o volumen (ml) según el motor; solo fija el tamaño relativo. */
  grams: number;
}

interface Prepared extends PlateItem { look: Look; seed: number; w: number }
interface Placed { x: number; y: number; rot: number; s: number; item: Prepared; k: number }

const C = 200;
const MIN_SHARE = 0.06;
const WRAPPER = /tortilla|wrap|pita|lavash/;
const BREAD = /bread|\bpan\b|bun|bagel|baguette|tortilla/;

function prepare(items: PlateItem[]): Prepared[] {
  const order = (r: CulinaryRole | null) => (r ? ROLE_ORDER.indexOf(r) : ROLE_ORDER.length);
  return items
    .map((i, k) => ({ i, k }))
    .sort((a, b) => order(a.i.role) - order(b.i.role) || a.k - b.k)
    .map(({ i, k }) => ({
      ...i,
      look: lookFor(i.name, i.role, `${i.foodId}:${k}`),
      seed: hash(`${i.foodId}:${k}`),
      w: Math.max(0, i.grams),
    }));
}

/** Reparte `total` en partes proporcionales al peso con un mínimo visible. */
function shares(items: Prepared[]): number[] {
  const sum = items.reduce((a, i) => a + i.w, 0);
  if (sum <= 0) return items.map(() => 1 / Math.max(1, items.length));
  const raw = items.map((i) => Math.max(MIN_SHARE, i.w / sum));
  const t = raw.reduce((a, b) => a + b, 0);
  return raw.map((r) => r / t);
}

function count(area: number, s: number, density = 0.55) {
  return Math.max(2, Math.min(140, Math.round((area * density) / (s * s * 2.2))));
}

function inSector(it: Prepared, a0: number, a1: number, r0: number, r1: number, cx = C, cy = C): Placed[] {
  const rnd = rng(it.seed);
  const s = PIECE_SIZE[it.look.texture];
  const n = count(0.5 * (a1 - a0) * (r1 * r1 - r0 * r0), s);
  return Array.from({ length: n }, (_, k) => {
    const r = Math.sqrt(r0 * r0 + rnd() * (r1 * r1 - r0 * r0));
    const pad = Math.min((a1 - a0) / 2.2, (s * 0.8) / Math.max(r, 1));
    const a = a0 + pad + rnd() * Math.max(0, a1 - a0 - 2 * pad);
    const rr = Math.min(r, r1 - s * 0.7);
    return { x: cx + Math.cos(a) * rr, y: cy + Math.sin(a) * rr, rot: rnd() * 360, s: s * (0.85 + rnd() * 0.3), item: it, k };
  });
}

function inRect(it: Prepared, x: number, y: number, w: number, h: number, density = 0.55): Placed[] {
  const rnd = rng(it.seed);
  const s = PIECE_SIZE[it.look.texture];
  const n = count(w * h, s, density);
  const m = Math.min(s * 0.6, w / 3, h / 3);
  return Array.from({ length: n }, (_, k) => ({
    x: x + m + rnd() * Math.max(0, w - 2 * m),
    y: y + m + rnd() * Math.max(0, h - 2 * m),
    rot: rnd() * 360,
    s: s * (0.85 + rnd() * 0.3),
    item: it,
    k,
  }));
}

function draw(p: Placed[]): ReactElement[] {
  return [...p]
    .sort((a, b) => a.y - b.y)
    .map((q) => {
      const rnd = rng(q.item.seed + q.k);
      return (
        <g key={`${q.item.key}-${q.k}`} transform={`translate(${q.x.toFixed(1)} ${q.y.toFixed(1)}) rotate(${q.rot.toFixed(0)})`}>
          {piece(q.item.look.texture, q.item.look, q.s, rnd)}
        </g>
      );
    });
}

/** Hilo de aceite o salsa sobre la zona (x0..x1). */
function drizzle(it: Prepared, x0: number, x1: number, yMid: number, amp: number): ReactElement {
  const rnd = rng(it.seed);
  const width = Math.max(1.6, Math.min(6, Math.sqrt(it.w) * 0.9));
  const off = (rnd() - 0.5) * amp;
  const phase = rnd() * Math.PI * 2;
  const pts: string[] = [];
  for (let k = 0; k <= 60; k++) {
    const x = x0 + 12 + ((x1 - x0 - 24) * k) / 60;
    const y = yMid + off + Math.sin(k * 0.22 + phase) * amp * 0.28 + Math.sin(k * 0.61 + phase) * amp * 0.06;
    pts.push(`${k ? 'L' : 'M'} ${x.toFixed(1)} ${y.toFixed(1)}`);
  }
  return (
    <g key={it.key} opacity={0.82}>
      <path d={pts.join(' ')} fill="none" stroke={it.look.accent} strokeWidth={width + 1} strokeLinecap="round" opacity={0.5} />
      <path d={pts.join(' ')} fill="none" stroke={it.look.color} strokeWidth={width} strokeLinecap="round" />
    </g>
  );
}

const isOverlay = (i: Prepared) => i.look.texture === 'drizzle' || i.look.texture === 'sprinkle';

function circular(items: Prepared[], format: PlateFormat, R: number, clip: string): ReactElement {
  const base = items.filter((i) => !isOverlay(i));
  const leafy = format === 'salad' ? base.filter((i) => i.look.texture === 'leaves') : [];
  const sectors = base.filter((i) => !leafy.includes(i));
  const sh = shares(sectors);
  let a = -Math.PI / 2;
  const placed: Placed[] = [];
  const tints: ReactElement[] = [];
  leafy.forEach((it) => placed.push(...inSector(it, 0, Math.PI * 2, 0, R)));
  sectors.forEach((it, k) => {
    const span = sh[k] * Math.PI * 2;
    const [r0, r1] = leafy.length ? [R * 0.18, R * 0.85] : [0, R];
    placed.push(...inSector(it, a, a + span, r0, r1));
    // Fondo suave de la zona de cada ingrediente (salvo sobre una base de hojas).
    if (!leafy.length && sectors.length > 0) {
      const p = (ang: number, r: number) => `${(C + Math.cos(ang) * r).toFixed(1)} ${(C + Math.sin(ang) * r).toFixed(1)}`;
      const d = sectors.length === 1
        ? `M ${C - R} ${C} a ${R} ${R} 0 1 0 ${2 * R} 0 a ${R} ${R} 0 1 0 ${-2 * R} 0`
        : `M ${C} ${C} L ${p(a, R + 8)} A ${R + 8} ${R + 8} 0 ${span > Math.PI ? 1 : 0} 1 ${p(a + span, R + 8)} Z`;
      tints.push(<path key={it.key} d={d} fill={shade(it.look.color, 0.45)} opacity={0.45} />);
    }
    a += span;
  });
  const sprinkles = items.filter((i) => i.look.texture === 'sprinkle').flatMap((it) => {
    const p = inSector(it, 0, Math.PI * 2, 0, R);
    return p.slice(0, Math.max(6, Math.min(60, Math.round(it.w * 3))));
  });
  return (
    <g clipPath={`url(#${clip})`}>
      {tints}
      {draw(placed)}
      {items.filter((i) => i.look.texture === 'drizzle').map((it, k) => drizzle(it, C - R, C + R, C - R * 0.3 + k * 28, R * 0.5))}
      {draw(sprinkles)}
    </g>
  );
}

function Container({ format, children, clip, R }: { format: PlateFormat; children: ReactElement; clip: string; R: number }) {
  const g = `${clip}-g`;
  switch (format) {
    case 'bowl':
    case 'warm_bowl':
    case 'salad': {
      const [outer, inner, edge] =
        format === 'warm_bowl' ? ['#c8794f', '#f3e4d6', '#c9ad95'] : format === 'salad' ? ['#b98552', '#f1e2c9', '#cfb48a'] : ['#e9e3d8', '#f7f3ec', '#d8cfbf'];
      return (
        <>
          <ellipse cx={C} cy={C + 188} rx={160} ry={10} fill="#1c2420" opacity={0.08} />
          <defs>
            <radialGradient id={g} cx="50%" cy="45%" r="55%">
              <stop offset="70%" stopColor={inner} />
              <stop offset="100%" stopColor={edge} />
            </radialGradient>
            <clipPath id={clip}><circle cx={C} cy={C} r={R + 6} /></clipPath>
          </defs>
          <circle cx={C} cy={C} r={190} fill={outer} />
          <circle cx={C} cy={C} r={190} fill="none" stroke={shade(outer, -0.15)} strokeWidth={2} />
          <circle cx={C} cy={C} r={R + 14} fill={`url(#${g})`} />
          {children}
          <circle cx={C} cy={C} r={R + 14} fill="none" stroke={shade(outer, -0.2)} strokeWidth={3} opacity={0.35} />
          {format === 'warm_bowl' && (
            <g className="steam" fill="none" stroke="#9aa39e" strokeWidth={3} strokeLinecap="round" opacity={0.45}>
              {[-40, 0, 40].map((dx) => (
                <path key={dx} d={`M ${C + dx} 70 q -12 -18 0 -34 q 12 -16 0 -32`} />
              ))}
            </g>
          )}
        </>
      );
    }
    case 'plate':
    case 'cold_plate':
    default: {
      const cold = format === 'cold_plate';
      return (
        <>
          <ellipse cx={C} cy={C + 190} rx={165} ry={9} fill="#1c2420" opacity={0.08} />
          <defs>
            <radialGradient id={g} cx="50%" cy="45%" r="60%">
              <stop offset="80%" stopColor={cold ? '#f5f9fb' : '#ffffff'} />
              <stop offset="100%" stopColor={cold ? '#dce8ef' : '#ece6db'} />
            </radialGradient>
            <clipPath id={clip}><circle cx={C} cy={C} r={R + 6} /></clipPath>
          </defs>
          <circle cx={C} cy={C} r={192} fill={cold ? '#eef4f7' : '#fbfaf6'} stroke={cold ? '#c9d9e3' : '#e3dccf'} strokeWidth={2} />
          <circle cx={C} cy={C} r={R + 16} fill={`url(#${g})`} stroke={cold ? '#d6e3eb' : '#eee8dd'} strokeWidth={1.5} />
          {children}
          {cold &&
            [[60, 90], [330, 120], [80, 320], [320, 300]].map(([x, y]) => (
              <path key={`${x}`} d={`M ${x - 5} ${y} h 10 M ${x} ${y - 5} v 10`} stroke="#9fc0d3" strokeWidth={1.5} strokeLinecap="round" />
            ))}
        </>
      );
    }
  }
}

function board(items: Prepared[], clip: string): ReactElement {
  const base = items.filter((i) => !isOverlay(i));
  const sh = shares(base);
  const [X, Y, W, H] = [34, 62, 332, 276];
  // Filas de hasta 3 celdas; el ancho de cada celda sigue su parte.
  const rows: Prepared[][] = [];
  base.forEach((it, k) => (k % 3 === 0 ? rows.push([it]) : rows[rows.length - 1].push(it)));
  const placed: Placed[] = [];
  const cells: ReactElement[] = [];
  let y = Y;
  let idx = 0;
  rows.forEach((row) => {
    const rs = row.map((_, k) => sh[idx + k]);
    const rowShare = rs.reduce((a, b) => a + b, 0);
    const h = (H * rowShare) / Math.max(1e-9, sh.reduce((a, b) => a + b, 0));
    let x = X;
    row.forEach((it, k) => {
      const w = (W * rs[k]) / rowShare;
      cells.push(<rect key={it.key} x={x + 3} y={y + 3} width={w - 6} height={h - 6} rx={10} fill={shade(it.look.color, 0.75)} opacity={0.55} />);
      placed.push(...inRect(it, x + 6, y + 6, w - 12, h - 12, 0.6));
      x += w;
    });
    y += h;
    idx += row.length;
  });
  return (
    <>
      <defs><clipPath id={clip}><rect x={X} y={Y} width={W} height={H} rx={18} /></clipPath></defs>
      <rect x={20} y={48} width={360} height={304} rx={26} fill="#c99a63" />
      {[90, 150, 210, 270, 320].map((yy) => (
        <path key={yy} d={`M 30 ${yy} q 85 -8 170 0 t 170 0`} stroke="#b4834e" strokeWidth={1.2} fill="none" opacity={0.6} />
      ))}
      <rect x={X} y={Y} width={W} height={H} rx={18} fill="#f4e7d3" />
      <g clipPath={`url(#${clip})`}>
        {cells}
        {draw(placed)}
        {items.filter((i) => i.look.texture === 'drizzle').map((it, k) => drizzle(it, X, X + W, Y + 80 + k * 40, 60))}
        {draw(items.filter((i) => i.look.texture === 'sprinkle').flatMap((it) => inRect(it, X, Y, W, H, 0.05)))}
      </g>
    </>
  );
}

/** Capas apiladas de abajo arriba dentro de [top, bottom]. */
function layers(items: Prepared[], top: number, bottom: number) {
  const sh = shares(items);
  let y = bottom;
  return items.map((it, k) => {
    const h = (bottom - top) * sh[k];
    y -= h;
    return { it, y, h };
  });
}

function wrap(items: Prepared[], clip: string): ReactElement {
  const shell = items.find((i) => i.role === 'carbohydrate' && WRAPPER.test(i.name.toLowerCase()));
  const fill = items.filter((i) => i !== shell && !isOverlay(i));
  const R = 118;
  const ls = layers(fill, C - R, C + R);
  const tortilla = shell?.look.color ?? '#ecd5a3';
  return (
    <>
      <ellipse cx={C} cy={C + 175} rx={150} ry={10} fill="#1c2420" opacity={0.08} />
      <defs><clipPath id={clip}><circle cx={C} cy={C} r={R} /></clipPath></defs>
      <circle cx={C} cy={C} r={158} fill={tortilla} stroke={shade(tortilla, -0.25)} strokeWidth={2} strokeDasharray={shell ? undefined : '8 6'} />
      <path d={`M ${C + 150} ${C} A 150 150 0 1 1 ${C + 120} ${C - 90} M ${C + 138} ${C + 20} A 132 132 0 1 1 ${C + 110} ${C - 70}`} fill="none" stroke={shade(tortilla, -0.18)} strokeWidth={2.5} opacity={0.6} />
      {shell && [[150, 60], [260, 80], [80, 230], [300, 290], [200, 352]].map(([x, y]) => <circle key={`${x}`} cx={x} cy={y} r={4} fill={shade(tortilla, -0.35)} opacity={0.5} />)}
      <circle cx={C} cy={C} r={R} fill="#f6efe2" />
      <g clipPath={`url(#${clip})`}>
        {ls.map(({ it, y, h }) => <rect key={it.key} x={C - R} y={y} width={2 * R} height={h} fill={shade(it.look.color, 0.55)} />)}
        {draw(ls.flatMap(({ it, y, h }) => inRect(it, C - R, y, 2 * R, h, 0.75)))}
        {items.filter((i) => i.look.texture === 'drizzle').map((it, k) => drizzle(it, C - R, C + R, C - 30 + k * 30, 40))}
        {draw(items.filter((i) => i.look.texture === 'sprinkle').flatMap((it) => inRect(it, C - R, C - R, 2 * R, 2 * R, 0.05)))}
      </g>
      <circle cx={C} cy={C} r={R} fill="none" stroke={shade(tortilla, -0.2)} strokeWidth={4} />
      {!shell && <text x={C} y={388} textAnchor="middle" fontSize={12} fill="#6b736e">Sin tortilla en la lista</text>}
    </>
  );
}

function edge(it: Prepared, x0: number, x1: number, y: number): string {
  const n = 14;
  const rnd = rng(it.seed);
  const pts: string[] = [];
  for (let k = 0; k <= n; k++) {
    const x = x0 + ((x1 - x0) * k) / n;
    const dy = it.look.texture === 'leaves' ? Math.sin(k * 1.7) * 5 + (rnd() - 0.5) * 3 : it.look.texture === 'rounds' ? -Math.abs(Math.sin(k * 0.9)) * 5 : (rnd() - 0.5) * 2;
    pts.push(`${x.toFixed(1)} ${(y + dy).toFixed(1)}`);
  }
  return pts.join(' L ');
}

function sandwich(items: Prepared[], clip: string): ReactElement {
  const bread = items.find((i) => i.role === 'carbohydrate' && BREAD.test(i.name.toLowerCase()));
  const fill = items.filter((i) => i !== bread && !isOverlay(i));
  const [X0, X1] = [62, 338];
  const ls = layers(fill, 120, 292);
  const crust = bread?.look.color ?? '#e3c08b';
  const dash = bread ? undefined : '8 6';
  return (
    <>
      <ellipse cx={C} cy={348} rx={170} ry={10} fill="#1c2420" opacity={0.08} />
      <defs><clipPath id={clip}><rect x={X0 - 14} y={100} width={X1 - X0 + 28} height={200} /></clipPath></defs>
      <rect x={X0 - 6} y={292} width={X1 - X0 + 12} height={44} rx={14} fill={shade(crust, 0.35)} stroke={shade(crust, -0.3)} strokeWidth={2} strokeDasharray={dash} />
      <g clipPath={`url(#${clip})`}>
        {ls.map(({ it, y, h }, k) => (
          <g key={it.key}>
            <path d={`M ${X0 - 12 + (k % 2) * 6} ${y + h} L ${edge(it, X0 - 12 + (k % 2) * 6, X1 + 12 - (k % 2) * 6, y)} L ${X1 + 12 - (k % 2) * 6} ${y + h} Z`} fill={it.look.color} stroke={it.look.accent} strokeWidth={1} />
            {draw(inRect(it, X0, y + 2, X1 - X0, Math.max(0, h - 4), 0.18))}
          </g>
        ))}
        {items.filter((i) => i.look.texture === 'drizzle').map((it, k) => drizzle(it, X0, X1, 200 + k * 20, 30))}
      </g>
      <path d={`M ${X0 - 8} 122 C ${X0 - 8} 40, ${X1 + 8} 40, ${X1 + 8} 122 Z`} fill={shade(crust, 0.15)} stroke={shade(crust, -0.3)} strokeWidth={2} strokeDasharray={dash} />
      {bread && [[150, 80], [200, 70], [250, 84], [180, 100], [230, 102]].map(([x, y]) => <ellipse key={`${x}`} cx={x} cy={y} rx={4} ry={2} fill="#fff7e6" opacity={0.8} />)}
      {!bread && <text x={C} y={388} textAnchor="middle" fontSize={12} fill="#6b736e">Sin pan en la lista</text>}
    </>
  );
}

function smoothie(items: Prepared[], clip: string): ReactElement {
  const base = items.filter((i) => i.look.texture !== 'sprinkle');
  const [top, bottom] = [92, 352];
  const ls = layers(base, top, bottom);
  const glass = `M 112 50 L 288 50 L 262 360 Q 260 372 248 372 L 152 372 Q 140 372 138 360 Z`;
  return (
    <>
      <ellipse cx={C} cy={378} rx={90} ry={8} fill="#1c2420" opacity={0.1} />
      <defs><clipPath id={clip}><path d={glass} /></clipPath></defs>
      <path d={glass} fill="#f4f7f6" />
      <g clipPath={`url(#${clip})`}>
        {ls.map(({ it, y, h }) => {
          const rnd = rng(it.seed);
          const wave = Array.from({ length: 9 }, (_, k) => `${100 + k * 25} ${(y + Math.sin(k + rnd()) * 3).toFixed(1)}`).join(' L ');
          return <path key={it.key} d={`M 100 ${y + h + 4} L ${wave} L 300 ${y + h + 4} Z`} fill={shade(it.look.color, 0.18)} opacity={0.95} />;
        })}
        {draw(items.filter((i) => i.look.texture === 'sprinkle').flatMap((it) => inRect(it, 130, top - 6, 140, 14, 0.2)))}
        {[[170, 300], [230, 250], [205, 180], [160, 220], [240, 330]].map(([x, y]) => <circle key={`${x}`} cx={x} cy={y} r={3} fill="#ffffff" opacity={0.45} />)}
      </g>
      <path d="M 232 20 L 214 160" stroke="#e8814a" strokeWidth={9} strokeLinecap="round" />
      <path d={glass} fill="none" stroke="#c9d3cf" strokeWidth={3} />
      <path d="M 124 70 L 146 350" stroke="#ffffff" strokeWidth={5} strokeLinecap="round" opacity={0.6} />
    </>
  );
}

export function PlateIllustration({ items, format }: { items: PlateItem[]; format: PlateFormat }) {
  const clip = `plate-${useId().replace(/[^a-zA-Z0-9-]/g, '')}`;
  const prepared = useMemo(() => prepare(items.filter((i) => i.grams > 0)), [items]);
  const R = format === 'plate' || format === 'cold_plate' ? 142 : 150;
  const desc = items.length
    ? `${PLATE_FORMATS[format]} con ${items.map((i) => `${i.name} ${Math.round(i.grams)} g`).join(', ')}`
    : `${PLATE_FORMATS[format]} vacío`;
  let body: ReactElement;
  switch (format) {
    case 'custom': body = board(prepared, clip); break;
    case 'wrap': body = wrap(prepared, clip); break;
    case 'sandwich': body = sandwich(prepared, clip); break;
    case 'smoothie': body = smoothie(prepared, clip); break;
    default: body = <Container format={format} clip={clip} R={R}>{circular(prepared, format, R, clip)}</Container>;
  }
  return (
    <svg viewBox="0 0 400 400" role="img" aria-label={`Ilustración: ${desc}`} className="plate-svg h-full w-full select-none">
      <title>{desc}</title>
      {body}
    </svg>
  );
}
