<script lang="ts">
	import { appState } from '../engine/state.svelte';
	import { TauriEngine } from '../engine/tauri';
	import { MockEngine } from '../engine/mock';
	import { computeIncomeDocCardSummary } from '../engine/hubAmounts';
	import { topicsForStage } from '../engine/guided';
	import { stageAttentionItems, type AttentionItem } from '../engine/progress';
	import type { InterviewPage, TaxDocument } from '../engine/types';
	import AttentionBanner from './AttentionBanner.svelte';
	import Icon from './Icon.svelte';
	import TopicHub from './TopicHub.svelte';

	interface Props {
		page: InterviewPage;
		loading: boolean;
		fieldsetDisabled: boolean;
		onPrevStage: () => void;
		onNextStage: () => void;
	}

	let { page, loading, fieldsetDisabled, onPrevStage, onNextStage }: Props = $props();

	let documents = $state<TaxDocument[]>([]);

	$effect(() => {
		void appState.deltaCounter;
		if (appState.engine instanceof TauriEngine) {
			let cancelled = false;
			appState.engine
				.getDocuments()
				.then((list) => {
					if (!cancelled) documents = list;
				})
				.catch(() => {
					if (!cancelled) documents = [];
				});
			return () => {
				cancelled = true;
			};
		}
		if (appState.engine instanceof MockEngine) {
			documents = appState.engine.getDocuments();
		}
	});

	const DOC_CARDS = [
		{
			kind: 'w2',
			title: 'W-2 Wages',
			subtitle: 'Employment income and federal/state tax withheld',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-int',
			title: '1099-INT Interest',
			subtitle: 'Bank interest and Treasury savings bond interest',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-div',
			title: '1099-DIV Dividends',
			subtitle: 'Ordinary, qualified, and capital gain dividends',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-r',
			title: '1099-R Retirement',
			subtitle: 'IRA, 401(k), pension, and annuity distributions',
			emptyHint: '+ Add'
		},
		{
			kind: 'ssa-1099',
			title: 'SSA-1099 Social Security',
			subtitle: 'Social Security retirement or disability benefits',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-g',
			title: '1099-G Government Payments',
			subtitle: 'Unemployment compensation and prior state refunds',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-nec',
			title: '1099-NEC & MISC',
			subtitle: 'Freelance nonemployee pay, rents, and royalties',
			emptyHint: '+ Add'
		},
		{
			kind: '1099-b',
			title: '1099-B Stock Sales (CSV)',
			subtitle: 'Import brokerage capital gains & losses from a CSV export',
			emptyHint: 'Import →'
		}
	];
	const incomeBuckets = $derived(
		topicsForStage('income', page.questions, page.groups, appState.taxYear)
	);
	const incomeAttentionItems = $derived(
		stageAttentionItems({
			stage: 'income',
			page,
			buckets: incomeBuckets,
			diagnostics: appState.diagnostics,
			docs: documents.length > 0 ? documents : appState.progressDocuments,
			docCount: Math.max(documents.length, appState.progress.documents.income),
			jurisdictions: appState.summary.jurisdictions
		})
	);

	function handleAttentionAction(item: AttentionItem) {
		if (item.documentTarget) {
			appState.openDocumentTarget(
				item.documentTarget.kind,
				item.documentTarget.index,
				item.documentTarget.boxKey
			);
			return;
		}
		appState.jumpToFix(item.diagnostic);
	}
</script>

<div class="income-hub">
	{#if !appState.activeTopic}
		<div class="hub-banner">
			<div>
				<h2 class="hub-title">Wages & Income</h2>
				<p class="hub-sub">
					Start with the W-2 and 1099 forms you received in the mail, then review only the extra income
					topics that apply to your household.
				</p>
			</div>
		</div>

		{#if incomeAttentionItems.length > 0}
			<AttentionBanner items={incomeAttentionItems} onaction={handleAttentionAction} />
		{/if}

		<section class="forms-section" aria-label="Tax Forms Quick Entry">
			<div class="section-row">
				<h3 class="section-heading">Your Tax Documents ({documents.length} entered)</h3>
				<div class="section-actions">
					<button
						type="button"
						class="btn-secondary-sm"
						onclick={() => appState.openDocumentsSection('import')}
					>
						<Icon name="sparkles" size={13} />
						<span>Import PDFs with AI</span>
					</button>
					<button
						type="button"
						class="btn-primary-sm"
						onclick={() => appState.openDocumentsSection('income')}
					>
						Open Tax Documents Editor →
					</button>
				</div>
			</div>

			<div class="doc-grid">
				{#each DOC_CARDS as card (card.kind)}
					{@const summary = computeIncomeDocCardSummary(card.kind, documents)}
					<button
						type="button"
						class="doc-summary-card"
						class:has-docs={summary.count > 0}
						onclick={() => appState.openDocumentsSection('income')}
					>
						<div class="doc-card-top">
							<span class="doc-card-title">{card.title}</span>
							{#if summary.count > 0}
								<span class="doc-count-pill">{summary.count} entered</span>
							{:else}
								<span class="doc-add-hint">{card.emptyHint}</span>
							{/if}
						</div>
						<p class="doc-card-sub">{card.subtitle}</p>
						{#if summary.formatted}
							<div class="doc-card-amount tabular-nums" data-testid={`doc-amount-${card.kind}`}>
								{#if summary.prefix}<span class="doc-amount-prefix">{summary.prefix}</span> {/if}{summary.formatted}
							</div>
						{/if}
					</button>
				{/each}
			</div>
		</section>
	{/if}

	<TopicHub
		stage="income"
		{page}
		{loading}
		{fieldsetDisabled}
		hideStageAttentionBanner={true}
		{onPrevStage}
		prevStageLabel="← Back to Personal & Family"
		{onNextStage}
		nextStageLabel="Continue to Deductions & Credits →"
	/>
</div>

<style>
	.income-hub {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.hub-banner {
		padding: 0 0 var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.hub-title {
		margin: 0 0 2px 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.hub-sub {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.forms-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.section-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.section-heading {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.section-actions {
		display: inline-flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.btn-secondary-sm {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-secondary-sm:hover {
		background: var(--primary-subtle);
		border-color: var(--primary);
	}

	.btn-primary-sm {
		padding: var(--space-1) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--primary);
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.doc-grid {
		display: grid;
		grid-template-columns: repeat(4, minmax(0, 1fr));
		gap: var(--space-2);
	}

	@media (max-width: 1100px) {
		.doc-grid {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (max-width: 520px) {
		.doc-grid {
			grid-template-columns: 1fr;
		}
	}

	.doc-summary-card {
		text-align: left;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2) var(--space-2-5);
		cursor: pointer;
		display: flex;
		flex-direction: column;
		gap: 2px;
		transition: border-color 0.15s ease;
	}

	.doc-summary-card.has-docs {
		border-color: var(--refund);
	}

	.doc-summary-card:hover,
	.doc-summary-card.has-docs:hover {
		border-color: var(--primary);
	}

	.doc-card-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.doc-card-title {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.doc-count-pill {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		color: var(--refund);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.doc-add-hint {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--primary);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.doc-card-sub {
		margin: 0;
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.doc-card-amount {
		margin-top: auto;
		padding-top: var(--space-1);
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-size: var(--text-xs);
		font-weight: var(--weight-num);
		color: var(--refund);
		line-height: 1.25;
	}

	.doc-amount-prefix {
		font-family: var(--font-sans);
		font-weight: 500;
		color: var(--text-secondary);
		margin-right: 0.35em;
	}
</style>
