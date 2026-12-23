import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { tick } from 'svelte';
import InterviewView from '../views/InterviewView.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = true;
	appState.activeInterviewSection = 'credits';
	appState.interviewPending = false;
	appState.interviewDrafts = {};
	appState.selectedInstances = {};
	appState.interviewFocusGroup = null;
	appState.error = '';
});
afterEach(cleanup);

async function openStudents() {
	render(InterviewView);
	await fireEvent.click(await screen.findByRole('button', { name: 'Add student' }));
	await screen.findByRole('button', { name: 'Add another student' });
}

describe('repeat interview UI', () => {
	it('retains a newer edit arriving during a pending write for explicit retry', async () => {
		await openStudents();
		const original = appState.engine.setFact.bind(appState.engine);
		let release!: () => void;
		vi.spyOn(appState.engine, 'setFact').mockImplementationOnce(async params => {
			await new Promise<void>(resolve => { release = resolve; });
			return original(params);
		});
		const id = 'us.edu.student.0.qee_paid_2025';
		const first = appState.setFact(id, '100.00');
		expect(await appState.setFact(id, '200.00')).toBe(false);
		release();
		await first;
		expect(appState.interviewDrafts[id]).toBe('200.00');
		await fireEvent.click(await screen.findByRole('button', { name: 'Retry unsaved answers' }));
		await waitFor(() => expect(appState.interviewDrafts).toEqual({}));
		expect((await appState.engine.getInterview({ section: 'credits' })).groups[0].instances[0].questions[0].value).toBe('200.00');
	});

	it('keeps rejected answers through navigation and can retry them outside their original section', async () => {
		await openStudents();
		vi.spyOn(appState.engine, 'setFact').mockRejectedValueOnce({ message: 'Synthetic write failure' });
		const input = screen.getByRole('textbox', { name: 'Qualified education expenses paid' });
		await fireEvent.focus(input);
		await fireEvent.input(input, { target: { value: '250' } });
		await fireEvent.blur(input);
		await screen.findByRole('button', { name: 'Retry answer' });
		await fireEvent.click(screen.getByRole('button', { name: '2. Income & Documents' }));
		await screen.findByRole('button', { name: 'Add business' });
		expect(appState.interviewDrafts['us.edu.student.0.qee_paid_2025']).toBe('250.00');
		await fireEvent.click(screen.getByRole('button', { name: 'Retry unsaved answers' }));
		await waitFor(() => expect(appState.interviewDrafts).toEqual({}));
		await fireEvent.click(screen.getByRole('button', { name: '4. Tax Credits' }));
		await screen.findByLabelText(/^Student name/);
		expect((screen.getByRole('textbox', { name: 'Qualified education expenses paid' }) as HTMLInputElement).value).toContain('250');
	});

	it('shows nested vehicle limits and explains a document blocking business removal', async () => {
		appState.activeInterviewSection = 'income';
		await appState.engine.addDocument({ kind: '1099-nec', data: { '1': '100.00' } });
		render(InterviewView);
		const remove = await screen.findByRole('button', { name: 'Remove Business 1' });
		expect((remove as HTMLButtonElement).disabled).toBe(true);
		expect(screen.getByText(/Reassign or remove the inputs/).textContent).toContain('Form 1099-NEC (document 1)');
		await fireEvent.click(screen.getByRole('button', { name: 'Add vehicle' }));
		const add = await screen.findByRole('button', { name: 'Add another vehicle' });
		expect((add as HTMLButtonElement).disabled).toBe(true);
		expect(screen.getByText('Supported limit reached (1).')).toBeTruthy();
		await fireEvent.click(screen.getByRole('button', { name: 'Remove Vehicle 1' }));
		await screen.findByRole('button', { name: 'Add vehicle' });
		expect(screen.queryByRole('heading', { name: 'Vehicle 1' })).toBeNull();
	});

	it('disables stale questions after a refresh fails and retries without reapplying the mutation', async () => {
		await openStudents();
		const mutate = vi.spyOn(appState.engine, 'addGroupInstance');
		vi.spyOn(appState.engine, 'getInterview').mockRejectedValueOnce({ message: 'Synthetic read failure' });
		await fireEvent.click(screen.getByRole('button', { name: 'Add another student' }));
		await screen.findByRole('button', { name: 'Retry loading' });
		expect(screen.getByRole('button', { name: 'Add another student' }).closest('fieldset')?.disabled).toBe(true);
		await fireEvent.click(screen.getByRole('button', { name: 'Retry loading' }));
		await screen.findByRole('tab', { name: 'Student 2' });
		expect(mutate).toHaveBeenCalledTimes(1);
	});

	it('uses mutation totals and refreshed progress, and opens the instance selected by a diagnostic', async () => {
		await openStudents();
		const original = appState.engine.setFact.bind(appState.engine);
		vi.spyOn(appState.engine, 'setFact').mockImplementationOnce(async params => {
			const delta = await original(params);
			delta.summary = { jurisdictions: [{ id: 'us', label: 'Federal', total_tax: '123.00', refund_or_owed: '+45.00' }] };
			return delta;
		});
		const input = screen.getByRole('textbox', { name: 'Qualified education expenses paid' });
		await fireEvent.focus(input);
		await fireEvent.input(input, { target: { value: '100' } });
		await fireEvent.blur(input);
		await screen.findByLabelText(/^Student name/);
		expect(appState.summary.jurisdictions[0].total_tax).toBe('123.00');
		expect(screen.getByText('3 of 11 answered')).toBeTruthy();
		await fireEvent.click(screen.getByRole('button', { name: 'Add another student' }));
		await screen.findByRole('tab', { name: 'Student 2' });
		appState.jumpToFix({ severity: 'error', message: 'Missing evidence', ids: ['us.edu.student.0.tin_by_due_date_confirmed'] });
		await tick();
		expect(screen.getByLabelText(/^Student name/)).toBeTruthy();
	});

	it('adds, selects and removes cards, shows only active evidence and preserves answers on navigation', async () => {
		await openStudents();
		expect(screen.queryByLabelText(/^Student name/)).toBeNull();
		const amount = screen.getByRole('textbox', { name: 'Qualified education expenses paid' });
		await fireEvent.focus(amount);
		await fireEvent.input(amount, { target: { value: '500' } });
		await fireEvent.blur(amount);
		await fireEvent.change(await screen.findByLabelText(/^Student name/), { target: { value: 'Synthetic learner' } });
		await waitFor(() => expect(appState.interviewPending).toBe(false));
		await fireEvent.click(screen.getByRole('button', { name: 'Add another student' }));
		await waitFor(() => expect(screen.queryByLabelText(/^Student name/)).toBeNull());
		await fireEvent.click(screen.getByRole('tab', { name: 'Student 1' }));
		expect((screen.getByLabelText(/^Student name/) as HTMLInputElement).value).toBe('Synthetic learner');
		await fireEvent.click(screen.getByRole('button', { name: '2. Income & Documents' }));
		await screen.findByRole('button', { name: 'Add business' });
		await fireEvent.click(screen.getByRole('button', { name: '4. Tax Credits' }));
		await screen.findByLabelText(/^Student name/);
		expect((screen.getByLabelText(/^Student name/) as HTMLInputElement).value).toBe('Synthetic learner');
		await fireEvent.click(screen.getByRole('button', { name: 'Remove Student 1' }));
		await waitFor(() => expect(screen.queryByLabelText(/^Student name/)).toBeNull());
		expect(screen.queryByRole('tab', { name: 'Student 2' })).toBeNull();
	});

	it('retains failed inputs for retry and blocks list mutations until they are saved', async () => {
		await openStudents();
		const setFact = vi.spyOn(appState.engine, 'setFact').mockRejectedValueOnce({ message: 'Synthetic write failure' });
		const input = screen.getByRole('textbox', { name: 'Qualified education expenses paid' });
		await fireEvent.focus(input);
		await fireEvent.input(input, { target: { value: '250' } });
		await fireEvent.blur(input);
		await screen.findByRole('button', { name: 'Retry answer' });
		expect(appState.interviewDrafts['us.edu.student.0.qee_paid_2025']).toBe('250.00');
		await fireEvent.click(screen.getByRole('button', { name: 'Remove Student 1' }));
		expect(appState.error).toContain('Retry');
		await fireEvent.click(screen.getByRole('button', { name: 'Retry answer' }));
		await screen.findByLabelText(/^Student name/);
		expect(setFact).toHaveBeenCalledTimes(2);
		expect(appState.interviewDrafts).toEqual({});
	});

	it('blocks duplicate adds while pending and exposes mutation failure without removing cards', async () => {
		await openStudents();
		const original = appState.engine.addGroupInstance.bind(appState.engine);
		let release!: () => void;
		const spy = vi.spyOn(appState.engine, 'addGroupInstance').mockImplementationOnce(async params => {
			await new Promise<void>(resolve => { release = resolve; });
			return original(params);
		});
		const add = screen.getByRole('button', { name: 'Add another student' });
		await fireEvent.click(add);
		await fireEvent.click(add);
		expect(spy).toHaveBeenCalledTimes(1);
		expect((add as HTMLButtonElement).disabled).toBe(true);
		release();
		await screen.findByRole('tab', { name: 'Student 2' });
		vi.spyOn(appState.engine, 'removeGroupInstance').mockRejectedValueOnce({ message: 'Synthetic remove failure' });
		await fireEvent.click(screen.getByRole('tab', { name: 'Student 1' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Remove Student 1' }));
		await tick();
		expect(appState.error).toBe('Synthetic remove failure');
		expect(screen.getByRole('tab', { name: 'Student 2' })).toBeTruthy();
	});

	it('switches between multiple business instances and displays their respective vehicles', async () => {
		appState.activeInterviewSection = 'income';
		render(InterviewView);
		await fireEvent.click(await screen.findByRole('button', { name: 'Add business' }));
		await fireEvent.click(await screen.findByRole('button', { name: 'Add another business' }));
		await screen.findByRole('tab', { name: 'Business 2' });

		// Business 2 is currently selected (last added). Add vehicle to Business 2.
		await fireEvent.click(await screen.findByRole('button', { name: 'Add vehicle' }));
		const anotherVeh = await screen.findByRole('button', { name: 'Add another vehicle' });
		await waitFor(() => expect(anotherVeh.closest('fieldset')?.disabled).toBe(false));

		// Set parking tolls on Business 2's vehicle
		const parking = screen.getByRole('textbox', { name: /^Parking and tolls/ });
		await fireEvent.focus(parking);
		await fireEvent.input(parking, { target: { value: '25' } });
		await fireEvent.blur(parking);

		// Increase business miles count
		await fireEvent.click(screen.getByRole('button', { name: 'Increase count' }));
		await waitFor(() => expect(appState.interviewPending).toBe(false));
		expect(screen.getByDisplayValue('1').classList.contains('count-input')).toBe(true);

		// Switch back to Business 1: Business 1 has no vehicle added
		await fireEvent.click(screen.getByRole('tab', { name: 'Business 1' }));
		await waitFor(() => expect(screen.queryByRole('heading', { name: 'Vehicle 1' })).toBeNull());
		expect(screen.getByText('No vehicle added.')).toBeTruthy();

		// Switch back to Business 2: Vehicle 1 is restored with its inputs
		await fireEvent.click(screen.getByRole('tab', { name: 'Business 2' }));
		await screen.findByRole('heading', { name: 'Vehicle 1' });
		expect(screen.getByDisplayValue('1').classList.contains('count-input')).toBe(true);
		expect((screen.getByRole('textbox', { name: /^Parking and tolls/ }) as HTMLInputElement).value).toBe('$25.00');
	});

	it('renders Schedule C business in structured sections with owner selection and collapsible specialized expenses', async () => {
		const schcGroup = {
			kind: 'us.schc',
			group: 'us.schc',
			label: 'Business',
			help: '',
			citation: '',
			count: 1,
			max: 5,
			can_add: true,
			instances: [
				{
					index: 0,
					id: 'us.schc.0',
					title: 'Business 1',
					removable: true,
					blocked_by: [],
					groups: [],
					questions: [
						{
							fact: 'us.schc.0.owner',
							kind: 'choice' as const,
							label: 'Business owner (Belongs to)',
							choices: [
								{ value: 'taxpayer', label: 'You (Taxpayer)' },
								{ value: 'spouse', label: 'Spouse' }
							],
							value: 'spouse',
							required: false,
							order: 10
						},
						{
							fact: 'us.schc.0.l0.business.activity',
							kind: 'text' as const,
							label: 'Type of business or profession (Line A)',
							value: 'Private music instruction',
							required: false,
							order: 20
						},
						{
							fact: 'us.schc.0.gross_receipts',
							kind: 'money' as const,
							label: 'Gross receipts, tuition, or sales not on a 1099 (Line 1)',
							value: '12000.00',
							required: false,
							order: 100
						},
						{
							fact: 'us.schc.0.exp.l22',
							kind: 'money' as const,
							label: 'Supplies, textbooks & teaching materials (Line 22)',
							value: '850.00',
							required: false,
							order: 200
						},
						{
							fact: 'us.schc.0.exp.l19',
							kind: 'money' as const,
							label: 'Pension and profit-sharing plans (Line 19)',
							value: null,
							required: false,
							order: 500
						},
						{
							fact: 'us.schc.0.returns_allowances',
							kind: 'money' as const,
							label: 'Returns and allowances (alias for Line 2)',
							value: null,
							required: false,
							advanced: true,
							order: 900
						}
					]
				}
			]
		};

		const { default: RepeatGroupList } = await import('./RepeatGroupList.svelte');
		const { container } = render(RepeatGroupList, { group: schcGroup });

		// Tab and heading reflect entered business activity + owner; Remove is inside the panel, not in the tablist
		const tablist = screen.getByRole('tablist', { name: 'Business tabs' });
		expect(screen.getByRole('tab', { name: 'Private music instruction · Spouse' })).toBeTruthy();
		expect(tablist.querySelector('.btn-remove-entry')).toBeNull();
		expect(screen.getByRole('button', { name: 'Remove Private music instruction · Spouse' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Business Details & Owner' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Business Income (Part I)' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Common Business Expenses (Part II)' })).toBeTruthy();

		// Legacy alias is hidden when unanswered; Line 19 sits in the collapsible optional panel
		expect(screen.queryByText(/alias for Line 2/)).toBeNull();
		const details = container.querySelector('details.special-rules-panel') as HTMLDetailsElement;
		expect(details).toBeTruthy();
		expect(details.open).toBe(false);
		expect(details.textContent).toContain('Pension and profit-sharing plans (Line 19)');
	});

	it('partitions Schedule E rental property into structured sections with collapsed foreign ADS panel', async () => {
		const rentalGroup = {
			group: 'us.rental.property',
			kind: 'us.rental.property',
			label: 'Rental property',
			help: '',
			citation: '',
			count: 1,
			max: 3,
			can_add: true,
			instances: [
				{
					id: 'us.rental.property.0',
					index: 0,
					title: 'Rental property 1',
					removable: true,
					blocked_by: [],
					groups: [],
					questions: [
						{
							fact: 'us.rental.property.0.address.street',
							kind: 'text' as const,
							label: 'Street address',
							value: '742 Evergreen Terrace',
							required: false
						},
						{
							fact: 'us.rental.property.0.l3',
							kind: 'money' as const,
							label: 'Rents received (Line 3)',
							value: '24000.00',
							required: false
						},
						{
							fact: 'us.rental.property.0.l9',
							kind: 'money' as const,
							label: 'Insurance (Line 9)',
							value: '1200.00',
							required: false
						},
						{
							fact: 'us.rental.property.0.eligibility.owned_residential_building',
							kind: 'bool' as const,
							label: 'ADS eligibility: Owned residential building',
							value: null,
							required: false
						}
					]
				}
			]
		};

		const { default: RepeatGroupList } = await import('./RepeatGroupList.svelte');
		const { container } = render(RepeatGroupList, { group: rentalGroup });

		// Street address becomes the instance tab label
		expect(screen.getByRole('tab', { name: '742 Evergreen Terrace' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Property Details & Use' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Rental Income (Lines 3–4)' })).toBeTruthy();
		expect(screen.getByRole('heading', { name: 'Rental Expenses (Lines 5–19)' })).toBeTruthy();

		// Foreign ADS eligibility boolean is tucked in the collapsed optional panel
		const details = container.querySelector('details.special-rules-panel') as HTMLDetailsElement;
		expect(details).toBeTruthy();
		expect(details.open).toBe(false);
		expect(details.textContent).toContain('Owned residential building');
	});

	it('places U.S./foreign selector first, orders Line 18 between 17 and 19, and surfaces foreign depreciation when foreign is selected', async () => {
		const rentalGroup = {
			group: 'us.rental.property',
			kind: 'us.rental.property',
			label: 'Rental property',
			help: 'Add U.S. or foreign rentals.\nExample: Seoul apartment.',
			citation: 'irs.f1040se.2025',
			count: 1,
			max: 3,
			can_add: true,
			instances: [
				{
					id: 'us.rental.property.0',
					index: 0,
					title: 'Rental property 1',
					removable: true,
					blocked_by: [],
					groups: [],
					questions: [
						{
							fact: 'us.rental.property.0.address.street',
							kind: 'text' as const,
							label: 'Street address',
							value: '100 Jongno-gu',
							required: false
						},
						{
							fact: 'us.rental.property.0.address.state',
							kind: 'text' as const,
							label: 'State (2-letter code or foreign jurisdiction)',
							value: 'South Korea',
							required: false
						},
						{
							fact: 'us.rental.property.0.address.zip',
							kind: 'text' as const,
							label: 'ZIP or postal code',
							value: '03154',
							required: false
						},
						{
							fact: 'us.rental.property.0.is_foreign',
							kind: 'bool' as const,
							label: 'Where is this rental property located?',
							value: true,
							required: false
						},
						{
							fact: 'us.rental.property.0.l18_user',
							kind: 'money' as const,
							label: 'Domestic depreciation deduction (27.5-yr GDS, Line 18)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.l17',
							kind: 'money' as const,
							label: 'Utilities (Line 17)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.l19',
							kind: 'money' as const,
							label: 'Other rental expenses (Line 19)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.building_basis',
							kind: 'money' as const,
							label: 'Depreciable building cost basis (excluding land)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_year',
							kind: 'count' as const,
							label: 'Placed in service year',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_month',
							kind: 'count' as const,
							label: 'Placed in service month (1-12)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.prior_depreciation',
							kind: 'money' as const,
							label: 'Prior depreciation allowed or allowable',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.eligibility.owned_residential_building',
							kind: 'bool' as const,
							label: 'ADS eligibility: Owned residential building',
							value: null,
							required: false
						}
					]
				}
			]
		};

		const { default: RepeatGroupList } = await import('./RepeatGroupList.svelte');
		const { container } = render(RepeatGroupList, { group: rentalGroup });

		// is_foreign sits first in Property Details & Use
		const detailsSec = container.querySelector('[data-section="rental-details"]')!;
		const detailIds = Array.from(detailsSec.querySelectorAll('[data-question-kind]')).map(
			(el) => el.id
		);
		expect(detailIds[0]).toBe('q-us.rental.property.0.is_foreign');

		// Address relabeled for foreign property
		expect(screen.getByLabelText('Province, region, or country')).toBeTruthy();
		expect(screen.getByLabelText('Postal code')).toBeTruthy();

		// Expenses ordered 17 -> 18 -> 19 and line 18 relabeled for manual foreign depreciation
		const expSec = container.querySelector('[data-section="rental-expenses"]')!;
		const expIds = Array.from(expSec.querySelectorAll('[data-question-kind]')).map((el) => el.id);
		expect(expIds).toEqual([
			'q-us.rental.property.0.l17',
			'q-us.rental.property.0.l18_user',
			'q-us.rental.property.0.l19'
		]);
		expect(expSec.textContent).toContain('Foreign depreciation (manual, Line 18)');

		// Foreign depreciation section visible above collapsed optional panel
		expect(
			screen.getByRole('heading', { name: 'Foreign Property Depreciation (30-Year ADS, Line 18)' })
		).toBeTruthy();
		const depSec = container.querySelector('[data-section="rental-foreign-depreciation"]')!;
		const depStrips = container.querySelectorAll('[data-testid="rental-depreciation-summary"]');
		expect(depStrips.length).toBe(1);
		const depStrip = depStrips[0];
		expect(
			Boolean(expSec.compareDocumentPosition(depStrip) & Node.DOCUMENT_POSITION_FOLLOWING)
		).toBe(true);
		expect(
			Boolean(depStrip.compareDocumentPosition(depSec) & Node.DOCUMENT_POSITION_FOLLOWING)
		).toBe(true);
		expect(depSec.textContent).toContain('Depreciable building cost basis');
		expect(depSec.textContent).toContain('Placed in service year');
		expect(depSec.textContent).toContain('Placed in service month');
		expect(depSec.textContent).toContain('Prior depreciation');

		// ADS eligibility checklist remains collapsed
		const details = container.querySelector('details.special-rules-panel') as HTMLDetailsElement;
		expect(details.open).toBe(false);
		expect(details.textContent).toContain('Owned residential building');
	});

	it('opens RentalDepreciationModal from the rental summary strip and saves basis + carryover history', async () => {
		const { appState } = await import('../engine/state.svelte');
		appState.taxYear = 2025;
		appState.carryoverHistory = null;
		const setFactsSpy = vi.spyOn(appState, 'setFacts').mockResolvedValue(true);
		const saveHistorySpy = vi.spyOn(appState, 'saveCarryoverHistory').mockResolvedValue(null);

		const rentalGroup = {
			group: 'us.rental.property',
			kind: 'us.rental.property',
			label: 'Rental property',
			help: '',
			citation: '',
			count: 1,
			max: 3,
			can_add: true,
			instances: [
				{
					id: 'us.rental.property.0',
					index: 0,
					title: 'Rental property 1',
					removable: true,
					blocked_by: [],
					groups: [],
					questions: [
						{
							fact: 'us.rental.property.0.address.street',
							kind: 'text' as const,
							label: 'Rental property A: Street address',
							value: '123 Oak St',
							required: false
						},
						{
							fact: 'us.rental.property.0.is_foreign',
							kind: 'bool' as const,
							label: 'Rental property A: Located outside the United States',
							value: false,
							required: false
						},
						{
							fact: 'us.rental.property.0.building_basis',
							kind: 'money' as const,
							label: 'Rental property A: Depreciable building cost basis (excluding land)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_year',
							kind: 'count' as const,
							label: 'Rental property A: Placed in service year',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_month',
							kind: 'count' as const,
							label: 'Rental property A: Placed in service month (1-12)',
							value: null,
							required: false
						},
						{
							fact: 'us.rental.property.0.prior_depreciation',
							kind: 'money' as const,
							label: 'Rental property A: Prior depreciation allowed or allowable',
							value: null,
							required: false
						}
					]
				}
			]
		};

		const { default: RepeatGroupList } = await import('./RepeatGroupList.svelte');
		const { container } = render(RepeatGroupList, { group: rentalGroup });

		expect(container.querySelectorAll('[data-testid="rental-depreciation-summary"]').length).toBe(
			1
		);
		const setupBtn = screen.getByRole('button', { name: 'Set up depreciation…' });
		expect(setupBtn.getAttribute('aria-haspopup')).toBe('dialog');
		await fireEvent.click(setupBtn);

		const dialog = screen.getByRole('dialog');
		expect(dialog.textContent).toContain('Set up depreciation — 123 Oak St');

		const priceInput = screen.getByLabelText('Total purchase price (house and land)');
		await fireEvent.focus(priceInput);
		await fireEvent.input(priceInput, { target: { value: '400000' } });
		await fireEvent.blur(priceInput);

		const landInput = screen.getByLabelText('Land value at purchase');
		await fireEvent.focus(landInput);
		await fireEvent.input(landInput, { target: { value: '125000' } });
		await fireEvent.blur(landInput);

		await fireEvent.change(screen.getByLabelText('Month placed in service'), {
			target: { value: '8' }
		});
		await fireEvent.input(screen.getByLabelText('Year placed in service'), {
			target: { value: '2025' }
		});

		expect(dialog.textContent).toContain('$275,000.00');
		expect(dialog.textContent).toContain('$3,751.00');

		await fireEvent.click(screen.getByRole('button', { name: 'Save depreciation' }));
		await tick();

		expect(setFactsSpy).toHaveBeenCalledTimes(1);
		const patch = Object.fromEntries(setFactsSpy.mock.calls[0][0]);
		expect(patch['us.rental.property.0.building_basis']).toBe('275000.00');
		expect(patch['us.rental.property.0.placed_in_service_year']).toBe(2025);
		expect(patch['us.rental.property.0.placed_in_service_month']).toBe(8);
		expect(patch['us.f4562.sche.0.gds.l19i.basis']).toBe('275000.00');
		expect(patch['us.f4562.sche.0.gds.l19i.placed_in_service_month']).toBe(8);

		expect(saveHistorySpy).toHaveBeenCalledTimes(1);
		const savedHistory = saveHistorySpy.mock.calls[0][0];
		expect(savedHistory?.rental_assets?.[0]?.purchase_price).toBe('400000.00');
		expect(savedHistory?.rental_assets?.[0]?.land_value).toBe('125000.00');
		expect(savedHistory?.rental_assets?.[0]?.building_basis).toBe('275000.00');
	});

	it('renders configured foreign pre-2018 rental depreciation summary as compact atomic items', async () => {
		const { appState } = await import('../engine/state.svelte');
		appState.taxYear = 2025;
		appState.carryoverHistory = {
			capital_loss: null,
			charitable: [],
			mortgage_points: [],
			rental_assets: [
				{
					property_index: 0,
					purchase_date: '2012-03-01',
					purchase_price: '200000.00',
					land_value: '80000.00',
					capital_improvements: '0.00',
					converted_from_personal: false,
					fmv_at_conversion: '0.00',
					land_fmv_at_conversion: '0.00',
					building_basis: '120000.00',
					placed_in_service_year: 2012,
					placed_in_service_month: 3,
					is_foreign: true,
					prior_depreciation: '38375.00',
					notes: ''
				}
			]
		};

		const rentalGroup = {
			group: 'us.rental.property',
			kind: 'us.rental.property',
			label: 'Rental property',
			help: '',
			citation: '',
			count: 1,
			max: 3,
			can_add: true,
			instances: [
				{
					id: 'us.rental.property.0',
					index: 0,
					title: 'Rental property 1',
					removable: true,
					blocked_by: [],
					groups: [],
					questions: [
						{
							fact: 'us.rental.property.0.is_foreign',
							kind: 'bool' as const,
							label: 'Rental property A: Located outside the United States',
							value: true,
							required: false
						},
						{
							fact: 'us.rental.property.0.building_basis',
							kind: 'money' as const,
							label: 'Rental property A: Depreciable building cost basis (excluding land)',
							value: '120000.00',
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_year',
							kind: 'count' as const,
							label: 'Rental property A: Placed in service year',
							value: 2012,
							required: false
						},
						{
							fact: 'us.rental.property.0.placed_in_service_month',
							kind: 'count' as const,
							label: 'Rental property A: Placed in service month (1-12)',
							value: 3,
							required: false
						},
						{
							fact: 'us.rental.property.0.prior_depreciation',
							kind: 'money' as const,
							label: 'Rental property A: Prior depreciation allowed or allowable',
							value: '38375.00',
							required: false
						}
					]
				}
			]
		};

		const { default: RepeatGroupList } = await import('./RepeatGroupList.svelte');
		const { container } = render(RepeatGroupList, { group: rentalGroup });

		const copy = container.querySelector('.rental-dep-copy')!;
		const items = Array.from(copy.querySelectorAll('.dep-item'));
		expect(items.length).toBe(5);
		expect(items[0].textContent?.replace(/\s+/g, ' ').trim()).toBe('Basis $120,000.00 ($200,000.00 − $80,000.00)');
		expect(items[1].textContent?.trim()).toBe('March 2012');
		expect(items[2].textContent?.trim()).toBe('40-yr ADS');
		expect(items[2].getAttribute('title')).toContain('foreign, pre-2018');
		expect(items[3].textContent?.trim()).toMatch(/^Est\. 2025: \$/);
		expect(items[4].textContent?.trim()).toBe('Prior: $38,375.00');
		appState.carryoverHistory = null;
	});
});
