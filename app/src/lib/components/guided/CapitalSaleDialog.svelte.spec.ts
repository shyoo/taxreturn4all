import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import CapitalSaleDialog from './CapitalSaleDialog.svelte';

afterEach(() => {
	cleanup();
});

describe('CapitalSaleDialog needs-fix highlighting', () => {
	it('highlights blank Cost basis in red, shows fix banner, auto-focuses basis, and clears when filled', async () => {
		const onsave = vi.fn();
		const onclose = vi.fn();

		render(CapitalSaleDialog, {
			props: {
				mode: 'edit',
				initial: {
					description: '0.1 ETH',
					digital_asset: 'true',
					asset_class: 'crypto',
					term: 'short',
					proceeds: '500.00',
					basis: '',
					records_complete: 'true',
					wash_sale_reviewed: 'true'
				},
				onsave,
				onclose
			}
		});

		const banner = screen.getByTestId('capital-sale-fix-banner');
		expect(banner.textContent).toContain('Cost basis');

		const basisInput = screen.getByLabelText('Crypto or capital sale cost basis') as HTMLInputElement;
		expect(basisInput.getAttribute('aria-invalid')).toBe('true');
		expect(basisInput.closest('.t4a-field-attention')).not.toBeNull();
		expect(screen.getByText(/blank is never treated as \$0/i)).toBeTruthy();

		const proceedsInput = screen.getByLabelText('Crypto or capital sale proceeds') as HTMLInputElement;
		expect(proceedsInput.getAttribute('aria-invalid')).toBeNull();
		expect(proceedsInput.closest('.t4a-field-attention')).toBeNull();

		await waitFor(() => expect(document.activeElement).toBe(basisInput));

		// Enter cost basis and blur -> red highlight and fix banner disappear immediately.
		await fireEvent.focus(basisInput);
		await fireEvent.input(basisInput, { target: { value: '300' } });
		await fireEvent.blur(basisInput);

		await waitFor(() => {
			expect(basisInput.getAttribute('aria-invalid')).toBeNull();
			expect(basisInput.closest('.t4a-field-attention')).toBeNull();
			expect(screen.queryByTestId('capital-sale-fix-banner')).toBeNull();
		});
	});

	it('highlights unchecked record verification checkboxes in red until checked', async () => {
		render(CapitalSaleDialog, {
			props: {
				mode: 'edit',
				initial: {
					description: '0.2 BTC',
					digital_asset: 'true',
					asset_class: 'crypto',
					term: 'long',
					proceeds: '1000.00',
					basis: '600.00',
					records_complete: 'false',
					wash_sale_reviewed: 'false'
				},
				onsave: vi.fn(),
				onclose: vi.fn()
			}
		});

		const recordsBox = screen.getByRole('checkbox', {
			name: /Basis & holding period verified/i
		}) as HTMLInputElement;
		const washBox = screen.getByRole('checkbox', {
			name: /Wash-sale & record review completed/i
		}) as HTMLInputElement;

		expect(recordsBox.closest('.t4a-field-attention')).not.toBeNull();
		expect(washBox.closest('.t4a-field-attention')).not.toBeNull();
		expect(screen.getByTestId('capital-sale-fix-banner').textContent).toContain(
			'record verification checkboxes'
		);

		await fireEvent.click(recordsBox);
		await fireEvent.click(washBox);

		await waitFor(() => {
			expect(recordsBox.closest('.t4a-field-attention')).toBeNull();
			expect(washBox.closest('.t4a-field-attention')).toBeNull();
			expect(screen.queryByTestId('capital-sale-fix-banner')).toBeNull();
		});
	});

	it('does not show red missing-field errors initially when adding a brand new sale', () => {
		render(CapitalSaleDialog, {
			props: {
				mode: 'add',
				initial: {
					description: '',
					digital_asset: 'true',
					asset_class: 'crypto',
					term: 'short',
					proceeds: '',
					basis: '',
					records_complete: 'false',
					wash_sale_reviewed: 'false'
				},
				onsave: vi.fn(),
				onclose: vi.fn()
			}
		});

		expect(screen.queryByTestId('capital-sale-fix-banner')).toBeNull();
		const basisInput = screen.getByLabelText('Crypto or capital sale cost basis') as HTMLInputElement;
		expect(basisInput.getAttribute('aria-invalid')).toBeNull();
	});
});
