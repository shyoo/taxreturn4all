import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import DocumentsView from './DocumentsView.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = true;
	appState.hasReturn = true;
	appState.taxYear = 2025;
	appState.activeScreen = 'documents';
	appState.activeDocumentsSection = 'income';
	appState.deltaCounter = 0;
	appState.error = '';
});

afterEach(() => {
	cleanup();
	vi.restoreAllMocks();
});

describe('DocumentsView added document rows', () => {
	it('opens the editor from Edit and deletes cleanly without opening editor', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;

		await appState.addDocument({
			kind: 'w2',
			data: { employer_name: 'Synthetic Corp', wages_tips: '125000.00' }
		});

		const { container } = render(DocumentsView);

		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		const row = container.querySelector('.added-doc-card') as HTMLElement;
		expect(row).toBeTruthy();
		expect(row.querySelector('.btn-edit-doc')).toBeTruthy();
		expect(row.querySelector('.btn-delete-sm')).toBeTruthy();

		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
		await screen.findByRole('region', { name: 'Document Ingestion and Editor' });
		expect(screen.getByRole('button', { name: /Back to Income Documents/i })).toBeTruthy();
		expect(screen.queryByRole('navigation', { name: 'Tax Documents Sections' })).toBeNull();
		const importTab = screen.getByRole('tab', { name: 'Import with AI / File' });
		expect(importTab.querySelector('svg')?.getAttribute('aria-hidden')).toBe('true');

		await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });

		await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));
		await waitFor(() =>
			expect(screen.getByRole('heading', { name: 'Select an income form to add' })).toBeTruthy()
		);
		expect(screen.queryByRole('region', { name: 'Document Ingestion and Editor' })).toBeNull();
	});
});

describe('DocumentsView category sub-views', () => {
	it('shows a single + Add a Form button without a redundant Add a Form tab when documents exist', async () => {
		render(DocumentsView);

		await waitFor(() =>
			expect(screen.getByRole('heading', { name: 'Added Income Documents (3)' })).toBeTruthy()
		);
		expect(screen.queryByRole('navigation', { name: 'Tax Documents Sections' })).toBeNull();
		expect(screen.queryByRole('tab', { name: 'Add a Form' })).toBeNull();
		expect(screen.queryByRole('tab', { name: /Your Documents/ })).toBeNull();
		expect(screen.getAllByRole('button', { name: '+ Add a Form' })).toHaveLength(1);

		await fireEvent.click(screen.getByRole('button', { name: '+ Add a Form' }));

		expect(screen.getByRole('heading', { name: 'Select an income form to add' })).toBeTruthy();
		const backBtn = screen.getByRole('button', { name: 'Back to Your Documents (3)' });
		expect(backBtn).toBeTruthy();
		expect(backBtn.querySelector('svg')).toBeTruthy();

		await fireEvent.click(backBtn);
		expect(screen.getByRole('heading', { name: 'Added Income Documents (3)' })).toBeTruthy();
	});

	it('opens directly to the form catalog with no back button when the category is empty', async () => {
		appState.activeDocumentsSection = 'deductions';
		render(DocumentsView);

		await waitFor(() =>
			expect(
				screen.getByRole('heading', { name: 'Select a deduction or credit form to add' })
			).toBeTruthy()
		);
		expect(screen.queryByRole('tab', { name: 'Add a Form' })).toBeNull();
		expect(screen.queryByRole('button', { name: '+ Add a Form' })).toBeNull();
		expect(screen.queryByRole('button', { name: /Back to Your Documents/ })).toBeNull();
	});

	it('returns to the form catalog when the last document in a category is deleted', async () => {
		const engine = new MockEngine();
		for (const doc of engine.getDocuments().slice(1)) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		render(DocumentsView);

		await waitFor(() =>
			expect(screen.getByRole('heading', { name: 'Added Income Documents (1)' })).toBeTruthy()
		);

		await fireEvent.click(screen.getByRole('button', { name: 'Delete' }));

		await waitFor(() =>
			expect(screen.getByRole('heading', { name: 'Select an income form to add' })).toBeTruthy()
		);
		expect(screen.queryByRole('button', { name: /Back to Your Documents/ })).toBeNull();
	});
});

describe('DocumentsView W-2 Box b EIN validation and arbitrary Box 12 rows', () => {
	it('shows warning on blank EIN, error on malformed EIN, auto-formats valid EIN, and supports 5+ Box 12 items', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.summary = { jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }] };

		render(DocumentsView);
		await screen.findByRole('heading', { name: 'Select an income form to add' });
		await fireEvent.click(screen.getByRole('button', { name: '+ Add W-2 Form' }));

		const einInput = (await screen.findByLabelText('Employer EIN')) as HTMLInputElement;
		expect(einInput.value).toBe('');
		expect(einInput.classList.contains('box-input-warning')).toBe(true);
		expect(einInput.getAttribute('aria-invalid')).toBeNull();

		await fireEvent.input(einInput, { target: { value: '12-34' } });
		await fireEvent.change(einInput, { target: { value: '12-34' } });
		expect(einInput.getAttribute('aria-invalid')).toBe('true');
		expect(screen.getByRole('alert').textContent).toContain('9-digit EIN');
		expect(einInput.classList.contains('box-input-error')).toBe(true);

		await fireEvent.input(einInput, { target: { value: '123456789' } }); // pii-ok: synthetic test EIN
		await fireEvent.change(einInput, { target: { value: '123456789' } }); // pii-ok: synthetic test EIN
		expect(einInput.value).toBe('12-3456789'); // pii-ok: synthetic test EIN
		expect(einInput.classList.contains('box-input-warning')).toBe(false);
		expect(einInput.classList.contains('box-input-error')).toBe(false);

		const addBox12 = screen.getByRole('button', { name: '+ Add Box 12 item' });
		for (let i = 0; i < 4; i += 1) {
			await fireEvent.click(addBox12);
		}
		const firstCode = screen.getByLabelText('Box 12a code') as HTMLSelectElement;
		await fireEvent.change(firstCode, { target: { value: 'C' } });

		const fifthCode = (await screen.findByLabelText('Box 12 item 5 code')) as HTMLSelectElement;
		const fifthAmt = screen.getByLabelText('Box 12 item 5 amount') as HTMLInputElement;
		await fireEvent.change(fifthCode, { target: { value: 'W' } });
		await fireEvent.focus(fifthAmt);
		await fireEvent.input(fifthAmt, { target: { value: '4300.00' } });
		await fireEvent.blur(fifthAmt);

		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.employer_ein).toBe('12-3456789'); // pii-ok: synthetic test EIN
			expect(docs[0].data.box12a_code).toBe('C');
			expect(docs[0].data['12.4.code']).toBe('W');
			expect(docs[0].data['12.4.amount']).toBe('4300.00');
		});

		// Removing Box 12a compacts remaining persisted entries (shifting item 5 into 12a).
		await fireEvent.click(screen.getByRole('button', { name: 'Remove Box 12a' }));
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.box12a_code).toBe('W');
			expect(docs[0].data.box12a_amount).toBe('4300.00');
			expect(docs[0].data['12.4.code']).toBeUndefined();
		});
	});
});

