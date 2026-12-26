// Engine <-> UI contract types, mirroring docs/ENGINE_API.md exactly.

export type FactId = string; // e.g. "us.filing_status", "us.w2.0.box1"
export type LineId = string; // see docs/CONVENTIONS.md#line-identifiers
export type FactValue = string | boolean | number /* integers only: counts, years */ | { date: string };

export interface Delta {
	// returned by every mutation, so the UI updates without refetching
	changed: { id: LineId; value: string | null }[];
	summary: Summary;
	diagnostics_changed: boolean;
}

export interface SummaryJurisdiction {
	id: 'us' | string;
	label: string;
	refund_or_owed: string; /* +refund, -owed */
	total_tax: string;
	agi?: string;
}

export interface Summary {
	jurisdictions: SummaryJurisdiction[];
}

export interface InterviewPage {
	section: string;
	title: string;
	progress: { done: number; total: number };
	questions: Question[]; // only those relevant given current facts
	groups: RepeatGroup[];
	next?: string;
	prev?: string;
}

export interface RepeatGroup {
	group: string; // concrete path for add/remove: "us.edu.student", "us.schc", "us.schc.1.vehicle", "us.rental.property"
	kind: string; // "us.person" | "us.edu.student" | "us.schc" | "us.schc.vehicle" | "us.rental.property"
	label: string; // "Household person" | "Student" | "Business" | "Vehicle" | "Rental property"
	help: string;
	citation: string;
	count: number;
	max: number;
	can_add: boolean;
	instances: RepeatInstance[];
}

export interface RepeatInstance {
	index: number; // zero-based; facts use it: us.schc.<index>.*
	id: string; // `${group}.${index}`, e.g. "us.schc.1.vehicle.0"
	title: string; // "Business 2"
	questions: Question[]; // relevant questions of this entry only
	groups: RepeatGroup[]; // nested lists (a business's vehicles)
	removable: boolean;
	blocked_by: FactId[]; // facts selecting this entry, e.g. "us.1099-nec.0.box1"
}

export interface GroupChange {
	group: string;
	index: number; // the added entry, or the removed one
	delta: Delta;
}

export type QuestionKind = 'money' | 'bool' | 'choice' | 'text' | 'date' | 'count' | 'document';

export interface QuestionChoice {
	value: string;
	label: string;
}

export interface Question {
	fact: FactId;
	kind: QuestionKind;
	label: string;
	help?: string;
	choices?: QuestionChoice[];
	value: FactValue | null;
	required: boolean;
	citation?: string;
	stage?: string;
	topic?: string;
	order?: number;
	advanced?: boolean;
	min?: number;
	max?: number;
}

export interface FormLine {
	id: LineId;
	label: string;
	value: string | null;
	computed: boolean;
}

export interface FormView {
	form: string;
	title: string;
	lines: FormLine[];
}

export interface ExplanationInput {
	id: LineId;
	label: string;
	value: string | null;
}

export interface ExplanationCitation {
	text: string;
	url?: string;
}

export interface Explanation {
	id: LineId;
	label: string;
	value: string | null;
	formula: string; // human-readable, e.g. "line 9 - line 10"
	inputs: ExplanationInput[];
	citations: ExplanationCitation[];
}

export type DiagnosticSeverity = 'error' | 'warning' | 'info' | 'unsupported';

export interface Diagnostic {
	severity: DiagnosticSeverity;
	message: string;
	ids: string[];
	citation?: string;
}

export interface ResumeState {
	screen?: string;
	interview_section?: string;
	guided_stage?: string;
	personal_step?: number;
	topic?: string;
	documents_section?: string;
	form?: string;
	selected_instances?: Record<string, number>;
	completed_sections?: string[];
	skipped_topics?: string[];
}

export interface ReturnHandle {
	id: string;
	tax_year: number;
	states: string[];
	resume?: ResumeState | null;
}

export type StateTaxRegime = 'no_income_tax' | 'flat' | 'progressive' | 'territory';

export interface StateFormMeta {
	id: string;
	label: string;
}

export interface StateMeta {
	code: string;
	display_name: string;
	tax_year: number;
	regime: StateTaxRegime;
	primary_form: string;
	supported_residencies: string[];
	forms: StateFormMeta[];
}

export interface ExportPdfResult {
	pages: number;
	forms: string[];
}

export interface W2DocumentData {
	employer_name: string;
	employer_ein: string;
	wages_tips: string;
	fed_withholding: string;
	ss_wages: string;
	ss_tax: string;
	medicare_wages: string;
	medicare_tax: string;
	state: string;
	state_wages: string;
	state_withholding: string;
}

