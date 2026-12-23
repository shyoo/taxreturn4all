<script lang="ts">
	import { untrack } from 'svelte';
	import { formatDateDisplay, parseDateInput } from '../util/date';

	interface Props {
		id?: string;
		value?: string | null;
		ariaLabel?: string;
		placeholder?: string;
		disabled?: boolean;
		required?: boolean;
		invalid?: boolean;
		onchange?: (isoDate: string | null) => void;
	}

	let {
		id = '',
		value = '',
		ariaLabel = '',
		placeholder = 'MM/DD/YYYY',
		disabled = false,
		required = false,
		invalid = false,
		onchange
	}: Props = $props();

	let displayValue = $state('');
	let isFocused = false;
	let errorText = $state('');
	const isInvalid = $derived(invalid || Boolean(errorText));

	$effect(() => {
		const externalValue = value;
		if (!isFocused) {
			untrack(() => {
				displayValue = formatDateDisplay(externalValue);
				errorText = '';
			});
		}
	});

	function handleFocus() {
		isFocused = true;
	}

	function handleInput() {
		if (errorText) {
			errorText = '';
		}
	}

	function handleBlur() {
		isFocused = false;
		const trimmed = displayValue.trim();
		if (trimmed === '') {
			errorText = '';
			displayValue = '';
			if (value && value.trim() !== '') {
				onchange?.(null);
			}
			return;
		}
		const parsed = parseDateInput(trimmed);
		if (parsed !== null) {
			errorText = '';
			displayValue = formatDateDisplay(parsed);
			if (parsed !== value) {
				onchange?.(parsed);
			}
		} else {
			errorText = 'Enter a valid date as MM/DD/YYYY or YYYY-MM-DD.';
		}
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			(e.target as HTMLInputElement).blur();
		}
	}
</script>

<div class="date-input-container">
	<input
		{id}
		type="text"
		inputmode="numeric"
		autocomplete="off"
		maxlength="16"
		class="text-field date-field"
		class:invalid={isInvalid}
		bind:value={displayValue}
		{placeholder}
		{disabled}
		{required}
		aria-label={ariaLabel || 'Date (MM/DD/YYYY)'}
		aria-invalid={isInvalid ? 'true' : undefined}
		aria-describedby={errorText && id ? `${id}-error` : undefined}
		onfocus={handleFocus}
		oninput={handleInput}
		onblur={handleBlur}
		onkeydown={handleKeyDown}
	/>
	{#if errorText}
		<p id={id ? `${id}-error` : undefined} class="date-error" role="alert">
			{errorText}
		</p>
	{/if}
</div>

<style>
	.date-input-container {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.text-field {
		width: 100%;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		outline: none;
		transition: border-color 0.15s ease;
	}

	.text-field:focus {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.date-field {
		max-width: 180px;
		font-family: var(--font-mono);
	}

	.date-field.invalid {
		border-color: var(--error);
		background-color: var(--error-bg);
	}

	.date-field.invalid:focus {
		border-color: var(--error);
		box-shadow: 0 0 0 2px var(--error-ring);
	}

	.date-error {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--error);
	}
</style>
