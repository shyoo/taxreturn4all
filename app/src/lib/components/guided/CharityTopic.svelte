<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import { sanitizeDiagnosticMessage } from '../../engine/progress';
	import type { Diagnostic, Question } from '../../engine/types';
	import { formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import YesNoGate from './YesNoGate.svelte';

	interface Props {
		mode: 'itemized_charity' | 'charity_f8283';
		questions: Question[];
		disabled?: boolean;
	}

	let { mode, questions, disabled = false }: Props = $props();

	let liveCharity = $state({ total: '0.00', stdDed: '0.00', itemized: '0.00', saltIncluded: '0.00' });
	let cash0Amount = $state('');
	let cash0Eligible = $state(false);
	let cash0Ack = $state(false);
	let noncash0Amount = $state('');
	let noncash0Eligible = $state(false);
	let noncash0Ack = $state(false);

	let lastSeenValues: Record<string, unknown> = {};

	function syncBoolFromQuestions(fact: string, apply: (val: boolean) => void) {
		const q = questions.find((item) => item.fact === fact);
		if (!q) return;
		if (fact in lastSeenValues && lastSeenValues[fact] === q.value) return;
		lastSeenValues[fact] = q.value;
		apply(q.value === true);
	}

	function syncMoneyFromQuestions(fact: string, apply: (val: string) => void) {
		const q = questions.find((item) => item.fact === fact);
		if (!q) return;
		if (fact in lastSeenValues && lastSeenValues[fact] === q.value) return;
		lastSeenValues[fact] = q.value;
		apply(typeof q.value === 'string' && moneyToCents(q.value) > 0n ? q.value : '');
	}

	function seedFromQuestions() {
		syncMoneyFromQuestions('us.scha.charity.cash_first.0.amount', (v) => (cash0Amount = v));
		syncBoolFromQuestions('us.scha.charity.cash_first.0.is_eligible', (v) => (cash0Eligible = v));
		syncBoolFromQuestions('us.scha.charity.cash_first.0.has_acknowledgment', (v) => (cash0Ack = v));
		syncMoneyFromQuestions('us.scha.charity.ordinary_first.0.amount', (v) => (noncash0Amount = v));
		syncBoolFromQuestions(
			'us.scha.charity.ordinary_first.0.is_eligible',
			(v) => (noncash0Eligible = v)
		);
		syncBoolFromQuestions(
			'us.scha.charity.ordinary_first.0.has_acknowledgment',
			(v) => (noncash0Ack = v)
		);
	}

	$effect(() => {
		void questions;
		seedFromQuestions();
	});

	$effect(() => {
		void appState.deltaCounter;
		const hasCash0InQuestions = questions.some(
			(q) => q.fact === 'us.scha.charity.cash_first.0.amount'
		);
		const hasNoncash0InQuestions = questions.some(
			(q) => q.fact === 'us.scha.charity.ordinary_first.0.amount'
		);
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.scha.l14' }).catch(() => null),
			appState.engine.explain({ id: 'us.f1040.l12e' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.ws.charity.l10' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.ws.charity.l9' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l5e' }).catch(() => null)
		]).then(([ch, ded, cashWs, noncashWs, saltLine]) => {
			if (cancelled) return;
			const stdVal = ded?.inputs.find((i) => i.id.includes('std_deduction'))?.value ?? '0.00';
			const itemVal =
				ded?.inputs.find((i) => i.id.includes('scha.l17') || i.id.includes('itemized'))?.value ??
				'0.00';
			liveCharity = {
				total: ch?.value ?? '0.00',
				stdDed: stdVal,
				itemized: itemVal,
				saltIncluded: saltLine?.value ?? '0.00'
			};
			if (cashWs && !hasCash0InQuestions) {
				const amt = cashWs.inputs.find((i) => i.id === 'us.scha.charity.cash_first.0.amount')?.value;
				const elig = cashWs.inputs.find((i) => i.id === 'us.scha.charity.cash_first.0.is_eligible')?.value;
				const ack = cashWs.inputs.find((i) => i.id === 'us.scha.charity.cash_first.0.has_acknowledgment')?.value;
				cash0Amount = amt && moneyToCents(amt) > 0n ? amt : '';
				cash0Eligible = elig === 'true';
				cash0Ack = ack === 'true';
			}
			if (noncashWs && !hasNoncash0InQuestions) {
				const amt = noncashWs.inputs.find((i) => i.id === 'us.scha.charity.ordinary_first.0.amount')?.value;
				const elig = noncashWs.inputs.find((i) => i.id === 'us.scha.charity.ordinary_first.0.is_eligible')?.value;
				const ack = noncashWs.inputs.find((i) => i.id === 'us.scha.charity.ordinary_first.0.has_acknowledgment')?.value;
				noncash0Amount = amt && moneyToCents(amt) > 0n ? amt : '';
				noncash0Eligible = elig === 'true';
				noncash0Ack = ack === 'true';
			}
		});
		return () => {
			cancelled = true;
		};
	});

	function hasAnswer(q: Question): boolean {
		const v = q.value;
		if (v === null || v === undefined || v === '' || v === false) return false;
		if (typeof v === 'string' && moneyToCents(v) === 0n && q.kind === 'money') return false;
		return true;
	}

	// --- Mode A: itemized_charity partitioning ---
	const DIRECT_CASH_FACTS = new Set([
		'us.scha.charity.cash_first.0.amount',
		'us.scha.charity.cash_first.0.is_eligible',
		'us.scha.charity.cash_first.0.has_acknowledgment',
		'us.scha.charity.cash_first.0.benefits'
	]);
	const DIRECT_NONCASH_FACTS = new Set([
		'us.scha.charity.ordinary_first.0.amount',
		'us.scha.charity.ordinary_first.0.is_eligible',
		'us.scha.charity.ordinary_first.0.has_acknowledgment',
		'us.scha.charity.ordinary_first.0.is_noncash',
		'us.scha.charity.ordinary_first.0.benefits'
	]);

	const extraCashQuestions = $derived(
		questions.filter(
			(q) =>
				!DIRECT_CASH_FACTS.has(q.fact) &&
				(q.fact.includes('cash') ||
					q.fact.includes('check') ||
					q.fact === 'us.charity.non_itemizer_cash')
		)
	);
	const extraNoncashQuestions = $derived(
		questions.filter(
			(q) =>
				!DIRECT_CASH_FACTS.has(q.fact) &&
				!DIRECT_NONCASH_FACTS.has(q.fact) &&
				!extraCashQuestions.includes(q) &&
				(q.fact.includes('noncash') ||
					q.fact.includes('property') ||
					q.fact.includes('ordinary_first') ||
					q.fact.includes('capital_gain'))
		)
	);
	const specialtyCharityQuestions = $derived(
		questions.filter(
			(q) =>
				!DIRECT_CASH_FACTS.has(q.fact) &&
				!DIRECT_NONCASH_FACTS.has(q.fact) &&
				!extraCashQuestions.includes(q) &&
				!extraNoncashQuestions.includes(q)
		)
	);
	const hasSpecialtyCharityValues = $derived(specialtyCharityQuestions.some(hasAnswer));

	const blockingDiagnostics = $derived(
		appState.diagnostics.filter((d) => d.severity === 'error' || d.severity === 'unsupported')
	);

	function charityIssuesFor(base: string, field: 'amount' | 'eligible' | 'ack'): Diagnostic[] {
		return blockingDiagnostics.filter((d) => {
			const ids = d.ids ?? [];
			const msg = d.message ?? '';
			const cit = d.citation ?? '';
			const isAck = /\$250|acknowledgment/i.test(msg) || /\$250/i.test(cit);
			if (field === 'amount') {
				return ids.includes(`${base}.amount`);
			}
			if (field === 'ack') {
				return ids.includes(`${base}.has_acknowledgment`) || (ids.includes(base) && isAck);
			}
			return ids.includes(`${base}.is_eligible`) || (ids.includes(base) && !isAck);
		});
	}

	const cash0AmountIssues = $derived(charityIssuesFor('us.scha.charity.cash_first.0', 'amount'));
	const cash0EligibleIssues = $derived(charityIssuesFor('us.scha.charity.cash_first.0', 'eligible'));
	const cash0AckIssues = $derived(charityIssuesFor('us.scha.charity.cash_first.0', 'ack'));
	const cash0AmountAttention = $derived(cash0AmountIssues.length > 0);
	const cash0EligibleAttention = $derived(cash0EligibleIssues.length > 0 && !cash0Eligible);
	const cash0AckAttention = $derived(cash0AckIssues.length > 0 && !cash0Ack);
	const cash0HasAnyAttention = $derived(
		cash0AmountAttention || cash0EligibleAttention || cash0AckAttention
	);

	const noncash0AmountIssues = $derived(
		charityIssuesFor('us.scha.charity.ordinary_first.0', 'amount')
	);
	const noncash0EligibleIssues = $derived(
		charityIssuesFor('us.scha.charity.ordinary_first.0', 'eligible')
	);
	const noncash0AckIssues = $derived(charityIssuesFor('us.scha.charity.ordinary_first.0', 'ack'));
	const noncash0AmountAttention = $derived(noncash0AmountIssues.length > 0);
	const noncash0EligibleAttention = $derived(
		noncash0EligibleIssues.length > 0 && !noncash0Eligible
	);
	const noncash0AckAttention = $derived(noncash0AckIssues.length > 0 && !noncash0Ack);
	const noncash0HasAnyAttention = $derived(
		noncash0AmountAttention || noncash0EligibleAttention || noncash0AckAttention
	);

	let gaveCashOverride = $state<boolean | null>(null);
	let gaveNoncashOverride = $state<boolean | null>(null);

	$effect(() => {
		const focus = appState.focusFactId;
		if (!focus) return;
		if (focus.startsWith('us.scha.charity.cash_first.')) {
			gaveCashOverride = true;
		} else if (focus.startsWith('us.scha.charity.ordinary_first.')) {
			gaveNoncashOverride = true;
		}
	});

	const gaveCash = $derived<boolean | null>(
		gaveCashOverride !== null
			? gaveCashOverride
			: moneyToCents(cash0Amount) > 0n || extraCashQuestions.some(hasAnswer) || cash0HasAnyAttention
				? true
				: null
	);
	const gaveNoncash = $derived<boolean | null>(
		gaveNoncashOverride !== null
			? gaveNoncashOverride
			: moneyToCents(noncash0Amount) > 0n ||
				  extraNoncashQuestions.some(hasAnswer) ||
				  noncash0HasAnyAttention
				? true
				: null
	);
	const noncashTotalCents = $derived(
		moneyToCents(noncash0Amount) +
			extraNoncashQuestions
				.filter((q) => q.kind === 'money')
				.reduce((sum, q) => sum + moneyToCents(typeof q.value === 'string' ? q.value : '0'), 0n)
	);
	const charityCarryovers = $derived(appState.carryoverHistory?.charitable ?? []);

	async function handleCash0Amount(val: string) {
		const cents = moneyToCents(val);
		cash0Amount = cents > 0n ? val : '';
		await appState.setFact('us.scha.charity.cash_first.0.amount', cents > 0n ? val : null);
	}

	async function handleCash0Eligible(checked: boolean) {
		cash0Eligible = checked;
		await appState.setFact('us.scha.charity.cash_first.0.is_eligible', checked ? true : null);
	}

	async function handleCash0Ack(checked: boolean) {
		cash0Ack = checked;
		await appState.setFact('us.scha.charity.cash_first.0.has_acknowledgment', checked ? true : null);
	}

	async function handleNoncash0Amount(val: string) {
		const cents = moneyToCents(val);
		noncash0Amount = cents > 0n ? val : '';
		if (cents > 0n) {
			await appState.setFacts([
				['us.scha.charity.ordinary_first.0.amount', val],
				['us.scha.charity.ordinary_first.0.is_noncash', true]
			]);
		} else {
			await appState.setFacts([
				['us.scha.charity.ordinary_first.0.amount', null],
				['us.scha.charity.ordinary_first.0.is_noncash', null]
			]);
		}
	}

	async function handleNoncash0Eligible(checked: boolean) {
		noncash0Eligible = checked;
		await appState.setFact('us.scha.charity.ordinary_first.0.is_eligible', checked ? true : null);
	}

	async function handleNoncash0Ack(checked: boolean) {
		noncash0Ack = checked;
		await appState.setFact('us.scha.charity.ordinary_first.0.has_acknowledgment', checked ? true : null);
	}

	// --- Mode B: charity_f8283 partitioning (Form 8283 Section A Row 1) ---
	const f8283Step1 = $derived(
		questions.filter((q) =>
			['.donee', '.description', '.date_contributed', '.is_vehicle'].some((s) =>
				q.fact.endsWith(s)
			)
		)
	);
	const f8283Step2 = $derived(
		questions.filter((q) =>
			['.date_acquired', '.acquisition_manner', '.basis', '.fmv', '.fmv_method', '.category'].some(
				(s) => q.fact.endsWith(s)
			)
		)
	);
	const f8283Step3 = $derived(
		questions.filter(
			(q) => !f8283Step1.includes(q) && !f8283Step2.includes(q)
		)
	);
	let hasLargeNoncashOverride = $state<boolean | null>(null);
	const hasLargeNoncash = $derived<boolean | null>(
		hasLargeNoncashOverride !== null
			? hasLargeNoncashOverride
			: questions.some(hasAnswer)
				? true
				: null
	);
</script>

<div class="guided-surface" data-testid={mode === 'charity_f8283' ? 'charity-f8283-guided-topic' : 'charity-guided-topic'}>
	<LiveCalcStrip
		ariaLabel="Charitable Deduction Impact"
		items={[
			{
				label: 'Schedule A Charity (Line 14)',
				value: formatMoney(liveCharity.total),
				tone: 'primary'
			},
			{
				label: 'Total Itemized Deductions',
				value: formatMoney(liveCharity.itemized),
				hint:
					moneyToCents(liveCharity.saltIncluded) > 0n
						? `Includes ${formatMoney(liveCharity.saltIncluded)} state/local taxes (W-2/1099)`
						: undefined
			},
			{
				label: 'Standard Deduction',
				value: formatMoney(liveCharity.stdDed),
				hint:
					moneyToCents(liveCharity.itemized) > moneyToCents(liveCharity.stdDed)
						? 'Itemizing saves more'
						: 'Standard deduction currently higher'
			}
		]}
	/>

	{#if mode === 'itemized_charity'}
		<section class="guided-section">
			<h4 class="section-kicker">1. Cash, Check &amp; Card Donations</h4>
			<YesNoGate
				id="charity-cash"
				question={`Did you donate cash, checks, or credit-card gifts to qualified 501(c)(3) charities in ${appState.taxYear}?`}
				help={appState.taxYear >= 2026
					? 'In TY2026, even non-itemizers can deduct up to $1,000 ($2,000 MFJ) of cash gifts to public charities (IRC § 170(p)). Keep receipts for any gift of $250 or more.'
					: 'Charitable donations count toward itemized deductions (Schedule A) when your total itemized deductions beat the standard deduction. Keep a written receipt for any single gift of $250 or more (IRS Pub. 526).'}
				value={gaveCash}
				yesLabel="Yes — I made cash/card donations"
				noLabel="No cash donations"
				{disabled}
				onchange={(val) => (gaveCashOverride = val)}
			/>

			<GuidedExample title="What counts (and what does not count)">
				<p>
					<strong>Qualifies:</strong> Cash, checks, payroll giving, or credit-card gifts to registered
					501(c)(3) charities, churches, schools, or food banks (for example, $500 to the Red Cross).
				</p>
				<p>
					<strong>Does not qualify:</strong> GoFundMe gifts to individuals, political campaign donations,
					or the value of your volunteered time.
				</p>
			</GuidedExample>

			{#if gaveCash === true}
				<div class="charity-entry-grid">
					<div
						class="field-cell span-5"
						class:t4a-field-attention={cash0AmountAttention}
						data-focus-facts="us.scha.charity.cash_first.0.amount"
					>
						<span class="field-label">Total cash, check &amp; card donations to 501(c)(3) charities</span>
						<div class="money-bound">
							<MoneyInput
								id="input-us.scha.charity.cash_first.0.amount"
								ariaLabel="Total cash, check, and card charitable donations"
								placeholder="$0.00"
								value={cash0Amount}
								invalid={cash0AmountAttention}
								ariaDescribedby={cash0AmountAttention ? 'charity-cash-amount-error' : ''}
								{disabled}
								onchange={handleCash0Amount}
							/>
						</div>
						{#if cash0AmountAttention}
							<span id="charity-cash-amount-error" class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(cash0AmountIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
						<span class="field-hint">Qualifies for the 60% AGI cash limit (Schedule A Line 11).</span>
					</div>

					<div class="verify-stack span-7">
						<label
							class="verify-row"
							class:t4a-field-attention={cash0EligibleAttention}
							id="q-us.scha.charity.cash_first.0"
							data-focus-facts="us.scha.charity.cash_first.0 us.scha.charity.cash_first.0.is_eligible"
						>
							<input
								id="input-us.scha.charity.cash_first.0.is_eligible"
								type="checkbox"
								class="t4a-checkbox is-verified"
								checked={cash0Eligible}
								aria-invalid={cash0EligibleAttention ? 'true' : undefined}
								{disabled}
								onchange={(e) => handleCash0Eligible((e.currentTarget as HTMLInputElement).checked)}
							/>
							<span class="verify-row-copy">
								<span><strong>Qualified 501(c)(3) charity</strong> — Paid during {appState.taxYear} with no goods or services received in return.</span>
								{#if cash0EligibleAttention}
									<span class="t4a-field-error" role="alert">
										<Icon name="error" size={13} />
										<span>{sanitizeDiagnosticMessage(cash0EligibleIssues[0].message, appState.progressDocuments)}</span>
									</span>
								{/if}
							</span>
						</label>
						{#if moneyToCents(cash0Amount) >= 25_000n || cash0Ack || cash0AckAttention}
							<label
								class="verify-row"
								class:t4a-field-attention={cash0AckAttention}
								data-focus-facts="us.scha.charity.cash_first.0.has_acknowledgment"
							>
								<input
									id="input-us.scha.charity.cash_first.0.has_acknowledgment"
									type="checkbox"
									class="t4a-checkbox is-verified"
									checked={cash0Ack}
									aria-invalid={cash0AckAttention ? 'true' : undefined}
									{disabled}
									onchange={(e) => handleCash0Ack((e.currentTarget as HTMLInputElement).checked)}
								/>
								<span class="verify-row-copy">
									<span><strong>Written acknowledgment ($250+)</strong> — I have a written receipt from the charity for each single gift of $250 or more.</span>
									{#if cash0AckAttention}
										<span class="t4a-field-error" role="alert">
											<Icon name="error" size={13} />
											<span>{sanitizeDiagnosticMessage(cash0AckIssues[0].message, appState.progressDocuments)}</span>
										</span>
									{/if}
								</span>
							</label>
						{/if}
					</div>
				</div>

				{#if extraCashQuestions.length > 0}
					<div class="guided-questions-12">
						{#each extraCashQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				{/if}
			{/if}
		</section>

		<section class="guided-section">
			<h4 class="section-kicker">2. Noncash Donations (Clothing, Household Items, Stock)</h4>
			<YesNoGate
				id="charity-noncash"
				question={`Did you donate physical goods (clothing, furniture, Goodwill drop-offs) or appreciated stock in ${appState.taxYear}?`}
				help="Value donated items at thrift-shop Fair Market Value (what a buyer would pay today in used condition), not original retail price. If total noncash donations exceed $500, IRS Form 8283 is also required."
				value={gaveNoncash}
				yesLabel="Yes — I donated items or stock"
				noLabel="No noncash donations"
				{disabled}
				onchange={(val) => (gaveNoncashOverride = val)}
			/>

			{#if gaveNoncash === true}
				<div class="charity-entry-grid">
					<div
						class="field-cell span-5"
						class:t4a-field-attention={noncash0AmountAttention}
						data-focus-facts="us.scha.charity.ordinary_first.0.amount"
					>
						<span class="field-label">Total Fair Market Value of donated items</span>
						<div class="money-bound">
							<MoneyInput
								id="input-us.scha.charity.ordinary_first.0.amount"
								ariaLabel="Total fair market value of noncash charitable donations"
								placeholder="$0.00"
								value={noncash0Amount}
								invalid={noncash0AmountAttention}
								ariaDescribedby={noncash0AmountAttention ? 'charity-noncash-amount-error' : ''}
								{disabled}
								onchange={handleNoncash0Amount}
							/>
						</div>
						{#if noncash0AmountAttention}
							<span id="charity-noncash-amount-error" class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(noncash0AmountIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
						<span class="field-hint">Thrift-shop value of items in good used condition (Schedule A Line 12).</span>
					</div>

					<div class="verify-stack span-7">
						<label
							class="verify-row"
							class:t4a-field-attention={noncash0EligibleAttention}
							id="q-us.scha.charity.ordinary_first.0"
							data-focus-facts="us.scha.charity.ordinary_first.0 us.scha.charity.ordinary_first.0.is_eligible"
						>
							<input
								id="input-us.scha.charity.ordinary_first.0.is_eligible"
								type="checkbox"
								class="t4a-checkbox is-verified"
								checked={noncash0Eligible}
								aria-invalid={noncash0EligibleAttention ? 'true' : undefined}
								{disabled}
								onchange={(e) => handleNoncash0Eligible((e.currentTarget as HTMLInputElement).checked)}
							/>
							<span class="verify-row-copy">
								<span><strong>Qualified charity &amp; good condition</strong> — Donated to a 501(c)(3) charity in good used condition or better.</span>
								{#if noncash0EligibleAttention}
									<span class="t4a-field-error" role="alert">
										<Icon name="error" size={13} />
										<span>{sanitizeDiagnosticMessage(noncash0EligibleIssues[0].message, appState.progressDocuments)}</span>
									</span>
								{/if}
							</span>
						</label>
						{#if moneyToCents(noncash0Amount) >= 25_000n || noncash0Ack || noncash0AckAttention}
							<label
								class="verify-row"
								class:t4a-field-attention={noncash0AckAttention}
								data-focus-facts="us.scha.charity.ordinary_first.0.has_acknowledgment"
							>
								<input
									id="input-us.scha.charity.ordinary_first.0.has_acknowledgment"
									type="checkbox"
									class="t4a-checkbox is-verified"
									checked={noncash0Ack}
									aria-invalid={noncash0AckAttention ? 'true' : undefined}
									{disabled}
									onchange={(e) => handleNoncash0Ack((e.currentTarget as HTMLInputElement).checked)}
								/>
								<span class="verify-row-copy">
									<span><strong>Written charity receipt ($250+)</strong> — I hold a dated receipt describing the donated items.</span>
									{#if noncash0AckAttention}
										<span class="t4a-field-error" role="alert">
											<Icon name="error" size={13} />
											<span>{sanitizeDiagnosticMessage(noncash0AckIssues[0].message, appState.progressDocuments)}</span>
										</span>
									{/if}
								</span>
							</label>
						{/if}
					</div>
				</div>

				{#if extraNoncashQuestions.length > 0}
					<div class="guided-questions-12">
						{#each extraNoncashQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				{/if}

				{#if noncashTotalCents > 50_000n}
					<div class="threshold-callout">
						<div class="threshold-copy">
							<Icon name="info" size={14} />
							<span>
								Your noncash donations exceed <strong>$500</strong> — IRS rules require listing the property details on <strong>Form 8283</strong>.
							</span>
						</div>
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							onclick={() =>
								appState.openGuidedTopic(
									'deductions',
									'charity_f8283',
									appState.isMock ? 'deductions' : 'federal'
								)}
						>
							Open Form 8283 Details →
						</button>
					</div>
				{/if}
			{/if}
		</section>

		{#if specialtyCharityQuestions.length > 0}
			<section class="guided-section">
				<details class="specialty-details" open={hasSpecialtyCharityValues}>
					<summary class="specialty-summary">
						<span>Conservation Easements &amp; Specialized Charitable Categories (IRS Pub. 526)</span>
						<span class="specialty-badge">Advanced / Rarely Needed</span>
					</summary>
					<p class="field-hint">
						Leave these blank unless you contributed qualified conservation property, farmer/rancher conservation easements, or gifts "for the use of" a charity.
					</p>
					<div class="guided-questions-12">
						{#each specialtyCharityQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</details>
			</section>
		{/if}

		{#if charityCarryovers.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">Prior-Year Charitable Carryovers (Saved in .t4a)</h4>
				<div class="carryover-list">
					{#each charityCarryovers as item (`${item.origin_year}-${item.category}`)}
						<div class="carryover-row">
							<span>
								<strong>TY{item.origin_year}</strong> · {item.category.replace(/_/g, ' ')}
							</span>
							<span class="tabular-nums">
								Remaining: <strong>{formatMoney(item.remaining_amount)}</strong>
								(of {formatMoney(item.original_amount)})
							</span>
						</div>
					{/each}
				</div>
			</section>
		{/if}
	{:else}
		<!-- Form 8283 Large Noncash Donations (> $500) -->
		<section class="guided-section">
			<YesNoGate
				id="charity-f8283-gate"
				question={`Did your total noncash charitable donations exceed $500 in ${appState.taxYear}?`}
				help="If your total donated property (clothing, furniture, electronics, vehicles, or stock) is $500 or less, you do NOT need Form 8283 — just enter the total under Charitable Donations."
				value={hasLargeNoncash}
				yesLabel="Yes — over $500 in noncash property"
				noLabel="No — $500 or less (skip Form 8283)"
				{disabled}
				onchange={(val) => (hasLargeNoncashOverride = val)}
			/>

			<GuidedExample
				title="Example: Donating furniture & clothing to Goodwill (Form 8283 Section A)"
				defaultOpen={hasLargeNoncash === true}
			>
				<p>
					Suppose you donated a sofa and boxes of clothes in good used condition to <strong>Goodwill</strong> on
					<strong>2025-08-12</strong>. You originally paid <strong>$2,200</strong> over time (Date acquired:
					<code>Various</code>, Cost Basis: <code>$2,200</code>), and the thrift-shop Fair Market Value is
					<strong>$750</strong> (Method: <code>Thrift shop value</code>).
				</p>
				<p>
					<strong>Single item or similar group over $5,000?</strong> Generally requires a qualified written
					appraisal (Form 8283 Section B, except publicly traded stock; <code>irs.i8283.2025</code> p. 9).
				</p>
			</GuidedExample>
		</section>

		{#if hasLargeNoncash === true}
			{#if f8283Step1.length > 0}
				<section class="guided-section">
					<h4 class="section-kicker">Step 1 — Charity &amp; Donated Property (Section A, Cols. a–d)</h4>
					<div class="guided-questions-12">
						{#each f8283Step1 as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</section>
			{/if}

			{#if f8283Step2.length > 0}
				<section class="guided-section">
					<h4 class="section-kicker">Step 2 — Original Cost &amp; Fair Market Value (Cols. e–i)</h4>
					<div class="guided-questions-12">
						{#each f8283Step2 as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</section>
			{/if}

			{#if f8283Step3.length > 0}
				<section class="guided-section">
					<h4 class="section-kicker">Step 3 — Condition &amp; Charity Receipt Confirmations</h4>
					<div class="guided-questions-12">
						{#each f8283Step3 as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</section>
			{/if}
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

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.charity-entry-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-3);
		align-items: start;
	}

	.field-cell {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.span-5 {
		grid-column: span 5;
	}

	.span-7 {
		grid-column: span 7;
	}

	.field-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.field-hint {
		margin: 0;
		font-size: var(--text-2xs);
		color: var(--text-muted);
		line-height: 1.35;
	}

	.money-bound {
		max-width: 190px;
	}

	.verify-stack {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-top: var(--space-3);
	}

	.verify-row-copy {
		display: flex;
		flex-direction: column;
		gap: var(--space-0-5);
		min-width: 0;
	}

	.verify-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		cursor: pointer;
	}

	.specialty-details {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.specialty-summary {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-secondary);
		cursor: pointer;
		list-style: none;
	}

	.specialty-summary::-webkit-details-marker {
		display: none;
	}

	.specialty-summary::before {
		content: '▸';
		color: var(--text-muted);
		font-size: 0.7rem;
		transition: transform 0.14s ease;
	}

	.specialty-details[open] > .specialty-summary::before {
		transform: rotate(90deg);
	}

	.specialty-badge {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-muted);
	}

	@media (max-width: 720px) {
		.guided-questions-12,
		.charity-entry-grid {
			grid-template-columns: 1fr;
		}

		.span-5,
		.span-7 {
			grid-column: span 1;
		}

		.verify-stack {
			padding-top: 0;
		}
	}

	.threshold-callout {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-3);
		background: var(--bg-surface-sunken);
		border-left: 2px solid var(--primary);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.threshold-copy {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.carryover-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.carryover-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: var(--space-1) 0;
		border-bottom: 1px solid var(--border-subtle);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}
</style>
