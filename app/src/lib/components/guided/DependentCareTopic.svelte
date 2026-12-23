<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import type { Question } from '../../engine/types';
	import { formatMoney, moneyToCents } from '../../util/money';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import YesNoGate from './YesNoGate.svelte';

	interface Props {
		questions: Question[];
		disabled?: boolean;
	}

	let { questions, disabled = false }: Props = $props();

	let liveCare = $state({ credit: '0.00', fsaBenefits: '0.00' });
	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.sch3.l2' }).catch(() => null),
			appState.engine.explain({ id: 'us.f2441.l12' }).catch(() => null)
		]).then(([cr, fsa]) => {
			if (cancelled) return;
			liveCare = {
				credit: cr?.value ?? '0.00',
				fsaBenefits: fsa?.value ?? '0.00'
			};
		});
		return () => {
			cancelled = true;
		};
	});

	function hasAnswer(q: Question): boolean {
		const v = q.value;
		if (v === null || v === undefined || v === '' || v === false) return false;
		if (typeof v === 'string' && q.kind === 'money' && moneyToCents(v) === 0n) return false;
		if (typeof v === 'number' && v === 0) return false;
		return true;
	}

	const hasAnyCareActivity = $derived(
		questions.some(hasAnswer) || moneyToCents(liveCare.fsaBenefits) > 0n
	);
	let careGateOverride = $state<boolean | null>(null);
	const hadCareExpenses = $derived<boolean | null>(
		careGateOverride !== null ? careGateOverride : hasAnyCareActivity ? true : null
	);

	const expenseQuestions = $derived(
		questions.filter((q) => q.fact.includes('expenses_') || q.fact.includes('benefits_in_box1'))
	);
	const peopleAndProviderQuestions = $derived(
		questions.filter(
			(q) =>
				!expenseQuestions.includes(q) &&
				(q.fact.includes('count') ||
					q.fact.startsWith('id.provider.') ||
					q.fact.startsWith('id.careperson.') ||
					q.fact.includes('.provider.') ||
					q.fact.includes('.qp.'))
		)
	);
	const confirmationQuestions = $derived(
		questions.filter((q) => !expenseQuestions.includes(q) && !peopleAndProviderQuestions.includes(q))
	);
</script>

<div class="guided-surface" data-testid="dependent-care-guided-topic">
	<LiveCalcStrip
		ariaLabel="Child and Dependent Care Summary"
		items={[
			{
				label: 'W-2 Box 10 Care FSA',
				value: formatMoney(liveCare.fsaBenefits),
				hint: 'Employer dependent care benefits'
			},
			{
				label: 'Estimated Credit (Sch. 3 L2)',
				value: formatMoney(liveCare.credit),
				hint: 'Form 2441 credit (20%–35% of eligible care)',
				tone: moneyToCents(liveCare.credit) > 0n ? 'positive' : 'primary'
			}
		]}
	/>

	<section class="guided-section">
		<YesNoGate
			id="dcare-gate"
			question={`Did you pay for daycare, preschool, after-school care, or dependent care in ${appState.taxYear} so you (and your spouse) could work?`}
			help="Applies to children under age 13 or a spouse/dependent who cannot care for themselves. Summer day camps qualify; overnight camps and kindergarten tuition do not (IRS Form 2441 Instructions, pp. 1–4)."
			value={hadCareExpenses}
			yesLabel="Yes — I paid for care or had a Dependent Care FSA"
			noLabel="No dependent care expenses"
			{disabled}
			onchange={(val) => (careGateOverride = val)}
		/>

		<GuidedExample
			title="Example: How Paid vs. Incurred works with a W-2 Box 10 Care FSA"
			defaultOpen={hadCareExpenses === true && moneyToCents(liveCare.fsaBenefits) > 0n}
		>
			<p>
				Suppose daycare cost <strong>$7,000</strong> in total for 1 child during {appState.taxYear}, and your
				employer's Dependent Care FSA (W-2 Box 10) reimbursed <strong>$5,000</strong> of it.
			</p>
			<p>
				• <strong>Expenses paid out-of-pocket (not paid by FSA):</strong> enter <strong>$2,000</strong>.<br />
				• <strong>Total care expenses incurred (including FSA-covered care):</strong> enter <strong>$7,000</strong>.
			</p>
			<p>
				If you had <strong>no</strong> employer Dependent Care FSA (W-2 Box 10 is $0), enter your full out-of-pocket
				daycare total in <strong>Expenses paid</strong>.
			</p>
		</GuidedExample>
	</section>

	{#if hadCareExpenses === true}
		{#if expenseQuestions.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">Step 1 — Care Expenses Paid &amp; Incurred</h4>
				<div class="guided-questions-12">
					{#each expenseQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</section>
		{/if}

		{#if peopleAndProviderQuestions.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">Step 2 — Qualifying Children &amp; Care Providers (Form 2441 Parts I–II)</h4>
				<p class="section-copy">
					Enter how many qualifying children/dependents received care and how many care providers you paid;
					provider name, address, and EIN/SSN fields appear automatically below.
				</p>
				<div class="guided-questions-12">
					{#each peopleAndProviderQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</section>
		{/if}

		{#if confirmationQuestions.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">Step 3 — IRS Eligibility Confirmations</h4>
				<div class="guided-questions-12">
					{#each confirmationQuestions as question (question.fact)}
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

	.section-kicker {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.section-copy {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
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
