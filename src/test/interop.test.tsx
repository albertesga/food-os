import { describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ReportsPage } from '@/features/reports/ReportsPage';
import { DataPage } from '@/features/data/DataPage';
import type { ConnectorView, DataPreviewResult, MonthlyReport, WeeklyReport } from '@/lib/interop';
import { mondayOf, shiftMonth } from '@/lib/interop';
import { setup } from './render';

const metrics = ['energy_kcal', 'protein_g', 'carbs_g', 'fat_g', 'fiber_g', 'vegetables_g', 'fruit_g'] as const;
const summary = { daysInRange: 7, daysLogged: 2, daysComplete: 1, entries: 3, consumed: 2, estimated: 1, imported: 0 };
const notices = ['Este informe resume tus registros. No es una valoración médica ni diagnostica nada.'];
const averages = metrics.map((m) => ({ metric: m, unit: m === 'energy_kcal' ? 'kcal' : 'g', value: m === 'energy_kcal' ? 2100 : null, partial: m === 'energy_kcal', daysWithData: 2, target: null }));

const weekly: WeeklyReport = {
  weekStart: '2026-12-14', from: '2026-12-14', to: '2026-12-20', generatedAt: '', appVersion: '0.1.0', summary,
  days: [{ date: '2026-12-14', hasLog: true, complete: false, provisional: true, entries: 2, missingSlots: ['Cena'],
    deviations: metrics.map((m) => ({ metric: m, registered: { value: 100, partial: false }, target: 90, diff: 10, pct: 11, status: m === 'fruit_g' ? 'no_data' : 'ok' })) }],
  averages, daysWithoutLogs: ['2026-12-15'], topMeals: [{ mealId: 1, name: 'Pollo con arroz', count: 2, favorite: true }],
  shopping: { listsCreated: 1, items: 10, itemsChecked: 4 }, prep: { batches: 2, grams: 1500, linkedMeals: 3 }, tolerancePct: 10, notices,
};

const monthly: MonthlyReport = {
  month: '2026-12', from: '2026-12-01', to: '2026-12-31', generatedAt: '', appVersion: '0.1.0', summary, averages,
  slotRegularity: [{ slot: 'Comida', daysLogged: 2, daysSkipped: 1, daysInRange: 31, pctLogged: 6.5 }], topMeals: [], topIngredients: [],
  variety: { distinctFoods: 5, weekly: [], groups: [], groupsPresent: 2, groupsTotal: 6, measure: 'g de porción comestible' },
  planVsActual: { metrics: [], plannedMeals: 0, consumed: 0, skipped: 0, pending: 0, unplanned: 0, ingredientChanges: 0 },
  adherence: [], tolerancePct: 10, weight: null, targets: { atStart: null, changes: [] }, notices,
};

describe('informes', () => {
  it('semanal: avisos, días provisionales, medias parciales y exportación PDF', async () => {
    const { calls } = setup(<ReportsPage />, (cmd) => (cmd === 'get_weekly_report' ? weekly : cmd === 'export_report' ? 'informe.pdf' : null));
    expect(await screen.findByText(/No es una valoración médica/)).toBeInTheDocument();
    expect(screen.getByText('Provisional')).toBeInTheDocument();
    expect(screen.getByText(/Sin registro: Cena/)).toBeInTheDocument();
    expect(screen.getAllByText(/≥ 2\.?100 kcal/).length).toBeGreaterThan(0);
    expect(screen.getAllByText('Sin dato').length).toBeGreaterThan(0);
    await userEvent.setup().click(screen.getByRole('button', { name: /PDF/ }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'export_report')?.args).toMatchObject({ kind: 'weekly', format: 'pdf' }));
    expect(await screen.findByText(/Guardado: informe.pdf/)).toBeInTheDocument();
  });

  it('mensual: sin peso ni cambios de objetivo lo dice', async () => {
    setup(<ReportsPage />, (cmd) => (cmd === 'get_weekly_report' ? weekly : cmd === 'get_monthly_report' ? monthly : null));
    await userEvent.setup().click(await screen.findByRole('radio', { name: 'Mensual' }));
    expect(await screen.findByText(/Sin mediciones de peso/)).toBeInTheDocument();
    expect(screen.getByText(/no hay objetivos guardados/)).toBeInTheDocument();
  });

  it('utilidades de fecha', () => {
    expect(mondayOf('2026-12-17')).toBe('2026-12-14');
    expect(shiftMonth('2026-12', 1)).toBe('2027-01');
    expect(shiftMonth('2027-01', -1)).toBe('2026-12');
  });
});

const info = {
  datasets: [
    { dataset: 'foods', label: 'Base de alimentos', healthData: false, dated: false },
    { dataset: 'intake', label: 'Registros de ingesta', healthData: true, dated: true },
  ],
  intakeEntries: 3, bodyMeasurements: 1, healthNotice: 'El fichero contendrá datos de salud',
};

