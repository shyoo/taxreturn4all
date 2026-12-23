<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import { isQuestionAnswered } from '../../engine/guided';
	import type { Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';

	interface Props {
		questions: Question[];
		disabled?: boolean;
	}

	let { questions, disabled = false }: Props = $props();

	const OPT_OUT_FACT = 'us.eic.opt_out';
	const CORE_EIC_FACTS = [
		'us.main_home_in_us_over_half_year',
		'us.taxpayer.ssn_valid_for_eic',
		'us.taxpayer.is_qualifying_child_of_another',
		'us.eic.prior_disallowance'
	];
	const WORKSHEET1_FACT = 'us.eic.worksheet1_required';

	const byFact = $derived(new Map(questions.map((q) => [q.fact, q])));
	const optOutQ = $derived(byFact.get(OPT_OUT_FACT) ?? null);
	const coreQuestions = $derived(
		CORE_EIC_FACTS.map((f) => byFact.get(f)).filter((q): q is Question => Boolean(q))
	);
	const worksheet1Q = $derived(byFact.get(WORKSHEET1_FACT) ?? null);
	const extraQuestions = $derived(
		questions.filter(
			(q) =>
				q.fact !== OPT_OUT_FACT &&
				!CORE_EIC_FACTS.includes(q.fact) &&
				q.fact !== WORKSHEET1_FACT
		)
	);

	const dependentCount = $derived(
		appState.progressFederalPage?.groups
			.filter((g) => g.kind === 'us.person')
			.reduce((sum, g) => sum + g.count, 0) ?? 0
	);

	const filingStatus = $derived.by(() => {
		const q = appState.progressFederalPage?.questions.find((item) => item.fact === 'us.filing_status');
		return typeof q?.value === 'string' ? q.value : '';
	});

	const eicCeilingCents = $derived.by(() => {
		const mfj = filingStatus === 'mfj';
		const unknownStatus = filingStatus === '';
		// Conservative 2025 IRS Pub 596 ceilings (with small buffer for TY2026 inflation indexing)
		const bump = appState.taxYear >= 2026 ? 250_000n : 0n;
		if (unknownStatus) return 6_867_500n + bump;
		if (dependentCount >= 3) return (mfj ? 6_867_500n : 6_155_500n) + bump;
		if (dependentCount === 2) return (mfj ? 6_443_000n : 5_731_000n) + bump;
		if (dependentCount === 1) return (mfj ? 5_755_400n : 5_043_400n) + bump;
		return (mfj ? 2_621_400n : 1_910_400n) + bump;
	});

	const federalAgiCents = $derived.by(() => {
		const us = appState.summary.jurisdictions.find((j) => j.id === 'us');
		const raw = us?.agi ?? '0.00';
		const isNeg = raw.startsWith('-');
		const clean = raw.replace(/^[+-]/, '');
		const cents = moneyToCents(clean || '0');
		return isNeg ? -cents : cents;
	});

	const optOutValue = $derived.by(() => {
		if (OPT_OUT_FACT in appState.interviewDrafts) {
			return appState.interviewDrafts[OPT_OUT_FACT];
		}
		return optOutQ?.value ?? null;
	});

	const hasExplicitEicClaimActivity = $derived.by(() => {
		const focus = appState.focusFactId;
		if (optOutValue === false) return true;
		if (
			questions.some(
				(q) =>
					(q.fact !== OPT_OUT_FACT && isQuestionAnswered(q)) ||
					focus === q.fact
			)
		) {
			return true;
		}
		const factSet = new Set(questions.map((q) => q.fact));
		return appState.diagnostics.some(
			(d) =>
				(d.severity === 'error' || d.severity === 'unsupported') &&
				(d.ids ?? []).some((id) => factSet.has(id))
		);
	});

	const incomeExceedsEicLimit = $derived(
		federalAgiCents > eicCeilingCents && !hasExplicitEicClaimActivity
	);

	const worksheet1OpenByDefault = $derived(
		Boolean(
			worksheet1Q &&
				(isQuestionAnswered(worksheet1Q) || appState.focusFactId === worksheet1Q.fact)
		)
	);

	let liveStats = $state({ ctc: '0.00', actc: '0.00', eic: '0.00' });

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.f1040.l19' }).catch(() => ({ value: '0.00' })),
			appState.engine.explain({ id: 'us.f1040.l28' }).catch(() => ({ value: '0.00' })),
			appState.engine.explain({ id: 'us.f1040.l27a' }).catch(() => ({ value: '0.00' }))
		]).then(([ctc, actc, eic]) => {
			if (!cancelled) {
				liveStats = {
					ctc: ctc.value ?? '0.00',
					actc: actc.value ?? '0.00',
					eic: eic.value ?? '0.00'
				};
			}
		});
		return () => {
			cancelled = true;
		};
	});

	function openDependentsStep() {
		appState.openGuidedStage('personal', 'federal');
		appState.activePersonalStep = 2;
	}
</script>

