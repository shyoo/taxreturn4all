import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import InvestmentsTopic from './InvestmentsTopic.svelte';
import { appState } from '../../engine/state.svelte';
import type { ImportPriorReturnResult, Question } from '../../engine/types';

function makePriorQuestions(): Question[] {
	return [
		{
			fact: 'us.capital_loss.prior.taxable_income',
			label: 'Prior taxable income',
			kind: 'money',
			value: null,
			required: false
		},
		{
			fact: 'us.capital_loss.prior.schd_l7',
			label: 'Prior Schedule D Line 7',
			kind: 'money',
			value: null,
			required: false
		},
		{
			fact: 'us.capital_loss.prior.schd_l15',
			label: 'Prior Schedule D Line 15',
			kind: 'money',
			value: null,
			required: false
		},
		{
			fact: 'us.capital_loss.prior.schd_l16',
			label: 'Prior Schedule D Line 16',
			kind: 'money',
			value: null,
			required: false
		},
		{
			fact: 'us.capital_loss.prior.schd_l21',
			label: 'Prior Schedule D Line 21',
			kind: 'money',
			value: null,
			required: false
		}
	];
}

function makeDelta() {
	return {
		changed: [],
		summary: { jurisdictions: [] },
		diagnostics_changed: false
	};
}

beforeEach(() => {
	appState.taxYear = 2025;
	appState.summary = { jurisdictions: [] };
	appState.progressDocuments = [];
	appState.progressFederalPage = null;
	appState.carryoverHistory = null;
	vi.spyOn(appState.engine, 'explain').mockResolvedValue({
		id: 'mock',
		label: 'Mock',
		value: '0.00',
		formula: '',
		citations: [],
		inputs: []
	});
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('InvestmentsTopic prior-year PDF carryover import', () => {
	it('syncs Origin Assistant fields (including taxable income) and shows success callout on non-zero carryover', async () => {
		const mockResult: ImportPriorReturnResult = {
			prior_tax_year: 2024,
			facts_applied: 5,
			skipped_facts: [],
			capital_loss: {
				taxable_income: '87800.00',
				schd_l7: '-50.00',
				schd_l15: '-9950.00',
				schd_l16: '-10000.00',
				schd_l21: '-3000.00',
				short_term_carryover: '0.00',
				long_term_carryover: '7000.00'
			},
			charitable_count: 0,
			rental_passive_count: 0,
			asset_count: 0,
			carryover_history: {
				capital_loss: {
					origin_year: 2024,
					original_short_term_loss: '50.00',
					original_long_term_loss: '9950.00',
					notes: null,
					prior_years: [
						{
							tax_year: 2024,
							opening_short_term: '0.00',
							opening_long_term: '0.00',
							current_year_net_gain_or_loss: '-10000.00',
							deducted_against_ordinary_income: '3000.00',
							ending_short_term: '0.00',
							ending_long_term: '7000.00',
							source: 'pdf_import'
						}
					]
				},
				charitable: [],
				digital_assets_answer: null
			},
			warnings: [],
			delta: makeDelta()
		};
		vi.spyOn(appState, 'importPriorReturn').mockResolvedValue(mockResult);

		render(InvestmentsTopic, { questions: makePriorQuestions() });

		await fireEvent.click(
			screen.getByRole('radio', { name: 'Yes — I have a capital loss carryover' })
		);
		const pathInput = screen.getByLabelText('Prior-year return file path') as HTMLInputElement;
		await fireEvent.input(pathInput, { target: { value: 'C:\\synthetic\\prior-2024.pdf' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Import Carryover' }));

		await waitFor(() => {
			const status = screen.getByRole('status');
			expect(status.classList.contains('callout-success')).toBe(true);
			expect(status.textContent).toContain('$0.00 short-term and $7,000.00 long-term carryover loaded.');
		});

		expect(
			(screen.getByLabelText('Original long-term loss amount') as HTMLInputElement).value
		).toBe('$9,950.00');
		expect(
			(screen.getByLabelText('Original short-term loss amount') as HTMLInputElement).value
		).toBe('$50.00');
		expect((screen.getByLabelText('2024 taxable income') as HTMLInputElement).value).toBe(
			'$87,800.00'
		);
	});

	it('shows warning callouts and switches to Return Lines tab when carryover is $0 or warnings occur', async () => {
		const mockResult: ImportPriorReturnResult = {
			prior_tax_year: 2024,
			facts_applied: 0,
			skipped_facts: [],
			capital_loss: {
				taxable_income: '-15000.00',
				schd_l7: '-50.00',
				schd_l15: '0.00',
				schd_l16: '-10000.00',
				schd_l21: '-3000.00',
				short_term_carryover: '0.00',
				long_term_carryover: '0.00'
			},
			charitable_count: 0,
			rental_passive_count: 0,
			asset_count: 0,
			carryover_history: null,
			warnings: [
				{
					kind: 'carryover_review_required',
					message:
						'Schedule D Line 16 (-10000.00) does not equal Line 7 (-50.00) + Line 15 (0.00); verify prior-year Schedule D amounts'
				}
			],
			delta: makeDelta()
		};
		vi.spyOn(appState, 'importPriorReturn').mockResolvedValue(mockResult);

		render(InvestmentsTopic, { questions: makePriorQuestions() });

		await fireEvent.click(
			screen.getByRole('radio', { name: 'Yes — I have a capital loss carryover' })
		);
		const pathInput = screen.getByLabelText('Prior-year return file path') as HTMLInputElement;
		await fireEvent.input(pathInput, { target: { value: 'C:\\synthetic\\bad-2024.pdf' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Import Carryover' }));

		await waitFor(() => {
			const status = screen.getByRole('status');
			expect(status.classList.contains('callout-warning')).toBe(true);
			expect(status.textContent).toContain('no capital loss carryover was detected');
		});

		const alert = screen.getByRole('alert');
		expect(alert.classList.contains('callout-warning')).toBe(true);
		expect(alert.textContent).toContain('does not equal Line 7');

		const returnLinesTab = screen.getByRole('tab', { name: 'From 2024 Tax Return Lines' });
		expect(returnLinesTab.getAttribute('aria-selected')).toBe('true');
		expect(
			(screen.getByLabelText('2024 Form 1040 Line 15 taxable income') as HTMLInputElement).value
		).toBe('-$15,000.00');
	});
});
