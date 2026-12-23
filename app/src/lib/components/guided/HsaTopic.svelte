<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import {
		HEALTH_PERSONAL_STEP_INDEX,
		HSA_MONTHS,
		hsaMonthCoverageFact,
		summarizeHdhpMonths,
		type HsaOwner
	} from '../../engine/guided';
	import { computeSharedHsaFamilyPool, isExcessCausedByFamilySplit } from '../../engine/hsa';
	import { hsaOwnersFor } from '../../engine/progress';
	import type { Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import HsaFamilySplit from './HsaFamilySplit.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';

	interface Props {
		questions: Question[];
		allQuestions?: Question[];
		disabled?: boolean;
	}

	let { questions, allQuestions = [], disabled = false }: Props = $props();

	const sourceQuestions = $derived(allQuestions.length > 0 ? allQuestions : questions);
	const allByFact = $derived(new Map(sourceQuestions.map((q) => [q.fact, q])));
	const topicByFact = $derived(new Map(questions.map((q) => [q.fact, q])));

	const owners = $derived<HsaOwner[]>(
		appState.progressFederalPage ? hsaOwnersFor(appState.progressFederalPage) : ['taxpayer']
	);

	interface OwnerHsaStats {
		l3: string;
		l6: string | null;
		l7: string;
		l8: string | null;
		employer: string;
		deduction: string;
		excess: string;
		f5329L48: string;
		excise: string;
	}

	let statsByOwner = $state<Partial<Record<HsaOwner, OwnerHsaStats>>>({});

	async function explainOptional(id: string): Promise<string | null> {
		try {
			const res = await appState.engine.explain({ id });
			return res.value ?? null;
		} catch {
			return null;
		}
	}

	$effect(() => {
		void appState.deltaCounter;
		const list = owners;
		let cancelled = false;
		void Promise.all(
			list.map(async (owner) => {
				const [l3, l6, l7, l8, l9, empFallback, deduction, excessDirect, f5329L47, f5329L48, excise] =
					await Promise.all([
						explainOptional(`us.f8889.${owner}.l3`),
						explainOptional(`us.f8889.${owner}.l6`),
						explainOptional(`us.f8889.${owner}.l7`),
						explainOptional(`us.f8889.${owner}.l8`),
						explainOptional(`us.f8889.${owner}.l9`),
						explainOptional(`us.hsa.${owner}.employer_contributions`),
						explainOptional(`us.f8889.${owner}.l13`),
						explainOptional(`us.f8889.${owner}.excess_contributions`),
						explainOptional(`us.f5329.${owner}.l47`),
						explainOptional(`us.f5329.${owner}.l48`),
						explainOptional(`us.f5329.${owner}.l49`)
					]);
				return [
					owner,
					{
						l3: l3 ?? '0.00',
						l6,
						l7: l7 ?? '0.00',
						l8,
						employer: l9 ?? empFallback ?? '0.00',
						deduction: deduction ?? '0.00',
						excess: excessDirect ?? f5329L47 ?? '0.00',
						f5329L48: f5329L48 ?? '0.00',
						excise: excise ?? '0.00'
					} satisfies OwnerHsaStats
				] as const;
			})
		).then((pairs) => {
			if (!cancelled) statsByOwner = Object.fromEntries(pairs);
		});
		return () => {
			cancelled = true;
		};
	});

	function factValue(fact: string): unknown {
		return fact in appState.interviewDrafts ? appState.interviewDrafts[fact] : allByFact.get(fact)?.value;
	}

	function monthList(owner: HsaOwner): (string | null)[] {
		return HSA_MONTHS.map((m) => {
			const v = factValue(hsaMonthCoverageFact(owner, m));
			return typeof v === 'string' ? v : null;
		});
	}

	function hdhpSummary(owner: HsaOwner): { raw: string | null; label: string } {
		const summary = summarizeHdhpMonths(monthList(owner));
		if (summary === 'self_only') return { raw: summary, label: 'Self-only HDHP (all year)' };
		if (summary === 'family') return { raw: summary, label: 'Family HDHP (all year)' };
		if (summary === 'mixed') return { raw: summary, label: 'Changed during the year' };
		if (summary === 'none') return { raw: summary, label: 'No HDHP coverage' };
		return { raw: null, label: 'Not set yet' };
	}

	function personalContribCents(owner: HsaOwner): bigint {
		const rawPersonal = factValue(`us.hsa.${owner}.contributions`);
		return typeof rawPersonal === 'string' ? moneyToCents(rawPersonal) : 0n;
	}

	function totalContribCents(owner: HsaOwner): bigint {
		const empCents = moneyToCents(statsByOwner[owner]?.employer ?? '0');
		return empCents + personalContribCents(owner);
	}

	function ownerHasContrib(owner: HsaOwner): boolean {
		return totalContribCents(owner) > 0n;
	}

	function effectiveLimitCents(owner: HsaOwner): bigint {
		const stats = statsByOwner[owner];
		if (!stats) return 0n;
		if (stats.l8 !== null) return moneyToCents(stats.l8);
		if (stats.l6 !== null) return moneyToCents(stats.l6) + moneyToCents(stats.l7);
		return moneyToCents(stats.l3);
	}

	const sharedPool = $derived(
		owners.includes('spouse')
			? computeSharedHsaFamilyPool({
					taxYear: appState.taxYear,
					taxpayerMonths: monthList('taxpayer'),
					spouseMonths: monthList('spouse'),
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
		owners.includes('spouse') &&
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: sharedPool.sharedFamilyMonths,
				poolCents: sharedPool.poolCents,
				taxpayerTotalContribCents: totalContribCents('taxpayer'),
				spouseTotalContribCents: totalContribCents('spouse'),
				taxpayerCatchUpCents: moneyToCents(statsByOwner.taxpayer?.l7 ?? '0'),
				spouseCatchUpCents: moneyToCents(statsByOwner.spouse?.l7 ?? '0'),
				taxpayerExcessCents: moneyToCents(statsByOwner.taxpayer?.excess ?? '0'),
				spouseExcessCents: moneyToCents(statsByOwner.spouse?.excess ?? '0')
			})
	);

	function ownerLimitCaption(owner: HsaOwner): string {
		const stats = statsByOwner[owner];
		if (!stats) return '';
		const eff = effectiveLimitCents(owner);
		const l6Cents = stats.l6 !== null ? moneyToCents(stats.l6) : moneyToCents(stats.l3);
		const l7Cents = moneyToCents(stats.l7);
		const parts = [`IRS annual limit: ${formatMoney(centsToMoney(eff))}`];
		if (owners.includes('spouse') && sharedPool.sharedFamilyMonths > 0 && sharedPool.poolCents > 0n) {
			const poolStr = formatMoney(centsToMoney(sharedPool.poolCents));
			if (l6Cents === sharedPool.poolCents) {
				parts.push(`(100% of ${poolStr} shared family limit)`);
			} else if (l6Cents === 0n) {
				parts.push(`(0% of ${poolStr} shared family limit)`);
			} else if (
				(owner === 'taxpayer' && l6Cents === sharedPool.halfTaxpayerCents) ||
				(owner === 'spouse' && l6Cents === sharedPool.halfSpouseCents)
			) {
				parts.push(`(50% of ${poolStr} shared family limit)`);
			} else {
				parts.push(`(${owner === 'taxpayer' ? 'your' : "spouse's"} share of ${poolStr} shared family limit)`);
			}
		}
		if (l7Cents > 0n) {
			parts.push(`incl. ${formatMoney(centsToMoney(l7Cents))} age 55+ catch-up`);
		}
		return parts.join(' ');
	}

	function ownerNeedsYearEndValue(owner: HsaOwner): boolean {
		const fact = `us.hsa.${owner}.year_end_value`;
		const excessCents = moneyToCents(statsByOwner[owner]?.excess ?? '0');
		const f5329L48Cents = moneyToCents(statsByOwner[owner]?.f5329L48 ?? '0');
		if (excessCents > 0n || f5329L48Cents > 0n) return true;
		if (appState.focusFactId === fact) return true;
		return appState.diagnostics.some(
			(d) =>
				(d.severity === 'error' || d.severity === 'unsupported') &&
				(d.ids ?? []).includes(fact)
		);
	}

	const anyMissingHdhpWithContrib = $derived(
		owners.some((owner) => {
			const h = hdhpSummary(owner).raw;
			return ownerHasContrib(owner) && (h === null || h === 'none');
		})
	);

	const totalDeductionCents = $derived(
		owners.reduce((sum, o) => sum + moneyToCents(statsByOwner[o]?.deduction ?? '0'), 0n)
	);
	const totalEmployerCents = $derived(
		owners.reduce((sum, o) => sum + moneyToCents(statsByOwner[o]?.employer ?? '0'), 0n)
	);
	const totalExcessCents = $derived(
		owners.reduce((sum, o) => sum + moneyToCents(statsByOwner[o]?.excess ?? '0'), 0n)
	);

	const excessHint = $derived(
		totalExcessCents === 0n
			? 'Within IRS limit'
			: anyMissingHdhpWithContrib
				? 'Check HDHP coverage in Step 5'
				: excessCausedBySplit
					? 'Adjust family limit split below'
					: 'Over IRS annual limit'
	);

	function ownerTitle(owner: HsaOwner): string {
		return owner === 'taxpayer' ? 'Your HSA (Form 8889)' : "Spouse's HSA (Form 8889)";
	}

	function openStep5Health() {
		appState.openGuidedStage('personal', 'federal');
		appState.activePersonalStep = HEALTH_PERSONAL_STEP_INDEX;
	}
</script>

<div class="guided-surface" data-testid="hsa-guided-topic" aria-disabled={disabled}>
	<LiveCalcStrip
		ariaLabel="HSA Form 8889 summary"
		items={[
			{
				label: 'Payroll (W-2 Code W)',
				value: formatMoney(centsToMoney(totalEmployerCents))
			},
			{
				label: 'HSA Deduction (L13)',
				value: formatMoney(centsToMoney(totalDeductionCents)),
				tone: totalDeductionCents > 0n ? 'positive' : 'default'
			},
			{
				label: 'Excess Contributions',
				value: formatMoney(centsToMoney(totalExcessCents)),
				hint: excessHint,
				tone: totalExcessCents > 0n ? 'warning' : 'primary'
			}
		]}
	/>

	{#if anyMissingHdhpWithContrib}
		<div class="hdhp-warning-banner" role="alert">
			<div class="hdhp-warning-copy">
				<Icon name="warning" size={16} />
				<div>
					<strong>Your IRS HSA contribution limit is currently $0 because HDHP coverage isn't set yet.</strong>
					<p>Setting Self-only or Family HDHP coverage in Step 5 usually clears excess-contribution errors right away.</p>
				</div>
			</div>
			<button type="button" class="btn btn-primary btn-sm" onclick={openStep5Health}>
				Open Step 5: Health Coverage →
			</button>
		</div>
	{/if}

	<div class="topic-cue-strip" role="note" aria-label="HSA related entries">
		<span class="topic-cue-copy">
			Add any <strong>Form 1099-SA</strong> (distributions) or <strong>Form 5498-SA</strong> (year-end balance) in Tax Documents.
		</span>
		<div class="topic-cue-actions">
			<button type="button" class="btn-link-cue" onclick={openStep5Health}>
				Edit HDHP coverage in Step 5
			</button>
			<button
				type="button"
				class="btn-link-cue"
				onclick={() => appState.openDocumentsSection('deductions')}
			>
				Enter 1099-SA / 5498-SA →
			</button>
		</div>
	</div>

	{#if owners.includes('spouse') && sharedPool.sharedFamilyMonths > 0}
		<HsaFamilySplit
			pool={sharedPool}
			taxpayerAllocRaw={factValue('us.hsa.taxpayer.family_allocation')}
			spouseAllocRaw={factValue('us.hsa.spouse.family_allocation')}
			taxpayerConfirmed={factValue('us.hsa.taxpayer.is_family_allocation_confirmed') === true}
			spouseConfirmed={factValue('us.hsa.spouse.is_family_allocation_confirmed') === true}
			taxpayerTotalContribCents={totalContribCents('taxpayer')}
			spouseTotalContribCents={totalContribCents('spouse')}
			{excessCausedBySplit}
			{disabled}
		/>
	{/if}

	{#each owners as owner (owner)}
		{@const hdhp = hdhpSummary(owner)}
		{@const stats = statsByOwner[owner]}
		{@const contribQ = topicByFact.get(`us.hsa.${owner}.contributions`) ?? allByFact.get(`us.hsa.${owner}.contributions`)}
		{@const medExpQ = topicByFact.get(`us.hsa.${owner}.qualified_medical_expenses`) ?? allByFact.get(`us.hsa.${owner}.qualified_medical_expenses`)}
		{@const yearEndQ = allByFact.get(`us.hsa.${owner}.year_end_value`)}
		{@const showYearEnd = ownerNeedsYearEndValue(owner)}
		<section class="guided-section">
			<div class="section-head-row">
				<div>
					<h4 class="section-kicker">{ownerTitle(owner)}</h4>
					<p class="section-copy">
						HDHP coverage: <strong>{hdhp.label}</strong>
						{#if hdhp.raw === null}
							· Set HDHP coverage in Step 5 to calculate your IRS limit
						{:else if stats}
							· <strong>{ownerLimitCaption(owner)}</strong>
						{/if}
					</p>
				</div>
				{#if stats && moneyToCents(stats.excise) > 0n}
					<span class="excise-note">Form 5329 excise tax: {formatMoney(stats.excise)}</span>
				{/if}
			</div>

			<div class="guided-questions-12">
				{#if contribQ}
					<QuestionRenderer question={contribQ} />
				{/if}
				{#if medExpQ}
					<QuestionRenderer question={medExpQ} />
				{/if}
			</div>

			{#if showYearEnd && yearEndQ}
				<div class="excess-section">
					<h5 class="excess-heading">Excess Contribution Check (Form 5329)</h5>
					<p class="section-copy">
						{#if excessCausedBySplit}
							Adjust the shared family HSA limit split above to clear this excess before paying Form 5329 excise tax.
						{:else}
							Enter your Dec 31 HSA account value from <strong>Form 5498-SA Box 5</strong> if contributions remain over your IRS limit after updating Step 5.
						{/if}
					</p>
					<div class="guided-questions-12">
						<QuestionRenderer question={yearEndQ} />
					</div>
				</div>
			{/if}
		</section>
	{/each}
</div>

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.hdhp-warning-banner {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-3);
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--error-border);
		border-left: 3px solid var(--error);
		background: var(--error-bg);
		border-radius: var(--radius-md);
	}

	.hdhp-warning-copy {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
		flex: 1 1 280px;
	}

	.hdhp-warning-copy :global(svg) {
		color: var(--error);
		margin-top: 2px;
		flex-shrink: 0;
	}

	.hdhp-warning-copy p {
		margin: 2px 0 0 0;
		color: var(--text-secondary);
	}

	.topic-cue-strip {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-3);
		padding: 0 0 var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.topic-cue-copy strong {
		color: var(--text-primary);
		font-weight: 600;
	}

	.topic-cue-actions {
		display: inline-flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-3);
	}

	.btn-link-cue {
		padding: 0;
		border: none;
		background: transparent;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		text-decoration: underline;
		text-underline-offset: 2px;
	}

	.btn-link-cue:hover {
		color: var(--primary-hover);
	}

	.guided-section {
		background: transparent;
		border: none;
		border-top: 1px solid var(--border-subtle);
		border-radius: 0;
		padding: var(--space-3) 0 0 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.section-head-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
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
		margin: 2px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.section-copy strong {
		color: var(--text-primary);
	}

	.excise-note {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--error);
	}

	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.excess-section {
		border-top: 1px solid var(--border-subtle);
		border-left: 3px solid var(--error);
		padding: var(--space-2-5) 0 0 var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.excess-section :global(.question-card.has-attention) {
		border-left: none;
		padding-left: 0;
		background: transparent;
		border-radius: 0;
	}

	.excess-heading {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--error);
	}
</style>
