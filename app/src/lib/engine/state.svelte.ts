import { MockEngine } from './mock';
import { TauriEngine } from './tauri';
import { APP_VERSION } from '../util/version';
import {
	GUIDED_TOPICS,
	PERSONAL_STEPS,
	normalizeInterviewPage,
	resolveFactTarget,
	type GuidedStageId
} from './guided';
import type { EngineClient } from './client';
import {
	COMPLETED_SECTION_KEYS,
	computeReturnProgress,
	documentCategory,
	resolveDiagnosticRoute,
	stateInterviewSectionId,
	topicSkipKey,
	type CompletedSectionKey,
	type ReturnProgress
} from './progress';
import type {
	AutoSaveSettingsUpdate,
	AutoSaveSettingsUpdateResult,
	CarryoverHistory,
	HistorySnapshotMeta,
	InterviewPage,
	RestoredHistoryResult,
	Summary,
	Delta,
	Diagnostic,
	LineId,
	FactId,
	FactValue,
	Import1099bResult,
	ImportPriorReturnResult,
	PdfDocumentPreviewResult,
	ResumeState,
	ReturnHandle,
	TaxDocument,
	UpdateCheckResult,
	UpdateInstallProgress,
	YearOverYearComparison
} from './types';
import { inferLegacyResumeState } from './guided';

export type ScreenType = 'welcome' | 'interview' | 'documents' | 'forms' | 'review' | 'export';
export type DocumentsSectionId = 'income' | 'deductions' | 'import';

export class TaxAppState {
	public interviewPending = $state(false);
	public interviewRevision = $state(0);
	public interviewDrafts: Record<string, FactValue | null> = $state({});
	public selectedInstances: Record<string, number> = $state({});
	public interviewFocusGroup: string | null = $state(null);

	public async changeGroup(group: string, index?: number) {
		if (this.interviewPending) return false;
		if (Object.keys(this.interviewDrafts).length) {
			this.error = 'Retry the unsaved answers before changing the list.';
			return false;
		}
		this.interviewPending = true;
		this.error = '';
		try {
			const result = index === undefined
				? await this.engine.addGroupInstance({ group })
				: await this.engine.removeGroupInstance({ group, index });
			if (group.startsWith('us.schc')) {
				this.clearSectionCompleted('stage:income');
				if (index === undefined) this.clearTopicSkipped(this.isMock ? 'income' : 'federal', 'self_employment');
			} else if (group.startsWith('us.rental.property')) {
				this.clearSectionCompleted('stage:income');
				if (index === undefined) this.clearTopicSkipped(this.isMock ? 'income' : 'federal', 'rental');
			} else if (group.startsWith('us.edu.student')) {
				this.clearSectionCompleted('stage:deductions');
				if (index === undefined) this.clearTopicSkipped(this.isMock ? 'deductions' : 'federal', 'education');
			}
			// Later indexes move after removal. Reset selection and component state for
			// the entire tree, including nested vehicle lists.
			this.selectedInstances = index === undefined ? { ...this.selectedInstances, [group]: result.index } : {};
			this.interviewRevision += 1;
			this.interviewFocusGroup = group;
			this.applyDelta(result.delta);
			if (group === 'us.rental.property') {
				await this.refreshCarryoverHistory();
			}
			this.canUndo = false;
			await this.refreshYoyComparison();
			return true;
		} catch (err) {
			this.error = errorMessage(err);
			return false;
		} finally {
			this.interviewPending = false;
		}
	}
	public engine: EngineClient = $state(new MockEngine());
	public summary: Summary = $state.raw({ jurisdictions: [] });
	public lastDelta: Delta | null = $state.raw(null);
	public deltaCounter = $state(0);
	private _activeScreen: ScreenType = $state('welcome');
	public get activeScreen(): ScreenType {
		return this._activeScreen;
	}
	public set activeScreen(value: ScreenType) {
		if (value !== 'forms' && this.explainLineId) {
			this.closeExplain();
		}
		this._activeScreen = value;
	}
	public activeInterviewSection: string = $state('personal');
	public activeDocumentsSection: DocumentsSectionId = $state('income');
	public activeForm: string = $state('us.f1040');
	public explainLineId: LineId | null = $state(null);
	public explainHistory: LineId[] = $state([]);
	public autosaveStatus: 'saved' | 'saving' | 'error' | 'unsaved' = $state('unsaved');
	public theme: 'light' | 'dark' = $state('light');
	public commandPaletteOpen = $state(false);
	public diagnostics: Diagnostic[] = $state.raw([]);
	public isMock = $state(true);
	public canUndo = $state(false);
	public error = $state('');
	public hasReturn = $state(false);
	public taxYear = $state(2025);
	public currentSavePath: string | null = $state(null);
	public currentSavePassphrase: string | undefined = $state(undefined);
	public saveDialogOpen = $state(false);
	public closePromptOpen = $state(false);
	public closeAfterSave = $state(false);
	public autoSaveEnabled = $state(true);
	public autoSaveIntervalSecs = $state(15);
	public historyMaxAgeDays = $state(14);
	public historyMaxSnapshots = $state(50);
	public lastAutoSaveAt: number | null = $state(null);
	public lastAutoSaveSavedFile = $state(false);
	public historyDialogOpen = $state(false);
	public historySnapshots: HistorySnapshotMeta[] = $state([]);
	public updateDialogOpen = $state(false);
	public autoCheckUpdates = $state(true);
	public updateCheck: UpdateCheckResult | null = $state(null);
	public updateChecking = $state(false);
	public updateInstalling = $state(false);
	public updateProgress: UpdateInstallProgress | null = $state(null);
	public updateError = $state('');
	private autoSaveTimer: ReturnType<typeof setTimeout> | null = null;
	private autoSaveInFlight: Promise<boolean> | null = null;
	public activeGuidedStage: GuidedStageId = $state('personal');
	public activePersonalStep = $state(0);
	public activeTopic: string | null = $state(null);
	public enabledTopics: Record<string, boolean> = $state({});
	public walkthroughMode: 'pick' | 'walkthrough' = $state('pick');
	public advancedDrawerOpen = $state(false);
	public advancedSearchQuery = $state('');
	public focusFactId: string | null = $state(null);
	public focusDocumentTarget: {
		kind: string;
		index: number;
		boxKey: string | null;
		mode?: 'manual' | 'import';
	} | null = $state(null);
	public focusCapitalSaleTarget: {
		docId: string;
		field: 'proceeds' | 'basis' | 'verification' | null;
	} | null = $state(null);
	public sidebarCollapsed = $state(false);
	public inspectorOpen = $state(true);
	public yoyComparison = $state<YearOverYearComparison | null>(null);
	private lastYoyComparisonParams: { path: string; passphrase?: string } | null = null;
	public viewportWide = $state(false);

