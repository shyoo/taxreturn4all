import { describe, it, expect, beforeEach } from 'vitest';
import { MockEngine } from './mock';

describe('MockEngine client contract and calculations', () => {
	let engine: MockEngine;

	beforeEach(() => {
		engine = new MockEngine();
	});

	it('initializes with a valid synthetic return and summary', async () => {
		const summary = await engine.getSummary();
		expect(summary.jurisdictions.length).toBe(2);

		const us = summary.jurisdictions.find((j) => j.id === 'us');
		const ca = summary.jurisdictions.find((j) => j.id === 'ca');

		expect(us).toBeDefined();
		expect(us?.refund_or_owed.startsWith('+')).toBe(true);
		expect(ca).toBeDefined();
		expect(ca?.total_tax).toBeDefined();
	});

	it('returns a comprehensive line-by-line Form 1040 view', async () => {
		const form = await engine.getForm({ form: 'us.f1040' });
		expect(form.form).toBe('us.f1040');
		expect(form.lines.length).toBeGreaterThanOrEqual(10);

		const line1z = form.lines.find((l) => l.id === 'us.f1040.l1z');
		const line11 = form.lines.find((l) => l.id === 'us.f1040.l11');
		const line15 = form.lines.find((l) => l.id === 'us.f1040.l15');
		const line24 = form.lines.find((l) => l.id === 'us.f1040.l24');

		expect(line1z?.value).toBe('84500.00');
		expect(line11?.value).toBe('85550.00');
		expect(line15?.value).toBe('70550.00');
		expect(line24?.computed).toBe(true);
	});

	it('updates facts and returns an accurate Delta with recomputed numbers', async () => {
		// Update student loan deduction to $2,000.00
		const delta = await engine.setFact({
			id: 'us.deductions.student_loan_interest',
			value: '2000.00'
		});

		expect(delta.changed.length).toBeGreaterThan(0);
		expect(delta.diagnostics_changed).toBe(true);

		// AGI should decrease by $2,000.00: from $85,550.00 to $83,550.00
		const agiLine = delta.changed.find((c) => c.id === 'us.f1040.l11');
		expect(agiLine?.value).toBe('83550.00');

		// Summary AGI should match
		const usSum = delta.summary.jurisdictions.find((j) => j.id === 'us');
		expect(usSum?.agi).toBe('83550.00');
	});

	it('supports undoing fact changes', async () => {
		expect(engine.canUndo()).toBe(false);

		await engine.setFact({
			id: 'us.deductions.student_loan_interest',
			value: '1500.00'
		});
		expect(engine.canUndo()).toBe(true);

		const undoneDelta = await engine.undo();
		expect(undoneDelta).not.toBeNull();
		expect(engine.canUndo()).toBe(false);

		// AGI reverts back to 85,550.00
		const revertedAgi = undoneDelta?.changed.find((c) => c.id === 'us.f1040.l11');
		expect(revertedAgi?.value).toBe('85550.00');
	});

	it('provides explain traces with formulas, clickable inputs, and citations', async () => {
		const expAgi = await engine.explain({ id: 'us.f1040.l11' });
		expect(expAgi.id).toBe('us.f1040.l11');
		expect(expAgi.formula).toContain('Line 9');
		expect(expAgi.inputs.length).toBe(2);
		expect(expAgi.inputs.some((i) => i.id === 'us.f1040.l9')).toBe(true);
		expect(expAgi.citations.length).toBeGreaterThan(0);
		expect(expAgi.citations[0].text).toContain('IRC §62');

		const expRefund = await engine.explain({ id: 'us.f1040.l34' });
		expect(expRefund.formula).toContain('Line 33');
		expect(expRefund.citations.some((c) => c.text.includes('IRC §6401'))).toBe(true);
	});

	it('provides audit diagnostics with severity and affected IDs', async () => {
		const diags = await engine.getDiagnostics();
		expect(diags.length).toBeGreaterThan(0);

		for (const d of diags) {
			expect(['error', 'warning', 'info', 'unsupported']).toContain(d.severity);
			expect(d.message.length).toBeGreaterThan(0);
			expect(d.ids.length).toBeGreaterThan(0);
		}
	});

	it('exports PDF package with page count and list of official forms', async () => {
		const res = await engine.exportPdf({ path: 'return.pdf' });
		expect(res.pages).toBe(6);
		expect(res.forms).toContain('Form 1040');
		expect(res.forms).toContain('California Form 540');
	});

	it('lists supported jurisdictions and dynamic active forms by return states', async () => {
		const jurs2025 = await engine.listJurisdictions({ tax_year: 2025 });
		expect(jurs2025.map((j) => j.code)).toEqual(['ca', 'ny']);
		expect(jurs2025.find((j) => j.code === 'ca')?.primary_form).toBe('ca.f540');
		expect(jurs2025.find((j) => j.code === 'ny')?.regime).toBe('progressive');
		const jurs2026 = await engine.listJurisdictions({ tax_year: 2026 });
		expect(jurs2026.map((j) => j.code)).toEqual(['ca', 'ny']);
		expect(jurs2026.every((j) => j.tax_year === 2026)).toBe(true);
		expect(await engine.listJurisdictions({ tax_year: 2027 })).toEqual([]);

		// Default active state is CA
		const caForms = await engine.listForms();
		expect(caForms.some((f) => f.id === 'us.f1040')).toBe(true);
		expect(caForms.some((f) => f.id === 'ca.f540')).toBe(true);
		expect(caForms.some((f) => f.id.startsWith('ny.'))).toBe(false);

		// Federal-only return omits all state forms
		await engine.newReturn({ tax_year: 2025, states: [] });
		const fedOnlyForms = await engine.listForms();
		expect(fedOnlyForms.some((f) => f.id === 'us.f1040')).toBe(true);
		expect(fedOnlyForms.some((f) => f.id.startsWith('ca.') || f.id.startsWith('ny.'))).toBe(false);
		expect((await engine.getSummary()).jurisdictions.map((j) => j.id)).toEqual(['us']);

		// Multi-state CA + NY includes both state form sets and summary jurisdictions
		await engine.newReturn({ tax_year: 2025, states: ['ca', 'ny'] });
		const multiForms = await engine.listForms();
		expect(multiForms.some((f) => f.id === 'ca.f540')).toBe(true);
		expect(multiForms.some((f) => f.id === 'ny.it201')).toBe(true);
		expect((await engine.getSummary()).jurisdictions.map((j) => j.id)).toEqual(['us', 'ca', 'ny']);
	});
});
