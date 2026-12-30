<script lang="ts">
	import Icon from '../components/Icon.svelte';
	import {
		FORM_TAB_LABELS,
		formatFormLineValue,
		isInternalFormLine,
		resolveFormLineDescription,
		sortFormLines
	} from '../engine/guided';
	import { appState } from '../engine/state.svelte';
	import type { FormView, StateFormMeta } from '../engine/types';

	let availableForms = $state<StateFormMeta[]>([]);
	let formView = $state<FormView | null>(null);
	let loading = $state(false);
	let showInternalLines = $state(false);
	let formFilter = $state('');
	let railListEl: HTMLElement | null = $state(null);

	const orderedLines = $derived(formView ? sortFormLines(formView.lines) : []);
	const hiddenInternalCount = $derived(
		formView ? orderedLines.filter((line) => isInternalFormLine(formView!.form, line)).length : 0
	);
	const displayedLines = $derived(
		formView && !showInternalLines
			? orderedLines.filter((line) => !isInternalFormLine(formView!.form, line))
			: orderedLines
	);

	function splitFormTabLabel(label: string): { primary: string; secondary: string | null } {
		const m = /^(.*?)\s*\(([^()]+)\)$/.exec(label);
		if (!m) return { primary: label, secondary: null };
		const primary = m[1].trim();
		const inside = m[2].trim();
		// Keep short single-token qualifiers like "(540)", "(540NR)", "(AMT)" inline with the form name.
		if (!primary || (inside.length <= 7 && !/\s/.test(inside))) {
			return { primary: label, secondary: null };
		}
		return { primary, secondary: inside };
	}

	function selectForm(formId: string) {
		appState.activeForm = formId;
		appState.closeExplain();
		showInternalLines = false;
	}

	function handleFormListKeydown(e: KeyboardEvent) {
		if (!railListEl) return;
		const keys = ['ArrowDown', 'ArrowUp', 'Home', 'End'];
		if (!keys.includes(e.key)) return;
		const tabs = Array.from(railListEl.querySelectorAll<HTMLButtonElement>('[role="tab"]'));
		if (tabs.length === 0) return;
		const currentIndex = tabs.findIndex((btn) => btn === document.activeElement);
		let nextIndex = currentIndex;
		if (e.key === 'ArrowDown') {
			nextIndex = currentIndex < 0 ? 0 : (currentIndex + 1) % tabs.length;
		} else if (e.key === 'ArrowUp') {
			nextIndex = currentIndex < 0 ? tabs.length - 1 : (currentIndex - 1 + tabs.length) % tabs.length;
		} else if (e.key === 'Home') {
			nextIndex = 0;
		} else if (e.key === 'End') {
			nextIndex = tabs.length - 1;
		}
		e.preventDefault();
		const nextTab = tabs[nextIndex];
		nextTab.focus();
		const nextFormId = nextTab.getAttribute('data-form-id');
		if (nextFormId) {
			selectForm(nextFormId);
		}
	}

	$effect(() => {
		void appState.hasReturn;
		void appState.summary.jurisdictions;
		void appState.deltaCounter;
		let cancelled = false;
		appState.engine
			.listForms()
			.then((forms) => {
				if (cancelled) return;
				availableForms = forms.map((f) => ({
					id: f.id,
					label: FORM_TAB_LABELS[f.id] ?? f.label
				}));
				if (
					availableForms.length > 0 &&
					!availableForms.some((f) => f.id === appState.activeForm)
				) {
					appState.activeForm = availableForms[0].id;
				}
			})
			.catch((err) => {
				if (!cancelled) console.error('Failed to list forms', err);
			});
		return () => {
			cancelled = true;
		};
	});

	$effect(() => {
		const targetForm = appState.activeForm;
		// Re-fetch on deltaCounter or form change
		void appState.deltaCounter;
		loading = true;
		appState.engine
			.getForm({ form: targetForm })
			.then((fv) => {
				formView = fv;
			})
			.catch((err) => {
				console.error('Failed to get form', err);
			})
			.finally(() => {
				loading = false;
			});
	});

	$effect(() => {
		const targetForm = appState.activeForm;
		void availableForms;
		if (!railListEl || !targetForm) return;
		const activeBtn = Array.from(
			railListEl.querySelectorAll<HTMLButtonElement>('[data-form-id]')
		).find((btn) => btn.getAttribute('data-form-id') === targetForm);
		activeBtn?.scrollIntoView?.({ block: 'nearest' });
	});

	const groupedForms = $derived.by(() => {
		const groups: Array<{ id: string; label: string; forms: StateFormMeta[] }> = [];
		const byId: Record<string, { id: string; label: string; forms: StateFormMeta[] }> =
			Object.create(null);
		const jurName = (code: string) => {
			if (code === 'us') return 'Federal';
			if (code === 'ca') return 'California';
			if (code === 'ny') return 'New York';
			if (code === 'il') return 'Illinois';
			return (
				appState.summary.jurisdictions.find((j) => j.id.toLowerCase() === code)?.label ??
				code.toUpperCase()
			);
		};
		for (const f of availableForms) {
			const prefix = (f.id.split('.')[0] ?? 'us').toLowerCase();
			let g = byId[prefix];
			if (!g) {
				g = { id: prefix, label: jurName(prefix), forms: [] };
				byId[prefix] = g;
				groups.push(g);
			}
			g.forms.push(f);
		}
		return groups;
	});

	const filteredGroupedForms = $derived.by(() => {
		const q = formFilter.trim().toLowerCase();
		if (!q) return groupedForms;
		return groupedForms
			.map((group) => {
				const jurMatches = group.label.toLowerCase().includes(q);
				const forms = jurMatches
					? group.forms
					: group.forms.filter(
							(f) => f.label.toLowerCase().includes(q) || f.id.toLowerCase().includes(q)
						);
				return { ...group, forms };
			})
			.filter((group) => group.forms.length > 0);
	});

	function handleExplain(lineId: string) {
		appState.openExplain(lineId);
	}