	/** Raw inputs for the sidebar progress indicators; refreshed after each engine mutation. */
	public progressFederalPage: InterviewPage | null = $state.raw(null);
	public progressStatePages: Record<string, InterviewPage> = $state.raw({});
	public progressDocuments: TaxDocument[] = $state.raw([]);
	public documentKinds: string[] = $state([]);
	public carryoverHistory: CarryoverHistory | null = $state(null);
	public completedSections: Record<string, boolean> = $state({});
	public skippedTopics: Record<string, boolean> = $state({});
	private progressTimer: ReturnType<typeof setTimeout> | null = null;
	private progressSeq = 0;
	private progressFetchedDelta: Record<string, number> = {};

	public progress: ReturnProgress = $derived(
		computeReturnProgress({
			federal: this.progressFederalPage,
			statePages: this.progressStatePages,
			diagnostics: this.diagnostics,
			documentKinds: this.documentKinds,
			documents: this.progressDocuments,
			taxYear: this.taxYear,
			completedSections: this.completedSections,
			skippedTopics: this.skippedTopics
		})
	);

	public isSectionCompleted(key: CompletedSectionKey): boolean {
		return Boolean(this.completedSections[key]);
	}

	public setSectionCompleted(key: CompletedSectionKey, done: boolean): void {
		const current = Boolean(this.completedSections[key]);
		if (current === done) return;
		const next = { ...this.completedSections };
		if (done) next[key] = true;
		else delete next[key];
		this.completedSections = next;
		if (this.hasReturn) {
			this.markDirtyForAutoSave();
		}
	}

	public isTopicSkipped(section: string, topicId: string): boolean {
		return Boolean(this.skippedTopics[topicSkipKey(section, topicId)]);
	}

	public setTopicSkipped(section: string, topicId: string, skipped: boolean): void {
		const key = topicSkipKey(section, topicId);
		const current = Boolean(this.skippedTopics[key]);
		let changed = current !== skipped;
		if (changed) {
			const next = { ...this.skippedTopics };
			if (skipped) next[key] = true;
			else delete next[key];
			this.skippedTopics = next;
		}
		if (skipped && this.enabledTopics[topicId]) {
			const nextEnabled = { ...this.enabledTopics };
			delete nextEnabled[topicId];
			this.enabledTopics = nextEnabled;
			changed = true;
		}
		if (changed && this.hasReturn) {
			this.markDirtyForAutoSave();
		}
	}

	public clearTopicSkipped(section: string, topicId: string): boolean {
		const key = topicSkipKey(section, topicId);
		if (!this.skippedTopics[key]) return false;
		const next = { ...this.skippedTopics };
		delete next[key];
		this.skippedTopics = next;
		return true;
	}

	public clearAutoSaveTimer(): void {
		if (this.autoSaveTimer !== null) {
			clearTimeout(this.autoSaveTimer);
			this.autoSaveTimer = null;
		}
	}

	public scheduleAutoSave(delayMs = this.autoSaveIntervalSecs * 1000): void {
		if (typeof window === 'undefined') return;
		if (!this.hasReturn || !this.autoSaveEnabled || !this.engine.autosaveReturn) {
			this.clearAutoSaveTimer();
			return;
		}
		this.clearAutoSaveTimer();
		const waitMs = Math.max(50, delayMs);
		this.autoSaveTimer = setTimeout(() => {
			this.autoSaveTimer = null;
			void this.runAutoSaveNow(false);
		}, waitMs);
	}

	private markDirtyForAutoSave(): void {
		this.autosaveStatus = 'unsaved';
		this.scheduleAutoSave();
	}

	public async loadAutoSaveState(): Promise<void> {
		try {
			if (this.engine.getAutoSaveSettings) {
				const settings = await this.engine.getAutoSaveSettings();
				this.autoSaveEnabled = settings.enabled;
				this.autoSaveIntervalSecs = settings.interval_secs;
				this.historyMaxAgeDays = settings.max_age_days;
				this.historyMaxSnapshots = settings.max_snapshots;
			}
			await this.refreshHistorySnapshots();
		} catch {
			// Best-effort loading so partial test mocks never throw during startup
		}
	}

	public async refreshHistorySnapshots(): Promise<HistorySnapshotMeta[]> {
		if (!this.engine.listHistorySnapshots) {
			this.historySnapshots = [];
			return [];
		}
		try {
			const snapshots = await this.engine.listHistorySnapshots();
			this.historySnapshots = snapshots;
			return snapshots;
		} catch {
			return this.historySnapshots;
		}
	}

	public async updateAutoSaveSettings(
		update: AutoSaveSettingsUpdate
	): Promise<AutoSaveSettingsUpdateResult | null> {
		if (!this.engine.saveAutoSaveSettings) return null;
		const res = await this.engine.saveAutoSaveSettings(update);
		this.autoSaveEnabled = res.settings.enabled;
		this.autoSaveIntervalSecs = res.settings.interval_secs;
		this.historyMaxAgeDays = res.settings.max_age_days;
		this.historyMaxSnapshots = res.settings.max_snapshots;
		await this.refreshHistorySnapshots();
		if (!this.autoSaveEnabled) {
			this.clearAutoSaveTimer();
		} else if (this.hasReturn && this.autosaveStatus === 'unsaved') {
			this.scheduleAutoSave();
		}
		return res;
	}

