<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import { isQuestionAnswered } from '../../engine/guided';
	import type { Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';

	interface Props {
		questions: Question[];
		disabled?: boolean;
	}

	let { questions, disabled = false }: Props = $props();

	let liveTotals = $state({ totalTax: '0.00', totalPayments: '0.00' });

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.f1040.l24' }).catch(() => ({ value: '0.00' })),
			appState.engine.explain({ id: 'us.f1040.l33' }).catch(() => ({ value: '0.00' }))
		]).then(([tax, payments]) => {
			if (!cancelled) {
				liveTotals = {
					totalTax: tax.value ?? '0.00',
					totalPayments: payments.value ?? '0.00'
				};
			}
		});
		return () => {
			cancelled = true;
		};
	});

	const federalRefundOrOwedCents = $derived.by(() => {
		const us = appState.summary.jurisdictions.find((j) => j.id === 'us');
		const raw = us?.refund_or_owed ?? '0.00';
		const isNeg = raw.startsWith('-');
		const clean = raw.replace(/^[+-]/, '');
		const cents = moneyToCents(clean || '0');
		return isNeg ? -cents : cents;
	});

	function isNonZeroAnswered(q: Question): boolean {
		if (!isQuestionAnswered(q)) return false;
		if (q.kind === 'money' && typeof q.value === 'string') {
			return moneyToCents(q.value) !== 0n;
		}
		return true;
	}

	const mainQuestions = $derived(
		questions.filter(
			(q) =>
				!q.fact.startsWith('us.prior.') &&
				!q.fact.startsWith('us.f2210.') &&
				q.fact !== 'us.payment.amount_enclosed'
		)
	);
	const priorSafeHarborQuestions = $derived(
		questions.filter((q) => q.fact.startsWith('us.prior.') || q.fact.startsWith('us.f2210.'))
	);
	const checkEnclosedQuestions = $derived(
		questions.filter((q) => q.fact === 'us.payment.amount_enclosed')
	);

	const focus = $derived(appState.focusFactId);
	const owedAtLeast1000 = $derived(federalRefundOrOwedCents <= -100_000n);
	const isOwingBalance = $derived(federalRefundOrOwedCents < 0n);
	const showCheckDirectly = $derived(
		isOwingBalance || checkEnclosedQuestions.some((q) => isNonZeroAnswered(q) || focus === q.fact)
	);
	const priorOpenByDefault = $derived(
		owedAtLeast1000 || priorSafeHarborQuestions.some((q) => isQuestionAnswered(q) || focus === q.fact)
	);
</script>

<div class="guided-surface" data-testid="payments-guided-topic" aria-disabled={disabled}>
	<LiveCalcStrip
		ariaLabel="Federal tax and payments summary"
		items={[
			{
				label: 'Total Federal Tax (L24)',
				value: formatMoney(liveTotals.totalTax)
			},
			{
				label: 'Payments & Withholding (L33)',
				value: formatMoney(liveTotals.totalPayments)
			},
			{
				label: federalRefundOrOwedCents < 0n ? 'Estimated Balance Due' : 'Estimated Refund',
				value: formatMoney(
					centsToMoney(federalRefundOrOwedCents < 0n ? -federalRefundOrOwedCents : federalRefundOrOwedCents)
				),
				hint: owedAtLeast1000
					? 'Check Form 2210 safe harbor below'
					: 'No underpayment penalty risk',
				tone: federalRefundOrOwedCents < 0n ? 'warning' : 'positive'
			}
		]}
	/>

	<section class="guided-section">
		<h4 class="section-kicker">1. Estimated &amp; Extension Payments</h4>
		<p class="section-copy">
			Only enter payments you sent <strong>directly to the IRS</strong> (do not re-enter W-2 or 1099 withholding).
		</p>

		<GuidedExample title="What counts as an estimated or extension payment?">
			<p>
				<strong>Estimated tax (Form 1040-ES):</strong> Quarterly payments you made directly on IRS.gov or by check (common for freelancers, landlords, or large investment gains).
			</p>
			<p>
				<strong>Extension payment (Form 4868):</strong> Any amount you already paid when requesting an extension to file.
			</p>
		</GuidedExample>

		{#if mainQuestions.length > 0}
			<div class="guided-questions-12">
				{#each mainQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			</div>
		{/if}
	</section>

	{#if priorSafeHarborQuestions.length > 0}
		<section class="guided-section">
			<details class="optional-panel" open={priorOpenByDefault}>
				<summary class="optional-summary">
					Prior-year safe harbor (Form 2210 — only needed if you owe $1,000+)
				</summary>
				<p class="section-copy">
					Most taxpayers who get a refund or owe under $1,000 can leave this collapsed. Enter your prior-year tax to check whether IRS safe-harbor rules waive underpayment penalties.
				</p>
				<div class="guided-questions-12 optional-grid">
					{#each priorSafeHarborQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		</section>
	{/if}

	{#if checkEnclosedQuestions.length > 0}
		<section class="guided-section">
			{#if showCheckDirectly}
				<h4 class="section-kicker">2. Balance Due — Check or Money Order</h4>
				<div class="guided-questions-12">
					{#each checkEnclosedQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{:else}
				<details class="optional-panel">
					<summary class="optional-summary">
						Paying by paper check or money order (optional — you are currently not owing a balance)
					</summary>
					<div class="guided-questions-12 optional-grid">
						{#each checkEnclosedQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</details>
			{/if}
		</section>
	{/if}
</div>

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.guided-section {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.section-kicker {
		margin: 0;
		font-size: var(--text-2xs);
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.section-copy {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		max-width: 68ch;
	}

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.optional-panel {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.optional-summary {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		list-style: none;
	}

	.optional-summary::-webkit-details-marker {
		display: none;
	}

	.optional-summary::before {
		content: '▸';
		color: var(--text-muted);
		font-size: 0.7rem;
		transition: transform 0.14s ease;
	}

	.optional-panel[open] > .optional-summary::before {
		transform: rotate(90deg);
	}

	.optional-summary:hover {
		color: var(--text-primary);
	}

	.optional-grid {
		padding-top: var(--space-1);
	}

	@media (max-width: 720px) {
		.guided-questions-12 {
			grid-template-columns: 1fr;
		}
	}
</style>
