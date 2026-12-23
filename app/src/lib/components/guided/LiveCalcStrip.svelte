<script lang="ts">
	export interface CalcStatItem {
		label: string;
		value: string;
		hint?: string;
		tone?: 'default' | 'primary' | 'positive' | 'warning';
	}

	interface Props {
		ariaLabel: string;
		items: CalcStatItem[];
	}

	let { ariaLabel, items }: Props = $props();
</script>

<div class="live-calc-strip" role="region" aria-label={ariaLabel}>
	{#each items as item (item.label)}
		<div class="calc-stat" class:tone-primary={item.tone === 'primary'} class:tone-positive={item.tone === 'positive'} class:tone-warning={item.tone === 'warning'}>
			<span class="calc-label">{item.label}</span>
			<span class="calc-val tabular-nums">{item.value}</span>
			{#if item.hint}
				<span class="calc-hint">{item.hint}</span>
			{/if}
		</div>
	{/each}
</div>

<style>
	.live-calc-strip {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3) var(--space-5);
		padding: var(--space-2-5) var(--space-3);
		background: var(--bg-surface-sunken);
		border-top: 1px solid var(--border-subtle);
		border-bottom: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
	}

	.calc-stat {
		display: flex;
		flex-direction: column;
		gap: 1px;
		min-width: 108px;
	}

	.calc-label {
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.calc-val {
		font-family: var(--font-mono);
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.calc-hint {
		font-size: var(--text-2xs);
		color: var(--text-secondary);
	}

	.tone-primary .calc-val {
		color: var(--primary);
	}

	.tone-positive .calc-val {
		color: var(--refund);
	}

	.tone-warning .calc-val {
		color: var(--owed);
	}
</style>
