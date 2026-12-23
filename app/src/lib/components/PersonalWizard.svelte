<script lang="ts">
	import { appState } from '../engine/state.svelte';
	import {
		DECEASED_PERSONAL_FACT_IDS,
		PERSONAL_STEPS,
		buildFilingStatusCards,
		partitionPersonalStepQuestions,
		type FilingStatusCard
	} from '../engine/guided';
	import type { FormLine, InterviewPage } from '../engine/types';
	import QuestionRenderer from './QuestionRenderer.svelte';
	import RepeatGroupList from './RepeatGroupList.svelte';
	import HealthCoverageStep from './HealthCoverageStep.svelte';
	import AttentionBanner from './AttentionBanner.svelte';
	import ProgressDot from './ProgressDot.svelte';
	import {
		personalStageAttentionItems,
		personalStepAttentionItems,
		progressLabel,
		type AttentionItem
	} from '../engine/progress';

	interface Props {
		page: InterviewPage;
		loading: boolean;
		fieldsetDisabled: boolean;
		onCompleteStage: () => void;
	}

	let { page, loading, fieldsetDisabled, onCompleteStage }: Props = $props();

	let statusLines = $state<FormLine[]>([]);

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		appState.engine
			.getForm({ form: 'us.status' })
			.then((form) => {
				if (!cancelled) statusLines = form.lines;
			})
			.catch(() => {
				if (!cancelled) statusLines = [];
			});
		return () => {
			cancelled = true;
		};
	});

	const currentStepMeta = $derived(
		PERSONAL_STEPS[appState.activePersonalStep] ?? PERSONAL_STEPS[0]
	);

	const personGroups = $derived(
		page.groups.filter((g) => g.kind === 'us.person')
	);

	const filingStatusQuestion = $derived(
		page.questions.find((q) => q.fact === 'us.filing_status')
	);

	const currentFilingStatus = $derived(
		typeof filingStatusQuestion?.value === 'string' ? filingStatusQuestion.value : null
	);

	const hasCalifornia = $derived(
		appState.summary.jurisdictions.some((j) => j.id.toLowerCase() === 'ca')
	);

	const showCaMfsCommunityNotice = $derived(
		currentStepMeta.id === 'filing_status' &&
			currentFilingStatus === 'mfs' &&
			hasCalifornia
	);

	const partitioned = $derived(
		partitionPersonalStepQuestions(page.questions, currentStepMeta.id, currentFilingStatus)
	);

	const statusCards = $derived.by<FilingStatusCard[]>(() => {
		const current =
			typeof filingStatusQuestion?.value === 'string' ? filingStatusQuestion.value : null;
		return buildFilingStatusCards(statusLines, current);
	});

	const stepQuestions = $derived(
		currentStepMeta.id === 'filing_status' && statusCards.length > 0
			? partitioned.primaryQuestions.filter((q) => q.fact !== 'us.filing_status')
			: partitioned.primaryQuestions
	);

	let deceasedExpanded = $state(false);
	const showDeceasedFields = $derived(deceasedExpanded || partitioned.hasDeceasedAnswers);

	async function handleToggleDeceased(event: Event) {
		const checked = (event.currentTarget as HTMLInputElement).checked;
		deceasedExpanded = checked;
		if (!checked && partitioned.hasDeceasedAnswers) {
			const presentIds = new Set(
				page.questions
					.filter((q) => DECEASED_PERSONAL_FACT_IDS.includes(q.fact as (typeof DECEASED_PERSONAL_FACT_IDS)[number]) && q.value !== null && q.value !== '')
					.map((q) => q.fact)
			);
			for (const id of presentIds) {
				await appState.setFact(id, null);
			}
		}
	}

	function selectStep(idx: number) {
		appState.activePersonalStep = Math.max(0, Math.min(PERSONAL_STEPS.length - 1, idx));
	}

	function handleNextStep() {
		if (appState.activePersonalStep < PERSONAL_STEPS.length - 1) {
			appState.activePersonalStep += 1;
		} else {
			onCompleteStage();
		}
	}

	function handlePrevStep() {
		if (appState.activePersonalStep > 0) {
			appState.activePersonalStep -= 1;
		}
	}
	const currentStepAttentionItems = $derived(
		personalStepAttentionItems({
			stepIndex: appState.activePersonalStep,
			currentStepIndex: appState.activePersonalStep,
			federal: page,
			statePages: appState.progressStatePages,
			diagnostics: appState.diagnostics,
			docs: appState.progressDocuments,
			jurisdictions: appState.summary.jurisdictions
		})
	);
	const bannerItems = $derived(
		currentStepAttentionItems.length > 0
			? currentStepAttentionItems
			: personalStageAttentionItems({
					currentStepIndex: appState.activePersonalStep,
					federal: page,
					statePages: appState.progressStatePages,
					diagnostics: appState.diagnostics,
					docs: appState.progressDocuments,
					jurisdictions: appState.summary.jurisdictions
				})
	);

	function handleAttentionAction(item: AttentionItem) {
		if (item.personalStep !== undefined && item.personalStep !== appState.activePersonalStep) {
			appState.activePersonalStep = item.personalStep;
		}
		appState.jumpToFix(item.diagnostic);
	}
