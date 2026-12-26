<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import { sanitizeDiagnosticMessage } from '../../engine/progress';
	import type { Diagnostic, Question, TaxDocument } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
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

	const CONFIRMATION_ITEMS: Array<{
		fact: string;
		title: string;
		detail: string;
	}> = [
		{
			fact: 'us.foreign_tax.is_eligible_individual',
			title: 'Eligible U.S. individual filer',
			detail: 'You are filing an individual U.S. citizen/resident return (not an estate, trust, or nonresident return).'
		},
		{
			fact: 'us.foreign_tax.has_only_passive_foreign_income',
			title: 'Passive foreign investment income only',
			detail: 'All of your foreign-source income is passive income (such as dividends, interest, or mutual fund/ETF distributions).'
		},
		{
			fact: 'us.foreign_tax.has_all_income_on_qualified_statements',
			title: 'Reported on Form 1099-DIV or 1099-INT',
			detail: 'All foreign income and foreign taxes paid appear on brokerage 1099-DIV or 1099-INT payee statements (not Schedule K-1/K-3).'
		},
		{
			fact: 'us.foreign_tax.has_no_line12_reductions',
			title: 'No special Form 1116 Line 12 reductions',
			detail: 'None of your foreign taxes involve excluded foreign earned income (Form 2555), U.S. territories, oil/gas, or boycott penalties.'
		},
		{
			fact: 'us.foreign_tax.has_no_special_cases',
			title: 'No special credit exceptions or carryovers',
			detail: 'You are not claiming prior-year foreign tax credit carryovers or special international elections this year.'
		}
	];

	const F1116_FACTS = new Set([
		'us.f1116.passive.gross_foreign_income',
		'us.f1116.elect_full_form',
		'us.f1116.passive.l10_input',
		'us.f1116.general.gross_foreign_income',
		'us.f1116.general.tax_paid'
	]);
	const HANDLED_FACTS = new Set([
		'us.foreign_tax.elect_without_1116',
		'us.foreign_tax.has_other_foreign_taxes',
		'us.foreign_tax.has_redetermination',
		...CONFIRMATION_ITEMS.map((c) => c.fact),
		...F1116_FACTS
	]);

	const byFact = $derived(new Map(questions.map((q) => [q.fact, q])));
	const remainingQuestions = $derived(questions.filter((q) => !HANDLED_FACTS.has(q.fact)));
	const f1116PassiveGrossQ = $derived(byFact.get('us.f1116.passive.gross_foreign_income'));
	const f1116AdvancedQuestions = $derived(
		[
			'us.f1116.elect_full_form',
			'us.f1116.passive.l10_input',
			'us.f1116.general.gross_foreign_income',
			'us.f1116.general.tax_paid'
		]
			.map((id) => byFact.get(id))
			.filter((q): q is Question => Boolean(q))
	);

	const filingStatus = $derived.by(() => {
		const q = appState.progressFederalPage?.questions.find((item) => item.fact === 'us.filing_status');
		return typeof q?.value === 'string' ? q.value : '';
	});
	const no1116LimitCents = $derived(filingStatus === 'mfj' ? 60_000n : 30_000n);
	const no1116LimitLabel = $derived(filingStatus === 'mfj' ? '$600' : '$300');

	interface ForeignTaxDocSummary {
		doc: TaxDocument;
		kindIndex: number;
		boxLabel: string;
		amountCents: bigint;
		confirmed: boolean;
	}

	const foreignTaxStatements = $derived.by<ForeignTaxDocSummary[]>(() => {
		const out: ForeignTaxDocSummary[] = [];
		const counts: Record<string, number> = {};
		for (const doc of appState.progressDocuments) {
			const kind = doc.kind.toLowerCase();
			const idx = counts[kind] ?? 0;
			counts[kind] = idx + 1;
			if (kind === '1099-div') {
				const cents = moneyToCents(doc.data.box7_foreign_tax ?? '0');
				if (cents > 0n) {
					out.push({
						doc,
						kindIndex: idx,
						boxLabel: 'Box 7',
						amountCents: cents,
						confirmed: doc.data.foreign_tax_eligible === 'true'
					});
				}
			} else if (kind === '1099-int') {
				const cents = moneyToCents(doc.data.box6_foreign_tax ?? '0');
				if (cents > 0n) {
					out.push({
						doc,
						kindIndex: idx,
						boxLabel: 'Box 6',
						amountCents: cents,
						confirmed: doc.data.foreign_tax_eligible === 'true'
					});
				}
			}
		}
		return out;
	});

	const totalForeignTaxCents = $derived(
		foreignTaxStatements.reduce((sum, s) => sum + s.amountCents, 0n)
	);
	const unconfirmedCount = $derived(
		foreignTaxStatements.filter((s) => !s.confirmed).length
	);

	let liveCredit = $state('0.00');
	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		appState.engine
			.explain({ id: 'us.sch3.l1' })
			.then((res) => {
				if (!cancelled) liveCredit = res.value ?? '0.00';
			})
			.catch(() => {
				if (!cancelled) liveCredit = '0.00';
			});
		return () => {
			cancelled = true;
		};
	});

	function boolVal(fact: string): boolean | null {
		const v = byFact.get(fact)?.value;
		return typeof v === 'boolean' ? v : null;
	}

	const elected = $derived(boolVal('us.foreign_tax.elect_without_1116'));
	const allConfirmationsChecked = $derived(
		CONFIRMATION_ITEMS.every((item) => boolVal(item.fact) === true)
	);

	const blockingDiagnostics = $derived(
		appState.diagnostics.filter((d) => d.severity === 'error' || d.severity === 'unsupported')
	);

	function issuesForFact(fact: string): Diagnostic[] {
		return blockingDiagnostics.filter((d) => (d.ids ?? []).includes(fact));
	}

	const electIssues = $derived(issuesForFact('us.foreign_tax.elect_without_1116'));
	const otherForeignIssues = $derived(issuesForFact('us.foreign_tax.has_other_foreign_taxes'));
	const redeterminationIssues = $derived(issuesForFact('us.foreign_tax.has_redetermination'));

	async function handleElectChange(val: boolean) {
		await appState.setFact('us.foreign_tax.elect_without_1116', val);
	}

	async function handleConfirmAll() {
		const entries: [string, boolean][] = CONFIRMATION_ITEMS.filter((item) =>
			byFact.has(item.fact)
		).map((item) => [item.fact, true]);
		if (entries.length > 0) {
			await appState.setFacts(entries);
		}
	}
