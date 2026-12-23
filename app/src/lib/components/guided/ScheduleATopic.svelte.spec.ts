// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appState } from '../../engine/state.svelte';
import type { Question } from '../../engine/types';
import ScheduleATopic from './ScheduleATopic.svelte';

describe('ScheduleATopic mortgage & refinance points', () => {
	const originalDocs = appState.progressDocuments;
	const originalHistory = appState.carryoverHistory;
	const originalDiagnostics = appState.diagnostics;
	const originalFocus = appState.focusFactId;

	afterEach(() => {
		cleanup();
		appState.progressDocuments = originalDocs;
		appState.carryoverHistory = originalHistory;
		appState.diagnostics = originalDiagnostics;
		appState.focusFactId = originalFocus;
		vi.restoreAllMocks();
	});

	it('shows transferred-loan callout and opens MortgagePointsModal via dialog button', async () => {
		appState.progressDocuments = [
			{
				id: 'doc-1098-a',
				kind: '1098',
				title: 'Harbor Mortgage Servicing',
				owner: 'taxpayer',
				data: {
					payer_name: 'Harbor Mortgage Servicing',
					box1_mortgage_interest: '7500.00',
					box2_mortgage_principal: '628000.00',
					box3_origination_date: '2020-07-01'
				}
			},
			{
				id: 'doc-1098-b',
				kind: '1098',
				title: 'Summit Home Lending',
				owner: 'taxpayer',
				data: {
					payer_name: 'Summit Home Lending',
					box1_mortgage_interest: '10200.00',
					box2_mortgage_principal: '621000.00',
					box3_origination_date: '2020-07-01',
					box11_acquisition_date: '2025-06-01'
				}
			}
		];
		appState.carryoverHistory = null;
		const setFactsSpy = vi.spyOn(appState, 'setFacts').mockResolvedValue(true);
		const saveHistorySpy = vi.spyOn(appState, 'saveCarryoverHistory').mockImplementation(async (h) => {
			appState.carryoverHistory = h;
			return h;
		});

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		// Transfer callout sums Box 1 ($17,700.00) and warns against double-counting Box 2
		expect(screen.getByTestId('mortgage-transfer-callout').textContent).toContain('$17,700.00');
		expect(screen.getByTestId('mortgage-transfer-callout').textContent).toContain('do NOT add both Box 2');

		// 1-click single-loan suggestion writes the Jan 1 Box 2 balance ($628,000.00)
		await fireEvent.click(screen.getByRole('button', { name: 'Use $628,000.00' }));
		await waitFor(() => {
			expect(setFactsSpy).toHaveBeenCalledWith(
				expect.arrayContaining([['us.scha.mortgage.newer_acquisition_average', '628000.00']])
			);
		});

		// Section 1C is question-based: Add button is hidden until user answers Yes
		expect(
			screen.getByText(/Did you pay discount points when buying or refinancing your home/i)
		).toBeTruthy();
		expect(screen.queryByRole('button', { name: /Add mortgage or refinance points/i })).toBeNull();

		await fireEvent.click(
			screen.getByRole('radio', { name: 'Yes — I paid mortgage or refinance points' })
		);

		// Rule 4b: Add points button has aria-haspopup="dialog" and opens modal
		const addBtn = screen.getByRole('button', { name: /Add mortgage or refinance points/i });
		expect(addBtn.getAttribute('aria-haspopup')).toBe('dialog');
		await fireEvent.click(addBtn);

		const dialog = await screen.findByTestId('mortgage-points-dialog');
		expect(dialog.getAttribute('role')).toBe('dialog');

		await fireEvent.input(screen.getByPlaceholderText('e.g. 2020 Refinance'), {
			target: { value: '2020 Refinance' }
		});
		const paidInput = screen.getByLabelText('Total discount points paid');
		await fireEvent.input(paidInput, { target: { value: '3600.00' } });
		await fireEvent.blur(paidInput);

		// Live preview calculates $120.00/yr ($3,600 * 12 / 360) -> Schedule A Line 8c
		await waitFor(() => {
			expect(dialog.textContent).toContain('$120.00');
			expect(dialog.textContent).toContain('Line 8c');
		});

		await fireEvent.click(screen.getByRole('button', { name: /Save points/i }));
		await waitFor(() => {
			expect(setFactsSpy).toHaveBeenCalledWith(
				expect.arrayContaining([
					['us.scha.mortgage.points.0.paid', '3600.00'],
					['us.scha.mortgage.points.0.term_months', 360],
					['us.scha.mortgage.points.0.payments_this_year', 12],
					['us.scha.mortgage.points.0.is_reported', false]
				])
			);
			expect(saveHistorySpy).toHaveBeenCalled();
		});
	});

	it('highlights Section 1B average balance in red on total_average diagnostic and clears when resolved', async () => {
		appState.progressDocuments = [
			{
				id: 'doc-1098-single',
				kind: '1098',
				title: 'JPMorgan Chase',
				owner: 'taxpayer',
				data: {
					payer_name: 'JPMorgan Chase',
					box1_mortgage_interest: '10388.79',
					box2_mortgage_principal: '621534.03',
					box3_origination_date: '2020-07-01'
				}
			}
		];
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message:
					'Enter your average mortgage balance in Home Mortgage & Property Taxes (Schedule A) so the federal $750,000 / $1,000,000 debt limit can be checked (Pub. 936 Table 1).',
				ids: ['us.scha.mortgage.total_average']
			}
		];
		vi.spyOn(appState, 'setFacts').mockImplementation(async () => {
			appState.diagnostics = [];
			return true;
		});

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		const avgInput = screen.getByLabelText('Single-loan average mortgage balance');
		expect(avgInput.getAttribute('aria-invalid')).toBe('true');
		expect(avgInput.closest('.t4a-field-attention')).not.toBeNull();
		const err = screen.getByTestId('mortgage-avg-balance-error');
		expect(err.textContent).toContain('Use $621,534.03');

		await fireEvent.click(screen.getByRole('button', { name: 'Use $621,534.03' }));
		await waitFor(() => {
			expect(avgInput.getAttribute('aria-invalid')).toBeNull();
			expect(avgInput.closest('.t4a-field-attention')).toBeNull();
			expect(screen.queryByTestId('mortgage-avg-balance-error')).toBeNull();
		});
	});

	it('highlights Section 1A loan eligibility checkbox in red on us.scha.mortgage diagnostic', () => {
		appState.progressDocuments = [
			{
				id: 'doc-1098-single',
				kind: '1098',
				title: 'JPMorgan Chase',
				owner: 'taxpayer',
				data: {
					payer_name: 'JPMorgan Chase',
					box1_mortgage_interest: '10388.79',
					box2_mortgage_principal: '621534.03'
				}
			}
		];
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message:
					'Confirm in Home Mortgage & Property Taxes (Schedule A) that your mortgage is qualified acquisition debt (used to buy, build, or substantially improve your home).',
				ids: ['us.scha.mortgage']
			}
		];

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		const checkbox = screen.getByRole('checkbox', { name: /Qualified home acquisition debt/i });
		expect(checkbox.getAttribute('aria-invalid')).toBe('true');
		expect(checkbox.closest('.t4a-field-attention')).not.toBeNull();
		expect(screen.getByTestId('mortgage-eligibility-error').textContent).toContain(
			'qualified acquisition debt'
		);
	});

	it('auto-expands Section 1C when points context, diagnostics, or focusFactId target points, and stays compact on No', async () => {
		appState.progressDocuments = [];
		appState.carryoverHistory = null;
		appState.diagnostics = [];
		appState.focusFactId = null;

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});
		await fireEvent.click(screen.getByRole('radio', { name: 'No mortgage points' }));
		expect(screen.queryByRole('button', { name: /Add mortgage or refinance points/i })).toBeNull();
		cleanup();

		// Box 6 points auto-open 1C
		appState.progressDocuments = [
			{
				id: 'doc-1098-pts',
				kind: '1098',
				title: 'First Bank',
				owner: 'taxpayer',
				data: {
					payer_name: 'First Bank',
					box1_mortgage_interest: '5000.00',
					box6_points_paid: '2400.00'
				}
			}
		];
		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});
		expect(screen.getByRole('button', { name: /Add mortgage or refinance points/i })).toBeTruthy();
		expect(screen.getByText(/Allocate Box 6 points/i)).toBeTruthy();
		cleanup();

		// Points diagnostic auto-opens 1C with red highlight
		appState.progressDocuments = [];
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'Confirm your Form 1098 Box 6 points.',
				ids: ['us.1098.*.box6']
			}
		];
		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});
		expect(screen.getByRole('button', { name: /Add mortgage or refinance points/i })).toBeTruthy();
		expect(screen.getByTestId('mortgage-points-error')).toBeTruthy();
		cleanup();

		// focusFactId targeting points auto-opens 1C
		appState.diagnostics = [];
		appState.focusFactId = 'us.scha.mortgage.points.0.paid';
		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});
		expect(screen.getByRole('button', { name: /Add mortgage or refinance points/i })).toBeTruthy();
	});
});