</script>

<div class="personal-wizard">
	<div class="wizard-stepper" role="tablist" aria-label="Personal and Family Steps">
		{#each PERSONAL_STEPS as step (step.id)}
			{@const stepStatus = appState.progress.personalSteps[step.index] ?? 'todo'}
			<button
				type="button"
				role="tab"
				aria-selected={appState.activePersonalStep === step.index}
				title={progressLabel(stepStatus)}
				class="wizard-step-tab"
				class:active={appState.activePersonalStep === step.index}
				class:completed={stepStatus === 'done'}
				onclick={() => selectStep(step.index)}
			>
				<ProgressDot status={stepStatus} />
				<span class="step-label">{step.label}</span>
			</button>
		{/each}
	</div>

	<div class="wizard-sheet">
		<div class="wizard-intro-card">
			<h2 class="wizard-title">{currentStepMeta.title}</h2>
			<p class="wizard-intro">{currentStepMeta.intro}</p>
		</div>

		{#if bannerItems.length > 0}
			<AttentionBanner items={bannerItems} onaction={handleAttentionAction} />
		{/if}

		<fieldset
			class="questions-list"
			disabled={fieldsetDisabled}
			aria-busy={loading || appState.interviewPending}
		>
			{#if currentStepMeta.id === 'health'}
				<div class="full-span">
					<HealthCoverageStep {page} />
				</div>
			{:else if currentStepMeta.id === 'family'}
				<div class="full-span">
					{#each personGroups as group (group.group)}
						<RepeatGroupList {group} disabled={loading} />
					{/each}
					{#if personGroups.length === 0}
						<p class="empty-note">No household repeat groups are configured for this year.</p>
					{/if}
				</div>
			{:else if currentStepMeta.id === 'filing_status'}
				{#if statusCards.length > 0}
					<div
						id="q-us.filing_status"
						class="status-recommendations full-span"
						role="radiogroup"
						aria-label="Choose your filing status"
					>
						{#each statusCards as card (card.value)}
							{@const radioLabel =
								filingStatusQuestion?.choices?.find((c) => c.value === card.value)?.label ?? card.title}
							<div
								class="status-card"
								class:qualified={card.qualified}
								class:selected={card.selected}
							>
								<div class="status-card-top">
									<button
										type="button"
										role="radio"
										id={`fs-${card.value}`}
										aria-checked={card.selected}
										aria-describedby={`fs-desc-${card.value}`}
										class="status-radio-btn"
										class:selected={card.selected}
										disabled={appState.interviewPending}
										onclick={() => appState.setFact('us.filing_status', card.value)}
									>
										<span class="status-radio-dot" aria-hidden="true"></span>
										<span class="status-card-title">{radioLabel}</span>
									</button>
									<div class="status-badges">
										{#if card.recommended}
											<span class="badge badge-recommended">Recommended</span>
										{:else if card.qualified}
											<span class="badge badge-qualified">Eligible</span>
										{:else}
											<span class="badge badge-muted" title="Review eligibility rules below to see if you qualify">Review rules</span>
										{/if}
									</div>
								</div>
								<p id={`fs-desc-${card.value}`} class="status-card-summary">{card.summary}</p>
							</div>
						{/each}
						{#if statusCards.length % 2 === 1}
							<div class="status-tip-card" role="note">
								<span class="status-tip-title">Choosing the best status</span>
								<p class="status-card-summary">
									We highlight the status that matches your household answers from Steps 2 &amp; 3. If you're unsure between two options, pick the closest match and check the live summary on the right.
								</p>
							</div>
						{/if}
					</div>
				{/if}

				{#each stepQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
				{#if showCaMfsCommunityNotice}
					<div
						class="ca-mfs-notice full-span"
						role="note"
						aria-label="California community property reminder"
					>
						<strong>California Community Property Reminder (Married Filing Separately)</strong>
						<p>
							California is a community property state (IRS Pub. 555 / FTB Pub. 1031). When filing Married Filing Separately, community income and withholding generally must be split 50/50 between spouses (Form 8958) unless you lived apart all year and meet the separation exception. Double-check whether Married Filing Jointly yields a simpler, lower combined tax.
						</p>
					</div>
				{/if}
			{:else}
				{#each stepQuestions as question (question.fact)}
					<QuestionRenderer {question} />
				{/each}
				{#if currentStepMeta.id === 'marital_life_events' && partitioned.deceasedQuestions.length > 0}
					<div class="deceased-toggle-card full-span">
						<label class="deceased-toggle-label" for="toggle-deceased-events">
							<input
								id="toggle-deceased-events"
								type="checkbox"
								checked={showDeceasedFields}
								onchange={handleToggleDeceased}
							/>
							<span>
								Filing for a deceased taxpayer, or did your spouse pass away in 2023–2025?
							</span>
						</label>
						<p class="deceased-toggle-hint">
							Leave unchecked unless the taxpayer or spouse passed away (unlocks deceased-filer and Qualifying Surviving Spouse date fields).
						</p>
					</div>
					{#if showDeceasedFields}
						<div
							class="deceased-group full-span"
							role="region"
							aria-label="Deceased taxpayer or spouse dates"
						>
							{#each partitioned.deceasedQuestions as question (question.fact)}
								<QuestionRenderer {question} />
							{/each}
						</div>
					{/if}
				{/if}
			{/if}
		</fieldset>
	</div>

	<div class="stepper-footer">
		{#if appState.activePersonalStep > 0}
			<button
				type="button"
				class="btn btn-secondary"
				disabled={loading || appState.interviewPending}
				onclick={handlePrevStep}
			>
				← Previous Step
			</button>
		{:else}
			<div></div>
		{/if}

		<button
			type="button"
			class="btn btn-primary"
			disabled={loading || appState.interviewPending}
			onclick={handleNextStep}
		>
			{#if appState.activePersonalStep < PERSONAL_STEPS.length - 1}
				Continue to {PERSONAL_STEPS[appState.activePersonalStep + 1].label} →
			{:else}
				Continue to Wages & Income →
			{/if}
		</button>
	</div>
</div>

<style>
	.personal-wizard {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.wizard-stepper {
		display: grid;
		grid-template-columns: repeat(5, minmax(0, 1fr));
		gap: var(--space-1-5);
	}

	@media (max-width: 720px) {
		.wizard-stepper {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	@media (max-width: 640px) {
		.wizard-stepper {
			display: flex;
			flex-wrap: nowrap;
			overflow-x: auto;
			scrollbar-width: none;
			gap: var(--space-1-5);
			padding: 2px 24px 2px 2px;
			mask-image: linear-gradient(to right, #000 86%, transparent 100%);
			-webkit-mask-image: linear-gradient(to right, #000 86%, transparent 100%);
		}

		.wizard-stepper::-webkit-scrollbar {
			display: none;
		}

		.wizard-step-tab {
			flex: 0 0 auto;
		}
	}

	.wizard-step-tab {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		min-width: 0;
		min-height: 30px;
		padding: var(--space-1-5) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		text-align: left;
		cursor: pointer;
		transition: all 0.15s ease;
	}

	.wizard-step-tab:hover {
		border-color: var(--border-default);
		background: var(--bg-surface-sunken);
	}

	.wizard-step-tab.active {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.wizard-step-tab.completed:not(.active) {
		color: var(--text-primary);
	}

	.step-label {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.wizard-sheet {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		overflow: hidden;
	}

	.wizard-intro-card {
		background: var(--bg-surface-sunken);
		border-bottom: 1px solid var(--border-subtle);
		padding: var(--space-2-5) var(--space-4);
		display: flex;
		align-items: baseline;
		flex-wrap: wrap;
		gap: var(--space-1) var(--space-3);
	}

	.wizard-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.wizard-intro {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.full-span {
		grid-column: 1 / -1;
	}

	.status-recommendations {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-2-5);
	}

	@media (max-width: 720px) {
		.status-recommendations {
			grid-template-columns: minmax(0, 1fr);
		}
	}

	.status-card {
		position: relative;
		text-align: left;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
		cursor: pointer;
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		transition: border-color 0.15s ease, background 0.15s ease;
	}

	.status-card:hover {
		border-color: var(--primary);
	}

	.status-card.qualified {
		border-color: var(--border-default);
	}

	.status-card.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
	}

	.status-tip-card {
		background: var(--bg-surface-sunken);
		border: 1px dashed var(--border-default);
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: var(--space-1);
	}

	.status-tip-title {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-secondary);
	}

	.status-card-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.status-radio-btn {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		min-width: 0;
		padding: 0;
		margin: 0;
		border: none;
		background: transparent;
		text-align: left;
		cursor: pointer;
	}

	.status-radio-btn::after {
		content: '';
		position: absolute;
		inset: 0;
		border-radius: var(--radius-md);
	}

	.status-radio-btn:focus-visible {
		outline: none;
	}

	.status-card:has(.status-radio-btn:focus-visible) {
		outline: 2px solid var(--focus-ring);
		outline-offset: 2px;
	}

	.status-radio-dot {
		width: 14px;
		height: 14px;
		flex-shrink: 0;
		border-radius: 50%;
		border: 1.75px solid var(--border-strong);
		background: var(--bg-surface);
	}

	.status-radio-btn.selected .status-radio-dot {
		border-color: var(--primary);
		background: var(--primary);
		box-shadow: inset 0 0 0 3px var(--bg-surface);
	}

	.status-card-title {
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.status-badges {
		flex-shrink: 0;
	}

	.badge {
		display: inline-block;
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px 7px;
		border-radius: var(--radius-full);
		white-space: nowrap;
	}

	.badge-recommended {
		background: var(--primary);
		color: var(--primary-contrast);
	}

	.badge-qualified {
		background: var(--bg-surface);
		color: var(--text-primary);
		border: 1px solid var(--border-default);
	}

	.badge-muted {
		background: var(--bg-surface);
		color: var(--text-muted);
	}

	.status-card-summary {
		margin: 0;
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.questions-list {
		border: 0;
		margin: 0;
		padding: var(--space-3-5) var(--space-4);
		min-width: 0;
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}

	.empty-note {
		color: var(--text-muted);
		font-size: var(--text-sm);
	}

	.deceased-toggle-card {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-3);
		margin-top: var(--space-1);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.deceased-toggle-label {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		cursor: pointer;
	}

	.deceased-toggle-label input[type='checkbox'] {
		width: 16px;
		height: 16px;
		accent-color: var(--primary);
		cursor: pointer;
		flex-shrink: 0;
	}

	.deceased-toggle-hint {
		margin: 0;
		padding-left: calc(16px + var(--space-2));
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.deceased-group {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		padding-top: var(--space-2-5);
		padding-left: calc(16px + var(--space-2));
	}

	.stepper-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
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

	.btn-secondary:hover {
		background: var(--bg-surface-sunken);
	}

	.ca-mfs-notice {
		background: var(--primary-subtle);
		border: 1px solid var(--border-subtle);
		border-left: 3px solid var(--primary);
		border-radius: var(--radius-md);
		padding: var(--space-3);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.5;
	}

	.ca-mfs-notice strong {
		display: block;
		margin-bottom: var(--space-1);
		color: var(--primary);
	}

	.ca-mfs-notice p {
		margin: 0;
		color: var(--text-secondary);
	}
</style>
