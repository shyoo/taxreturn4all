import type {
	AgentAttachmentInput,
	AgentProgressEvent,
	AmendInputs,
	AmendReturnView,
	ApplyStagedIntakeResult,
	AutoSaveResult,
	AutoSaveSettings,
	AutoSaveSettingsUpdate,
	AutoSaveSettingsUpdateResult,
	BlankCacheEntry,
	CarryoverHistory,
	Delta,
	Diagnostic,
	Explanation,
	ExportFormPreview,
	ExportPdfBytesResult,
	ExportPdfResult,
	ExtractOutcomePayload,
	FactId,
	FactValue,
	FormView,
	GroupChange,
	HistorySnapshotMeta,
	Import1099bResult,
	ImportPriorReturnResult,
	InterviewPage,
	LineId,
	PdfDocumentPreviewResult,
	ProviderMetaOption,
	PublicAgentSettings,
	RestoredHistoryResult,
	ResumeState,
	ReturnHandle,
	SettingsUpdatePayload,
	StagedIntakeDraft,
	StateFormMeta,
	StateMeta,
	Summary,
	TaxDocument,
	UpdateCheckResult,
	UpdateSettings,
	ValidationReport,
	YearOverYearComparison
} from './types';

export interface EngineClient {
	addGroupInstance(params: { group: string }): Promise<GroupChange>;
	removeGroupInstance(params: { group: string; index: number }): Promise<GroupChange>;
	listJurisdictions(params?: { tax_year?: number }): Promise<StateMeta[]>;
	listForms(): Promise<StateFormMeta[]>;
	newReturn(params: { tax_year: number; states: string[] }): Promise<ReturnHandle>;
	openReturn(params: { path: string; passphrase?: string }): Promise<ReturnHandle>;
	openReturnBytes?(params: { bytes_base64: string; passphrase?: string }): Promise<ReturnHandle>;
	saveReturn(params: { path: string; passphrase?: string; resume?: ResumeState }): Promise<void>;
	saveReturnBytes?(params?: { passphrase?: string; resume?: ResumeState }): Promise<string>;
	getDefaultSaveDir?(): Promise<string>;
	getAutoSaveSettings?(): Promise<AutoSaveSettings>;
	saveAutoSaveSettings?(update: AutoSaveSettingsUpdate): Promise<AutoSaveSettingsUpdateResult>;
	autosaveReturn?(params?: {
		path?: string;
		passphrase?: string;
		resume?: ResumeState;
		force?: boolean;
	}): Promise<AutoSaveResult>;
	listHistorySnapshots?(): Promise<HistorySnapshotMeta[]>;
	restoreHistorySnapshot?(params: {
		id: string;
		passphrase?: string;
	}): Promise<RestoredHistoryResult>;
	deleteHistorySnapshot?(params: { id: string }): Promise<{ deleted: boolean }>;
	clearHistorySnapshots?(): Promise<{ deleted_count: number }>;
	setUnsavedChanges?(dirty: boolean): Promise<void>;
	confirmCloseWindow?(): Promise<void>;
	getUpdateSettings?(): Promise<UpdateSettings>;
	saveUpdateSettings?(settings: UpdateSettings): Promise<UpdateSettings>;
	checkForUpdates?(currentVersionOverride?: string): Promise<UpdateCheckResult>;
	installUpdate?(params: {
		asset_name: string;
		asset_url: string;
		expected_sha256: string;
		install_kind: UpdateCheckResult['install_kind'];
	}): Promise<void>;
	openExternalUrl?(url: string): Promise<void>;
	setFact(params: { id: FactId; value: FactValue | null }): Promise<Delta>;
	addDocument(params: { kind: string; owner?: string; data: Record<string, string> }): Promise<Delta>;
	updateDocument?(doc: TaxDocument): Promise<Delta>;
	removeDocument(params: { doc_id: string }): Promise<Delta>;
	getInterview(params?: { section?: string }): Promise<InterviewPage>;
	getForm(params: { form: string }): Promise<FormView>;
	explain(params: { id: LineId }): Promise<Explanation>;
	getSummary(): Promise<Summary>;
	getDiagnostics(): Promise<Diagnostic[]>;
	listExportForms?(): Promise<ExportFormPreview[]>;
	exportPdf(params: { path: string }): Promise<ExportPdfResult>;
	exportPdfBytes?(): Promise<ExportPdfBytesResult>;
	comparePriorReturn(params: { path: string; passphrase?: string }): Promise<YearOverYearComparison>;
	previewPdfDocuments(params: { path: string }): Promise<PdfDocumentPreviewResult>;
	previewPdfDocumentsBytes?(params: { bytes_base64: string }): Promise<PdfDocumentPreviewResult>;
	import1099bCsvBytes?(params: {
		bytes_base64: string;
		start_index?: number;
		wash_sale_reviewed?: boolean;
	}): Promise<Import1099bResult>;
	importPriorReturnBytes?(params: {
		bytes_base64: string;
		filename?: string;
		passphrase?: string;
	}): Promise<ImportPriorReturnResult>;
	getCarryoverHistory?(): Promise<CarryoverHistory | null>;
	setCarryoverHistory?(history: CarryoverHistory | null): Promise<CarryoverHistory | null>;
	listAgentProviders?(): Promise<ProviderMetaOption[]>;
	getAgentSettings?(): Promise<PublicAgentSettings>;
	saveAgentSettings?(update: SettingsUpdatePayload): Promise<PublicAgentSettings>;
	extractDocumentWithAgent?(params: {
		provider_id?: string;
		prompt_note?: string;
		attachments: AgentAttachmentInput[];
		run_id?: string;
		onProgress?: (event: AgentProgressEvent) => void;
	}): Promise<ExtractOutcomePayload>;
	validateStagedIntake?(intake: StagedIntakeDraft): Promise<ValidationReport>;
	applyStagedIntake?(intake: StagedIntakeDraft): Promise<ApplyStagedIntakeResult>;
	listStateFormBlanks?(params: { jurisdiction: string }): Promise<BlankCacheEntry[]>;
	downloadStateFormBlank?(params: { source_id: string }): Promise<BlankCacheEntry>;
	computeAmendment?(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView>;
	computeAmendmentBytes?(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView>;
	exportAmendmentPdf?(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
		path: string;
	}): Promise<ExportPdfResult>;
	exportAmendmentPdfBytes?(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<ExportPdfBytesResult>;
}
