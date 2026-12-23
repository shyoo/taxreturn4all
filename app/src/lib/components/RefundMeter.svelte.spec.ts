import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { appState } from '../engine/state.svelte';
import RefundMeter from './RefundMeter.svelte';

describe('RefundMeter', () => {
	afterEach(() => {
		cleanup();
	});

	beforeEach(() => {
		appState.summary = {
			jurisdictions: [
				{
					id: 'us',
					label: 'Federal',
					agi: '0.00',
					total_tax: '0.00',
					refund_or_owed: '+0.00'
				},
				{
					id: 'ca',
					label: 'California',
					agi: '85000.00',
					total_tax: '4200.00',
					refund_or_owed: '+350.00'
				},
				{
					id: 'ny',
					label: 'New York',
					agi: '85000.00',
					total_tax: '4100.00',
					refund_or_owed: '-125.00'
				}
			]
		};
	});

	it('renders Federal instead of US while keeping uppercase state codes', () => {
		const { container } = render(RefundMeter);
		const fedFlag = container.querySelector('.meter-badge.fed .badge-flag');
		expect(fedFlag?.textContent?.trim()).toBe('Federal');
		expect(
			screen.getByRole('button', { name: 'Federal Enter income (Form 1040)' })
		).toBeTruthy();

		const caFlag = container.querySelector('.meter-badge.ca .badge-flag');
		const nyFlag = container.querySelector('.meter-badge.ny .badge-flag');
		expect(caFlag?.textContent?.trim()).toBe('CA');
		expect(nyFlag?.textContent?.trim()).toBe('NY');
	});

	it('uses Federal Refund and Federal Owed accessible labels for Form 1040', () => {
		appState.summary = {
			jurisdictions: [
				{
					id: 'us',
					label: 'Federal',
					agi: '85000.00',
					total_tax: '9000.00',
					refund_or_owed: '+1465.00'
				}
			]
		};
		const { unmount } = render(RefundMeter);
		expect(
			screen.getByRole('button', { name: 'Federal Refund: $1,465.00 (Form 1040)' })
		).toBeTruthy();
		unmount();

		appState.summary = {
			jurisdictions: [
				{
					id: 'us',
					label: 'Federal',
					agi: '85000.00',
					total_tax: '9055.00',
					refund_or_owed: '-9055.00'
				}
			]
		};
		render(RefundMeter);
		expect(
			screen.getByRole('button', { name: 'Federal Owed: $9,055.00 (Form 1040)' })
		).toBeTruthy();
	});
});