</script>

<div class="guided-surface" data-testid="foreign-tax-guided-topic">
	<LiveCalcStrip
		ariaLabel="Foreign Tax Credit Summary"
		items={[
			{
				label: 'Foreign Tax on 1099s',
				value: formatMoney(centsToMoney(totalForeignTaxCents)),
				hint:
					foreignTaxStatements.length > 0
						? `${foreignTaxStatements.length} statement${foreignTaxStatements.length === 1 ? '' : 's'}`
						: 'None entered yet'
			},
			{
				label: 'No-Form-1116 Limit',
				value: no1116LimitLabel,
				hint: filingStatus === 'mfj' ? 'Married Filing Jointly' : 'Single / Other'
			},
			{
				label: 'Applied Credit (Sch. 3 L1)',
				value: formatMoney(liveCredit),
				hint: totalForeignTaxCents > no1116LimitCents ? 'Exceeds direct limit (needs Form 1116)' : 'Dollar-for-dollar tax credit',
				tone: moneyToCents(liveCredit) > 0n ? 'positive' : 'primary'
			}
		]}
	/>

	<section class="guided-section">
		<h4 class="section-kicker">1. Foreign Taxes Reported on Your Brokerage 1099s</h4>
		{#if foreignTaxStatements.length === 0}
			<p class="section-copy">
				No foreign taxes are currently entered on your Form 1099-DIV (Box 7) or Form 1099-INT (Box 6).
				If you own international ETFs or mutual funds (like VXUS or VTIAX), check Box 7 of your 1099-DIV in Tax Documents.
			</p>
			<div class="inline-actions">
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					onclick={() => appState.openDocumentsSection('income')}
				>
					<Icon name="document" size={14} />
					<span>Review 1099-DIV / 1099-INT Documents</span>
				</button>
			</div>
		{:else}
			<p class="section-copy">
				{#if unconfirmedCount > 0}
					<strong>{unconfirmedCount} statement{unconfirmedCount === 1 ? '' : 's'} still need{unconfirmedCount === 1 ? 's' : ''} creditability confirmation</strong> in Tax Documents before the credit applies.
				{:else}
					All entered foreign tax statements are confirmed as creditable.
				{/if}
			</p>
			<div class="statement-list">
				{#each foreignTaxStatements as item (item.doc.id)}
					<div class="statement-row">
						<div class="statement-copy">
							<span class="statement-title">{item.doc.title || item.doc.kind.toUpperCase()}</span>
							<span class="statement-meta tabular-nums">
								{item.boxLabel}: <strong>{formatMoney(centsToMoney(item.amountCents))}</strong> ·
								{#if item.confirmed}
									<span class="status-ok">Confirmed</span>
								{:else}
									<span class="status-warn">Needs confirmation</span>
								{/if}
							</span>
						</div>
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							onclick={() =>
								appState.openDocumentTarget(
									item.doc.kind,
									item.kindIndex,
									item.doc.kind.toLowerCase() === '1099-div' ? '7' : '6'
								)}
						>
							{item.confirmed ? 'View' : 'Confirm statement →'}
						</button>
					</div>
				{/each}
			</div>
		{/if}

		<GuidedExample title="Example: Claiming the $300 / $600 direct Foreign Tax Credit (No Form 1116)">
			<p>
				If you hold an international index fund in a brokerage account and your 1099-DIV Box 7 shows
				<strong>$145.00</strong> of foreign tax paid (under <strong>$300</strong> Single or <strong>$600</strong>
				Married Filing Jointly), IRS Form 1116 instructions (<code>irs.i1116.2025</code> pp. 1–3) let you claim
				the entire $145.00 directly on Schedule 3 Line 1 without filing the complex Form 1116.
			</p>
			<p>
				Simply confirm each 1099-DIV/INT statement above, choose <strong>Yes</strong> below, and check the 5
				eligibility confirmations.
			</p>
		</GuidedExample>
	</section>

	<section class="guided-section">
		<h4 class="section-kicker">2. Direct Credit Election (Without Form 1116)</h4>
		{#if byFact.has('us.foreign_tax.elect_without_1116')}
			<div
				class="ftc-gate-wrap"
				class:t4a-field-attention={electIssues.length > 0}
				id="q-us.foreign_tax.elect_without_1116"
				data-focus-facts="us.foreign_tax.elect_without_1116"
			>
				<YesNoGate
					id="ftc-elect"
					question={`Do you want to claim the Foreign Tax Credit directly without Form 1116 (up to ${no1116LimitLabel})?`}
					help="Recommended when all foreign taxes are from 1099-DIV/1099-INT passive investments and total creditable tax is within the limit."
					value={elected}
					yesLabel="Yes — claim direct credit without Form 1116"
					noLabel="No — skip (or file Form 1116 separately)"
					invalid={electIssues.length > 0}
					{disabled}
					onchange={handleElectChange}
				/>
				{#if electIssues.length > 0}
					<span class="t4a-field-error" role="alert">
						<Icon name="error" size={13} />
						<span>{sanitizeDiagnosticMessage(electIssues[0].message, appState.progressDocuments)}</span>
					</span>
				{/if}
			</div>
		{/if}

		{#if elected === true}
			<div class="confirm-block">
				<div class="confirm-head">
					<span class="confirm-title">
						<Icon name={allConfirmationsChecked ? 'check' : 'handPointer'} size={14} />
						<span>Required IRS Eligibility Checklist (irs.i1116.2025 pp. 1–3)</span>
					</span>
					{#if !allConfirmationsChecked}
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							{disabled}
							onclick={handleConfirmAll}
						>
							<Icon name="check" size={13} />
							<span>Confirm all 5 checks</span>
						</button>
					{/if}
				</div>

				{#each CONFIRMATION_ITEMS as item (item.fact)}
					{#if byFact.has(item.fact)}
						{@const rowIssues = issuesForFact(item.fact)}
						{@const rowAttention = rowIssues.length > 0 && boolVal(item.fact) !== true}
						<label
							class="confirm-row"
							class:t4a-field-attention={rowAttention}
							id={`q-${item.fact}`}
							data-focus-facts={item.fact}
						>
							<input
								id={`input-${item.fact}`}
								type="checkbox"
								class="t4a-checkbox is-verified"
								checked={boolVal(item.fact) === true}
								aria-invalid={rowAttention ? 'true' : undefined}
								{disabled}
								onchange={(e) =>
									appState.setFact(item.fact, (e.currentTarget as HTMLInputElement).checked)}
							/>
							<span class="confirm-row-copy">
								<span><strong>{item.title}</strong> — {item.detail}</span>
								{#if rowAttention}
									<span class="t4a-field-error" role="alert">
										<Icon name="error" size={13} />
										<span>{sanitizeDiagnosticMessage(rowIssues[0].message, appState.progressDocuments)}</span>
									</span>
								{/if}
							</span>
						</label>
					{/if}
				{/each}
			</div>

			<div class="guided-section-sub">
				{#if byFact.has('us.foreign_tax.has_other_foreign_taxes')}
					<div
						class="ftc-gate-wrap"
						class:t4a-field-attention={otherForeignIssues.length > 0}
						id="q-us.foreign_tax.has_other_foreign_taxes"
						data-focus-facts="us.foreign_tax.has_other_foreign_taxes"
					>
						<YesNoGate
							id="ftc-other"
							question="Did you pay foreign income taxes outside of your entered 1099-DIV / 1099-INT forms?"
							help="For example, foreign taxes reported on a Schedule K-1/K-3 or paid directly on foreign wages. Most brokerage investors answer No."
							value={boolVal('us.foreign_tax.has_other_foreign_taxes')}
							invalid={otherForeignIssues.length > 0}
							{disabled}
							onchange={(v) => appState.setFact('us.foreign_tax.has_other_foreign_taxes', v)}
						/>
						{#if otherForeignIssues.length > 0}
							<span class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(otherForeignIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
					</div>
				{/if}
				{#if byFact.has('us.foreign_tax.has_redetermination')}
					<div
						class="ftc-gate-wrap"
						class:t4a-field-attention={redeterminationIssues.length > 0}
						id="q-us.foreign_tax.has_redetermination"
						data-focus-facts="us.foreign_tax.has_redetermination"
					>
						<YesNoGate
							id="ftc-redet"
							question="Did any prior-year foreign tax amount change (foreign tax redetermination)?"
							help="Applies only if a foreign government adjusted or refunded a prior year's tax you previously claimed. Most filers answer No."
							value={boolVal('us.foreign_tax.has_redetermination')}
							invalid={redeterminationIssues.length > 0}
							{disabled}
							onchange={(v) => appState.setFact('us.foreign_tax.has_redetermination', v)}
						/>
						{#if redeterminationIssues.length > 0}
							<span class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(redeterminationIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
					</div>
				{/if}
			</div>
		{/if}
	</section>

	{#if f1116PassiveGrossQ && (totalForeignTaxCents > no1116LimitCents || elected === false || f1116PassiveGrossQ.value != null || f1116AdvancedQuestions.some((q) => q.value != null && q.value !== false))}
		<section class="guided-section" id="section-f1116">
			<h4 class="section-kicker">3. Form 1116 (Foreign Tax Credit Calculation)</h4>
			{#if totalForeignTaxCents > no1116LimitCents}
				<p class="section-copy">
					Your creditable foreign taxes ({formatMoney(centsToMoney(totalForeignTaxCents))}) exceed
					the {no1116LimitLabel} direct-credit threshold, so Form 1116 calculates your credit
					automatically on Schedule 3 Line 1. Enter your foreign-source gross income from your
					brokerage foreign-tax supplement below.
				</p>
			{:else}
				<p class="section-copy">
					Form 1116 is computed automatically if you opt out of the direct credit or enter
					foreign-source income below.
				</p>
			{/if}
			<div class="guided-questions-12">
				<QuestionRenderer question={f1116PassiveGrossQ} />
			</div>
			{#if f1116AdvancedQuestions.length > 0}
				<details class="optional-details">
					<summary>Carryovers, general category income &amp; Form 1116 election (optional)</summary>
					<div class="guided-questions-12">
						{#each f1116AdvancedQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</details>
			{/if}
		</section>
	{/if}

	{#if remainingQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">Additional Foreign Tax Details</h4>
			<div class="guided-questions-12">
				{#each remainingQuestions as question (question.fact)}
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

	.guided-section-sub {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.optional-details {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-2);
	}

	.optional-details summary {
		cursor: pointer;
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-secondary);
		padding: var(--space-1) 0;
	}

	.optional-details .guided-questions-12 {
		padding-top: var(--space-2);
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

	.inline-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.statement-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.statement-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: var(--space-1-5) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.statement-copy {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.statement-title {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.statement-meta {
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.status-ok {
		color: var(--refund);
		font-weight: 600;
	}

	.status-warn {
		color: var(--error);
		font-weight: 600;
	}

	.ftc-gate-wrap {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.confirm-row-copy {
		display: flex;
		flex-direction: column;
		gap: var(--space-0-5);
		min-width: 0;
	}

	.confirm-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.confirm-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.confirm-title {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.confirm-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		cursor: pointer;
	}

	.confirm-row strong {
		color: var(--text-primary);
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
