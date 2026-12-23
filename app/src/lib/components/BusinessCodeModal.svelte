<script lang="ts">
	import { onMount } from 'svelte';
	import {
		BUSINESS_CODE_CATEGORIES,
		searchBusinessCodes,
		suggestBusinessCodesFromActivity,
		type BusinessCodeEntry
	} from '../util/businessCodes';
	import Icon from './Icon.svelte';

	interface Props {
		currentCode?: string;
		activityText?: string;
		onselect: (code: string) => void;
		onclose: () => void;
	}

	let { currentCode = '', activityText = '', onselect, onclose }: Props = $props();

	let query = $state('');
	let selectedCategory = $state('');
	let searchInputEl = $state<HTMLInputElement | null>(null);

	const suggested = $derived(
		!query.trim() && !selectedCategory ? suggestBusinessCodesFromActivity(activityText, 5) : []
	);
	const suggestedCodes = $derived(new Set(suggested.map((item) => item.code)));
	const results = $derived(searchBusinessCodes(query, selectedCategory));
	const mainResults = $derived(
		suggested.length > 0 ? results.filter((item) => !suggestedCodes.has(item.code)) : results
	);

	onMount(() => {
		searchInputEl?.focus();
	});

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			e.preventDefault();
			e.stopPropagation();
			onclose();
		}
	}

	function pick(entry: BusinessCodeEntry) {
		onselect(entry.code);
		onclose();
	}
</script>

<svelte:window onkeydown={handleKeyDown} />

<div
	class="modal-backdrop"
	role="presentation"
	onclick={(e) => {
		if (e.target === e.currentTarget) onclose();
	}}
