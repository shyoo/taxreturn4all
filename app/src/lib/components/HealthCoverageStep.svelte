<script lang="ts">
	import { appState } from '../engine/state.svelte';
	import {
		HSA_MONTHS,
		hsaMonthCoverageFact,
		isStateHealthCoverageFact,
		normalizeInterviewPage,
		summarizeHdhpMonths,
		type HdhpCoverage,
		type HsaOwner
	} from '../engine/guided';
	import { computeSharedHsaFamilyPool, isExcessCausedByFamilySplit } from '../engine/hsa';
	import { hsaOwnersFor, stateInterviewSectionId } from '../engine/progress';
	import type { InterviewPage, Question } from '../engine/types';
	import { formatMoney, moneyToCents } from '../util/money';
	import HsaFamilySplit from './guided/HsaFamilySplit.svelte';
	import QuestionRenderer from './QuestionRenderer.svelte';

	interface Props {
		page: InterviewPage;
	}

	let { page }: Props = $props();

	const HDHP_OPTIONS: { value: HdhpCoverage | 'mixed'; label: string }[] = [
		{ value: 'none', label: 'No HDHP' },
		{ value: 'self_only', label: 'Self-only HDHP, all year' },
		{ value: 'family', label: 'Family HDHP, all year' },
		{ value: 'mixed', label: 'Changed during the year' }
	];

	const MONTH_SHORT: Record<string, string> = {
		january: 'Jan',
		february: 'Feb',
		march: 'Mar',
		april: 'Apr',
		may: 'May',
		june: 'Jun',
		july: 'Jul',
		august: 'Aug',
		september: 'Sep',
		october: 'Oct',
		november: 'Nov',
		december: 'Dec'
	};

	let statePages = $state<{ code: string; label: string; page: InterviewPage }[]>([]);
	let employerContributions = $state<Partial<Record<HsaOwner, string>>>({});
	let excessByOwner = $state<Partial<Record<HsaOwner, string>>>({});
	let catchUpByOwner = $state<Partial<Record<HsaOwner, string>>>({});
	let monthlyMode = $state<Partial<Record<HsaOwner, boolean>>>({});

	$effect(() => {
		void appState.deltaCounter;
		const jurisdictions = appState.summary.jurisdictions.filter((j) => j.id !== 'us');
		const taxYear = appState.taxYear;
		let cancelled = false;
		void Promise.all(
			jurisdictions.map(async (j) => {
				try {
					const p = await appState.engine.getInterview({ section: stateInterviewSectionId(j.id) });
					return { code: j.id, label: j.label, page: normalizeInterviewPage(p, taxYear) };
				} catch {
					return null;
				}
			})
		).then((loaded) => {
			if (!cancelled) {
				statePages = loaded.filter((x): x is NonNullable<typeof x> => x !== null);
			}
		});
		return () => {
			cancelled = true;
		};
	});

	const owners = $derived(hsaOwnersFor(page));
	const byFact = $derived(new Map(page.questions.map((q) => [q.fact, q])));

	$effect(() => {
		void appState.deltaCounter;
		const list = owners;
		let cancelled = false;
		void Promise.all(
			list.map(async (owner) => {
				const explainOrEmpty = async (id: string) => {
					try {
						const exp = await appState.engine.explain({ id });
						return exp.value ?? '';
					} catch {
						return '';
					}
				};
				const [l9, empFallback, excess, f5329L47, catchUp] = await Promise.all([
					explainOrEmpty(`us.f8889.${owner}.l9`),
					explainOrEmpty(`us.hsa.${owner}.employer_contributions`),
					explainOrEmpty(`us.f8889.${owner}.excess_contributions`),
					explainOrEmpty(`us.f5329.${owner}.l47`),
					explainOrEmpty(`us.f8889.${owner}.l7`)
				]);
				return {
					owner,
					emp: l9 || empFallback,
					excess: excess || f5329L47,
					catchUp
				};
			})
		).then((rows) => {
			if (!cancelled) {
				employerContributions = Object.fromEntries(rows.map((r) => [r.owner, r.emp]));
				excessByOwner = Object.fromEntries(rows.map((r) => [r.owner, r.excess]));
				catchUpByOwner = Object.fromEntries(rows.map((r) => [r.owner, r.catchUp]));
			}
		});
		return () => {
			cancelled = true;
		};
	});

	function factValue(fact: string): unknown {
		return fact in appState.interviewDrafts ? appState.interviewDrafts[fact] : byFact.get(fact)?.value;
	}

	function totalContribCents(owner: HsaOwner): bigint {
		const empCents = moneyToCents(employerContributions[owner] ?? '0');
		const rawPersonal = factValue(`us.hsa.${owner}.contributions`);
		const personalCents = typeof rawPersonal === 'string' ? moneyToCents(rawPersonal) : 0n;
		return empCents + personalCents;
	}

	function monthValue(owner: HsaOwner, month: string): string | null {
		const fact = hsaMonthCoverageFact(owner, month);
		const draft = appState.interviewDrafts[fact];
		const value = draft !== undefined ? draft : byFact.get(fact)?.value;
		return typeof value === 'string' ? value : null;
	}

	function ownerHasLedger(owner: HsaOwner): boolean {
		return HSA_MONTHS.every((m) => byFact.has(hsaMonthCoverageFact(owner, m)));
	}

	function selectionFor(owner: HsaOwner) {
		if (monthlyMode[owner]) return 'mixed';
		return summarizeHdhpMonths(HSA_MONTHS.map((m) => monthValue(owner, m)));
	}

	function isCovered(owner: HsaOwner): boolean {
		return HSA_MONTHS.some((m) => {
			const v = monthValue(owner, m);
			return v === 'self_only' || v === 'family';
		});
	}

	function hasEmployerContributions(owner: HsaOwner): boolean {
		const raw = (employerContributions[owner] ?? '').trim();
		// Positive decimal amount from the engine (no float math on money).
		return /^\+?\d*\.?\d+$/.test(raw) && /[1-9]/.test(raw);
	}

	async function chooseCoverage(owner: HsaOwner, value: HdhpCoverage | 'mixed') {
		if (value === 'mixed') {
			monthlyMode = { ...monthlyMode, [owner]: true };
			return;
		}
		monthlyMode = { ...monthlyMode, [owner]: false };
		await appState.setFacts(HSA_MONTHS.map((m) => [hsaMonthCoverageFact(owner, m), value]));
	}

	async function chooseMonth(owner: HsaOwner, month: string, value: string) {
		await appState.setFact(hsaMonthCoverageFact(owner, month), value || null);
	}

	function ownerNoun(owner: HsaOwner): string {
		return owner === 'taxpayer' ? 'you' : 'your spouse';
	}

	function relabel(q: Question | undefined, label: string, help?: string): Question | undefined {
		if (!q) return undefined;
		return { ...q, label, help: help ?? q.help };
	}

	function eligibilityQuestion(owner: HsaOwner) {
		return relabel(
			byFact.get(`us.hsa.${owner}.is_eligibility_confirmed`),
			owner === 'taxpayer'
				? 'During my HDHP months I had no other disqualifying coverage, was not enrolled in Medicare, and could not be claimed as a dependent'
				: 'During their HDHP months my spouse had no other disqualifying coverage, was not enrolled in Medicare, and could not be claimed as a dependent',
			'Form 8889 instructions (irs.i8889.2025 pp.2-4): an eligible individual is covered by a qualifying HDHP on the first day of the month, has no other non-HDHP health coverage (limited dental/vision and similar exceptions apply), is not enrolled in Medicare, and cannot be claimed as a dependent.'
		);
	}

	function contributionsQuestion(owner: HsaOwner) {
		return relabel(
			byFact.get(`us.hsa.${owner}.contributions`),
			owner === 'taxpayer'
				? 'HSA contributions you made yourself (not through payroll)'
				: 'HSA contributions your spouse made directly (not through payroll)',
			'Contributions made through your employer (W-2 Box 12 code W) are already included automatically — enter only amounts you deposited directly.'
		);
	}

	const stateHealthGroups = $derived(
		statePages
			.map((sp) => ({
				code: sp.code,
				label: sp.label,
				questions: sp.page.questions.filter((q) => isStateHealthCoverageFact(q.fact))
			}))
			.filter((g) => g.questions.length > 0)
	);

	const hsaOwners = $derived(owners.filter(ownerHasLedger));

	const sharedPool = $derived(
		hsaOwners.includes('spouse')
			? computeSharedHsaFamilyPool({
					taxYear: appState.taxYear,
					taxpayerMonths: HSA_MONTHS.map((m) => monthValue('taxpayer', m)),
					spouseMonths: HSA_MONTHS.map((m) => monthValue('spouse', m)),
					taxpayerLastMonthRule: factValue('us.hsa.taxpayer.use_last_month_rule') === true,
					spouseLastMonthRule: factValue('us.hsa.spouse.use_last_month_rule') === true
				})
			: {
					sharedFamilyMonths: 0,
					asymmetric: false,
					poolCents: 0n,
					halfTaxpayerCents: 0n,
					halfSpouseCents: 0n,
					lastMonthApplied: false
				}
	);

	const excessCausedBySplit = $derived(
		hsaOwners.includes('spouse') &&
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: sharedPool.sharedFamilyMonths,
				poolCents: sharedPool.poolCents,
				taxpayerTotalContribCents: totalContribCents('taxpayer'),
				spouseTotalContribCents: totalContribCents('spouse'),
				taxpayerCatchUpCents: moneyToCents(catchUpByOwner.taxpayer ?? '0'),
				spouseCatchUpCents: moneyToCents(catchUpByOwner.spouse ?? '0'),
				taxpayerExcessCents: moneyToCents(excessByOwner.taxpayer ?? '0'),
				spouseExcessCents: moneyToCents(excessByOwner.spouse ?? '0')
			})
	);

	function ownerHdhpIssues(owner: HsaOwner): string[] {
		const monthPrefix = `us.hsa.${owner}.months.`;
		const legacyPrefix = `us.hsa.${owner}.month_`;
		const isMissingMonth = (id: string) =>
			id.startsWith(monthPrefix) || id.startsWith(legacyPrefix);
		const messages: string[] = [];
		for (const d of appState.diagnostics) {
			if (d.severity !== 'error' && d.severity !== 'unsupported') continue;
			if ((d.ids ?? []).some(isMissingMonth)) {
				if (!messages.includes(d.message)) messages.push(d.message);
			}
		}
		return messages;
	}
