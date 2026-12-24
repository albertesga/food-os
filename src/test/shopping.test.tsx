import { describe, expect, it } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ShoppingPage } from '@/features/shopping/ShoppingPage';
import { PrepPage } from '@/features/prep/PrepPage';
import type { BatchPlan, ItemView, ListView, SafetyGuide } from '@/lib/shopping';
import { setup } from './render';

// Datos SINTÉTICOS: el backend está simulado; la UI solo muestra lo que recibe.
const purchase = (entryId: number, date: string, qty: number) => ({
  origin: { entryId, date, slotName: 'Comida', mealName: 'Bowl sintético', factor: 1 }, measure: 'raw_edible' as const, qty, steps: [], warning: null,
});

function item(p: Partial<ItemView> & Pick<ItemView, 'id' | 'label' | 'group'>): ItemView {
  return {
    foodId: `syn:${p.id}`, shortName: null, emoji: null, measure: 'raw_edible', requiredQty: 450, manualQty: null, freeUnit: null, uses: 3,
    useDetails: [purchase(1, '2026-12-14', 150), purchase(2, '2026-12-15', 180), purchase(3, '2026-12-18', 120)], warnings: [], status: 'need',
    purchasedQty: null, checked: false, removed: false, origin: 'plan', notes: null, pantry: { kind: 'quantity', qty: 200 },
    remaining: { needed: 450, fromPantry: 200, toBuy: 250, pantryNotApplied: false }, preferredUnit: null, displayQty: 250, displayUnit: 'g',
    price: { value: 8, per: 'kg', currency: '€', source: 'price_history', sourceNote: null, recordedOn: '2026-12-10' }, cost: 2, ...p,
  };
}

const list: ListView = {
  id: 5, name: 'Compra semana sintética', scope: 'week', dateFrom: '2026-12-14', dateTo: '2026-12-20', favorite: false, archived: false, sourceListId: null,
  createdAt: '2026-12-10', updatedAt: '2026-12-10', sourceEntries: 3, currency: '€',
  items: [
    item({ id: 1, label: 'Pollo sintético', group: 'meat_poultry' }),
    item({
      id: 2, label: 'Arroz sintético', group: 'grains', measure: 'cooked_edible', pantry: { kind: 'none' }, price: null, cost: null,
      remaining: { needed: 500, fromPantry: 0, toBuy: 500, pantryNotApplied: false }, displayQty: 500, warnings: ['Cantidad en cocinado: no hay rendimiento de cocción para pasarla a crudo.'],
    }),
  ],
  cost: { value: 2, priced: 1, total: 2, currency: '€', mixedCurrency: false },
};

function backend(cmd: string, args: Record<string, unknown>) {
  switch (cmd) {
    case 'list_shopping_lists': return [{ id: 5, name: list.name, scope: 'week', dateFrom: list.dateFrom, dateTo: list.dateTo, favorite: false, archived: false, items: 2, pending: 2, createdAt: '' }];
    case 'get_shopping_list': return list;
    case 'generate_shopping_list': return 5;
    case 'list_pantry_movements': return [];
    case 'shopping_list_text': return args.format === 'markdown' ? '# Compra' : 'grupo,alimento';
    case 'export_shopping_list': return 'compra.csv';
    default: return null;
  }
}

describe('Compra', () => {
  it('genera la semana y muestra grupos, despensa, medida y coste estimado', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<ShoppingPage />, backend);
    await user.click(screen.getByRole('button', { name: 'Generar lista' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'generate_shopping_list')).toBe(true));
    const gen = calls.find((c) => c.cmd === 'generate_shopping_list')!;
    expect((gen.args.input as { scope: { kind: string } }).scope.kind).toBe('week');

    const meat = await screen.findByRole('region', { name: 'Carne y aves' });
    const pollo = within(meat).getByRole('listitem', { name: 'Pollo sintético' });
    expect(within(pollo).getByTestId('to-buy')).toHaveTextContent('250 g');
    expect(within(pollo).getByText('3 usos')).toBeInTheDocument();
    expect(within(pollo).getByText(/se descuentan 200 g/)).toBeInTheDocument();
    expect(within(pollo).getByText(/estimación, tu precio/)).toBeInTheDocument();
    const grains = screen.getByRole('region', { name: 'Cereales' });
    expect(within(grains).getByText('cocinado')).toBeInTheDocument();
    expect(within(grains).getByText(/no hay rendimiento de cocción/)).toBeInTheDocument();
    expect(screen.getByText(/parcial: 1 de 2 con precio/)).toBeInTheDocument();
  });

  it('marca comprada actualizando la despensa y fija la cantidad sin tocar el plan', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<ShoppingPage />, backend);
    const pollo = await screen.findByRole('listitem', { name: 'Pollo sintético' });
    await user.selectOptions(within(pollo).getByLabelText('Estado de Pollo sintético'), 'purchased');
    await waitFor(() => expect(calls.some((c) => c.cmd === 'set_shopping_item_status')).toBe(true));
    expect(calls.find((c) => c.cmd === 'set_shopping_item_status')!.args).toMatchObject({ id: 1, input: { status: 'purchased', updatePantry: true } });

    await user.click(within(pollo).getByRole('button', { name: 'Pollo sintético', expanded: false }));
    expect(within(pollo).getByRole('list', { name: 'Usos planificados' }).children).toHaveLength(3);
    await user.type(within(pollo).getByLabelText('Cantidad (g)'), '500');
    await user.click(within(pollo).getByRole('button', { name: 'Fijar cantidad' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'set_shopping_item_qty' && c.args.qty === 500)).toBe(true));
    expect(calls.some((c) => c.cmd.includes('plan_entry'))).toBe(false);
  });

  it('exporta a CSV y copia en Markdown', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<ShoppingPage />, backend);
    await screen.findByRole('listitem', { name: 'Pollo sintético' });
    await user.click(screen.getByRole('button', { name: 'CSV' }));
    expect(await screen.findByText('Exportada: compra.csv')).toBeInTheDocument();
    expect(calls.find((c) => c.cmd === 'export_shopping_list')!.args).toMatchObject({ id: 5, format: 'csv' });
    await user.click(screen.getByRole('button', { name: 'Copiar' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'shopping_list_text' && c.args.format === 'markdown')).toBe(true));
  });

  it('añade un producto a mano con validación', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<ShoppingPage />, backend);
    await screen.findByRole('listitem', { name: 'Pollo sintético' });
    const form = screen.getByRole('form', { name: 'Añadir producto' });
    await user.click(within(form).getByRole('button', { name: 'Añadir' }));
    expect(await within(form).findByRole('alert')).toHaveTextContent('Escribe el nombre');
    await user.type(within(form).getByLabelText('Producto'), 'Papel de cocina');
    await user.type(within(form).getByLabelText('Cantidad'), '2');
    await user.type(within(form).getByLabelText('Unidad'), 'rollos');
    await user.click(within(form).getByRole('button', { name: 'Añadir' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'add_shopping_item')).toBe(true));
    expect(calls.find((c) => c.cmd === 'add_shopping_item')!.args).toMatchObject({ listId: 5, item: { label: 'Papel de cocina', qty: 2, freeUnit: 'rollos', measure: 'free' } });
  });
});

