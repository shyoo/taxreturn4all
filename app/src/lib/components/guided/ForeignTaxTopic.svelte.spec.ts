import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import ForeignTaxTopic from './ForeignTaxTopic.svelte';
import { appState } from '../../engine/state.svelte';
import { MockEngine } from '../../engine/mock';
import type { Question } from '../../engine/types';

function makeQuestions(): Question[] {
	return [
		{
			fact: 'us.foreign_tax.elect_without_1116',
			label: 'Elect without Form 1116',
			kind: 'bool',
			value: null,
			required: false
		},
		{
			fact: 'us.f1116.passive.gross_foreign_income',
			label: 'Foreign-source gross passive income (dividends & interest)',
			kind: 'money',
			value: null,
			required: false
		},
		{
			fact: 'us.f1116.elect_full_form',
			label: 'Compute Form 1116 even if under the $300 / $600 direct limit',
			kind: 'bool',
			value: null,
			required: false
		},
		{
			fact: 'us.f1116.passive.l10_input',
			label: 'Prior-year passive foreign tax credit carryover (Form 1116 Line 10)',
			kind: 'money',
			value: null,
			required: false
		}
	];
}

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = true;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.diagnostics = [];
	appState.progressDocuments = [];
	appState.progressFederalPage = {
		section: 'federal',
		title: 'Federal',
		progress: { done: 1, total: 1 },
		groups: [],
		questions: [
			{
				fact: 'us.filing_status',
				label: 'Filing status',
				kind: 'choice',
				value: 'single',
				required: true
			}
		]
	};
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('ForeignTaxTopic Form 1116 section', () => {
	it('renders Section 3 Form 1116 when foreign taxes exceed the $300 single direct limit', async () => {
		appState.progressDocuments = [
			{
				id: 'div_0',
				kind: '1099-div',
				owner: 'taxpayer',
				title: 'Synthetic Brokerage',
				data: { box7_foreign_tax: '450.00', foreign_tax_eligible: 'true' }
			}
		];

		render(ForeignTaxTopic, { props: { questions: makeQuestions() } });

		expect(await screen.findByText('3. Form 1116 (Foreign Tax Credit Calculation)')).toBeTruthy();
		expect(screen.getByText(/exceed the \$300 direct-credit threshold/i)).toBeTruthy();
		expect(
			screen.getByLabelText(/Foreign-source gross passive income/i)
		).toBeTruthy();
	});

	it('hides Section 3 when taxes are within the $600 MFJ limit and direct election is not declined', () => {
		appState.progressFederalPage!.questions[0].value = 'mfj';
		appState.progressDocuments = [
			{
				id: 'div_0',
				kind: '1099-div',
				owner: 'taxpayer',
				title: 'Synthetic Brokerage',
				data: { box7_foreign_tax: '450.00', foreign_tax_eligible: 'true' }
			}
		];

		render(ForeignTaxTopic, { props: { questions: makeQuestions() } });

		expect(screen.queryByText('3. Form 1116 (Foreign Tax Credit Calculation)')).toBeNull();
	});

	it('renders Section 3 when general-category foreign income is entered', async () => {
		const qs = [
			...makeQuestions(),
			{
				fact: 'us.f1116.general.gross_foreign_income',
				label: 'Foreign-source gross general category income (foreign wages / business)',
				kind: 'money' as const,
				value: '20000.00',
				required: false
			}
		];

		render(ForeignTaxTopic, { props: { questions: qs } });

		expect(await screen.findByText('3. Form 1116 (Foreign Tax Credit Calculation)')).toBeTruthy();
	});
});
