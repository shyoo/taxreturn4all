<script lang="ts">
	import { tick } from 'svelte';
	import { appState, errorMessage } from '../engine/state.svelte';
	import {
		detectActiveTopics,
		filterComputableProgressQuestions,
		isQuestionAnswered,
		normalizeInterviewPage
	} from '../engine/guided';
	import type { InterviewPage } from '../engine/types';
	import RepeatGroupList from '../components/RepeatGroupList.svelte';
	import QuestionRenderer from '../components/QuestionRenderer.svelte';
	import PersonalWizard from '../components/PersonalWizard.svelte';
	import IncomeHub from '../components/IncomeHub.svelte';
	import TopicHub from '../components/TopicHub.svelte';
	import AdvancedFieldsDrawer from '../components/AdvancedFieldsDrawer.svelte';

	let page = $state.raw<InterviewPage | null>(null);
	let loading = $state(false);
	let loadError = $state('');
	let retry = $state(0);

	const STATE_INTERVIEW_SECTIONS: Record<string, { id: string; label: string }> = {
		ca: { id: 'california', label: 'California' },
		ny: { id: 'new_york', label: 'New York' }
	};

	const stateJurisdictions = $derived(
		appState.summary.jurisdictions.filter((j) => j.id !== 'us')
	);

	const stateSections = $derived(
		stateJurisdictions.map((j) => STATE_INTERVIEW_SECTIONS[j.id] ?? { id: j.id, label: j.label })
	);

	const sections = $derived(
		appState.isMock
			? [
					{ id: 'personal', label: '1. Personal Info' },
					{ id: 'income', label: '2. Income & Documents' },
					{ id: 'deductions', label: '3. Deductions' },
					{ id: 'credits', label: '4. Tax Credits' },
					...(stateJurisdictions.length > 0
						? stateJurisdictions.map((j, idx) => ({
								id: `state_${j.id}`,
								label: `${5 + idx}. ${j.id === 'ca' ? 'California (540)' : j.id === 'ny' ? 'New York (IT-201)' : j.label}`
							}))
						: [{ id: 'state_ca', label: '5. California (540)' }]),
					{
						id: 'review',
						label: `${5 + (stateJurisdictions.length > 0 ? stateJurisdictions.length : 1)}. Review`
					}
				]
			: [
					{ id: 'federal', label: 'Federal' },
					...stateSections
				]
	);

	const fieldsetDisabled = $derived(loading || !!loadError || appState.interviewPending);

	let lastFocusedControlId: string | null = null;
	let pendingFocusId: string | null = null;
	let wasFieldsetDisabled = false;
	let lastNavKey = '';

	function clearTrackedFocus() {
		lastFocusedControlId = null;
		pendingFocusId = null;
	}

	function handleMainFocusIn(e: FocusEvent) {
		const target = e.target as HTMLElement | null;
		if (target && target.closest('.questions-list') && target.id) {
			lastFocusedControlId = target.id;
			if (fieldsetDisabled) {
				pendingFocusId = target.id;
			}
		} else {
			clearTrackedFocus();
		}
	}

	function handleMainFocusOut(e: FocusEvent) {
		const next = e.relatedTarget as HTMLElement | null;
		if (next && next.closest('.questions-list') && next.id) {
			lastFocusedControlId = next.id;
			if (fieldsetDisabled) {
				pendingFocusId = next.id;
			}
		} else if (next && !next.closest('.questions-list')) {
			clearTrackedFocus();
		}
	}

	$effect.pre(() => {
		const navKey = `${appState.activeInterviewSection}|${appState.activeGuidedStage}|${appState.activePersonalStep}|${appState.activeTopic ?? ''}`;
		if (navKey !== lastNavKey) {
			lastNavKey = navKey;
			clearTrackedFocus();
		}
	});

	$effect.pre(() => {
		const disabled = fieldsetDisabled;
		if (disabled && !wasFieldsetDisabled) {
			const active = typeof document !== 'undefined' ? (document.activeElement as HTMLElement | null) : null;
			if (active && active.closest('.questions-list') && active.id) {
				pendingFocusId = active.id;
				lastFocusedControlId = active.id;
			} else if (lastFocusedControlId) {
				pendingFocusId = lastFocusedControlId;
			}
		}
		wasFieldsetDisabled = disabled;
	});

	$effect(() => {
		const disabled = fieldsetDisabled;
		if (disabled || !pendingFocusId) return;
		const targetId = pendingFocusId;
		pendingFocusId = null;
		if (appState.interviewFocusGroup || appState.focusFactId) return;
		void tick().then(() => {
			if (fieldsetDisabled || appState.interviewFocusGroup || appState.focusFactId) return;
			const active = document.activeElement;
			const dropped =
				!active ||
				active === document.body ||
				active === document.documentElement ||
				((active as HTMLElement).hasAttribute?.('disabled') ?? false);
			if (dropped) {
				document.getElementById(targetId)?.focus({ preventScroll: true });
			}
		});
	});

	const guidedVisibleCount = $derived(
		page ? filterComputableProgressQuestions(page.questions).length : 0
	);

	const guidedDoneCount = $derived(
		page ? filterComputableProgressQuestions(page.questions).filter(isQuestionAnswered).length : 0
	);

	$effect(() => {
		const currentSec = appState.activeInterviewSection;
		const fetchDelta = appState.deltaCounter;
		void retry;
		let cancelled = false;
		loading = true;
		loadError = '';
		appState.engine
			.getInterview({ section: currentSec })
			.then(async (p) => {
				if (cancelled) return;
				const normalized = normalizeInterviewPage(p, appState.taxYear);
				page = normalized;
				appState.recordLoadedInterviewPage(currentSec, normalized, fetchDelta);
				if (!appState.isMock) {
					const active = detectActiveTopics(normalized.questions, normalized.groups);
					let changed = false;
					const nextEnabled = { ...appState.enabledTopics };
					for (const topic of active) {
						if (!nextEnabled[topic]) {
							nextEnabled[topic] = true;
							changed = true;
						}
					}
					if (changed) {
						appState.enabledTopics = nextEnabled;
					}
				}
				await tick();
				if (cancelled) return;
				const group = appState.interviewFocusGroup;
				if (group) {
					const target = document.getElementById(`group-${group}`);
					(target?.querySelector('h3') ?? target)?.focus();
					appState.interviewFocusGroup = null;
				}
			})
			.catch((err) => {
				if (!cancelled) loadError = errorMessage(err);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

	function findFocusFactElement(factId: string): HTMLElement | null {
		const direct =
			document.getElementById(`input-${factId}`) ?? document.getElementById(`q-${factId}`);
		if (direct) return direct;
		const candidates = document.querySelectorAll<HTMLElement>('[data-focus-facts]');
		for (const el of candidates) {
			const raw = el.getAttribute('data-focus-facts') ?? '';
			const tokens = raw.split(/\s+/).filter(Boolean);
			for (const token of tokens) {
				if (token === factId) return el;
				if (token.endsWith('.*') && factId.startsWith(token.slice(0, -1))) return el;
			}
		}
		return null;
	}

	$effect(() => {
		const factId = appState.focusFactId;
		const isLoading = loading;
		const currentPage = page;
		void appState.activeTopic;
		void appState.activePersonalStep;
		if (!factId || isLoading || !currentPage) return;
		let cancelled = false;
		void (async () => {
			await tick();
			await tick();
			if (cancelled) return;
			const el = findFocusFactElement(factId);
			if (el) {
				el.scrollIntoView?.({ block: 'center', behavior: 'smooth' });
				const isEnabledControl =
					(el instanceof HTMLInputElement ||
						el instanceof HTMLSelectElement ||
						el instanceof HTMLTextAreaElement ||
						el instanceof HTMLButtonElement) &&
					!el.disabled;
				const focusable = isEnabledControl
					? el
					: el.querySelector<HTMLElement>(
							'input:not(:disabled), select:not(:disabled), textarea:not(:disabled), button[role="radio"]:not(:disabled), button:not(:disabled)'
						);
				focusable?.focus({ preventScroll: true });
				const host =
					el.closest(
						'.question-card, .question-block, .field-cell, .verify-row-inline, .verify-row, .confirm-row, .substep'
					) ?? el;
				host.classList.remove('jump-highlight');
				void (host as HTMLElement).offsetWidth;
				host.classList.add('jump-highlight');
				setTimeout(() => host.classList.remove('jump-highlight'), 1800);
			}
			appState.focusFactId = null;
		})();
		return () => {
			cancelled = true;
		};
	});

	function goToSection(secId: string) {
		appState.activeInterviewSection = secId;
	}

	function selectStateSection(secId: string) {
		appState.openGuidedStage('state', secId);
	}

	function handleNext() {
		if (page?.next) {
			appState.activeInterviewSection = page.next;
		} else {
			appState.activeScreen = 'review';
		}
	}

	function handlePrev() {
		if (page?.prev) {
			appState.activeInterviewSection = page.prev;
		}
	}

	function handleStatePrev() {
		const idx = stateSections.findIndex((s) => s.id === appState.activeInterviewSection);
		if (idx > 0) {
			selectStateSection(stateSections[idx - 1].id);
		} else {
			appState.openGuidedStage('other', 'federal');
		}
	}

	function handleStateNext() {
		const idx = stateSections.findIndex((s) => s.id === appState.activeInterviewSection);
		if (idx >= 0 && idx < stateSections.length - 1) {
			selectStateSection(stateSections[idx + 1].id);
		} else {
			appState.activeScreen = 'review';
		}
	}

	const currentStateLabel = $derived(
		stateSections.find((s) => s.id === appState.activeInterviewSection)?.label ?? 'State'
	);
	const currentStateIdx = $derived(
		stateSections.findIndex((s) => s.id === appState.activeInterviewSection)
	);
	const nextStateLabel = $derived(
		currentStateIdx >= 0 && currentStateIdx < stateSections.length - 1
			? `Continue to ${stateSections[currentStateIdx + 1].label} →`
			: 'Proceed to Review & Audit →'
	);
	const totalStageCount = $derived(4 + stateSections.length);
	const displayPageTitle = $derived(
		page?.title === 'Federal return facts'
			? 'Federal Return'
			: (page?.title ?? '').replace(/\s+resident return$/i, ' State Return')
	);
	const stageStepInfo = $derived.by(() => {
		if (appState.activeInterviewSection !== 'federal' || appState.activeGuidedStage === 'state') {
			const idx = currentStateIdx >= 0 ? 5 + currentStateIdx : 5;
			return {
				step: idx,
				total: totalStageCount,
				label: `State Return · ${currentStateLabel}`
			};
		}
		if (appState.activeGuidedStage === 'personal') {
			return { step: 1, total: totalStageCount, label: 'Personal & Family' };
		}
		if (appState.activeGuidedStage === 'income') {
			return { step: 2, total: totalStageCount, label: 'Wages & Income' };
		}
		if (appState.activeGuidedStage === 'deductions') {
			return { step: 3, total: totalStageCount, label: 'Deductions & Credits' };
		}
		return { step: 4, total: totalStageCount, label: 'Other Taxes' };
	});
	const stageStepPercent = $derived(
		stageStepInfo.total > 0 ? Math.round((stageStepInfo.step / stageStepInfo.total) * 100) : 0
	);
</script>

<div class="interview-layout" class:has-mock-sidebar={appState.isMock}>
	<!-- Mock-mode inline sidebar (real desktop mode uses unified left Sidebar.svelte) -->
	{#if appState.isMock}
		<aside class="interview-sidebar" aria-label="Interview Sections">
			<div class="sidebar-title">Return Sections</div>
			<nav class="sections-nav">
				{#each sections as sec (sec.id)}
					<button
						type="button"
						class="sec-nav-btn"
						disabled={appState.interviewPending || loading}
						class:active={appState.activeInterviewSection === sec.id}
						onclick={() => goToSection(sec.id)}
					>
						<span class="sec-dot" aria-hidden="true"></span>
						<span class="sec-label">{sec.label}</span>
					</button>
				{/each}
			</nav>
		</aside>
	{/if}

	<!-- Main Interview Content -->
	<main class="interview-main" onfocusin={handleMainFocusIn} onfocusout={handleMainFocusOut}>
		{#if Object.keys(appState.interviewDrafts).length && !appState.interviewPending}
			<p role="alert">Some interview answers have not been saved.
				<button type="button" onclick={() => appState.retryInterviewDrafts()}>Retry unsaved answers</button>
			</p>
		{/if}
		{#if loadError}<p role="alert">Could not load questions: {loadError} <button type="button" onclick={() => retry++}>Retry loading</button></p>{/if}
		{#if loading && !page}
			<div class="loading-state">
				<div class="spinner"></div>
				<p>Loading questions...</p>
			</div>
		{:else if page}
			{#if appState.isMock}
				<!-- Mock-mode Progress & Flat List (preserved for mock UI specs) -->
				<div class="progress-card">
					<div class="progress-meta">
						<span class="progress-title">{displayPageTitle}</span>
						<span class="progress-fraction">
							{page.progress.done} of {page.progress.total} answered
						</span>
					</div>
					<div
						class="progress-bar-track"
						role="progressbar"
						aria-valuenow={page.progress.total ? Math.round((page.progress.done / page.progress.total) * 100) : 0}
						aria-label="Interview completion"
						aria-valuemin="0"
						aria-valuemax="100"
					>
						<div
							class="progress-bar-fill"
							style={`width: ${(page.progress.total ? (page.progress.done / page.progress.total) * 100 : 0)}%`}
						></div>
					</div>
				</div>

				<fieldset class="questions-list" disabled={fieldsetDisabled} aria-busy={loading || appState.interviewPending}>
					{#each page.questions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
					{#key appState.interviewRevision}
						{#each page.groups as group (group.group)}<RepeatGroupList {group} disabled={loading} />{/each}
					{/key}
				</fieldset>

				<div class="stepper-footer">
					{#if page.prev}
						<button type="button" class="btn btn-secondary" disabled={loading || appState.interviewPending} onclick={handlePrev}>
							← Previous
						</button>
					{:else}
						<div></div>
					{/if}

					<button type="button" class="btn btn-primary" disabled={loading || appState.interviewPending} onclick={handleNext}>
						{#if page.next}
							Continue to Next Step →
						{:else}
							Proceed to Review →
						{/if}
					</button>
				</div>
			{:else}
				<!-- Real-engine Guided Interview Experience -->
				<div class="progress-card">
					<div class="progress-meta">
						<span class="progress-title">{displayPageTitle}</span>
						<span class="progress-fraction">
							Section {stageStepInfo.step} of {stageStepInfo.total} · {stageStepInfo.label}
						</span>
					</div>
					<div
						class="progress-bar-track"
						role="progressbar"
						aria-valuenow={stageStepPercent}
						aria-label="Guided interview progress"
						aria-valuemin="0"
						aria-valuemax="100"
					>
						<div
							class="progress-bar-fill"
							style={`width: ${stageStepPercent}%`}
						></div>
					</div>
				</div>

				{#if appState.activeInterviewSection !== 'federal' || appState.activeGuidedStage === 'state'}
					<TopicHub
						stage="state"
						{page}
						{loading}
						{fieldsetDisabled}
						headerTitle={`${currentStateLabel} State Return`}
						headerSubtitle="Answer the core residency questions below, then choose any optional state credits or adjustments."
						onPrevStage={handleStatePrev}
						prevStageLabel={currentStateIdx > 0 ? `← Back to ${stateSections[currentStateIdx - 1].label}` : '← Back to Federal'}
						onNextStage={handleStateNext}
						nextStageLabel={nextStateLabel}
					/>
				{:else if appState.activeGuidedStage === 'personal'}
					<PersonalWizard
						{page}
						{loading}
						{fieldsetDisabled}
						onCompleteStage={() => appState.openGuidedStage('income', 'federal')}
					/>
				{:else if appState.activeGuidedStage === 'income'}
					<IncomeHub
						{page}
						{loading}
						{fieldsetDisabled}
						onPrevStage={() => appState.openGuidedStage('personal', 'federal')}
						onNextStage={() => appState.openGuidedStage('deductions', 'federal')}
					/>
				{:else if appState.activeGuidedStage === 'deductions'}
					<TopicHub
						stage="deductions"
						{page}
						{loading}
						{fieldsetDisabled}
						headerTitle="Deductions & Credits"
						headerSubtitle="We automatically choose between the Standard Deduction and Itemized Deductions to give you the bigger tax break."
						onPrevStage={() => appState.openGuidedStage('income', 'federal')}
						prevStageLabel="← Back to Wages & Income"
						onNextStage={() => appState.openGuidedStage('other', 'federal')}
						nextStageLabel="Continue to Other Taxes & Payments →"
					/>
				{:else}
					<TopicHub
						stage="other"
						{page}
						{loading}
						{fieldsetDisabled}
						headerTitle="Other Taxes & Payments"
						headerSubtitle="Review estimated tax payments, extensions, and foreign tax credits if any apply."
						onPrevStage={() => appState.openGuidedStage('deductions', 'federal')}
						prevStageLabel="← Back to Deductions & Credits"
						onNextStage={() =>
							stateSections.length > 0
								? selectStateSection(stateSections[0].id)
								: (appState.activeScreen = 'review')}
						nextStageLabel={stateSections.length > 0
							? `Continue to ${stateSections[0].label} Return →`
							: 'Proceed to Review & Audit →'}
					/>
				{/if}

				{#if appState.advancedDrawerOpen}
					<AdvancedFieldsDrawer {page} {loading} {fieldsetDisabled} />
				{/if}
			{/if}
		{/if}
	</main>
</div>

<style>
	.interview-layout {
		width: 100%;
		max-width: 1020px;
		margin: 0 auto;
		padding: var(--space-4) var(--space-5) var(--space-6);
	}

	.interview-layout.has-mock-sidebar {
		display: grid;
		grid-template-columns: 220px 1fr;
		max-width: 1180px;
		gap: var(--space-5);
	}

	@media (max-width: 768px) {
		.interview-layout,
		.interview-layout.has-mock-sidebar {
			display: block;
			padding: var(--space-4);
		}
	}

	.interview-sidebar {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.sidebar-title {
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--text-muted);
		padding: 0 var(--space-2);
	}

	.sections-nav {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.sec-nav-btn {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
		padding: var(--space-2) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-secondary);
		font-size: var(--text-sm);
		font-weight: 500;
		cursor: pointer;
		text-align: left;
		transition: all 0.15s ease;
	}

	.sec-nav-btn:hover {
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
	}

	.sec-nav-btn.active {
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
		border-color: var(--border-subtle);
	}

	.sec-dot {
		width: 8px;
		height: 8px;
		border-radius: 50%;
		background: var(--border-strong);
	}

	.sec-nav-btn.active .sec-dot {
		background: var(--primary);
	}

	.interview-main {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.progress-card {
		padding: 0 0 var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.progress-meta {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}

	.progress-title {
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.progress-fraction {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-muted);
	}

	.progress-bar-track {
		height: 4px;
		background: var(--border-subtle);
		border-radius: var(--radius-full);
		overflow: hidden;
	}

	.progress-bar-fill {
		height: 100%;
		background: var(--primary);
		border-radius: var(--radius-full);
		transition: width 0.3s ease;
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

	.loading-state {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		padding: var(--space-12);
		color: var(--text-muted);
	}

	.spinner {
		width: 32px;
		height: 32px;
		border: 3px solid var(--border-subtle);
		border-top-color: var(--primary);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
		margin-bottom: var(--space-3);
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	:global(.jump-highlight) {
		border-radius: var(--radius-md);
		outline: 2px solid var(--primary);
		outline-offset: 4px;
		background: var(--primary-subtle);
		transition: outline-color 0.25s ease, background 0.25s ease;
	}
	:global(.jump-highlight) {
		border-radius: var(--radius-md);
		animation: t4a-jump-pulse 1.8s ease-out;
	}

	@keyframes t4a-jump-pulse {
		0% {
			box-shadow: 0 0 0 3px var(--primary);
			background-color: var(--primary-subtle);
		}
		100% {
			box-shadow: 0 0 0 0 transparent;
			background-color: transparent;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		:global(.jump-highlight) {
			animation: none;
			outline: 2px solid var(--primary);
			outline-offset: 2px;
		}
	}
</style>
