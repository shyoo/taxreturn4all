<script lang="ts">
	import { appState } from '../engine/state.svelte';
	import {
		QBI_F8995A_ZERO_CONFIRMED_FACT,
		canSkipTopic,
		describeDiagnosticGuidance,
		resolveDiagnosticRoute,
		sanitizeDiagnosticMessage,
		stageAttentionItems,
		topicBlockingDiagnostics,
		type AttentionItem,
		type CompletedSectionKey
	} from '../engine/progress';
	import {
		effectiveQuestionTopic,
		effectiveStateTopic,
		isQuestionAnswered,
		topicsForStage,
		type GuidedStageId,
		type TopicBucket
	} from '../engine/guided';
	import {
		TOPIC_EXPLAIN_IDS_BY_STAGE,
		computeTopicCardAmount
	} from '../engine/hubAmounts';
	import { centsToMoney, formatMoney, moneyToCents } from '../util/money';
	import type { Diagnostic, Explanation, InterviewPage, Question } from '../engine/types';

	let f4562PanelOpenByKey = $state<Record<string, boolean>>({});

	function isModalManagedF4562Fact(fact: string): boolean {
		return (
			fact.endsWith('.gds.l19i.basis') ||
			fact.endsWith('.gds.l19i.placed_in_service_month') ||
			fact.endsWith('.ads.l20c.basis')
		);
	}

	function shouldAutoOpenF4562Panel(overrides: Question[], focusFactId: string | null): boolean {
		return overrides.some(
			(q) =>
				q.fact === focusFactId ||
				(!isModalManagedF4562Fact(q.fact) &&
					q.value !== null &&
					q.value !== undefined &&
					q.value !== '')
		);
	}

	function isF4562PanelOpen(
		panelKey: string,
		overrides: Question[],
		focusFactId: string | null
	): boolean {
		if (overrides.some((q) => q.fact === focusFactId)) {
			return true;
		}
		return f4562PanelOpenByKey[panelKey] ?? shouldAutoOpenF4562Panel(overrides, focusFactId);
	}

	function handleF4562PanelToggle(
		panelKey: string,
		overrides: Question[],
		focusFactId: string | null,
		event: Event
	) {
		const nextOpen = (event.currentTarget as HTMLDetailsElement).open;
		const expectedOpen = isF4562PanelOpen(panelKey, overrides, focusFactId);
		if (nextOpen !== expectedOpen) {
			f4562PanelOpenByKey[panelKey] = nextOpen;
		}
	}
	import AttentionBanner from './AttentionBanner.svelte';
	import Icon from './Icon.svelte';
	import ProgressDot from './ProgressDot.svelte';
	import QuestionRenderer from './QuestionRenderer.svelte';
	import RepeatGroupList from './RepeatGroupList.svelte';
	import CaStateAdjustmentsTopic from './guided/CaStateAdjustmentsTopic.svelte';
	import CharityTopic from './guided/CharityTopic.svelte';
	import DependentCareTopic from './guided/DependentCareTopic.svelte';
	import FamilyCreditsTopic from './guided/FamilyCreditsTopic.svelte';
	import ForeignTaxTopic from './guided/ForeignTaxTopic.svelte';
	import HsaTopic from './guided/HsaTopic.svelte';
	import InvestmentsTopic from './guided/InvestmentsTopic.svelte';
	import ObbbaTopic from './guided/ObbbaTopic.svelte';
	import OtherAndRetirementIncomeTopic from './guided/OtherAndRetirementIncomeTopic.svelte';
	import PaymentsTopic from './guided/PaymentsTopic.svelte';
	import RetirementContribTopic from './guided/RetirementContribTopic.svelte';
	import ScheduleATopic from './guided/ScheduleATopic.svelte';

	interface Props {
		stage: Exclude<GuidedStageId, 'personal'>;
		page: InterviewPage;
		loading: boolean;
		fieldsetDisabled: boolean;
		headerTitle?: string;
		headerSubtitle?: string;
		hideStageAttentionBanner?: boolean;
		onPrevStage?: () => void;
		prevStageLabel?: string;
		onNextStage?: () => void;
		nextStageLabel?: string;
	}

	let {
		stage,
		page,
		loading,
		fieldsetDisabled,
		headerTitle,
		headerSubtitle,
		hideStageAttentionBanner = false,
		onPrevStage,
		prevStageLabel = '← Previous',
		onNextStage,
		nextStageLabel = 'Continue →'
	}: Props = $props();

	let dedExplain = $state<Explanation | null>(null);
	let dedSaltValue = $state<string | null>(null);
	let topicLineValues = $state<Record<string, string>>({});

	$effect(() => {
		if (stage !== 'deductions') {
			dedExplain = null;
			dedSaltValue = null;
			return;
		}
		void appState.deltaCounter;
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.f1040.l12e' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l5e' }).catch(() => null)
		]).then(([res, salt]) => {
			if (!cancelled) {
				dedExplain = res;
				dedSaltValue = salt?.value ?? null;
			}
		});
		return () => {
			cancelled = true;
		};
	});

	$effect(() => {
		if ((stage !== 'income' && stage !== 'deductions' && stage !== 'other') || selectedBucket) {
			return;
		}
		void appState.deltaCounter;
		const ids = TOPIC_EXPLAIN_IDS_BY_STAGE[stage];
		let cancelled = false;
		void Promise.all(
			ids.map(async (id) => {
				try {
					const res = await appState.engine.explain({ id });
					return [id, res?.value ?? '0.00'] as const;
				} catch {
					return [id, '0.00'] as const;
				}
			})
		).then((entries) => {
			if (cancelled) return;
			const next: Record<string, string> = {};
			for (const [id, val] of entries) {
				next[id] = val;
			}
			topicLineValues = next;
		});
		return () => {
			cancelled = true;
		};
	});

	const stdDeductionValue = $derived(
		dedExplain?.inputs.find((i) => i.id.includes('std_deduction'))?.value ?? null
	);
	const itemizedDeductionValue = $derived(
		dedExplain?.inputs.find((i) => i.id.includes('scha.l17') || i.id.includes('itemized'))?.value ??
			null
	);

	const stateCoreQuestions = $derived(
		stage === 'state'
			? page.questions.filter((q) => {
					if (q.advanced) return false;
					const topic = effectiveStateTopic(q);
					return topic === 'state_core' || topic === 'state_residency';
				})
			: []
	);

	const buckets = $derived(topicsForStage(stage, page.questions, page.groups, appState.taxYear));

	const selectedBucket = $derived(
		appState.activeTopic ? buckets.find((b) => b.meta.id === appState.activeTopic) ?? null : null
	);

	const stageCompletionKey = $derived<CompletedSectionKey | null>(
		stage === 'income' || stage === 'deductions' || stage === 'other'
			? (`stage:${stage}` as CompletedSectionKey)
			: null
	);
	const isStageDone = $derived(
		stageCompletionKey ? appState.isSectionCompleted(stageCompletionKey) : false
	);
	const stageDocCount = $derived(
		stage === 'income'
			? appState.progress.documents.income
			: stage === 'deductions'
				? appState.progress.documents.deductions
				: 0
	);
	const stageIssues = $derived(
		stageAttentionItems({
			stage,
			page,
			buckets,
			diagnostics: appState.diagnostics,
			docs: appState.progressDocuments,
			docCount: stageDocCount,
			jurisdictions: appState.summary.jurisdictions
		})
	);
	const CUSTOM_GUIDED_FOCUS_PATTERNS: Record<string, readonly string[]> = {
		itemized_home: ['us.scha.mortgage', 'us.scha.mortgage.*', 'us.1098.*.box6'],
		itemized_medical: ['us.scha.medical.*'],
		itemized_charity: ['us.scha.charity.*'],
		foreign_tax: ['us.foreign_tax.*'],
		state_adjustments: ['ca.capital_loss.*', 'ca.schd.*', 'ca.hsa.*', 'ca.charity.*']
	};

	function matchesFocusPattern(id: string, pattern: string): boolean {
		if (pattern === id) return true;
		if (pattern === 'us.1098.*.box6') return /^us\.1098\.(?:\*|\d+)\.box6$/.test(id);
		if (pattern.endsWith('.*')) return id.startsWith(pattern.slice(0, -1));
		return false;
	}

	const selectedTopicAttentionItems = $derived.by((): AttentionItem[] => {
		if (!selectedBucket) return [];
		const topicVisibleFacts = new Set<string>([
			...selectedBucket.questions.map((q) => q.fact),
			...selectedBucket.groups.flatMap((g) =>
				g.instances.flatMap((i) => i.questions.map((q) => q.fact))
			),
			...page.questions
				.filter((q) => effectiveQuestionTopic(q, stage) === selectedBucket.meta.id)
				.map((q) => q.fact)
		]);
		const customPatterns = CUSTOM_GUIDED_FOCUS_PATTERNS[selectedBucket.meta.id] ?? [];
		return topicBlockingDiagnostics({
			bucket: selectedBucket,
			allPageQuestions: page.questions,
			diagnostics: appState.diagnostics,
			docs: appState.progressDocuments,
			section: page.section,
			stage
		}).map((d) => {
			const route = resolveDiagnosticRoute(d, {
				docs: appState.progressDocuments,
				isMock: appState.isMock
			});
			const hasActionableField = Boolean(
				(d.ids ?? []).some(
					(id) =>
						topicVisibleFacts.has(id) ||
						customPatterns.some((pattern) => matchesFocusPattern(id, pattern))
				) ||
					route?.kind === 'capital_sale' ||
					route?.kind === 'document'
			);
			const guidance = describeDiagnosticGuidance(d, {
				taxYear: appState.taxYear,
				hasActionableQuestion: hasActionableField
			});
			const isScopeLimit = Boolean(guidance?.isScopeLimit);
			return {
				key: `detail:${selectedBucket.meta.id}:${d.severity}:${d.message}:${(d.ids ?? []).join(',')}`,
				diagnostic: d,
				message: sanitizeDiagnosticMessage(d.message, appState.progressDocuments),
				location: selectedBucket.meta.title,
				actionLabel: isScopeLimit ? 'Open Review & Audit →' : 'Go to field ↓',
				topicId: selectedBucket.meta.id,
				...(guidance ? { guidance: guidance.whatToDo } : {}),
				isScopeLimit,
				openReview: isScopeLimit
			};
		});
	});

	function handleAttentionAction(item: AttentionItem) {
		if (item.openReview) {
			appState.activeScreen = 'review';
			return;
		}
		if (item.documentTarget) {
			appState.openDocumentTarget(
				item.documentTarget.kind,
				item.documentTarget.index,
				item.documentTarget.boxKey
			);
			return;
		}
		appState.jumpToFix(item.diagnostic);
	}
	const GUIDED_TOPIC_IDS = new Set([
		'investments',
		'family_credits',
		'hsa',
		'foreign_tax',
		'itemized_charity',
		'charity_f8283',
		'dependent_care',
		'obbba_2025',
		'retirement_contrib',
		'other_income',
		'retirement_income',
		'itemized_home',
		'itemized_medical',
		'payments_penalties'
	]);

	function isGuidedTopic(topicId: string): boolean {
		if (topicId === 'state_adjustments') {
			return page.section === 'california' || page.section === 'state_ca';
		}
		return GUIDED_TOPIC_IDS.has(topicId);
	}

	const hasCapitalSalesActivity = $derived(
		appState.progressDocuments.some((d) => d.kind.toLowerCase() === 'capital-sale') ||
			Boolean(appState.carryoverHistory?.capital_loss) ||
			appState.carryoverHistory?.digital_assets_answer !== null &&
				appState.carryoverHistory?.digital_assets_answer !== undefined
	);

	const federalRefundOrOwedCents = $derived.by(() => {
		const us = appState.summary.jurisdictions.find((j) => j.id === 'us');
		const raw = us?.refund_or_owed ?? '+0.00';
		const isNeg = raw.startsWith('-');
		const clean = raw.replace(/^[+-]/, '');
		const cents = moneyToCents(clean || '0');
		return isNeg ? -cents : cents;
	});

	const caAgiCents = $derived.by(() => {
		const ca = appState.summary.jurisdictions.find((j) => j.id === 'ca');
		const raw = ca?.agi ?? '0.00';
		const isNeg = raw.startsWith('-');
		const clean = raw.replace(/^[+-]/, '');
		const cents = moneyToCents(clean || '0');
		return isNeg ? -cents : cents;
	});
	const federalAgiCents = $derived.by(() => {
		const us = appState.summary.jurisdictions.find((j) => j.id === 'us');
		const raw = us?.agi ?? '0.00';
		const isNeg = raw.startsWith('-');
		const clean = raw.replace(/^[+-]/, '');
		const cents = moneyToCents(clean || '0');
		return isNeg ? -cents : cents;
	});
	const caAgiDiffCents = $derived(caAgiCents - federalAgiCents);
	const caEitcCeilingCents = $derived(appState.taxYear >= 2026 ? 3_400_000n : 3_290_000n);

	function currentFactValue(questions: Question[], fact: string) {
		if (fact in appState.interviewDrafts) return appState.interviewDrafts[fact];
		return questions.find((q) => q.fact === fact)?.value ?? null;
	}

	function isNonZeroAnswered(q: Question): boolean {
		const val = q.fact in appState.interviewDrafts ? appState.interviewDrafts[q.fact] : q.value;
		if (val === null || val === undefined || val === '') return false;
		if (typeof val === 'string') {
			const trimmed = val.trim();
			if (trimmed === '' || trimmed === '0' || trimmed === '0.0' || trimmed === '0.00') {
				return false;
			}
		}
		return true;
	}

	function bucketHasRealActivity(bucket: TopicBucket): boolean {
		return bucket.hasActivity || (bucket.meta.id === 'investments' && hasCapitalSalesActivity);
	}

	function partitionBucketView(bucket: TopicBucket) {
		const id = bucket.meta.id;
		const focus = appState.focusFactId;
		const hasRentalProps = bucket.groups.some(
			(g) => g.kind === 'us.rental.property' && g.count > 0
		);

		const f4562RentalOverrides =
			id === 'rental' ? bucket.questions.filter((q) => q.fact.startsWith('us.f4562.sche.')) : [];
		const l41Overrides =
			id === 'rental' ? bucket.questions.filter((q) => q.fact === 'us.sche.l41') : [];
		const priorSafeHarborQuestions =
			id === 'payments_penalties'
				? bucket.questions.filter(
						(q) => q.fact.startsWith('us.prior.') || q.fact.startsWith('us.f2210.')
					)
				: [];
		const checkEnclosedQuestions =
			id === 'payments_penalties'
				? bucket.questions.filter((q) => q.fact === 'us.payment.amount_enclosed')
				: [];
		const caEitcQuestions =
			id === 'state_credits'
				? bucket.questions.filter((q) => q.fact.startsWith('ca.ftb3514.'))
				: [];
		const caEitcOptOutVal =
			id === 'state_credits'
				? currentFactValue(caEitcQuestions, 'ca.ftb3514.opt_out')
				: null;
		const caEitcFactSet = new Set(caEitcQuestions.map((q) => q.fact));
		const hasCaEitcActivity =
			caEitcOptOutVal === false ||
			caEitcQuestions.some((q) => q.fact !== 'ca.ftb3514.opt_out' && (isQuestionAnswered(q) || focus === q.fact)) ||
			appState.diagnostics.some(
				(d) =>
					(d.severity === 'error' || d.severity === 'unsupported') &&
					(d.ids ?? []).some((fid) => caEitcFactSet.has(fid))
			);
		const screenOutCaEitc =
			caEitcQuestions.length > 0 && caAgiCents > caEitcCeilingCents && !hasCaEitcActivity;
		const caChildCareQuestions =
			id === 'state_credits'
				? bucket.questions.filter(
						(q) => q.fact.startsWith('ca.ftb3506.') || q.fact.startsWith('ca.f3506.')
					)
				: [];
		const caChildCareFactSet = new Set(caChildCareQuestions.map((q) => q.fact));

		const qbiZeroConfirmQuestions =
			id === 'self_employment'
				? bucket.questions.filter((q) => q.fact === QBI_F8995A_ZERO_CONFIRMED_FACT)
				: [];

		const mainQuestions = bucket.questions.filter((q) => {
			if (id === 'self_employment' && q.fact === QBI_F8995A_ZERO_CONFIRMED_FACT) {
				return false;
			}
			if (screenOutCaEitc && caEitcFactSet.has(q.fact)) {
				return false;
			}
			if (
				id === 'state_credits' &&
				caEitcFactSet.has(q.fact) &&
				q.fact !== 'ca.ftb3514.opt_out' &&
				caEitcOptOutVal !== false &&
				focus !== q.fact
			) {
				return false;
			}
			if (id === 'state_credits' && caChildCareFactSet.has(q.fact)) {
				return false;
			}
			if (id === 'rental') {
				if (q.fact.startsWith('us.f4562.sche.') || q.fact === 'us.sche.l41') return false;
				if (
					(q.fact === 'us.rental.real_estate_professional' ||
						q.fact === 'us.sche.real_estate_professional' ||
						q.fact === 'us.sche.line_a_1099_required') &&
					!hasRentalProps &&
					!isQuestionAnswered(q) &&
					focus !== q.fact
				) {
					return false;
				}
			}
			if (id === 'education') {
				if (
					q.fact === 'us.taxpayer.educator_expenses' &&
					currentFactValue(bucket.questions, 'us.taxpayer.is_eligible_educator') !== true &&
					!isNonZeroAnswered(q) &&
					focus !== q.fact
				) {
					return false;
				}
				if (
					q.fact === 'us.spouse.educator_expenses' &&
					currentFactValue(bucket.questions, 'us.spouse.is_eligible_educator') !== true &&
					!isNonZeroAnswered(q) &&
					focus !== q.fact
				) {
					return false;
				}
			}
			if (id === 'payments_penalties') {
				if (
					q.fact.startsWith('us.prior.') ||
					q.fact.startsWith('us.f2210.') ||
					q.fact === 'us.payment.amount_enclosed'
				) {
					return false;
				}
			}
			return true;
		});

		const owedAtLeast1000 = federalRefundOrOwedCents <= -100000n;
		const isOwingBalance = federalRefundOrOwedCents < 0n;
		const showCheckDirectly =
			isOwingBalance ||
			checkEnclosedQuestions.some((q) => isNonZeroAnswered(q) || focus === q.fact);
		const priorOpenByDefault =
			owedAtLeast1000 ||
			priorSafeHarborQuestions.some((q) => isQuestionAnswered(q) || focus === q.fact);
		const l41OpenByDefault = l41Overrides.some((q) => isNonZeroAnswered(q) || focus === q.fact);

		return {
			qbiZeroConfirmQuestions,
			mainQuestions,
			f4562RentalOverrides,
			l41Overrides,
			l41OpenByDefault,
			priorSafeHarborQuestions,
			priorOpenByDefault,
			checkEnclosedQuestions,
			showCheckDirectly,
			caEitcQuestions,
			screenOutCaEitc,
			caChildCareQuestions
		};
	}

	function groupItemCount(bucket: TopicBucket): number {
		return bucket.groups.reduce((sum, g) => sum + g.count, 0);
	}

	function bucketAttentionDiagnostics(bucket: TopicBucket): Diagnostic[] {
		return topicBlockingDiagnostics({
			bucket,
			allPageQuestions: page.questions,
			diagnostics: appState.diagnostics,
			docs: appState.progressDocuments,
			section: page.section,
			stage
		});
	}