describe('DocumentsView MFJ document ownership binding', () => {
	it('lets MFJ filers assign multiple 1099-R forms to taxpayer or spouse and shows owner pills', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.progressFederalPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 2, total: 10 },
			groups: [],
			questions: [
				{
					fact: 'us.filing_status',
					kind: 'choice',
					label: 'Filing status',
					required: true,
					value: 'mfj'
				},
				{
					fact: 'id.taxpayer.name.first',
					kind: 'text',
					label: 'First name',
					required: false,
					value: 'Alex'
				},
				{
					fact: 'id.spouse.name.first',
					kind: 'text',
					label: 'Spouse first name',
					required: false,
					value: 'Jordan'
				}
			]
		};

		await appState.addDocument({
			kind: '1099-r',
			owner: 'taxpayer',
			data: { payer_name: 'Fidelity IRA', box1_gross: '12000.00', box2a_taxable: '12000.00' }
		});
		await appState.addDocument({
			kind: '1099-r',
			owner: 'taxpayer',
			data: { payer_name: 'Vanguard 401k', box1_gross: '8500.00', box2a_taxable: '8500.00' }
		});

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (2)' });

		// Both cards show the owner pill for taxpayer ("Alex") initially.
		const initialPills = Array.from(container.querySelectorAll('.doc-owner-pill')).map((el) =>
			el.textContent?.trim()
		);
		expect(initialPills).toEqual(['Alex', 'Alex']);

		// Edit the second 1099-R and assign it to Spouse ("Jordan").
		const editButtons = screen.getAllByRole('button', { name: 'Edit' });
		await fireEvent.click(editButtons[1]);
		await screen.findByRole('region', { name: 'Document Ingestion and Editor' });

		const controlsBar = container.querySelector('.editor-controls-bar') as HTMLElement;
		expect(controlsBar).toBeTruthy();
		const ownerSelect = screen.getByLabelText('Belongs to') as HTMLSelectElement;
		expect(controlsBar.contains(ownerSelect)).toBe(true);
		expect(controlsBar.contains(screen.getByRole('tablist', { name: 'Document Entry Method' }))).toBe(true);
		expect(ownerSelect.value).toBe('taxpayer');
		const optionValues = Array.from(ownerSelect.options).map((o) => o.value);
		expect(optionValues).toEqual(['taxpayer', 'spouse']);

		await fireEvent.change(ownerSelect, { target: { value: 'spouse' } });

		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].owner).toBe('taxpayer');
			expect(docs[1].owner).toBe('spouse');
		});

		await fireEvent.click(screen.getByRole('button', { name: 'Done' }));
		await screen.findByRole('heading', { name: 'Added Income Documents (2)' });

		const updatedPills = Array.from(container.querySelectorAll('.doc-owner-pill')).map((el) =>
			el.textContent?.trim()
		);
		expect(updatedPills).toEqual(['Alex', 'Jordan']);

		// Documents are separated by person rather than a single mixed list, with identical neutral pill classes.
		const groups = Array.from(container.querySelectorAll('.owner-doc-group'));
		expect(groups.length).toBe(2);
		expect(groups[0].getAttribute('aria-label')).toBe('Alex (You)');
		expect(groups[1].getAttribute('aria-label')).toBe('Jordan (Spouse)');
		expect(container.querySelector('.doc-owner-pill.is-spouse')).toBeNull();
		expect(container.querySelector('.doc-owner-pill.is-joint')).toBeNull();
	});

	it('groups interleaved taxpayer, spouse, and joint documents cleanly by person', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.progressFederalPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 2, total: 10 },
			groups: [],
			questions: [
				{ fact: 'us.filing_status', kind: 'choice', label: 'Filing status', required: true, value: 'mfj' },
				{ fact: 'id.taxpayer.name.first', kind: 'text', label: 'First name', required: false, value: 'Alex' },
				{ fact: 'id.spouse.name.first', kind: 'text', label: 'Spouse first name', required: false, value: 'Jordan' }
			]
		};

		await appState.addDocument({
			kind: 'w2',
			owner: 'taxpayer',
			data: { employer_name: 'Taxpayer Job 1', wages_tips: '90000.00' }
		});
		await appState.addDocument({
			kind: '1099-r',
			owner: 'spouse',
			data: { payer_name: 'Spouse IRA', box1_gross: '5000.00', box2a_taxable: '5000.00' }
		});
		await appState.addDocument({
			kind: '1099-int',
			owner: 'joint',
			data: { payer_name: 'Joint Savings', box1_interest: '400.00' }
		});
		await appState.addDocument({
			kind: '1099-div',
			owner: 'taxpayer',
			data: { payer_name: 'Taxpayer Brokerage', box1a_ordinary_dividends: '1200.00' }
		});

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (4)' });

		const groups = Array.from(container.querySelectorAll('.owner-doc-group'));
		expect(groups.map((g) => g.getAttribute('aria-label'))).toEqual([
			'Alex (You)',
			'Jordan (Spouse)',
			'Joint (Both)'
		]);
		expect(groups[0].querySelectorAll('.added-doc-card').length).toBe(2);
		expect(groups[1].querySelectorAll('.added-doc-card').length).toBe(1);
		expect(groups[2].querySelectorAll('.added-doc-card').length).toBe(1);
	});
});

