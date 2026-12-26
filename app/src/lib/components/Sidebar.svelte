<script lang="ts">
	import Icon, { type IconName } from './Icon.svelte';
	import ProgressDot from './ProgressDot.svelte';
	import { appState, type DocumentsSectionId, type ScreenType } from '../engine/state.svelte';
	import { PERSONAL_STEPS, type GuidedStageId } from '../engine/guided';
	import { progressLabel, type ProgressStatus } from '../engine/progress';
	import { fileDisplayName } from '../util/crypto';
	import { APP_VERSION, formatDisplayVersion, isDevVersion } from '../util/version';

	let {
		mobileOpen = $bindable(false),
		appVersion = APP_VERSION
	}: { mobileOpen?: boolean; appVersion?: string } = $props();
	const displayVersion = $derived(formatDisplayVersion(appVersion));
	const showUpdateAvailable = $derived(
		Boolean(appState.updateCheck?.update_available) &&
			!isDevVersion(appVersion) &&
			!isDevVersion(appState.updateCheck?.current_version ?? '')
	);

	let saveMenuOpen = $state(false);
	let saveSplitEl: HTMLDivElement | null = $state(null);
	let interviewTreeExpanded = $state(true);
	let personalStepsExpanded = $state(false);
	let documentsTreeExpanded = $state(false);
	let lastScreen: ScreenType | null = null;
	const isCollapsed = $derived(appState.sidebarCollapsed && !mobileOpen);

	$effect(() => {
		const screen = appState.activeScreen;
		if (screen !== lastScreen) {
			lastScreen = screen;
			if (screen === 'interview') {
				interviewTreeExpanded = true;
			} else if (screen === 'documents') {
				documentsTreeExpanded = true;
			}
		}
	});

	interface NavTab {
		id: ScreenType;
		label: string;
		icon: IconName;
		badge?: number;
	}

	const STATE_INTERVIEW_SECTIONS: Record<string, { id: string; label: string }> = {
		ca: { id: 'california', label: 'California' },
		ny: { id: 'new_york', label: 'New York' }
	};

	const FEDERAL_STAGES: { id: Exclude<GuidedStageId, 'state'>; label: string }[] = [
		{ id: 'personal', label: 'Personal & Family' },
		{ id: 'income', label: 'Wages & Income' },
		{ id: 'deductions', label: 'Deductions & Credits' },
		{ id: 'other', label: 'Other Taxes' }
	];

	const DOCUMENTS_SECTIONS: { id: DocumentsSectionId; label: string; icon?: IconName }[] = [
		{ id: 'income', label: 'Income' },
		{ id: 'deductions', label: 'Deductions & Credits' },
		{ id: 'import', label: 'AI & File Imports', icon: 'sparkles' }
	];

	const navTabs = $derived<NavTab[]>([
		{ id: 'welcome', label: 'Start / Open', icon: 'home' },
		{ id: 'interview', label: 'Guided Interview', icon: 'interview' },
		{ id: 'documents', label: 'Tax Documents', icon: 'document' },
		{ id: 'forms', label: 'Forms View', icon: 'forms' },
		{
			id: 'review',
			label: 'Review & Audit',
			icon: 'review',
			badge: appState.diagnostics.length
		},
		{ id: 'export', label: 'Export PDF', icon: 'export' }
	]);

	const stateJurisdictions = $derived(
		appState.summary.jurisdictions.filter((j) => j.id !== 'us')
	);

	const stateSections = $derived(
		stateJurisdictions.map((j) => STATE_INTERVIEW_SECTIONS[j.id] ?? { id: j.id, label: j.label })
	);

	const jurisdictionSubtitle = $derived.by(() => {
		const states = stateJurisdictions.map((j) => j.id.toUpperCase());
		if (states.length === 0) return 'Federal';
		if (states.length === 1) return `US & ${states[0]}`;
		if (states.length === 2) return `US, ${states[0]} & ${states[1]}`;
		return `US + ${states.length} states`;
	});

	function stageStatus(stageId: Exclude<GuidedStageId, 'state'>): ProgressStatus {
		return appState.progress.stages[stageId] ?? 'todo';
	}

	function documentsCount(sectionId: DocumentsSectionId): number | null {
		if (sectionId === 'income') return appState.progress.documents.income;
		if (sectionId === 'deductions') return appState.progress.documents.deductions;
		return null;
	}

	function documentsStatus(sectionId: DocumentsSectionId): ProgressStatus {
		if (sectionId === 'income') return appState.progress.documentStatuses.income;
		if (sectionId === 'deductions') return appState.progress.documentStatuses.deductions;
		return 'todo';
	}

	function selectStateSection(sectionId: string) {
		appState.activeScreen = 'interview';
		appState.activeInterviewSection = sectionId;
		appState.activeGuidedStage = 'state';
		appState.activeTopic = null;
		mobileOpen = false;
	}

	function selectScreen(screen: ScreenType) {
		appState.activeScreen = screen;
		if (screen === 'interview') {
			interviewTreeExpanded = true;
		} else if (screen === 'documents') {
			documentsTreeExpanded = true;
		}
		mobileOpen = false;
	}

	function selectFederalStage(stageId: Exclude<GuidedStageId, 'state'>) {
		appState.openGuidedStage(stageId, 'federal');
		mobileOpen = false;
	}

	function selectPersonalStep(stepIndex: number) {
		appState.activeScreen = 'interview';
		appState.activeInterviewSection = 'federal';
		appState.activeGuidedStage = 'personal';
		appState.activePersonalStep = stepIndex;
		appState.activeTopic = null;
		mobileOpen = false;
	}

	function selectDocumentsSection(sectionId: DocumentsSectionId) {
		appState.openDocumentsSection(sectionId);
		mobileOpen = false;
	}

	function handleWindowKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			if (saveMenuOpen) {
				saveMenuOpen = false;
			}
			if (mobileOpen) {
				mobileOpen = false;
			}
		}
	}

	function handleWindowClick(e: MouseEvent) {
		if (!saveMenuOpen) return;
		const target = e.target;
		if (saveSplitEl && target instanceof Node && !saveSplitEl.contains(target)) {
			saveMenuOpen = false;
		}
	}