export type DocumentOwner = 'taxpayer' | 'spouse' | 'joint';

export interface TaxDocument {
	id: string;
	kind: 'w2' | '1099-int' | '1099-div' | '1099-nec' | '1099-misc' | '1099-g' | '1099-r' | 'ssa-1099' | string;
	owner?: DocumentOwner | string;
	title: string;
	data: Record<string, string>;
}

export type ImportWarningKind =
	| 'missing_basis'
	| 'missing_proceeds'
	| 'missing_term'
	| 'ambiguous_date'
	| 'negative_amount'
	| 'conflicting_flags'
	| 'wash_sale_review_required'
	| 'unsupported_special_transaction'
	| 'pii_column_stripped'
	| 'row_column_count_mismatch'
	| 'carryover_row_limit_exceeded'
	| 'carryover_review_required';

export interface ImportWarning {
	kind: ImportWarningKind;
	lot_index?: number;
	row?: number;
	field?: string;
	message: string;
}

export interface CapitalLossYearRecord {
	tax_year: number;
	opening_short_term: string;
	opening_long_term: string;
	current_year_net_gain_or_loss: string;
	deducted_against_ordinary_income: string;
	ending_short_term: string;
	ending_long_term: string;
	source?: string | null;
}

export interface CapitalLossHistory {
	origin_year?: number | null;
	original_short_term_loss: string;
	original_long_term_loss: string;
	notes?: string | null;
	prior_years: CapitalLossYearRecord[];
}

export interface CharitableCarryoverHistoryItem {
	origin_year: number;
	category: string;
	original_amount: string;
	remaining_amount: string;
	notes?: string | null;
}

export interface RentalDepreciationHistory {
	property_index: number;
	purchase_date?: string | null;
	purchase_price: string;
	land_value: string;
	capital_improvements: string;
	converted_from_personal: boolean;
	fmv_at_conversion: string;
	land_fmv_at_conversion: string;
	building_basis: string;
	placed_in_service_year?: number | null;
	placed_in_service_month?: number | null;
	is_foreign: boolean;
	prior_depreciation: string;
	notes?: string | null;
}

export interface MortgagePointsHistory {
	points_index: number;
	label?: string | null;
	loan_type: string;
	points_date?: string | null;
	points_paid: string;
	is_reported: boolean;
	term_months: number;
	eligible_immediate_share: string;
	previously_deducted: string;
	payments_this_year: number;
	has_ended: boolean;
	is_same_lender_refinance: boolean;
	notes?: string | null;
}

export interface CarryoverHistory {
	capital_loss?: CapitalLossHistory | null;
	charitable: CharitableCarryoverHistoryItem[];
	digital_assets_answer?: boolean | null;
	rental_assets?: RentalDepreciationHistory[];
	mortgage_points?: MortgagePointsHistory[];
}

export interface CapitalLossCarryover {
	taxable_income: string;
	schd_l7: string;
	schd_l15: string;
	schd_l16: string;
	schd_l21: string;
	short_term_carryover: string;
	long_term_carryover: string;
}

export interface Import1099bResult {
	imported_lots: number;
	facts_applied: number;
	skipped_facts: string[];
	warnings: ImportWarning[];
	delta: Delta;
}

export interface ImportPriorReturnResult {
	prior_tax_year: number;
	facts_applied: number;
	skipped_facts: string[];
	capital_loss?: CapitalLossCarryover | null;
	charitable_count: number;
	rental_passive_count: number;
	asset_count: number;
	carryover_history?: CarryoverHistory | null;
	warnings: ImportWarning[];
	delta: Delta;
}

export type YoyCategory = 'income' | 'deductions' | 'tax_and_credits' | 'payments' | 'state';

export interface YearOverYearLine {
	id: LineId;
	label: string;
	category: YoyCategory;
	prior_value: string | null;
	current_value: string | null;
	delta: string | null;
}

export interface YearOverYearComparison {
	prior_tax_year: number;
	current_tax_year: number;
	lines: YearOverYearLine[];
}

export interface ExtractedPdfDocument {
	kind: 'w2' | '1099-int' | '1099-div' | '1099-nec' | '1099-r' | string;
	page: number;
	boxes: Record<string, string>;
	confidence_notes: string[];
}

export interface PdfDocumentPreviewResult {
	documents: ExtractedPdfDocument[];
	warnings: ImportWarning[];
}

export interface ExportFormPreview {
	jurisdiction: string;
	form: string;
	code: string;
	name: string;
	copies: number;
}

export interface ExportPdfBytesResult {
	bytes_base64: string;
	pages: number;
	forms: string[];
}

