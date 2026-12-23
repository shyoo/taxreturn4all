<script lang="ts">
	import { tick } from 'svelte';
	import Icon from './Icon.svelte';
	import { computePopoverPosition, type PopoverPosition } from '../util/popover';

	interface Props {
		id: string;
		label: string;
		summary: string;
		example?: string;
		formNote?: string;
	}

	let { id, label, summary, example = '', formNote = '' }: Props = $props();

	let open = $state(false);
	let triggerEl: HTMLButtonElement | null = $state(null);
	let popoverEl: HTMLDivElement | null = $state(null);
	let popoverPos = $state<PopoverPosition>({ top: 0, left: 0, placement: 'bottom' });

	function updatePosition() {
		if (!open || !triggerEl || !popoverEl || typeof window === 'undefined') return;
		const anchor = triggerEl.getBoundingClientRect();
		const rect = popoverEl.getBoundingClientRect();
		popoverPos = computePopoverPosition(
			anchor,
			{ width: rect.width || 280, height: rect.height || 100 },
			{ width: window.innerWidth, height: window.innerHeight }
		);
	}

	async function toggle(e: MouseEvent) {
		e.preventDefault();
		e.stopPropagation();
		open = !open;
		if (open) {
			await tick();
			updatePosition();
		}
	}

	$effect(() => {
		if (!open || typeof window === 'undefined') return;
		const handlePointerDown = (event: PointerEvent) => {
			const target = event.target as Node | null;
			if (!target) return;
			if (triggerEl?.contains(target) || popoverEl?.contains(target)) return;
			open = false;
		};
		const handleKeyDown = (event: KeyboardEvent) => {
			if (event.key === 'Escape') {
				open = false;
				triggerEl?.focus({ preventScroll: true });
			}
		};
		const handleReposition = () => updatePosition();
		window.addEventListener('pointerdown', handlePointerDown, true);
		window.addEventListener('keydown', handleKeyDown);
		window.addEventListener('resize', handleReposition);
		window.addEventListener('scroll', handleReposition, true);
		return () => {
			window.removeEventListener('pointerdown', handlePointerDown, true);
			window.removeEventListener('keydown', handleKeyDown);
			window.removeEventListener('resize', handleReposition);
			window.removeEventListener('scroll', handleReposition, true);
		};
	});
</script>

<span class="info-popover-wrap">
	<button
		bind:this={triggerEl}
		type="button"
		tabindex="-1"
		class="info-trigger"
		class:active={open}
		aria-expanded={open}
		aria-controls={open ? `box-help-${id}` : undefined}
		aria-label={open ? `Hide help (${id})` : `Explain (${id})`}
		data-help-id={id}
		data-help-text={summary.trim()}
		title={open ? 'Hide explanation' : `Explain ${label}`}
		onclick={toggle}
	>
		<Icon name={open ? 'close' : 'info'} size={13} />
	</button>

	{#if open}
		<div
			bind:this={popoverEl}
			id={`box-help-${id}`}
			class="info-popover"
			role="region"
			aria-label={`Help for ${label}`}
			data-placement={popoverPos.placement}
			style={`top: ${popoverPos.top}px; left: ${popoverPos.left}px;`}
		>
			<p class="info-summary">{summary}</p>
			{#if example}
				<p class="info-example"><strong>Example:</strong> {example}</p>
			{/if}
			{#if formNote}
				<span class="info-note">{formNote}</span>
			{/if}
		</div>
	{/if}
</span>

<style>
	.info-popover-wrap {
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
	}

	.info-trigger {
		width: 22px;
		height: 22px;
		min-width: 22px;
		min-height: 22px;
		padding: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		border-radius: var(--radius-full);
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
		transition: color 0.14s ease, background-color 0.14s ease, border-color 0.14s ease;
	}

	.info-trigger:hover {
		color: var(--primary);
		background: var(--primary-subtle);
		border-color: var(--info-border);
	}

	.info-trigger.active {
		color: var(--primary);
		background: var(--primary-subtle);
		border-color: var(--primary);
	}

	.info-popover {
		position: fixed;
		z-index: 95;
		width: min(320px, calc(100vw - 24px));
		padding: var(--space-3);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-lg);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		font-weight: 400;
		text-align: left;
	}

	.info-summary {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.info-example {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		padding-top: var(--space-1);
		border-top: 1px solid var(--border-subtle);
	}

	.info-example strong {
		color: var(--text-primary);
		font-weight: 600;
	}

	.info-note {
		display: inline-block;
		align-self: flex-start;
		margin-top: 2px;
		padding: 1px 6px;
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}
</style>