	public async runAutoSaveNow(force = false): Promise<boolean> {
		if (!this.hasReturn || !this.engine.autosaveReturn) return false;
		if (!force && (!this.autoSaveEnabled || this.autosaveStatus !== 'unsaved')) return false;
		if (this.interviewPending || Object.keys(this.interviewDrafts).length > 0) {
			if (force) {
				throw new Error('Finish or retry unsaved interview answers before saving.');
			}
			this.scheduleAutoSave(2000);
			return false;
		}
		if (this.autoSaveInFlight) {
			return await this.autoSaveInFlight;
		}
		const targetPath = this.currentSavePath ?? undefined;
		const run = (async () => {
			if (targetPath) {
				this.autosaveStatus = 'saving';
			}
			try {
				const res = await this.engine.autosaveReturn!({
					path: targetPath,
					passphrase: this.currentSavePassphrase,
					resume: this.captureResumeState(),
					force
				});
				this.lastAutoSaveAt = res.autosaved_at_ms;
				this.lastAutoSaveSavedFile = res.saved_to_file;
				if (res.saved_to_file) {
					this.autosaveStatus = 'saved';
					this.syncCloseGuard();
				} else if (this.autosaveStatus === 'saving') {
					this.autosaveStatus = 'unsaved';
				}
				await this.refreshHistorySnapshots();
				return res.saved_to_file || res.history_saved;
			} catch (err) {
				this.autosaveStatus = 'error';
				if (force) throw err;
				return false;
			} finally {
				this.autoSaveInFlight = null;
			}
		})();
		this.autoSaveInFlight = run;
		return await run;
	}

	public openHistoryDialog(): void {
		this.historyDialogOpen = true;
		void this.loadAutoSaveState();
	}

	public async restoreHistorySnapshot(params: {
		id: string;
		passphrase?: string;
	}): Promise<RestoredHistoryResult> {
		if (!this.engine.restoreHistorySnapshot) {
			throw new Error('History restoration is not supported by the active engine.');
		}
		const restored = await this.engine.restoreHistorySnapshot(params);
		await this.activateRestoredReturn(restored.handle, restored.snapshot, params.passphrase);
		return restored;
	}

	public async activateRestoredReturn(
		handle: ReturnHandle,
		snapshot: HistorySnapshotMeta,
		passphrase?: string
	): Promise<void> {
		this.clearAutoSaveTimer();
		this.clearYoyComparison();
		this.currentSavePath = snapshot.source_path ?? null;
		this.currentSavePassphrase = snapshot.encrypted_with_passphrase ? passphrase : undefined;
		this.taxYear = handle.tax_year;
		this.interviewDrafts = {};
		this.selectedInstances = {};
		this.interviewFocusGroup = null;
		this.interviewRevision += 1;
		this.resetGuidedState();
		this.activeForm = 'us.f1040';
		this.hasReturn = true;
		this.error = '';
		this.lastAutoSaveAt = snapshot.created_at_ms;
		this.lastAutoSaveSavedFile = Boolean(snapshot.source_path);
		this.autosaveStatus = snapshot.source_path ? 'saved' : 'unsaved';
		await this.init();
		this.activeInterviewSection = this.isMock ? 'personal' : 'federal';
		this.activeScreen = 'interview';
		this.progressFetchedDelta = {};

		if (handle.resume) {
			this.applyResumeState(handle.resume, handle.states);
		} else if (!this.isMock) {
			try {
				const page = normalizeInterviewPage(
					await this.engine.getInterview({ section: 'federal' }),
					handle.tax_year
				);
				this.applyResumeState(inferLegacyResumeState(page), handle.states ?? []);
			} catch {
				// Best-effort resume inference
			}
		}
		this.interviewRevision += 1;
		this.deltaCounter += 1;
		this.syncCloseGuard();
	}

	public async deleteHistorySnapshot(id: string): Promise<boolean> {
		if (!this.engine.deleteHistorySnapshot) return false;
		const res = await this.engine.deleteHistorySnapshot({ id });
		await this.refreshHistorySnapshots();
		return res.deleted;
	}

	public async clearHistorySnapshots(): Promise<number> {
		if (!this.engine.clearHistorySnapshots) return 0;
		const res = await this.engine.clearHistorySnapshots();
		await this.refreshHistorySnapshots();
		return res.deleted_count;
	}

	public clearSectionCompleted(...keys: CompletedSectionKey[]): void {
		let changed = false;
		const next = { ...this.completedSections };
		for (const key of keys) {
			if (next[key]) {
				delete next[key];
				changed = true;
			}
		}
		if (changed) {
			this.completedSections = next;
		}
	}

	private clearStageForFact(id: FactId): void {
		const target = resolveFactTarget(id, this.isMock);
		if (target.stage === 'income' || target.stage === 'deductions' || target.stage === 'other') {
			this.clearSectionCompleted(`stage:${target.stage}`);
		}
		if (target.topic && target.topic !== 'state_core') {
			this.clearTopicSkipped(target.section, target.topic);
		}
	}

	/** Debounced so the active view's own interview request is served first. */
	public scheduleProgressRefresh(delayMs = 350) {
		if (typeof window === 'undefined') return;
		if (this.progressTimer) clearTimeout(this.progressTimer);
		this.progressTimer = setTimeout(() => {
			this.progressTimer = null;
			void this.refreshProgress();
		}, delayMs);
	}

	public recordLoadedInterviewPage(
		section: string,
		page: InterviewPage,
		deltaAtFetch: number
	): void {
		if (this.isMock || !this.hasReturn) return;
		if (section === 'federal') {
			this.progressFederalPage = page;
			this.progressFetchedDelta.federal = deltaAtFetch;
		} else {
			this.progressStatePages = { ...this.progressStatePages, [section]: page };
			this.progressFetchedDelta[section] = deltaAtFetch;
		}
	}