function makeHomeQuestions(overrides: Record<string, Question['value']> = {}): Question[] {
	return [
		{
			fact: 'us.scha.mortgage.newer_acquisition_average',
			label: 'Average balance — loans originated after Dec. 15, 2017 ($750,000 limit)',
			kind: 'money',
			value: overrides['us.scha.mortgage.newer_acquisition_average'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.mortgage.is_eligible',
			label: 'Did your mortgage debt fund buying, building, or substantially improving your home?',
			kind: 'bool',
			value: overrides['us.scha.mortgage.is_eligible'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.taxes.foreign_income',
			label: 'Foreign income taxes paid (if deducting instead of claiming Form 1116 credit)',
			kind: 'money',
			value: overrides['us.scha.taxes.foreign_income'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.taxes.sales',
			label: 'State and local general sales tax (optional alternative to income tax)',
			kind: 'money',
			value: overrides['us.scha.taxes.sales'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.taxes.personal_property',
			label: 'Personal property taxes paid (such as annual vehicle license/ad valorem tax)',
			kind: 'money',
			value: overrides['us.scha.taxes.personal_property'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.taxes.real_estate',
			label: 'State and local real estate (property) taxes paid',
			kind: 'money',
			value: overrides['us.scha.taxes.real_estate'] ?? null,
			required: false
		},
		{
			fact: 'us.scha.taxes.income',
			label: 'Additional state and local income taxes paid directly (not on W-2/1099)',
			kind: 'money',
			value: overrides['us.scha.taxes.income'] ?? null,
			required: false
		}
	];
}

describe('ScheduleATopic home property tax and vehicle license fee guidance', () => {
	beforeEach(() => {
		appState.taxYear = 2025;
		appState.summary = { jurisdictions: [] };
		appState.progressDocuments = [];
		appState.progressFederalPage = null;
		appState.carryoverHistory = null;
		appState.focusFactId = null;
		appState.interviewDrafts = {};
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

	it('highlights vehicle tax by default without home mortgage highlight, keeping both inputs gated until Yes', () => {
		const { container } = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});

		expect(screen.queryByTestId('home-property-tax-highlight')).toBeNull();
		expect(screen.getByTestId('vehicle-tax-highlight')).toBeTruthy();

		expect(screen.getByText('Did you pay property taxes on your home in 2025?')).toBeTruthy();
		expect(
			screen.getByText(
				'Did you have a car or pay a vehicle license fee / personal property tax in 2025?'
			)
		).toBeTruthy();

		expect(container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeNull();
		expect(container.querySelector('#q-us\\.scha\\.taxes\\.personal_property')).toBeNull();
	});

	it('conditionally highlights home property tax when Form 1098 is entered and reveals input on Yes', async () => {
		appState.progressDocuments = [
			{
				id: 'd1',
				kind: '1098',
				title: '1098: Chase',
				data: { box1_mortgage_interest: '11490.00' }
			}
		];

		const { container } = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});

		const highlight = screen.getByTestId('home-property-tax-highlight');
		expect(highlight.textContent).toContain('Form 1098');
		expect(container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeNull();

		await fireEvent.click(screen.getByRole('radio', { name: 'Yes — I paid home property taxes' }));
		expect(container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeTruthy();
	});

	it('conditionally highlights home property tax when manual mortgage balance is entered', () => {
		render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions({
				'us.scha.mortgage.newer_acquisition_average': '480000.00'
			})
		});

		const highlight = screen.getByTestId('home-property-tax-highlight');
		expect(highlight.textContent).toContain('home mortgage info');
	});

	it('clears highlights on No and auto-opens inputs while clearing highlights for saved non-zero values', async () => {
		appState.progressDocuments = [
			{
				id: 'd1',
				kind: '1098',
				title: '1098: Chase',
				data: { box1_mortgage_interest: '11490.00' }
			}
		];

		const { container } = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});

		await fireEvent.click(screen.getByRole('radio', { name: 'No home property taxes' }));
		await fireEvent.click(screen.getByRole('radio', { name: 'No value-based vehicle tax' }));

		expect(screen.queryByTestId('home-property-tax-highlight')).toBeNull();
		expect(screen.queryByTestId('vehicle-tax-highlight')).toBeNull();
		expect(container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeNull();
		expect(container.querySelector('#q-us\\.scha\\.taxes\\.personal_property')).toBeNull();

		cleanup();

		const saved = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions({
				'us.scha.taxes.real_estate': '8500.00',
				'us.scha.taxes.personal_property': '350.00'
			})
		});

		expect(screen.queryByTestId('home-property-tax-highlight')).toBeNull();
		expect(screen.queryByTestId('vehicle-tax-highlight')).toBeNull();
		expect(saved.container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeTruthy();
		expect(saved.container.querySelector('#q-us\\.scha\\.taxes\\.personal_property')).toBeTruthy();
	});

	it('auto-expands the corresponding Yes/No gate when appState.focusFactId targets real estate or vehicle tax', async () => {
		appState.focusFactId = 'us.scha.taxes.real_estate';
		const first = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});
		expect(first.container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeTruthy();
		expect(first.container.querySelector('#q-us\\.scha\\.taxes\\.personal_property')).toBeNull();

		cleanup();

		appState.focusFactId = 'us.scha.taxes.personal_property';
		const second = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});
		expect(second.container.querySelector('#q-us\\.scha\\.taxes\\.personal_property')).toBeTruthy();
		expect(second.container.querySelector('#q-us\\.scha\\.taxes\\.real_estate')).toBeNull();
	});

	it('orders remaining SALT fields as income, then sales, then foreign income', () => {
		const { container } = render(ScheduleATopic, {
			mode: 'itemized_home',
			questions: makeHomeQuestions()
		});

		const ids = [...container.querySelectorAll('.guided-section:last-of-type .question-card')].map(
			(el) => el.id
		);
		expect(ids).toEqual([
			'q-us.scha.taxes.income',
			'q-us.scha.taxes.sales',
			'q-us.scha.taxes.foreign_income'
		]);
	});
});

