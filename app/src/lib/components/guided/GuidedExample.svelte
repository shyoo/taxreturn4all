<script lang="ts">
	import type { Snippet } from 'svelte';
	import Icon from '../Icon.svelte';

	interface Props {
		title?: string;
		defaultOpen?: boolean;
		children: Snippet;
	}

	let { title = 'See an example', defaultOpen = false, children }: Props = $props();
	let open = $state(false);
	let syncedDefault = false;

	$effect(() => {
		if (!syncedDefault) {
			open = defaultOpen;
			syncedDefault = true;
		}
	});
</script>

<div class="guided-example">
	<button
		type="button"
		class="example-toggle"
		aria-expanded={open}
		onclick={() => (open = !open)}
	>
		<Icon name="info" size={14} />
		<span>{title}</span>
		<Icon name={open ? 'chevronDown' : 'chevronRight'} size={13} />
	</button>
	{#if open}
		<div class="example-body">
			{@render children()}
		</div>
	{/if}
</div>

<style>
	.guided-example {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--space-1-5);
	}

	.example-toggle {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: 2px 0;
		border: none;
		background: transparent;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.example-toggle:hover {
		text-decoration: underline;
	}

	.example-body {
		width: 100%;
		padding: var(--space-2) var(--space-3);
		border-left: 2px solid var(--primary);
		background: var(--bg-surface-sunken);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.5;
	}

	.example-body :global(p) {
		margin: 0 0 var(--space-1-5) 0;
	}

	.example-body :global(p:last-child) {
		margin-bottom: 0;
	}

	.example-body :global(strong) {
		color: var(--text-primary);
	}
</style>