	public async refreshProgress() {
		const seq = ++this.progressSeq;
		const currentDelta = this.deltaCounter;
		try {
			const docs = await this.loadProgressDocuments();
			if (seq !== this.progressSeq) return;
			this.progressDocuments = docs;
			this.documentKinds = docs.map((d) => d.kind);
			if (this.isMock || !this.hasReturn) {
				this.progressFederalPage = null;
				this.progressStatePages = {};
				this.progressFetchedDelta = {};
				return;
			}
			const federal =
				this.progressFederalPage !== null &&
				this.progressFetchedDelta.federal === currentDelta
					? this.progressFederalPage
					: normalizeInterviewPage(
							await this.engine.getInterview({ section: 'federal' }),
							this.taxYear
						);
			const nextDelta: Record<string, number> = {
				...this.progressFetchedDelta,
				federal: currentDelta
			};
			const statePages: Record<string, InterviewPage> = {};
			for (const j of this.summary.jurisdictions) {
				if (j.id === 'us') continue;
				const section = stateInterviewSectionId(j.id);
				const cached = this.progressStatePages[section];
				statePages[section] =
					cached !== undefined && this.progressFetchedDelta[section] === currentDelta
						? cached
						: normalizeInterviewPage(
								await this.engine.getInterview({ section }),
								this.taxYear
							);
				nextDelta[section] = currentDelta;
			}
			if (seq !== this.progressSeq) return;
			this.progressFederalPage = federal;
			this.progressStatePages = statePages;
			this.progressFetchedDelta = nextDelta;
		} catch {
			// Progress is advisory; the active view reports engine errors itself.
		}
	}

	private async loadProgressDocuments(): Promise<TaxDocument[]> {
		if (this.engine instanceof MockEngine) {
			return this.engine.getDocuments();
		}
		if (this.engine instanceof TauriEngine && this.hasReturn) {
			return await this.engine.getDocuments();
		}
		return [];
	}

	/**
	 * Set several facts in one interview transaction (e.g. a twelve-month HDHP ledger).
	 * Stops at the first failure and reports it like {@link setFact}.
	 */
	public async setFacts(entries: [FactId, FactValue | null][]) {
		if (entries.length === 0) return true;
		if (this.interviewPending) {
			this.error = 'Another change is in progress. Try again.';
			return false;
		}
		this.interviewPending = true;
		this.error = '';
		this.autosaveStatus = 'saving';
		try {
			let delta: Delta | null = null;
			for (const [id, value] of entries) {
				delta = await this.engine.setFact({ id, value });
				this.clearStageForFact(id);
			}
			if (delta) this.applyDelta(delta);
			this.markDirtyForAutoSave();
			await this.refreshYoyComparison();
			return true;
		} catch (err) {
			this.error = errorMessage(err);
			this.autosaveStatus = 'error';
			// Earlier facts in the batch may have been applied; resync summary and views.
			await this.init();
			this.deltaCounter += 1;
			return false;
		} finally {
			this.interviewPending = false;
		}
	}

	public get inspectorDocked(): boolean {
		return (
			this.viewportWide &&
			this.inspectorOpen &&
			this.activeScreen !== 'welcome' &&
			(this.hasReturn || this.isMock)
		);
	}

	public get hasUnsavedChanges(): boolean {
		return (
			this.hasReturn &&
			(this.autosaveStatus !== 'saved' ||
				this.interviewPending ||
				Object.keys(this.interviewDrafts).length > 0)
		);
	}

	public requestClose(): void {
		if (!this.hasUnsavedChanges) {
			void this.confirmCloseWindow();
			return;
		}
		this.saveDialogOpen = false;
		this.closeAfterSave = false;
		this.closePromptOpen = true;
	}

	public cancelClosePrompt(): void {
		this.closePromptOpen = false;
		this.closeAfterSave = false;
	}

	public saveAndClose(): void {
		this.closePromptOpen = false;
		this.closeAfterSave = true;
		if (this.currentSavePath) {
			void this.saveCurrentOrPrompt();
		} else {
			this.saveDialogOpen = true;
		}
	}

	public async saveReturnToPath(params: { path: string; passphrase?: string }): Promise<void> {
		if (this.interviewPending || Object.keys(this.interviewDrafts).length) {
			throw new Error('Finish or retry unsaved interview answers before saving.');
		}
		this.error = '';
		this.autosaveStatus = 'saving';
		try {
			await this.engine.saveReturn({
				...params,
				resume: this.captureResumeState()
			});
			this.clearAutoSaveTimer();
			this.currentSavePath = params.path;
			this.currentSavePassphrase = params.passphrase || undefined;
			this.autosaveStatus = 'saved';
			this.lastAutoSaveAt = Date.now();
			this.lastAutoSaveSavedFile = true;
			void this.refreshHistorySnapshots();
		} catch (err) {
			this.autosaveStatus = 'error';
			throw err;
		}
	}

	public async saveReturnBytes(params: { passphrase?: string } = {}): Promise<string> {
		if (!this.engine.saveReturnBytes) {
			throw new Error('Bytes-based download is not supported by this engine.');
		}
		return await this.engine.saveReturnBytes({
			passphrase: params.passphrase,
			resume: this.captureResumeState()
		});
	}

	public async saveCurrentOrPrompt(): Promise<boolean> {
		if (!this.hasReturn || this.isMock) {
			this.closeAfterSave = false;
			return false;
		}
		if (!this.currentSavePath) {
			this.saveDialogOpen = true;
			return false;
		}
		if (this.interviewPending || Object.keys(this.interviewDrafts).length) {
			this.error = 'Finish or retry unsaved interview answers before saving.';
			this.closeAfterSave = false;
			return false;
		}
		try {
			await this.saveReturnToPath({
				path: this.currentSavePath,
				passphrase: this.currentSavePassphrase
			});
			const shouldClose = this.closeAfterSave;
			this.closeAfterSave = false;
			if (shouldClose) {
				await this.confirmCloseWindow();
			}
			return true;
		} catch (err) {
			this.error = errorMessage(err);
			this.closeAfterSave = false;
			return false;
		}
	}

	public openSaveAsDialog(): void {
		if (!this.hasReturn || this.isMock) return;
		this.closeAfterSave = false;
		this.saveDialogOpen = true;
	}

	public async confirmCloseWindow(): Promise<void> {
		this.closePromptOpen = false;
		this.closeAfterSave = false;
		if (this.engine.confirmCloseWindow) {
			await this.engine.confirmCloseWindow();
		}
	}

	public syncCloseGuard(): void {
		const dirty = this.hasUnsavedChanges;
		if (this.engine.setUnsavedChanges) {
			void this.engine.setUnsavedChanges(dirty).catch(() => {});
		}
	}