>
	<div
		class="modal-dialog"
		role="dialog"
		aria-modal="true"
		aria-labelledby="business-code-modal-title"
	>
		<div class="modal-header">
			<div>
				<h3 id="business-code-modal-title" class="modal-title">
					Find Principal Business Code (NAICS)
				</h3>
				<p class="modal-sub">
					Official 6-digit IRS Schedule C activity codes (Line B). Search by what you do — for
					example, <em>piano tutoring</em>, <em>software</em>, <em>Uber</em>, or <em>Etsy</em>.
				</p>
			</div>
			<button
				type="button"
				class="modal-close-btn"
				aria-label="Close code finder"
				onclick={onclose}
			>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="search-controls">
			<div class="search-input-wrap">
				<span class="search-icon" aria-hidden="true">
					<Icon name="search" size={14} />
				</span>
				<input
					bind:this={searchInputEl}
					type="search"
					class="search-input"
					aria-label="Search business activity or 6-digit code"
					placeholder="Search by profession, keyword, or 6-digit code…"
					bind:value={query}
				/>
			</div>
			<select
				class="category-select"
				aria-label="Filter by industry category"
				bind:value={selectedCategory}
			>
				<option value="">All industries ({results.length})</option>
				{#each BUSINESS_CODE_CATEGORIES as cat (cat)}
					<option value={cat}>{cat}</option>
				{/each}
			</select>
		</div>

		<div class="results-scroll" role="region" aria-label="Matching principal business codes">
			{#if suggested.length > 0}
				<div class="results-section" role="listbox" aria-label="Suggested principal business codes">
					<div class="results-section-label">
						Suggested for “{activityText.trim()}”
					</div>
					{#each suggested as entry (entry.code)}
						<button
							type="button"
							role="option"
							aria-selected={currentCode.trim() === entry.code}
							class="code-row is-suggested"
							class:is-selected={currentCode.trim() === entry.code}
							onclick={() => pick(entry)}
						>
							<span class="code-badge">{entry.code}</span>
							<span class="code-body">
								<span class="code-desc">{entry.description}</span>
								<span class="code-cat">{entry.category}</span>
							</span>
							{#if currentCode.trim() === entry.code}
								<span class="selected-mark">Selected</span>
							{/if}
						</button>
					{/each}
				</div>
			{/if}

			<div class="results-section" role="listbox" aria-label="All principal business codes">
				<div class="results-section-label">
					{#if query.trim() || selectedCategory}
						Matching IRS codes ({mainResults.length})
					{:else}
						All official IRS Schedule C codes ({mainResults.length})
					{/if}
				</div>
				{#if mainResults.length === 0 && suggested.length === 0}
					<p class="empty-msg">
						No exact match for “{query.trim()}”. Try a broader word (such as <em>consulting</em>,
						<em>tutoring</em>, or <em>retail</em>), or select <strong>999000</strong> below.
					</p>
				{:else}
					{#each mainResults as entry (entry.code)}
						<button
							type="button"
							role="option"
							aria-selected={currentCode.trim() === entry.code}
							class="code-row"
							class:is-selected={currentCode.trim() === entry.code}
							onclick={() => pick(entry)}
						>
							<span class="code-badge">{entry.code}</span>
							<span class="code-body">
								<span class="code-desc">{entry.description}</span>
								<span class="code-cat">{entry.category}</span>
							</span>
							{#if currentCode.trim() === entry.code}
								<span class="selected-mark">Selected</span>
							{/if}
						</button>
					{/each}
				{/if}
			</div>
		</div>

		<div class="modal-footer">
			<p class="footer-note">
				Can’t find an exact match? Pick the closest industry, or use
				<button
					type="button"
					class="link-code-btn"
					onclick={() => {
						onselect('999000');
						onclose();
					}}
				>
					999000 (Unclassified)
				</button>.
			</p>
			<button type="button" class="btn-secondary-sm" onclick={onclose}>Close</button>
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 300;
		background: rgba(15, 23, 42, 0.48);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
	}

	.modal-dialog {
		width: min(680px, 100%);
		max-height: min(82vh, 660px);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-lg);
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3-5) var(--space-4) var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
	}

	.modal-title {
		margin: 0 0 2px 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.modal-sub {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.modal-close-btn {
		flex-shrink: 0;
		width: 28px;
		height: 28px;
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
	}

	.modal-close-btn:hover {
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
	}

	.search-controls {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
	}

	.search-input-wrap {
		position: relative;
		flex: 1 1 16rem;
		min-width: 0;
	}

	.search-icon {
		position: absolute;
		left: 10px;
		top: 50%;
		transform: translateY(-50%);
		color: var(--text-muted);
		display: inline-flex;
		pointer-events: none;
	}

	.search-input {
		width: 100%;
		padding: 7px 10px 7px 30px;
		font-size: var(--text-sm);
		color: var(--text-primary);
		background: var(--bg-surface);
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-md);
		font-family: inherit;
	}

	.search-input:focus {
		outline: none;
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-soft);
	}

	.category-select {
		flex: 0 1 15rem;
		max-width: 15rem;
		padding: 7px 10px;
		font-size: var(--text-xs);
		color: var(--text-primary);
		background: var(--bg-surface);
		border: 1px solid var(--border-strong);
		border-radius: var(--radius-md);
		font-family: inherit;
	}

	.results-scroll {
		flex: 1 1 auto;
		overflow-y: auto;
		padding: var(--space-2) 0;
	}

	.results-section + .results-section {
		margin-top: var(--space-2);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.results-section-label {
		padding: var(--space-1) var(--space-4);
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.code-row {
		width: 100%;
		text-align: left;
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-4);
		border: none;
		border-bottom: 1px solid var(--border-subtle);
		background: transparent;
		cursor: pointer;
		font-family: inherit;
		transition: background 0.12s ease;
	}

	.code-row:last-child {
		border-bottom: none;
	}

	.code-row:hover,
	.code-row:focus-visible {
		background: var(--primary-soft);
		outline: none;
	}

	.code-row.is-selected {
		background: var(--primary-soft);
	}

	.code-badge {
		flex-shrink: 0;
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--primary);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		padding: 2px 7px;
	}

	.code-row.is-suggested .code-badge {
		background: var(--primary-soft);
		border-color: var(--primary);
	}

	.code-body {
		flex: 1 1 auto;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 1px;
	}

	.code-desc {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.3;
	}

	.code-cat {
		font-size: 11px;
		color: var(--text-muted);
	}

	.selected-mark {
		flex-shrink: 0;
		font-size: 11px;
		font-weight: 700;
		color: var(--primary);
	}

	.empty-msg {
		margin: var(--space-4);
		font-size: var(--text-sm);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.modal-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2-5) var(--space-4);
		border-top: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
	}

	.footer-note {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.link-code-btn {
		border: none;
		background: transparent;
		color: var(--primary);
		font-weight: 600;
		font-size: inherit;
		font-family: inherit;
		padding: 0;
		cursor: pointer;
		text-decoration: underline;
	}

	.btn-secondary-sm {
		padding: 6px 12px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-strong);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-secondary-sm:hover {
		background: var(--bg-surface-raised);
	}

	@media (max-width: 640px) {
		.search-controls {
			flex-direction: column;
			align-items: stretch;
		}
		.category-select {
			max-width: 100%;
		}
		.modal-footer {
			flex-direction: column;
			align-items: flex-end;
		}
	}
</style>