describe('ScheduleATopic single Form 1098 suspected transfer check', () => {
	const originalDocs = appState.progressDocuments;
	const originalTaxYear = appState.taxYear;

	afterEach(() => {
		cleanup();
		appState.progressDocuments = originalDocs;
		appState.taxYear = originalTaxYear;
		vi.restoreAllMocks();
	});

	it('warns on low Box 1/Box 2 ratio, dismisses on No, and opens 1098 import on Yes', async () => {
		appState.taxYear = 2025;
		appState.progressDocuments = [
			{
				id: 'doc-1098-low',
				kind: '1098',
				title: 'Harbor Mortgage Servicing',
				owner: 'taxpayer',
				data: {
					payer_name: 'Harbor Mortgage Servicing',
					box1_mortgage_interest: '10000.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2020-07-01'
				}
			}
		];
		const importSpy = vi.spyOn(appState, 'openDocumentImport').mockImplementation(() => {});

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		const warning = screen.getByTestId('mortgage-suspected-transfer-callout');
		expect(warning.textContent).toContain('interest looks low for a full year');
		expect(warning.textContent).toContain('1.6%');
		expect(
			screen.getByText(/Was this mortgage transferred to a new servicer or refinanced in 2025\?/i)
		).toBeTruthy();

		// Clicking No dismisses the suspected-transfer warning
		await fireEvent.click(
			screen.getByRole('radio', { name: /No — I only had one lender\/servicer all year/i })
		);
		expect(screen.queryByTestId('mortgage-suspected-transfer-callout')).toBeNull();

		// Clicking Yes restores guidance with Add 2nd Form 1098 button calling openDocumentImport('1098')
		await fireEvent.click(
			screen.getByRole('radio', { name: /Yes — my loan was transferred or refinanced/i })
		);
		const actionNote = screen.getByTestId('mortgage-transfer-action-note');
		expect(actionNote.textContent).toContain('Add the other servicer');
		const addButtons = screen.getAllByRole('button', { name: /Add 2nd Form 1098/i });
		await fireEvent.click(addButtons[addButtons.length - 1]);
		expect(importSpy).toHaveBeenCalledWith('1098');
	});

	it('warns about missing prior servicer when a single Form 1098 has Box 11', () => {
		appState.taxYear = 2025;
		appState.progressDocuments = [
			{
				id: 'doc-1098-b11',
				kind: '1098',
				title: 'Summit Home Lending',
				owner: 'taxpayer',
				data: {
					payer_name: 'Summit Home Lending',
					box1_mortgage_interest: '14000.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2020-07-01',
					box11_acquisition_date: '2025-05-01'
				}
			}
		];

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		const warning = screen.getByTestId('mortgage-suspected-transfer-callout');
		expect(warning.textContent).toContain('Box 11 acquisition date (2025-05-01)');
		expect(warning.textContent).toContain('previous servicer');
	});

	it('hides the single-form transfer check when two Form 1098s are already entered', () => {
		appState.taxYear = 2025;
		appState.progressDocuments = [
			{
				id: 'doc-1098-a',
				kind: '1098',
				title: 'Harbor Mortgage Servicing',
				owner: 'taxpayer',
				data: {
					payer_name: 'Harbor Mortgage Servicing',
					box1_mortgage_interest: '7500.00',
					box2_mortgage_principal: '628000.00',
					box3_origination_date: '2020-07-01'
				}
			},
			{
				id: 'doc-1098-b',
				kind: '1098',
				title: 'Summit Home Lending',
				owner: 'taxpayer',
				data: {
					payer_name: 'Summit Home Lending',
					box1_mortgage_interest: '10200.00',
					box2_mortgage_principal: '621000.00',
					box3_origination_date: '2020-07-01',
					box11_acquisition_date: '2025-06-01'
				}
			}
		];

		render(ScheduleATopic, {
			props: { mode: 'itemized_home', questions: [] }
		});

		expect(screen.getByTestId('mortgage-transfer-callout')).toBeTruthy();
		expect(screen.queryByTestId('mortgage-suspected-transfer-callout')).toBeNull();
		expect(
			screen.queryByText(/Was this mortgage transferred to a new servicer or refinanced in 2025\?/i)
		).toBeNull();
	});
});