	public resetGuidedState() {
		this.activeGuidedStage = 'personal';
		this.activePersonalStep = 0;
		this.activeDocumentsSection = 'income';
		this.activeTopic = null;
		this.enabledTopics = {};
		this.completedSections = {};
		this.skippedTopics = {};
		this.walkthroughMode = 'pick';
		this.advancedDrawerOpen = false;
		this.advancedSearchQuery = '';
		this.focusFactId = null;
		this.focusDocumentTarget = null;
		this.focusCapitalSaleTarget = null;
		this.progressFetchedDelta = {};
	}

	public captureResumeState(): ResumeState {
		const selectedInstances: Record<string, number> = {};
		for (const [group, idx] of Object.entries(this.selectedInstances)) {
			if (typeof idx === 'number' && Number.isInteger(idx) && idx >= 0) {
				selectedInstances[group] = idx;
			}
		}
		const completedSections = COMPLETED_SECTION_KEYS.filter((k) => Boolean(this.completedSections[k]));
		const skippedTopics = Object.keys(this.skippedTopics)
			.filter((k) => Boolean(this.skippedTopics[k]))
			.sort();
		return {
			screen: this.activeScreen === 'welcome' ? 'interview' : this.activeScreen,
			interview_section: this.activeInterviewSection,
			guided_stage: this.activeGuidedStage,
			personal_step: this.activePersonalStep,
			...(this.activeTopic ? { topic: this.activeTopic } : {}),
			documents_section: this.activeDocumentsSection,
			form: this.activeForm,
			...(Object.keys(selectedInstances).length > 0
				? { selected_instances: selectedInstances }
				: {}),
			...(completedSections.length > 0 ? { completed_sections: completedSections } : {}),
			...(skippedTopics.length > 0 ? { skipped_topics: skippedTopics } : {})
		};
	}

	public applyResumeState(resume: ResumeState | null | undefined, states: string[] = []): void {
		if (!resume) return;

		const validScreens = ['interview', 'documents', 'forms', 'review', 'export'] as const;
		const resolvedScreen: ScreenType = validScreens.includes(resume.screen as (typeof validScreens)[number])
			? (resume.screen as ScreenType)
			: 'interview';

		const validDocsSections: DocumentsSectionId[] = ['income', 'deductions', 'import'];
		this.activeDocumentsSection = validDocsSections.includes(
			resume.documents_section as DocumentsSectionId
		)
			? (resume.documents_section as DocumentsSectionId)
			: 'income';

		this.activeForm =
			typeof resume.form === 'string' && resume.form.trim().length > 0
				? resume.form
				: 'us.f1040';

		const maxStep = Math.max(0, PERSONAL_STEPS.length - 1);
		if (
			typeof resume.personal_step === 'number' &&
			Number.isInteger(resume.personal_step)
		) {
			this.activePersonalStep = Math.max(0, Math.min(maxStep, resume.personal_step));
		} else {
			this.activePersonalStep = 0;
		}

		const validStages: GuidedStageId[] = ['personal', 'income', 'deductions', 'other', 'state'];
		let resolvedStage: GuidedStageId = validStages.includes(resume.guided_stage as GuidedStageId)
			? (resume.guided_stage as GuidedStageId)
			: 'personal';

		if (!this.isMock) {
			const stateSections = states.map((code) => {
				const lower = code.toLowerCase();
				if (lower === 'ca') return 'california';
				if (lower === 'ny') return 'new_york';
				return lower;
			});
			if (resolvedStage === 'state') {
				if (
					typeof resume.interview_section === 'string' &&
					stateSections.includes(resume.interview_section)
				) {
					this.activeInterviewSection = resume.interview_section;
				} else if (stateSections.length > 0) {
					this.activeInterviewSection = stateSections[0];
				} else {
					resolvedStage = 'personal';
					this.activeInterviewSection = 'federal';
				}
			} else {
				this.activeInterviewSection = 'federal';
			}
		} else {
			const mockStateSections =
				states.length > 0 ? states.map((code) => `state_${code.toLowerCase()}`) : ['state_ca'];
			const validMockSections = new Set([
				'personal',
				'income',
				'deductions',
				'credits',
				'review',
				...mockStateSections
			]);
			this.activeInterviewSection =
				typeof resume.interview_section === 'string' &&
				validMockSections.has(resume.interview_section)
					? resume.interview_section
					: 'personal';
		}

		this.activeGuidedStage = resolvedStage;

		if (
			resolvedStage !== 'personal' &&
			typeof resume.topic === 'string' &&
			GUIDED_TOPICS.some((t) => t.id === resume.topic && t.stage === resolvedStage)
		) {
			this.activeTopic = resume.topic;
			this.enabledTopics = { ...this.enabledTopics, [resume.topic]: true };
		} else {
			this.activeTopic = null;
		}

		const nextSelected: Record<string, number> = {};
		if (resume.selected_instances && typeof resume.selected_instances === 'object') {
			for (const [group, idx] of Object.entries(resume.selected_instances)) {
				if (typeof idx === 'number' && Number.isInteger(idx) && idx >= 0) {
					nextSelected[group] = idx;
				}
			}
		}
		this.selectedInstances = nextSelected;

		const nextCompleted: Record<string, boolean> = {};
		if (Array.isArray(resume.completed_sections)) {
			const validKeys = new Set<string>(COMPLETED_SECTION_KEYS);
			for (const key of resume.completed_sections) {
				if (typeof key === 'string' && validKeys.has(key)) {
					nextCompleted[key] = true;
				}
			}
		}
		this.completedSections = nextCompleted;

		const nextSkipped: Record<string, boolean> = {};
		if (Array.isArray(resume.skipped_topics)) {
			const stateSections = this.isMock
				? states.length > 0
					? states.map((code) => `state_${code.toLowerCase()}`)
					: ['state_ca']
				: states.map((code) => stateInterviewSectionId(code));
			const validStateSet = new Set(stateSections);
			const activeKey = this.activeTopic
				? topicSkipKey(this.activeInterviewSection, this.activeTopic)
				: null;
			for (const key of resume.skipped_topics) {
				if (typeof key !== 'string') continue;
				const sepIdx = key.indexOf(':');
				if (sepIdx <= 0 || sepIdx === key.length - 1) continue;
				const section = key.slice(0, sepIdx);
				const topicId = key.slice(sepIdx + 1);
				const meta = GUIDED_TOPICS.find((t) => t.id === topicId);
				if (!meta) continue;
				const validSection =
					meta.stage === 'state'
						? validStateSet.has(section)
						: this.isMock
							? section === 'income' || section === 'deductions' || section === 'credits'
							: section === 'federal';
				if (!validSection) continue;
				const normalized = topicSkipKey(section, topicId);
				if (normalized === activeKey) continue;
				nextSkipped[normalized] = true;
			}
		}
		this.skippedTopics = nextSkipped;
		this.activeScreen = resolvedScreen;
	}