describe('DocumentsView document attention indicators', () => {
	it('marks only the affected document row with an attention dot and highlights its box in the editor', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.summary = { jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }] };

		await appState.addDocument({
			kind: 'w2',
			data: { employer_name: 'Clean Employer', wages_tips: '90000.00' }
		});
		await appState.addDocument({
			kind: 'w2',
			data: { employer_name: 'Box14 Employer', wages_tips: '120000.00', '14.0.label': 'Union dues', '14.0.amount': '500.00' }
		});
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'us.w2.1.box14 requires a form or situation not implemented in the TY2025 federal core',
				ids: ['us.w2.1.box14']
			}
		];

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (2)' });

		const rows = Array.from(container.querySelectorAll('.added-doc-card'));
		expect(rows).toHaveLength(2);
		expect(rows[0].classList.contains('has-attention')).toBe(false);
		expect(rows[0].querySelector('.progress-dot[data-progress="attention"]')).toBeNull();
		expect(rows[1].classList.contains('has-attention')).toBe(true);
		expect(rows[1].querySelector('.progress-dot[data-progress="attention"]')).toBeTruthy();
		expect(rows[1].textContent).toContain('Box 14 (Other)');

		await fireEvent.click(screen.getAllByRole('button', { name: 'Edit' })[1]);
		const attentionBanner = await screen.findByRole('region', { name: 'Document items needing attention' });
		expect(attentionBanner.textContent).toContain('Box 14 (Other)');

		const box14Section = container.querySelector('[data-attention-box="box-14"]') as HTMLElement;
		expect(box14Section).toBeTruthy();
		expect(box14Section.classList.contains('box-attention')).toBe(true);
	});

	it('renders Form 1099-DIV Box 2c and Box 5, jumps/highlights Box 2c on attention, and clears zero values', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.summary = { jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }] };

		await appState.addDocument({
			kind: '1099-div',
			data: {
				payer_name: 'Synthetic Brokerage LLC',
				box1a_ordinary_dividends: '5400.00',
				box1b_qualified_dividends: '4200.00',
				box2a_cap_gain_dist: '300.00',
				box2c_section_1202: '150.00',
				box5_section_199a: '210.00'
			}
		});
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'us.1099-div.0.box2c requires a form or situation not implemented in the TY2025 federal core',
				ids: ['us.1099-div.0.box2c']
			}
		];

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		const box5Input = (await screen.findByLabelText('Box 5 Section 199A dividends')) as HTMLInputElement;
		expect(box5Input.value).toBe('$210.00');

		const box2cWrapper = container.querySelector('[data-attention-box="box-2c"]') as HTMLElement;
		expect(box2cWrapper).toBeTruthy();
		expect(box2cWrapper.classList.contains('box-attention')).toBe(true);

		const box2cInput = screen.getByLabelText('Box 2c Section 1202 gain') as HTMLInputElement;
		// Clicking Edit on a document with a Box 2c attention diagnostic auto-focuses Box 2c.
		await waitFor(() => expect(document.activeElement).toBe(box2cInput));
		expect(box2cInput.value).toBe('150.00');

		// Blurring formats as currency; clicking "Go to Box 2c →" re-focuses the input.
		await fireEvent.blur(box2cInput);
		expect(box2cInput.value).toBe('$150.00');

		const jumpBtn = screen.getByRole('button', { name: 'Go to Box 2c →' });
		await fireEvent.click(jumpBtn);
		await waitFor(() => expect(document.activeElement).toBe(box2cInput));

		// Clearing Box 2c to 0 removes the optional key cleanly from persisted document data.
		await fireEvent.focus(box2cInput);
		await fireEvent.input(box2cInput, { target: { value: '0' } });
		await fireEvent.blur(box2cInput);
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.box2c_section_1202).toBeUndefined();
		});
	});

	it('renders actionable Foreign Tax Creditability controls on 1099-DIV and jumps to return-level questions', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = { jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }] };

		await appState.addDocument({
			kind: '1099-div',
			data: {
				payer_name: 'Synthetic Brokerage LLC',
				box1a_ordinary_dividends: '3200.00',
				box7_foreign_tax: '24.50'
			}
		});
		const returnLevelDiag = {
			severity: 'unsupported' as const,
			message:
				'The no-Form-1116 election requires an affirmative answer to every eligibility condition; full Form 1116 and deduction alternatives require separate support',
			ids: ['us.foreign_tax.elect_without_1116']
		};
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message:
					'Confirm statement creditability, holding period, country eligibility, and all disallowances; enter refundable excess and related-payment withholding explicitly',
				ids: [
					'us.1099-div.0.foreign_tax.is_eligible',
					'us.1099-div.0.foreign_tax.refundable_excess',
					'us.1099-div.0.foreign_tax.related_payment_tax'
				]
			},
			returnLevelDiag
		];

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		const ftSection = (await screen.findByTestId('foreign-tax-creditability-section')) as HTMLElement;
		expect(ftSection.classList.contains('box-attention')).toBe(true);

		const jumpBtn = screen.getByRole('button', { name: 'Go to Foreign Tax Creditability →' });
		await fireEvent.click(jumpBtn);
		const eligibleCheckbox = screen.getByRole('checkbox', {
			name: 'Confirm statement creditability, holding period, and country eligibility'
		}) as HTMLInputElement;
		expect(eligibleCheckbox.classList.contains('t4a-checkbox')).toBe(true);
		expect(eligibleCheckbox.classList.contains('is-verified')).toBe(true);
		expect(eligibleCheckbox.getAttribute('role')).toBeNull();
		await waitFor(() => expect(document.activeElement).toBe(eligibleCheckbox));
		expect(eligibleCheckbox.checked).toBe(false);

		await fireEvent.click(
			screen.getByRole('button', { name: 'Confirm eligible ($0 disallowances)' })
		);
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.foreign_tax_eligible).toBe('true');
			expect(docs[0].data.foreign_tax_refundable_excess).toBe('0.00');
			expect(docs[0].data.foreign_tax_related_payment).toBe('0.00');
		});
		expect(eligibleCheckbox.checked).toBe(true);
		expect(
			(screen.getByLabelText('Refundable excess foreign tax withholding') as HTMLInputElement).value
		).toBe('$0.00');
		expect(
			(screen.getByLabelText('Related-payment foreign tax withholding') as HTMLInputElement).value
		).toBe('$0.00');
		expect(screen.getByText('Statement confirmed')).toBeTruthy();

		// MockEngine.getDiagnostics() returns [] on updateDocument; simulate the real engine leaving
		// only the return-level eligibility diagnostic active so the next-step jump link appears.
		appState.diagnostics = [returnLevelDiag];
		const nextStepBtn = await screen.findByRole('button', {
			name: 'Open Foreign Tax Credit questions →'
		});
		await fireEvent.click(nextStepBtn);
		expect(appState.activeScreen).toBe('interview');
		expect(appState.focusFactId).toBe('us.foreign_tax.elect_without_1116');
		expect(container.querySelector('[data-attention-box="foreign-tax"]')).toBeTruthy();
	});

	it('renders 1099-B human-verified boxes as green checkboxes rather than slide switches', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;

		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Broker Co',
				'1d': '10000.00',
				correct_basis: '8000.00',
				'5': 'true',
				'12': 'false'
			}
		});

		render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		const markDoneCb = screen.getByRole('checkbox', { name: 'Mark completed' }) as HTMLInputElement;
		expect(markDoneCb.classList.contains('t4a-checkbox')).toBe(true);
		expect(markDoneCb.classList.contains('is-verified')).toBe(true);
		expect(markDoneCb.getAttribute('role')).toBeNull();
		expect(screen.queryByRole('switch', { name: 'Mark completed' })).toBeNull();
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		await screen.findByTestId('form-1099b-review-section');
		const basisBox = screen.getByRole('checkbox', {
			name: 'Basis and holding period verified'
		}) as HTMLInputElement;
		const washBox = screen.getByRole('checkbox', {
			name: 'Wash-sale review completed'
		}) as HTMLInputElement;
		for (const cb of [basisBox, washBox]) {
			expect(cb.classList.contains('t4a-checkbox')).toBe(true);
			expect(cb.classList.contains('is-verified')).toBe(true);
			expect(cb.getAttribute('role')).toBeNull();
			expect(cb.checked).toBe(false);
		}
		expect(screen.queryByRole('switch', { name: 'Basis and holding period verified' })).toBeNull();
		expect(screen.queryByRole('switch', { name: 'Wash-sale review completed' })).toBeNull();
		expect(screen.queryByRole('button', { name: /Confirm both/i })).toBeNull();

		// Unchecked verification rows show red warning triangles that disappear once checked.
		const reviewSection = screen.getByTestId('form-1099b-review-section');
		expect(reviewSection.querySelectorAll('.verify-action-triangle')).toHaveLength(2);
		expect(reviewSection.querySelector('.review-action-title.needs-action')).toBeTruthy();

		await fireEvent.click(basisBox);
		await fireEvent.click(washBox);
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.records_complete).toBe('true');
			expect(docs[0].data.wash_sale_reviewed).toBe('true');
		});
		expect(basisBox.checked).toBe(true);
		expect(washBox.checked).toBe(true);
		expect(reviewSection.querySelectorAll('.verify-action-triangle')).toHaveLength(0);
	});

	it('renders plain-English Form 1099-B cost basis label, actionable verification hints, and (i) info popovers', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Synthetic Equity Broker',
				box1d_proceeds: '12500.00',
				box5_noncovered: 'true',
				box12_basis_reported: 'false',
				correct_basis: '11000.00'
			}
		});

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		// Noncovered basis box uses concise single-line "Cost basis (not reported to IRS)" without redundant badge or bare "8949(e)".
		expect(await screen.findByText('Cost basis (not reported to IRS)')).toBeTruthy();
		expect(container.textContent).not.toContain('8949(e)');
		expect(container.textContent).toContain('No — Noncovered security (basis not reported to IRS)');
		expect(container.querySelector('.box-1099b-covered.box-full')).toBeTruthy();
		expect(container.textContent).toContain(
			'If you sold RSU or ESPP shares, check that the W-2 taxed basis is entered above.'
		);
		expect(container.textContent).toContain(
			'bought the same or identical stock within 30 days before or after a loss sale'
		);

		// Clicking (i) on the noncovered cost basis box opens a plain-English explanation with an example.
		const basisInfoBtn = screen.getByRole('button', {
			name: 'Explain (1099-b-correct_basis)'
		});
		expect(basisInfoBtn.getAttribute('tabindex')).toBe('-1');
		await fireEvent.click(basisInfoBtn);
		const popover = await screen.findByRole('region', {
			name: 'Help for Cost basis (not reported to IRS)'
		});
		expect(popover.textContent).toContain('Example:');
		expect(popover.textContent).toContain('Form 8949, col. (e)');

		// Clicking (i) inside a verification checkbox label opens help without flipping the checkbox.
		const washCheckbox = screen.getByRole('checkbox', {
			name: 'Wash-sale review completed'
		}) as HTMLInputElement;
		expect(washCheckbox.checked).toBe(false);
		const washInfoBtn = screen.getByRole('button', {
			name: 'Explain (1099b-wash-sale)'
		});
		await fireEvent.click(washInfoBtn);
		const washPopover = await screen.findByRole('region', {
			name: 'Help for Wash-sale review completed'
		});
		expect(washPopover.textContent).toContain('30 days');
		expect(washPopover.textContent).toContain('Example:');
		expect(washCheckbox.checked).toBe(false);
	});

	it('renders consistent (i) info popovers with examples on non-1099-B forms such as W-2', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: 'w2',
			data: {
				employer_name: 'Synthetic Systems Inc',
				box1_wages: '95000.00'
			}
		});

		render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		const wagesInfoBtn = await screen.findByRole('button', {
			name: 'Explain (w2-1)'
		});
		await fireEvent.click(wagesInfoBtn);
		const wagesPopover = await screen.findByRole('region', {
			name: 'Help for Box 1 Wages, tips, other compensation'
		});
		expect(wagesPopover.textContent).toContain('Box 1');
		expect(wagesPopover.textContent).toContain('Example:');

		const box12InfoBtn = screen.getByRole('button', { name: 'Explain (w2-12)' });
		await fireEvent.click(box12InfoBtn);
		const box12Popover = await screen.findByRole('region', {
			name: 'Help for Box 12 Codes'
		});
		expect(box12Popover.textContent).toContain('Code D');
	});

	it('keeps Belongs to visible on Import with AI / File tab and propagates selected spouse owner into AI review', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		await engine.setFact({ id: 'us.filing_status', value: 'mfj' });
		await engine.setFact({ id: 'id.taxpayer.first_name', value: 'Alex' });
		await engine.setFact({ id: 'id.spouse.first_name', value: 'Jordan' });
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: '1099-r',
			owner: 'taxpayer',
			data: { payer_name: 'Synthetic Trust' }
		});

		render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		const ownerSelect = (await screen.findByLabelText('Belongs to')) as HTMLSelectElement;
		await fireEvent.change(ownerSelect, { target: { value: 'spouse' } });
		await waitFor(() => expect(ownerSelect.value).toBe('spouse'));

		// Switch to Import with AI / File: Belongs to stays visible with spouse selected.
		await fireEvent.click(screen.getByRole('tab', { name: /Import with AI \/ File/i }));
		const importTabOwnerSelect = (await screen.findByLabelText('Belongs to')) as HTMLSelectElement;
		expect(importTabOwnerSelect.value).toBe('spouse');

		// Paste an AI draft that defaulted owner to "taxpayer": review panel should inherit "spouse".
		const pasteBox = await screen.findByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: 2025,
					source_provider: 'free:chatgpt',
					documents: [
						{ kind: '1099-r', owner: 'taxpayer', boxes: { '1': '6000.00', '2a': '6000.00' } }
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));

		const draftOwnerSelect = (await screen.findByLabelText('1099-r owner')) as HTMLSelectElement;
		expect(draftOwnerSelect.value).toBe('spouse');
		expect(draftOwnerSelect.options[1].textContent).toBe('Jordan (Spouse)');
	});

	it('displays Form 1099-G state tax refund summary instead of $0 unemployment and edits Box 3 tax year with prior-year guard', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: '1099-g',
			data: {
				box1_unemployment: '0.00',
				box2_state_refund: '1250.00',
				box3_tax_year: '2024'
			}
		});

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		expect(container.textContent).toContain('State refund (2024): $1,250.00');
		expect(container.textContent).not.toContain('Unemployment: $0.00');

		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
		const box3Input = (await screen.findByLabelText(
			'Box 3 tax year for Box 2 refund'
		)) as HTMLInputElement;
		expect(box3Input.value).toBe('2024');

		// Entering current or future tax year shows a gentle prior-year warning.
		await fireEvent.change(box3Input, { target: { value: '2025' } });
		expect(
			await screen.findByText(/Enter a 4-digit prior tax year before 2025/i)
		).toBeTruthy();

		// Restoring valid prior year clears warning and persists cleanly.
		await fireEvent.change(box3Input, { target: { value: '2023' } });
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs[0].data.box3_tax_year).toBe('2023');
		});
		expect(screen.queryByText(/Enter a 4-digit prior tax year before 2025/i)).toBeNull();
	});

	it('displays US Treasury / Tax-exempt 1099-INT summaries and No amounts entered for blank 1099-R forms', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: '1099-int',
			data: {
				payer_name: 'Synthetic Treasury Direct',
				box1_interest: '0.00',
				box3_us_savings: '1420.50'
			}
		});
		await appState.addDocument({
			kind: '1099-r',
			data: {
				payer_name: 'Retirement Plan Custodian',
				box1_gross: '0.00'
			}
		});

		const { container } = render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (2)' });
		expect(container.textContent).toContain('US Treasury: $1,420.50');
		expect(container.textContent).not.toContain('Interest: $0.00');
		expect(container.textContent).toContain('No amounts entered');
		expect(container.textContent).not.toContain('Gross: $0.00');
	});

	it('exposes Form 1098 Boxes 3, 4, 7, 9, 10, 11, transferred banner, and Schedule A link', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.activeDocumentsSection = 'deductions';
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};

		await appState.addDocument({
			kind: '1098',
			data: {
				payer_name: 'Harbor Mortgage Servicing',
				box1_mortgage_interest: '7500.00',
				box2_mortgage_principal: '628000.00',
				box3_origination_date: '2020-07-01'
			}
		});
		await appState.addDocument({
			kind: '1098',
			data: {
				payer_name: 'Summit Home Lending',
				box1_mortgage_interest: '10200.00',
				box2_mortgage_principal: '621000.00',
				box3_origination_date: '2020-07-01',
				box11_acquisition_date: '2025-06-01'
			}
		});

		const openTopicSpy = vi.spyOn(appState, 'openGuidedTopic').mockImplementation(() => {});
		const { container } = render(DocumentsView);
		await screen.findByText(/Added Deduction/i);
		expect(container.textContent).toContain('Transferred');

		// Open the second Form 1098 editor
		const editButtons = screen.getAllByRole('button', { name: 'Edit' });
		await fireEvent.click(editButtons[1]);

		await screen.findByLabelText('Mortgage origination date (Box 3)');
		expect(screen.getByLabelText('Mortgage acquisition date (Box 11)')).toBeTruthy();
		expect(screen.getByLabelText('Number of properties securing mortgage (Box 9)')).toBeTruthy();
		expect(screen.getByLabelText('Other information (Box 10)')).toBeTruthy();
		expect(screen.getByRole('note').textContent).toContain('Transferred mortgage note:');

		await fireEvent.click(
			screen.getByRole('button', { name: /Review mortgage balance & refinance points in Schedule A/i })
		);
		expect(openTopicSpy).toHaveBeenCalledWith('deductions', 'itemized_home');
		openTopicSpy.mockRestore();
	});
});

