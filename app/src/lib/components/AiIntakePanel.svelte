<script lang="ts">
	import {
		CUSTOM_MODEL_SENTINEL,
		DEFAULT_AGENT_PROVIDERS,
		defaultModelOptionLabel,
		resolveProviderModels
	} from '../engine/agentProviders';
	import { appState, errorMessage } from '../engine/state.svelte';
	import type {
		AgentProgressEvent,
		AgentProgressKind,
		DocumentOwner,
		ModelOption,
		TaxDocument
	} from '../engine/types';
	import { describeDocumentBox } from '../util/boxLabels';
	import { sortBoxEntries } from '../util/boxSort';
	import {
		coalesceStaged1099BDocuments,
		detectDuplicateStagedDocuments,
		type DuplicateDocumentMatch
	} from '../util/duplicateDocs';
	import {
		format1099BCategoryBadge,
		isMultiLine1099B,
		summarize1099BDocument
	} from '../util/form1099b';
	import { formatMoney } from '../util/money';
	import Icon from './Icon.svelte';

	export type ProviderKindOption = 'free_web_prompt' | 'http_api' | 'cli_subscription' | 'external_cli';

	export interface ProviderMetaOption {
		id: string;
		display_name: string;
		kind: ProviderKindOption;
		default_model: string;
		recommended_models?: ModelOption[];
		requires_api_key: boolean;
		supports_base_url: boolean;
	}

	export interface PublicAgentSettings {
		provider_id: string;
		model: string;
		has_api_key: boolean;
		ready: boolean;
		base_url?: string | null;
		mcp_enabled: boolean;
		pseudonymize_pii: boolean;
		cli_binary_override?: string | null;
		configured?: boolean;
	}

	export interface SettingsUpdatePayload {
		provider_id?: string;
		model?: string;
		api_key?: string;
		clear_api_key?: boolean;
		base_url?: string;
		mcp_enabled?: boolean;
		pseudonymize_pii?: boolean;
		cli_binary_override?: string;
		clear_cli_binary_override?: boolean;
	}

	export interface StagedDocumentDraft {
		kind: string;
		owner: string;
		boxes: Record<string, string>;
		confidence_notes: string[];
	}

	export interface StagedIntakeDraft {
		schema_version: number;
		tax_year: number;
		source_provider: string;
		documents: StagedDocumentDraft[];
		facts: Record<string, string>;
		notes: string[];
	}

	export interface ValidationIssue {
		severity: 'error' | 'warning';
		field: string;
		message: string;
	}

	export interface ValidationReport {
		valid: boolean;
		sanitized: StagedIntakeDraft;
		issues: ValidationIssue[];
		duplicates?: DuplicateDocumentMatch[];
	}

	export type ExtractOutcomePayload =
		| { outcome: 'staged'; intake: StagedIntakeDraft; raw_text: string }
		| { outcome: 'prompt_for_user'; prompt: string; schema_json: string; target_url: string };

	interface Props {
		taxYear?: number;
		initialSettings?: PublicAgentSettings;
		providers?: ProviderMetaOption[];
		onLoadProviders?: () => Promise<ProviderMetaOption[]>;
		onLoadSettings?: () => Promise<PublicAgentSettings>;
		onSaveSettings?: (update: SettingsUpdatePayload) => Promise<PublicAgentSettings>;
		onExtractWithAi?: (req: {
			providerId: string;
			promptNote: string;
			files: { filename: string; mime_type: string; bytes_base64: string }[];
			runId?: string;
			onProgress?: (event: AgentProgressEvent) => void;
		}) => Promise<ExtractOutcomePayload>;
		onValidateStaged?: (intake: StagedIntakeDraft) => Promise<ValidationReport>;
		onApplyStaged?: (
			intake: StagedIntakeDraft
		) => Promise<{ documents_added: number; facts_applied: number }>;
		focusFormLabel?: string;
		defaultPromptNote?: string;
		defaultOwner?: DocumentOwner;
		ownerLabels?: Partial<Record<DocumentOwner, string>>;
		existingDocuments?: TaxDocument[];
		onApplied?: (res: {
			documents_added: number;
			facts_applied: number;
			kinds?: string[];
		}) => void | Promise<void>;
	}

	const DEFAULT_PROVIDERS: ProviderMetaOption[] = DEFAULT_AGENT_PROVIDERS;

	const DEFAULT_SETTINGS: PublicAgentSettings = {
		provider_id: 'free:chatgpt',
		model: '',
		has_api_key: false,
		ready: true,
		base_url: '',
		mcp_enabled: false,
		pseudonymize_pii: true,
		cli_binary_override: '',
		configured: false
	};

	const DEFAULT_SCHEMA_TEXT = JSON.stringify(
		{
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [{ kind: 'w2', owner: 'taxpayer', boxes: { '1': '75000.00', '2': '9500.00' } }],
			facts: {}
		},
		null,
		2
	);

	let {
		taxYear = appState.taxYear ?? 2025,
		initialSettings = DEFAULT_SETTINGS,
		providers = DEFAULT_PROVIDERS,
		onLoadProviders,
		onLoadSettings,
		onSaveSettings,
		onExtractWithAi,
		onValidateStaged,
		onApplyStaged,
		focusFormLabel,
		defaultPromptNote,
		defaultOwner,
		ownerLabels,
		existingDocuments,
		onApplied
	}: Props = $props();

	let remoteProviders = $state<ProviderMetaOption[] | null>(null);
	let settingsOpen = $state(false);
	let settings = $state<PublicAgentSettings>({ ...DEFAULT_SETTINGS });
	let settingsSaving = $state(false);
	let settingsNotice = $state('');
	let settingsError = $state('');

	let selectedProviderId = $state(DEFAULT_SETTINGS.provider_id);
	let modelInput = $state(DEFAULT_SETTINGS.model);
	let customModelRequested = $state(false);
	let apiKeyInput = $state('');
	let clearApiKey = $state(false);
	let baseUrlInput = $state(DEFAULT_SETTINGS.base_url ?? '');
	let cliOverrideInput = $state(DEFAULT_SETTINGS.cli_binary_override ?? '');
	let mcpEnabled = $state(DEFAULT_SETTINGS.mcp_enabled);
	let pseudonymizePii = $state(DEFAULT_SETTINGS.pseudonymize_pii);

	interface ActivityEntry {
		id: number;
		kind: AgentProgressKind;
		phase: string;
		message: string;
		elapsedSec: number;
	}

	let selectedFiles = $state<File[]>([]);
	let promptNote = $state('');
	let extractBusy = $state(false);
	let extractError = $state('');
	let activitySeq = 0;
	let activityLog = $state<ActivityEntry[]>([]);
	let intermediateRawOutput = $state('');
	let extractStartedAt = $state<number | null>(null);
	let elapsedSec = $state(0);

	const showActivityBubble = $derived(
		extractBusy || activityLog.length > 0 || intermediateRawOutput.trim().length > 0
	);
	const latestActivity = $derived(
		activityLog.length > 0 ? activityLog[activityLog.length - 1] : null
	);

	function formatElapsed(sec: number): string {
		const mins = Math.floor(sec / 60);
		const rem = sec % 60;
		return `${mins}:${String(rem).padStart(2, '0')}`;
	}

	function pushActivity(event: Omit<AgentProgressEvent, 'run_id'>) {
		const nowElapsed =
			extractStartedAt !== null
				? Math.max(0, Math.floor((Date.now() - extractStartedAt) / 1000))
				: elapsedSec;
		if (event.detail && event.detail.trim()) {
			intermediateRawOutput = event.detail;
		} else if (event.kind === 'output' && event.message.trim()) {
			intermediateRawOutput = intermediateRawOutput
				? `${intermediateRawOutput}\n${event.message}`
				: event.message;
		}
		activitySeq += 1;
		const next: ActivityEntry = {
			id: activitySeq,
			kind: event.kind,
			phase: event.phase,
			message: event.message,
			elapsedSec: nowElapsed
		};
		activityLog = [...activityLog.slice(-39), next];
	}

	function clearActivityTrace() {
		if (extractBusy) return;
		activityLog = [];
		intermediateRawOutput = '';
		elapsedSec = 0;
	}

	let generatedPrompt = $state('');
	let generatedTargetUrl = $state('');
	let copyNotice = $state('');
	let pastedJson = $state('');

	let stagedDraft = $state<StagedIntakeDraft | null>(null);
	let duplicateMatches = $state<DuplicateDocumentMatch[]>([]);
	let skippedDocIndices = $state<Set<number>>(new Set());
	const effectiveExistingDocs = $derived(existingDocuments ?? appState.progressDocuments);
	const duplicateByIndex = $derived.by(() => {
		const map = new Map<number, DuplicateDocumentMatch>();
		for (const m of duplicateMatches) {
			map.set(m.staged_index, m);
		}
		return map;
	});
	const exactDuplicateCount = $derived(
		duplicateMatches.filter((m) => m.confidence === 'exact').length
	);
	const possibleDuplicateCount = $derived(
		duplicateMatches.filter((m) => m.confidence === 'possible').length
	);
	const skippedExactDuplicateCount = $derived(
		duplicateMatches.filter(
			(m) => m.confidence === 'exact' && skippedDocIndices.has(m.staged_index)
		).length
	);
	const activeDocumentCount = $derived.by(() => {
		if (!stagedDraft) return 0;
		return stagedDraft.documents.filter((_, idx) => !skippedDocIndices.has(idx)).length;
	});
	const hasDraftItems = $derived(
		stagedDraft !== null &&
			(stagedDraft.documents.length > 0 || Object.keys(stagedDraft.facts).length > 0)
	);
	const hasActiveDraftItems = $derived(
		stagedDraft !== null &&
			(activeDocumentCount > 0 || Object.keys(stagedDraft.facts).length > 0)
	);
	const draftUniqueKindsLabel = $derived.by(() => {
		if (!stagedDraft || stagedDraft.documents.length === 0) return '';
		const seen = new Set<string>();
		for (const d of stagedDraft.documents) {
			seen.add(d.kind.toUpperCase());
		}
		return Array.from(seen).join(', ');
	});
	const summarizedStaged1099BCount = $derived.by(() => {
		if (!stagedDraft) return 0;
		let total = 0;
		stagedDraft.documents.forEach((d, idx) => {
			if (skippedDocIndices.has(idx)) return;
			if (d.kind.toLowerCase() !== '1099-b') return;
			total += summarize1099BDocument(d.boxes).summarizedCount;
		});
		return total;
	});
	let validationIssues = $state<ValidationIssue[]>([]);
	let applyBusy = $state(false);
	let applyError = $state('');
	let applySuccess = $state('');

	const effectiveProviders = $derived(
		remoteProviders && remoteProviders.length > 0 ? remoteProviders : providers
	);
	const activeProvider = $derived(
		effectiveProviders.find((p) => p.id === selectedProviderId) ?? effectiveProviders[0]
	);
	const savedProvider = $derived(
		effectiveProviders.find((p) => p.id === settings.provider_id) ?? effectiveProviders[0]
	);
	const activeProviderModels = $derived(resolveProviderModels(activeProvider));
	const isPresetModel = $derived(
		modelInput.trim() === '' || activeProviderModels.some((m) => m.id === modelInput.trim())
	);
	const customModelMode = $derived(customModelRequested || !isPresetModel);
	const modelSelectValue = $derived(customModelMode ? CUSTOM_MODEL_SENTINEL : modelInput.trim());
	const savedModelLabel = $derived.by(() => {
		const savedId = settings.model.trim();
		if (!savedId) return '';
		const match = resolveProviderModels(savedProvider).find((m) => m.id === savedId);
		return match ? match.label : savedId;
	});
	const isFreePromptMode = $derived(activeProvider?.kind === 'free_web_prompt');
	const isApiProvider = $derived(activeProvider?.kind === 'http_api');
	const isCliProvider = $derived(
		activeProvider?.kind === 'cli_subscription' || activeProvider?.kind === 'external_cli'
	);
	const showBaseUrl = $derived(selectedProviderId === 'openai_compatible');

	const freeWebGroups = $derived(effectiveProviders.filter((p) => p.kind === 'free_web_prompt'));
	const apiGroups = $derived(effectiveProviders.filter((p) => p.kind === 'http_api'));
	const cliGroups = $derived(
		effectiveProviders.filter((p) => p.kind === 'cli_subscription' || p.kind === 'external_cli')
	);

	function refreshProviders() {
		if (!onLoadProviders) return;
		void onLoadProviders()
			.then((loaded) => {
				if (Array.isArray(loaded) && loaded.length > 0) {
					remoteProviders = loaded;
				}
			})
			.catch(() => {
				// Keep built-in provider defaults if backend list is unavailable.
			});
	}

	$effect(() => {
		refreshProviders();
	});

	$effect(() => {
		applyLoadedSettings(initialSettings);
		if (!onLoadSettings) return;
		void onLoadSettings()
			.then((loaded) => {
				applyLoadedSettings(loaded);
			})
			.catch((err) => {
				settingsError = errorMessage(err);
			});
	});

	function applyLoadedSettings(loaded: PublicAgentSettings) {
		settings = loaded;
		selectedProviderId = loaded.provider_id;
		modelInput = loaded.model;
		customModelRequested = false;
		baseUrlInput = loaded.base_url ?? '';
		cliOverrideInput = loaded.cli_binary_override ?? '';
		mcpEnabled = loaded.mcp_enabled;
		pseudonymizePii = loaded.pseudonymize_pii;
		apiKeyInput = '';
		clearApiKey = false;
	}

	function handleProviderChange(event: Event) {
		const nextId = (event.currentTarget as HTMLSelectElement).value;
		selectedProviderId = nextId;
		const nextProvider = effectiveProviders.find((p) => p.id === nextId);
		const nextModels = resolveProviderModels(nextProvider);
		const trimmedModel = modelInput.trim();
		if (trimmedModel && !nextModels.some((m) => m.id === trimmedModel)) {
			modelInput = '';
		}
		customModelRequested = false;
	}

	function handleModelSelectChange(event: Event) {
		const value = (event.currentTarget as HTMLSelectElement).value;
		if (value === CUSTOM_MODEL_SENTINEL) {
			customModelRequested = true;
			if (activeProviderModels.some((m) => m.id === modelInput.trim())) {
				modelInput = '';
			}
			return;
		}
		customModelRequested = false;
		modelInput = value;
	}

	function openSettingsModal() {
		applyLoadedSettings(settings);
		settingsNotice = '';
		settingsError = '';
		settingsOpen = true;
	}

	function closeSettingsModal() {
		if (settingsSaving) return;
		applyLoadedSettings(settings);
		settingsOpen = false;
	}

	function handleWindowKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape' && settingsOpen && !settingsSaving) {
			event.preventDefault();
			closeSettingsModal();
		}
	}

	async function handleSaveSettings() {
		settingsSaving = true;
		settingsError = '';
		settingsNotice = '';
		try {
			const update: SettingsUpdatePayload = {
				provider_id: selectedProviderId,
				model: modelInput.trim(),
				mcp_enabled: mcpEnabled,
				pseudonymize_pii: pseudonymizePii
			};
			if (clearApiKey) {
				update.clear_api_key = true;
			} else if (apiKeyInput.trim()) {
				update.api_key = apiKeyInput.trim();
			}
			if (showBaseUrl) {
				update.base_url = baseUrlInput.trim();
			}
			if (isCliProvider) {
				if (cliOverrideInput.trim()) {
					update.cli_binary_override = cliOverrideInput.trim();
				} else {
					update.clear_cli_binary_override = true;
				}
			}

			if (onSaveSettings) {
				const updated = await onSaveSettings(update);
				applyLoadedSettings({ ...updated, configured: true });
				refreshProviders();
			} else {
				settings = {
					...settings,
					provider_id: selectedProviderId,
					model: modelInput.trim(),
					has_api_key: clearApiKey ? false : Boolean(apiKeyInput.trim() || settings.has_api_key),
					ready: true,
					base_url: showBaseUrl ? baseUrlInput.trim() : settings.base_url,
					mcp_enabled: mcpEnabled,
					pseudonymize_pii: pseudonymizePii,
					cli_binary_override: isCliProvider ? cliOverrideInput.trim() || null : null,
					configured: true
				};
				apiKeyInput = '';
				clearApiKey = false;
			}
			settingsNotice = 'AI settings saved locally.';
		} catch (err) {
			settingsError = errorMessage(err);
		} finally {
			settingsSaving = false;
		}
	}

	async function handleQuickTogglePii(event: Event) {
		const next = (event.currentTarget as HTMLInputElement).checked;
		pseudonymizePii = next;
		settings = { ...settings, pseudonymize_pii: next };
		if (!onSaveSettings) return;
		settingsSaving = true;
		extractError = '';
		try {
			const updated = await onSaveSettings({ pseudonymize_pii: next });
			applyLoadedSettings({ ...updated, configured: true });
		} catch (err) {
			settings = { ...settings, pseudonymize_pii: !next };
			pseudonymizePii = !next;
			extractError = errorMessage(err);
		} finally {
			settingsSaving = false;
		}
	}

	function handleFileChange(event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		selectedFiles = target.files ? Array.from(target.files) : [];
		extractError = '';
	}

	async function fileToBase64(file: File): Promise<string> {
		const buf = await file.arrayBuffer();
		const bytes = new Uint8Array(buf);
		let binary = '';
		for (let i = 0; i < bytes.length; i += 1) {
			binary += String.fromCharCode(bytes[i]);
		}
		return btoa(binary);
	}

	function effectivePromptNote(): string {
		const trimmed = promptNote.trim();
		if (trimmed) return trimmed;
		return defaultPromptNote?.trim() ?? '';
	}

	function buildLocalFreePrompt(): { prompt: string; targetUrl: string } {
		const fileList =
			selectedFiles.length > 0
				? `Attached statements (${selectedFiles.map((f) => f.name).join(', ')}).`
				: 'Inspect the tax statement I will upload/paste next.';
		const effectiveNote = effectivePromptNote();
		const note = effectiveNote ? `\nUser note: ${effectiveNote}` : '';
		const prompt = [
			`Extract tax form boxes for tax year ${taxYear} into a single JSON object matching the StagedIntake schema.`,
			`Rules: Set "schema_version": 1, "tax_year": ${taxYear}, "source_provider": "${selectedProviderId}".`,
			`For consolidated brokerage 1099 statements (Robinhood, Fidelity, Schwab, Vanguard, etc.), emit separate documents[] entries for every nonzero form section (1099-int, 1099-div, 1099-b, 1099-misc) unless the User note restricts it to one form.`,
			`NEVER include SSNs, ITINs, EINs, or street addresses. Return ONLY valid JSON (no prose).`,
			fileList + note,
			`Example shape:\n${DEFAULT_SCHEMA_TEXT}`
		].join('\n');
		const urls: Record<string, string> = {
			'free:chatgpt': 'https://chatgpt.com/',
			'free:claude': 'https://claude.ai/',
			'free:gemini': 'https://gemini.google.com/'
		};
		return {
			prompt,
			targetUrl: urls[selectedProviderId] ?? 'https://chatgpt.com/'
		};
	}

	async function handleRunExtraction() {
		extractBusy = true;
		extractError = '';
		applySuccess = '';
		copyNotice = '';
		activityLog = [];
		intermediateRawOutput = '';
		extractStartedAt = Date.now();
		elapsedSec = 0;
		const timerId = setInterval(() => {
			if (extractStartedAt !== null) {
				elapsedSec = Math.max(0, Math.floor((Date.now() - extractStartedAt) / 1000));
			}
		}, 1000);
		try {
			if (onExtractWithAi) {
				const providerName = activeProvider?.display_name ?? selectedProviderId;
				pushActivity({
					kind: 'status',
					phase: 'start',
					message:
						selectedFiles.length > 0
							? `Starting ${providerName} with ${selectedFiles.length} file(s)…`
							: `Starting ${providerName}…`
				});
				const files = await Promise.all(
					selectedFiles.map(async (file) => ({
						filename: file.name,
						mime_type: file.type || 'application/octet-stream',
						bytes_base64: await fileToBase64(file)
					}))
				);
				const runId = `run-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
				const outcome = await onExtractWithAi({
					providerId: selectedProviderId,
					promptNote: effectivePromptNote(),
					files,
					runId,
					onProgress: (ev) => {
						pushActivity(ev);
					}
				});
				if (outcome.outcome === 'prompt_for_user') {
					generatedPrompt = outcome.prompt;
					generatedTargetUrl = outcome.target_url;
					pushActivity({
						kind: 'completed',
						phase: 'prompt',
						message: `Built copy/paste prompt for ${providerName}.`
					});
				} else {
					if (outcome.raw_text && outcome.raw_text.trim()) {
						intermediateRawOutput = outcome.raw_text;
					}
					await loadStagedForReview(applyDefaultOwner(outcome.intake));
					if (!activityLog.some((e) => e.kind === 'completed')) {
						pushActivity({
							kind: 'completed',
							phase: 'done',
							message: `Extracted ${outcome.intake.documents.length} document(s). Ready for review.`
						});
					}
				}
			} else if (isFreePromptMode) {
				const local = buildLocalFreePrompt();
				generatedPrompt = local.prompt;
				generatedTargetUrl = local.targetUrl;
			} else {
				throw new Error(
					'Direct API/CLI extraction backend is not wired yet in this preview. Use Free Web Prompt or `t4a intake` CLI.'
				);
			}
		} catch (err) {
			const msg = errorMessage(err);
			extractError = msg;
			if (!activityLog.some((e) => e.kind === 'error')) {
				pushActivity({
					kind: 'error',
					phase: 'error',
					message: msg
				});
			}
		} finally {
			clearInterval(timerId);
			extractBusy = false;
		}
	}

	function stripMarkdownFences(raw: string): string {
		const trimmed = raw.trim();
		if (trimmed.startsWith('```')) {
			const firstNl = trimmed.indexOf('\n');
			const body = firstNl >= 0 ? trimmed.slice(firstNl + 1) : trimmed.slice(3);
			const endFence = body.lastIndexOf('```');
			return (endFence >= 0 ? body.slice(0, endFence) : body).trim();
		}
		return trimmed;
	}

	async function handleParsePastedJson() {
		extractError = '';
		applySuccess = '';
		try {
			const clean = stripMarkdownFences(pastedJson);
			if (!clean) {
				throw new Error('Paste the JSON response from your AI chat first.');
			}
			const parsed = JSON.parse(clean) as Partial<StagedIntakeDraft>;
			const normalized: StagedIntakeDraft = {
				schema_version: typeof parsed.schema_version === 'number' ? parsed.schema_version : 1,
				tax_year: typeof parsed.tax_year === 'number' ? parsed.tax_year : taxYear,
				source_provider:
					typeof parsed.source_provider === 'string' && parsed.source_provider.trim()
						? parsed.source_provider
						: selectedProviderId,
				documents: Array.isArray(parsed.documents)
					? parsed.documents.map((doc) => ({
							kind: String(doc.kind ?? '').toLowerCase(),
							owner: String(doc.owner ?? 'taxpayer').toLowerCase(),
							boxes: { ...(doc.boxes ?? {}) },
							confidence_notes: Array.isArray(doc.confidence_notes) ? [...doc.confidence_notes] : []
						}))
					: [],
				facts: parsed.facts ? { ...parsed.facts } : {},
				notes: Array.isArray(parsed.notes) ? [...parsed.notes] : []
			};
			await loadStagedForReview(applyDefaultOwner(normalized));
		} catch (err) {
			extractError = errorMessage(err);
		}
	}

	function applyDefaultOwner(intake: StagedIntakeDraft): StagedIntakeDraft {
		if (!defaultOwner) return intake;
		return {
			...intake,
			documents: intake.documents.map((doc) => {
				const current = String(doc.owner ?? '').trim().toLowerCase();
				const resolved = !current || current === 'taxpayer' ? defaultOwner : current;
				return {
					...doc,
					owner: resolved
				};
			})
		};
	}

	let prevDefaultOwner: DocumentOwner | undefined = undefined;
	$effect(() => {
		const nextOwner = defaultOwner;
		if (nextOwner && prevDefaultOwner !== undefined && nextOwner !== prevDefaultOwner && stagedDraft) {
			for (const doc of stagedDraft.documents) {
				doc.owner = nextOwner;
			}
		}
		prevDefaultOwner = nextOwner;
	});

	async function loadStagedForReview(
		intake: StagedIntakeDraft,
		preserveSkipped = false
	) {
		validationIssues = [];
		let nextDraft: StagedIntakeDraft;
		let nextIssues: ValidationIssue[] = [];
		let nextDuplicates: DuplicateDocumentMatch[] = [];
		if (onValidateStaged) {
			const report = await onValidateStaged(intake);
			nextDraft = {
				...report.sanitized,
				documents: coalesceStaged1099BDocuments(report.sanitized.documents)
			};
			nextIssues = report.issues;
			nextDuplicates =
				report.duplicates && report.duplicates.length > 0
					? report.duplicates
					: detectDuplicateStagedDocuments(nextDraft.documents, effectiveExistingDocs);
		} else {
			const localIssues: ValidationIssue[] = [];
			const ssnPattern = /\b\d{3}-\d{2}-\d{4}\b/;
			const coalescedDocs = coalesceStaged1099BDocuments(intake.documents);
			for (const doc of coalescedDocs) {
				for (const [k, v] of Object.entries(doc.boxes)) {
					if (ssnPattern.test(v)) {
						doc.boxes[k] = '[SSN-REDACTED]';
						localIssues.push({
							severity: 'warning',
							field: `${doc.kind}.${k}`,
							message: 'Stripped SSN-shaped value from extracted box.'
						});
					}
				}
			}
			nextDraft = { ...intake, documents: coalescedDocs };
			nextDuplicates = detectDuplicateStagedDocuments(coalescedDocs, effectiveExistingDocs);
			for (const dup of nextDuplicates) {
				localIssues.push({
					severity: 'warning',
					field: `documents[${dup.staged_index}]`,
					message: dup.reason
				});
			}
			nextIssues = localIssues;
		}
		stagedDraft = nextDraft;
		validationIssues = nextIssues;
		duplicateMatches = nextDuplicates;
		if (!preserveSkipped) {
			const autoSkip = new Set<number>();
			for (const dup of nextDuplicates) {
				if (dup.confidence === 'exact') {
					autoSkip.add(dup.staged_index);
				}
			}
			skippedDocIndices = autoSkip;
		}
	}

	function toggleSkipDocument(docIndex: number) {
		const next = new Set(skippedDocIndices);
		if (next.has(docIndex)) {
			next.delete(docIndex);
		} else {
			next.add(docIndex);
		}
		skippedDocIndices = next;
	}

	async function removeStaged1099BLine(docIndex: number, lineIndex: number) {
		if (!stagedDraft) return;
		const doc = stagedDraft.documents[docIndex];
		if (!doc || doc.kind.toLowerCase() !== '1099-b') return;
		const summary = summarize1099BDocument(doc.boxes);
		if (summary.lineCount <= 1) {
			await removeStagedDocument(docIndex);
			return;
		}
		const remaining = summary.lines.filter((_, i) => i !== lineIndex);
		const rebuilt: Record<string, string> = {};
		const payer = doc.boxes.payer ?? doc.boxes.payer_name ?? '';
		if (payer.trim()) rebuilt.payer = payer.trim();
		if (doc.boxes.records_complete) rebuilt.records_complete = doc.boxes.records_complete;
		if (doc.boxes.wash_sale_reviewed) rebuilt.wash_sale_reviewed = doc.boxes.wash_sale_reviewed;
		const writeLine = (line: (typeof remaining)[number], prefix: string) => {
			const put = (k: string, v: string | undefined) => {
				const clean = (v ?? '').trim();
				if (clean) rebuilt[`${prefix}${k}`] = clean;
			};
			put('entry_mode', line.entry_mode);
			put('1a', line.box1a_description);
			put('1b', line.box1b_date_acquired);
			put('1c', line.box1c_date_sold);
			put('1d', line.box1d_proceeds);
			put('1e', line.box1e_basis);
			put('correct_basis', line.correct_basis);
			put('1f', line.box1f_market_discount);
			put('1g', line.box1g_wash_sale);
			put('2', line.box2_term);
			put('4', line.box4_withholding);
			if (line.box5_noncovered === 'true') put('5', 'true');
			else if (line.box5_noncovered === 'false') put('5', 'false');
			if (line.box12_basis_reported === 'true') put('12', 'true');
			else if (line.box12_basis_reported === 'false') put('12', 'false');
			put('16', line['16']);
		};
		if (remaining.length === 1) {
			writeLine(remaining[0], '');
		} else {
			remaining.forEach((line, idx) => writeLine(line, `lines.${idx}.`));
		}
		doc.boxes = rebuilt;
		await revalidateStagedDraft();
	}

	function updateStagedOwner(docIndex: number, owner: string) {
		if (!stagedDraft) return;
		const doc = stagedDraft.documents[docIndex];
		if (!doc) return;
		doc.owner = owner;
	}

	function updateStagedBox(docIndex: number, boxKey: string, value: string) {
		if (!stagedDraft) return;
		const doc = stagedDraft.documents[docIndex];
		if (!doc) return;
		doc.boxes[boxKey] = value;
	}

	async function revalidateStagedDraft() {
		if (!stagedDraft) return;
		await loadStagedForReview($state.snapshot(stagedDraft), true);
	}

	async function removeStagedBox(docIndex: number, boxKey: string) {
		if (!stagedDraft) return;
		const doc = stagedDraft.documents[docIndex];
		if (!doc) return;
		const nextBoxes = { ...doc.boxes };
		delete nextBoxes[boxKey];
		doc.boxes = nextBoxes;
		await revalidateStagedDraft();
	}

	async function removeStagedDocument(docIndex: number) {
		if (!stagedDraft) return;
		stagedDraft.documents = stagedDraft.documents.filter((_, idx) => idx !== docIndex);
		const shifted = new Set<number>();
		for (const idx of skippedDocIndices) {
			if (idx < docIndex) shifted.add(idx);
			else if (idx > docIndex) shifted.add(idx - 1);
		}
		skippedDocIndices = shifted;
		await revalidateStagedDraft();
	}

	function updateStagedFact(factId: string, value: string) {
		if (!stagedDraft) return;
		stagedDraft.facts[factId] = value;
	}

	async function copyPromptToClipboard() {
		if (!generatedPrompt) return;
		try {
			await navigator.clipboard.writeText(generatedPrompt);
			copyNotice = 'Prompt copied to clipboard.';
		} catch {
			copyNotice = 'Select and copy the prompt text above manually.';
		}
	}

	async function handleApproveAndApply() {
		if (!stagedDraft) return;
		applyBusy = true;
		applyError = '';
		applySuccess = '';
		try {
			const docsToApply = stagedDraft.documents.filter((_, idx) => !skippedDocIndices.has(idx));
			const payload: StagedIntakeDraft = {
				...stagedDraft,
				documents: docsToApply
			};
			const appliedKinds = docsToApply.map((d) => d.kind);
			let appliedResult: { documents_added: number; facts_applied: number; kinds?: string[] };
			if (onApplyStaged) {
				const res = await onApplyStaged(payload);
				appliedResult = {
					documents_added: res.documents_added,
					facts_applied: res.facts_applied,
					kinds: appliedKinds
				};
				applySuccess = `Applied ${res.documents_added} document(s) and ${res.facts_applied} fact(s) to your return.`;
			} else {
				for (const doc of docsToApply) {
					await appState.addDocument({
						kind: doc.kind,
						owner: doc.owner,
						data: { ...doc.boxes }
					});
				}
				for (const [factId, val] of Object.entries(stagedDraft.facts)) {
					await appState.setFact(factId, val);
				}
				appliedResult = {
					documents_added: docsToApply.length,
					facts_applied: Object.keys(stagedDraft.facts).length,
					kinds: appliedKinds
				};
				applySuccess = `Applied ${appliedResult.documents_added} document(s) and ${appliedResult.facts_applied} fact(s) to your return.`;
			}
			stagedDraft = null;
			validationIssues = [];
			duplicateMatches = [];
			skippedDocIndices = new Set();
			pastedJson = '';
			await onApplied?.(appliedResult);
		} catch (err) {
			applyError = errorMessage(err);
		} finally {
			applyBusy = false;
		}
	}

	function handleDiscardStaged() {
		stagedDraft = null;
		validationIssues = [];
		duplicateMatches = [];
		skippedDocIndices = new Set();
		applyError = '';
	}
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<section class="ai-intake-card" aria-labelledby="ai-intake-title">
	<div class="card-header">
		<div class="card-header-copy">
			<h3 id="ai-intake-title" class="card-title">
				{focusFormLabel ? `Import ${focusFormLabel} with AI (BYOA)` : 'AI Document Intake (BYOA)'}
			</h3>
			<p class="card-desc">
				{#if focusFormLabel === 'Consolidated 1099'}
					Extract 1099-INT, 1099-DIV, 1099-B, and 1099-MISC boxes together from one consolidated
					brokerage statement using your own AI account, subscription CLI, or free web chat. Every
					draft is validated and reviewed by you before touching the return.
				{:else}
					Extract W-2, 1099, and 1098 boxes using your own AI account, subscription CLI, or free web
					chat. Every draft is validated and reviewed by you before touching the return.
				{/if}
			</p>
		</div>
		<button
			type="button"
			class="btn-secondary header-action-btn"
			onclick={openSettingsModal}
			aria-haspopup="dialog"
			aria-expanded={settingsOpen}
		>
			<Icon name="settings" size={14} />
			<span>AI Settings</span>
		</button>
	</div>

	{#if settings.configured}
		<div class="status-strip">
			<span class="meta-item">
				<strong>{savedProvider?.display_name ?? settings.provider_id}</strong>
			</span>
			{#if savedModelLabel}
				<span class="meta-sep" aria-hidden="true">·</span>
				<span class="meta-item">
					<strong>{savedModelLabel}</strong>
				</span>
			{/if}
			<span class="meta-sep" aria-hidden="true">·</span>
			<label class="inline-switch" for="ai-inline-pii-switch">
				<input
					id="ai-inline-pii-switch"
					type="checkbox"
					role="switch"
					class="t4a-switch"
					checked={settings.pseudonymize_pii}
					disabled={settingsSaving}
					onchange={handleQuickTogglePii}
				/>
				<span>PII Masking</span>
			</label>
			{#if settings.mcp_enabled}
				<span class="meta-sep" aria-hidden="true">·</span>
				<span class="meta-item is-active">MCP Access: <strong>Enabled</strong></span>
			{/if}
		</div>
	{/if}

	{#if settingsOpen}
		<div
			class="modal-backdrop"
			role="presentation"
			onclick={(e) => {
				if (e.target === e.currentTarget) closeSettingsModal();
			}}
		>
			<div
				class="settings-modal"
				role="dialog"
				aria-modal="true"
				aria-labelledby="ai-settings-modal-title"
			>
				<div class="modal-header">
					<div>
						<h4 id="ai-settings-modal-title" class="modal-title">AI Intake Settings</h4>
						<p class="card-desc">
							Choose how AI Document Intake runs on your machine. Credentials are encrypted locally.
						</p>
					</div>
					<button
						type="button"
						class="modal-close-btn"
						onclick={closeSettingsModal}
						disabled={settingsSaving}
						aria-label="Close AI Settings"
					>
						×
					</button>
				</div>

				<div class="modal-body">
					<div class="field-row">
						<div class="field-group">
							<label for="ai-provider-select" class="field-label">AI Provider</label>
							<select
								id="ai-provider-select"
								class="select-input"
								value={selectedProviderId}
								onchange={handleProviderChange}
								disabled={settingsSaving}
							>
								<optgroup label="Free Web Prompt (No API Key)">
									{#each freeWebGroups as provider (provider.id)}
										<option value={provider.id}>{provider.display_name}</option>
									{/each}
								</optgroup>
								<optgroup label="Direct API (Bring Your Own Key)">
									{#each apiGroups as provider (provider.id)}
										<option value={provider.id}>{provider.display_name}</option>
									{/each}
								</optgroup>
								<optgroup label="Desktop Subscription CLIs">
									{#each cliGroups as provider (provider.id)}
										<option value={provider.id}>{provider.display_name}</option>
									{/each}
								</optgroup>
							</select>
						</div>

						{#if !isFreePromptMode}
							<div class="field-group">
								<label for="ai-model-select" class="field-label">Model (optional)</label>
								<select
									id="ai-model-select"
									class="select-input"
									value={modelSelectValue}
									onchange={handleModelSelectChange}
									disabled={settingsSaving}
								>
									<option value="">{defaultModelOptionLabel(activeProvider)}</option>
									{#each activeProviderModels as modelOpt (modelOpt.id)}
										<option value={modelOpt.id}>{modelOpt.label}</option>
									{/each}
									<option value={CUSTOM_MODEL_SENTINEL}>Custom model…</option>
								</select>
								{#if customModelMode}
									<input
										id="ai-model-input"
										type="text"
										class="text-input"
										aria-label="Custom model ID"
										placeholder={activeProvider?.default_model
											? `e.g. ${activeProvider.default_model}`
											: 'Enter custom model ID'}
										bind:value={modelInput}
										disabled={settingsSaving}
									/>
								{/if}
							</div>
						{/if}
					</div>

					{#if isApiProvider}
						<div class="field-row">
							<div class="field-group">
								<label for="ai-api-key" class="field-label">
									API Key
									{#if settings.has_api_key}
										<span class="saved-badge">Saved (encrypted)</span>
									{/if}
								</label>
								<input
									id="ai-api-key"
									type="password"
									class="text-input"
									placeholder={settings.has_api_key ? 'Leave blank to keep saved key' : 'Paste API key'}
									bind:value={apiKeyInput}
									disabled={settingsSaving || clearApiKey}
									autocomplete="off"
								/>
								{#if settings.has_api_key}
									<label class="checkbox-row" for="ai-clear-key">
										<input
											id="ai-clear-key"
											type="checkbox"
											bind:checked={clearApiKey}
											disabled={settingsSaving}
										/>
										<span>Clear saved API key</span>
									</label>
								{/if}
							</div>

							{#if showBaseUrl}
								<div class="field-group">
									<label for="ai-base-url" class="field-label">Server Base URL</label>
									<input
										id="ai-base-url"
										type="url"
										class="text-input"
										placeholder="http://localhost:11434/v1"
										bind:value={baseUrlInput}
										disabled={settingsSaving}
									/>
								</div>
							{/if}
						</div>
					{/if}

					{#if isCliProvider}
						<div class="field-group">
							<label for="ai-cli-override" class="field-label">CLI Binary Override (optional)</label>
							<input
								id="ai-cli-override"
								type="text"
								class="text-input"
								placeholder="Leave blank to find on PATH"
								bind:value={cliOverrideInput}
								disabled={settingsSaving}
							/>
						</div>
					{/if}

					<div class="toggle-stack">
						<label class="checkbox-row" for="ai-pseudonymize-toggle">
							<input
								id="ai-pseudonymize-toggle"
								type="checkbox"
								role="switch"
								class="t4a-switch"
								bind:checked={pseudonymizePii}
								disabled={settingsSaving}
							/>
							<span>
								Pseudonymize names and redact SSNs/EINs before sending prompts (recommended)
							</span>
						</label>

						<label class="checkbox-row" for="ai-mcp-toggle">
							<input
								id="ai-mcp-toggle"
								type="checkbox"
								role="switch"
								class="t4a-switch"
								bind:checked={mcpEnabled}
								disabled={settingsSaving}
							/>
							<span>
								Allow local AI assistants to inspect privacy-safe return summaries & stage drafts over MCP (`t4a mcp`)
							</span>
						</label>
					</div>

					{#if settingsNotice}
						<p class="notice-ok" role="status">{settingsNotice}</p>
					{/if}
					{#if settingsError}
						<p class="notice-err" role="alert">{settingsError}</p>
					{/if}
				</div>

				<div class="modal-footer">
					<button
						type="button"
						class="btn-secondary"
						onclick={closeSettingsModal}
						disabled={settingsSaving}
					>
						Close
					</button>
					<button
						type="button"
						class="btn-primary"
						onclick={handleSaveSettings}
						disabled={settingsSaving}
					>
						{settingsSaving ? 'Saving...' : 'Save AI Settings'}
					</button>
				</div>
			</div>
		</div>
	{/if}

	<div class="intake-controls">
		<div class="inline-field-row">
			<label for="ai-doc-file-input" class="inline-field-label">Tax Statement Photo or PDF</label>
			<input
				id="ai-doc-file-input"
				type="file"
				accept="image/*,.pdf"
				capture="environment"
				multiple
				class="file-input"
				onchange={handleFileChange}
				disabled={extractBusy}
			/>
		</div>

		<div class="inline-field-row">
			<label for="ai-prompt-note" class="inline-field-label">Optional Note for AI</label>
			<input
				id="ai-prompt-note"
				type="text"
				class="text-input note-input"
				placeholder={focusFormLabel
					? `e.g. Extract ${focusFormLabel} boxes from this statement`
					: 'e.g. Box 12a is Roth 401(k) code AA; spouse W-2'}
				bind:value={promptNote}
				disabled={extractBusy}
			/>
			<button
				type="button"
				class="btn-primary"
				onclick={handleRunExtraction}
				disabled={extractBusy}
			>
				{#if extractBusy}
					Processing...
				{:else if isFreePromptMode}
					Build Copy/Paste AI Prompt
				{:else}
					Extract Draft with AI
				{/if}
			</button>
		</div>
	</div>

	{#if showActivityBubble}
		<div
			class="agent-thinking-bubble"
			class:is-running={extractBusy}
			class:is-error={!extractBusy && Boolean(extractError)}
			role="status"
			aria-live="polite"
			aria-label="AI extraction activity"
		>
			<div class="thinking-header">
				<div class="thinking-title-row">
					{#if extractBusy}
						<span class="thinking-dot" aria-hidden="true"></span>
						<span class="thinking-heading">
							Thinking · {latestActivity?.message ?? 'Processing statement…'}
						</span>
					{:else if extractError}
						<span class="thinking-badge is-error" aria-hidden="true">!</span>
						<span class="thinking-heading">Agent trace · Extraction encountered an issue</span>
					{:else}
						<span class="thinking-badge is-done" aria-hidden="true">✓</span>
						<span class="thinking-heading">
							Agent trace · {latestActivity?.message ?? 'Extraction complete'}
						</span>
					{/if}
				</div>
				<div class="thinking-meta">
					<span class="thinking-elapsed tabular-nums">{formatElapsed(elapsedSec)}</span>
					{#if !extractBusy}
						<button
							type="button"
							class="thinking-clear-btn"
							onclick={clearActivityTrace}
							aria-label="Clear agent trace"
						>
							Clear
						</button>
					{/if}
				</div>
			</div>

			{#if activityLog.length > 0}
				<ul class="activity-feed" aria-label="Agent progress steps">
					{#each activityLog as entry (entry.id)}
						<li class="activity-row" class:is-error={entry.kind === 'error'}>
							<span class="activity-time tabular-nums">{formatElapsed(entry.elapsedSec)}</span>
							<span class="activity-kind kind-{entry.kind}">{entry.kind}</span>
							<span class="activity-msg">{entry.message}</span>
						</li>
					{/each}
				</ul>
			{/if}

			{#if intermediateRawOutput.trim().length > 0}
				<details class="intermediate-details" open={Boolean(extractError)}>
					<summary class="intermediate-summary">
						Intermediate output & raw response ({intermediateRawOutput.trim().length} chars)
					</summary>
					<pre class="intermediate-pre">{intermediateRawOutput}</pre>
				</details>
			{/if}
		</div>
	{/if}

	{#if extractError}
		<p class="banner-err" role="alert">{extractError}</p>
	{/if}

	{#if applySuccess}
		<p class="banner-ok" role="status" aria-live="polite">{applySuccess}</p>
	{/if}

	{#if isFreePromptMode || generatedPrompt}
		<div class="free-prompt-box" role="region" aria-label="Free Web Chat Prompt Workflow">
			{#if generatedPrompt}
				<div class="prompt-header">
					<span class="field-label">1. Copy this prompt into {activeProvider?.display_name}</span>
					<div class="prompt-actions">
						<button type="button" class="btn-secondary" onclick={copyPromptToClipboard}>
							Copy Prompt
						</button>
						{#if generatedTargetUrl}
							<a
								href={generatedTargetUrl}
								target="_blank"
								rel="noopener noreferrer"
								class="btn-link"
							>
								Open Chat
							</a>
						{/if}
					</div>
				</div>
				<textarea
					class="mono-textarea"
					rows="6"
					readonly
					value={generatedPrompt}
					aria-label="Generated AI intake prompt"
				></textarea>
				{#if copyNotice}
					<p class="hint-text" role="status">{copyNotice}</p>
				{/if}
			{/if}

			<div class="field-group">
				<label for="ai-paste-json" class="field-label">
					{generatedPrompt ? '2. Paste JSON Reply from AI Chat' : 'Or Paste AI Tax Summary JSON Directly'}
				</label>
				<textarea
					id="ai-paste-json"
					class="mono-textarea"
					rows="5"
					placeholder="Paste the JSON response copied from ChatGPT, Claude, or Gemini..."
					bind:value={pastedJson}
				></textarea>
			</div>

			<div class="action-row">
				<button
					type="button"
					class="btn-secondary"
					onclick={handleParsePastedJson}
					disabled={!pastedJson.trim()}
				>
					Review Pasted Draft
				</button>
			</div>
		</div>
	{/if}

	{#if stagedDraft}
		<div class="review-box" role="region" aria-label="Review Staged AI Draft">
			<div class="review-header">
				<h4 class="review-title">
					Review Extracted Draft (TY{stagedDraft.tax_year} via {stagedDraft.source_provider})
				</h4>
				{#if stagedDraft.documents.length > 1}
					<p class="card-desc">
						Extracted {stagedDraft.documents.length} forms ({draftUniqueKindsLabel}) — review each
						section or remove any you already entered before clicking Save.
					</p>
				{:else}
					<p class="card-desc">
						Verify every box against your statement before clicking Save.
					</p>
				{/if}
			</div>

			{#if validationIssues.length > 0}
				<ul class="issue-list" aria-label="Validation notices">
					{#each validationIssues as issue, idx (`${issue.field}-${idx}`)}
						<li class="issue-item" class:is-error={issue.severity === 'error'}>
							<code>{issue.field}</code>: {issue.message}
						</li>
					{/each}
				</ul>
			{/if}

			{#if duplicateMatches.length > 0}
				<div
					class="duplicate-draft-banner"
					role="status"
					data-testid="ai-draft-duplicate-banner"
				>
					<span class="exception2-draft-icon" aria-hidden="true">
						<Icon name="warning" size={15} />
					</span>
					<div>
						<strong>
							{#if exactDuplicateCount > 0}
								{skippedExactDuplicateCount} exact duplicate
								{skippedExactDuplicateCount === 1 ? 'form' : 'forms'} skipped automatically
							{:else}
								{possibleDuplicateCount} possible duplicate
								{possibleDuplicateCount === 1 ? 'form' : 'forms'} detected
							{/if}
						</strong>
						<p>
							{#if exactDuplicateCount > 0 && possibleDuplicateCount > 0}
								{exactDuplicateCount} exact match{exactDuplicateCount === 1 ? '' : 'es'} are skipped
								by default so re-importing does not duplicate your return, and
								{possibleDuplicateCount} possible match{possibleDuplicateCount === 1 ? '' : 'es'}
								should be checked before saving.
							{:else if exactDuplicateCount > 0}
								Matching forms already in your return are skipped by default. Use
								<em>Include anyway</em> on any card if you intentionally want a second copy.
							{:else}
								Review the flagged form{possibleDuplicateCount === 1 ? '' : 's'} below to confirm
								whether they are corrected versions or distinct statements.
							{/if}
						</p>
					</div>
				</div>
			{/if}

			{#if summarizedStaged1099BCount > 0}
				<div
					class="exception2-draft-warn"
					role="status"
					data-testid="ai-draft-1099b-exception2-warning"
				>
					<span class="exception2-draft-icon" aria-hidden="true">
						<Icon name="warning" size={15} />
					</span>
					<div>
						<strong>
							IRS Form 8949 Exception 2 ({summarizedStaged1099BCount} summarized Form 1099-B
							{summarizedStaged1099BCount === 1 ? 'entry' : 'entries'})
						</strong>
						<p>
							Non-direct sales (noncovered Box B/E or adjusted Box A/D) in summary mode or missing
							Boxes 1a/1b/1c (or using “Various”) print as <em>“See Attached Statement”</em> with
							Code <strong>M</strong> on Form 8949. You must attach your broker’s original Form
							1099-B transaction detail statement when mailing your paper return. (Covered Box A/D
							with no adjustments goes directly to Schedule D Lines 1a/8a without an attachment.)
						</p>
					</div>
				</div>
			{/if}

			{#if stagedDraft.documents.length > 0}
				<div class="draft-docs">
					{#each stagedDraft.documents as doc, docIdx (`${doc.kind}-${docIdx}`)}
						{@const dupMatch = duplicateByIndex.get(docIdx)}
						{@const isSkipped = skippedDocIndices.has(docIdx)}
						{@const isMulti1099B = doc.kind.toLowerCase() === '1099-b' && isMultiLine1099B(doc.boxes)}
						<div class="draft-doc-card" class:is-skipped={isSkipped}>
							<div class="draft-doc-head">
								<span class="kind-badge">{doc.kind.toUpperCase()}</span>
								{#if dupMatch}
									<span
										class="dup-pill"
										class:is-exact={dupMatch.confidence === 'exact'}
										class:is-skipped={isSkipped}
									>
										{dupMatch.confidence === 'exact'
											? isSkipped
												? 'Duplicate — skipped'
												: 'Duplicate — included'
											: 'Possible duplicate'}
									</span>
								{/if}
								<select
									class="owner-select"
									aria-label={`${doc.kind} owner`}
									value={doc.owner || 'taxpayer'}
									disabled={isSkipped}
									onchange={(e) =>
										updateStagedOwner(docIdx, (e.currentTarget as HTMLSelectElement).value)}
								>
									<option value="taxpayer">{ownerLabels?.taxpayer ?? 'You (Taxpayer)'}</option>
									<option value="spouse">{ownerLabels?.spouse ?? 'Spouse'}</option>
									<option value="joint">{ownerLabels?.joint ?? 'Joint'}</option>
								</select>
								{#if dupMatch}
									<button
										type="button"
										class="dup-toggle-btn"
										onclick={() => toggleSkipDocument(docIdx)}
										disabled={applyBusy}
									>
										{isSkipped ? 'Include anyway' : 'Skip duplicate'}
									</button>
								{/if}
								<button
									type="button"
									class="remove-box-btn remove-doc-btn"
									onclick={() => removeStagedDocument(docIdx)}
									aria-label={`Remove ${doc.kind} document`}
									title="Remove form from draft"
									disabled={applyBusy}
								>
									<Icon name="trash" size={13} />
								</button>
							</div>
							{#if dupMatch}
								<p class="dup-reason">{dupMatch.reason}</p>
							{/if}
							{#if !isSkipped}
								{#if doc.confidence_notes.length > 0}
									<ul class="notes-list">
										{#each doc.confidence_notes as note, nIdx (`${docIdx}-${nIdx}`)}
											<li>{note}</li>
										{/each}
									</ul>
								{/if}
								{#if isMulti1099B}
									{@const bSummary = summarize1099BDocument(doc.boxes)}
									<div class="multi-1099b-payer-row">
										<label class="multi-payer-label" for={`staged-1099b-payer-${docIdx}`}>
											Broker / payer
										</label>
										<input
											id={`staged-1099b-payer-${docIdx}`}
											type="text"
											class="text-input draft-payer-input"
											value={doc.boxes.payer ?? doc.boxes.payer_name ?? ''}
											oninput={(e) =>
												updateStagedBox(docIdx, 'payer', (e.target as HTMLInputElement).value)}
											onchange={revalidateStagedDraft}
										/>
										<span class="multi-line-count">
											{bSummary.lineCount} transactions · Total proceeds {formatMoney(
												(Number(bSummary.totalProceedsCents) / 100).toFixed(2)
											)}
										</span>
									</div>
									<div class="multi-table-wrap">
										<table class="draft-table multi-1099b-table">
											<thead>
												<tr>
													<th>Description</th>
													<th>Acquired</th>
													<th>Sold</th>
													<th class="num-col">Proceeds</th>
													<th class="num-col">Basis</th>
													<th>Term / Category</th>
													<th class="box-action-col"><span class="sr-only">Actions</span></th>
												</tr>
											</thead>
											<tbody>
												{#each bSummary.lines as line, lIdx (`${docIdx}-line-${lIdx}`)}
													{@const basisStr = line.correct_basis || line.box1e_basis}
													<tr>
														<td>
															{line.entry_mode === 'summary'
																? 'Category summary'
																: line.box1a_description || `Line ${lIdx + 1}`}
														</td>
														<td class="tabular-nums">{line.box1b_date_acquired || '—'}</td>
														<td class="tabular-nums">{line.box1c_date_sold || '—'}</td>
														<td class="num-col tabular-nums">
															{line.box1d_proceeds ? formatMoney(line.box1d_proceeds) : '—'}
														</td>
														<td class="num-col tabular-nums">
															{basisStr ? formatMoney(basisStr) : '—'}
														</td>
														<td>{format1099BCategoryBadge(line)}</td>
														<td class="box-action-col">
															<button
																type="button"
																class="remove-box-btn"
																onclick={() => removeStaged1099BLine(docIdx, lIdx)}
																aria-label={`Remove transaction line ${lIdx + 1} from ${doc.kind}`}
																title="Remove transaction line"
															>
																<Icon name="trash" size={13} />
															</button>
														</td>
													</tr>
												{/each}
											</tbody>
										</table>
									</div>
								{:else}
									<table class="draft-table">
										<thead>
											<tr>
												<th>Box</th>
												<th>Value</th>
												<th class="box-action-col"><span class="sr-only">Actions</span></th>
											</tr>
										</thead>
										<tbody>
											{#each sortBoxEntries(doc.boxes) as [boxKey, boxValue] (`${docIdx}-${boxKey}`)}
												{@const boxDesc = describeDocumentBox(doc.kind, boxKey)}
												<tr>
													<td class="box-key">
														<code>{boxKey}</code>
														{#if boxDesc}
															<span class="box-key-desc">{boxDesc}</span>
														{/if}
													</td>
													<td class="box-value-col">
														<input
															type="text"
															class="text-input draft-value-input tabular-nums"
															value={boxValue}
															aria-label={`${doc.kind} box ${boxKey}`}
															oninput={(e) =>
																updateStagedBox(
																	docIdx,
																	boxKey,
																	(e.target as HTMLInputElement).value
																)}
															onchange={revalidateStagedDraft}
														/>
													</td>
													<td class="box-action-col">
														<button
															type="button"
															class="remove-box-btn"
															onclick={() => removeStagedBox(docIdx, boxKey)}
															aria-label={`Remove ${doc.kind} box ${boxKey}`}
															title="Remove box"
														>
															<Icon name="trash" size={13} />
														</button>
													</td>
												</tr>
											{/each}
										</tbody>
									</table>
								{/if}
							{/if}
						</div>
					{/each}
				</div>
			{/if}

			{#if Object.keys(stagedDraft.facts).length > 0}
				<div class="draft-doc-card">
					<div class="draft-doc-head">
						<span class="kind-badge">FACTS</span>
					</div>
					<table class="draft-table">
						<thead>
							<tr>
								<th>Fact ID</th>
								<th>Value</th>
							</tr>
						</thead>
						<tbody>
							{#each sortBoxEntries(stagedDraft.facts) as [factId, factValue] (factId)}
								<tr>
									<td class="box-key"><code>{factId}</code></td>
									<td class="box-value-col">
										<input
											type="text"
											class="text-input draft-value-input tabular-nums"
											value={factValue}
											aria-label={`Fact ${factId}`}
											oninput={(e) =>
												updateStagedFact(factId, (e.target as HTMLInputElement).value)}
										/>
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
			{/if}

			{#if stagedDraft.notes.length > 0}
				<div class="draft-notes-box" role="status" aria-label="Extraction notes">
					{#if !hasDraftItems}
						<p class="empty-draft-heading">
							No {focusFormLabel ? `Form ${focusFormLabel}` : 'tax form'} activity to import
						</p>
					{/if}
					<ul class="notes-list">
						{#each stagedDraft.notes as note, nIdx (`draft-note-${nIdx}`)}
							<li>{note}</li>
						{/each}
					</ul>
				</div>
			{:else if !hasDraftItems}
				<div class="draft-notes-box" role="status" aria-label="Extraction notes">
					<p class="empty-draft-heading">
						No {focusFormLabel ? `Form ${focusFormLabel}` : 'tax form'} activity found in this
						statement
					</p>
					<p class="empty-draft-copy">
						All lines for this form were blank or $0.00, or the statement does not contain this
						form. To extract other forms from a consolidated PDF (such as 1099-DIV or 1099-INT),
						use <strong>AI &amp; File Imports</strong>.
					</p>
				</div>
			{/if}

			<div class="review-actions">
				<button
					type="button"
					class="btn-secondary"
					onclick={handleDiscardStaged}
					disabled={applyBusy}
				>
					Discard
				</button>
				<button
					type="button"
					class="btn-primary"
					onclick={handleApproveAndApply}
					disabled={applyBusy ||
						!hasActiveDraftItems ||
						validationIssues.some((i) => i.severity === 'error')}
				>
					<Icon name="save" size={14} />
					<span>{applyBusy ? 'Saving...' : 'Save'}</span>
				</button>
			</div>

			{#if applyError}
				<p class="banner-err" role="alert">{applyError}</p>
			{/if}
		</div>
	{/if}
</section>

<style>
	.agent-thinking-bubble {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding: var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface-sunken);
	}

	.agent-thinking-bubble.is-running {
		border-color: var(--info-border);
		background: var(--info-bg);
	}

	.agent-thinking-bubble.is-error {
		border-color: var(--danger-border);
	}

	.thinking-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.thinking-title-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-width: 0;
		flex: 1 1 220px;
	}

	.thinking-dot {
		width: 9px;
		height: 9px;
		border-radius: 999px;
		background: var(--info);
		flex-shrink: 0;
		animation: thinking-pulse 1.2s ease-in-out infinite;
	}

	@keyframes thinking-pulse {
		0%,
		100% {
			opacity: 1;
			transform: scale(1);
		}
		50% {
			opacity: 0.35;
			transform: scale(0.8);
		}
	}

	.thinking-badge {
		width: 18px;
		height: 18px;
		border-radius: 999px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 11px;
		font-weight: 700;
		flex-shrink: 0;
	}

	.thinking-badge.is-done {
		background: var(--refund-bg);
		color: var(--refund);
		border: 1px solid var(--refund-border);
	}

	.thinking-badge.is-error {
		background: var(--danger-bg);
		color: var(--danger);
		border: 1px solid var(--danger-border);
	}

	.thinking-heading {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.thinking-meta {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.thinking-elapsed {
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		font-family: var(--font-mono);
	}

	.thinking-clear-btn {
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-secondary);
		border-radius: var(--radius-sm);
		padding: 2px 8px;
		font-size: var(--text-2xs);
		cursor: pointer;
	}

	.thinking-clear-btn:hover {
		color: var(--text-primary);
		border-color: var(--border-strong);
	}

	.activity-feed {
		margin: 0;
		padding: var(--space-1-5) 0 0;
		list-style: none;
		border-top: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		gap: 4px;
		max-height: 160px;
		overflow-y: auto;
	}

	.activity-row {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.activity-row.is-error {
		color: var(--danger);
	}

	.activity-time {
		font-family: var(--font-mono);
		color: var(--text-muted);
		flex-shrink: 0;
	}

	.activity-kind {
		font-family: var(--font-mono);
		font-size: 10px;
		text-transform: uppercase;
		padding: 0 5px;
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.activity-kind.kind-thinking {
		color: var(--info);
		border-color: var(--info-border);
	}

	.activity-kind.kind-completed {
		color: var(--refund);
		border-color: var(--refund-border);
	}

	.activity-kind.kind-error {
		color: var(--danger);
		border-color: var(--danger-border);
	}

	.activity-msg {
		min-width: 0;
		word-break: break-word;
	}

	.intermediate-details {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-1-5);
	}

	.intermediate-summary {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		user-select: none;
	}

	.intermediate-summary:hover {
		color: var(--text-primary);
	}

	.intermediate-pre {
		margin: var(--space-2) 0 0;
		padding: var(--space-2-5);
		max-height: 220px;
		overflow: auto;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		line-height: 1.45;
		white-space: pre-wrap;
		word-break: break-word;
	}

	.box-action-col {
		width: 32px;
		padding-right: 0;
		text-align: center;
	}

	.remove-box-btn {
		width: 24px;
		height: 24px;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: 0.9rem;
		line-height: 1;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}

	.remove-box-btn:hover {
		color: var(--danger);
		border-color: var(--danger-border);
		background: var(--danger-bg);
	}

	.sr-only {
		position: absolute;
		width: 1px;
		height: 1px;
		padding: 0;
		margin: -1px;
		overflow: hidden;
		clip: rect(0, 0, 0, 0);
		white-space: nowrap;
		border: 0;
	}

	.owner-select {
		width: auto;
		min-width: 7.5rem;
		padding: 2px 8px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-family: var(--font-sans);
	}

	.ai-intake-card {
		min-width: 0;
		max-width: 100%;
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-3-5) var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.card-header {
		display: flex;
		justify-content: space-between;
		align-items: flex-start;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.card-header-copy {
		flex: 1 1 260px;
		min-width: 0;
	}

	.header-action-btn {
		flex-shrink: 0;
		gap: 6px;
	}

	.card-title,
	.review-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.card-desc {
		margin: var(--space-0-5) 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.status-strip {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		padding-bottom: var(--space-2);
		border-bottom: 1px solid var(--border-subtle);
	}

	.meta-item strong {
		color: var(--text-primary);
		font-weight: 600;
	}

	.meta-item.is-active,
	.meta-item.is-active strong {
		color: var(--info);
	}

	.meta-sep {
		color: var(--border-strong);
	}

	.inline-switch {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		color: var(--text-secondary);
		font-weight: 500;
		cursor: pointer;
	}

	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 110;
		background: rgba(15, 23, 42, 0.56);
		display: grid;
		place-items: center;
		padding: var(--space-4);
	}

	.settings-modal {
		width: 100%;
		max-width: 36rem;
		max-height: min(90vh, 720px);
		overflow-y: auto;
		background: var(--bg-surface);
		color: var(--text-primary);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-xl);
		box-shadow: var(--shadow-lg);
		padding: var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
	}

	.modal-title {
		margin: 0;
		font-size: var(--text-lg);
		font-weight: 700;
		color: var(--text-primary);
	}

	.modal-close-btn {
		width: 32px;
		height: 32px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: 1.15rem;
		line-height: 1;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}

	.modal-close-btn:hover:not(:disabled) {
		border-color: var(--border-strong);
		color: var(--text-primary);
	}

	.modal-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.modal-footer {
		display: flex;
		justify-content: flex-end;
		align-items: center;
		gap: var(--space-2);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.free-prompt-box,
	.review-box {
		min-width: 0;
		max-width: 100%;
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.intake-controls {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.inline-field-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.inline-field-label {
		flex: 0 0 162px;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.note-input {
		flex: 1 1 220px;
		max-width: 24rem;
		width: auto;
	}

	.field-row {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: var(--space-3);
	}

	.field-group {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.field-label {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.saved-badge {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--refund);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		border-radius: var(--radius-sm);
		padding: 1px 6px;
	}

	.text-input,
	.select-input,
	.mono-textarea {
		width: 100%;
		min-width: 0;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-family: var(--font-mono);
	}

	.select-input {
		font-family: var(--font-sans);
	}

	.file-input {
		flex: 0 1 24rem;
		width: auto;
		max-width: 100%;
		min-width: 0;
		padding: 3px var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		font-family: var(--font-sans);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		cursor: pointer;
	}

	.file-input::file-selector-button,
	.file-input::-webkit-file-upload-button {
		margin-right: var(--space-2);
		padding: var(--space-1) var(--space-2-5);
		min-height: 26px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
		font-family: var(--font-sans);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: border-color 0.14s ease, color 0.14s ease, background-color 0.14s ease;
	}

	@media (max-width: 640px) {
		.inline-field-label {
			flex-basis: 100%;
		}
		.note-input,
		.file-input {
			flex-basis: 100%;
			max-width: 100%;
		}
		.draft-table {
			align-self: stretch;
			width: 100%;
		}
		.box-key {
			white-space: normal;
			word-break: break-word;
			padding-right: var(--space-2);
		}
		.box-value-col,
		.draft-value-input {
			width: 100%;
			max-width: 100%;
		}
	}

	.file-input::file-selector-button:hover,
	.file-input::-webkit-file-upload-button:hover {
		border-color: var(--primary);
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.file-input:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}

	.action-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-start;
		gap: var(--space-2);
	}

	.hint-text {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.toggle-stack {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.checkbox-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.prompt-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.review-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--space-2);
	}

	.prompt-header {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.btn-primary {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-1-5);
		align-self: flex-start;
		width: auto;
		min-height: 32px;
		padding: var(--space-1-5) var(--space-3-5);
		border: none;
		border-radius: var(--radius-md);
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-xs);
		font-weight: 600;
		white-space: nowrap;
		cursor: pointer;
		transition: background-color 0.14s ease;
	}

	.btn-primary:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-primary:disabled,
	.btn-secondary:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.btn-secondary,
	.btn-link {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		align-self: flex-start;
		width: auto;
		min-height: 32px;
		padding: var(--space-1-5) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		white-space: nowrap;
		cursor: pointer;
		text-decoration: none;
		transition: border-color 0.14s ease, color 0.14s ease, background-color 0.14s ease;
	}

	.btn-secondary:hover:not(:disabled),
	.btn-link:hover {
		border-color: var(--primary);
		color: var(--primary);
	}

	.banner-err,
	.notice-err {
		margin: 0;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		color: var(--error);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.banner-ok,
	.notice-ok {
		margin: 0;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--refund-border);
		background: var(--refund-bg);
		color: var(--refund);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.issue-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.issue-item {
		padding: var(--space-2);
		border-radius: var(--radius-sm);
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.issue-item.is-error {
		border-color: var(--error-border);
		background: var(--error-bg);
		color: var(--error);
	}

	.draft-docs {
		min-width: 0;
		max-width: 100%;
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.exception2-draft-warn {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		background: var(--warning-bg);
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-primary);
	}

	.exception2-draft-icon {
		display: inline-flex;
		align-items: center;
		color: var(--warning);
		margin-top: 2px;
		flex-shrink: 0;
	}

	.exception2-draft-warn strong {
		color: var(--warning);
	}

	.exception2-draft-warn p {
		margin: 2px 0 0;
	}

	.draft-doc-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.draft-doc-head {
		display: flex;
		gap: var(--space-2);
		align-items: center;
	}

	.remove-doc-btn {
		margin-left: auto;
	}

	.kind-badge {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.notes-list {
		margin: 0;
		padding-left: var(--space-4);
		font-size: var(--text-2xs);
		color: var(--text-secondary);
	}

	.draft-notes-box {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
	}

	.empty-draft-heading {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.empty-draft-copy {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.draft-table {
		align-self: flex-start;
		width: auto;
		max-width: 100%;
		border-collapse: collapse;
		font-size: var(--text-xs);
	}

	.draft-table th {
		text-align: left;
		color: var(--text-muted);
		font-weight: 600;
		padding: var(--space-1) var(--space-2) var(--space-1-5) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.draft-table td {
		padding: var(--space-1) var(--space-2) var(--space-1) 0;
		vertical-align: middle;
	}

	.draft-table tbody tr:not(:last-child) td {
		border-bottom: 1px solid var(--border-subtle);
	}

	.box-key {
		width: auto;
		max-width: 15.5rem;
		white-space: nowrap;
		padding-right: var(--space-4);
		color: var(--text-secondary);
	}

	.box-key code {
		font-family: var(--font-mono);
		font-weight: 600;
		color: var(--text-primary);
	}

	.box-key-desc {
		display: block;
		margin-top: 1px;
		font-size: var(--text-2xs);
		color: var(--text-muted);
		white-space: normal;
		line-height: 1.3;
	}

	.box-value-col {
		width: 19rem;
		max-width: 19rem;
	}

	.draft-value-input {
		width: 100%;
		max-width: 19rem;
		padding: var(--space-1-5) var(--space-2-5);
	}

	.duplicate-draft-banner {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		border-radius: var(--radius-md);
		background: var(--warning-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.duplicate-draft-banner strong {
		display: block;
		margin-bottom: 2px;
	}

	.duplicate-draft-banner p {
		margin: 0;
		color: var(--text-secondary);
	}

	.draft-doc-card {
		min-width: 0;
		max-width: 100%;
		overflow: hidden;
	}

	.draft-doc-head {
		flex-wrap: wrap;
	}

	.draft-doc-card.is-skipped {
		background: var(--bg-surface-sunken);
		border-color: var(--border-default);
	}

	.dup-pill {
		display: inline-flex;
		align-items: center;
		white-space: nowrap;
		padding: 1px 7px;
		border-radius: var(--radius-sm);
		font-size: var(--text-2xs);
		font-weight: 600;
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		color: var(--warning);
	}

	.dup-pill.is-exact.is-skipped {
		border-color: var(--border-default);
		background: var(--bg-surface);
		color: var(--text-secondary);
	}

	.dup-toggle-btn {
		white-space: nowrap;
		padding: 3px 9px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-2xs);
		font-weight: 600;
		cursor: pointer;
	}

	.dup-toggle-btn:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
		border-color: var(--accent);
	}

	.dup-reason {
		margin: 0;
		padding: 0 var(--space-3) var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.multi-1099b-payer-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: 0 var(--space-3) var(--space-2);
	}

	.multi-payer-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.draft-payer-input {
		width: auto;
		min-width: min(18rem, 100%);
		max-width: min(24rem, 100%);
		padding: var(--space-1) var(--space-2);
	}

	.multi-line-count {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.multi-table-wrap {
		display: block;
		width: 100%;
		min-width: 0;
		max-width: 100%;
		overflow-x: auto;
	}

	.multi-1099b-table th.num-col,
	.multi-1099b-table td.num-col {
		text-align: right;
	}

	@media (max-width: 640px) {
		.multi-1099b-table {
			width: 100%;
			display: block;
		}
		.multi-1099b-table thead {
			display: none;
		}
		.multi-1099b-table tbody {
			display: flex;
			flex-direction: column;
		}
		.multi-1099b-table tr {
			display: flex;
			flex-wrap: wrap;
			align-items: center;
			gap: var(--space-1) var(--space-2);
			padding: var(--space-2) var(--space-2-5);
			border-bottom: 1px solid var(--border-subtle);
		}
		.multi-1099b-table td {
			padding: 0;
			border: none;
			width: auto;
			text-align: left;
			font-size: var(--text-xs);
		}
		.multi-1099b-table td.num-col {
			text-align: left;
		}
		.multi-1099b-table td:first-child {
			font-weight: 600;
			color: var(--text-primary);
			flex: 1 1 auto;
		}
		.multi-1099b-table td.box-action-col {
			margin-left: auto;
			width: auto;
		}
	}
</style>
