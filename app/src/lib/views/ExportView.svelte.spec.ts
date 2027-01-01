import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it } from 'vitest';
import { MockEngine } from '../engine/mock';
import { appState } from '../engine/state.svelte';
import ExportView from './ExportView.svelte';

describe('ExportView IRS Exception 2 warning', () => {
	afterEach(() => {
		cleanup();
	});

	it('shows Exception 2 warning when summarized non-direct Form 1099-B entries exist', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};
		appState.diagnostics = [];

		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Synthetic Broker',
				entry_mode: 'summary',
				box1d_proceeds: '10000.00',
				correct_basis: '8000.00',
				box5_noncovered: 'true',
				box12_basis_reported: 'false'
			}
		});

		render(ExportView);
		const banner = await screen.findByTestId('export-1099b-exception2-warning');
		expect(banner.textContent).toContain('Exception 2');
		expect(banner.textContent).toContain('Code M');
		expect(screen.getByText(/Attach original broker Form 1099-B/i)).toBeTruthy();
	});

	it('hides Exception 2 warning when all 1099-B entries are complete individual or covered direct', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};
		appState.diagnostics = [];

		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Synthetic Broker',
				entry_mode: 'individual',
				box1a_description: '100 sh AAPL',
				box1b_date_acquired: '2024-03-15',
				box1c_date_sold: '2025-08-20',
				box1d_proceeds: '10000.00',
				correct_basis: '8000.00',
				box5_noncovered: 'true',
				box12_basis_reported: 'false'
			}
		});
		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Synthetic Broker',
				entry_mode: 'summary',
				box1d_proceeds: '5000.00',
				box1e_basis: '4000.00',
				box12_basis_reported: 'true'
			}
		});

		render(ExportView);
		await waitFor(() =>
			expect(screen.getByRole('heading', { name: /Export Filled Tax Forms/i })).toBeTruthy()
		);
		expect(screen.getByTestId('export-verification-notice').textContent).toMatch(
			/not recommended for filing/i
		);
		expect(screen.queryByTestId('export-1099b-exception2-warning')).toBeNull();
	});

	it('shows Exception 2 warning when a multi-line 1099-B has at least one summarized non-direct line', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		for (const doc of engine.getDocuments()) {
			await engine.removeDocument({ doc_id: doc.id });
		}
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [{ id: 'us', label: 'Federal', refund_or_owed: '0.00', total_tax: '0.00' }]
		};
		appState.diagnostics = [];

		await appState.addDocument({
			kind: '1099-b',
			data: {
				payer_name: 'Synthetic Multi Broker',
				'lines.0.entry_mode': 'individual',
				'lines.0.1a': '50 sh AAPL',
				'lines.0.1b': '2024-01-10',
				'lines.0.1c': '2025-05-10',
				'lines.0.1d': '9000.00',
				'lines.0.1e': '7000.00',
				'lines.0.12': 'true',
				'lines.1.entry_mode': 'summary',
				'lines.1.1d': '12000.00',
				'lines.1.correct_basis': '10000.00',
				'lines.1.5': 'true',
				'lines.1.12': 'false'
			}
		});

		render(ExportView);
		const banner = await screen.findByTestId('export-1099b-exception2-warning');
		expect(banner.textContent).toContain('Exception 2');
	});
});