describe('DocumentsView Form 1099-R Backdoor Roth IRA (Form 8606)', () => {
	it('shows Converted to a Roth IRA immediately, auto-checks IRA/SEP/SIMPLE, and renders owner-scoped Form 8606 fields with Set $0 buttons', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		await appState.setFact('us.filing_status', 'mfj');
		await appState.setFact('id.taxpayer.name.first', 'Alex');
		await appState.setFact('id.spouse.name.first', 'Jordan');

		const setFactSpy = vi.spyOn(appState, 'setFact');

		await appState.addDocument({
			kind: '1099-r',
			owner: 'spouse',
			data: {
				payer_name: 'Vanguard',
				box1_gross: '7000.00',
				box2a_taxable: '7000.00',
				box7_code: '2',
				box7_ira_sep_simple: 'false'
			}
		});

		render(DocumentsView);
		await screen.findByText(/Added Income Documents/i);
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		// Checkbox is visible immediately even before IRA / SEP / SIMPLE is checked.
		const iraCb = await screen.findByRole('checkbox', { name: 'IRA / SEP / SIMPLE box checked' });
		const convCb = screen.getByRole('checkbox', { name: 'Converted to a Roth IRA (Form 8606)' });
		expect((iraCb as HTMLInputElement).checked).toBe(false);
		expect((convCb as HTMLInputElement).checked).toBe(false);

		// Checking Converted to a Roth IRA auto-checks IRA / SEP / SIMPLE and shows spouse-scoped Form 8606 section.
		await fireEvent.click(convCb);
		await waitFor(() => {
			expect((iraCb as HTMLInputElement).checked).toBe(true);
			expect(screen.getByTestId('form-1099r-f8606-section')).toBeTruthy();
		});

		const section = screen.getByTestId('form-1099r-f8606-section');
		expect(section.textContent).toContain('Backdoor Roth IRA (Form 8606) — Jordan (Spouse)');
		expect(section.textContent).not.toContain('Alex (You)');

		// Set $0 buttons write explicit '0.00' to spouse's Form 8606 basis and Dec 31 balance facts.
		const setZeroBtns = screen.getAllByRole('button', { name: 'Set $0' });
		expect(setZeroBtns).toHaveLength(2);
		await fireEvent.click(setZeroBtns[0]);
		await fireEvent.click(setZeroBtns[1]);

		await waitFor(() => {
			expect(setFactSpy).toHaveBeenCalledWith('us.ira.spouse.prior_basis', '0.00');
			expect(setFactSpy).toHaveBeenCalledWith('us.ira.spouse.year_end_value', '0.00');
		});
	});

	it('renders Form 5498-SA Box 6 and Form 1099-SA Box 5 Account type selectors defaulting to HSA', async () => {
		const updateSpy = vi.spyOn(appState, 'updateDocument');
		appState.activeDocumentsSection = 'deductions';
		await appState.addDocument({
			kind: '5498-sa',
			owner: 'taxpayer',
			data: {
				payer_name: 'Synthetic HSA Custodian',
				box2_hsa_contributions: '4300.00',
				box5_fmv: '12500.00',
				box6_hsa: 'true'
			}
		});
		await appState.addDocument({
			kind: '1099-sa',
			owner: 'taxpayer',
			data: {
				payer_name: 'Synthetic HSA Custodian',
				box1_hsa_distribution: '500.00',
				box5_hsa: 'true'
			}
		});

		render(DocumentsView);
		const row5498 = (await screen.findByText('5498-SA')).closest('.added-doc-card') as HTMLElement | null;
		expect(row5498).toBeTruthy();
		await fireEvent.click(within(row5498!).getByRole('button', { name: 'Edit' }));
		const box6Select = (await screen.findByLabelText(/Box 6 Account type/i)) as HTMLSelectElement;
		expect(box6Select.value).toBe('hsa');
		await fireEvent.change(box6Select, { target: { value: 'archer_msa' } });
		await waitFor(() => {
			expect(updateSpy).toHaveBeenCalled();
		});
		const callArg = updateSpy.mock.calls.at(-1)?.[0] as { data: Record<string, string> };
		expect(callArg.data.box6_archer_msa).toBe('true');
		expect(callArg.data.box6_hsa).toBe('false');
	});

	it('shows Form 1099-R QCD checkbox and conditional QCD amount input when IRA/SEP/SIMPLE is checked', async () => {
		const updateSpy = vi.spyOn(appState, 'updateDocument');
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.activeDocumentsSection = 'income';
		await appState.addDocument({
			kind: '1099-r',
			owner: 'taxpayer',
			data: {
				payer_name: 'Synthetic IRA Custodian',
				box1_gross_dist: '20000.00',
				box2a_taxable_amount: '20000.00',
				box7_code: '7',
				box7_ira_sep_simple: 'true'
			}
		});

		render(DocumentsView);
		await screen.findByText(/Added Income Documents/i);
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		const qcdCb = await screen.findByRole('checkbox', {
			name: 'Qualified charitable distribution (QCD)'
		});
		expect((qcdCb as HTMLInputElement).checked).toBe(false);
		expect(screen.queryByLabelText(/QCD amount transferred to charity/i)).toBeNull();

		await fireEvent.click(qcdCb);
		const qcdInput = await screen.findByLabelText(/QCD amount transferred to charity/i);
		await fireEvent.input(qcdInput, { target: { value: '8000.00' } });
		await fireEvent.blur(qcdInput);

		await waitFor(() => {
			expect(updateSpy).toHaveBeenCalled();
			const last = updateSpy.mock.calls.at(-1)?.[0] as { data: Record<string, string> };
			expect(last.data.has_qcd).toBe('true');
			expect(last.data.qcd_amount).toBe('8000.00');
		});
	});
});

