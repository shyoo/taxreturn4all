<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import type { Question } from '../../engine/types';
	import { formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import YesNoGate from './YesNoGate.svelte';

	interface Props {
		questions: Question[];
		disabled?: boolean;
	}

	let { questions, disabled = false }: Props = $props();

	let liveSch1a = $state('0.00');
	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		appState.engine
			.explain({ id: 'us.f1040.l13b' })
			.then((res) => {
				if (!cancelled) liveSch1a = res.value ?? '0.00';
			})
			.catch(() => {
				if (!cancelled) liveSch1a = '0.00';
			});
		return () => {
			cancelled = true;
		};
	});

	function hasAnswer(q: Question): boolean {
		const v = q.value;
		if (v === null || v === undefined || v === '' || v === false) return false;
		if (typeof v === 'string' && q.kind === 'money' && moneyToCents(v) === 0n) return false;
		return true;
	}

	const tipQuestions = $derived(questions.filter((q) => q.fact.startsWith('us.tips.')));
	const overtimeQuestions = $derived(questions.filter((q) => q.fact.startsWith('us.overtime.')));
	const carLoanQuestions = $derived(questions.filter((q) => q.fact.startsWith('us.car_loan.')));
	const otherQuestions = $derived(
		questions.filter(
			(q) =>
				!tipQuestions.includes(q) &&
				!overtimeQuestions.includes(q) &&
				!carLoanQuestions.includes(q)
		)
	);

	let hasTipsOverride = $state<boolean | null>(null);
	let hasOvertimeOverride = $state<boolean | null>(null);
	let hasCarLoanOverride = $state<boolean | null>(null);

	const hasTips = $derived<boolean | null>(
		hasTipsOverride !== null ? hasTipsOverride : tipQuestions.some(hasAnswer) ? true : null
	);
	const hasOvertime = $derived<boolean | null>(
		hasOvertimeOverride !== null ? hasOvertimeOverride : overtimeQuestions.some(hasAnswer) ? true : null
	);
	const hasCarLoan = $derived<boolean | null>(
		hasCarLoanOverride !== null ? hasCarLoanOverride : carLoanQuestions.some(hasAnswer) ? true : null
	);
</script>

<div class="guided-surface" data-testid="obbba-guided-topic">
	<LiveCalcStrip
		ariaLabel="Schedule 1-A Special Deductions Summary"
		items={[
			{
				label: 'Schedule 1-A Deduction (Form 1040 L13b)',
				value: formatMoney(liveSch1a),
				hint: 'Applies on top of standard or itemized deductions',
				tone: moneyToCents(liveSch1a) > 0n ? 'positive' : 'primary'
			}
		]}
	/>

	<p class="guided-note" role="note">
		<Icon name="info" size={14} />
		<span>
			<strong>Senior Bonus Deduction (Age 65+):</strong> Calculated automatically from your Date of Birth in
			Personal Info (up to $6,000 per eligible senior under P.L. 119-21 § 70103) — nothing extra to enter here.
		</span>
	</p>

	{#if tipQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">1. Qualified Tips Deduction (IRC § 224)</h4>
			<YesNoGate
				id="obbba-tips"
				question={`Did you earn voluntary cash or charged tips in an IRS-listed tipped occupation in ${appState.taxYear}?`}
				help="Up to $25,000 deduction (phased out above $150,000 MAGI / $300,000 MFJ). Tips must already be included in your taxable W-2 or 1099 income."
				value={hasTips}
				yesLabel="Yes — I earned qualified tips"
				noLabel="No qualified tips"
				{disabled}
				onchange={(val) => (hasTipsOverride = val)}
			/>
			<GuidedExample title="Example: Qualified tips">
				<p>
					A restaurant server with $8,400 in reported tips (already included in W-2 Box 1) and a valid SSN
					confirms eligibility and enters <strong>$8,400</strong>. Mandatory automatic service charges added by
					a venue are not voluntary tips.
				</p>
			</GuidedExample>
			{#if hasTips === true}
				<div class="guided-questions-12">
					{#each tipQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
		</section>
	{/if}

	{#if overtimeQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">2. Qualified Overtime Premium Deduction (IRC § 225)</h4>
			<YesNoGate
				id="obbba-overtime"
				question={`Did you receive FLSA-required overtime pay (time-and-a-half) in ${appState.taxYear}?`}
				help="Up to $12,500 deduction ($25,000 MFJ). IMPORTANT: Only the extra half-time premium above regular pay qualifies — NOT your entire overtime paycheck."
				value={hasOvertime}
				yesLabel="Yes — I earned FLSA overtime"
				noLabel="No FLSA overtime"
				{disabled}
				onchange={(val) => (hasOvertimeOverride = val)}
			/>
			<GuidedExample title="Example: Calculating the qualified half-time premium">
				<p>
					If your regular wage is <strong>$20/hr</strong> and you worked 100 overtime hours at
					<strong>$30/hr</strong> (total overtime pay = $3,000), only the extra <strong>$10/hr</strong>
					overtime premium qualifies: 100 hrs × $10 = <strong>$1,000</strong> (one-third of $3,000).
				</p>
			</GuidedExample>
			{#if hasOvertime === true}
				<div class="guided-questions-12">
					{#each overtimeQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
		</section>
	{/if}

	{#if carLoanQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">3. Personal Car Loan Interest Deduction (IRC § 163(h)(4))</h4>
			<YesNoGate
				id="obbba-car-loan"
				question={`Did you pay interest on a loan for a brand-new, U.S.-assembled personal vehicle purchased after Dec 31, 2024?`}
				help="Up to $10,000/year deduction (phased out above $100,000 MAGI / $200,000 MFJ). Used cars, leases, and loans originated in 2024 or earlier do not qualify."
				value={hasCarLoan}
				yesLabel="Yes — qualifying new U.S.-assembled vehicle loan"
				noLabel="No qualifying car loan"
				{disabled}
				onchange={(val) => (hasCarLoanOverride = val)}
			/>
			<GuidedExample title="Example: Qualifying personal auto loan">
				<p>
					You bought a brand-new U.S.-assembled sedan for personal use in March 2025 with a first-lien auto loan
					and paid <strong>$2,450</strong> in loan interest during 2025 (keep the VIN on file). If $0 of that
					interest was deducted on Schedule C/E, enter <strong>$2,450</strong> paid and <strong>$0</strong> business portion.
				</p>
			</GuidedExample>
			{#if hasCarLoan === true}
				<div class="guided-questions-12">
					{#each carLoanQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
		</section>
	{/if}

	{#if otherQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">Additional Schedule 1-A Details</h4>
			<div class="guided-questions-12">
				{#each otherQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			</div>
		</section>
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

	.guided-note {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		background: var(--bg-surface-sunken);
		border-left: 2px solid var(--primary);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.guided-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.section-kicker {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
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
