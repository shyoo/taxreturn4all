import { cleanup, render, screen, waitFor } from '@testing-library/svelte';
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
			expect(screen.getByRole('heading', { name: /Export Official Filing Package/i })).toBeTruthy()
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
