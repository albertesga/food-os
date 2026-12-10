import { describe, expect, it } from 'vitest';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { CustomFoodForm } from '@/features/food-db/CustomFoodForm';
import { FoodDetailPanel } from '@/features/food-db/FoodDetailPanel';
import { ImportReport, ImportView } from '@/features/food-db/ImportView';
import { SearchView } from '@/features/food-db/SearchView';
import type { CustomFoodInput, FoodDetail, FoodSource, FoodSummary, ImportJob } from '@/lib/foodDb';
import { setup } from './render';

const usda: FoodSource = {
  id: 'usda-fdc-foundation', name: 'USDA FDC Foundation', sourceType: 'official_analytical', license: 'CC0 1.0',
  licenseUrl: null, attribution: 'U.S. Department of Agriculture', redistribution: 'Libre', homepage: null, priority: 2, foodCount: 0,
};

const raw: FoodSummary = {
  id: 'usda:1', name: 'Arroz, crudo', kind: 'generic', preparationState: 'raw', basis: 'per_100g', brand: null, category: 'Cereales',
  foodGroup: null, sourceId: usda.id, sourceName: usda.name, sourceType: usda.sourceType, verificationStatus: 'official',
  energyKcal: 360, protein: 7, carbohydrate: null, fatTotal: 0.6, favorite: false, superseded: false,
};

const detail: FoodDetail = {
  ...raw, scientificName: null, sourceFoodId: '1', originalName: null, source: usda, obtainedAt: null, sourceUpdatedAt: null,
  quality: null, confidence: 'high', ediblePortionPct: null, notes: null, importJobId: 1,
  nutrients: [
    { code: 'energy_kcal', name: 'Energía', unit: 'kcal', group: 'energy', value: 360, status: 'reported', derivation: null },
    { code: 'sugars', name: 'Azúcares', unit: 'g', group: 'carbohydrate', value: null, status: null, derivation: null },
  ],
  portions: [], aliases: [], barcodes: [], derivedFrom: null, supersededBy: null, concept: null,
};

const job: ImportJob = {
  id: 7, sourceId: usda.id, format: 'usda_fdc_json', fileName: 'foundation.zip', conflictPolicy: 'skip', status: 'completed',
  startedAt: '', finishedAt: '', recordsRead: 10, imported: 8, skipped: 1, errors: 1, warnings: 2, duplicates: 0, conflicts: 0,
  possibleDuplicates: 0, missingNutrients: { fiber: 3 }, failure: null,
};

describe('base de alimentos', () => {
  it('muestra «—» y nunca 0 cuando falta un valor', async () => {
    setup(<SearchView onOpen={() => {}} />, (cmd) => (cmd === 'search_foods' ? { items: [raw], hasMore: false } : cmd === 'list_food_sources' ? [usda] : []));
    expect(await screen.findByText('Arroz, crudo')).toBeInTheDocument();
    expect(screen.getAllByText('—').length).toBeGreaterThan(0);
  });

  it('la ficha indica «Sin dato» para nutrientes ausentes y muestra la fuente', async () => {
    setup(<FoodDetailPanel id="usda:1" onClose={() => {}} onOpen={() => {}} />, (cmd) => (cmd === 'get_food' ? detail : null));
    expect(await screen.findAllByText(/Sin dato/)).not.toHaveLength(0);
    expect(screen.getAllByText(/USDA FDC Foundation/).length).toBeGreaterThan(0);
  });

  it('el formulario solo envía los nutrientes rellenados (vacío = sin dato, no 0)', async () => {
    let sent: CustomFoodInput | null = null;
    setup(
      <CustomFoodForm title="Nuevo" onCancel={() => {}} onSubmit={async (i) => { sent = i; return detail; }} onSaved={() => {}} />,
      () => null,
    );
    const user = userEvent.setup();
    await user.type(screen.getByLabelText('Nombre'), 'Barrita');
    await user.type(screen.getByLabelText(/Proteínas/), '10,5');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));
    await waitFor(() => expect(sent).not.toBeNull());
    expect((sent as unknown as CustomFoodInput).nutrients).toEqual([{ code: 'protein', value: 10.5 }]);
    expect((sent as unknown as CustomFoodInput).servingSize).toBeNull();
  });

  it('rechaza guardar sin nombre', async () => {
    setup(<CustomFoodForm title="Nuevo" onCancel={() => {}} onSubmit={async () => detail} onSaved={() => {}} />, () => null);
    await userEvent.setup().click(screen.getByRole('button', { name: 'Guardar' }));
    expect(await screen.findByText('El nombre es obligatorio.')).toBeInTheDocument();
  });

  it('el informe de importación muestra contadores y nutrientes sin dato', async () => {
    setup(<ImportReport jobId={7} />, (cmd) => (cmd === 'get_import_job' ? job : cmd === 'list_import_issues' ? [{ rowRef: 'r2', kind: 'error', field: 'protein', message: 'Valor no válido', sourceFoodId: null, foodId: null }] : null));
    expect(await screen.findByText(/Informe de importación/)).toBeInTheDocument();
    expect(await screen.findByText(/Valor no válido/)).toBeInTheDocument();
    expect(screen.getByText(/fiber 3/)).toBeInTheDocument();
  });

  it('importa solo tras la vista previa y aceptar la licencia', async () => {
    const preview = {
      token: 'tk', fileName: 'f.zip', sourceId: usda.id, format: 'usda_fdc_json',
      preview: { counts: job, issues: [{ rowRef: 'r2', kind: 'error', field: 'protein', message: 'Valor no válido', sourceFoodId: null, foodId: null }],
        sample: [{ name: 'Arroz, crudo', preparationState: 'raw', basis: 'per_100g', brand: null, sourceFoodId: '1', nutrients: [['energy_kcal', 360, 'kcal', 'reported'], ['fiber', null, 'g', 'not_available']] }],
        partial: true, recordsLimit: 5000 },
    };
    const { calls } = setup(<ImportView />, (cmd) =>
      cmd === 'list_bundled_datasets' ? [{ id: 'f', name: 'Foundation', sourceId: usda.id, fileName: 'f.zip', release: '2026-10', records: 424 }]
      : cmd === 'list_food_sources' ? [usda] : cmd === 'preview_bundled_dataset' ? preview : cmd === 'confirm_food_import' ? 7 : cmd === 'get_import_job' ? job : cmd === 'list_import_issues' ? [] : null);
    const u = userEvent.setup();
    await u.click(await screen.findByRole('button', { name: 'Vista previa de Foundation' }));
    expect(await screen.findByText(/Todavía no se ha importado nada/)).toBeInTheDocument();
    expect(screen.getByText(/Análisis parcial/)).toBeInTheDocument();
    expect(screen.getByText(/fiber sin dato/)).toBeInTheDocument();
    expect(screen.getByText(/Valor no válido/)).toBeInTheDocument();
    const importBtn = screen.getByRole('button', { name: 'Importar' });
    expect(importBtn).toBeDisabled();
    expect(calls.some((c) => c.cmd === 'confirm_food_import')).toBe(false);
    await u.click(screen.getByLabelText(/acepto las condiciones/));
    await u.click(importBtn);
    await waitFor(() => expect(calls.find((c) => c.cmd === 'confirm_food_import')?.args).toEqual({ token: 'tk', licenseAccepted: true }));
    expect(await screen.findByText(/Informe de importación/)).toBeInTheDocument();
  });
});
