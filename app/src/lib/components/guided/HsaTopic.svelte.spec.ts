import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { HSA_MONTHS, hsaMonthCoverageFact } from '../../engine/guided';
import { appState } from '../../engine/state.svelte';
import type { InterviewPage, Question } from '../../engine/types';
import HsaTopic from './HsaTopic.svelte';

function q(fact: string, overrides: Partial<Question> = {}): Question {
	return {
		fact,
		kind: 'money',
		label: fact,
		value: null,
		required: false,
		stage: 'deductions',
		topic: 'hsa',
		...overrides
	};
}

function buildMfjFamilyHsaQuestions(overrides: {
	yearEndValue?: string | null;
	tpAlloc?: string | null;
	spAlloc?: string | null;
	tpConfirmed?: boolean;
	spConfirmed?: boolean;
} = {}): Question[] {
	const months: Question[] = [];
	for (const owner of ['taxpayer', 'spouse'] as const) {
		for (const m of HSA_MONTHS) {
			months.push(
				q(hsaMonthCoverageFact(owner, m), {
					kind: 'choice',
					value: 'family'
				})
			);
		}
	}
	return [
		q('us.filing_status', { kind: 'choice', value: 'mfj', stage: 'personal', topic: 'filing_status' }),
		...months,
		q('us.hsa.taxpayer.contributions', {
			label: 'Your personal HSA contributions made outside payroll (Form 8889 Line 2)',
			value: '0.00'
		}),
		q('us.hsa.spouse.contributions', {
			label: "Spouse's personal HSA contributions made outside payroll",
			value: '0.00'
		}),
		q('us.hsa.taxpayer.year_end_value', {
			label: 'Your HSA account value on December 31 (Form 5498-SA Box 5)',
			value: overrides.yearEndValue ?? '63082.59',
			advanced: true
		}),
		q('us.hsa.taxpayer.family_allocation', {
			label: 'Your share of shared family HSA limit (Form 8889 Line 6)',
			value: overrides.tpAlloc ?? null,
			advanced: true
		}),
		q('us.hsa.spouse.family_allocation', {
			label: "Spouse's share of shared family HSA limit (Form 8889 Line 6)",
			value: overrides.spAlloc ?? null,
			advanced: true
		}),
		q('us.hsa.taxpayer.is_family_allocation_confirmed', {
			kind: 'bool',
			value: overrides.tpConfirmed ?? false,
			advanced: true
		}),
		q('us.hsa.spouse.is_family_allocation_confirmed', {
			kind: 'bool',
			value: overrides.spConfirmed ?? false,
			advanced: true
		})
	];
}

function makeFederalPage(questions: Question[]): InterviewPage {
	return {
		section: 'federal',
		title: 'Federal return facts',
		progress: { done: 0, total: questions.length },
		questions,
		groups: []
	};
}