	public openDocumentsSection(section: DocumentsSectionId) {
		this.activeScreen = 'documents';
		this.activeDocumentsSection = section;
	}

	public openDocumentTarget(kind: string, index: number, boxKey: string | null = null) {
		this.activeScreen = 'documents';
		this.activeDocumentsSection = documentCategory(kind);
		this.focusDocumentTarget = { kind: kind.toLowerCase(), index, boxKey, mode: 'manual' };
	}

	public openDocumentImport(kind: string) {
		this.activeScreen = 'documents';
		this.activeDocumentsSection = documentCategory(kind);
		this.focusDocumentTarget = { kind: kind.toLowerCase(), index: -1, boxKey: null, mode: 'import' };
	}

	public openGuidedStage(stage: GuidedStageId, section?: string) {
		this.activeScreen = 'interview';
		this.activeGuidedStage = stage;
		this.activeTopic = null;
		this.advancedDrawerOpen = false;
		if (section) {
			this.activeInterviewSection = section;
		} else if (!this.isMock && stage !== 'state') {
			this.activeInterviewSection = 'federal';
		}
	}

	public openGuidedTopic(stage: GuidedStageId, topicId: string, section?: string) {
		this.openGuidedStage(stage, section);
		this.activeTopic = topicId;
		this.enabledTopics = { ...this.enabledTopics, [topicId]: true };
		const effectiveSection =
			section ?? (!this.isMock && stage !== 'state' ? 'federal' : this.activeInterviewSection);
		if (this.clearTopicSkipped(effectiveSection, topicId) && this.hasReturn) {
			this.markDirtyForAutoSave();
		}
	}

