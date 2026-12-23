<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import type { Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';

	interface Props {
		mode: 'other_income' | 'retirement_income';
		questions: Question[];
		disabled?: boolean;
	}

	let { mode, questions, disabled = false }: Props = $props();

	const form1099gDocs = $derived(
		appState.progressDocuments.filter((d) => d.kind.toLowerCase() === '1099-g')
	);
	const stateRefundTotalCents = $derived(
		form1099gDocs.reduce((sum, d) => sum + moneyToCents(d.data.box2_state_refund ?? '0'), 0n)
	);
	const retirementDocs = $derived(
		appState.progressDocuments.filter(
			(d) => d.kind.toLowerCase() === '1099-r' || d.kind.toLowerCase() === 'ssa-1099'
		)
	);

	const priorItemizedQ = $derived(
		questions.find((q) => q.fact === 'us.prior_year.itemized_deductions') ?? null
	);
	const otherIncomeRest = $derived(
		questions.filter((q) => q.fact !== 'us.prior_year.itemized_deductions')
	);
</script>

<div class="guided-surface" data-testid={mode === 'other_income' ? 'other-income-guided-topic' : 'retirement-income-guided-topic'}>
	{#if mode === 'other_income'}
		<section class="guided-section">
			<div class="section-head-row">
				<div>
					<h4 class="section-kicker">1. State &amp; Local Tax Refunds (Form 1099-G Box 2)</h4>
					<p class="section-copy">
						{#if stateRefundTotalCents > 0n}
							You entered <strong>{formatMoney(centsToMoney(stateRefundTotalCents))}</strong> in state/local tax refunds on Form 1099-G.
							Tell us whether you itemized deductions last year so we know if it is taxable.
						{:else}
							If you received a state income tax refund last year (Form 1099-G Box 2), it is usually <strong>not taxable</strong> if you took the Standard Deduction last year.
						{/if}
					</p>
				</div>
				<div class="inline-actions">
					<button
						type="button"
						class="btn btn-secondary btn-sm"
						onclick={() => appState.openDocumentsSection('income')}
					>
						<Icon name="document" size={14} />
						<span>Open 1099-G Documents</span>
					</button>
				</div>
			</div>

			<GuidedExample title="Example: Is my state tax refund taxable?">
				<p>
					If you took the <strong>Standard Deduction</strong> on your {appState.taxYear - 1} federal return
					(true for ~90% of taxpayers), your state tax refund is <strong>tax-free</strong> — answer <strong>No</strong> below.
					Only taxpayers who itemized deductions (Schedule A) and deducted state income taxes last year may owe tax on part of a refund.
				</p>
			</GuidedExample>

			{#if priorItemizedQ}
				<div class="guided-questions-12">
					<QuestionRenderer question={priorItemizedQ} />
				</div>
			{/if}
		</section>

		<section class="guided-section">
			<h4 class="section-kicker">2. Other Schedule 1 Income &amp; Crypto Rewards</h4>
			<p class="section-copy">
				Use these fields for gambling/other Schedule 1 items not already on a W-2 or 1099.
				Looking to report a <strong>crypto sale or swap</strong>? Enter it under Stocks &amp; Crypto instead.
			</p>
			<div class="inline-actions">
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					{disabled}
					onclick={() =>
						appState.openGuidedTopic('income', 'investments', appState.isMock ? 'income' : 'federal')}
				>
					<span>Enter Crypto / Stock Sales in Investments →</span>
				</button>
			</div>

			{#if otherIncomeRest.length > 0}
				<div class="guided-questions-12">
					{#each otherIncomeRest as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
		</section>
	{:else}
		<!-- retirement_income -->
		<section class="guided-section">
			<div class="section-head-row">
				<div>
					<h4 class="section-kicker">1. Your Retirement &amp; Social Security Statements (1099-R / SSA-1099)</h4>
					<p class="section-copy">
						{#if retirementDocs.length > 0}
							You have <strong>{retirementDocs.length}</strong> retirement/Social Security {retirementDocs.length === 1 ? 'statement' : 'statements'} entered.
							Only fill in the extra questions below if an early-distribution penalty exception or special adjustment applies.
						{:else}
							Start by adding your Form 1099-R (401(k)/IRA/pension) or Form SSA-1099 (Social Security) in Tax Documents.
							Leave the questions below blank if you had no retirement distributions or exceptions.
						{/if}
					</p>
				</div>
				<div class="inline-actions">
					{#each retirementDocs as doc (doc.id)}
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							onclick={() => appState.openDocumentsSection('income')}
						>
							{doc.title || doc.kind.toUpperCase()}
						</button>
					{/each}
					<button
						type="button"
						class="btn btn-secondary btn-sm"
						onclick={() => appState.openDocumentsSection('income')}
					>
						<Icon name="document" size={14} />
						<span>Manage 1099-R / SSA-1099</span>
					</button>
				</div>
			</div>

			<GuidedExample title="Example: Direct rollover, Backdoor Roth, Mega Backdoor Roth &amp; early withdrawal">
				<p>
					<strong>Direct 401(k) / Mega Backdoor Roth rollover (Form 1099-R Box 7 code G, IRA/SEP/SIMPLE unchecked, Box 2a = $0):</strong>
					Not taxable and no 10% early withdrawal penalty — just enter the 1099-R in Tax Documents (no Form 8606 needed).
				</p>
				<p>
					<strong>Backdoor Roth IRA conversion (Form 1099-R):</strong>
					Check <em>Converted to a Roth IRA (Form 8606)</em> directly on each person’s Form 1099-R in
					<em>Tax Documents → Income</em> to enter their Traditional IRA contribution, prior-year basis, and
					Dec 31 balance right on that form.
				</p>
				<p>
					<strong>Early distribution before age 59½ (Box 7 code 1):</strong> Subject to a 10% Form 5329
					additional tax unless an IRS exception applies (such as qualified higher education, first-time home
					purchase up to $10,000 from an IRA, or unreimbursed medical expenses).
				</p>
			</GuidedExample>

			<div class="inline-actions">
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					{disabled}
					onclick={() =>
						appState.openGuidedTopic(
							'deductions',
							'retirement_contrib',
							appState.isMock ? 'deductions' : 'federal'
						)}
				>
					<span>Open Backdoor Roth IRA / Form 8606 Guide →</span>
				</button>
			</div>
		</section>

		{#if questions.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">2. Additional Retirement &amp; Social Security Adjustments</h4>
				<div class="guided-questions-12">
					{#each questions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</section>
		{/if}
	{/if}
</div>

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-3-5);
	}

	.guided-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.guided-section:first-child {
		padding-top: 0;
		border-top: none;
	}

	.section-head-row {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2-5);
	}

	.section-kicker {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.section-copy {
		margin: var(--space-1) 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.inline-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	@media (max-width: 720px) {
		.guided-questions-12 {
			grid-template-columns: 1fr;
		}
	}
</style>
