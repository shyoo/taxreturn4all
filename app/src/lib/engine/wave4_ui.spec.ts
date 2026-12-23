import { describe, expect, it } from 'vitest';
import { MockEngine } from './mock';
import { TaxAppState } from './state.svelte';

describe('Wave 4 forms, mock fixtures, rental repeat group & diagnostic routing', () => {
	it('MockEngine.getForm returns realistic titles and lines for all Wave 4 forms', async () => {
		const engine = new MockEngine();
		const expected: { form: string; titleContains: string; requiredLines: string[] }[] = [
			{
				form: 'ny.it203',
				titleContains: 'IT-203',
				requiredLines: ['ny.it203.l1.fed', 'ny.it203.l1.nys', 'ny.it203.l50', 'ny.it203.l67']
			},
			{
				form: 'ny.it2105_9',
				titleContains: 'IT-2105.9',
				requiredLines: ['ny.it2105_9.l14', 'ny.it2105_9.l17', 'ny.it2105_9.l24']
			},
			{
				form: 'ny.it209',
				titleContains: 'IT-209',
				requiredLines: ['ny.it209.l32', 'ny.it209.l42', 'ny.it209.l43']
			},
			{
				form: 'ny.it227',
				titleContains: 'IT-227',
				requiredLines: ['ny.it227.l1', 'ny.it227.p2.l1']
			},
			{
				form: 'ca.f540nr',
				titleContains: '540NR',
				requiredLines: ['ca.f540nr.l13', 'ca.f540nr.l32', 'ca.f540nr.l35', 'ca.f540nr.l74']
			},
			{
				form: 'ca.schcanr',
				titleContains: '540NR',
				requiredLines: ['ca.schcanr.l1a.a', 'ca.schcanr.l1a.e', 'ca.schcanr.l3', 'ca.schcanr.l5']
			},
			{
				form: 'us.f4562',
				titleContains: '4562',
				requiredLines: ['us.f4562.l12', 'us.f4562.l17', 'us.f4562.l19i.g', 'us.f4562.l22']
			},
			{
				form: 'us.f8283',
				titleContains: '8283',
				requiredLines: ['us.f8283.a.l1.0.fmv', 'us.f8283.a.l1.0.col_g', 'us.f8283.a.l1.0.col_h']
			}
		];

		for (const item of expected) {
			const view = await engine.getForm({ form: item.form });
			expect(view.form).toBe(item.form);
			expect(view.title).toContain(item.titleContains);
			for (const lineId of item.requiredLines) {
				const line = view.lines.find((l) => l.id === lineId);
				expect(line, `missing line ${lineId} on ${item.form}`).toBeDefined();
				expect(line?.computed).toBe(true);
				expect(line?.value).not.toBeNull();
			}
		}
	});

	it('TaxAppState.jumpToFix routes Wave 4 form lines and non-line interview facts cleanly', () => {
		const state = new TaxAppState();

		const formCases: [string, string][] = [
			['ny.it203.l50', 'ny.it203'],
			['ny.it2105_9.l24', 'ny.it2105_9'],
			['ny.it209.l43', 'ny.it209'],
			['ny.it227.p2.l1', 'ny.it227'],
			['ny.it227.l1', 'ny.it227'],
			['ca.f540nr.l74', 'ca.f540nr'],
			['ca.schcanr.l5', 'ca.schcanr'],
			['us.f4562.l22', 'us.f4562'],
			['us.f8283.a.l1.0.fmv', 'us.f8283']
		];
		for (const [id, expectedForm] of formCases) {
			state.jumpToFix({ severity: 'error', message: `Fix ${id}`, ids: [id] });
			expect(state.activeScreen).toBe('forms');
			expect(state.activeForm).toBe(expectedForm);
			expect(state.explainLineId).toBe(id);
		}

		// Non-line CA and NY facts route to the right interview section in both mock and desktop modes
		state.isMock = true;
		state.jumpToFix({ severity: 'error', message: 'CA residency', ids: ['ca.residency.status'] });
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('state_ca');

		state.isMock = false;
		state.jumpToFix({ severity: 'error', message: 'CA residency', ids: ['ca.residency.status'] });
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('california');

		state.jumpToFix({ severity: 'info', message: 'IT-209 claim', ids: ['ny.it209.claim_credit'] });
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('new_york');
	});

	it('TaxAppState manages us.rental.property repeat group lifecycle, renumbering, save/open, and diagnostic selection', async () => {
		const engine = new MockEngine();
		const state = new TaxAppState();
		state.engine = engine;
		state.isMock = true;

		expect(await state.changeGroup('us.rental.property')).toBe(true);
		expect(state.selectedInstances['us.rental.property']).toBe(0);
		expect(await state.setFact('us.rental.property.0.address.street', '100 First Rental Rd')).toBe(true);
		expect(await state.setFact('us.rental.property.0.l3', '18000.00')).toBe(true);

		expect(await state.changeGroup('us.rental.property')).toBe(true);
		expect(state.selectedInstances['us.rental.property']).toBe(1);
		expect(await state.setFact('us.rental.property.1.address.street', '200 Second Rental Ave')).toBe(true);
		expect(await state.setFact('us.rental.property.1.l3', '30000.00')).toBe(true);
		expect(await state.setFact('ca.rental.property.1.ca_depreciation_override', '4500.00')).toBe(true);

		const revBeforeRemove = state.interviewRevision;
		expect(await state.changeGroup('us.rental.property', 0)).toBe(true);
		expect(state.interviewRevision).toBe(revBeforeRemove + 1);
		expect(state.selectedInstances).toEqual({});

		// Verify survivor renumbering
		let income = await engine.getInterview({ section: 'income' });
		let rental = income.groups.find((g) => g.group === 'us.rental.property');
		expect(rental?.count).toBe(1);
		expect(rental?.instances[0].questions.find((q) => q.fact === 'us.rental.property.0.address.street')?.value).toBe(
			'200 Second Rental Ave'
		);
		expect(rental?.instances[0].questions.find((q) => q.fact === 'us.rental.property.0.l3')?.value).toBe('30000.00');
		expect(
			rental?.instances[0].questions.find((q) => q.fact === 'ca.rental.property.0.ca_depreciation_override')?.value
		).toBe('4500.00');

		// Save/open preserves the surviving rental property and answers
		await engine.saveReturn({ path: 'wave4-rental-save' });
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		await engine.openReturn({ path: 'wave4-rental-save' });
		income = await engine.getInterview({ section: 'income' });
		rental = income.groups.find((g) => g.group === 'us.rental.property');
		expect(rental?.count).toBe(1);
		expect(rental?.instances[0].questions.find((q) => q.fact === 'us.rental.property.0.l3')?.value).toBe('30000.00');

		// Add up to max 3 and confirm 4th is rejected via state.changeGroup
		expect(await state.changeGroup('us.rental.property')).toBe(true);
		expect(await state.changeGroup('us.rental.property')).toBe(true);
		expect(await state.changeGroup('us.rental.property')).toBe(false);
		expect(state.error).toContain('limit');

		// Diagnostic jump-to-fix selects the target rental property index
		state.jumpToFix({
			severity: 'error',
			message: 'Check rental property B depreciation',
			ids: ['ca.rental.property.1.ca_depreciation_override']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('income');
		expect(state.selectedInstances['us.rental.property']).toBe(1);
	});
});