</script>

<div class="health-step">
	{#if hsaOwners.length > 0}
		<section class="health-card" aria-labelledby="hdhp-heading">
			<div class="health-card-head">
				<h3 id="hdhp-heading" class="health-heading">High-Deductible Health Plan (HDHP) &amp; HSA</h3>
				<p class="health-sub">
					An HDHP lets you contribute to a Health Savings Account. Tell us which coverage you had on the first day
					of each month — this sets your Form 8889 contribution limit.
				</p>
			</div>

			{#each hsaOwners as owner (owner)}
				{@const selection = selectionFor(owner)}
				{@const ownerIssues = ownerHdhpIssues(owner)}
				{@const ownerNeedsFix = ownerIssues.length > 0}
				<div
					class="owner-block"
					class:t4a-field-attention={ownerNeedsFix}
					role="group"
					aria-labelledby={`hdhp-q-${owner}`}
				>
					<span id={`hdhp-q-${owner}`} class="owner-question">
						{owner === 'taxpayer'
							? `Were you covered by an HDHP in ${appState.taxYear}?`
							: `Was your spouse covered by an HDHP in ${appState.taxYear}?`}
					</span>
					<div class="choice-row" role="radiogroup" aria-labelledby={`hdhp-q-${owner}`}>
						{#each HDHP_OPTIONS as opt (opt.value)}
							<label
								class="choice-pill"
								class:selected={selection === opt.value}
								class:needs-fix={ownerNeedsFix && selection !== opt.value}
							>
								<input
									type="radio"
									id={`hdhp-${owner}-${opt.value}`}
									name={`hdhp-${owner}`}
									value={opt.value}
									checked={selection === opt.value}
									onchange={() => chooseCoverage(owner, opt.value)}
								/>
								<span>{opt.label}</span>
							</label>
						{/each}
					</div>
					{#if ownerNeedsFix}
						<p class="t4a-field-error" role="alert">
							Select HDHP coverage for every month (choose “No HDHP” if none).
						</p>
					{/if}

					{#if hasEmployerContributions(owner)}
						<p class="health-note" role="note">
							{owner === 'taxpayer' ? 'Your' : "Your spouse's"} W-2 shows
							<strong class="tabular-nums">{formatMoney(employerContributions[owner] ?? '0')}</strong>
							of employer HSA contributions (Box 12 code W). These count toward the HSA limit, so
							{ownerNoun(owner)} most likely had HDHP coverage.
						</p>
					{/if}

					{#if selection === 'mixed'}
						<div class="month-grid" role="group" aria-label={`Monthly HDHP coverage for ${ownerNoun(owner)}`}>
							{#each HSA_MONTHS as month (month)}
								{@const mVal = monthValue(owner, month) ?? ''}
								<label
									class="month-cell"
									class:t4a-field-attention={ownerNeedsFix && !mVal}
								>
									<span class="month-label">{MONTH_SHORT[month]}</span>
									<select
										id={`hdhp-${owner}-${month}`}
										value={mVal}
										onchange={(e) => chooseMonth(owner, month, (e.currentTarget as HTMLSelectElement).value)}
									>
										<option value="" disabled>—</option>
										<option value="none">None</option>
										<option value="self_only">Self-only</option>
										<option value="family">Family</option>
									</select>
								</label>
							{/each}
						</div>
					{/if}

					{#if isCovered(owner)}
						{@const eligibility = eligibilityQuestion(owner)}
						{@const contributions = contributionsQuestion(owner)}
						<div class="health-grid">
							{#if eligibility}
								<QuestionRenderer question={eligibility} />
							{/if}
							{#if contributions}
								<QuestionRenderer question={contributions} />
							{/if}
						</div>
					{/if}
				</div>
			{/each}

			{#if hsaOwners.includes('spouse') && sharedPool.sharedFamilyMonths > 0}
				<HsaFamilySplit
					pool={sharedPool}
					taxpayerAllocRaw={factValue('us.hsa.taxpayer.family_allocation')}
					spouseAllocRaw={factValue('us.hsa.spouse.family_allocation')}
					taxpayerConfirmed={factValue('us.hsa.taxpayer.is_family_allocation_confirmed') === true}
					spouseConfirmed={factValue('us.hsa.spouse.is_family_allocation_confirmed') === true}
					taxpayerTotalContribCents={totalContribCents('taxpayer')}
					spouseTotalContribCents={totalContribCents('spouse')}
					{excessCausedBySplit}
				/>
			{/if}
		</section>
	{/if}

	{#each stateHealthGroups as group (group.code)}
		<section class="health-card" aria-label={`${group.label} health coverage`}>
			<div class="health-card-head">
				<h3 class="health-heading">{group.label} coverage requirement</h3>
				<p class="health-sub">
					{group.label} asks whether everyone in your tax household had qualifying health coverage. Your
					Form 1095-A/B/C shows the months you were covered.
				</p>
			</div>
			<div class="health-grid">
				{#each group.questions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			</div>
		</section>
	{/each}

	{#if hsaOwners.length === 0 && stateHealthGroups.length === 0}
		<p class="health-empty">No health coverage questions apply to this return.</p>
	{/if}
</div>

<style>
	.health-step {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.health-card {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-bottom: var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
	}

	.health-card:last-of-type {
		border-bottom: 0;
		padding-bottom: 0;
	}

	.health-card-head {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.health-heading {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.health-sub {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.owner-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.owner-question {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
	}

	.choice-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.choice-pill {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		min-height: 32px;
		padding: var(--space-1) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		transition: border-color 0.15s ease, background 0.15s ease;
	}

	.choice-pill:hover {
		border-color: var(--border-strong);
	}

	.choice-pill.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.choice-pill.needs-fix {
		border-color: var(--error-border);
	}

	.choice-pill input {
		accent-color: var(--primary);
		margin: 0;
	}

	.choice-pill:focus-within {
		outline: 2px solid var(--focus-ring);
		outline-offset: 1px;
	}

	.health-note {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-left: 3px solid var(--primary);
		border-radius: var(--radius-sm);
		background: var(--primary-subtle);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.4;
	}

	.month-grid {
		display: grid;
		grid-template-columns: repeat(6, minmax(0, 7rem));
		gap: var(--space-1-5) var(--space-2);
	}

	@media (max-width: 720px) {
		.month-grid {
			grid-template-columns: repeat(3, minmax(0, 1fr));
		}
	}

	.month-cell {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.month-label {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-muted);
		text-transform: uppercase;
		letter-spacing: 0.04em;
	}

	.month-cell select {
		height: 30px;
		padding: 0 var(--space-1-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.health-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.health-empty {
		margin: 0;
		color: var(--text-muted);
		font-size: var(--text-sm);
	}
</style>
