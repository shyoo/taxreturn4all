<script lang="ts">
	import type { ProgressStatus } from '../engine/progress';

	let { status = 'todo' }: { status?: ProgressStatus } = $props();
</script>

<!-- Decorative: the owning button carries the status via aria-description so its accessible name stays stable. -->
<span class="progress-dot" data-progress={status} aria-hidden="true">
	{#if status === 'done'}
		<svg viewBox="0 0 12 12" width="8" height="8" focusable="false">
			<path
				d="M2.5 6.2 5 8.5 9.5 3.6"
				fill="none"
				stroke="currentColor"
				stroke-width="2"
				stroke-linecap="round"
				stroke-linejoin="round"
			/>
		</svg>
	{:else if status === 'attention'}
		<span class="mark">!</span>
	{/if}
</span>

<style>
	.progress-dot {
		width: 14px;
		height: 14px;
		border-radius: 50%;
		flex-shrink: 0;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		box-sizing: border-box;
		border: 1.5px solid var(--border-strong);
		background: transparent;
		color: #fff;
		transition: background-color 0.15s ease, border-color 0.15s ease;
	}

	.progress-dot[data-progress='started'] {
		border-color: var(--primary);
		background: linear-gradient(90deg, var(--primary) 50%, transparent 50%);
	}

	.progress-dot[data-progress='done'] {
		border-color: var(--refund);
		background: var(--refund);
	}

	.progress-dot[data-progress='attention'] {
		border-color: var(--error);
		background: var(--error);
	}

	.mark {
		font-size: 9px;
		font-weight: 800;
		line-height: 1;
	}
</style>
