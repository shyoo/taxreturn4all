import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { MockEngine } from './mock';
import { TauriEngine } from './tauri';
import { TaxAppState } from './state.svelte';
import type { Delta, Import1099bResult, ImportPriorReturnResult, Summary } from './types';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);

describe('Import IPC and state integration', () => {
	beforeEach(() => {
		ipc.mockReset();
	});

	it('TauriEngine serializes import_1099b_csv and import_prior_return with snake_case args and preserves warnings', async () => {
		const engine = new TauriEngine();
		const summary: Summary = {
			jurisdictions: [
				{
					id: 'us',
					label: 'Federal Form 1040',
					refund_or_owed: '-450.00',
					total_tax: '450.00',
					agi: '3000.00'
				}
			]
		};
		const delta: Delta = {
			changed: [{ id: 'us.f1040.l7a', value: '3000.00' }],
			summary,
			diagnostics_changed: true
		};

		const csvResponse: Import1099bResult = {
			imported_lots: 2,
			facts_applied: 13,
			skipped_facts: [],
			warnings: [
				{
					kind: 'missing_basis',
					lot_index: 1,
					row: 3,
					field: 'box1e',
					message: 'Missing cost basis on row 3; leaving box1e absent (never invented as $0)'
				},
				{
					kind: 'wash_sale_review_required',
					lot_index: 0,
					row: 2,
					field: 'wash_sale_reviewed',
					message: 'Cross-account/spouse/IRA wash-sale review not yet confirmed for lot 0'
				}
			],
			delta
		};

		ipc.mockResolvedValueOnce(csvResponse);
		const csvRes = await engine.import1099bCsv({
			path: 'C:\\synthetic\\lots.csv',
			start_index: 0,
			wash_sale_reviewed: false
		});
		expect(csvRes).toEqual(csvResponse);
		expect(ipc).toHaveBeenLastCalledWith('import_1099b_csv', {
			path: 'C:\\synthetic\\lots.csv',
			start_index: 0,
			wash_sale_reviewed: false
		});

		const priorResponse: ImportPriorReturnResult = {
			prior_tax_year: 2024,
			facts_applied: 5,
			skipped_facts: ['us.info.ignored_note'],
			capital_loss: {
				taxable_income: '45000.00',
				schd_l7: '-1500.00',
				schd_l15: '-7500.00',
				schd_l16: '-9000.00',
				schd_l21: '-3000.00',
				short_term_carryover: '0.00',
				long_term_carryover: '6000.00'
			},
			charitable_count: 1,
			rental_passive_count: 0,
			asset_count: 2,
			warnings: [],
			delta
		};

		ipc.mockResolvedValueOnce(priorResponse);
		const priorRes = await engine.importPriorReturn({
			path: 'C:\\synthetic\\prior.t4a',
			passphrase: 'synthetic-passphrase'
		});
		expect(priorRes).toEqual(priorResponse);
		expect(ipc).toHaveBeenLastCalledWith('import_prior_return', {
			path: 'C:\\synthetic\\prior.t4a',
			passphrase: 'synthetic-passphrase'
		});
	});

	it('MockEngine import1099bCsv and importPriorReturn emit warnings and update summary', async () => {
		const engine = new MockEngine();
		const before = await engine.getSummary();
		const beforeUsAgi = before.jurisdictions.find((j) => j.id === 'us')?.agi;
		expect(beforeUsAgi).toBe('85550.00');

		// Unreviewed wash sales emit warning and do not alter capital gain until reviewed
		const unreviewed = await engine.import1099bCsv({
			path: 'synthetic.csv',
			wash_sale_reviewed: false
		});
		expect(unreviewed.imported_lots).toBe(1);
		expect(unreviewed.warnings.some((w) => w.kind === 'wash_sale_review_required')).toBe(true);
		expect(unreviewed.delta.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('85550.00');

		// Reviewed lot adds $1,500.00 net gain (5000 - 3500) to AGI
		const reviewed = await engine.import1099bCsv({
			path: 'synthetic.csv',
			wash_sale_reviewed: true
		});
		expect(reviewed.warnings).toEqual([]);
		expect(reviewed.delta.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('87050.00');

		// Prior return carryover reduces AGI by $3,000.00
		const prior = await engine.importPriorReturn({ path: 'prior.t4a' });
		expect(prior.prior_tax_year).toBe(2024);
		expect(prior.facts_applied).toBe(5);
		expect(prior.capital_loss?.long_term_carryover).toBe('1500.00');
		expect(prior.delta.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('84050.00');
	});

	it('TaxAppState import actions apply delta, refresh diagnostics, and record errors', async () => {
		const state = new TaxAppState();
		const initialCounter = state.deltaCounter;

		const res = await state.import1099bCsv({
			path: 'demo-1099b.csv',
			wash_sale_reviewed: true
		});
		expect(res.imported_lots).toBe(1);
		expect(state.deltaCounter).toBe(initialCounter + 1);
		expect(state.lastDelta).toEqual(res.delta);
		expect(state.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('87050.00');

		const priorRes = await state.importPriorReturn({ path: 'demo-prior.t4a' });
		expect(priorRes.facts_applied).toBe(5);
		expect(state.deltaCounter).toBe(initialCounter + 2);
		expect(state.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('84050.00');

		await expect(state.import1099bCsv({ path: '   ' })).rejects.toThrow(
			'CSV file path is required.'
		);
		expect(state.error).toContain('CSV file path is required.');
	});

	it('TauriEngine supports prior-year PDF carryover import and preserves carryover_review_required warnings', async () => {
		const engine = new TauriEngine();
		const delta: Delta = {
			changed: [{ id: 'us.f1040.l7a', value: '-3000.00' }],
			summary: {
				jurisdictions: [
					{
						id: 'us',
						label: 'Federal Form 1040',
						refund_or_owed: '500.00',
						total_tax: '9000.00',
						agi: '87000.00'
					}
				]
			},
			diagnostics_changed: true
		};

		const pdfResponse: ImportPriorReturnResult = {
			prior_tax_year: 2024,
			facts_applied: 5,
			skipped_facts: [],
			capital_loss: {
				taxable_income: '67400.00',
				schd_l7: '-4000.00',
				schd_l15: '-8000.00',
				schd_l16: '-12000.00',
				schd_l21: '-3000.00',
				short_term_carryover: '1000.00',
				long_term_carryover: '8000.00'
			},
			charitable_count: 0,
			rental_passive_count: 0,
			asset_count: 0,
			warnings: [
				{
					kind: 'carryover_review_required',
					message: 'Verify negative taxable income if Form 1040 Line 15 is $0.'
				}
			],
			delta
		};

		ipc.mockResolvedValueOnce(pdfResponse);
		const res = await engine.importPriorReturn({ path: 'C:\\synthetic\\prior-2024.pdf' });
		expect(res).toEqual(pdfResponse);
		expect(res.warnings[0]?.kind).toBe('carryover_review_required');
		expect(ipc).toHaveBeenLastCalledWith('import_prior_return', {
			path: 'C:\\synthetic\\prior-2024.pdf',
			passphrase: undefined
		});
	});
});
