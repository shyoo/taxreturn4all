<script lang="ts">
	import { formatMoney, parseMoney } from '../util/money';

	interface Props {
		value?: string | null;
		id?: string;
		label?: string;
		ariaLabel?: string;
		placeholder?: string;
		disabled?: boolean;
		required?: boolean;
		invalid?: boolean;
		ariaDescribedby?: string;
		onchange?: (val: string) => void;
	}

	let {
		value = '',
		id = '',
		label = '',
		ariaLabel = '',
		placeholder = '$0.00',
		disabled = false,
		required = false,
		invalid = false,
		ariaDescribedby = '',
		onchange
	}: Props = $props();

	let displayValue = $state('');
	let isFocused = $state(false);

	$effect(() => {
		// When value updates from external state and input is not focused, update displayValue
		if (!isFocused) {
			displayValue = value ? formatMoney(value, { showSign: false }) : '';
		}
	});

	function handleFocus(e: FocusEvent) {
		isFocused = true;
		// Strip formatting for easy typing: "$1,234.56" -> "1234.56".
		// Defer one microtask so a synchronous replacement (e.g. autofill or Playwright fill)
		// fired in the same tick as focus is never overwritten by the old parsed value.
		const target = e.currentTarget as HTMLInputElement;
		const before = target.value;
		const parsed = parseMoney(before);
		if (parsed && parsed !== before) {
			queueMicrotask(() => {
				if (isFocused && displayValue === before) {
					displayValue = parsed;
				}
			});
		}
	}

	function handleBlur() {
		isFocused = false;
		const parsed = parseMoney(displayValue);
		if (parsed !== null) {
			displayValue = formatMoney(parsed, { showSign: false });
			if (parsed !== value) {
				onchange?.(parsed);
			}
		} else if (displayValue.trim() === '') {
			displayValue = '';
			if (value !== '0.00' && value !== '') {
				onchange?.('0.00');
			}
		} else {
			// Invalid input, reset to previous valid value
			displayValue = value ? formatMoney(value, { showSign: false }) : '';
		}
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			(e.target as HTMLInputElement).blur();
		}
	}
</script>

<div class="money-input-container" class:invalid>
	{#if label}
		<label for={id} class="money-label">
			{label}
			{#if required}<span class="required-mark" aria-hidden="true">*</span>{/if}
		</label>
	{/if}
	<div class="input-wrapper" class:focused={isFocused} class:disabled class:invalid>
		<input
			{id}
			type="text"
			inputmode="decimal"
			class="money-field"
			bind:value={displayValue}
			{placeholder}
			{disabled}
			{required}
			aria-label={ariaLabel || label || 'Amount in dollars'}
			aria-invalid={invalid ? 'true' : undefined}
			aria-describedby={ariaDescribedby}
			onfocus={handleFocus}
			onblur={handleBlur}
			onkeydown={handleKeyDown}
		/>
	</div>
</div>

<style>
	.money-input-container {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		width: 100%;
	}

	.money-label {
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-secondary);
	}

	.required-mark {
		color: var(--error);
		margin-left: var(--space-0-5);
	}

	.input-wrapper {
		display: flex;
		align-items: center;
		background-color: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		padding: 0 var(--space-2-5);
		transition: border-color 0.15s ease, box-shadow 0.15s ease;
	}

	.input-wrapper.focused {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.money-input-container.invalid .money-label {
		color: var(--error);
	}

	.input-wrapper.invalid {
		border-color: var(--error);
		background-color: var(--error-bg);
	}

	.input-wrapper.invalid.focused {
		border-color: var(--error);
		box-shadow: 0 0 0 2px var(--error-ring);
	}

	.input-wrapper.disabled {
		background-color: var(--bg-surface-sunken);
		opacity: 0.7;
		cursor: not-allowed;
	}

	.money-field {
		flex: 1;
		font-family: var(--font-mono);
		font-variant-numeric: tabular-nums;
		font-size: var(--text-sm);
		padding: var(--space-1-5) 0;
		border: none;
		background: transparent;
		color: var(--text-primary);
		outline: none;
		width: 100%;
	}

	.money-field::placeholder {
		color: var(--text-muted);
		opacity: 0.6;
	}
</style>