	constructor() {
		// Detect whether running inside Tauri desktop app
		if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
			this.engine = new TauriEngine();
			this.isMock = false;
		} else {
			this.engine = new MockEngine();
			this.isMock = true;
		}
	}

	public clearYoyComparison() {
		this.yoyComparison = null;
		this.lastYoyComparisonParams = null;
	}

	private async refreshYoyComparison(): Promise<void> {
		if (!this.lastYoyComparisonParams) return;
		try {
			this.yoyComparison = await this.engine.comparePriorReturn(this.lastYoyComparisonParams);
		} catch {
			// Swallow refresh errors gracefully so return mutations never fail
		}
	}

	public async newReturn(params: { tax_year: number; states: string[] }): Promise<ReturnHandle> {
		this.clearAutoSaveTimer();
		const handle = await this.engine.newReturn(params);
		this.clearYoyComparison();
		this.carryoverHistory = null;
		this.currentSavePath = null;
		this.currentSavePassphrase = undefined;
		this.lastAutoSaveAt = null;
		this.lastAutoSaveSavedFile = false;
		return handle;
	}

	public async openReturn(params: { path: string; passphrase?: string }): Promise<ReturnHandle> {
		this.clearAutoSaveTimer();
		const handle = await this.engine.openReturn(params);
		this.clearYoyComparison();
		await this.refreshCarryoverHistory();
		this.currentSavePath = params.path;
		this.currentSavePassphrase = params.passphrase || undefined;
		this.lastAutoSaveAt = null;
		this.lastAutoSaveSavedFile = false;
		return handle;
	}

	public async openReturnBytes(params: { bytes_base64: string; passphrase?: string }): Promise<ReturnHandle> {
		if (!this.engine.openReturnBytes) {
			throw new Error('Opening return bytes is not supported by the active engine.');
		}
		this.clearAutoSaveTimer();
		const handle = await this.engine.openReturnBytes(params);
		this.clearYoyComparison();
		await this.refreshCarryoverHistory();
		this.currentSavePath = null;
		this.currentSavePassphrase = params.passphrase || undefined;
		this.lastAutoSaveAt = null;
		this.lastAutoSaveSavedFile = false;
		return handle;
	}

	public async refreshCarryoverHistory(): Promise<CarryoverHistory | null> {
		if (!this.engine.getCarryoverHistory) {
			this.carryoverHistory = null;
			return null;
		}
		try {
			const loaded = await this.engine.getCarryoverHistory();
			this.carryoverHistory = loaded;
			return loaded;
		} catch {
			return this.carryoverHistory;
		}
	}

	public async saveCarryoverHistory(
		history: CarryoverHistory | null
	): Promise<CarryoverHistory | null> {
		this.carryoverHistory = history;
		if (this.hasReturn) {
			this.markDirtyForAutoSave();
		}
		if (!this.engine.setCarryoverHistory) {
			return this.carryoverHistory;
		}
		const saved = await this.engine.setCarryoverHistory(history);
		this.carryoverHistory = saved;
		return saved;
	}

	public async init() {
		this.progressFetchedDelta = {};
		try {
			const sum = await this.engine.getSummary();
			this.summary = sum;
			this.diagnostics = await this.engine.getDiagnostics();
			await this.refreshCarryoverHistory();
		} catch (err) {
			this.error = errorMessage(err);
		}
		this.scheduleProgressRefresh(0);
	}

	public async setFact(id: FactId, value: FactValue | null) {
		if (this.interviewPending) {
			this.interviewDrafts[id] = value;
			this.error = 'Another change is in progress. Retry the unsaved answer.';
			return false;
		}
		this.interviewPending = true;
		this.interviewDrafts[id] = value;
		this.error = '';
		this.autosaveStatus = 'saving';
		try {
			let delta = await this.engine.setFact({ id, value });
			// Keep legacy `ca.residency` synchronized when `ca.residency.status` is chosen in the unified selector
			if (id === 'ca.residency.status' && typeof value === 'string') {
				const mappedLegacy =
					value === 'full_year_resident' ||
					value === 'part_year_resident' ||
					value === 'nonresident'
						? value
						: null;
				if (mappedLegacy) {
					delta = await this.engine.setFact({ id: 'ca.residency', value: mappedLegacy });
				}
			}
			this.clearStageForFact(id);
			this.applyDelta(delta);
			// A newer edit may have arrived while this request was in flight.
			if (JSON.stringify(this.interviewDrafts[id]) === JSON.stringify(value)) delete this.interviewDrafts[id];
			this.markDirtyForAutoSave();
			if (this.engine instanceof MockEngine) {
				this.canUndo = this.engine.canUndo();
			}
			await this.refreshYoyComparison();
			return true;
		} catch (err) {
			this.error = errorMessage(err);
			this.autosaveStatus = 'error';
			return false;
		} finally {
			this.interviewPending = false;
		}
	}

	public async undo() {
		if (this.interviewPending || Object.keys(this.interviewDrafts).length) return;
		if (this.engine instanceof MockEngine) {
			this.autosaveStatus = 'saving';
			const delta = await this.engine.undo();
			if (delta) {
				this.applyDelta(delta);
				await this.refreshYoyComparison();
			}
			this.canUndo = this.engine.canUndo();
			this.markDirtyForAutoSave();
		}
	}

	public async retryInterviewDrafts() {
		if (this.interviewPending) return;
		for (const [id, value] of Object.entries(this.interviewDrafts)) {
			if (!await this.setFact(id, value)) break;
		}
	}

	public applyDelta(delta: Delta) {
		this.markDirtyForAutoSave();
		this.lastDelta = delta;
		this.deltaCounter += 1;
		this.summary = delta.summary;
		if (delta.diagnostics_changed) {
			this.refreshDiagnostics();
		}
		this.scheduleProgressRefresh();
	}

	public applySummaryUpdate(summary: Summary, clearKeys?: CompletedSectionKey[]) {
		if (clearKeys?.length) {
			this.clearSectionCompleted(...clearKeys);
		}
		this.markDirtyForAutoSave();
		this.deltaCounter += 1;
		this.summary = summary;
		void this.refreshDiagnostics();
		this.scheduleProgressRefresh();
	}

	public async addDocument(params: {
		kind: string;
		owner?: string;
		data: Record<string, string>;
	}): Promise<Delta> {
		this.error = '';
		try {
			const delta = await this.engine.addDocument(params);
			const docCat = documentCategory(params.kind);
			this.clearSectionCompleted(`docs:${docCat}`, `stage:${docCat}`);
			const kindLower = params.kind.toLowerCase();
			if (kindLower === '1099-b' || kindLower === 'capital-sale') {
				this.clearTopicSkipped(this.isMock ? 'income' : 'federal', 'investments');
			}
			this.applyDelta(delta);
			const docs = await this.loadProgressDocuments();
			this.progressDocuments = docs;
			this.documentKinds = docs.map((d) => d.kind);
			await this.refreshYoyComparison();
			return delta;
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async removeDocument(params: { doc_id: string }): Promise<Delta> {
		this.error = '';
		try {
			let removedKind: string | undefined;
			if (this.engine instanceof MockEngine || this.engine instanceof TauriEngine) {
				const existing = await Promise.resolve(this.engine.getDocuments()).catch(() => []);
				removedKind = existing.find((d) => d.id === params.doc_id)?.kind;
			}
			const delta = await this.engine.removeDocument(params);
			if (removedKind) {
				const docCat = documentCategory(removedKind);
				this.clearSectionCompleted(`docs:${docCat}`, `stage:${docCat}`);
			} else {
				this.clearSectionCompleted(
					'docs:income',
					'docs:deductions',
					'stage:income',
					'stage:deductions'
				);
			}
			this.progressDocuments = this.progressDocuments.filter((d) => d.id !== params.doc_id);
			this.documentKinds = this.progressDocuments.map((d) => d.kind);
			this.applyDelta(delta);
			await this.refreshYoyComparison();
			return delta;
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async updateDocument(doc: TaxDocument): Promise<Delta> {
		this.error = '';
		try {
			if (this.engine instanceof TauriEngine || this.engine instanceof MockEngine) {
				const delta = await this.engine.updateDocument(doc);
				const docCat = documentCategory(doc.kind);
				this.clearSectionCompleted(`docs:${docCat}`, `stage:${docCat}`);
				this.progressDocuments = this.progressDocuments.map((d) =>
					d.id === doc.id ? { ...d, ...doc, data: { ...doc.data } } : d
				);
				this.applyDelta(delta);
				await this.refreshYoyComparison();
				return delta;
			}
			throw new Error('Document update is only supported by TauriEngine or MockEngine.');
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async import1099bCsv(params: {
		path: string;
		start_index?: number;
		wash_sale_reviewed?: boolean;
	}): Promise<Import1099bResult> {
		this.error = '';
		try {
			if (this.engine instanceof TauriEngine || this.engine instanceof MockEngine) {
				const res = await this.engine.import1099bCsv(params);
				if (res.imported_lots > 0 || res.facts_applied > 0) {
					this.clearSectionCompleted('docs:income', 'stage:income');
					this.clearTopicSkipped(this.isMock ? 'income' : 'federal', 'investments');
				}
				this.applyDelta(res.delta);
				await this.refreshYoyComparison();
				return res;
			}
			throw new Error('1099-B CSV import is not supported by the active engine.');
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async importPriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<ImportPriorReturnResult> {
		this.error = '';
		try {
			if (this.engine instanceof TauriEngine || this.engine instanceof MockEngine) {
				const res = await this.engine.importPriorReturn(params);
				this.clearSectionCompleted(
					'docs:income',
					'docs:deductions',
					'stage:income',
					'stage:deductions',
					'stage:other'
				);
				this.applyDelta(res.delta);
				this.interviewRevision += 1;
				if (res.carryover_history !== undefined) {
					this.carryoverHistory = res.carryover_history ?? null;
				} else {
					await this.refreshCarryoverHistory();
				}
				this.lastYoyComparisonParams = { path: params.path, passphrase: params.passphrase };
				try {
					this.yoyComparison = await this.engine.comparePriorReturn(this.lastYoyComparisonParams);
				} catch {
					// Catch silently if YoY comparison is unavailable for this return/engine
				}
				return res;
			}
			throw new Error('Prior return import is not supported by the active engine.');
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async comparePriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<YearOverYearComparison> {
		this.error = '';
		try {
			const comparison = await this.engine.comparePriorReturn(params);
			this.lastYoyComparisonParams = { path: params.path, passphrase: params.passphrase };
			this.yoyComparison = comparison;
			return comparison;
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async previewPdfDocuments(params: { path: string }): Promise<PdfDocumentPreviewResult> {
		this.error = '';
		try {
			return await this.engine.previewPdfDocuments(params);
		} catch (err) {
			this.error = errorMessage(err);
			throw err;
		}
	}

	public async refreshDiagnostics() {
		try {
			this.diagnostics = await this.engine.getDiagnostics();
		} catch (err) {
			this.error = `Could not refresh diagnostics: ${errorMessage(err)}`;
		}
	}

	public openExplain(lineId: LineId) {
		if (this.explainLineId && this.explainLineId !== lineId) {
			this.explainHistory.push(this.explainLineId);
		}
		this.explainLineId = lineId;
	}

	public closeExplain() {
		this.explainLineId = null;
		this.explainHistory = [];
	}

	public explainBack() {
		if (this.explainHistory.length > 0) {
			this.explainLineId = this.explainHistory.pop() ?? null;
		} else {
			this.closeExplain();
		}
	}

	public toggleTheme() {
		this.theme = this.theme === 'light' ? 'dark' : 'light';
		if (typeof document !== 'undefined') {
			if (this.theme === 'dark') {
				document.documentElement.classList.add('dark');
			} else {
				document.documentElement.classList.remove('dark');
			}
		}
	}

	public jumpToFix(diagnostic: Diagnostic) {
		const route = resolveDiagnosticRoute(diagnostic, {
			docs: this.progressDocuments,
			isMock: this.isMock
		});
		if (!route) return;

		switch (route.kind) {
			case 'document':
				this.openDocumentTarget(route.docKind, route.index, route.boxKey);
				return;
			case 'capital_sale':
				this.focusCapitalSaleTarget = { docId: route.docId, field: route.field };
				this.openGuidedTopic(route.stage, route.topic, route.section);
				return;
			case 'forms':
				this.activeScreen = 'forms';
				this.activeForm = route.formId;
				this.openExplain(route.explainId);
				return;
			case 'personal':
				if (route.groupId && route.instanceIndex !== undefined) {
					this.selectedInstances[route.groupId] = route.instanceIndex;
				}
				this.activeScreen = 'interview';
				this.activeInterviewSection = route.section;
				this.activeGuidedStage = 'personal';
				this.activePersonalStep = route.personalStep;
				this.activeTopic = null;
				this.focusFactId = route.focusFactId;
				this.advancedDrawerOpen = route.advanced;
				return;
			case 'topic':
				if (route.groupId && route.instanceIndex !== undefined) {
					this.selectedInstances[route.groupId] = route.instanceIndex;
				}
				this.activeScreen = 'interview';
				this.activeInterviewSection = route.section;
				this.activeGuidedStage = route.stage;
				if (route.topic && route.topic !== 'state_core') {
					this.activeTopic = route.topic;
					this.enabledTopics = { ...this.enabledTopics, [route.topic]: true };
					this.clearTopicSkipped(route.section, route.topic);
				} else {
					this.activeTopic = null;
				}
				this.focusFactId = route.focusFactId;
				this.advancedDrawerOpen = route.advanced;
				return;
		}
	}

	public async loadUpdateSettings(): Promise<void> {
		if (!this.engine.getUpdateSettings) return;
		try {
			const settings = await this.engine.getUpdateSettings();
			this.autoCheckUpdates = Boolean(settings.auto_check);
		} catch {
			// Leave default enabled on read errors.
		}
	}

	public async setAutoCheckUpdates(enabled: boolean): Promise<void> {
		this.autoCheckUpdates = enabled;
		if (!this.engine.saveUpdateSettings) return;
		try {
			const saved = await this.engine.saveUpdateSettings({ auto_check: enabled });
			this.autoCheckUpdates = Boolean(saved.auto_check);
		} catch (err) {
			this.updateError = errorMessage(err);
		}
	}

	public openUpdateDialog(): void {
		this.updateError = '';
		this.updateDialogOpen = true;
		if (!this.updateCheck && !this.updateChecking) {
			void this.checkForUpdates({ silent: false });
		}
	}

	public async checkForUpdates(options?: { silent?: boolean }): Promise<UpdateCheckResult | null> {
		if (!this.engine.checkForUpdates || this.updateChecking) return this.updateCheck;
		this.updateChecking = true;
		if (!options?.silent) {
			this.updateError = '';
		}
		try {
			const result = await this.engine.checkForUpdates(APP_VERSION);
			this.updateCheck = result;
			return result;
		} catch (err) {
			if (!options?.silent) {
				this.updateError = errorMessage(err);
			}
			return null;
		} finally {
			this.updateChecking = false;
		}
	}

	public async installAvailableUpdate(): Promise<void> {
		const check = this.updateCheck;
		if (
			!check ||
			!check.update_available ||
			!check.asset_name ||
			!check.asset_url ||
			!check.asset_sha256 ||
			!this.engine.installUpdate ||
			this.updateInstalling
		) {
			return;
		}
		this.updateInstalling = true;
		this.updateError = '';
		this.updateProgress = {
			stage: 'downloading',
			percent: 0,
			message: `Downloading ${check.asset_name}...`
		};
		try {
			await this.engine.installUpdate({
				asset_name: check.asset_name,
				asset_url: check.asset_url,
				expected_sha256: check.asset_sha256,
				install_kind: check.install_kind
			});
		} catch (err) {
			this.updateError = errorMessage(err);
			this.updateProgress = null;
		} finally {
			this.updateInstalling = false;
		}
	}

	public async openReleaseUrl(url: string): Promise<void> {
		if (this.engine.openExternalUrl) {
			try {
				await this.engine.openExternalUrl(url);
				return;
			} catch (err) {
				this.updateError = errorMessage(err);
			}
		}
		if (typeof window !== 'undefined') {
			window.open(url, '_blank', 'noopener,noreferrer');
		}
	}
}

export const appState = new TaxAppState();

export function errorMessage(error: unknown): string {
    if (typeof error === 'object' && error !== null && 'message' in error) return String(error.message);
    return String(error);
}