describe('HsaTopic (MFJ shared family limit)', () => {
	afterEach(() => {
		cleanup();
		vi.restoreAllMocks();
	});

	beforeEach(() => {
		appState.taxYear = 2025;
		appState.focusFactId = null;
		appState.interviewDrafts = {};
		appState.diagnostics = [];
		appState.deltaCounter = 0;
	});

	it('shows effective $4,275 limit, family-split alert, and lets taxpayer allocate full $8,550 in one click', async () => {
		const allQuestions = buildMfjFamilyHsaQuestions();
		appState.progressFederalPage = makeFederalPage(allQuestions);

		const explainMap: Record<string, string> = {
			'us.f8889.taxpayer.l3': '8550.00',
			'us.f8889.taxpayer.l6': '4275.00',
			'us.f8889.taxpayer.l7': '0.00',
			'us.f8889.taxpayer.l8': '4275.00',
			'us.f8889.taxpayer.l9': '8550.00',
			'us.f8889.taxpayer.l13': '0.00',
			'us.f8889.taxpayer.excess_contributions': '4275.00',
			'us.f5329.taxpayer.l47': '4275.00',
			'us.f5329.taxpayer.l48': '4275.00',
			'us.f5329.taxpayer.l49': '257.00',
			'us.f8889.spouse.l3': '8550.00',
			'us.f8889.spouse.l6': '4275.00',
			'us.f8889.spouse.l7': '0.00',
			'us.f8889.spouse.l8': '4275.00',
			'us.f8889.spouse.l9': '0.00',
			'us.f8889.spouse.l13': '0.00',
			'us.f8889.spouse.excess_contributions': '0.00',
			'us.f5329.spouse.l47': '0.00',
			'us.f5329.spouse.l48': '0.00',
			'us.f5329.spouse.l49': '0.00'
		};

		vi.spyOn(appState.engine, 'explain').mockImplementation(async ({ id }) => ({
			id,
			label: id,
			value: explainMap[id] ?? '0.00',
			formula: '',
			inputs: [],
			citations: []
		}));
		const setFactsSpy = vi.spyOn(appState, 'setFacts').mockResolvedValue(true);

		render(HsaTopic, {
			props: {
				questions: allQuestions.filter((x) => !x.advanced && x.topic === 'hsa'),
				allQuestions
			}
		});

		await waitFor(() => {
			expect(screen.getAllByText(/IRS annual limit: \$4,275\.00 \(50% of \$8,550\.00 shared family limit\)/)).toHaveLength(2);
		});
		expect(screen.getByText('Adjust family limit split below')).toBeTruthy();
		expect(screen.getByText(/Your combined contributions are within the \$8,550\.00 family limit\./)).toBeTruthy();
		expect(screen.getByText('Excess Contribution Check (Form 5329)')).toBeTruthy();

		const allToYou = screen.getByLabelText('All to you ($8,550 / $0)');
		await fireEvent.click(allToYou);

		expect(setFactsSpy).toHaveBeenCalledWith([
			['us.hsa.taxpayer.family_allocation', '8550.00'],
			['us.hsa.spouse.family_allocation', '0.00'],
			['us.hsa.taxpayer.is_family_allocation_confirmed', true],
			['us.hsa.spouse.is_family_allocation_confirmed', true]
		]);
	});

	it('hides the red Excess Contribution Check box when excess and Form 5329 L48 are $0 even if year_end_value is saved', async () => {
		const allQuestions = buildMfjFamilyHsaQuestions({
			yearEndValue: '63082.59',
			tpAlloc: '8550.00',
			spAlloc: '0.00',
			tpConfirmed: true,
			spConfirmed: true
		});
		appState.progressFederalPage = makeFederalPage(allQuestions);

		const explainMap: Record<string, string> = {
			'us.f8889.taxpayer.l3': '8550.00',
			'us.f8889.taxpayer.l6': '8550.00',
			'us.f8889.taxpayer.l7': '0.00',
			'us.f8889.taxpayer.l8': '8550.00',
			'us.f8889.taxpayer.l9': '8550.00',
			'us.f8889.taxpayer.l13': '0.00',
			'us.f8889.taxpayer.excess_contributions': '0.00',
			'us.f5329.taxpayer.l47': '0.00',
			'us.f5329.taxpayer.l48': '0.00',
			'us.f5329.taxpayer.l49': '0.00',
			'us.f8889.spouse.l3': '8550.00',
			'us.f8889.spouse.l6': '0.00',
			'us.f8889.spouse.l7': '0.00',
			'us.f8889.spouse.l8': '0.00',
			'us.f8889.spouse.l9': '0.00',
			'us.f8889.spouse.l13': '0.00',
			'us.f8889.spouse.excess_contributions': '0.00',
			'us.f5329.spouse.l47': '0.00',
			'us.f5329.spouse.l48': '0.00',
			'us.f5329.spouse.l49': '0.00'
		};

		vi.spyOn(appState.engine, 'explain').mockImplementation(async ({ id }) => ({
			id,
			label: id,
			value: explainMap[id] ?? '0.00',
			formula: '',
			inputs: [],
			citations: []
		}));

		render(HsaTopic, {
			props: {
				questions: allQuestions.filter((x) => !x.advanced && x.topic === 'hsa'),
				allQuestions
			}
		});

		await waitFor(() => {
			expect(screen.getByText(/IRS annual limit: \$8,550\.00 \(100% of \$8,550\.00 shared family limit\)/)).toBeTruthy();
		});
		expect(screen.getByText(/IRS annual limit: \$0\.00 \(0% of \$8,550\.00 shared family limit\)/)).toBeTruthy();
		expect(screen.getByText('Within IRS limit')).toBeTruthy();
		expect(screen.queryByText('Excess Contribution Check (Form 5329)')).toBeNull();
	});
});
