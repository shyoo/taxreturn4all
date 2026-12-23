// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appState } from '../engine/state.svelte';
import type { FormView, StateFormMeta } from '../engine/types';
import FormsView from './FormsView.svelte';

const MOCK_FORMS: StateFormMeta[] = [
	{ id: 'us.f1040', label: 'Form 1040' },
	{ id: 'us.sch1', label: 'Schedule 1' },
	{ id: 'us.scha', label: 'Schedule A' },
	{ id: 'ca.f540', label: 'CA Form 540' },
	{ id: 'ca.schca', label: 'CA Schedule CA' }
];

const MOCK_VIEWS: Record<string, FormView> = {
	'us.f1040': {
		form: 'us.f1040',
		title: 'Form 1040 — U.S. Individual Income Tax Return',
		lines: [
			{ id: 'us.f1040.l1a', label: 'Wages', value: '100000.00', computed: true },
			{ id: 'us.f1040.l11b', label: 'Adjusted gross income', value: '100000.00', computed: true }
		]
	},
	'us.sch1': {
		form: 'us.sch1',
		title: 'Schedule 1 — Additional Income and Adjustments',
		lines: [{ id: 'us.sch1.l10', label: 'Total additional income', value: '0.00', computed: true }]
	},
	'us.scha': {
		form: 'us.scha',
		title: 'Schedule A — Itemized Deductions',
		lines: [{ id: 'us.scha.l17', label: 'Total itemized deductions', value: '15000.00', computed: true }]
	},
	'ca.f540': {
		form: 'ca.f540',
		title: 'California Form 540 — Resident Income Tax Return',
		lines: [{ id: 'ca.f540.l13', label: 'Federal AGI', value: '100000.00', computed: true }]
	},
	'ca.schca': {
		form: 'ca.schca',
		title: 'Schedule CA (540) — California Adjustments',
		lines: [{ id: 'ca.schca.l1a.a', label: 'Wages (Col A)', value: '100000.00', computed: true }]
	}
};

describe('FormsView column-strip list view', () => {
	beforeEach(() => {
		appState.hasReturn = true;
		appState.activeForm = 'us.f1040';
		appState.summary = {
			jurisdictions: [
				{ id: 'us', label: 'Federal', agi: '100000.00', total_tax: '15000.00', refund_or_owed: '+0.00' },
				{ id: 'ca', label: 'California', agi: '100000.00', total_tax: '5000.00', refund_or_owed: '+0.00' }
			]
		};
		vi.spyOn(appState.engine, 'listForms').mockResolvedValue(MOCK_FORMS);
		vi.spyOn(appState.engine, 'getForm').mockImplementation(
			async ({ form }) => MOCK_VIEWS[form] ?? MOCK_VIEWS['us.f1040']
		);
		vi.spyOn(appState, 'closeExplain').mockImplementation(() => {});
	});

	afterEach(() => {
		cleanup();
		vi.restoreAllMocks();
	});

	it('renders a vertical jurisdiction-grouped tablist without nested main landmarks', async () => {
		const { container } = render(FormsView);

		const tablist = await screen.findByRole('tablist', { name: 'Tax forms by jurisdiction' });
		expect(tablist.getAttribute('aria-orientation')).toBe('vertical');
		expect(container.querySelector('main')).toBeNull();
		expect(container.querySelector('section.forms-content')).not.toBeNull();

		expect(
			await screen.findByRole('tab', {
				name: 'Form 1040 (U.S. Individual Income Tax Return)'
			})
		).toBeTruthy();
		expect(
			screen.getByRole('tab', { name: 'California Form 540 (Resident Return)' })
		).toBeTruthy();
		expect(screen.getByRole('tab', { name: 'CA Schedule CA (540)' })).toBeTruthy();
	});

	it('switches active form on click and updates aria-selected and rendered lines', async () => {
		render(FormsView);

		const caSchCa = await screen.findByRole('tab', { name: 'CA Schedule CA (540)' });
		await fireEvent.click(caSchCa);

		await waitFor(() => {
			expect(appState.activeForm).toBe('ca.schca');
			expect(caSchCa.getAttribute('aria-selected')).toBe('true');
			expect(screen.getByText('Schedule CA (540) — California Adjustments')).toBeTruthy();
			expect(screen.getByText('ca.schca.l1a.a')).toBeTruthy();
		});
	});

	it('filters forms by name or jurisdiction and supports Clear filter on empty state', async () => {
		render(FormsView);
		await screen.findByRole('tab', {
			name: 'Form 1040 (U.S. Individual Income Tax Return)'
		});

		const filterInput = screen.getByRole('searchbox', { name: 'Filter tax forms' });
		await fireEvent.input(filterInput, { target: { value: 'Schedule' } });

		expect(
			screen.queryByRole('tab', { name: 'Form 1040 (U.S. Individual Income Tax Return)' })
		).toBeNull();
		expect(screen.getByRole('tab', { name: 'Schedule 1' })).toBeTruthy();
		expect(
			screen.getByRole('tab', { name: 'Schedule A (Itemized Deductions)' })
		).toBeTruthy();
		expect(screen.getByRole('tab', { name: 'CA Schedule CA (540)' })).toBeTruthy();

		await fireEvent.input(filterInput, { target: { value: 'zzzz-no-match' } });
		expect(screen.getByText('No matching forms')).toBeTruthy();

		await fireEvent.click(screen.getByRole('button', { name: 'Clear filter' }));
		expect(
			await screen.findByRole('tab', {
				name: 'Form 1040 (U.S. Individual Income Tax Return)'
			})
		).toBeTruthy();
	});

	it('supports ArrowDown and ArrowUp keyboard navigation across vertical form tabs', async () => {
		render(FormsView);

		const firstTab = await screen.findByRole('tab', {
			name: 'Form 1040 (U.S. Individual Income Tax Return)'
		});
		const secondTab = screen.getByRole('tab', { name: 'Schedule 1' });

		firstTab.focus();
		await fireEvent.keyDown(firstTab, { key: 'ArrowDown' });

		await waitFor(() => {
			expect(document.activeElement).toBe(secondTab);
			expect(appState.activeForm).toBe('us.sch1');
		});

		await fireEvent.keyDown(secondTab, { key: 'ArrowUp' });

		await waitFor(() => {
			expect(document.activeElement).toBe(firstTab);
			expect(appState.activeForm).toBe('us.f1040');
		});
	});
});
