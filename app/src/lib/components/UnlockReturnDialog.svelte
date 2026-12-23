<script lang="ts">
	import { onMount, tick } from 'svelte';
	import Icon from './Icon.svelte';
	import { fileDisplayName } from '../util/crypto';

	interface Props {
		filePath: string;
		title?: string;
		submitLabel?: string;
		busy?: boolean;
		error?: string;
		onUnlock: (passphrase: string) => void | Promise<void>;
		onCancel: () => void;
	}

	let {
		filePath,
		title = 'Unlock encrypted return',
		submitLabel = 'Unlock and open',
		busy = false,
		error = '',
		onUnlock,
		onCancel
	}: Props = $props();

	let passphrase = $state('');
	let inputEl: HTMLInputElement | null = $state(null);

	const fileName = $derived(fileDisplayName(filePath));

	onMount(async () => {
		await tick();
		inputEl?.focus();
	});

	$effect(() => {
		if (error && !busy) {
			queueMicrotask(() => {
				inputEl?.focus();
				inputEl?.select();
			});
		}
	});

	async function handleSubmit(event: SubmitEvent) {
		event.preventDefault();
		if (busy || !passphrase) return;
		await onUnlock(passphrase);
	}

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && !busy) {
			event.preventDefault();
			onCancel();
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="unlock-backdrop">
	<div
		class="unlock-panel"
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-labelledby="unlock-title"
		aria-describedby="unlock-desc"
	>
		<div class="unlock-header">
			<span class="unlock-icon" aria-hidden="true"><Icon name="lock" size={18} /></span>
			<h2 id="unlock-title" class="unlock-title">{title}</h2>
		</div>

		<p id="unlock-desc" class="unlock-desc">
			<code class="unlock-file" title={filePath}>{fileName}</code> is locked with a passphrase.
			Enter its passphrase to continue.
		</p>

		<form class="unlock-form" onsubmit={handleSubmit}>
			<div class="unlock-field">
				<label for="unlock-passphrase" class="unlock-label">Passphrase</label>
				<input
					bind:this={inputEl}
					id="unlock-passphrase"
					type="password"
					class="unlock-input"
					autocomplete="current-password"
					bind:value={passphrase}
					disabled={busy}
				/>
			</div>

			{#if error}
				<p class="unlock-error" role="alert">{error}</p>
			{/if}

			<div class="unlock-actions">
				<button type="button" class="btn-cancel" disabled={busy} onclick={onCancel}>
					Cancel
				</button>
				<button type="submit" class="btn-unlock" disabled={busy || !passphrase}>
					{busy ? 'Unlocking...' : submitLabel}
				</button>
			</div>
		</form>
	</div>
</div>

<style>
	.unlock-backdrop {
		position: fixed;
		inset: 0;
		z-index: 110;
		background: rgba(15, 23, 42, 0.52);
		display: grid;
		place-items: center;
		padding: var(--space-4);
	}

	.unlock-panel {
		width: 100%;
		max-width: 28rem;
		background: var(--bg-surface);
		color: var(--text-primary);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-lg);
		padding: var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.unlock-header {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
	}

	.unlock-icon {
		width: 32px;
		height: 32px;
		border-radius: var(--radius-md);
		background: var(--primary-subtle);
		color: var(--primary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.unlock-title {
		margin: 0;
		font-size: var(--text-lg);
		font-weight: 700;
		color: var(--text-primary);
	}

	.unlock-desc {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.unlock-file {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		padding: 1px var(--space-1-5);
		color: var(--text-primary);
	}

	.unlock-form {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.unlock-field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.unlock-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.unlock-input {
		width: 100%;
		box-sizing: border-box;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
	}

	.unlock-input:focus {
		outline: 2px solid var(--primary);
		outline-offset: -1px;
	}

	.unlock-error {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		color: var(--error);
		font-size: var(--text-xs);
		font-weight: 500;
	}

	.unlock-actions {
		display: flex;
		justify-content: flex-end;
		gap: var(--space-2);
		margin-top: var(--space-1);
	}

	.btn-cancel,
	.btn-unlock {
		padding: var(--space-2) var(--space-4);
		border-radius: var(--radius-md);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-cancel {
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-default);
		color: var(--text-primary);
	}

	.btn-unlock {
		background: var(--primary);
		border: 1px solid var(--primary);
		color: var(--primary-contrast);
	}

	.btn-unlock:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-unlock:disabled,
	.btn-cancel:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}
</style>
