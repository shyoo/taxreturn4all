import { beforeEach, describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { MockEngine } from './mock';
import { TauriEngine, fromBoxes } from './tauri';
import { TaxAppState } from './state.svelte';
import type {
	PdfDocumentPreviewResult,
	YearOverYearComparison
} from './types';
import {
	formatYoyDelta,
	formatYoyValue,
	groupYoyLines,
	yoyDeltaSign
} from '../util/yoy';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const ipc = vi.mocked(invoke);

describe('Track 3 & Track 4: 2026 jurisdictions, YoY comparison, and PDF preview', () => {
	beforeEach(() => {
		ipc.mockReset();
	});

	it('MockEngine.listJurisdictions returns 2026 CA and NY and supports 2026 state forms & summary', async () => {
		const engine = new MockEngine();
		const jurs2026 = await engine.listJurisdictions({ tax_year: 2026 });

		expect(jurs2026.map((j) => j.code)).toEqual(['ca', 'ny']);
		const ca = jurs2026.find((j) => j.code === 'ca');
		const ny = jurs2026.find((j) => j.code === 'ny');
		expect(ca?.tax_year).toBe(2026);
		expect(ca?.primary_form).toBe('ca.f540');
		expect(ny?.tax_year).toBe(2026);
		expect(ny?.primary_form).toBe('ny.it201');

		await engine.newReturn({ tax_year: 2026, states: ['ca', 'ny'] });
		const forms = await engine.listForms();
		expect(forms.some((f) => f.id === 'ca.f540')).toBe(true);
		expect(forms.some((f) => f.id === 'ny.it201')).toBe(true);

		const summary = await engine.getSummary();
		expect(summary.jurisdictions.map((j) => j.id)).toEqual(['us', 'ca', 'ny']);
		// 2026 Federal Single standard deduction is $16,100 -> taxable = 85,550 - 16,100 = 69,450
		const f1040 = await engine.getForm({ form: 'us.f1040' });
		expect(f1040.lines.find((l) => l.id === 'us.f1040.l12')?.value).toBe('16100.00');
		expect(f1040.lines.find((l) => l.id === 'us.f1040.l15')?.value).toBe('69450.00');
	});

	it('TauriEngine serializes compare_prior_return and preview_pdf_documents IPC commands and exports fromBoxes', async () => {
		const engine = new TauriEngine();
		const yoyResponse: YearOverYearComparison = {
			prior_tax_year: 2024,
			current_tax_year: 2025,
			lines: [
				{
					id: 'us.f1040.l11',
					label: 'Adjusted Gross Income',
					category: 'income',
					prior_value: '78000.00',
					current_value: '85550.00',
					delta: '7550.00'
				}
			]
		};
		ipc.mockResolvedValueOnce(yoyResponse);
		const yoy = await engine.comparePriorReturn({
			path: 'C:\\synthetic\\prior-2024.t4a',
			passphrase: 'synthetic-passphrase'
		});
		expect(yoy).toEqual(yoyResponse);
		expect(ipc).toHaveBeenLastCalledWith('compare_prior_return', {
			path: 'C:\\synthetic\\prior-2024.t4a',
			passphrase: 'synthetic-passphrase'
		});

		const pdfResponse: PdfDocumentPreviewResult = {
			documents: [
				{
					kind: 'w2',
					page: 1,
					boxes: { '1': '50000.00', '2': '5000.00', c: 'Synthetic Corp' },
					confidence_notes: ['Parsed text layer']
				}
			],
			warnings: [
				{
					kind: 'pii_column_stripped',
					field: 'a',
					message: 'SSN masked'
				}
			]
		};
		ipc.mockResolvedValueOnce(pdfResponse);
		const preview = await engine.previewPdfDocuments({ path: 'C:\\synthetic\\w2.pdf' });
		expect(preview).toEqual(pdfResponse);
		expect(ipc).toHaveBeenLastCalledWith('preview_pdf_documents', {
			path: 'C:\\synthetic\\w2.pdf'
		});

		expect(fromBoxes({ '1': '50000.00', c: 'Synthetic Corp' }, 'w2')).toEqual({
			wages_tips: '50000.00',
			employer_name: 'Synthetic Corp'
		});
	});

	it('MockEngine.comparePriorReturn computes deterministic YoY lines and enforces passphrase on encrypted saves', async () => {
		const engine = new MockEngine();
		await expect(engine.comparePriorReturn({ path: '  ' })).rejects.toThrow(
			'Prior-year return file path is required.'
		);

		const yoy = await engine.comparePriorReturn({ path: 'prior-2024.t4a' });
		expect(yoy.prior_tax_year).toBe(2024);
		expect(yoy.current_tax_year).toBe(2025);
		const wagesLine = yoy.lines.find((l) => l.id === 'us.f1040.l1z');
		expect(wagesLine).toMatchObject({
			prior_value: '78000.00',
			current_value: '84500.00',
			delta: '6500.00'
		});

		// Encrypted saved return requires passphrase for YoY comparison
		await engine.saveReturn({ path: 'encrypted-prior.t4a', passphrase: 'secret' });
		await expect(engine.comparePriorReturn({ path: 'encrypted-prior.t4a' })).rejects.toMatchObject({
			code: 'crypto'
		});
		const unlocked = await engine.comparePriorReturn({
			path: 'encrypted-prior.t4a',
			passphrase: 'secret'
		});
		expect(unlocked.lines.length).toBeGreaterThan(0);
	});

	it('MockEngine.previewPdfDocuments returns synthetic W-2 preview without mutating return until confirmed', async () => {
		const engine = new MockEngine();
		await expect(engine.previewPdfDocuments({ path: '' })).rejects.toThrow(
			'PDF file path is required.'
		);

		const beforeSummary = await engine.getSummary();
		const beforeAgi = beforeSummary.jurisdictions.find((j) => j.id === 'us')?.agi;
		expect(beforeAgi).toBe('85550.00');

		const preview = await engine.previewPdfDocuments({ path: 'synthetic-w2.pdf' });
		expect(preview.documents).toHaveLength(1);
		expect(preview.documents[0].kind).toBe('w2');
		expect(preview.documents[0].boxes['1']).toBe('92000.00');
		expect(preview.warnings.some((w) => w.kind === 'pii_column_stripped')).toBe(true);

		// Preview alone must not mutate the active return
		const afterPreviewSummary = await engine.getSummary();
		expect(afterPreviewSummary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('85550.00');

		// Confirming with canonical box keys adds the W-2 and updates AGI
		const delta = await engine.addDocument({
			kind: preview.documents[0].kind,
			data: preview.documents[0].boxes
		});
		expect(delta.summary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('177550.00');
	});

	it('TaxAppState keeps yoyComparison fresh across mutations, auto-populates on importPriorReturn, and clears on newReturn/openReturn', async () => {
		const state = new TaxAppState();
		expect(state.yoyComparison).toBeNull();

		// 1. Explicit comparePriorReturn populates yoyComparison
		await state.comparePriorReturn({ path: 'prior-2024.t4a' });
		expect(state.yoyComparison?.lines.find((l) => l.id === 'us.f1040.l11')?.current_value).toBe('85550.00');

		// 2. setFact automatically refreshes yoyComparison
		await state.setFact('us.deductions.student_loan_interest', '2000.00');
		expect(state.yoyComparison?.lines.find((l) => l.id === 'us.f1040.l11')?.current_value).toBe('83550.00');

		// 3. addDocument (PDF confirm flow) automatically refreshes yoyComparison
		const preview = await state.previewPdfDocuments({ path: 'demo-w2.pdf' });
		await state.addDocument({
			kind: preview.documents[0].kind,
			data: preview.documents[0].boxes
		});
		expect(state.yoyComparison?.lines.find((l) => l.id === 'us.f1040.l1z')?.current_value).toBe('176500.00');
		expect(state.yoyComparison?.lines.find((l) => l.id === 'us.f1040.l11')?.current_value).toBe('175550.00');

		// 4. import1099bCsv automatically refreshes yoyComparison
		await state.import1099bCsv({ path: 'lots.csv', wash_sale_reviewed: true });
		expect(state.yoyComparison?.lines.find((l) => l.id === 'us.f1040.l11')?.current_value).toBe('177050.00');

		// 5. newReturn clears yoyComparison
		await state.newReturn({ tax_year: 2026, states: ['ca', 'ny'] });
		expect(state.yoyComparison).toBeNull();

		// 6. importPriorReturn automatically populates yoyComparison
		await state.importPriorReturn({ path: 'prior-2025.t4a' });
		expect(state.yoyComparison).not.toBeNull();
		expect(state.yoyComparison?.prior_tax_year).toBe(2025);
		expect(state.yoyComparison?.current_tax_year).toBe(2026);

		// 7. openReturn clears yoyComparison
		await state.engine.saveReturn({ path: 'saved-2026.t4a' });
		await state.openReturn({ path: 'saved-2026.t4a' });
		expect(state.yoyComparison).toBeNull();
	});

	it('formats YoY values, signed deltas, null placeholders, and category groups accurately', () => {
		expect(formatYoyValue('85550.00')).toBe('$85,550.00');
		expect(formatYoyValue(null)).toBe('—');
		expect(formatYoyValue(undefined)).toBe('—');

		expect(formatYoyDelta('6500.00')).toBe('+$6,500.00');
		expect(formatYoyDelta('-420.50')).toBe('-$420.50');
		expect(formatYoyDelta('0.00')).toBe('$0.00');
		expect(formatYoyDelta(null)).toBe('—');

		expect(yoyDeltaSign('6500.00')).toBe('positive');
		expect(yoyDeltaSign('-420.50')).toBe('negative');
		expect(yoyDeltaSign('0.00')).toBe('zero');
		expect(yoyDeltaSign(null)).toBe('missing');

		const groups = groupYoyLines([
			{
				id: 'ca.f540.l48',
				label: 'Total California tax',
				category: 'state',
				prior_value: '3850.00',
				current_value: '4297.00',
				delta: '447.00'
			},
			{
				id: 'us.f1040.l11',
				label: 'AGI',
				category: 'income',
				prior_value: '78820.00',
				current_value: '85550.00',
				delta: '6730.00'
			},
			{
				id: 'us.f1040.l24',
				label: 'Total tax',
				category: 'tax_and_credits',
				prior_value: null,
				current_value: '10435.00',
				delta: null
			}
		]);
		expect(groups.map((g) => g.category)).toEqual(['income', 'tax_and_credits', 'state']);
		expect(groups.map((g) => g.label)).toEqual(['Income', 'Tax & Credits', 'State']);
	});
});
