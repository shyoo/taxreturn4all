<script lang="ts">
	import { onMount, tick } from 'svelte';
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';

	let busy = $state(false);
	let saveButtonEl: HTMLButtonElement | null = $state(null);

	const hasPendingEdits = $derived(
		appState.interviewPending || Object.keys(appState.interviewDrafts).length > 0
	);

	onMount(async () => {
		await tick();
		saveButtonEl?.focus();
	});

	function handleKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && !busy) {
			event.preventDefault();
			appState.cancelClosePrompt();
		}
	}

	async function handleDiscardClose() {
		if (busy) return;
		busy = true;
		try {
			await appState.confirmCloseWindow();
		} finally {
			busy = false;
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="close-backdrop">
	<div
		class="close-panel"
		role="dialog"
		tabindex="-1"
		aria-modal="true"
		aria-labelledby="close-confirm-title"
		aria-describedby="close-confirm-desc"
	>
		<div class="close-header">
			<span class="close-icon" aria-hidden="true"><Icon name="warning" size={18} /></span>
			<h2 id="close-confirm-title" class="close-title">Unsaved changes</h2>
		</div>

		<p id="close-confirm-desc" class="close-desc">
			Your return is kept in memory until you save it as a <code>.t4a</code> file. Closing the window now will discard all unsaved changes.
		</p>

		{#if hasPendingEdits}
			<p class="close-pending-note" role="note">
				Some recent answers have not finished syncing yet. Choose <strong>Save &amp; close</strong> or finish retrying them before exiting.
			</p>
		{/if}

		<div class="close-actions">
			<button
				type="button"
				class="btn-cancel"
				disabled={busy}
				onclick={() => appState.cancelClosePrompt()}
			>
				Cancel
			</button>
			<button
				type="button"
				class="btn-discard"
				disabled={busy}
				onclick={handleDiscardClose}
			>
				{busy ? 'Closing...' : 'Close without saving'}
			</button>
			<button
				bind:this={saveButtonEl}
				type="button"
				class="btn-save-close"
				disabled={busy}
				onclick={() => appState.saveAndClose()}
			>
				Save &amp; close
			</button>
		</div>
	</div>
</div>

<style>
	.close-backdrop {
		position: fixed;
		inset: 0;
		z-index: 110;
		background: rgba(15, 23, 42, 0.56);
		display: grid;
		place-items: center;
		padding: var(--space-4);
	}

	.close-panel {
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

	.close-header {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
	}

	.close-icon {
		width: 32px;
		height: 32px;
		border-radius: var(--radius-md);
		background: var(--warning-bg);
		border: 1px solid var(--warning-border);
		color: var(--warning);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.close-title {
		margin: 0;
		font-size: var(--text-lg);
		font-weight: 700;
		color: var(--text-primary);
	}

	.close-desc {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
		line-height: 1.5;
	}

	.close-desc code {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		padding: 0 4px;
	}

	.close-pending-note {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		color: var(--warning);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.close-actions {
		display: flex;
		justify-content: flex-end;
		flex-wrap: wrap;
		gap: var(--space-2);
		margin-top: var(--space-1);
	}

	.btn-cancel,
	.btn-discard,
	.btn-save-close {
		padding: var(--space-2) var(--space-3-5);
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

	.btn-discard {
		background: var(--error-bg);
		border: 1px solid var(--error-border);
		color: var(--error);
	}

	.btn-discard:hover:not(:disabled) {
		border-color: var(--error);
	}

	.btn-save-close {
		background: var(--primary);
		border: 1px solid var(--primary);
		color: var(--primary-contrast);
	}

	.btn-save-close:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-cancel:disabled,
	.btn-discard:disabled,
	.btn-save-close:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}
</style>
