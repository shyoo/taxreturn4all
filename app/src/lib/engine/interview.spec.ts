import { describe, it, expect } from 'vitest';
import { MockEngine } from './mock';
import type { QuestionKind } from './types';
import { TaxAppState } from './state.svelte';

describe('interview renderer & questions logic', () => {
	const engine = new MockEngine();

	it('returns all required interview sections in sequence', async () => {
		const expectedSections = ['personal', 'income', 'deductions', 'credits', 'state_ca', 'review'];

		for (let i = 0; i < expectedSections.length; i++) {
			const sec = expectedSections[i];
			const page = await engine.getInterview({ section: sec });

			expect(page.section).toBe(sec);
			expect(page.progress.done).toBe(page.questions.filter(q => q.value !== null).length);
			expect(page.progress.total).toBe(page.questions.length);

			if (i > 0) {
				expect(page.prev).toBe(expectedSections[i - 1]);
			} else {
				expect(page.prev).toBeUndefined();
			}

			if (i < expectedSections.length - 1) {
				expect(page.next).toBe(expectedSections[i + 1]);
			} else {
				expect(page.next).toBeUndefined();
			}
		}
	});

	it('provides all required question kinds across interview sections', async () => {
		const seenKinds = new Set<QuestionKind>();
		const expectedSections = ['personal', 'income', 'deductions', 'credits', 'state_ca', 'review'];

		for (const sec of expectedSections) {
			const page = await engine.getInterview({ section: sec });
			for (const q of page.questions) {
				seenKinds.add(q.kind);
				expect(q.fact).toBeDefined();
				expect(q.label).toBeDefined();
				expect(typeof q.required).toBe('boolean');
			}
		}

		// Ensure money, bool, choice, text, date, count, and document kinds are all present
		expect(seenKinds.has('money')).toBe(true);
		expect(seenKinds.has('bool')).toBe(true);
		expect(seenKinds.has('choice')).toBe(true);
		expect(seenKinds.has('text')).toBe(true);
		expect(seenKinds.has('date')).toBe(true);
		expect(seenKinds.has('count')).toBe(true);
		expect(seenKinds.has('document')).toBe(true);
	});

	it('personal section validates filing status choices', async () => {
		const page = await engine.getInterview({ section: 'personal' });
		const statusQ = page.questions.find((q) => q.fact === 'us.filing_status');

		expect(statusQ).toBeDefined();
		expect(statusQ?.kind).toBe('choice');
		expect(statusQ?.choices?.length).toBeGreaterThanOrEqual(2);
		expect(statusQ?.choices?.some((c) => c.value === 'single')).toBe(true);
		expect(statusQ?.choices?.some((c) => c.value === 'mfj')).toBe(true);
		expect(statusQ?.citation).toContain('i1040');
	});

	it('deductions section includes standard deduction and student loan interest', async () => {
		const page = await engine.getInterview({ section: 'deductions' });
		const methodQ = page.questions.find((q) => q.fact === 'us.deductions.method');
		const studentLoanQ = page.questions.find((q) => q.fact === 'us.deductions.student_loan_interest');

		expect(methodQ).toBeDefined();
		expect(methodQ?.citation).toContain('Rev. Proc.');
		expect(studentLoanQ).toBeDefined();
		expect(studentLoanQ?.kind).toBe('money');
		expect(studentLoanQ?.citation).toContain('IRC §221');
	});

	it('jumpToFix routes ny.it201 lines to forms view with explanation', () => {
		const state = new TaxAppState();
		state.jumpToFix({
			severity: 'error',
			message: 'New York AGI line required',
			ids: ['ny.it201.l33']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it201');
		expect(state.explainLineId).toBe('ny.it201.l33');
	});

	it('jumpToFix routes non-form ny facts to interview view', () => {
		const state = new TaxAppState();
		// In non-mock mode, routes to 'new_york'
		state.isMock = false;
		state.jumpToFix({
			severity: 'error',
			message: 'Residency status missing',
			ids: ['ny.residency']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('new_york');

		// In mock mode, routes to 'state_ny'
		state.isMock = true;
		state.jumpToFix({
			severity: 'error',
			message: 'School code missing',
			ids: ['ny.school_district']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('state_ny');
	});

	it('jumpToFix routes NY and rental forms to forms view with explanation', () => {
		const state = new TaxAppState();

		// ny.it196
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it196.l49']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it196');
		expect(state.explainLineId).toBe('ny.it196.l49');

		// ny.it225
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it225.l1a.code']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it225');

		// ny.it213
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it213.l1']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it213');

		// ny.it214
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it214.l29']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it214');

		// ny.it215
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it215.l1']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it215');

		// ny.it216
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it216.l3a']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it216');

		// ny.it272
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it272.l7']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it272');

		// ny.y203
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.y203.l6']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.y203');

		// ny.it112r
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it112r.col_a.l22']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it112r');

		// ny.it201att
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it201att.l1']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it201att');

		// ny.it203
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it203.l1.fed']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it203');

		// ny.it203b
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it203b.sch_a.1.l1p']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it203b');

		// ny.it203att
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it203att.l8']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it203att');

		// ny.it360_1
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ny.it360_1.l1.col_a']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ny.it360_1');

		// us.sche
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['us.sche.l26']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('us.sche');
		expect(state.explainLineId).toBe('us.sche.l26');

		// us.f8582
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['us.f8582.l11']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('us.f8582');

		// ca.schca
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ca.schca.s1.l5.b']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ca.schca');

		// ca.f3801
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ca.ftb3801.l11']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ca.f3801');

		// ca.f3885a
		state.jumpToFix({
			severity: 'error',
			message: 'Error',
			ids: ['ca.ftb3885a.0.l8b']
		});
		expect(state.activeScreen).toBe('forms');
		expect(state.activeForm).toBe('ca.f3885a');
	});

	it('jumpToFix routes non-line ny credit facts to interview view', () => {
		const state = new TaxAppState();
		state.isMock = false;
		state.jumpToFix({
			severity: 'info',
			message: 'Credit question',
			ids: ['ny.it213.claim_credit']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('new_york');
	});

	it('MockEngine.getForm returns realistic form views for new NY and rental forms', async () => {
		const forms = [
			'ny.it201',
			'ny.it196',
			'ny.it225',
			'ny.it213',
			'ny.it214',
			'ny.it215',
			'ny.it216',
			'ny.it272',
			'ny.y203',
			'ny.it112r',
			'ny.it201att',
			'ny.it203',
			'ny.it203b',
			'ny.it203att',
			'ny.it360_1',
			'us.sche',
			'us.f8582',
			'ca.schca',
			'ca.f3801',
			'ca.f3885a'
		];

		for (const f of forms) {
			const view = await engine.getForm({ form: f });
			expect(view.form).toBe(f);
			expect(view.title).toBeDefined();
			expect(view.title.length).toBeGreaterThan(0);
			expect(view.lines.length).toBeGreaterThan(0);
			for (const line of view.lines) {
				expect(line.id).toBeDefined();
				expect(line.label).toBeDefined();
				expect(line.value).toBeDefined();
				expect(line.computed).toBe(true);
			}
		}
	});

	it('includes us.rental.property group on income interview and routes rental facts in jumpToFix', async () => {
		const fresh = new MockEngine();
		const incomePage = await fresh.getInterview({ section: 'income' });
		const rentalGroup = incomePage.groups.find((g) => g.group === 'us.rental.property');
		expect(rentalGroup).toBeDefined();
		expect(rentalGroup?.max).toBe(3);
		expect(rentalGroup?.count).toBe(0);

		await fresh.addGroupInstance({ group: 'us.rental.property' });
		const updatedIncome = await fresh.getInterview({ section: 'income' });
		const updatedRental = updatedIncome.groups.find((g) => g.group === 'us.rental.property')!;
		expect(updatedRental.count).toBe(1);
		expect(updatedRental.instances[0].questions.some((q) => q.fact === 'us.rental.property.0.l3')).toBe(true);
		expect(updatedRental.instances[0].questions.some((q) => q.fact === 'ca.rental.property.0.ca_depreciation_override')).toBe(true);

		const state = new TaxAppState();
		state.isMock = true;
		state.jumpToFix({
			severity: 'error',
			message: 'Rental expense missing',
			ids: ['us.rental.property.1.l3']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('income');
		expect(state.selectedInstances['us.rental.property']).toBe(1);

		state.isMock = false;
		state.jumpToFix({
			severity: 'error',
			message: 'CA depreciation override',
			ids: ['ca.rental.property.2.ca_depreciation_override']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('federal');
		expect(state.selectedInstances['us.rental.property']).toBe(2);
	});

	it('jumpToFix routes Wave 4 forms (CA 540NR, Schedule CA 540NR, 4562, 8283, and NY-7) to forms view', () => {
		const state = new TaxAppState();
		const cases: [string, string][] = [
			['ca.f540nr.l74', 'ca.f540nr'],
			['ca.schcanr.l5', 'ca.schcanr'],
			['us.f4562.l22', 'us.f4562'],
			['us.f8283.a.l1.0.fmv', 'us.f8283'],
			['ny.it2105_9.l24', 'ny.it2105_9'],
			['ny.it209.l43', 'ny.it209'],
			['ny.it227.p2.l1', 'ny.it227']
		];

		for (const [id, expectedForm] of cases) {
			state.jumpToFix({
				severity: 'error',
				message: `Diagnostic on ${id}`,
				ids: [id]
			});
			expect(state.activeScreen).toBe('forms');
			expect(state.activeForm).toBe(expectedForm);
			expect(state.explainLineId).toBe(id);
		}
	});
});
