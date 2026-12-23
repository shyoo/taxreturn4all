<script lang="ts">
	import { appState } from '../engine/state.svelte';
	import type { InterviewPage } from '../engine/types';
	import QuestionRenderer from './QuestionRenderer.svelte';

	interface Props {
		page: InterviewPage;
		loading: boolean;
		fieldsetDisabled: boolean;
	}

	let { page, loading, fieldsetDisabled }: Props = $props();

	let includeGuided = $state(true);

	const filtered = $derived.by(() => {
		const q = appState.advancedSearchQuery.trim().toLowerCase();
		const nonWildcard = page.questions.filter((item) => !item.fact.includes('*'));
		const pool = includeGuided ? nonWildcard : nonWildcard.filter((item) => item.advanced);
		if (!q) return pool.slice(0, 40);
		return pool
			.map((item) => {
				const labelLower = item.label.toLowerCase();
				const factLower = item.fact.toLowerCase();
				const topicLower = item.topic?.toLowerCase() ?? '';
				const citeLower = item.citation?.toLowerCase() ?? '';
				let rank = -1;
				if (labelLower.startsWith(q)) rank = 0;
				else if (labelLower.includes(q)) rank = 1;
				else if (factLower.includes(q)) rank = 2;
				else if (topicLower.includes(q) || citeLower.includes(q)) rank = 3;
				return { item, rank };
			})
			.filter((entry) => entry.rank >= 0)
			.sort((a, b) => a.rank - b.rank)
			.map((entry) => entry.item)
			.slice(0, 40);
	});

	function close() {
		appState.advancedDrawerOpen = false;
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			close();
		}
	}
</script>

<div
	class="drawer-backdrop"
	role="presentation"
	onclick={(e) => {
		if (e.target === e.currentTarget) close();
	}}
	onkeydown={handleKeydown}
>
	<div class="drawer-panel" role="dialog" aria-modal="true" aria-label="Search all tax fields">
		<header class="drawer-header">
			<div>
				<h2 class="drawer-title">Advanced: Search All Fields ({page.title})</h2>
				<p class="drawer-sub">
					Specialty IRS/state inputs and form line overrides hidden from the standard guided interview.
				</p>
			</div>
			<button type="button" class="close-btn" onclick={close} aria-label="Close advanced search">
				Close
			</button>
		</header>

		<div class="drawer-controls">
			<input
				type="search"
				class="search-input"
				placeholder="Search field name, ID, or form (e.g. f8880, ira, ca.ftb3801, ny.it196)..."
				bind:value={appState.advancedSearchQuery}
				aria-label="Filter tax fields"
			/>
			<label class="toggle-label">
				<input type="checkbox" bind:checked={includeGuided} />
				<span>Include standard guided fields in search</span>
			</label>
		</div>

		<div class="drawer-results">
			<p class="results-meta">
				Showing {filtered.length} matching field{filtered.length === 1 ? '' : 's'}
				(total {page.questions.length} in {page.section})
			</p>

			<fieldset
				class="questions-list"
				disabled={fieldsetDisabled}
				aria-busy={loading || appState.interviewPending}
			>
				{#each filtered as question (question.fact)}
					<div class="adv-item">
						<div class="adv-fact-id">{question.fact}</div>
						<QuestionRenderer {question} />
					</div>
				{/each}
			</fieldset>
		</div>
	</div>
</div>

<style>
	.drawer-backdrop {
		position: fixed;
		inset: 0;
		background: rgba(15, 23, 42, 0.55);
		display: flex;
		justify-content: flex-end;
		z-index: 60;
	}

	.drawer-panel {
		width: min(680px, 100vw);
		height: 100%;
		background: var(--bg-surface);
		box-shadow: var(--shadow-lg);
		border-left: 1px solid var(--border-default);
		display: flex;
		flex-direction: column;
		padding: var(--space-5);
		gap: var(--space-4);
		overflow: hidden;
	}

	.drawer-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.drawer-title {
		margin: 0;
		font-size: var(--text-lg);
		font-weight: 700;
		color: var(--text-primary);
	}

	.drawer-sub {
		margin: 4px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.close-btn {
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.drawer-controls {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.search-input {
		width: 100%;
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
	}

	.toggle-label {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		cursor: pointer;
	}

	.drawer-results {
		flex: 1;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.results-meta {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.questions-list {
		border: 0;
		padding: 0;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.adv-item {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.adv-fact-id {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}
</style>