</script>

{#snippet topicCueStrip(topicId: string)}
	{#if topicId === 'education'}
		<div class="topic-cue-strip" role="note" aria-label="Education form shortcut">
			<span class="topic-cue-copy">
				Have a college tuition statement? Enter or import your <strong>Form 1098-T</strong> in Tax Documents.
			</span>
			<div class="topic-cue-actions">
				<button
					type="button"
					class="btn-link-cue"
					onclick={() => appState.openDocumentsSection('deductions')}
				>
					Enter or import Form 1098-T →
				</button>
			</div>
		</div>
	{/if}
{/snippet}

{#snippet standardBucketQuestions(bucket: TopicBucket, panelPrefix: string)}
	{@const pv = partitionBucketView(bucket)}
	{@const hasActiveF4562 = isF4562PanelOpen(
		panelPrefix,
		pv.f4562RentalOverrides,
		appState.focusFactId
	)}
	{@render topicCueStrip(bucket.meta.id)}
	<fieldset
		class="questions-list"
		disabled={fieldsetDisabled}
		aria-busy={loading || appState.interviewPending}
	>
		{#if pv.qbiZeroConfirmQuestions.length > 0}
			<div class="qbi-confirm-section">
				<h4 class="topic-subhead">Qualified Business Income Deduction (Form 8995-A)</h4>
				{#each pv.qbiZeroConfirmQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			</div>
		{/if}

		{#key appState.interviewRevision}
			{#each bucket.groups as group (group.group)}
				<RepeatGroupList {group} disabled={loading} />
			{/each}
		{/key}

		{#if bucket.meta.id === 'payments_penalties' && pv.mainQuestions.length > 0}
			<h4 class="topic-subhead">Estimated &amp; Extension Payments</h4>
		{/if}

		{#each pv.mainQuestions as question (question.fact)}
			<QuestionRenderer {question} />
		{/each}

		{#if pv.priorSafeHarborQuestions.length > 0}
			<details
				class="advanced-f4562-panel"
				open={pv.priorOpenByDefault}
			>
				<summary class="advanced-f4562-summary">
					Prior-year safe harbor (Form 2210 — only needed if you owe $1,000+)
				</summary>
				<div class="advanced-f4562-grid">
					{#each pv.priorSafeHarborQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		{/if}

		{#if pv.checkEnclosedQuestions.length > 0}
			{#if pv.showCheckDirectly}
				<h4 class="topic-subhead">Balance Due — Check or Money Order</h4>
				{#each pv.checkEnclosedQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
			{:else}
				<details class="advanced-f4562-panel">
					<summary class="advanced-f4562-summary">
						Paying by paper check or money order (optional — you are currently not owing a balance)
					</summary>
					<div class="advanced-f4562-grid">
						{#each pv.checkEnclosedQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				</details>
			{/if}
		{/if}

		{#if pv.screenOutCaEitc}
			<p class="screened-note-inline" role="status">
				<Icon name="check" size={14} />
				<span>
					Your California AGI (<strong>{formatMoney(centsToMoney(caAgiCents))}</strong>) is above the {appState.taxYear} CalEITC income limit (<strong>{formatMoney(centsToMoney(caEitcCeilingCents))}</strong>) — California Earned Income Tax Credit (FTB 3514) does not apply.
				</span>
			</p>
			<details class="advanced-f4562-panel">
				<summary class="advanced-f4562-summary">
					Show California EITC (FTB 3514) questions anyway
				</summary>
				<div class="advanced-f4562-grid">
					{#each pv.caEitcQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		{/if}

		{#if pv.caChildCareQuestions.length > 0}
			<h4 class="topic-subhead">California Child &amp; Dependent Care Credit (FTB 3506)</h4>
			<p class="topic-subhead-hint">
				If you paid for daycare or after-school care while working, enter details below (qualifying persons match Federal Step 3 / Form 2441).
			</p>
			{#each pv.caChildCareQuestions as question (question.fact)}
				<QuestionRenderer {question} />
			{/each}
		{/if}

		{#if pv.l41Overrides.length > 0}
			<details class="advanced-f4562-panel" open={pv.l41OpenByDefault}>
				<summary class="advanced-f4562-summary">
					Manual Schedule E Line 41 override (royalties, partnerships, or estates)
				</summary>
				<div class="advanced-f4562-grid">
					{#each pv.l41Overrides as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		{/if}

		{#if pv.f4562RentalOverrides.length > 0}
			<details
				class="advanced-f4562-panel"
				open={hasActiveF4562}
				ontoggle={(e) =>
					handleF4562PanelToggle(panelPrefix, pv.f4562RentalOverrides, appState.focusFactId, e)}
			>
				<summary class="advanced-f4562-summary">
					Advanced Form 4562 depreciation &amp; amortization overrides (39-year nonresidential, amortization, prior-year MACRS) — {pv.f4562RentalOverrides.length} optional
				</summary>
				<div class="advanced-f4562-grid">
					{#each pv.f4562RentalOverrides as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		{/if}
	</fieldset>
{/snippet}

{#snippet guidedTopicView(bucket: TopicBucket)}
	{#if bucket.meta.id === 'investments'}
		<InvestmentsTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'family_credits'}
		<FamilyCreditsTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'hsa'}
		<HsaTopic
			questions={bucket.questions}
			allQuestions={page.questions}
			disabled={fieldsetDisabled}
		/>
	{:else if bucket.meta.id === 'foreign_tax'}
		<ForeignTaxTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'itemized_charity' || bucket.meta.id === 'charity_f8283'}
		<CharityTopic
			mode={bucket.meta.id}
			questions={bucket.questions}
			disabled={fieldsetDisabled}
		/>
	{:else if bucket.meta.id === 'dependent_care'}
		<DependentCareTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'obbba_2025'}
		<ObbbaTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'retirement_contrib'}
		<RetirementContribTopic
			questions={bucket.questions}
			allQuestions={page.questions}
			disabled={fieldsetDisabled}
		/>
	{:else if bucket.meta.id === 'other_income' || bucket.meta.id === 'retirement_income'}
		<OtherAndRetirementIncomeTopic
			mode={bucket.meta.id}
			questions={bucket.questions}
			disabled={fieldsetDisabled}
		/>
	{:else if bucket.meta.id === 'itemized_home' || bucket.meta.id === 'itemized_medical'}
		<ScheduleATopic
			mode={bucket.meta.id}
			questions={bucket.questions}
			disabled={fieldsetDisabled}
		/>
	{:else if bucket.meta.id === 'payments_penalties'}
		<PaymentsTopic questions={bucket.questions} disabled={fieldsetDisabled} />
	{:else if bucket.meta.id === 'state_adjustments' && (page.section === 'california' || page.section === 'state_ca')}
		<CaStateAdjustmentsTopic
			questions={bucket.questions}
			allQuestions={page.questions}
			disabled={fieldsetDisabled}
		/>
	{/if}
{/snippet}

<div class="topic-hub">
	{#if headerTitle && !selectedBucket}
		<div class="hub-header-card">
			<div class="hub-header-row">
				<div>
					<h2 class="hub-title">{headerTitle}</h2>
					{#if headerSubtitle}
						<p class="hub-subtitle">{headerSubtitle}</p>
					{/if}
				</div>
				{#if !selectedBucket && buckets.length > 0}
					<div class="mode-toggle" role="group" aria-label="Interview style">
						<button
							type="button"
							class="mode-btn"
							class:active={appState.walkthroughMode === 'pick'}
							onclick={() => (appState.walkthroughMode = 'pick')}
						>
							I’ll choose what applies
						</button>
						<button
							type="button"
							class="mode-btn"
							class:active={appState.walkthroughMode === 'walkthrough'}
							onclick={() => (appState.walkthroughMode = 'walkthrough')}
						>
							Walk me through everything
						</button>
					</div>
				{/if}
			</div>
		</div>
	{:else if !selectedBucket && buckets.length > 0}
		<div class="hub-toolbar">
			<span class="hub-section-heading">Explore topics that apply to you</span>
			<div class="mode-toggle" role="group" aria-label="Interview style">
				<button
					type="button"
					class="mode-btn"
					class:active={appState.walkthroughMode === 'pick'}
					onclick={() => (appState.walkthroughMode = 'pick')}
				>
					I’ll choose what applies
				</button>
				<button
					type="button"
					class="mode-btn"
					class:active={appState.walkthroughMode === 'walkthrough'}
					onclick={() => (appState.walkthroughMode = 'walkthrough')}
				>
					Walk me through everything
				</button>
			</div>
		</div>
	{/if}

	{#if stageIssues.length > 0 && !selectedBucket && !hideStageAttentionBanner}
		<AttentionBanner items={stageIssues} onaction={handleAttentionAction} />
	{/if}

	{#if stage === 'deductions' && dedExplain && !selectedBucket && appState.walkthroughMode !== 'walkthrough'}
		<div class="deduction-banner" role="region" aria-label="Standard vs Itemized Deduction Comparison">
			<div class="ded-stat">
				<span class="ded-label">Standard Deduction</span>
				<span class="ded-val">{formatMoney(stdDeductionValue ?? '0.00')}</span>
			</div>
			<div class="ded-stat">
				<span class="ded-label">Itemized Deductions (Schedule A)</span>
				<span class="ded-val">{formatMoney(itemizedDeductionValue ?? '0.00')}</span>
				{#if dedSaltValue && moneyToCents(dedSaltValue) > 0n}
					<span class="ded-hint">Includes {formatMoney(dedSaltValue)} from W-2/1099 state &amp; local taxes</span>
				{/if}
			</div>
			<div class="ded-stat ded-chosen">
				<span class="ded-label">Applied to Form 1040 Line 12e</span>
				<span class="ded-val">{formatMoney(dedExplain.value ?? '0.00')}</span>
			</div>
		</div>
	{/if}

	{#if stage === 'state' && page.section === 'california' && federalAgiCents > 0n && caAgiDiffCents !== 0n && !selectedBucket}
		<p class="ca-agi-diff-note" role="note">
			<Icon name="info" size={14} />
			<span>
				California AGI (<strong>{formatMoney(centsToMoney(caAgiCents))}</strong>) differs from Federal AGI (<strong>{formatMoney(centsToMoney(federalAgiCents))}</strong>) by <strong>{formatMoney(centsToMoney(caAgiDiffCents < 0n ? -caAgiDiffCents : caAgiDiffCents))}</strong> — California does not conform to federal HSA deductions and certain Schedule CA adjustments.
			</span>
		</p>
	{/if}

	{#if stage === 'state' && stateCoreQuestions.length > 0 && !selectedBucket}
		<fieldset
			class="questions-list"
			disabled={fieldsetDisabled}
			aria-busy={loading || appState.interviewPending}
		>
			{#each stateCoreQuestions as question (question.fact)}
				<QuestionRenderer {question} />
			{/each}
		</fieldset>
	{/if}

	{#if selectedBucket}
		<div class="topic-detail-header">
			<button
				type="button"
				class="btn btn-secondary btn-sm"
				onclick={() => (appState.activeTopic = null)}
			>
				<Icon name="arrowLeft" size={14} />
				<span>Back to topics</span>
			</button>
			<div>
				<h3 class="detail-title">{selectedBucket.meta.title}</h3>
				<p class="detail-sub">{selectedBucket.meta.subtitle}</p>
			</div>
		</div>

		{#if selectedTopicAttentionItems.length > 0}
			<AttentionBanner
				items={selectedTopicAttentionItems}
				testId="topic-attention-banner"
				onaction={handleAttentionAction}
			/>
		{/if}

		{#if isGuidedTopic(selectedBucket.meta.id)}
			<fieldset
				class="guided-topic-fieldset"
				disabled={fieldsetDisabled}
				aria-busy={loading || appState.interviewPending}
			>
				{@render guidedTopicView(selectedBucket)}
			</fieldset>
		{:else}
			{@render standardBucketQuestions(selectedBucket, 'detail')}
		{/if}

		<div class="topic-detail-footer">
			<span class="topic-autosave-note">Changes save automatically</span>
			<div class="topic-detail-footer-actions">
				{#if canSkipTopic(bucketHasRealActivity(selectedBucket), bucketAttentionDiagnostics(selectedBucket))}
					<button
						type="button"
						class="btn btn-secondary btn-sm btn-topic-skip-detail"
						disabled={loading || appState.interviewPending}
						onclick={() => {
							appState.setTopicSkipped(page.section, selectedBucket.meta.id, true);
							appState.activeTopic = null;
						}}
					>
						Not needed
					</button>
				{/if}
				<button
					type="button"
					class="btn btn-primary btn-done-topic"
					disabled={loading || appState.interviewPending}
					onclick={() => {
						appState.activeTopic = null;
					}}
				>
					<Icon name="check" size={14} />
					<span>Done</span>
				</button>
			</div>
		</div>
	{:else if appState.walkthroughMode === 'walkthrough'}
		<div class="walkthrough-stack" aria-busy={loading || appState.interviewPending}>
			{#each buckets as bucket (bucket.meta.id)}
				{@const hasRealActivity = bucketHasRealActivity(bucket)}
				{@const topicIssues = bucketAttentionDiagnostics(bucket)}
				{@const canSkip = canSkipTopic(hasRealActivity, topicIssues)}
				{@const skipped = canSkip && appState.isTopicSkipped(page.section, bucket.meta.id)}
				<section class="walkthrough-section" class:is-skipped={skipped}>
					<header class="walkthrough-section-head">
						<div class="walkthrough-section-title-col">
							<h3 class="detail-title">{bucket.meta.title}</h3>
							<p class="detail-sub">
								{skipped ? 'Marked as not needed' : bucket.meta.subtitle}
							</p>
							{#if topicIssues.length > 0}
								<p class="topic-attention">
									Needs attention: {sanitizeDiagnosticMessage(topicIssues[0].message, appState.progressDocuments)}
									{#if topicIssues.length > 1}
										({topicIssues.length} issues)
									{/if}
								</p>
							{/if}
						</div>
						{#if canSkip}
							<div class="walkthrough-section-actions">
								{#if skipped}
									<span class="topic-badge-skipped">Not needed</span>
									<button
										type="button"
										class="btn btn-secondary btn-sm btn-topic-undo"
										aria-label={`Undo not needed for ${bucket.meta.title}`}
										onclick={() => appState.setTopicSkipped(page.section, bucket.meta.id, false)}
									>
										<Icon name="undo" size={13} />
										<span>Undo</span>
									</button>
								{:else}
									<button
										type="button"
										class="btn btn-secondary btn-sm btn-topic-skip"
										aria-label={`Mark ${bucket.meta.title} as not needed`}
										onclick={() => appState.setTopicSkipped(page.section, bucket.meta.id, true)}
									>
										Not needed
									</button>
								{/if}
							</div>
						{/if}
					</header>
					{#if !skipped}
						{#if isGuidedTopic(bucket.meta.id)}
							<fieldset class="guided-topic-fieldset" disabled={fieldsetDisabled}>
								{@render guidedTopicView(bucket)}
							</fieldset>
						{:else}
							{@render standardBucketQuestions(bucket, 'walkthrough')}
						{/if}
					{/if}
				</section>
			{/each}
		</div>
	{:else}
		<div
			class="topics-grid"
			class:is-two-col={buckets.length === 2 || buckets.length === 4 || buckets.length === 10}
			role="list"
			aria-label="Interview topics"
		>
			{#each buckets as bucket (bucket.meta.id)}
				{@const hasRealActivity = bucketHasRealActivity(bucket)}
				{@const topicIssues = bucketAttentionDiagnostics(bucket)}
				{@const canSkip = canSkipTopic(hasRealActivity, topicIssues)}
				{@const skipped = canSkip && appState.isTopicSkipped(page.section, bucket.meta.id)}
				{@const active =
					!skipped && (hasRealActivity || Boolean(appState.enabledTopics[bucket.meta.id]))}
				{@const topicAmount = computeTopicCardAmount(
					bucket,
					topicLineValues,
					appState.progressDocuments
				)}
				<div
					class="topic-card"
					class:active-topic={active}
					class:skipped-topic={skipped}
					class:has-attention={topicIssues.length > 0}
					role="listitem"
				>
					<div class="topic-card-body">
						<div class="topic-title-row">
							<div class="topic-title-group">
								{#if topicIssues.length > 0}
									<ProgressDot status="attention" />
								{/if}
								<h3 class="topic-title">{bucket.meta.title}</h3>
							</div>
							{#if topicIssues.length > 0}
								<span class="topic-badge-attention">Needs attention</span>
							{:else if active}
								<span class="topic-badge">Entered</span>
							{:else if skipped}
								<span class="topic-badge-skipped">Not needed</span>
							{/if}
						</div>
						<p class="topic-subtitle">{bucket.meta.subtitle}</p>
						{#if topicIssues.length > 0}
							<p
								class="topic-attention"
								title={topicIssues
									.map((d) => sanitizeDiagnosticMessage(d.message, appState.progressDocuments))
									.join(' · ')}
							>
								Needs attention: {sanitizeDiagnosticMessage(topicIssues[0].message, appState.progressDocuments)}
								{#if topicIssues.length > 1}
									({topicIssues.length} issues)
								{/if}
							</p>
						{/if}
						<div class="topic-meta-row">
							{#if skipped}
								<span class="topic-meta">Marked as not needed</span>
							{:else if bucket.meta.id === 'state_nyc_yonkers' && bucket.doneCount === 0}
								<span class="topic-meta">Only needed if you lived in NYC or Yonkers</span>
							{:else if bucket.totalCount > 0}
								<span class="topic-meta">
									{bucket.doneCount} of {bucket.totalCount} answered
								</span>
							{:else if bucket.groups.length > 0}
								<span class="topic-meta">
									{groupItemCount(bucket)} added
								</span>
							{:else}
								<span class="topic-meta">
									{active ? 'Entered' : 'Optional'}
								</span>
							{/if}
							{#if topicAmount && !skipped}
								<span
									class="topic-amount tabular-nums"
									class:is-negative={topicAmount.tone === 'negative'}
									class:is-neutral={topicAmount.tone === 'neutral'}
									data-testid={`topic-amount-${bucket.meta.id}`}
								>
									{#if topicAmount.prefix}<span class="topic-amount-prefix">{topicAmount.prefix}</span> {/if}{topicAmount.formatted}
								</span>
							{/if}
						</div>
					</div>
					<div class="topic-card-actions">
						<button
							type="button"
							class="btn btn-secondary btn-sm btn-topic-open"
							onclick={() => appState.openGuidedTopic(stage, bucket.meta.id, page.section)}
						>
							{active || topicIssues.length > 0 ? 'Review →' : 'Start →'}
						</button>
						{#if canSkip}
							{#if skipped}
								<button
									type="button"
									class="btn btn-secondary btn-sm btn-topic-undo"
									aria-label={`Undo not needed for ${bucket.meta.title}`}
									onclick={() => appState.setTopicSkipped(page.section, bucket.meta.id, false)}
								>
									<Icon name="undo" size={13} />
									<span>Undo</span>
								</button>
							{:else}
								<button
									type="button"
									class="btn btn-secondary btn-sm btn-topic-skip"
									aria-label={`Mark ${bucket.meta.title} as not needed`}
									onclick={() => appState.setTopicSkipped(page.section, bucket.meta.id, true)}
								>
									Not needed
								</button>
							{/if}
						{/if}
					</div>
				</div>
			{/each}
		</div>
	{/if}

	{#if !selectedBucket}
		{#if stageCompletionKey}
			<div class="stage-completion-row">
				<label
					class="completion-checkbox-label"
					title="Mark this section finished once all items here are complete"
				>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified"
						checked={isStageDone}
						onchange={(e) => {
							if (stageCompletionKey) {
								appState.setSectionCompleted(
									stageCompletionKey,
									(e.currentTarget as HTMLInputElement).checked
								);
							}
						}}
					/>
					<span>Mark completed</span>
				</label>
			</div>
		{/if}

		<div class="stepper-footer">
			{#if onPrevStage}
				<button
					type="button"
					class="btn btn-secondary"
					disabled={loading || appState.interviewPending}
					onclick={onPrevStage}
				>
					{prevStageLabel}
				</button>
			{:else}
				<div></div>
			{/if}

			{#if onNextStage}
				<button
					type="button"
					class="btn btn-primary"
					disabled={loading || appState.interviewPending}
					onclick={onNextStage}
				>
					{nextStageLabel}
				</button>
			{/if}
		</div>
	{/if}
</div>

<style>
	.topic-hub {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.hub-header-card {
		padding: 0 0 var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.hub-header-row,
	.hub-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2-5);
	}

	.hub-title {
		margin: 0 0 2px 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.hub-subtitle,
	.hub-section-heading {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.hub-section-heading {
		font-weight: 700;
		color: var(--text-primary);
	}

	.mode-toggle {
		display: inline-flex;
		margin-left: auto;
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: 2px;
		gap: 2px;
	}

	.mode-btn {
		border: none;
		background: transparent;
		min-height: 26px;
		padding: var(--space-1) var(--space-2-5);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
	}

	.mode-btn.active {
		background: var(--bg-surface);
		color: var(--primary);
		box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
	}

	.deduction-banner {
		display: grid;
		grid-template-columns: repeat(3, minmax(0, 1fr));
		gap: var(--space-3);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
	}

	@media (max-width: 700px) {
		.deduction-banner {
			grid-template-columns: 1fr;
		}
	}

	.ded-stat {
		display: flex;
		flex-direction: column;
		gap: 1px;
	}

	.ded-label {
		font-size: var(--text-2xs);
		font-weight: 600;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.ded-val {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-size: var(--text-sm);
		font-weight: var(--weight-num);
		color: var(--text-primary);
	}

	.ded-chosen .ded-val {
		color: var(--primary);
	}

	.topics-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(290px, 1fr));
		gap: var(--space-2);
	}

	.topics-grid.is-two-col {
		grid-template-columns: repeat(2, minmax(0, 1fr));
	}

	.ca-agi-diff-note {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		margin: 0;
		padding: var(--space-2) var(--space-3);
		border-left: 3px solid var(--info);
		background: var(--info-bg);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.ca-agi-diff-note :global(svg) {
		color: var(--info);
		margin-top: 2px;
		flex-shrink: 0;
	}

	@media (max-width: 640px) {
		.topics-grid,
		.topics-grid.is-two-col {
			grid-template-columns: 1fr;
		}
		.hub-toolbar .mode-toggle {
			margin-left: 0;
			width: 100%;
		}
		.hub-toolbar .mode-btn {
			flex: 1 1 0;
			text-align: center;
		}
	}

	.ded-hint {
		font-size: var(--text-2xs);
		color: var(--text-muted);
		margin-top: 2px;
	}

	.topic-subhead-hint {
		grid-column: 1 / -1;
		margin: -4px 0 2px 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.topic-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
		display: flex;
		flex-direction: column;
		justify-content: space-between;
		gap: var(--space-2);
		transition: border-color 0.15s ease;
	}

	.topic-card.active-topic {
		border-color: var(--refund);
	}

	.topic-card.skipped-topic {
		background: var(--bg-surface-sunken);
		border-style: dashed;
		border-color: var(--border-default);
	}

	.topic-card.skipped-topic .topic-title {
		color: var(--text-secondary);
	}

	.topic-card.skipped-topic .topic-subtitle {
		color: var(--text-muted);
	}

	.topic-card:hover,
	.topic-card.active-topic:hover,
	.topic-card.skipped-topic:hover {
		border-style: solid;
		border-color: var(--primary);
	}

	.topic-card.has-attention {
		border-color: var(--error-border);
		border-left: 3px solid var(--error);
	}

	.topic-title-row {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.topic-title-group {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		min-width: 0;
	}

	.topic-attention {
		margin: 4px 0 0 0;
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--error);
		line-height: 1.35;
	}

	.topic-title {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.topic-badge-attention {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--error-bg);
		border: 1px solid var(--error-border);
		color: var(--error);
		white-space: nowrap;
	}

	.topic-badge {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		color: var(--refund);
		white-space: nowrap;
	}

	.topic-badge-skipped {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.topic-card-actions {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.topic-card-actions .btn-sm {
		align-self: center;
	}

	.topic-subtitle {
		margin: 2px 0 0 0;
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.topic-meta-row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-1-5);
		margin-top: var(--space-1-5);
	}

	.topic-meta {
		display: inline-block;
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-muted);
	}

	.topic-amount {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-size: var(--text-xs);
		font-weight: var(--weight-num);
		color: var(--refund);
		line-height: 1.25;
	}

	.topic-amount.is-negative {
		color: var(--owed);
	}

	.topic-amount.is-neutral {
		color: var(--text-primary);
	}

	.topic-amount-prefix {
		font-family: var(--font-sans);
		font-weight: 500;
		color: var(--text-secondary);
		margin-right: 0.35em;
	}

	.topic-detail-header {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: 0 0 var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.detail-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.detail-sub {
		margin: 1px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.topic-detail-header :global(.btn) {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.walkthrough-stack {
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.walkthrough-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-bottom: var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
	}

	.walkthrough-section:last-child {
		border-bottom: none;
		padding-bottom: 0;
	}

	.walkthrough-section.is-skipped {
		padding-bottom: var(--space-2);
	}

	.walkthrough-section-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-3);
	}

	.walkthrough-section-title-col {
		display: flex;
		flex-direction: column;
		gap: 1px;
		min-width: 0;
	}

	.walkthrough-section-actions {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.guided-topic-fieldset {
		border: none;
		padding: 0;
		margin: 0;
		min-width: 0;
		background: transparent;
	}

	.guided-topic-fieldset :global(.btn) {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1-5) var(--space-4);
		border-radius: var(--radius-md);
		font-size: var(--text-sm);
		font-weight: 600;
		line-height: 1.25;
		cursor: pointer;
		border: 1px solid transparent;
		transition:
			background-color 0.15s ease,
			border-color 0.15s ease,
			color 0.15s ease;
	}

	.guided-topic-fieldset :global(.btn-sm) {
		padding: var(--space-1-5) var(--space-3);
		font-size: var(--text-xs);
		align-self: flex-start;
	}

	.guided-topic-fieldset :global(.btn-primary) {
		background: var(--primary);
		color: var(--primary-contrast);
	}

	.guided-topic-fieldset :global(.btn-primary:hover:not(:disabled)) {
		background: var(--primary-hover);
	}

	.guided-topic-fieldset :global(.btn-secondary) {
		background: var(--bg-surface);
		border-color: var(--border-default);
		color: var(--text-primary);
	}

	.guided-topic-fieldset :global(.btn-secondary:hover:not(:disabled)) {
		background: var(--bg-surface-sunken);
		border-color: var(--primary);
	}

	.guided-topic-fieldset :global(.btn:disabled) {
		opacity: 0.55;
		cursor: not-allowed;
	}

	.questions-list {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-3-5) var(--space-4);
		margin: 0;
		min-width: 0;
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.stage-completion-row {
		display: flex;
		align-items: center;
		justify-content: flex-start;
		padding-top: var(--space-1);
	}

	.stepper-footer,
	.topic-detail-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}

	.topic-autosave-note {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.topic-detail-footer-actions {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.btn-done-topic {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.completion-checkbox-label {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		white-space: nowrap;
	}

	.btn {
		padding: var(--space-1-5) var(--space-4);
		border-radius: var(--radius-md);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
		border: 1px solid transparent;
		transition: all 0.15s ease;
	}

	.btn-sm {
		padding: var(--space-1-5) var(--space-3);
		font-size: var(--text-xs);
		align-self: flex-start;
	}

	.btn-primary {
		background: var(--primary);
		color: var(--primary-contrast);
	}

	.btn-primary:hover {
		background: var(--primary-hover);
	}

	.btn-secondary {
		background: var(--bg-surface);
		border-color: var(--border-default);
		color: var(--text-primary);
	}

	.btn-secondary:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
		border-color: var(--border-strong);
	}

	.btn-secondary:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}

	.btn-topic-skip,
	.btn-topic-skip-detail,
	.btn-topic-undo {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		white-space: nowrap;
	}

	.btn-topic-skip,
	.btn-topic-skip-detail {
		background: transparent;
		border-color: transparent;
		color: var(--text-muted);
		font-weight: 500;
	}

	.btn-topic-skip:hover:not(:disabled),
	.btn-topic-skip-detail:hover:not(:disabled) {
		background: var(--bg-hover);
		border-color: var(--border-subtle);
		color: var(--text-primary);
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

	.topic-subhead {
		grid-column: 1 / -1;
		margin: var(--space-1) 0 0 0;
		padding-bottom: var(--space-1);
		border-bottom: 1px solid var(--border-subtle);
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.topic-subhead:not(:first-child) {
		margin-top: var(--space-2-5);
	}

	.qbi-confirm-section {
		grid-column: 1 / -1;
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5);
		align-items: start;
		padding-bottom: var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
	}

	@media (max-width: 720px) {
		.qbi-confirm-section {
			grid-template-columns: 1fr;
		}
	}

	.screened-note-inline {
		grid-column: 1 / -1;
		margin: 0;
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

	.screened-note-inline :global(svg) {
		color: var(--refund);
		flex-shrink: 0;
	}

	.advanced-f4562-panel {
		grid-column: 1 / -1;
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.advanced-f4562-summary {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		padding: var(--space-1) 0;
	}

	.advanced-f4562-summary:hover {
		color: var(--text-primary);
	}

	.advanced-f4562-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
		padding-top: var(--space-2);
	}

	@media (max-width: 720px) {
		.advanced-f4562-grid {
			grid-template-columns: 1fr;
		}
	}
</style>
