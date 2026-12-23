import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { cleanup, render } from '@testing-library/svelte';
import InspectorPane from './InspectorPane.svelte';
import { appState } from '../engine/state.svelte';
import { MockEngine } from '../engine/mock';

beforeEach(() => {
	appState.engine = new MockEngine();
	appState.isMock = false;
	appState.hasReturn = true;
	appState.viewportWide = true;
	appState.inspectorOpen = true;
	appState.explainLineId = null;
	appState.explainHistory = [];
	appState.diagnostics = [];
	appState.activeScreen = 'interview';
	appState.summary = {
		jurisdictions: [
			{
				id: 'us',
				label: 'Federal',
				agi: '614869.00',
				total_tax: '146734.00',
				refund_or_owed: '+16243.00'
			},
			{
				id: 'ca',
				label: 'California',
				agi: '623305.00',
				total_tax: '49783.00',
				refund_or_owed: '-1250.00'
			},
			{
				id: 'ny',
				label: 'New York',
				agi: '50000.00',
				total_tax: '0.00',
				refund_or_owed: '0.00'
			}
		]
	};
});

afterEach(() => {
	cleanup();
});

describe('InspectorPane Live Return Ledger', () => {
	it('renders Refund/Owed/Balanced as colored plain metric rows after Total Tax without pill badges', () => {
		const { container } = render(InspectorPane);

		expect(container.querySelector('.ledger-pill')).toBeNull();

		const cards = Array.from(container.querySelectorAll('.ledger-card'));
		expect(cards).toHaveLength(3);

		const usRows = Array.from(cards[0].querySelectorAll('.metric-row'));
		expect(usRows.map((row) => row.querySelector('span')?.textContent?.trim())).toEqual([
			'AGI',
			'Total Tax',
			'Refund'
		]);
		expect(usRows[2].textContent).toContain('$16,243.00');
		expect(usRows[2].classList.contains('is-refund')).toBe(true);
		expect(usRows[2].classList.contains('is-owed')).toBe(false);

		const caRows = Array.from(cards[1].querySelectorAll('.metric-row'));
		expect(caRows.map((row) => row.querySelector('span')?.textContent?.trim())).toEqual([
			'AGI',
			'Total Tax',
			'Owed'
		]);
		expect(caRows[2].textContent).toContain('$1,250.00');
		expect(caRows[2].classList.contains('is-owed')).toBe(true);

		const nyRows = Array.from(cards[2].querySelectorAll('.metric-row'));
		expect(nyRows.map((row) => row.querySelector('span')?.textContent?.trim())).toEqual([
			'AGI',
			'Total Tax',
			'Balanced'
		]);
		expect(nyRows[2].textContent).toContain('$0.00');
		expect(nyRows[2].classList.contains('is-refund')).toBe(false);
		expect(nyRows[2].classList.contains('is-owed')).toBe(false);
	});
});
