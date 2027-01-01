<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import { normalizeInterviewPage, resolveFactTarget } from '../engine/guided';
	import type { Question } from '../engine/types';

	interface PaletteItem {
		id: string;
		title: string;
		category: 'Screen' | 'Interview' | 'Form Line' | 'Field' | 'Action';
		detail?: string;
		action: () => void;
	}

	interface SearchableField {
		section: string;
		question: Question;
	}

	const STATE_INTERVIEW_SECTIONS: Record<string, string> = {
		ca: 'california',
		ny: 'new_york'
	};

	let query = $state('');
	let selectedIndex = $state(0);
	let inputEl: HTMLInputElement | null = $state(null);
	let searchableFields = $state<SearchableField[]>([]);

	const allItems: PaletteItem[] = [
		// Screens
		{
			id: 'screen-interview',
			title: 'Guided Interview',
			category: 'Screen',
			detail: 'Step-by-step interview questions',
			action: () => {
				appState.activeScreen = 'interview';
			}
		},
		{
			id: 'screen-documents',
			title: 'Tax Documents (W-2 & 1099)',
			category: 'Screen',
			detail: 'Enter and review paper W-2 and 1099 documents',
			action: () => {
				appState.activeScreen = 'documents';
			}
		},
		{
			id: 'screen-forms',
			title: 'Forms View',
			category: 'Screen',
			detail: 'Browse Form 1040 and active state return lines',
			action: () => {
				appState.activeScreen = 'forms';
			}
		},
		{
			id: 'screen-review',
			title: 'Review & Audit',
			category: 'Screen',
			detail: 'Audit checks, errors, and warnings',
			action: () => {
				appState.activeScreen = 'review';
			}
		},
		{
			id: 'screen-export',
			title: 'Export PDF',
			category: 'Screen',
			detail: 'Generate filled official PDF forms for verification and reference',
			action: () => {
				appState.activeScreen = 'export';
			}
		},
		{
			id: 'screen-welcome',
			title: 'Start / Open Return',
			category: 'Screen',
			detail: 'Return settings, tax years, state selection',
			action: () => {
				appState.activeScreen = 'welcome';
			}
		},

		// Interview Sections
		{
			id: 'sec-personal',
			title: 'Personal & Family (Life Events & Filing Status)',
			category: 'Interview',
			detail: 'Name, life events (newborn, marriage/divorce, bereavement), filing status',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'personal';
				} else {
					appState.openGuidedStage('personal', 'federal');
				}
			}
		},
		{
			id: 'sec-income',
			title: 'Wages & Income (W-2, 1099s, Business, Rentals)',
			category: 'Interview',
			detail: 'Tax documents, Schedule C, Schedule E, investments, retirement',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'income';
				} else {
					appState.openGuidedStage('income', 'federal');
				}
			}
		},
		{
			id: 'sec-deductions',
			title: 'Deductions & Credits (Standard vs Itemized, Education, EIC)',
			category: 'Interview',
			detail: 'Mortgage/SALT, charity, HSA, Form 8863, dependent care',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'deductions';
				} else {
					appState.openGuidedStage('deductions', 'federal');
				}
			}
		},
		{
			id: 'sec-other',
			title: 'Other Taxes & Payments (Estimated, Foreign)',
			category: 'Interview',
			detail: 'Payments, Form 2210, foreign tax credit, Schedule B Part III',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'credits';
				} else {
					appState.openGuidedStage('other', 'federal');
				}
			}
		},
		{
			id: 'sec-state-ca',
			title: 'California State Return',
			category: 'Interview',
			detail: 'CA residency, health coverage, renter credit, use tax',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'state_ca';
				} else {
					appState.openGuidedStage('state', 'california');
				}
			}
		},
		{
			id: 'sec-state-ny',
			title: 'New York State Return',
			category: 'Interview',
			detail: 'NY residency, county, school district, NYC/Yonkers',
			action: () => {
				if (appState.isMock) {
					appState.activeScreen = 'interview';
					appState.activeInterviewSection = 'state_ny';
				} else {
					appState.openGuidedStage('state', 'new_york');
				}
			}
		},
		{
			id: 'act-advanced-fields',
			title: 'Search & Edit All Tax Fields',
			category: 'Action',
			detail: 'Browse specialty IRS/state inputs and form overrides',
			action: () => {
				appState.activeScreen = 'interview';
				if (appState.isMock && !appState.activeInterviewSection) {
					appState.activeInterviewSection = 'personal';
				} else if (!appState.isMock && appState.activeInterviewSection === 'personal') {
					appState.activeInterviewSection = 'federal';
				}
				appState.advancedSearchQuery = query.trim();
				appState.advancedDrawerOpen = true;
			}
		},

		// Form Lines
		{
			id: 'line-1040-1z',
			title: 'Form 1040 Line 1z: Total Wages',
			category: 'Form Line',
			detail: 'W-2 Wages & salary total',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'us.f1040';
				appState.openExplain('us.f1040.l1z');
			}
		},
		{
			id: 'line-1040-11',
			title: 'Form 1040 Line 11: Adjusted Gross Income (AGI)',
			category: 'Form Line',
			detail: 'Total income minus adjustments',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'us.f1040';
				appState.openExplain('us.f1040.l11');
			}
		},
		{
			id: 'line-1040-15',
			title: 'Form 1040 Line 15: Taxable Income',
			category: 'Form Line',
			detail: 'AGI minus standard deduction',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'us.f1040';
				appState.openExplain('us.f1040.l15');
			}
		},
		{
			id: 'line-1040-16',
			title: 'Form 1040 Line 16: Tax',
			category: 'Form Line',
			detail: 'Income tax computed from tax table',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'us.f1040';
				appState.openExplain('us.f1040.l16');
			}
		},
		{
			id: 'line-1040-34',
			title: 'Form 1040 Line 34: Federal Refund',
			category: 'Form Line',
			detail: 'Total payments minus total tax',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'us.f1040';
				appState.openExplain('us.f1040.l34');
			}
		},
		{
			id: 'line-ca-13',
			title: 'CA Form 540 Line 13: California AGI',
			category: 'Form Line',
			detail: 'California adjusted gross income',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'ca.f540';
			}
		},
		{
			id: 'line-ca-111',
			title: 'CA Form 540 Line 111: Amount You Owe',
			category: 'Form Line',
			detail: 'California balance due with voucher FTB 3582',
			action: () => {
				appState.activeScreen = 'forms';
				appState.activeForm = 'ca.f540';
				appState.openExplain('ca.f540.l111');
			}
		},

		// Actions
		{
			id: 'act-theme',
			title: 'Toggle Light / Dark Mode',
			category: 'Action',
			detail: 'Switch visual appearance',
			action: () => {
				appState.toggleTheme();
			}
		},
		{
			id: 'act-undo',
			title: 'Undo Last Edit',
			category: 'Action',
			detail: 'Revert the most recent change',
			action: () => {
				appState.undo();
			}
		}
	];

	const activeJurisdictionIds = $derived(
		new Set(appState.summary.jurisdictions.map((j) => j.id.toLowerCase()))
	);

	const scopedItems = $derived(
		allItems.filter((item) => {
			if (item.id === 'sec-state-ca' || item.id.startsWith('line-ca-')) {
				return activeJurisdictionIds.has('ca');
			}
			if (item.id === 'sec-state-ny') {
				return activeJurisdictionIds.has('ny');
			}
			if (!appState.hasReturn && !appState.isMock && item.id !== 'screen-welcome' && item.id !== 'act-theme') {
				return false;
			}
			return true;
		})
	);

	const filteredItems = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (q === '') return scopedItems;

		const navMatches = scopedItems.filter(
			(item) =>
				item.title.toLowerCase().includes(q) ||
				item.category.toLowerCase().includes(q) ||
				(item.detail && item.detail.toLowerCase().includes(q))
		);

		const rankedFields: { entry: SearchableField; rank: number }[] = [];
		for (const entry of searchableFields) {
			const item = entry.question;
			const labelLower = item.label.toLowerCase();
			const factLower = item.fact.toLowerCase();
			const topicLower = item.topic?.toLowerCase() ?? '';
			const citeLower = item.citation?.toLowerCase() ?? '';
			let rank = -1;
			if (factLower === q || labelLower.startsWith(q)) rank = 0;
			else if (labelLower.includes(q)) rank = 1;
			else if (factLower.includes(q)) rank = 2;
			else if (topicLower.includes(q) || citeLower.includes(q)) rank = 3;
			if (rank >= 0) rankedFields.push({ entry, rank });
		}
		rankedFields.sort((a, b) => a.rank - b.rank);

		const fieldItems: PaletteItem[] = rankedFields.slice(0, 25).map(({ entry }) => ({
			id: `field-${entry.section}-${entry.question.fact}`,
			title: entry.question.label,
			category: 'Field',
			detail: entry.question.citation
				? `${entry.question.fact} · ${entry.question.citation}`
				: entry.question.fact,
			action: () => openFieldResult(entry)
		}));

		return [...fieldItems, ...navMatches];
	});

	function openFieldResult(entry: SearchableField) {
		const { section, question } = entry;
		if (!question.advanced && !appState.isMock) {
			const target = resolveFactTarget(question.fact, false);
			appState.activeScreen = 'interview';
			appState.activeInterviewSection = target.section || section;
			appState.activeGuidedStage = target.stage;
			if (target.personalStep !== undefined) {
				appState.activePersonalStep = target.personalStep;
			}
			if (target.topic && target.topic !== 'state_core') {
				appState.activeTopic = target.topic;
				appState.enabledTopics = { ...appState.enabledTopics, [target.topic]: true };
			} else {
				appState.activeTopic = null;
			}
			appState.focusFactId = question.fact;
			appState.advancedDrawerOpen = false;
			return;
		}
		appState.activeScreen = 'interview';
		appState.activeInterviewSection = section;
		appState.advancedSearchQuery = question.fact;
		appState.advancedDrawerOpen = true;
	}

	$effect(() => {
		if (!appState.commandPaletteOpen) return;
		query = '';
		selectedIndex = 0;
		setTimeout(() => inputEl?.focus(), 50);

		if (!appState.hasReturn && !appState.isMock) {
			searchableFields = [];
			return;
		}

		let cancelled = false;
		const sections = appState.isMock
			? ['personal', 'income', 'deductions', 'credits', 'state_ca']
			: [
					'federal',
					...appState.summary.jurisdictions
						.filter((j) => j.id !== 'us')
						.map((j) => STATE_INTERVIEW_SECTIONS[j.id] ?? j.id)
				];

		Promise.all(
			sections.map(async (section) => {
				try {
					const raw = await appState.engine.getInterview({ section });
					const normalized = appState.isMock ? raw : normalizeInterviewPage(raw, appState.taxYear);
					return normalized.questions.map((question) => ({ section, question }));
				} catch {
					return [] as SearchableField[];
				}
			})
		).then((batches) => {
			if (cancelled) return;
			const seen: Record<string, true> = Object.create(null);
			const combined: SearchableField[] = [];
			for (const batch of batches) {
				for (const item of batch) {
					if (!seen[item.question.fact]) {
						seen[item.question.fact] = true;
						combined.push(item);
					}
				}
			}
			searchableFields = combined;
		});

		return () => {
			cancelled = true;
		};
	});

	$effect(() => {
		const count = filteredItems.length;
		if (selectedIndex >= count) {
			selectedIndex = 0;
		}
	});

	function handleKeyDown(e: KeyboardEvent) {
		// Global shortcut Ctrl+K or Cmd+K
		if ((e.ctrlKey || e.metaKey) && e.key === 'k') {
			e.preventDefault();
			appState.commandPaletteOpen = !appState.commandPaletteOpen;
			return;
		}

		if (!appState.commandPaletteOpen) return;

		if (e.key === 'Escape') {
			e.preventDefault();
			appState.commandPaletteOpen = false;
		} else if (e.key === 'ArrowDown') {
			e.preventDefault();
			selectedIndex = (selectedIndex + 1) % Math.max(1, filteredItems.length);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			selectedIndex = (selectedIndex - 1 + filteredItems.length) % Math.max(1, filteredItems.length);
		} else if (e.key === 'Enter') {
			e.preventDefault();
			if (filteredItems[selectedIndex]) {
				executeItem(filteredItems[selectedIndex]);
			}
		}
	}

	function executeItem(item: PaletteItem) {
		appState.commandPaletteOpen = false;
		item.action();
	}
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if appState.commandPaletteOpen}
	<div class="palette-backdrop" onclick={() => (appState.commandPaletteOpen = false)} aria-hidden="true"></div>
	<div
		class="palette-modal"
		role="dialog"
		aria-modal="true"
		aria-label="Search"
	>
		<div class="palette-search">
			<span class="search-icon" aria-hidden="true"><Icon name="search" /></span>
			<input
				bind:this={inputEl}
				type="text"
				class="palette-input"
				placeholder="Search sections, forms, or tax topics (e.g. W-2, mortgage, child credit)..."
				bind:value={query}
				aria-label="Search tax fields, forms, and sections"
			/>
			<button type="button" class="palette-esc" onclick={() => (appState.commandPaletteOpen = false)}>ESC</button>
		</div>

		<div class="palette-list" role="listbox" aria-label="Search results">
			{#if filteredItems.length === 0}
				<div class="no-results">No matches found for "{query}"</div>
			{:else}
				{#each filteredItems as item, idx (item.id)}
					<button
						type="button"
						class="palette-item"
						class:selected={idx === selectedIndex}
						role="option"
						aria-selected={idx === selectedIndex}
						onclick={() => executeItem(item)}
						onmouseenter={() => (selectedIndex = idx)}
					>
						<div class="item-main">
							<span class="item-title">{item.title}</span>
							{#if item.detail}
								<span class="item-detail">{item.detail}</span>
							{/if}
						</div>
						<span class="item-badge">{item.category}</span>
					</button>
				{/each}
			{/if}
		</div>

		<div class="palette-footer">
			<span class="tip"><kbd>↑</kbd> <kbd>↓</kbd> to navigate</span>
			<span class="tip"><kbd>↵</kbd> to select</span>
			<span class="tip"><kbd>ESC</kbd> to close</span>
		</div>
	</div>
{/if}

<style>
	.palette-backdrop {
		position: fixed;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		background: rgba(0, 0, 0, 0.5);
		backdrop-filter: blur(2px);
		z-index: 200;
	}

	.palette-modal {
		position: fixed;
		top: 15vh;
		left: 50%;
		transform: translateX(-50%);
		width: 620px;
		max-width: 90vw;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-xl);
		z-index: 201;
		display: flex;
		flex-direction: column;
		overflow: hidden;
		animation: popIn 0.15s ease-out;
	}

	@keyframes popIn {
		from {
			opacity: 0;
			transform: translate(-50%, -10px) scale(0.98);
		}
		to {
			opacity: 1;
			transform: translate(-50%, 0) scale(1);
		}
	}

	.palette-search {
		display: flex;
		align-items: center;
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
		gap: var(--space-2);
	}

	.search-icon {
		font-size: var(--text-base);
		opacity: 0.6;
	}

	.palette-input {
		flex: 1;
		font-size: var(--text-base);
		border: none;
		background: transparent;
		color: var(--text-primary);
		outline: none;
	}

	.palette-esc {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		cursor: pointer;
	}

	.palette-list {
		max-height: 380px;
		overflow-y: auto;
		padding: var(--space-2);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.palette-item {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		border: none;
		background: transparent;
		cursor: pointer;
		text-align: left;
		transition: background-color 0.1s ease;
		width: 100%;
		gap: var(--space-3);
	}

	.palette-item.selected {
		background: var(--primary-subtle);
	}

	.item-main {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.item-title {
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-primary);
	}

	.item-detail {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.item-badge {
		font-size: var(--text-2xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		border: 1px solid var(--border-subtle);
	}

	.no-results {
		padding: var(--space-6);
		text-align: center;
		color: var(--text-muted);
		font-size: var(--text-sm);
	}

	.palette-footer {
		padding: var(--space-2) var(--space-4);
		background: var(--bg-surface-sunken);
		border-top: 1px solid var(--border-subtle);
		display: flex;
		gap: var(--space-4);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.tip kbd {
		font-family: var(--font-mono);
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: 2px;
		padding: 1px 4px;
	}
</style>