<div class="guided-surface" data-testid="family-credits-guided-topic" aria-disabled={disabled}>
	<LiveCalcStrip
		ariaLabel="Family tax credits summary"
		items={[
			{
				label: 'Dependents (Step 3)',
				value: String(dependentCount),
				hint: dependentCount === 0 ? 'Add children or dependents in Step 3' : 'From Personal & Family'
			},
			{
				label: 'Child / Dependent Credit (L19)',
				value: formatMoney(liveStats.ctc),
				tone: moneyToCents(liveStats.ctc) > 0n ? 'positive' : 'default'
			},
			{
				label: 'Additional Child Credit (L28)',
				value: formatMoney(liveStats.actc),
				tone: moneyToCents(liveStats.actc) > 0n ? 'positive' : 'default'
			},
			{
				label: 'Earned Income Credit (L27a)',
				value: formatMoney(liveStats.eic),
				tone: moneyToCents(liveStats.eic) > 0n ? 'positive' : 'primary'
			}
		]}
	/>

	<section class="guided-section">
		<div class="section-head-row">
			<div>
				<h4 class="section-kicker">1. Child Tax Credit &amp; Other Dependent Credits</h4>
				<p class="section-copy">
					{#if dependentCount > 0}
						We automatically calculate Child Tax Credit ($2,200/child under 17) and Credit for Other Dependents ($500) using your {dependentCount} {dependentCount === 1 ? 'dependent' : 'dependents'} from Step 3.
					{:else}
						No dependents are listed yet. If you have qualifying children or dependents you support, add them in Personal Step 3.
					{/if}
				</p>
			</div>
			<button
				type="button"
				class="btn btn-secondary btn-sm"
				onclick={openDependentsStep}
			>
				Manage dependents in Step 3 →
			</button>
		</div>
	</section>

	<section class="guided-section">
		<h4 class="section-kicker">2. Earned Income Credit (EIC)</h4>
		<p class="section-copy">
			EIC is a refundable credit for low-to-moderate working incomes. Most higher-income returns do not qualify.
		</p>

		{#if incomeExceedsEicLimit}
			<div class="screened-note" role="status">
				<Icon name="check" size={14} />
				<span>
					Your income (<strong>{formatMoney(centsToMoney(federalAgiCents))}</strong>) is above the {appState.taxYear} Earned Income Credit limit (<strong>{formatMoney(centsToMoney(eicCeilingCents))}</strong>), so EIC does not apply to your return — nothing needed here.
				</span>
			</div>

			<details class="optional-panel">
				<summary class="optional-summary">
					Show Earned Income Credit (EIC) questions anyway
				</summary>
				<div class="guided-questions-12 optional-grid">
					{#if optOutQ}
						<QuestionRenderer question={optOutQ} />
					{/if}
					{#each coreQuestions as q (q.fact)}
						<QuestionRenderer question={q} />
					{/each}
					{#if worksheet1Q}
						<QuestionRenderer question={worksheet1Q} />
					{/if}
					{#each extraQuestions as q (q.fact)}
						<QuestionRenderer question={q} />
					{/each}
				</div>
			</details>
		{:else}
			<GuidedExample title="Not sure how to answer the EIC questions?">
				<p>
					<strong>"Skip EIC?"</strong> — Choose <strong>Yes</strong> if you prefer not to claim EIC (or know you don't qualify). Choose <strong>No</strong> to confirm eligibility and check your credit.
				</p>
				<p>
					<strong>"Can someone else claim YOU as a qualifying child?"</strong> — Most independent adults answer <strong>No</strong>. This is about whether a parent or guardian can claim <em>you</em>, not whether you have your own kids.
				</p>
			</GuidedExample>

			<div class="guided-questions-12">
				{#if optOutQ}
					<QuestionRenderer question={optOutQ} />
				{/if}

				{#if optOutValue !== true}
					{#each coreQuestions as q (q.fact)}
						<QuestionRenderer question={q} />
					{/each}
					{#each extraQuestions as q (q.fact)}
						<QuestionRenderer question={q} />
					{/each}
				{/if}
			</div>

			{#if optOutValue !== true && worksheet1Q}
				<details class="optional-panel" open={worksheet1OpenByDefault}>
					<summary class="optional-summary">
						Special investment-income check (Pub 596 Worksheet 1 — rare)
					</summary>
					<div class="guided-questions-12 optional-grid">
						<QuestionRenderer question={worksheet1Q} />
					</div>
				</details>
			{/if}
		{/if}
	</section>
</div>

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.guided-section {
		background: transparent;
		border: none;
		border-top: 1px solid var(--border-subtle);
		border-radius: 0;
		padding: var(--space-3) 0 0 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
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
		font-size: var(--text-2xs);
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.section-copy {
		margin: 2px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		max-width: 68ch;
	}

	.screened-note {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-3);
		border-left: 3px solid var(--refund);
		background: var(--refund-bg);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.screened-note :global(svg) {
		color: var(--refund);
		flex-shrink: 0;
	}

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.optional-panel {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-2);
	}

	.optional-summary {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		padding: var(--space-1) 0;
	}

	.optional-summary:hover {
		color: var(--text-primary);
	}

	.optional-grid {
		padding-top: var(--space-2);
	}
</style>