</script>

<div class="forms-layout">
	<div class="forms-header">
		<div class="forms-title-group">
			<h2 class="forms-title">Computed Form Lines</h2>
			<p class="forms-subtitle">
				Every number is traced line-for-line. Click <span class="badge-hint">Why?</span> on any line to inspect its formula and legal citations.
			</p>
		</div>
	</div>

	<div class="forms-workspace">
		<aside class="forms-rail" aria-label="Tax forms list">
			<div class="forms-filter-wrap">
				<span class="forms-filter-icon" aria-hidden="true">
					<Icon name="search" size={13} />
				</span>
				<input
					type="search"
					class="forms-filter-input"
					bind:value={formFilter}
					placeholder="Filter forms..."
					aria-label="Filter tax forms"
				/>
				{#if formFilter}
					<button
						type="button"
						class="forms-filter-clear"
						aria-label="Clear form filter"
						onclick={() => (formFilter = '')}
					>
						<Icon name="close" size={12} />
					</button>
				{/if}
			</div>

			<div
				class="forms-rail-list"
				role="tablist"
				aria-orientation="vertical"
				aria-label="Tax forms by jurisdiction"
				tabindex="-1"
				bind:this={railListEl}
				onkeydown={handleFormListKeydown}
			>
				{#if filteredGroupedForms.length === 0}
					<div class="forms-rail-empty">
						<span>No matching forms</span>
						<button
							type="button"
							class="btn-clear-filter"
							onclick={() => (formFilter = '')}
						>
							Clear filter
						</button>
					</div>
				{:else}
					{#each filteredGroupedForms as group (group.id)}
						<div class="form-list-group">
							<div class="form-list-group-header">
								<span class="form-list-jur">{group.label}</span>
								<span class="form-list-count tabular-nums">{group.forms.length}</span>
							</div>
							{#each group.forms as f (f.id)}
								{@const parts = splitFormTabLabel(f.label)}
								<button
									type="button"
									role="tab"
									class="form-list-item"
									class:active={appState.activeForm === f.id}
									aria-selected={appState.activeForm === f.id}
									aria-label={f.label}
									data-form-id={f.id}
									title={f.label}
									onclick={() => selectForm(f.id)}
								>
									<span class="form-item-name">{parts.primary}</span>{#if parts.secondary}<span class="form-item-sub">({parts.secondary})</span>{/if}
								</button>
							{/each}
						</div>
					{/each}
				{/if}
			</div>
		</aside>

		<section class="forms-content" aria-label="Selected form lines">
			{#if loading}
				<div class="loading-state">
					<div class="spinner"></div>
					<p>Computing form lines...</p>
				</div>
			{:else if formView}
				<div class="form-card">
					<div class="form-banner">
						<span class="form-name">{formView.title}</span>
						<div class="banner-meta">
							{#if hiddenInternalCount > 0}
								<button
									type="button"
									class="btn-toggle-internal"
									onclick={() => (showInternalLines = !showInternalLines)}
								>
									{showInternalLines
										? `Hide internal worksheets (${hiddenInternalCount})`
										: `Show internal worksheets (${hiddenInternalCount})`}
								</button>
							{/if}
							<span class="lines-count">{displayedLines.length} lines shown</span>
						</div>
					</div>

					<div class="lines-table" role="table" aria-label={formView.title}>
						<div class="table-header" role="row">
							<span class="col col-id" role="columnheader">Line ID</span>
							<span class="col col-label" role="columnheader">Official Description</span>
							<span class="col col-value" role="columnheader">Value</span>
							<span class="col col-action" role="columnheader">Explain</span>
						</div>

						<div class="table-body">
							{#each displayedLines as line (line.id)}
								<div class="table-row" role="row">
									<div class="col col-id" role="cell">
										<code class="line-id-tag" title={line.id}>{line.id}</code>
									</div>
									<div class="col col-label" role="cell">
										<span class="line-desc">{resolveFormLineDescription(line)}</span>
									</div>
									<div class="col col-value" role="cell">
										<span class="line-amount">{formatFormLineValue(line)}</span>
									</div>
									<div class="col col-action" role="cell">
										<button
											type="button"
											class="btn-why"
											onclick={() => handleExplain(line.id)}
											aria-label={`Why line ${line.id} is ${line.value}`}
										>
											Why?
										</button>
									</div>
								</div>
							{/each}
						</div>
					</div>
				</div>
			{/if}
		</section>
	</div>
</div>

<style>
	.forms-layout {
		width: 100%;
		max-width: 1220px;
		margin: 0 auto;
		padding: var(--space-3-5) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.forms-header {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.forms-title-group {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.forms-title {
		margin: 0;
		font-size: var(--text-xl);
		font-weight: var(--weight-heading);
		letter-spacing: var(--tracking-tight);
		color: var(--text-primary);
	}

	.forms-subtitle {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.badge-hint {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		font-weight: 700;
		color: var(--primary);
		background: var(--primary-subtle);
		padding: 1px 5px;
		border-radius: var(--radius-sm);
	}

	.forms-workspace {
		display: grid;
		grid-template-columns: 232px minmax(0, 1fr);
		gap: var(--space-3-5);
		align-items: start;
	}

	.forms-rail {
		position: sticky;
		top: calc(var(--topbar-height) + var(--space-3));
		max-height: calc(100vh - var(--topbar-height) - var(--space-8));
		display: flex;
		flex-direction: column;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		overflow: hidden;
		box-shadow: var(--shadow-xs);
		min-width: 0;
	}

	.forms-filter-wrap {
		position: relative;
		display: flex;
		align-items: center;
		padding: var(--space-2) var(--space-2-5);
		border-bottom: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		gap: var(--space-1-5);
		flex-shrink: 0;
	}

	.forms-filter-icon {
		color: var(--text-muted);
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
	}

	.forms-filter-input {
		flex: 1 1 0;
		min-width: 0;
		height: 26px;
		padding: 0;
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-family: inherit;
		outline: none;
	}

	.forms-filter-input::placeholder {
		color: var(--text-muted);
	}

	.forms-filter-input::-webkit-search-cancel-button {
		display: none;
	}

	.forms-filter-clear {
		width: 22px;
		height: 22px;
		min-width: 22px;
		min-height: 22px;
		padding: 0;
		border: none;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text-muted);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
		flex-shrink: 0;
	}

	.forms-filter-clear:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.forms-rail-list {
		flex: 1 1 auto;
		min-height: 0;
		overflow-y: auto;
		overflow-x: hidden;
		padding: var(--space-1-5) 0;
	}

	.form-list-group + .form-list-group {
		margin-top: var(--space-1-5);
		padding-top: var(--space-1-5);
		border-top: 1px solid var(--border-subtle);
	}

	.form-list-group-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--space-1) var(--space-3);
	}

	.form-list-jur {
		font-size: 10.5px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--text-muted);
	}

	.form-list-count {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-size: 10.5px;
		color: var(--text-muted);
	}

	.form-list-item {
		width: 100%;
		min-width: 0;
		min-height: 30px;
		padding: 5px var(--space-3);
		border: none;
		border-radius: 0;
		background: transparent;
		color: var(--text-secondary);
		text-align: left;
		cursor: pointer;
		display: flex;
		flex-direction: column;
		align-items: stretch;
		gap: 1px;
		line-height: 1.25;
		overflow: hidden;
		transition: background-color 0.12s ease, color 0.12s ease;
	}

	.form-list-item:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.form-list-item.active {
		background: var(--primary-subtle);
		color: var(--primary);
		box-shadow: inset 3px 0 0 var(--primary);
	}

	.form-item-name {
		display: block;
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.form-item-sub {
		display: block;
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: 11px;
		font-weight: 500;
		color: var(--text-muted);
	}

	.form-list-item.active .form-item-sub {
		color: var(--primary-hover);
		opacity: 1;
	}

	.forms-rail-empty {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-5) var(--space-3);
		font-size: var(--text-xs);
		color: var(--text-muted);
		text-align: center;
	}

	.btn-clear-filter {
		padding: 3px var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-clear-filter:hover {
		background: var(--bg-surface-sunken);
	}

	.forms-content {
		min-width: 0;
	}

	.form-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		overflow: hidden;
		box-shadow: var(--shadow-sm);
	}

	.form-banner {
		padding: var(--space-2-5) var(--space-4);
		background: var(--bg-surface-sunken);
		border-bottom: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.form-name {
		font-weight: 700;
		font-size: var(--text-sm);
		color: var(--text-primary);
	}

	.banner-meta {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.btn-toggle-internal {
		padding: 3px var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-toggle-internal:hover {
		border-color: var(--primary);
		color: var(--primary);
	}

	.lines-count {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.lines-table {
		display: flex;
		flex-direction: column;
	}

	.table-header {
		display: grid;
		grid-template-columns: minmax(145px, 185px) minmax(0, 1fr) minmax(96px, 118px) 66px;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-4);
		background: var(--bg-surface);
		border-bottom: 1px solid var(--border-subtle);
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
		position: sticky;
		top: 0;
		z-index: 2;
	}

	.table-row {
		display: grid;
		grid-template-columns: minmax(145px, 185px) minmax(0, 1fr) minmax(96px, 118px) 66px;
		gap: var(--space-3);
		padding: var(--space-1-5) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
		align-items: center;
		transition: background-color 0.12s ease;
	}

	.col-id {
		min-width: 0;
		overflow: hidden;
	}

	.col-value {
		text-align: right;
		min-width: 0;
	}

	.col-action {
		display: flex;
		justify-content: flex-end;
	}

	.table-row:hover {
		background: var(--bg-hover);
	}

	.table-row:last-child {
		border-bottom: none;
	}

	.line-id-tag {
		display: inline-block;
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		background: var(--bg-surface-sunken);
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-subtle);
	}

	.col-label {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-width: 0;
	}

	.line-desc {
		font-size: var(--text-sm);
		color: var(--text-primary);
		line-height: 1.4;
	}

	.line-amount {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-size: var(--text-sm);
		font-weight: var(--weight-num);
		color: var(--text-primary);
	}

	.btn-why {
		padding: var(--space-1) var(--space-3);
		border-radius: var(--radius-full);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition: all 0.15s ease;
	}

	.btn-why:hover {
		background: var(--primary);
		border-color: var(--primary);
		color: var(--primary-contrast);
	}

	.loading-state {
		display: flex;
		flex-direction: column;
		align-items: center;
		padding: var(--space-12);
		color: var(--text-muted);
	}

	.spinner {
		width: 32px;
		height: 32px;
		border: 3px solid var(--border-subtle);
		border-top-color: var(--primary);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
		margin-bottom: var(--space-3);
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@media (max-width: 1020px) {
		.forms-layout {
			padding: var(--space-3) var(--space-3-5);
		}

		.forms-workspace {
			grid-template-columns: 1fr;
		}

		.forms-rail {
			position: static;
			max-height: 210px;
		}
	}

	@media (max-width: 720px) {
		.forms-layout {
			padding: var(--space-2-5) var(--space-3);
		}

		.table-header {
			display: none;
		}

		.table-row {
			grid-template-columns: minmax(0, 1fr) auto auto;
			grid-template-areas:
				'id value action'
				'label label label';
			gap: var(--space-1) var(--space-2);
			padding: var(--space-2) var(--space-3);
		}

		.col-id {
			grid-area: id;
		}

		.col-label {
			grid-area: label;
		}

		.col-value {
			grid-area: value;
		}

		.col-action {
			grid-area: action;
		}

		.line-desc {
			font-size: var(--text-xs);
		}

		.line-amount {
			font-size: var(--text-xs);
		}

		.btn-why {
			padding: 3px var(--space-2-5);
		}
	}
</style>