describe('DocumentsView consolidated brokerage 1099 import & 1099-MISC boxes', () => {
	it('opens a dedicated Consolidated Brokerage 1099 page and imports all 4 form types in one pass', async () => {
		const engine = new MockEngine();
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.activeDocumentsSection = 'income';
		render(DocumentsView);

		const openBtn = await screen.findByRole('button', { name: '+ Import Consolidated 1099' });
		await fireEvent.click(openBtn);

		// Dedicated page hides overview header and puts Back button at the top.
		expect(screen.queryByRole('heading', { name: 'Income Documents' })).toBeNull();
		expect(screen.getByRole('region', { name: 'Consolidated Brokerage 1099 Import' })).toBeTruthy();
		expect(screen.getByRole('button', { name: 'Back to Income Documents' })).toBeTruthy();

		// Paste a consolidated 4-form draft and Save.
		const pasteBox = screen.getByLabelText(/Paste AI Tax Summary JSON Directly/i);
		await fireEvent.input(pasteBox, {
			target: {
				value: JSON.stringify({
					schema_version: 1,
					tax_year: appState.taxYear,
					source_provider: 'free:chatgpt',
					documents: [
						{ kind: '1099-int', owner: 'taxpayer', boxes: { '1': '112.50' } },
						{ kind: '1099-div', owner: 'taxpayer', boxes: { '1a': '240.00', '1b': '180.00' } },
						{ kind: '1099-b', owner: 'taxpayer', boxes: { '1d': '1000.00', '1e': '800.00', '2': 'long', '12': 'true' } },
						{ kind: '1099-misc', owner: 'taxpayer', boxes: { '8': '18.40' } }
					],
					facts: {}
				})
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Review Pasted Draft' }));
		expect(
			await screen.findByText(/Extracted 4 forms \(1099-INT, 1099-DIV, 1099-B, 1099-MISC\)/i)
		).toBeTruthy();

		await fireEvent.click(screen.getByRole('button', { name: 'Save' }));

		// Returns to the Income Documents list with a multi-form summary notice.
		await waitFor(() =>
			expect(screen.getByRole('heading', { name: 'Added Income Documents (4)' })).toBeTruthy()
		);
		expect(
			screen.getByText(/Imported 4 documents \(1099-INT, 1099-DIV, 1099-B, 1099-MISC\)/i)
		).toBeTruthy();
	});

	it('defaults consolidated extraction slide switch ON for 1099-DIV import and toggles to single-form prompt when OFF', async () => {
		const engine = new MockEngine();
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.activeDocumentsSection = 'income';
		render(DocumentsView);

		await fireEvent.click(await screen.findByRole('button', { name: '+ Add 1099-DIV' }));
		await fireEvent.click(await screen.findByRole('tab', { name: /Import with AI \/ File/i }));

		const toggle = (await screen.findByRole('switch', {
			name: /Extract all nonzero forms if this is a consolidated 1099/i
		})) as HTMLInputElement;
		expect(toggle.checked).toBe(true);

		await fireEvent.click(screen.getByRole('button', { name: 'Build Copy/Paste AI Prompt' }));
		const promptArea = (await screen.findByLabelText('Generated AI intake prompt')) as HTMLTextAreaElement;
		expect(promptArea.value).toContain('Extract EVERY form section with nonzero activity');

		await fireEvent.click(toggle);
		expect(toggle.checked).toBe(false);
		await fireEvent.click(screen.getByRole('button', { name: 'Build Copy/Paste AI Prompt' }));
		await waitFor(() =>
			expect(
				(screen.getByLabelText('Generated AI intake prompt') as HTMLTextAreaElement).value
			).toContain('Extract ONLY the Form 1099-DIV document boxes')
		);
	});

	it('renders and summarizes Form 1099-MISC Box 8 substitute payments and Box 16 state withheld', async () => {
		const engine = new MockEngine();
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.activeDocumentsSection = 'income';
		await appState.addDocument({
			kind: '1099-misc',
			owner: 'taxpayer',
			data: {
				payer_name: 'Synthetic Broker',
				box8_substitute_payments: '18.40',
				box16_state_withholding: '2.00'
			}
		});

		render(DocumentsView);
		await waitFor(() =>
			expect(screen.getByText(/Substitute payments: \$18\.40 · State withheld: \$2\.00/)).toBeTruthy()
		);
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));
		expect(await screen.findByText('Substitute payments in lieu of dividends or interest')).toBeTruthy();
		expect(screen.getByText('State income tax withheld')).toBeTruthy();
	});

	it('supports multi-line Form 1099-B entry mode, Save & add another line, and IRS Exception 2 warning', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		for (const doc of await engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.isMock = false;
		appState.activeDocumentsSection = 'income';

		await appState.addDocument({
			kind: '1099-b',
			owner: 'spouse',
			data: {
				payer_name: 'Synthetic Equity Broker',
				entry_mode: 'individual',
				box1d_proceeds: '15000.00',
				correct_basis: '12000.00',
				box5_noncovered: 'true',
				box12_basis_reported: 'false'
			}
		});

		render(DocumentsView);
		await screen.findByRole('heading', { name: 'Added Income Documents (1)' });
		await fireEvent.click(screen.getByRole('button', { name: 'Edit' }));

		// Noncovered 1099-B missing 1a/1b/1c shows Exception 2 warning immediately.
		expect(await screen.findByTestId('form-1099b-exception2-warning')).toBeTruthy();

		const box1a = screen.getByLabelText('Box 1a Description of property') as HTMLInputElement;
		const box1b = screen.getByLabelText('Box 1b Date acquired') as HTMLInputElement;
		const box1c = screen.getByLabelText('Box 1c Date sold or disposed') as HTMLInputElement;

		await fireEvent.change(box1a, { target: { value: '100 sh AAPL' } });
		await fireEvent.change(box1b, { target: { value: '2024-03-15' } });
		await fireEvent.change(box1c, { target: { value: '2025-08-20' } });

		await waitFor(() => {
			expect(screen.queryByTestId('form-1099b-exception2-warning')).toBeNull();
		});

		// Switching to Category summary brings back the Exception 2 warning.
		await fireEvent.click(screen.getByRole('radio', { name: /Category summary/i }));
		expect(await screen.findByTestId('form-1099b-exception2-warning')).toBeTruthy();

		// Switching back restores individual inputs.
		await fireEvent.click(
			screen.getByRole('button', { name: 'Switch to Individual transaction' })
		);
		expect(await screen.findByLabelText('Box 1a Description of property')).toBeTruthy();

		// Save & add another 1099-B line opens the modal dialog and appends a second line to the SAME 1099-B document.
		const addAnotherBtn = screen.getByTestId('btn-save-add-another-1099b');
		expect(addAnotherBtn.getAttribute('aria-haspopup')).toBe('dialog');
		await fireEvent.click(addAnotherBtn);
		const lineDialog = await screen.findByTestId('form-1099b-line-dialog');
		const line1a = within(lineDialog).getByLabelText('Box 1a Description of property') as HTMLInputElement;
		await fireEvent.input(line1a, { target: { value: '50 sh MSFT' } });
		await fireEvent.click(within(lineDialog).getByTestId('form-1099b-line-save'));
		await waitFor(async () => {
			const docs = await engine.getDocuments();
			expect(docs).toHaveLength(1);
			expect(docs[0].owner).toBe('spouse');
			expect(docs[0].data.payer_name).toBe('Synthetic Equity Broker');
			expect(docs[0].data['lines.0.1a']).toBe('100 sh AAPL');
			expect(docs[0].data['lines.1.1a']).toBe('50 sh MSFT');
			expect(docs[0].data['lines.1.entry_mode']).toBe('individual');
			expect(docs[0].data['lines.1.5']).toBe('true');
		});
		expect(await screen.findByTestId('form-1099b-lines-list')).toBeTruthy();
	});

	it('defaults Extract individual 1099-B transactions switch ON and updates prompt when toggled', async () => {
		const engine = new MockEngine();
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.activeDocumentsSection = 'income';
		render(DocumentsView);

		await fireEvent.click(await screen.findByRole('button', { name: '+ Add 1099-B' }));
		await fireEvent.click(await screen.findByRole('tab', { name: /Import with AI \/ File/i }));

		const detailToggle = (await screen.findByRole('switch', {
			name: /Extract individual 1099-B transactions/i
		})) as HTMLInputElement;
		expect(detailToggle.checked).toBe(true);

		await fireEvent.click(screen.getByRole('button', { name: 'Build Copy/Paste AI Prompt' }));
		const promptArea = (await screen.findByLabelText('Generated AI intake prompt')) as HTMLTextAreaElement;
		expect(promptArea.value).toContain('"entry_mode": "individual"');

		await fireEvent.click(detailToggle);
		expect(detailToggle.checked).toBe(false);
		await fireEvent.click(screen.getByRole('button', { name: 'Build Copy/Paste AI Prompt' }));
		await waitFor(() =>
			expect(
				(screen.getByLabelText('Generated AI intake prompt') as HTMLTextAreaElement).value
			).toContain('"entry_mode": "summary"')
		);
	});
});