const connector: ConnectorView = {
  id: 'bodyos_file', name: 'BODY OS', kind: 'file', source: 'Fichero', authentication: 'Ninguna', permissions: ['Leer el fichero elegido'],
  fields: ['Clasificación del día'], neverImports: ['Calorías'], destination: 'Sugerencias', provenanceLabel: 'BODY OS', purpose: 'Sugerir la etiqueta del día',
  instructions: ['Exporta'], notes: [], fileExtensions: ['json'], enabled: false, lastImportAt: null, lastError: null, importedRecords: 0, pendingSuggestions: 0, consent: [],
};

describe('datos y privacidad', () => {
  it('avisa de datos de salud al exportar registros', async () => {
    const { calls } = setup(<DataPage />, (cmd) => (cmd === 'get_export_info' ? info : cmd === 'export_dataset' ? { fileName: 'r.json', records: 3 } : null));
    expect(await screen.findAllByText(/datos de salud/)).toHaveLength(2);
    await userEvent.setup().click(screen.getByRole('button', { name: /^Exportar$/ }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'export_dataset')?.args).toEqual({ request: { dataset: 'intake', format: 'json', from: null, to: null } }));
    expect(await screen.findByText(/Exportados 3 registros/)).toBeInTheDocument();
  });

  it('importa con vista previa y días en conflicto omitidos salvo que se marquen', async () => {
    const preview: DataPreviewResult = {
      token: 't1',
      preview: { kind: 'intake', format: 'intake_csv', fileName: 'r.csv', recordsRead: 3, toImport: 1, duplicates: 1, errors: 0, warnings: 0, issues: [], conflictDays: ['2026-12-14'], sample: [], ignored: [] },
    };
    const job = { id: 1, kind: 'intake', connectorId: null, format: 'intake_csv', fileName: 'r.csv', status: 'completed', startedAt: '2026-12-10T10:00:00Z', finishedAt: '', recordsRead: 3, imported: 2, skipped: 0, errors: 0, duplicates: 1, warnings: 0, failure: null };
    const { calls } = setup(<DataPage />, (cmd) =>
      cmd === 'get_export_info' ? info : cmd === 'list_data_import_jobs' ? [] : cmd === 'list_connectors' ? [connector]
      : cmd === 'preview_data_import' ? preview : cmd === 'confirm_data_import' ? job : null);
    const u = userEvent.setup();
    await u.click(await screen.findByRole('radio', { name: 'Importar' }));
    await u.click(await screen.findByRole('button', { name: /Elegir fichero/ }));
    const card = await screen.findByLabelText('Vista previa de la importación');
    expect(within(card).getByText(/Todavía no se ha guardado nada/)).toBeInTheDocument();
    expect(calls.some((c) => c.cmd === 'confirm_data_import')).toBe(false);
    await u.click(within(card).getByRole('checkbox'));
    await u.click(within(card).getByRole('button', { name: 'Importar' }));
    await waitFor(() => expect(calls.find((c) => c.cmd === 'confirm_data_import')?.args).toEqual({ token: 't1', decisions: { includeDays: ['2026-12-14'] } }));
    expect(await screen.findByText(/Importación terminada: 2 importados/)).toBeInTheDocument();
  });

  it('conector desactivado por defecto: activar exige consentimiento', async () => {
    const { calls } = setup(<DataPage />, (cmd) =>
      cmd === 'get_export_info' ? info : cmd === 'list_connectors' ? [connector] : cmd === 'list_training_suggestions' ? [] : cmd === 'grant_connector' ? { ...connector, enabled: true } : null);
    const u = userEvent.setup();
    await u.click(await screen.findByRole('radio', { name: 'Conectores' }));
    expect(await screen.findByText('Desactivado')).toBeInTheDocument();
    const btn = screen.getByRole('button', { name: 'Activar' });
    expect(btn).toBeDisabled();
    await u.click(screen.getByLabelText(/Doy mi consentimiento/));
    await u.click(btn);
    await waitFor(() => expect(calls.find((c) => c.cmd === 'grant_connector')?.args).toEqual({ connectorId: 'bodyos_file' }));
    expect(screen.getByText(/Nunca añaden calorías/)).toBeInTheDocument();
  });

  it('borrar todo exige escribir BORRAR', async () => {
    const { calls } = setup(<DataPage />, (cmd) =>
      cmd === 'get_export_info' ? info : cmd === 'get_privacy_info' ? { dbPath: '/x/food-os.sqlite3', networkAccess: false, intakeEntries: 3, bodyMeasurements: 1, enabledConnectors: [] } : null);
    const u = userEvent.setup();
    await u.click(await screen.findByRole('radio', { name: 'Privacidad' }));
    expect(await screen.findByText(/no tiene acceso a Internet/)).toBeInTheDocument();
    const btn = screen.getByRole('button', { name: 'Borrar todo' });
    expect(btn).toBeDisabled();
    await u.type(screen.getByLabelText(/Escribe BORRAR/), 'borrar');
    expect(btn).toBeDisabled();
    await u.clear(screen.getByLabelText(/Escribe BORRAR/));
    await u.type(screen.getByLabelText(/Escribe BORRAR/), 'BORRAR');
    await u.click(btn);
    await waitFor(() => expect(calls.find((c) => c.cmd === 'delete_all_data')?.args).toEqual({ confirmation: 'BORRAR' }));
  });
});