export interface BlankCacheEntry {
	source_id: string;
	jurisdiction: string;
	form: string;
	filename: string;
	sha256: string;
	url: string;
	cached: boolean;
	verified: boolean;
}

export type ProviderKindOption =
	| 'free_web_prompt'
	| 'http_api'
	| 'cli_subscription'
	| 'external_cli';

export interface ModelOption {
	id: string;
	label: string;
}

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

export interface AgentAttachmentInput {
	filename: string;
	mime_type: string;
	bytes_base64: string;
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
	warnings?: ImportWarning[];
}

export interface ValidationIssue {
	severity: 'error' | 'warning';
	field: string;
	message: string;
}

export type DuplicateConfidence = 'exact' | 'possible';

export interface DuplicateDocumentMatch {
	staged_index: number;
	existing_doc_id: string;
	existing_label: string;
	confidence: DuplicateConfidence;
	reason: string;
}

export interface ValidationReport {
	valid: boolean;
	sanitized: StagedIntakeDraft;
	warnings: ImportWarning[];
	issues: ValidationIssue[];
	duplicates?: DuplicateDocumentMatch[];
}

export type AgentProgressKind = 'status' | 'thinking' | 'output' | 'completed' | 'error';

export interface AgentProgressEvent {
	run_id: string;
	kind: AgentProgressKind;
	phase: string;
	message: string;
	detail?: string | null;
}

export type ExtractOutcomePayload =
	| { outcome: 'staged'; intake: StagedIntakeDraft; raw_text: string }
	| { outcome: 'prompt_for_user'; prompt: string; schema_json: string; target_url: string };

export interface ApplyStagedIntakeResult {
	documents_added: number;
	facts_applied: number;
	warnings: ImportWarning[];
	summary: Summary;
}

export interface AmendInputs {
	tax_paid_with_original?: string;
	additional_tax_paid?: string;
	extension_payment?: string | null;
	prior_overpayment_received?: string | null;
	apply_to_next_year_est?: string;
	explanation: string;
	qualifying_name?: string | null;
}

export interface AmendLine {
	line: string;
	label: string;
	col_a?: string | null;
	col_b?: string | null;
	col_c: string;
	citation: string;
}

export interface AmendReturnView {
	tax_year: number;
	filing_status_original: string;
	filing_status_amended: string;
	tax_method: string;
	lines: AmendLine[];
	amount_you_owe: string;
	overpayment: string;
	refund: string;
	applied_to_estimated_tax: string;
	dependents_children_counts: [number, number, number];
	dependents_other_counts: [number, number, number];
	explanation: string;
	mailing_address: string[];
	diagnostics: Diagnostic[];
	export_ready: boolean;
	export_blocked_reason?: string | null;
}

export type HistoryTrigger = 'auto' | 'manual';

export interface AutoSaveSettings {
	enabled: boolean;
	interval_secs: number;
	max_age_days: number;
	max_snapshots: number;
}

export interface AutoSaveSettingsUpdate {
	enabled?: boolean;
	interval_secs?: number;
	max_age_days?: number;
	max_snapshots?: number;
}

export interface AutoSaveSettingsUpdateResult {
	settings: AutoSaveSettings;
	pruned_count: number;
}

export interface HistorySnapshotMeta {
	id: string;
	created_at_ms: number;
	trigger: HistoryTrigger;
	tax_year: number;
	jurisdictions: string[];
	source_path?: string | null;
	return_key: string;
	encrypted_with_passphrase: boolean;
	size_bytes: number;
	content_sha256: string;
	file_name: string;
	fact_count: number;
	document_count: number;
}

export interface AutoSaveResult {
	saved_to_file: boolean;
	history_saved: boolean;
	snapshot?: HistorySnapshotMeta | null;
	pruned_count: number;
	autosaved_at_ms: number;
}

export interface RestoredHistoryResult {
	handle: ReturnHandle;
	snapshot: HistorySnapshotMeta;
}

export type InstallKind =
	| 'per_user_nsis'
	| 'portable'
	| 'system_readonly'
	| 'macos_app'
	| 'macos_readonly'
	| 'unsupported';

export interface UpdateSettings {
	auto_check: boolean;
}

export interface UpdateCheckResult {
	current_version: string;
	latest_version: string;
	update_available: boolean;
	release_url: string;
	release_notes: string;
	published_at?: string | null;
	asset_name?: string | null;
	asset_url?: string | null;
	asset_size?: number | null;
	asset_sha256?: string | null;
	install_kind: InstallKind;
	can_auto_install_no_uac: boolean;
	install_note: string;
}

export interface UpdateInstallProgress {
	stage: string;
	percent?: number | null;
	message: string;
}
