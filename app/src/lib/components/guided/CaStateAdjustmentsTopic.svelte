<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import type { Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import YesNoGate from './YesNoGate.svelte';

	interface Props {
		questions: Question[];
		allQuestions?: Question[];
		disabled?: boolean;
	}

	let { questions, allQuestions = [], disabled = false }: Props = $props();

	const taxYear = $derived(appState.taxYear || 2025);
	const priorYear = $derived(taxYear - 1);
	const priorSchdSide = $derived(priorYear <= 2024 ? 'Side 2' : 'Side 4');

	const sourceQuestions = $derived(allQuestions.length > 0 ? allQuestions : questions);
	const allByFact = $derived(new Map(sourceQuestions.map((q) => [q.fact, q])));
	const topicByFact = $derived(new Map(questions.map((q) => [q.fact, q])));

	const HSA_INCOME_FACTS = ['ca.hsa.interest', 'ca.hsa.dividends'] as const;
	const HSA_CAPGAIN_FACT = 'ca.hsa.capital_gain';
	const HSA_ALL_FACTS = new Set<string>([...HSA_INCOME_FACTS, HSA_CAPGAIN_FACT]);
	const CAPLOSS_FACTS = new Set([
		'ca.capital_loss.same_as_federal',
		'ca.capital_loss.prior.direct_carryover',
		'ca.capital_loss.prior.agi',
		'ca.capital_loss.prior.deduction',
		'ca.capital_loss.prior.schd_l8',
		'ca.capital_loss.prior.schd_l11',
		'ca.capital_loss.prior.taxable_income'
	]);

	let fedStCents = $state<bigint>(0n);
	let fedLtCents = $state<bigint>(0n);
	let caCarryoverCents = $state<bigint>(0n);

	async function explainMoneyCents(id: string): Promise<bigint> {
		try {
			const res = await appState.engine.explain({ id });
			return res.value ? moneyToCents(res.value) : 0n;
		} catch {
			return 0n;
		}
	}

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			explainMoneyCents('us.schd.ws.carryover.l8'),
			explainMoneyCents('us.schd.ws.carryover.l13'),
			explainMoneyCents('ca.schd.l6')
		]).then(([st, lt, ca6]) => {
			if (!cancelled) {
				fedStCents = st;
				fedLtCents = lt;
				caCarryoverCents = ca6;
			}
		});
		return () => {
			cancelled = true;
		};
	});

	const fedCarryoverCents = $derived(fedStCents + fedLtCents);

	function readBool(fact: string): boolean | null {
		const draft = appState.interviewDrafts[fact];
		if (typeof draft === 'boolean') return draft;
		const q = allByFact.get(fact);
		if (typeof q?.value === 'boolean') return q.value;
		return null;
	}

	function readMoney(fact: string): string {
		const draft = appState.interviewDrafts[fact];
		if (typeof draft === 'string') return draft;
		const q = allByFact.get(fact);
		if (typeof q?.value === 'string') return q.value;
		return '';
	}

	const sameAsFederal = $derived(readBool('ca.capital_loss.same_as_federal'));
	const directCarryover = $derived(readMoney('ca.capital_loss.prior.direct_carryover'));
	const priorCaAgi = $derived(readMoney('ca.capital_loss.prior.agi'));
	const priorCaDeduction = $derived(readMoney('ca.capital_loss.prior.deduction'));
	const priorCaSchdL8 = $derived(readMoney('ca.capital_loss.prior.schd_l8'));
	const priorCaSchdL11 = $derived(readMoney('ca.capital_loss.prior.schd_l11'));

	const hasAnyCaPriorInputs = $derived(
		moneyToCents(directCarryover) !== 0n ||
			moneyToCents(priorCaAgi) !== 0n ||
			moneyToCents(priorCaDeduction) !== 0n ||
			moneyToCents(priorCaSchdL8) !== 0n ||
			moneyToCents(priorCaSchdL11) !== 0n
	);

	const capLossDiagnostics = $derived(
		appState.diagnostics.filter(
			(d) =>
				(d.severity === 'error' || d.severity === 'unsupported') &&
				(d.ids ?? []).some(
					(id) => CAPLOSS_FACTS.has(id) || id.startsWith('ca.capital_loss.')
				)
		)
	);
	const hasCapLossAttention = $derived(capLossDiagnostics.length > 0);
	const capLossFocused = $derived(
		Boolean(
			appState.focusFactId &&
				(CAPLOSS_FACTS.has(appState.focusFactId) ||
					appState.focusFactId.startsWith('ca.capital_loss.'))
		)
	);

	const showCapLossProminent = $derived(
		fedCarryoverCents > 0n ||
			sameAsFederal !== null ||
			hasAnyCaPriorInputs ||
			hasCapLossAttention ||
			capLossFocused
	);

	let entryMode = $state<'return_lines' | 'direct'>('return_lines');
	let entryModeInitialized = $state(false);
	$effect(() => {
		if (entryModeInitialized) return;
		if (moneyToCents(directCarryover) > 0n && moneyToCents(priorCaSchdL8) === 0n) {
			entryMode = 'direct';
			entryModeInitialized = true;
		} else if (moneyToCents(priorCaSchdL8) !== 0n || moneyToCents(priorCaAgi) !== 0n) {
			entryMode = 'return_lines';
			entryModeInitialized = true;
		}
	});

	async function handleSameAsFederalChange(val: boolean) {
		if (val) {
			await appState.setFacts([
				['ca.capital_loss.same_as_federal', true],
				['ca.capital_loss.prior.direct_carryover', null],
				['ca.capital_loss.prior.agi', null],
				['ca.capital_loss.prior.deduction', null],
				['ca.capital_loss.prior.schd_l8', null],
				['ca.capital_loss.prior.schd_l11', null]
			]);
		} else {
			await appState.setFacts([['ca.capital_loss.same_as_federal', false]]);
		}
	}

	async function handleWorksheetLineChange(fact: string, val: string) {
		await appState.setFacts([
			['ca.capital_loss.same_as_federal', false],
			['ca.capital_loss.prior.direct_carryover', null],
			[fact, val]
		]);
	}

	async function handleDirectCarryoverChange(val: string) {
		await appState.setFacts([
			['ca.capital_loss.same_as_federal', false],
			['ca.capital_loss.prior.agi', null],
			['ca.capital_loss.prior.deduction', null],
			['ca.capital_loss.prior.schd_l8', null],
			['ca.capital_loss.prior.schd_l11', null],
			['ca.capital_loss.prior.direct_carryover', val]
		]);
	}

	const hsaIncomeQuestions = $derived(
		HSA_INCOME_FACTS.map((f) => topicByFact.get(f) ?? allByFact.get(f)).filter(
			(q): q is Question => Boolean(q)
		)
	);
	const hsaCapGainQuestion = $derived(
		topicByFact.get(HSA_CAPGAIN_FACT) ?? allByFact.get(HSA_CAPGAIN_FACT) ?? null
	);
	const hsaCapGainValue = $derived(readMoney(HSA_CAPGAIN_FACT));
	let hsaSoldChoice = $state<boolean | null>(null);
	const hsaSoldInvestments = $derived(
		hsaSoldChoice !== null
			? hsaSoldChoice
			: moneyToCents(hsaCapGainValue) !== 0n || appState.focusFactId === HSA_CAPGAIN_FACT
				? true
				: null
	);

	async function handleHsaSoldChange(val: boolean) {
		hsaSoldChoice = val;
		if (!val) {
			await appState.setFacts([[HSA_CAPGAIN_FACT, null]]);
		}
	}

	const otherQuestions = $derived(
		questions.filter(
			(q) => !q.advanced && !CAPLOSS_FACTS.has(q.fact) && !HSA_ALL_FACTS.has(q.fact)
		)
	);

	const worksheetComplete = $derived(
		priorCaAgi !== '' &&
			priorCaDeduction !== '' &&
			moneyToCents(priorCaSchdL8) < 0n &&
			priorCaSchdL11 !== ''
	);