describe('ExportView Reference Mailing Checklist', () => {
	afterEach(() => {
		cleanup();
	});

	it('starts collapsed and expands to render interactive checklist and update counter', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [
				{ id: 'us', label: 'Federal', refund_or_owed: '1250.00', total_tax: '5000.00' },
				{ id: 'ca', label: 'California', refund_or_owed: '320.00', total_tax: '1500.00' }
			]
		};
		appState.diagnostics = [];

		render(ExportView);
		const progress = await screen.findByTestId('mailing-checklist-progress');
		expect(progress.textContent?.trim()).toBe('0 of 6 completed');
		const details = progress.closest('details') as HTMLDetailsElement;
		expect(details).toBeTruthy();
		expect(details.open).toBe(false);

		const summary = details.querySelector('summary')!;
		await fireEvent.click(summary);
		await waitFor(() => expect(details.open).toBe(true));

		const signCheckbox = screen.getByRole('checkbox', { name: /Sign and date in ink/i });
		const ddCheckbox = screen.getByRole('checkbox', {
			name: /Write bank routing & account numbers/i
		});
		const ipPinCheckbox = screen.getByRole('checkbox', {
			name: /Identity Protection PIN \(IP PIN\)/i
		});
		const attachCheckbox = screen.getByRole('checkbox', {
			name: /Attach required forms & statements/i
		});
		const paymentCheckbox = screen.getByRole('checkbox', { name: /No payment check needed/i });
		const addrCheckbox = screen.getByRole('checkbox', { name: /Verify mailing address/i });

		expect(signCheckbox.closest('label')?.textContent).toContain('Form 1040, Page 2');
		expect(signCheckbox.closest('label')?.textContent).toContain('Form 540, Side 6');
		expect(ddCheckbox.closest('label')?.textContent).toContain('Lines 35b–35d');
		expect(ddCheckbox.closest('label')?.textContent).toContain('Line 116');
		expect(ipPinCheckbox.closest('label')?.textContent).toContain('2024 Form 1040, Line 11');
		expect(attachCheckbox).toBeTruthy();
		expect(paymentCheckbox).toBeTruthy();
		expect(addrCheckbox).toBeTruthy();

		await fireEvent.click(signCheckbox);
		await fireEvent.click(ddCheckbox);
		await waitFor(() => expect(progress.textContent?.trim()).toBe('2 of 6 completed'));
	});

	it('hides direct deposit checkbox when no refund is due', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: [] });
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [
				{ id: 'us', label: 'Federal', refund_or_owed: '-400.00', total_tax: '5400.00' }
			]
		};
		appState.diagnostics = [];

		render(ExportView);
		const progress = await screen.findByTestId('mailing-checklist-progress');
		expect(progress.textContent?.trim()).toBe('0 of 5 completed');
		const details = progress.closest('details') as HTMLDetailsElement;
		expect(details.open).toBe(false);
		await fireEvent.click(details.querySelector('summary')!);
		await waitFor(() => expect(details.open).toBe(true));
		expect(
			screen.queryByRole('checkbox', { name: /Write bank routing & account numbers/i })
		).toBeNull();
		expect(screen.getByRole('checkbox', { name: /Sign and date in ink/i })).toBeTruthy();
		expect(
			screen.getByRole('checkbox', { name: /Identity Protection PIN \(IP PIN\)/i })
		).toBeTruthy();
		expect(screen.getByRole('checkbox', { name: /Enclose federal payment/i })).toBeTruthy();
		expect(screen.getByRole('checkbox', { name: /Verify mailing address/i })).toBeTruthy();
	});

	it('renders every form returned by engine.listExportForms including sheet/copy counts', async () => {
		const engine = new MockEngine();
		await engine.newReturn({ tax_year: 2025, states: ['ca'] });
		engine.listExportForms = async () => [
			{
				jurisdiction: 'us',
				form: 'f1040',
				code: 'Form 1040 (2025)',
				name: 'U.S. Individual Income Tax Return',
				copies: 1
			},
			{
				jurisdiction: 'us',
				form: 'schb',
				code: 'Schedule B (Form 1040)',
				name: 'Interest and Ordinary Dividends',
				copies: 1
			},
			{
				jurisdiction: 'us',
				form: 'f8949',
				code: 'Form 8949 (2025)',
				name: 'Sales and Other Dispositions of Capital Assets',
				copies: 3
			},
			{
				jurisdiction: 'us',
				form: 'f8889',
				code: 'Form 8889 (2025)',
				name: 'Health Savings Accounts (HSAs)',
				copies: 2
			},
			{
				jurisdiction: 'ca',
				form: 'f540',
				code: 'California Form 540 (2025)',
				name: 'California Resident Income Tax Return',
				copies: 1
			},
			{
				jurisdiction: 'ca',
				form: 'schca',
				code: 'CA Schedule CA (540) (2025)',
				name: 'California Adjustments — Residents',
				copies: 1
			}
		];
		appState.engine = engine;
		appState.taxYear = 2025;
		appState.hasReturn = true;
		appState.summary = {
			jurisdictions: [
				{ id: 'us', label: 'Federal', refund_or_owed: '500.00', total_tax: '10000.00' },
				{ id: 'ca', label: 'California', refund_or_owed: '100.00', total_tax: '3000.00' }
			]
		};
		appState.diagnostics = [];

		render(ExportView);
		const count = await screen.findByTestId('included-forms-count');
		await waitFor(() => expect(count.textContent?.trim()).toBe('(6)'));
		const list = screen.getByTestId('included-forms-list');
		expect(list.textContent).toContain('Form 1040 (2025)');
		expect(list.textContent).toContain('Schedule B (Form 1040)');
		expect(list.textContent).toContain('3 sheets');
		expect(list.textContent).toContain('2 copies');
		expect(list.textContent).toContain('CA Schedule CA (540) (2025)');
	});
});
