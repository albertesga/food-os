import { useQuery } from '@tanstack/react-query';
import { Pie, PieChart, Cell } from 'recharts';
import { Notice } from '@/components/ui/notice';
import { api } from '@/lib/ipc';
import { fmt } from '@/lib/utils';

const COLORS = { protein: 'var(--color-protein)', carbs: 'var(--color-carbs)', fat: 'var(--color-fat)' };
const LABELS = { protein: 'Proteína', carbs: 'Hidratos', fat: 'Grasa' };

/**
 * Visualización A: distribución de la energía de los macronutrientes (g, kcal y %).
 * El cálculo lo hace Rust (energy_distribution); aquí solo se muestra.
 */
export function MacroDistribution({ proteinG, carbsG, fatG, targetKcal }: { proteinG: number | null; carbsG: number | null; fatG: number | null; targetKcal: number | null }) {
  const p = proteinG ?? 0, c = carbsG ?? 0, f = fatG ?? 0;
  const q = useQuery({
    queryKey: ['energy-distribution', p, c, f, targetKcal],
    queryFn: () => api.energyDistribution(p, c, f, targetKcal),
    placeholderData: (prev) => prev,
  });
  const d = q.data;
  if (!d) return null;
  const rows = (['protein', 'carbs', 'fat'] as const).map((k) => ({ key: k, ...d[k] }));
  const diff = d.diffKcal;
  return (
    <div className="flex flex-col gap-3" aria-label="Distribución de macronutrientes">
      <div className="flex items-center gap-4">
        <PieChart width={120} height={120}>
          <Pie data={rows.filter((r) => r.kcal > 0)} dataKey="kcal" nameKey="key" innerRadius={38} outerRadius={56} strokeWidth={2} isAnimationActive={false}>
            {rows.filter((r) => r.kcal > 0).map((r) => <Cell key={r.key} fill={COLORS[r.key]} />)}
          </Pie>
        </PieChart>
        <div className="flex-1">
          <p className="text-xs uppercase tracking-wide text-muted">Energía de los macros</p>
          <p className="text-2xl font-semibold">{fmt(d.macrosKcal)} <span className="text-sm font-normal text-muted">kcal</span></p>
        </div>
      </div>
      <table className="w-full text-sm">
        <thead className="text-xs text-muted">
          <tr><th className="text-left font-normal">Macro</th><th className="text-right font-normal">g</th><th className="text-right font-normal">kcal</th><th className="text-right font-normal">% energía</th></tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.key}>
              <td className="py-1"><span className="mr-2 inline-block size-2.5 rounded-full" style={{ background: COLORS[r.key] }} />{LABELS[r.key]}</td>
              <td className="text-right tabular-nums">{fmt(r.grams)}</td>
              <td className="text-right tabular-nums">{fmt(r.kcal)}</td>
              <td className="text-right tabular-nums">{r.pctEnergy == null ? '—' : `${fmt(r.pctEnergy)} %`}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="text-xs text-muted">% calculado con 4 / 4 / 9 kcal por gramo (Reglamento UE 1169/2011, anexo XIV). Sobre la energía de los tres macros, no sobre el objetivo.</p>
      {diff != null && Math.abs(diff) >= 1 && (
        <Notice tone="warn">
          Los gramos suman {fmt(d.macrosKcal)} kcal: {diff > 0 ? '+' : '−'}{fmt(Math.abs(diff))} kcal respecto al objetivo de {fmt(d.targetKcal)} kcal. No lo ajustamos automáticamente.
        </Notice>
      )}
    </div>
  );
}
