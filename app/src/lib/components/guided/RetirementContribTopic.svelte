<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import type { Question, TaxDocument } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import YesNoGate from './YesNoGate.svelte';

	type IraOwner = 'taxpayer' | 'spouse';

	interface Props {
		questions: Question[];
		allQuestions?: Question[];
		disabled?: boolean;
	}

	let { questions, allQuestions = [], disabled = false }: Props = $props();

	let liveRet = $state({
		iraDed: '0.00',
		saversCredit: '0.00',
		convGross: '0.00',
		convTaxable: '0.00'
	});

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.sch1.l20' }).catch(() => null),
			appState.engine.explain({ id: 'us.sch3.l4' }).catch(() => null),
			appState.engine.explain({ id: 'us.f8606.taxpayer.l16' }).catch(() => null),
			appState.engine.explain({ id: 'us.f8606.spouse.l16' }).catch(() => null),
			appState.engine.explain({ id: 'us.f8606.taxpayer.l18' }).catch(() => null),
			appState.engine.explain({ id: 'us.f8606.spouse.l18' }).catch(() => null)
		]).then(([ira, cr, tpConv, spConv, tpTaxable, spTaxable]) => {
			if (cancelled) return;
			const grossCents =
				moneyToCents(tpConv?.value ?? '0') + moneyToCents(spConv?.value ?? '0');
			const taxableCents =
				moneyToCents(tpTaxable?.value ?? '0') + moneyToCents(spTaxable?.value ?? '0');
			liveRet = {
				iraDed: ira?.value ?? '0.00',
				saversCredit: cr?.value ?? '0.00',
				convGross: centsToMoney(grossCents),
				convTaxable: centsToMoney(taxableCents)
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
		return true;
	}

	function ownerOfFact(fact: string): IraOwner | 'other' {
		if (fact.includes('.spouse.') || fact.endsWith('.spouse')) {
			return 'spouse';
		}
		if (fact.includes('.taxpayer.') || fact.endsWith('.taxpayer')) {
			return 'taxpayer';
		}
		return 'other';
	}

	const isIraFact = (fact: string) =>
		fact.startsWith('us.ira.') ||
		fact.startsWith('us.ira_contributions.') ||
		fact.startsWith('us.f8606.');

	const iraQuestions = $derived(questions.filter((q) => isIraFact(q.fact)));

	const saversQuestions = $derived(
		[...questions.filter((q) => q.fact.startsWith('us.f8880.'))].sort((a, b) => {
			const oa = ownerOfFact(a.fact) === 'spouse' ? 1 : 0;
			const ob = ownerOfFact(b.fact) === 'spouse' ? 1 : 0;
			return oa - ob;
		})
	);

	const otherQuestions = $derived(
		questions.filter((q) => !isIraFact(q.fact) && !q.fact.startsWith('us.f8880.'))
	);

	const sourceQuestions = $derived(allQuestions.length > 0 ? allQuestions : questions);

	const filingStatus = $derived.by(() => {
		const q =
			sourceQuestions.find((x) => x.fact === 'us.filing_status') ??
			appState.progressFederalPage?.questions.find((x) => x.fact === 'us.filing_status');
		return typeof q?.value === 'string' ? q.value : null;
	});

	const hasSpouseQuestions = $derived(
		iraQuestions.some((q) => ownerOfFact(q.fact) === 'spouse')
	);

	const owners = $derived<IraOwner[]>(
		filingStatus === 'mfj' || filingStatus === 'mfs' || hasSpouseQuestions
			? ['taxpayer', 'spouse']
			: ['taxpayer']
	);

	function firstNameFor(owner: IraOwner): string {
		const fact = `id.${owner}.name.first`;
		const q =
			sourceQuestions.find((x) => x.fact === fact) ??
			appState.progressFederalPage?.questions.find((x) => x.fact === fact);
		return typeof q?.value === 'string' ? q.value.trim() : '';
	}

	function ownerTabLabel(owner: IraOwner): string {
		const name = firstNameFor(owner);
		if (owner === 'taxpayer') return name ? `${name} (You)` : 'You (Taxpayer)';
		return name ? `${name} (Spouse)` : 'Spouse';
	}

	function ownerShortLabel(owner: IraOwner): string {
		const name = firstNameFor(owner);
		if (name) return name;
		return owner === 'taxpayer' ? 'you' : 'your spouse';
	}

	function ownerPossessive(owner: IraOwner): string {
		const name = firstNameFor(owner);
		if (name) return `${name}’s`;
		return owner === 'taxpayer' ? 'your' : 'your spouse’s';
	}

	interface Linked1099RRow {
		doc: TaxDocument;
		kindIndex: number;
		owner: IraOwner | 'joint';
		isConversion: boolean;
		gross: string;
	}

	const linked1099RDocs = $derived.by<Linked1099RRow[]>(() => {
		const rows: Linked1099RRow[] = [];
		let rIndex = 0;
		for (const doc of appState.progressDocuments) {
			if (doc.kind.toLowerCase() !== '1099-r') continue;
			const isConversion = doc.data.is_conversion === 'true';
			const isIra = doc.data.box7_ira_sep_simple === 'true';
			const code = doc.data.box7_code || '7';
			if (isConversion || (isIra && ['1', '2', '7', 'S'].includes(code))) {
				const rawOwner = doc.owner || 'taxpayer';
				const owner: IraOwner | 'joint' =
					rawOwner === 'spouse' ? 'spouse' : rawOwner === 'joint' ? 'joint' : 'taxpayer';
				rows.push({
					doc,
					kindIndex: rIndex,
					owner,
					isConversion,
					gross: doc.data.box1_gross ?? '0.00'
				});
			}
			rIndex += 1;
		}
		return rows;
	});

	let hasIraOverride = $state<Partial<Record<IraOwner, boolean | null>>>({});
	let hasSaversOverride = $state<boolean | null>(null);

	const iraLimitCopy = $derived(
		appState.taxYear >= 2026 ? '$7,500 ($8,600 if age 50+)' : '$7,000 ($8,000 if age 50+)'
	);

	const DIRECT_CONTRIB_FIELDS = new Set([
		'us.ira_contributions',
		'traditional_contribution',
		'roth_contributions'
	]);

	const DIRECT_FIELD_ORDER = new Map<string, number>([
		['us.ira_contributions', 0],
		['traditional_contribution', 1],
		['roth_contributions', 2]
	]);

	const F8606_BASIS_FIELDS = new Set(['prior_basis', 'year_end_value', 'l2']);

	const OPTIONAL_TIMING_FIELDS = new Set([
		'contributions_in_2026',
		'contributions_in_2027',
		'elected_deduction',
		'compensation'
	]);

	const WITHDRAWAL_FIELDS = new Set([
		'roth_distributions',
		'roth_qualified_distributions',
		'roth_is_age_59_half',
		'roth_history_confirmed',
		'roth_full_liquidation_confirmed',
		'roth_year_end_value'
	]);

	function suffixFor(fact: string): string {
		if (fact.startsWith('us.ira_contributions.')) return 'us.ira_contributions';
		return fact.split('.').pop() ?? fact;
	}

	function partitionOwnerQuestions(owner: IraOwner) {
		const own = iraQuestions.filter((q) => {
			const o = ownerOfFact(q.fact);
			return o === owner || (owner === 'taxpayer' && o === 'other');
		});
		const direct: Question[] = [];
		const f8606Basis: Question[] = [];
		const optionalTiming: Question[] = [];
		const withdrawals: Question[] = [];
		for (const q of own) {
			const s = suffixFor(q.fact);
			if (DIRECT_CONTRIB_FIELDS.has(s)) {
				direct.push(q);
			} else if (F8606_BASIS_FIELDS.has(s)) {
				f8606Basis.push(q);
			} else if (OPTIONAL_TIMING_FIELDS.has(s)) {
				optionalTiming.push(q);
			} else if (WITHDRAWAL_FIELDS.has(s)) {
				withdrawals.push(q);
			} else {
				direct.push(q);
			}
		}
		direct.sort((a, b) => {
			const oa = DIRECT_FIELD_ORDER.get(suffixFor(a.fact)) ?? 50;
			const ob = DIRECT_FIELD_ORDER.get(suffixFor(b.fact)) ?? 50;
			return oa - ob;
		});
		f8606Basis.sort((a, b) => {
			const oa = suffixFor(a.fact) === 'year_end_value' ? 1 : 0;
			const ob = suffixFor(b.fact) === 'year_end_value' ? 1 : 0;
			return oa - ob;
		});
		const focusedHere = Boolean(appState.focusFactId && own.some((q) => q.fact === appState.focusFactId));
		const hasDirectAnswer = direct.some(hasAnswer);
		return {
			direct,
			f8606Basis,
			optionalTiming,
			withdrawals,
			focusedHere,
			hasDirectAnswer,
			basisFocused: Boolean(
				appState.focusFactId && f8606Basis.some((q) => q.fact === appState.focusFactId)
			),
			optionalFocused: Boolean(
				appState.focusFactId && optionalTiming.some((q) => q.fact === appState.focusFactId)
			),
			optionalOpen: optionalTiming.some((q) => hasAnswer(q) || q.fact === appState.focusFactId),
			withdrawalsOpen: withdrawals.some((q) => hasAnswer(q) || q.fact === appState.focusFactId)
		};
	}

	const ownerBuckets = $derived<Record<IraOwner, ReturnType<typeof partitionOwnerQuestions>>>({
		taxpayer: partitionOwnerQuestions('taxpayer'),
		spouse: partitionOwnerQuestions('spouse')
	});

	function gateValueFor(owner: IraOwner): boolean | null {
		const ov = hasIraOverride[owner];
		if (ov !== undefined && ov !== null) return ov;
		const bucket = ownerBuckets[owner];
		if (bucket.hasDirectAnswer || bucket.focusedHere) return true;
		return null;
	}

	const hasSavers = $derived<boolean | null>(
		hasSaversOverride !== null ? hasSaversOverride : saversQuestions.some(hasAnswer) ? true : null
	);

	function open1099RDocuments() {
		appState.openDocumentsSection('income');
	}

	function open1099RTarget(kindIndex: number) {
		appState.openDocumentTarget('1099-r', kindIndex, 'f8606');
	}

	const saversSectionNum = $derived(iraQuestions.length > 0 ? owners.length + 1 : 1);
</script>

<div class="guided-surface" data-testid="retirement-contrib-guided-topic">
	<LiveCalcStrip
		ariaLabel="IRA and Saver's Credit Summary"
		items={[
			{
				label: `${appState.taxYear} IRA Limit`,
				value: appState.taxYear >= 2026 ? '$7,500' : '$7,000',
				hint: appState.taxYear >= 2026 ? '+$1,100 if 50+' : '+$1,000 if 50+'
			},
			{
				label: 'IRA Ded. (L20)',
				value: formatMoney(liveRet.iraDed),
				tone: moneyToCents(liveRet.iraDed) > 0n ? 'positive' : 'primary'
			},
			{
				label: 'Roth Conv. (F8606)',
				value: formatMoney(liveRet.convGross),
				hint:
					moneyToCents(liveRet.convGross) > 0n
						? `Taxable: ${formatMoney(liveRet.convTaxable)}`
						: 'From Form 1099-R',
				tone:
					moneyToCents(liveRet.convGross) > 0n && moneyToCents(liveRet.convTaxable) === 0n
						? 'positive'
						: 'default'
			},
			{
				label: "Saver's Cr. (L4)",
				value: formatMoney(liveRet.saversCredit),
				tone: moneyToCents(liveRet.saversCredit) > 0n ? 'positive' : 'default'
			}
		]}
	/>

	{#if iraQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">Backdoor Roth IRA (Form 1099-R)</h4>
			<p class="backdoor-lead">
				Backdoor Roth IRA conversions (Form 8606) are entered directly on each person’s
				<strong>Form 1099-R</strong> in <em>Tax Documents → Income</em> — one form per person.
			</p>

			{#if linked1099RDocs.length > 0}
				<div class="linked-1099r-list" role="list" aria-label="Linked Form 1099-R IRA statements">
					{#each linked1099RDocs as row (row.doc.id)}
						<div class="linked-1099r-row" role="listitem">
							<div class="linked-1099r-info">
								<span class="linked-owner">
									{row.owner === 'joint' ? 'Joint (choose owner)' : ownerTabLabel(row.owner)}
								</span>
								<span class="linked-title">{row.doc.title || 'Form 1099-R'}</span>
								<span class="linked-amount tabular-nums">{formatMoney(row.gross)}</span>
								{#if row.isConversion}
									<span class="linked-status is-converted">Roth conversion</span>
								{:else}
									<span class="linked-status is-pending">Needs conversion check</span>
								{/if}
							</div>
							<button
								type="button"
								class="btn btn-secondary btn-sm linked-open-btn"
								{disabled}
								onclick={() => open1099RTarget(row.kindIndex)}
							>
								Open 1099-R →
							</button>
						</div>
					{/each}
				</div>
			{/if}

			<div class="ira-action-row">
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					{disabled}
					onclick={open1099RDocuments}
				>
					<Icon name="document" size={14} />
					<span>Open Tax Documents (Form 1099-R) →</span>
				</button>
			</div>

			<GuidedExample title="Backdoor Roth IRA &amp; Mega Backdoor Roth — Step-by-Step Guide">
				<div class="guide-block">
					<p class="guide-heading">Backdoor Roth IRA (Example: $7,000 contribution → Roth conversion)</p>
					<ol class="guide-steps">
						<li>
							<strong>Open or add that person’s Form 1099-R</strong> in <em>Tax Documents → Income</em>
							and set <strong>Belongs to</strong> to their name (one 1099-R per person if married).
						</li>
						<li>
							<strong>Box 1:</strong> enter the gross amount converted (e.g. <code>$7,000.00</code>,
							or <code>$7,002.00</code> if it earned $2 interest before converting).
						</li>
						<li>
							<strong>Box 7:</strong> pick code <code>2</code> (under 59½) or <code>7</code> (59½+),
							and check <strong>Converted to a Roth IRA (Form 8606)</strong> (this also checks
							<em>IRA / SEP / SIMPLE</em>).
						</li>
						<li>
							<strong>Fill in the Form 8606 fields right below Box 7 on that 1099-R:</strong> enter your
							{appState.taxYear} Traditional IRA contribution (e.g. <code>$7,000.00</code>), then click
							<strong>Set $0</strong> for <em>Prior-year basis</em> and <em>Dec 31 balance</em> if you had
							no leftover Traditional/SEP/SIMPLE IRA balance.
						</li>
					</ol>
					<p class="guide-result">
						Result: <strong>Converted $7,000.00 · Taxable $0.00</strong> (gray <code>$0.00</code> placeholders
						are blank — always type a number or click <strong>Set $0</strong>).
					</p>
				</div>
				<div class="guide-block">
					<p class="guide-heading">Mega Backdoor Roth (Workplace 401(k) After-Tax → Roth 401(k) / Roth IRA)</p>
					<p class="guide-copy">
						A Mega Backdoor Roth is a <strong>401(k) plan rollover — NOT an IRA contribution</strong>.
						Do <em>not</em> enter it on this page or on Form 8606. Instead, enter your 401(k) Form 1099-R
						in <em>Tax Documents → Income</em> with <strong>Box 7 = G</strong>,
						<strong>IRA / SEP / SIMPLE unchecked</strong>, <strong>Box 1</strong> = gross rollover,
						<strong>Box 2a</strong> = taxable earnings (often <code>$0.00</code>), and
						<strong>Box 5</strong> = after-tax employee contributions.
					</p>
				</div>
				<div class="guide-block">
					<p class="guide-heading">Traditional vs. Direct Roth IRA (Sections below)</p>
					<p class="guide-copy">
						Only use the direct contribution sections below if you did <em>not</em> already enter a
						Backdoor Roth contribution on Form 1099-R (or if you made a regular deductible Traditional or
						direct Roth IRA contribution).
					</p>
				</div>
			</GuidedExample>
		</section>

		{#each owners as owner, idx (owner)}
			{@const bucket = ownerBuckets[owner]}
			{@const personLabel = ownerTabLabel(owner)}
			{@const shortName = ownerShortLabel(owner)}
			{@const possessive = ownerPossessive(owner)}
			{@const expanded = gateValueFor(owner)}
			<section
				class="guided-section"
				data-testid={`ira-owner-section-${owner}`}
			>
				<h4 class="section-kicker">{idx + 1}. {personLabel} — Direct IRA Contributions</h4>
				<YesNoGate
					id={`ret-ira-${owner}`}
					question={`Did ${personLabel} make a Traditional or direct Roth IRA contribution for ${appState.taxYear}?`}
					help={`Do not include workplace 401(k)/403(b) contributions or Mega Backdoor Roth rollovers. The ${appState.taxYear} combined IRA limit is ${iraLimitCopy}. If you entered a Backdoor Roth contribution on Form 1099-R, it already appears here.`}
					value={expanded}
					yesLabel={`Yes — enter ${possessive} IRA contributions`}
					noLabel={`No IRA contributions for ${shortName}`}
					{disabled}
					onchange={(val) => {
						hasIraOverride = { ...hasIraOverride, [owner]: val };
					}}
				/>

				{#if expanded === true}
					<div class="guided-questions-12">
						{#each bucket.direct as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>

					{#if bucket.f8606Basis.length > 0}
						<details class="ira-optional-panel" open={bucket.basisFocused}>
							<summary class="ira-optional-summary">
								Form 8606 prior-year basis &amp; Dec 31 balance — usually entered on Form 1099-R
							</summary>
							<div class="ira-optional-grid">
								{#each bucket.f8606Basis as question (question.fact)}
									<QuestionRenderer {question} />
								{/each}
							</div>
						</details>
					{/if}

					{#if bucket.optionalTiming.length > 0}
						<details class="ira-optional-panel" open={bucket.optionalOpen}>
							<summary class="ira-optional-summary">
								Optional: Jan–Apr {appState.taxYear + 1} contribution timing, custom deduction limit, or low-income compensation split
							</summary>
							<div class="ira-optional-grid">
								{#each bucket.optionalTiming as question (question.fact)}
									<QuestionRenderer {question} />
								{/each}
							</div>
						</details>
					{/if}

					{#if bucket.withdrawals.length > 0}
						<details class="ira-optional-panel" open={bucket.withdrawalsOpen}>
							<summary class="ira-optional-summary">
								Roth IRA withdrawals or prior-year excess (Form 8606 Part III — skip if you only contributed or converted)
							</summary>
							<div class="ira-optional-grid">
								{#each bucket.withdrawals as question (question.fact)}
									<QuestionRenderer {question} />
								{/each}
							</div>
						</details>
					{/if}
				{/if}
			</section>
		{/each}
	{/if}

	{#if saversQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">{saversSectionNum}. Saver's Credit (Form 8880)</h4>
			<YesNoGate
				id="ret-savers"
				question="Would you like to check eligibility for the Retirement Savings Contributions Credit (Form 8880)?"
				help="Available to lower- and moderate-income taxpayers who contributed to a 401(k), 403(b), 457(b), or IRA, are age 18+, not a full-time student, and not claimed as a dependent."
				value={hasSavers}
				yesLabel="Yes — check Saver's Credit"
				noLabel="No / skip Saver's Credit"
				{disabled}
				onchange={(val) => (hasSaversOverride = val)}
			/>
			{#if hasSavers === true}
				<div class="guided-questions-12">
					{#each saversQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			{/if}
		</section>
	{/if}

	{#if otherQuestions.length > 0}
		<section class="guided-section">
			<h4 class="section-kicker">Additional Retirement Contribution Details</h4>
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

	.backdoor-lead {
		margin: 0;
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-secondary);
	}

	.linked-1099r-list {
		display: flex;
		flex-direction: column;
		border-top: 1px solid var(--border-subtle);
	}

	.linked-1099r-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.linked-1099r-info {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
		min-width: 0;
		font-size: var(--text-xs);
	}

	.linked-owner {
		font-weight: 700;
		color: var(--text-primary);
	}

	.linked-title {
		color: var(--text-secondary);
	}

	.linked-amount {
		font-family: var(--font-mono);
		font-weight: 600;
		color: var(--text-primary);
	}

	.linked-status {
		font-size: var(--text-2xs);
		font-weight: 600;
		padding: 2px 7px;
		border-radius: 999px;
		white-space: nowrap;
	}

	.linked-status.is-converted {
		background: var(--refund-bg);
		color: var(--refund);
		border: 1px solid var(--refund-border);
	}

	.linked-status.is-pending {
		background: var(--owed-bg);
		color: var(--owed);
		border: 1px solid var(--owed-border);
	}

	.linked-open-btn {
		flex-shrink: 0;
		white-space: nowrap;
	}

	.guide-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		margin-top: var(--space-2);
	}

	.guide-block:first-child {
		margin-top: 0;
	}

	.guide-heading {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.guide-copy,
	.guide-result {
		margin: 0;
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-secondary);
	}

	.guide-result {
		margin-top: var(--space-1);
	}

	.guide-steps {
		margin: 0;
		padding-left: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-secondary);
	}

	.ira-action-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.ira-optional-panel {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-2);
	}

	.ira-optional-summary {
		cursor: pointer;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		list-style: none;
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.ira-optional-summary::before {
		content: '▸';
		font-size: 11px;
		color: var(--text-muted);
	}

	.ira-optional-panel[open] > .ira-optional-summary::before {
		content: '▾';
	}

	.ira-optional-summary::-webkit-details-marker {
		display: none;
	}

	.ira-optional-summary:hover {
		color: var(--text-primary);
	}

	.ira-optional-grid {
		margin-top: var(--space-2-5);
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	@media (max-width: 720px) {
		.guided-questions-12,
		.ira-optional-grid {
			grid-template-columns: 1fr;
		}
	}
</style>