</script>

<svelte:window onkeydown={handleWindowKeyDown} onclick={handleWindowClick} />

{#if mobileOpen}
	<div class="sidebar-backdrop" onclick={() => (mobileOpen = false)} aria-hidden="true"></div>
{/if}

<aside
	class="app-sidebar"
	class:collapsed={isCollapsed}
	class:mobile-open={mobileOpen}
	aria-label="Primary Workspace Sidebar"
>
	<!-- Brand Header -->
	<div class="sidebar-header">
		<button
			type="button"
			class="brand-btn"
			onclick={() => selectScreen('welcome')}
			aria-label={isCollapsed ? 'Tax Return 4 All home' : undefined}
		>
			<div class="brand-logo" aria-hidden="true">
				<svg width="32" height="32" viewBox="0 0 64 64" aria-hidden="true" focusable="false">
					<defs>
						<linearGradient id="t4a-brand-bg" x1="8" y1="2" x2="56" y2="62" gradientUnits="userSpaceOnUse">
							<stop offset="0%" stop-color="#0284c7" />
							<stop offset="55%" stop-color="#0369a1" />
							<stop offset="100%" stop-color="#0c4a6e" />
						</linearGradient>
						<linearGradient id="t4a-brand-seal" x1="35" y1="35" x2="55" y2="55" gradientUnits="userSpaceOnUse">
							<stop offset="0%" stop-color="#10b981" />
							<stop offset="100%" stop-color="#059669" />
						</linearGradient>
					</defs>
					<rect x="2" y="2" width="60" height="60" rx="14" fill="url(#t4a-brand-bg)" />
					<path d="M 16 10 L 36 10 L 45 19 L 45 49 Q 45 52 42 52 L 16 52 Q 13 52 13 49 L 13 13 Q 13 10 16 10 Z" fill="#ffffff" />
					<path d="M 36 10 L 36 17 Q 36 19 38 19 L 45 19 Z" fill="#bae6fd" />
					<rect x="18" y="16" width="14" height="4" rx="2" fill="#0284c7" />
					<rect x="18" y="25" width="21" height="4" rx="2" fill="#64748b" />
					<rect x="18" y="34" width="15" height="4" rx="2" fill="#94a3b8" />
					<circle cx="45" cy="45" r="15.5" fill="#ffffff" />
					<circle cx="45" cy="45" r="13.5" fill="url(#t4a-brand-seal)" />
					<path d="M 38.5 45 L 43 49.5 L 52 40.5" fill="none" stroke="#ffffff" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round" />
				</svg>
			</div>
			{#if !isCollapsed}
				<div class="brand-text">
					<span class="brand-name">Tax Return 4 All</span>
					<span class="brand-year">
						{#if appState.hasReturn || appState.isMock}
							TY{appState.taxYear} · {jurisdictionSubtitle}
						{:else}
							No return open
						{/if}
					</span>
				</div>
			{/if}
		</button>

		<button
			type="button"
			class="collapse-btn"
			onclick={() => (appState.sidebarCollapsed = !appState.sidebarCollapsed)}
			title={appState.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
			aria-label={appState.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
		>
			<Icon name="panelLeft" size={16} />
		</button>

		<button
			type="button"
			class="mobile-close-btn"
			onclick={() => (mobileOpen = false)}
			aria-label="Close navigation menu"
			title="Close menu"
		>
			<Icon name="close" size={18} />
		</button>
	</div>

	<!-- Primary Screen Navigation -->
	<div class="sidebar-scroll">
		<nav class="primary-nav" aria-label="Main Navigation">
			<div class="nav-list">
				{#each navTabs as tab (tab.id)}
					{@const canExpandInterview =
						tab.id === 'interview' && !appState.isMock && appState.hasReturn && !isCollapsed}
					{@const canExpandDocuments =
						tab.id === 'documents' && (appState.hasReturn || appState.isMock) && !isCollapsed}
					<div class="nav-group">
						<div class="nav-row">
							<button
								type="button"
								class="nav-tab"
								class:active={appState.activeScreen === tab.id}
								aria-current={appState.activeScreen === tab.id ? 'page' : undefined}
								disabled={!appState.isMock && !appState.hasReturn && tab.id !== 'welcome'}
								title={isCollapsed ? tab.label : undefined}
								onclick={() => selectScreen(tab.id)}
							>
								<span class="nav-icon" aria-hidden="true">
									<Icon name={tab.icon} size={17} />
								</span>
								{#if !isCollapsed}
									<span class="nav-label">{tab.label}</span>
									{#if tab.badge && tab.badge > 0}
										<span class="tab-badge tabular-nums" aria-hidden="true">{tab.badge}</span>
										<span class="sr-only"> ({tab.badge} {tab.badge === 1 ? 'issue' : 'issues'})</span>
									{/if}
								{:else if tab.badge && tab.badge > 0}
									<span class="tab-dot-badge" aria-hidden="true"></span>
									<span class="sr-only"> ({tab.badge} {tab.badge === 1 ? 'issue' : 'issues'})</span>
								{/if}
							</button>

							{#if canExpandInterview}
								<button
									type="button"
									class="nav-expand-btn"
									aria-expanded={interviewTreeExpanded}
									aria-label={interviewTreeExpanded
										? 'Collapse Guided Interview sections'
										: 'Expand Guided Interview sections'}
									title={interviewTreeExpanded ? 'Collapse sections' : 'Expand sections'}
									onclick={() => (interviewTreeExpanded = !interviewTreeExpanded)}
								>
									<Icon name={interviewTreeExpanded ? 'chevronDown' : 'chevronRight'} size={14} />
								</button>
							{:else if canExpandDocuments}
								<button
									type="button"
									class="nav-expand-btn"
									aria-expanded={documentsTreeExpanded}
									aria-label={documentsTreeExpanded
										? 'Collapse Tax Documents sections'
										: 'Expand Tax Documents sections'}
									title={documentsTreeExpanded ? 'Collapse sections' : 'Expand sections'}
									onclick={() => (documentsTreeExpanded = !documentsTreeExpanded)}
								>
									<Icon name={documentsTreeExpanded ? 'chevronDown' : 'chevronRight'} size={14} />
								</button>
							{/if}
						</div>

						<!-- Foldable Guided Interview Sub-Tree -->
						{#if canExpandInterview && interviewTreeExpanded}
							<div class="interview-sidebar nav-tree" aria-label="Interview Sections">
								<div class="sidebar-section-label">Federal Return</div>
								<nav class="sections-nav" aria-label="Federal Interview Stages">
									{#each FEDERAL_STAGES as stage (stage.id)}
										{#if stage.id === 'personal'}
											<div class="tree-row">
												<button
													type="button"
													class="sec-nav-btn tree-main-btn"
													disabled={appState.interviewPending}
													class:active={appState.activeScreen === 'interview' &&
														appState.activeInterviewSection === 'federal' &&
														appState.activeGuidedStage === 'personal'}
													title={progressLabel(stageStatus('personal'))}
													onclick={() => selectFederalStage(stage.id)}
												>
													<ProgressDot status={stageStatus('personal')} />
													<span class="sec-label">{stage.label}</span>
												</button>
												<button
													type="button"
													class="sub-expand-btn"
													aria-expanded={personalStepsExpanded}
													aria-label={personalStepsExpanded
														? 'Collapse Personal & Family steps'
														: 'Expand Personal & Family steps'}
													title={personalStepsExpanded ? 'Collapse steps' : 'Expand steps'}
													onclick={() => (personalStepsExpanded = !personalStepsExpanded)}
												>
													<Icon
														name={personalStepsExpanded ? 'chevronDown' : 'chevronRight'}
														size={13}
													/>
												</button>
											</div>
											{#if personalStepsExpanded}
												<div class="sub-steps-nav" aria-label="Personal & Family Steps">
													{#each PERSONAL_STEPS as step (step.id)}
														<button
															type="button"
															class="sub-step-btn"
															disabled={appState.interviewPending}
															class:active={appState.activeScreen === 'interview' &&
																appState.activeInterviewSection === 'federal' &&
																appState.activeGuidedStage === 'personal' &&
																appState.activePersonalStep === step.index}
															title={progressLabel(
																appState.progress.personalSteps[step.index] ?? 'todo'
															)}
															onclick={() => selectPersonalStep(step.index)}
														>
															<ProgressDot status={appState.progress.personalSteps[step.index] ?? 'todo'} />
															<span class="sec-label">{step.label}</span>
														</button>
													{/each}
												</div>
											{/if}
										{:else}
											<button
												type="button"
												class="sec-nav-btn"
												disabled={appState.interviewPending}
												class:active={appState.activeScreen === 'interview' &&
													appState.activeInterviewSection === 'federal' &&
													appState.activeGuidedStage === stage.id}
												title={progressLabel(stageStatus(stage.id))}
												onclick={() => selectFederalStage(stage.id)}
											>
												<ProgressDot status={stageStatus(stage.id)} />
												<span class="sec-label">{stage.label}</span>
											</button>
										{/if}
									{/each}
								</nav>

								{#if stateSections.length > 0}
									<div class="sidebar-section-label sidebar-group-gap">State Returns</div>
									<nav class="sections-nav" aria-label="State Interview Sections">
										{#each stateSections as sec (sec.id)}
											<button
												type="button"
												class="sec-nav-btn"
												disabled={appState.interviewPending}
												class:active={appState.activeScreen === 'interview' &&
													appState.activeInterviewSection === sec.id}
												title={progressLabel(appState.progress.states[sec.id] ?? 'todo')}
												onclick={() => selectStateSection(sec.id)}
											>
												<ProgressDot status={appState.progress.states[sec.id] ?? 'todo'} />
												<span class="sec-label">{sec.label}</span>
											</button>
										{/each}
									</nav>
								{/if}
							</div>
						{/if}

						<!-- Foldable Tax Documents Sub-Tree -->
						{#if canExpandDocuments && documentsTreeExpanded}
							<div class="documents-sidebar nav-tree" aria-label="Tax Documents Sections">
								<nav class="sections-nav" aria-label="Tax Documents Categories">
									{#each DOCUMENTS_SECTIONS as sec (sec.id)}
										{@const docCount = documentsCount(sec.id)}
										{@const docStatus = documentsStatus(sec.id)}
										<button
											type="button"
											class="sec-nav-btn"
											class:active={appState.activeScreen === 'documents' &&
												appState.activeDocumentsSection === sec.id}
											title={docCount === null
												? undefined
												: `${docCount} ${docCount === 1 ? 'document' : 'documents'} added · ${progressLabel(docStatus)}`}
											onclick={() => selectDocumentsSection(sec.id)}
										>
											{#if sec.icon}
												<Icon name={sec.icon} size={14} />
											{:else if docCount !== null}
												<ProgressDot status={docStatus} />
											{/if}
											<span class="sec-label">{sec.label}</span>
											{#if docCount}
												<span class="doc-count tabular-nums" aria-hidden="true">{docCount}</span>
											{/if}
										</button>
									{/each}
								</nav>
							</div>
						{/if}
					</div>
				{/each}
			</div>
		</nav>
	</div>

	<!-- Pinned Footer: Local Status, Save Return, Theme -->
	<div class="sidebar-footer">
		{#if !isCollapsed}
			<div class="status-row">
				<div class="local-pill" title="All calculations run locally on your machine">
					<Icon name="lock" size={12} />
					<span>Local-only</span>
				</div>
				<div class="autosave-indicator" aria-live="polite">
					{#if appState.autosaveStatus === 'saving'}
						<span class="status-dot saving" aria-hidden="true"></span>
						<span>Saving…</span>
					{:else if appState.autosaveStatus === 'saved'}
						<span class="status-dot saved" aria-hidden="true"><Icon name="check" size={12} /></span>
						<span>
							Saved{#if appState.lastAutoSaveAt && appState.lastAutoSaveSavedFile} · {new Date(appState.lastAutoSaveAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}{/if}
						</span>
					{:else if appState.autosaveStatus === 'unsaved' && (appState.hasReturn || appState.isMock)}
						<span class="status-dot unsaved" aria-hidden="true"></span>
						<span>
							Unsaved{#if appState.lastAutoSaveAt && !appState.currentSavePath} · Draft {new Date(appState.lastAutoSaveAt).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}{/if}
						</span>
					{:else if appState.autosaveStatus === 'error'}
						<span class="status-dot error" aria-hidden="true"><Icon name="error" size={12} /></span>
						<span>Save failed</span>
					{/if}
				</div>
			</div>
		{/if}

		{#if !isCollapsed && !appState.isMock && appState.currentSavePath}
			<div class="active-file-row" title={appState.currentSavePath}>
				<Icon name={appState.currentSavePassphrase ? 'lock' : 'document'} size={11} />
				<span class="active-file-name">{fileDisplayName(appState.currentSavePath)}</span>
			</div>
		{/if}

		<div class="footer-actions">
			{#if !appState.isMock}
				{#if isCollapsed}
					<button
						type="button"
						class="footer-btn save-btn"
						disabled={!appState.hasReturn || appState.autosaveStatus === 'saving'}
						title={appState.currentSavePath
							? `Save to ${appState.currentSavePath}`
							: 'Save encrypted .t4a return'}
						aria-label="Save return"
						onclick={() => {
							mobileOpen = false;
							void appState.saveCurrentOrPrompt();
						}}
					>
						<Icon name="save" size={15} />
					</button>
				{:else}
					<div class="save-split" bind:this={saveSplitEl}>
						<button
							type="button"
							class="footer-btn save-btn save-main-btn"
							disabled={!appState.hasReturn || appState.autosaveStatus === 'saving'}
							title={appState.currentSavePath
								? `Save to ${appState.currentSavePath}`
								: 'Save encrypted .t4a return'}
							aria-label="Save return"
							onclick={() => {
								saveMenuOpen = false;
								mobileOpen = false;
								void appState.saveCurrentOrPrompt();
							}}
						>
							<Icon name="save" size={15} />
							<span>Save return</span>
						</button>
						<button
							type="button"
							class="footer-btn save-menu-btn"
							disabled={!appState.hasReturn || appState.autosaveStatus === 'saving'}
							title="Save options"
							aria-label="Save options"
							aria-haspopup="menu"
							aria-expanded={saveMenuOpen}
							onclick={() => (saveMenuOpen = !saveMenuOpen)}
						>
							<Icon name="chevronDown" size={14} />
						</button>
						{#if saveMenuOpen}
							<div class="save-dropdown" role="menu" aria-label="Save options">
								{#if appState.currentSavePath}
									<button
										type="button"
										role="menuitem"
										class="save-dropdown-item"
										onclick={() => {
											saveMenuOpen = false;
											mobileOpen = false;
											void appState.saveCurrentOrPrompt();
										}}
									>
										<span class="save-item-label">Save</span>
										<span class="save-item-sub" title={appState.currentSavePath}>
											{fileDisplayName(appState.currentSavePath)}
										</span>
									</button>
								{/if}
								<button
									type="button"
									role="menuitem"
									class="save-dropdown-item"
									onclick={() => {
										saveMenuOpen = false;
										mobileOpen = false;
										appState.openSaveAsDialog();
									}}
								>
									<span class="save-item-label">Save as…</span>
									<span class="save-item-sub">Choose file or passphrase</span>
								</button>
								{#if appState.engine.listHistorySnapshots}
									<button
										type="button"
										role="menuitem"
										class="save-dropdown-item save-dropdown-divider"
										onclick={() => {
											saveMenuOpen = false;
											mobileOpen = false;
											appState.openHistoryDialog();
										}}
									>
										<span class="save-item-row">
											<Icon name="history" size={13} />
											<span class="save-item-label">Version history…</span>
										</span>
										<span class="save-item-sub">
											{appState.autoSaveEnabled
												? `Auto-save on · ${appState.historyMaxAgeDays}d / ${appState.historyMaxSnapshots}`
												: 'Auto-save off'}
										</span>
									</button>
								{/if}
							</div>
						{/if}
					</div>
				{/if}
			{/if}

			<button
				type="button"
				class="footer-btn theme-btn"
				onclick={() => appState.toggleTheme()}
				title={`Switch to ${appState.theme === 'light' ? 'dark' : 'light'} theme`}
				aria-label="Toggle theme"
			>
				{#if appState.theme === 'light'}
					<Icon name="moon" size={15} />
				{:else}
					<Icon name="sun" size={15} />
				{/if}
				{#if !isCollapsed && appState.isMock}
					<span>{appState.theme === 'light' ? 'Dark mode' : 'Light mode'}</span>
				{/if}
			</button>
		</div>

		<div class="version-row" class:collapsed={isCollapsed}>
			<span
				class="app-version tabular-nums"
				data-testid="app-version"
				title={`Tax Return 4 All v${displayVersion.full}`}
			>
				v{isCollapsed ? displayVersion.short : displayVersion.full}
			</span>
			{#if !isCollapsed}
				{#if showUpdateAvailable && appState.updateCheck}
					<button
						type="button"
						class="update-available-btn"
						data-testid="update-available-btn"
						aria-haspopup="dialog"
						title={`Update to v${appState.updateCheck.latest_version} available`}
						onclick={() => {
							mobileOpen = false;
							appState.openUpdateDialog();
						}}
					>
						<Icon name="refresh" size={11} />
						<span>Update v{appState.updateCheck.latest_version}</span>
					</button>
				{:else}
					<button
						type="button"
						class="update-check-btn"
						aria-haspopup="dialog"
						aria-label="Check for updates"
						title="Check for updates"
						onclick={() => {
							mobileOpen = false;
							appState.openUpdateDialog();
						}}
					>
						<Icon name="refresh" size={13} />
					</button>
				{/if}
			{/if}
		</div>
	</div>
</aside>

<style>
	.app-sidebar {
		width: var(--sidebar-width);
		flex-shrink: 0;
		background: var(--bg-sidebar);
		border-right: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		height: 100vh;
		position: sticky;
		top: 0;
		z-index: 25;
		transition: width 0.18s ease;
	}

	.app-sidebar.collapsed {
		width: var(--sidebar-collapsed-width);
	}

	.sidebar-header {
		height: var(--topbar-height);
		padding: 0 var(--space-3);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		border-bottom: 1px solid var(--border-subtle);
		flex-shrink: 0;
	}

	.app-sidebar.collapsed .sidebar-header {
		justify-content: center;
		padding: 0 var(--space-2);
	}

	.brand-btn {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
		background: transparent;
		border: none;
		cursor: pointer;
		padding: 2px;
		text-align: left;
		min-width: 0;
		min-height: 36px;
		border-radius: var(--radius-md);
	}

	.app-sidebar.collapsed .brand-btn {
		display: none;
	}

	.brand-logo {
		width: 32px;
		height: 32px;
		flex-shrink: 0;
		border-radius: var(--radius-md);
		overflow: hidden;
		display: flex;
		align-items: center;
		justify-content: center;
		box-shadow: var(--shadow-xs);
	}

	.brand-text {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.brand-name {
		font-weight: 700;
		font-size: 0.875rem;
		color: var(--text-primary);
		letter-spacing: -0.02em;
		line-height: 1.2;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.brand-year {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-muted);
		letter-spacing: 0.03em;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.collapse-btn {
		width: 32px;
		height: 32px;
		min-width: 32px;
		min-height: 32px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		background: transparent;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		cursor: pointer;
		transition: all 0.15s ease;
	}

	.collapse-btn:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.sidebar-scroll {
		flex: 1;
		overflow-y: auto;
		padding: var(--space-3) var(--space-2-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.nav-list {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.nav-group {
		display: flex;
		flex-direction: column;
	}

	.nav-row {
		display: flex;
		align-items: center;
		gap: 2px;
	}

	.nav-tab {
		position: relative;
		flex: 1;
		min-width: 0;
		width: 100%;
		min-height: 38px;
		padding: var(--space-2) var(--space-2-5);
		background: transparent;
		border: 1px solid transparent;
		border-radius: var(--radius-md);
		color: var(--text-secondary);
		font-size: var(--text-sm);
		font-weight: 500;
		cursor: pointer;
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
		text-align: left;
		transition: background 0.14s ease, color 0.14s ease, border-color 0.14s ease;
	}

	.nav-expand-btn,
	.sub-expand-btn {
		flex-shrink: 0;
		width: 28px;
		height: 28px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
		transition: background 0.14s ease, color 0.14s ease;
	}

	.nav-expand-btn:hover,
	.sub-expand-btn:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.app-sidebar.collapsed .nav-tab {
		justify-content: center;
		padding: var(--space-2);
	}

	.nav-tab:hover:not(:disabled) {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.nav-tab:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}

	.nav-tab.active {
		background: var(--bg-surface);
		color: var(--text-primary);
		border-color: var(--border-subtle);
		font-weight: 600;
		box-shadow: var(--shadow-xs);
	}

	.nav-tab.active .nav-icon {
		color: var(--primary);
	}

	.nav-icon {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.nav-label {
		flex: 1;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.tab-badge {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--error-bg);
		color: var(--error);
		border: 1px solid var(--error-border);
	}

	.tab-dot-badge {
		position: absolute;
		top: 6px;
		right: 6px;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--error);
	}

	/* Nested Interview & Documents Trees */
	.interview-sidebar,
	.documents-sidebar {
		display: flex;
		flex-direction: column;
		padding: var(--space-1-5) 0 var(--space-2) var(--space-2-5);
		margin: 2px 0 var(--space-1) var(--space-3);
		border-left: 1px solid var(--border-subtle);
	}

	.sidebar-section-label {
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.07em;
		color: var(--text-muted);
		padding: 0 var(--space-2);
		margin-bottom: var(--space-1);
	}

	.sidebar-group-gap {
		margin-top: var(--space-3);
	}

	.sections-nav {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.tree-row {
		display: flex;
		align-items: center;
		gap: 2px;
	}

	.tree-main-btn {
		flex: 1;
		min-width: 0;
	}

	.sub-steps-nav {
		display: flex;
		flex-direction: column;
		gap: 1px;
		margin: 2px 0 var(--space-1) var(--space-3);
		padding-left: var(--space-2);
		border-left: 1px solid var(--border-subtle);
	}

	.sub-step-btn {
		gap: var(--space-2);
		display: flex;
		align-items: center;
		width: 100%;
		min-height: 28px;
		padding: 4px var(--space-2);
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-secondary);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		font-weight: 500;
		text-align: left;
		cursor: pointer;
		transition: all 0.14s ease;
	}

	.sub-step-btn:hover:not(:disabled) {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.sub-step-btn:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.sub-step-btn.active {
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
	}

	.sec-nav-btn {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: 7px var(--space-2-5);
		min-height: 34px;
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-secondary);
		border-radius: var(--radius-sm);
		font-size: 0.825rem;
		font-weight: 500;
		text-align: left;
		cursor: pointer;
		transition: all 0.14s ease;
		width: 100%;
	}

	.sec-nav-btn:hover:not(:disabled) {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.sec-nav-btn:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.sec-nav-btn.active {
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
	}

	.sec-label {
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.doc-count {
		margin-left: auto;
		min-width: 18px;
		padding: 0 6px;
		border-radius: var(--radius-full);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		color: var(--refund);
		font-size: var(--text-2xs);
		font-weight: 700;
		line-height: 16px;
		text-align: center;
	}

	/* Sidebar Footer */
	.sidebar-footer {
		padding: var(--space-3);
		border-top: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.status-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.local-pill {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-weight: 600;
		color: var(--text-secondary);
	}

	.autosave-indicator {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-weight: 500;
	}

	.status-dot.saved {
		color: var(--refund);
		display: inline-flex;
	}

	.status-dot.unsaved {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--border-strong);
	}

	.status-dot.saving {
		width: 6px;
		height: 6px;
		border-radius: 50%;
		background: var(--owed);
		animation: pulse 1s infinite alternate;
	}

	.status-dot.error {
		color: var(--error);
		display: inline-flex;
	}

	@keyframes pulse {
		from { opacity: 0.35; }
		to { opacity: 1; }
	}

	.footer-actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.app-sidebar.collapsed .footer-actions {
		flex-direction: column;
	}

	.footer-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-1-5);
		min-height: 36px;
		padding: 0 var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: all 0.14s ease;
	}

	.save-btn {
		flex: 1;
	}

	.active-file-row {
		display: flex;
		align-items: center;
		gap: 5px;
		font-size: var(--text-2xs);
		color: var(--text-muted);
		min-width: 0;
	}

	.active-file-name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.save-split {
		position: relative;
		display: flex;
		flex: 1;
		min-width: 0;
	}

	.save-main-btn {
		flex: 1;
		min-width: 0;
		border-top-right-radius: 0;
		border-bottom-right-radius: 0;
	}

	.save-menu-btn {
		flex: 0 0 auto;
		padding: 0 var(--space-2);
		border-top-left-radius: 0;
		border-bottom-left-radius: 0;
		margin-left: -1px;
	}

	.save-main-btn:hover:not(:disabled),
	.save-main-btn:focus-visible,
	.save-menu-btn:hover:not(:disabled),
	.save-menu-btn:focus-visible {
		position: relative;
		z-index: 1;
	}

	.save-dropdown {
		position: absolute;
		bottom: calc(100% + 6px);
		left: 0;
		right: 0;
		min-width: 196px;
		z-index: 40;
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-lg);
		padding: var(--space-1);
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.save-dropdown-item {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: 2px;
		width: 100%;
		padding: var(--space-1-5) var(--space-2-5);
		border: none;
		border-radius: var(--radius-sm);
		background: transparent;
		text-align: left;
		cursor: pointer;
	}

	.save-dropdown-item:hover,
	.save-dropdown-item:focus-visible {
		background: var(--bg-hover);
	}

	.save-dropdown-divider {
		border-top: 1px solid var(--border-subtle);
		margin-top: 2px;
		padding-top: var(--space-2);
	}

	.save-item-row {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		color: var(--text-primary);
	}

	.save-item-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.save-item-sub {
		font-size: var(--text-2xs);
		color: var(--text-muted);
		max-width: 100%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.app-sidebar.collapsed .footer-btn {
		width: 40px;
		padding: 0;
	}

	.footer-btn:hover:not(:disabled) {
		border-color: var(--border-strong);
		box-shadow: var(--shadow-xs);
	}

	.footer-btn:disabled {
		opacity: 0.45;
		cursor: not-allowed;
	}

	.theme-btn {
		padding: 0 var(--space-2-5);
		color: var(--text-secondary);
	}

	.version-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 6px;
		min-width: 0;
		padding-top: 2px;
	}

	.version-row.collapsed {
		justify-content: center;
	}

	.update-check-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 22px;
		height: 22px;
		padding: 0;
		flex-shrink: 0;
		border: 1px solid transparent;
		border-radius: var(--radius-sm, 6px);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.update-check-btn:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.update-available-btn {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 2px 7px;
		flex-shrink: 0;
		font-size: 11px;
		font-weight: 600;
		line-height: 1.25;
		border: 1px solid var(--primary);
		border-radius: 999px;
		background: var(--primary-subtle);
		color: var(--primary);
		cursor: pointer;
		white-space: nowrap;
	}

	.update-available-btn:hover {
		background: var(--primary);
		color: #ffffff;
	}

	.app-version {
		font-size: var(--text-2xs);
		font-family: var(--font-mono, ui-monospace, SFMono-Regular, Menlo, Consolas, monospace);
		color: var(--text-muted);
		line-height: 1.2;
		user-select: text;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		max-width: 100%;
	}

	.sidebar-backdrop,
	.mobile-close-btn {
		display: none;
	}

	@media (min-width: 769px) and (max-width: 900px) {
		.app-sidebar {
			width: 100%;
			height: auto;
			position: static;
			border-right: none;
			border-bottom: 1px solid var(--border-subtle);
		}
		.app-sidebar.collapsed {
			width: 100%;
		}
		.collapse-btn {
			display: none;
		}
		.nav-list {
			flex-direction: row;
			overflow-x: auto;
		}
		.nav-tab {
			width: auto;
			flex-shrink: 0;
		}
		.nav-expand-btn,
		.nav-tree {
			display: none;
		}
	}

	@media (max-width: 768px) {
		.sidebar-backdrop {
			display: block;
			position: fixed;
			inset: 0;
			background: rgb(15 23 42 / 0.45);
			z-index: 55;
		}

		.app-sidebar {
			display: none;
		}

		.app-sidebar.mobile-open {
			display: flex;
			flex-direction: column;
			position: fixed;
			top: 0;
			left: 0;
			bottom: 0;
			width: min(84vw, 300px);
			height: 100dvh;
			max-height: 100dvh;
			z-index: 60;
			border-right: 1px solid var(--border-subtle);
			border-bottom: none;
			box-shadow: var(--shadow-xl);
		}

		.collapse-btn {
			display: none;
		}

		.mobile-close-btn {
			display: inline-flex;
			align-items: center;
			justify-content: center;
			min-width: 44px;
			min-height: 44px;
			background: transparent;
			border: 1px solid transparent;
			border-radius: var(--radius-md);
			color: var(--text-muted);
			cursor: pointer;
		}

		.mobile-close-btn:hover {
			background: var(--bg-hover);
			color: var(--text-primary);
		}

		.nav-list {
			flex-direction: column;
		}

		.nav-tab,
		.nav-expand-btn,
		.sub-expand-btn,
		.sec-nav-btn,
		.sub-step-btn,
		.footer-btn {
			min-height: 44px;
		}

		.nav-expand-btn,
		.sub-expand-btn {
			min-width: 44px;
		}

		.save-menu-btn {
			min-width: 44px;
		}
	}
</style>
