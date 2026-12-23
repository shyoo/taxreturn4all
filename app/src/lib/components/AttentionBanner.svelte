<script lang="ts">
	import type { AttentionItem } from '../engine/progress';
	import ProgressDot from './ProgressDot.svelte';

	interface Props {
		items: AttentionItem[];
		onaction: (item: AttentionItem) => void;
		ariaLabel?: string;
		testId?: string;
	}

	let {
		items,
		onaction,
		ariaLabel,
		testId = 'section-attention-banner'
	}: Props = $props();

	const resolvedAriaLabel = $derived(
		ariaLabel ??
			(items.length > 0 && items.every((item) => Boolean(item.documentTarget))
				? 'Document items needing attention'
				: 'Items needing attention')
	);
</script>

{#if items.length > 0}
	<div
		class="stage-attention-banner"
		role="region"
		aria-label={resolvedAriaLabel}
		data-testid={testId}
	>
		{#each items as item (item.key)}
			<div class="stage-attention-row">
				<div class="stage-attention-info">
					<span class="stage-attention-dot">
						<ProgressDot status="attention" />
					</span>
					<div class="stage-attention-copy">
						<span class="stage-attention-text">
							<strong>{item.location}:</strong>
							{item.message}
						</span>
						{#if item.guidance}
							<p class="stage-attention-guidance">{item.guidance}</p>
						{/if}
					</div>
				</div>
				<button
					type="button"
					class="btn btn-secondary btn-sm btn-attention-action"
					onclick={() => onaction(item)}
				>
					{item.actionLabel}
				</button>
			</div>
		{/each}
	</div>
{/if}

<style>
	.stage-attention-banner {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--error-border);
		border-left: 3px solid var(--error);
		border-radius: var(--radius-md);
		background: var(--error-bg);
	}

	.stage-attention-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.stage-attention-row + .stage-attention-row {
		padding-top: var(--space-2);
		border-top: 1px solid var(--error-border);
	}

	.stage-attention-info {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		min-width: 0;
		flex: 1 1 240px;
	}

	.stage-attention-dot {
		display: inline-flex;
		flex-shrink: 0;
		margin-top: 2px;
	}

	.stage-attention-copy {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
		flex: 1 1 auto;
	}

	.stage-attention-text {
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.4;
	}

	.stage-attention-text strong {
		color: var(--error);
	}

	.stage-attention-guidance {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.btn-attention-action {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-1-5);
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		line-height: 1.25;
		cursor: pointer;
		flex-shrink: 0;
		white-space: nowrap;
		align-self: center;
		box-shadow: var(--shadow-xs);
		transition:
			background-color 0.15s ease,
			border-color 0.15s ease,
			color 0.15s ease;
	}

	.btn-attention-action:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
		border-color: var(--primary);
		color: var(--primary);
	}
</style>