</script>

{#snippet capLossBody()}
	{#if fedCarryoverCents > 0n}
		<div class="source-context">
			<p class="source-lead">
				Your {taxYear} Federal return includes a
				<strong>{formatMoney(centsToMoney(fedCarryoverCents))}</strong> capital loss carryover from
				{priorYear} (Federal Schedule D, Lines 6 + 14). California needs to know whether your
				{priorYear} → {taxYear} California carryover was the same.
			</p>
			<div class="where-to-check">
				<span class="where-label">Where to check before answering:</span>
				<ul class="where-list">
					<li>
						Open your <strong>{priorYear} California return</strong> (not {taxYear}’s).
					</li>
					<li>
						If you did <strong>not</strong> file a {priorYear} California Schedule D (540) — or its
						<strong>{priorSchdSide}, Line 8</strong> matched your {priorYear} Federal Schedule D
						<strong>Line 16</strong> — choose <strong>Yes</strong>.
					</li>
					<li>
						California usually differs only if in {priorYear} you sold investments inside an HSA,
						amended Federal Schedule D separately, or were a nonresident / part-year resident.
					</li>
				</ul>
			</div>
		</div>
	{:else}
		<p class="section-desc">
			If you had a capital loss carryover on your <strong>{priorYear} California Schedule D (540)</strong>
			even though your Federal carryover is $0, choose <strong>No</strong> below and copy the lines from
			your {priorYear} California return.
		</p>
	{/if}

	<div
		id="q-ca.capital_loss.same_as_federal"
		class="caploss-gate-wrap"
		class:t4a-field-attention={hasCapLossAttention}
		data-focus-facts="ca.capital_loss.same_as_federal,ca.capital_loss.*"
	>
		<YesNoGate
			id="ca-caploss-same-as-fed"
			question={`Did your ${priorYear} → ${taxYear} California capital loss carryover match your Federal carryover?`}
			value={sameAsFederal}
			yesLabel={fedCarryoverCents > 0n
				? `Yes — same as Federal (${formatMoney(centsToMoney(fedCarryoverCents))})`
				: 'Yes — same as Federal ($0.00)'}
			noLabel={`No — my ${priorYear} California carryover was different`}
			{disabled}
			invalid={hasCapLossAttention}
			onchange={handleSameAsFederalChange}
		/>
		{#if hasCapLossAttention}
			<p class="t4a-field-error" role="alert">
				<Icon name="error" size={14} />
				<span>{capLossDiagnostics[0].message}</span>
			</p>
		{/if}
	</div>

	{#if sameAsFederal === false}
		<div class="caploss-modes">
			<div class="mode-tabs" role="tablist" aria-label={`How to enter ${priorYear} California carryover`}>
				<button
					type="button"
					role="tab"
					class="mode-tab"
					class:active={entryMode === 'return_lines'}
					aria-selected={entryMode === 'return_lines'}
					onclick={() => (entryMode = 'return_lines')}
				>
					Copy from {priorYear} California return
				</button>
				<button
					type="button"
					role="tab"
					class="mode-tab"
					class:active={entryMode === 'direct'}
					aria-selected={entryMode === 'direct'}
					onclick={() => (entryMode = 'direct')}
				>
					I already have my {priorYear} Carryover Worksheet total
				</button>
			</div>

			{#if entryMode === 'return_lines'}
				<div class="mode-panel" role="tabpanel">
					<p class="source-note">
						Open your <strong>{priorYear} California Form 540 (Side 2)</strong> and
						<strong>{priorYear} California Schedule D (540), {priorSchdSide}</strong> and copy these
						4 lines (or check your <strong>{priorYear} California Capital Loss Carryover Worksheet</strong>).
						We compute your {taxYear} carryover using the official FTB worksheet automatically.
					</p>
					<div class="ca-line-grid">
						<div class="ca-line-field">
							<MoneyInput
								id="ca-caploss-prior-agi"
								label={`${priorYear} California Form 540, Side 2, Line 17 (CA AGI)`}
								value={priorCaAgi}
								{disabled}
								onchange={(v) => handleWorksheetLineChange('ca.capital_loss.prior.agi', v)}
							/>
							<span class="field-hint">
								On Side 2 (page 2) of your {priorYear} Form 540 — Side 1 ends at Line 11 (also Line 2
								of the Carryover Worksheet).
							</span>
						</div>
						<div class="ca-line-field">
							<MoneyInput
								id="ca-caploss-prior-ded"
								label={`${priorYear} California Form 540, Side 2, Line 18 (CA Deduction)`}
								value={priorCaDeduction}
								{disabled}
								onchange={(v) => handleWorksheetLineChange('ca.capital_loss.prior.deduction', v)}
							/>
							<span class="field-hint">
								Larger of itemized or standard deduction on Side 2 (page 2) of your {priorYear} Form
								540 (also Line 3 of the Carryover Worksheet).
							</span>
						</div>
						<div class="ca-line-field">
							<MoneyInput
								id="ca-caploss-prior-l8"
								label={`${priorYear} CA Schedule D (540), ${priorSchdSide}, Line 8`}
								value={priorCaSchdL8}
								{disabled}
								placeholder="-$0.00"
								onchange={(v) => handleWorksheetLineChange('ca.capital_loss.prior.schd_l8', v)}
							/>
							<span class="field-hint">
								Net capital loss on {priorSchdSide} — enter as a negative number (e.g. -$11,000.00).
							</span>
						</div>
						<div class="ca-line-field">
							<MoneyInput
								id="ca-caploss-prior-l11"
								label={`${priorYear} CA Schedule D (540), ${priorSchdSide}, Line 11`}
								value={priorCaSchdL11}
								{disabled}
								placeholder="-$3,000.00"
								onchange={(v) => handleWorksheetLineChange('ca.capital_loss.prior.schd_l11', v)}
							/>
							<span class="field-hint">
								Loss already deducted in {priorYear} on {priorSchdSide} — usually -$3,000 (-$1,500 if
								MFS).
							</span>
						</div>
					</div>
					{#if worksheetComplete || caCarryoverCents > 0n}
						<p class="computed-summary" role="status">
							Computed {priorYear} → {taxYear} California carryover:
							<strong>{formatMoney(centsToMoney(caCarryoverCents))}</strong>
							— automatically placed on your {taxYear} CA Schedule D (540), Line 6.
						</p>
					{/if}
				</div>
			{:else}
				<div class="mode-panel" role="tabpanel">
					<p class="source-note">
						Look at <strong>Line 8</strong> of your
						<strong>{priorYear} California Capital Loss Carryover Worksheet</strong> (in some tax software, also
						shown on California Carryover Worksheet → Line 6a, or carried onto {taxYear} CA Schedule D
						Side 4, Line 6). Enter a <strong>positive</strong> dollar amount — this is the unused
						leftover loss <em>above</em> the -$3,000 deducted in {priorYear}.
						<br />
						<span class="example-text">
							Example: If your {priorYear} CA net loss was -$11,000 and you deducted -$3,000 in
							{priorYear}, enter <strong>$8,000.00</strong> (not -$3,000).
						</span>
					</p>
					<div class="ca-line-field single-field">
						<MoneyInput
							id="ca-caploss-direct"
							label={`${priorYear} California Carryover Worksheet total (Line 8)`}
							value={directCarryover}
							{disabled}
							onchange={handleDirectCarryoverChange}
						/>
						<span class="field-hint">Positive dollar amount carried forward into {taxYear} (enter $0 if none).</span>
					</div>
				</div>
			{/if}
		</div>
	{/if}
{/snippet}

<div class="ca-adjustments">
	{#if showCapLossProminent}
		<section class="adj-section" aria-labelledby="ca-caploss-heading">
			<h3 id="ca-caploss-heading" class="section-heading">
				Capital Loss Carryover from {priorYear} (California Schedule D)
			</h3>
			{@render capLossBody()}
		</section>
	{:else}
		<details class="special-rules-panel">
			<summary>Have a California-only capital loss carryover from {priorYear}?</summary>
			<div class="details-body">
				{@render capLossBody()}
			</div>
		</details>
	{/if}

	{#if hsaIncomeQuestions.length > 0 || hsaCapGainQuestion}
		<section class="adj-section" aria-labelledby="ca-hsa-heading">
			<h3 id="ca-hsa-heading" class="section-heading">
				Health Savings Account (HSA) California Adjustments
			</h3>
			<p class="section-desc">
				California does not recognize HSAs as tax-free. Check your
				<strong>HSA custodian’s {taxYear} year-end statement</strong> for interest, dividends, and
				<strong>realized</strong> gains/losses from selling investments inside your HSA. Do
				<strong>not</strong> enter W-2 Box 12 Code W contributions here — those are already added
				automatically on Schedule CA.
			</p>
			{#if hsaIncomeQuestions.length > 0}
				<div class="question-grid">
					{#each hsaIncomeQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
			{#if hsaCapGainQuestion}
				<div class="hsa-capgain-gate">
					<YesNoGate
						id="ca-hsa-sold-investments"
						question={`Did you sell or exchange any investments inside your HSA in ${taxYear}?`}
						help="Only realized gains or losses from actual sales or exchanges are taxable in California. Unrealized market growth, account balance changes, and distributions are NOT reported here."
						value={hsaSoldInvestments}
						noLabel="No — I only held investments or kept cash (unrealized growth is not taxed)"
						yesLabel="Yes — I sold investments and realized a gain or loss"
						{disabled}
						onchange={handleHsaSoldChange}
					/>
					{#if hsaSoldInvestments === true}
						<div class="hsa-capgain-field">
							<div class="question-grid">
								<QuestionRenderer question={hsaCapGainQuestion} />
							</div>
							<p class="field-hint">
								Enter the <strong>realized</strong> net gain or (loss) from actual sales inside your
								HSA only — not unrealized market growth, account balance, or distributions.
							</p>
						</div>
					{/if}
				</div>
			{/if}
		</section>
	{/if}

	{#if otherQuestions.length > 0}
		<section class="adj-section" aria-labelledby="ca-other-adj-heading">
			<h3 id="ca-other-adj-heading" class="section-heading">
				Other California Adjustments
			</h3>
			<div class="question-grid">
				{#each otherQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			</div>
		</section>
	{/if}
</div>

<style>
	.ca-adjustments {
		display: flex;
		flex-direction: column;
		gap: var(--space-5);
	}

	.adj-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		padding-top: var(--space-4);
		border-top: 1px solid var(--border-subtle);
	}

	.adj-section:first-child {
		padding-top: 0;
		border-top: none;
	}

	.section-heading {
		margin: 0;
		font-size: 0.72rem;
		font-weight: 700;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--text-secondary);
	}

	.section-desc,
	.source-lead,
	.source-note {
		margin: 0;
		font-size: var(--text-sm);
		line-height: 1.5;
		color: var(--text-secondary);
		max-width: 68ch;
	}

	.source-context {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-left: var(--space-3);
		border-left: 2px solid var(--primary);
	}

	.where-to-check {
		display: flex;
		flex-direction: column;
		gap: 4px;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.where-label {
		font-weight: 600;
		color: var(--text-primary);
	}

	.where-list {
		margin: 0;
		padding-left: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: 3px;
		line-height: 1.45;
	}

	.caploss-gate-wrap {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		align-self: flex-start;
		max-width: 44rem;
	}

	.caploss-modes {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		margin-top: var(--space-1);
	}

	.mode-tabs {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
	}

	.mode-tab {
		appearance: none;
		background: transparent;
		border: none;
		border-bottom: 2px solid transparent;
		padding: var(--space-2) 2px;
		margin-bottom: -1px;
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-secondary);
		cursor: pointer;
	}

	.mode-tab:hover {
		color: var(--text-primary);
	}

	.mode-tab.active {
		color: var(--primary);
		border-bottom-color: var(--primary);
		font-weight: 600;
	}

	.mode-panel {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.ca-line-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-3) var(--space-4);
		align-items: start;
		max-width: 50rem;
	}

	.ca-line-field {
		display: flex;
		flex-direction: column;
		gap: 4px;
		max-width: 24rem;
	}

	.ca-line-field :global(.input-wrapper) {
		max-width: 16rem;
	}

	.ca-line-field.single-field {
		max-width: 24rem;
	}

	.field-hint {
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.example-text {
		display: inline-block;
		margin-top: 4px;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.computed-summary {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--refund);
		padding-left: var(--space-3);
		border-left: 2px solid var(--refund-border);
	}

	.question-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-3) var(--space-4);
		align-items: start;
	}

	.hsa-capgain-gate {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.hsa-capgain-field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-left: var(--space-3);
		border-left: 2px solid var(--primary);
	}

	.special-rules-panel {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
	}

	.special-rules-panel summary {
		cursor: pointer;
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-secondary);
		list-style-position: outside;
	}

	.special-rules-panel summary:hover {
		color: var(--text-primary);
	}

	.details-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		margin-top: var(--space-3);
	}

	@media (max-width: 720px) {
		.ca-line-grid {
			grid-template-columns: 1fr;
		}

		.question-grid {
			grid-template-columns: 1fr;
		}

		.ca-line-field,
		.ca-line-field.single-field {
			max-width: 100%;
		}
	}
</style>