const guide: SafetyGuide = {
  version: 'syn', note: 'Fichas sintéticas de prueba.',
  sources: [{ id: 's1', name: 'Tabla sintética', publisher: 'Organismo sintético', url: 'https://example.org/t', retrievedOn: '2026-12-10' }],
  conditions: { fridge: 'Nevera a 4 °C o menos.', freezer: 'Congelador a −18 °C o menos.', sourceIds: ['s1'] },
  general: [{ text: 'Refrigera en 2 horas.', sourceId: 's1' }],
  entries: [
    { id: 'meat', titleEs: 'Carne cocinada', categories: ['meat_poultry'], fridge: '3–4 días', freezer: '2–6 meses (calidad)', handling: [], sourceId: 's1' },
    { id: 'rice', titleEs: 'Arroz cocido', categories: ['cereals_grains'], fridge: null, freezer: null, handling: ['Enfría rápido.'], sourceId: 's1' },
  ],
};

const batchPlan: BatchPlan = {
  entries: 3,
  groups: [{
    method: 'boiled', minutes: 20, withoutMinutes: 0,
    tasks: [{
      key: 'syn:rice', foodId: 'syn:rice', label: 'Arroz sintético', category: 'cereals_grains', method: 'boiled', cookedG: 500, rawG: 200, rawPartial: false, cookedPartial: false,
      minutes: 20, guidanceId: 'rice',
      uses: [{ origin: { entryId: 1, date: '2026-12-14', slotName: 'Comida', mealName: 'Bowl', factor: 1 }, cookedG: 150, rawG: 60 }],
    }],
  }],
};

function prepBackend(cmd: string) {
  switch (cmd) {
    case 'get_food_safety_guide': return guide;
    case 'get_batch_plan': return batchPlan;
    case 'list_prep_batches': return [];
    case 'record_prep_batch': return 1;
    default: return null;
  }
}

describe('Preparación', () => {
  it('agrupa por método y registra un lote sin plazo inventado', async () => {
    const user = userEvent.setup();
    const { calls } = setup(<PrepPage />, prepBackend);
    const boiled = await screen.findByRole('region', { name: 'Hervido' });
    expect(within(boiled).getByText('500 g cocinados')).toBeInTheDocument();
    expect(within(boiled).getByText(/200 g en crudo/)).toBeInTheDocument();
    await user.click(within(boiled).getByRole('button', { name: 'Registrar lote' }));
    const form = screen.getByRole('form', { name: 'Registrar preparación' });
    expect(within(form).getByTestId('no-duration')).toBeInTheDocument();
    expect(within(form).queryByText(/días/)).toBeNull();
    expect(within(form).getByText(/Organismo sintético, «Tabla sintética», consultado el 2026-12-10/)).toBeInTheDocument();
    await user.click(within(form).getByRole('button', { name: 'Guardar lote' }));
    await waitFor(() => expect(calls.some((c) => c.cmd === 'record_prep_batch')).toBe(true));
    const input = calls.find((c) => c.cmd === 'record_prep_batch')!.args.input as Record<string, unknown>;
    expect(input).toMatchObject({ quantityG: 500, method: 'boiled', expiresOn: null, guidanceId: 'rice', storage: 'fridge' });
    expect((input.meals as unknown[]).length).toBe(1);
  });

  it('muestra el plazo solo cuando la fuente lo da', async () => {
    const user = userEvent.setup();
    setup(<PrepPage />, prepBackend);
    await user.click(await screen.findByRole('tab', { name: 'Seguridad alimentaria' }));
    expect(screen.getByText('Nevera: 3–4 días')).toBeInTheDocument();
    expect(screen.getAllByTestId('no-duration')).toHaveLength(1);
  });
});
