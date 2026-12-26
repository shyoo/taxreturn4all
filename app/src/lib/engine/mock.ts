import { MockGroups } from './mock-groups';
import { DEFAULT_AGENT_PROVIDERS } from './agentProviders';
import type { EngineClient } from './client';
import { fromBoxes } from './tauri';
import { base64ToBytes, bytesToBase64 } from '../util/bytes';
import {
	coalesceStaged1099BDocuments,
	detectDuplicateStagedDocuments
} from '../util/duplicateDocs';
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
	HistoryTrigger,
	Import1099bResult,
	ImportPriorReturnResult,
	ImportWarning,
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
	SummaryJurisdiction,
	TaxDocument,
	UpdateCheckResult,
	UpdateSettings,
	ValidationReport,
	YearOverYearComparison,
	YearOverYearLine
} from './types';
import { moneyToCents, centsToMoney, subMoney } from '../util/money';

const MOCK_FEDERAL_FORMS: StateFormMeta[] = [
	{ id: 'us.f1040', label: 'Form 1040 — U.S. Individual Income Tax Return' },
	{ id: 'us.sch1', label: 'Schedule 1 — Additional Income and Adjustments to Income' },
	{ id: 'us.sch2', label: 'Schedule 2 — Additional Taxes' },
	{ id: 'us.sch3', label: 'Schedule 3 — Additional Credits and Payments' },
	{ id: 'us.sche', label: 'Schedule E (Form 1040) — Supplemental Income and Loss' },
	{ id: 'us.f8582', label: 'Form 8582 — Passive Activity Loss Limitations' },
	{ id: 'us.f4562', label: 'Form 4562 — Depreciation and Amortization' },
	{ id: 'us.f8283', label: 'Form 8283 — Noncash Charitable Contributions' }
];

const MOCK_JURISDICTIONS_2025: StateMeta[] = [
	{
		code: 'ca',
		display_name: 'California',
		tax_year: 2025,
		regime: 'progressive',
		primary_form: 'ca.f540',
		supported_residencies: ['full_year_resident', 'part_year_resident', 'nonresident'],
		forms: [
			{ id: 'ca.f540', label: 'Form 540 — California Resident Income Tax Return' },
			{ id: 'ca.schca', label: 'Schedule CA (540) — California Adjustments' },
			{ id: 'ca.f540nr', label: 'Form 540NR — California Nonresident or Part-Year Resident Income Tax Return' },
			{ id: 'ca.schcanr', label: 'Schedule CA (540NR) — California Adjustments — Nonresidents or Part-Year Residents' },
			{ id: 'ca.f3801', label: 'Form FTB 3801 — Passive Activity Loss Limitations' },
			{ id: 'ca.f3885a', label: 'Form FTB 3885A — Depreciation and Amortization Adjustments' }
		]
	},
	{
		code: 'ny',
		display_name: 'New York',
		tax_year: 2025,
		regime: 'progressive',
		primary_form: 'ny.it201',
		supported_residencies: ['full_year_resident', 'part_year_resident', 'nonresident'],
		forms: [
			{ id: 'ny.it201', label: 'Form IT-201 — New York Resident Income Tax Return' },
			{ id: 'ny.it196', label: 'Form IT-196 — New York Resident, Nonresident, and Part-Year Resident Itemized Deductions' },
			{ id: 'ny.it225', label: 'Form IT-225 — New York State Modifications' },
			{ id: 'ny.it213', label: 'Form IT-213 — Claim for Empire State Child Credit' },
			{ id: 'ny.it214', label: 'Form IT-214 — Claim for Real Property Tax Credit' },
			{ id: 'ny.it215', label: 'Form IT-215 — Claim for Earned Income Credit' },
			{ id: 'ny.it216', label: 'Form IT-216 — Claim for Child and Dependent Care Credit' },
			{ id: 'ny.it272', label: 'Form IT-272 — Claim for College Tuition Credit or Itemized Deduction' },
			{ id: 'ny.y203', label: 'Form Y-203 — Yonkers Nonresident Earnings Tax Return' },
			{ id: 'ny.it112r', label: 'Form IT-112-R — New York State Resident Credit' },
			{ id: 'ny.it201att', label: 'Form IT-201-ATT — Other Tax Credits and Taxes' },
			{ id: 'ny.it203', label: 'Form IT-203 — Nonresident and Part-Year Resident Income Tax Return' },
			{ id: 'ny.it203b', label: 'Form IT-203-B — Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction' },
			{ id: 'ny.it203att', label: 'Form IT-203-ATT — Other Tax Credits and Taxes' },
			{ id: 'ny.it360_1', label: 'Form IT-360.1 — Change of City Resident Status' },
			{ id: 'ny.it2105_9', label: 'Form IT-2105.9 — Underpayment of Estimated Tax by Individuals and Fiduciaries' },
			{ id: 'ny.it209', label: 'Form IT-209 — Claim for Noncustodial Parent New York State Earned Income Credit' },
			{ id: 'ny.it227', label: 'Form IT-227 — New York State Voluntary Contributions' }
		]
	}
];

const SAMPLE_STATE_BLANKS: BlankCacheEntry[] = [
	{
		source_id: 'ftb.f540nr.2025',
		jurisdiction: 'ca',
		form: 'f540nr',
		filename: 'ftb.f540nr.2025.pdf',
		sha256: '00c5c7491e5a1dec521e8ae70b29b47558f1a81325674956319b468631c93c0b',
		url: 'https://www.ftb.ca.gov/forms/2025/2025-540nr.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'ildor.il1040.2025',
		jurisdiction: 'il',
		form: 'il1040',
		filename: 'ildor.il1040.2025.pdf',
		sha256: '7af662f99b31f6aa0d00df5ae93c2a50c4c15e01a0c1dcf5f722fc0bde0799cd',
		url: 'https://tax.illinois.gov/content/dam/soi/en/web/tax/forms/incometax/documents/currentyear/individual/il-1040.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'nys.blank.it203.2025',
		jurisdiction: 'ny',
		form: 'it203',
		filename: 'nys.blank.it203.2025.pdf',
		sha256: 'a3ded3e726ef2565aa1d63c31527b37b7729723a58b255ca3e3fc5518e77bda9',
		url: 'https://www.tax.ny.gov/pdf/2025/inc/it203_2025_fill_in.pdf',
		cached: false,
		verified: false
	}
];

const MOCK_PDF_STUB_BYTES = new TextEncoder().encode(
	'%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Count 0 /Kids [] >>\nendobj\nxref\n0 3\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \ntrailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n115\n%%EOF\n'
);

/**
 * Realistic in-memory mock engine with fictional taxpayer numbers.
 * Allows the entire UI to run fully interactive in a browser (npm run dev).
 */
export class MockEngine implements EngineClient {
	private facts = new Map<FactId, FactValue>();
	private documents: TaxDocument[] = [];
	private carryoverHistory: CarryoverHistory | null = null;
	private groups = new MockGroups(this.facts);
	private saved = new Map<string, { facts: [string, FactValue][]; groups: Record<string, number>; documents: TaxDocument[]; carryoverHistory?: CarryoverHistory | null; taxYear: number; states: string[]; passphrase?: string; resume?: ResumeState }>();
	private blankCache = new Map<string, BlankCacheEntry>();
	private taxYear = 2025;
	private states = ['ca'];
	private handle = 'return-2025-synthetic-01';
	private mockReturnKey = 'draft-mock-1';
	private historySeq = 0;
	private autoSaveSettings: AutoSaveSettings = {
		enabled: true,
		interval_secs: 15,
		max_age_days: 14,
		max_snapshots: 50
	};
	private historyEntries: Array<{
		meta: HistorySnapshotMeta;
		facts: [string, FactValue][];
		groups: Record<string, number>;
		documents: TaxDocument[];
		taxYear: number;
		states: string[];
		passphrase?: string;
		resume?: ResumeState;
	}> = [];

	// Undo stack
	private undoStack: Array<{ id: FactId; previousValue: FactValue | null }> = [];

	constructor() {
		this.resetToDefaults();
	}

	public resetToDefaults() {
		this.facts.clear();
		this.groups.counts = {};
		this.documents = [];
		this.carryoverHistory = null;
		this.undoStack = [];
		this.blankCache.clear();
		for (const entry of SAMPLE_STATE_BLANKS) {
			this.blankCache.set(entry.source_id, { ...entry });
		}

		// Default fictional taxpayer info
		this.facts.set('us.personal.first_name', 'Alex');
		this.facts.set('us.personal.last_name', 'Parker');
		this.facts.set('us.personal.dob', '1992-06-15');
		this.facts.set('us.personal.occupation', 'Software Designer');
		this.facts.set('us.filing_status', 'single');
		this.facts.set('us.personal.can_be_claimed_dependent', false);

		// Deductions facts
		this.facts.set('us.deductions.method', 'standard');
		this.facts.set('us.deductions.student_loan_interest', '0.00');

		// State CA facts
		this.facts.set('ca.residency', 'full_year');
		this.facts.set('ca.renters_credit_eligible', false);
		this.facts.set('ca.use_tax', '0.00');

		// Fictional W-2 document
		this.documents.push({
			id: 'w2-01',
			kind: 'w2',
			title: 'W-2: Acme Design Systems Inc',
			data: {
				employer_name: 'Acme Design Systems Inc',
				employer_ein: '00-0000001', // pii-ok synthetic mock EIN
				wages_tips: '84500.00',
				fed_withholding: '11200.00',
				ss_wages: '84500.00',
				ss_tax: '5239.00',
				medicare_wages: '84500.00',
				medicare_tax: '1225.25',
				state: 'CA',
				state_wages: '84500.00',
				state_withholding: '4120.00'
			}
		});

		// Fictional 1099-INT
		this.documents.push({
			id: '1099int-01',
			kind: '1099-int',
			title: '1099-INT: Bay Area Credit Union',
			data: {
				payer_name: 'Bay Area Credit Union',
				box1_interest: '450.00'
			}
		});

		// Fictional 1099-DIV
		this.documents.push({
			id: '1099div-01',
			kind: '1099-div',
			title: '1099-DIV: Vanguard Total Market Fund',
			data: {
				payer_name: 'Vanguard Total Market Fund',
				box1a_ordinary_dividends: '600.00',
				box1b_qualified_dividends: '520.00'
			}
		});
	}

	public async listJurisdictions(params?: { tax_year?: number }): Promise<StateMeta[]> {
		const year = params?.tax_year ?? this.taxYear;
		if (year !== 2025 && year !== 2026) return [];
		return MOCK_JURISDICTIONS_2025.map((meta) => ({
			...meta,
			tax_year: year,
			supported_residencies: [...meta.supported_residencies],
			forms: meta.forms.map((f) => ({ ...f }))
		}));
	}

	public async listForms(): Promise<StateFormMeta[]> {
		const out: StateFormMeta[] = MOCK_FEDERAL_FORMS.map((f) => ({ ...f }));
		const jurisdictions = await this.listJurisdictions({ tax_year: this.taxYear });
		for (const stateCode of this.states) {
			const meta = jurisdictions.find((m) => m.code === stateCode);
			if (meta) {
				out.push(...meta.forms.map((f) => ({ ...f })));
			}
		}
		return out;
	}

	public async newReturn(params: { tax_year: number; states: string[] }): Promise<ReturnHandle> {
		this.taxYear = params.tax_year;
		this.states = params.states;
		this.mockReturnKey = `draft-mock-${++this.historySeq}`;
		this.resetToDefaults();
		return { id: this.handle, tax_year: this.taxYear, states: this.states };
	}

	public async openReturn(params: { path: string; passphrase?: string }): Promise<ReturnHandle> {
		const saved = this.saved.get(params.path);
		if (!saved) throw new Error('No browser demo save found at this path');
		if (saved.passphrase) {
			if (!params.passphrase) {
				throw { code: 'crypto', message: 'encryption error: passphrase required to open encrypted file' };
			}
			if (params.passphrase !== saved.passphrase) {
				throw { code: 'crypto', message: 'encryption error: decryption failed: invalid passphrase or corrupted data' };
			}
		}
		this.facts.clear();
		for (const [id, value] of saved.facts) this.facts.set(id, value);
		this.groups.counts = { ...saved.groups };
		this.documents = structuredClone(saved.documents);
		this.carryoverHistory = saved.carryoverHistory ? structuredClone(saved.carryoverHistory) : null;
		this.taxYear = saved.taxYear;
		this.states = [...saved.states];
		this.undoStack = [];
		this.handle = `return-${params.path}`;
		this.mockReturnKey = `file-${params.path}`;
		return {
			id: this.handle,
			tax_year: this.taxYear,
			states: this.states,
			...(saved.resume ? { resume: structuredClone(saved.resume) } : {})
		};
	}

	public async saveReturn(params: { path: string; passphrase?: string; resume?: ResumeState }): Promise<void> {
		this.saved.set(params.path, {
			facts: structuredClone([...this.facts]),
			groups: { ...this.groups.counts },
			documents: structuredClone(this.documents),
			carryoverHistory: this.carryoverHistory ? structuredClone(this.carryoverHistory) : null,
			taxYear: this.taxYear,
			states: [...this.states],
			passphrase: params.passphrase || undefined,
			resume: params.resume ? structuredClone(params.resume) : undefined
		});
		this.mockReturnKey = `file-${params.path}`;
		this.recordMockHistory('manual', params.path, params.passphrase, params.resume, false);
	}

	public async saveReturnBytes(params: { passphrase?: string; resume?: ResumeState }): Promise<string> {
		const payload = {
			facts: [...this.facts],
			groups: { ...this.groups.counts },
			documents: this.documents,
			taxYear: this.taxYear,
			states: [...this.states],
			passphrase: params.passphrase || undefined,
			resume: params.resume ? structuredClone(params.resume) : undefined
		};
		this.recordMockHistory('manual', undefined, params.passphrase, params.resume, false);
		return bytesToBase64(new TextEncoder().encode(JSON.stringify(payload)));
	}

	public async getDefaultSaveDir(): Promise<string> {
		return '';
	}

	private pruneMockHistory(nowMs = Date.now()): number {
		const maxAgeMs = this.autoSaveSettings.max_age_days * 86_400_000;
		const before = this.historyEntries.length;
		const filtered = this.historyEntries.filter(
			(e) => nowMs - e.meta.created_at_ms <= maxAgeMs
		);
		this.historyEntries = filtered.slice(0, this.autoSaveSettings.max_snapshots);
		return before - this.historyEntries.length;
	}

	private recordMockHistory(
		trigger: HistoryTrigger,
		sourcePath?: string,
		passphrase?: string,
		resume?: ResumeState,
		force = false,
		nowMs = Date.now()
	): { saved: boolean; snapshot: HistorySnapshotMeta | null; pruned_count: number } {
		let pruned = this.pruneMockHistory(nowMs);
		const normalizedFacts = [...this.facts].sort(([a], [b]) => a.localeCompare(b));
		const payloadJson = JSON.stringify({
			taxYear: this.taxYear,
			states: this.states,
			facts: normalizedFacts,
			groups: this.groups.counts,
			documents: this.documents,
			resume
		});
		const returnKey = sourcePath ? `file-${sourcePath}` : this.mockReturnKey;
		const latest = this.historyEntries.find((e) => e.meta.return_key === returnKey);
		const pass = passphrase?.trim() ? passphrase : undefined;
		if (
			!force &&
			latest &&
			latest.meta.content_sha256 === payloadJson &&
			latest.meta.encrypted_with_passphrase === Boolean(pass) &&
			(latest.meta.source_path ?? undefined) === (sourcePath ?? undefined)
		) {
			return { saved: false, snapshot: structuredClone(latest.meta), pruned_count: pruned };
		}
		const id = `${nowMs}-${++this.historySeq}`;
		const meta: HistorySnapshotMeta = {
			id,
			created_at_ms: nowMs,
			trigger,
			tax_year: this.taxYear,
			jurisdictions: ['us', ...this.states],
			...(sourcePath ? { source_path: sourcePath } : {}),
			return_key: returnKey,
			encrypted_with_passphrase: Boolean(pass),
			size_bytes: payloadJson.length,
			content_sha256: payloadJson,
			file_name: `${id}.t4a`,
			fact_count: this.facts.size,
			document_count: this.documents.length
		};
		this.historyEntries.unshift({
			meta,
			facts: structuredClone(normalizedFacts),
			groups: { ...this.groups.counts },
			documents: structuredClone(this.documents),
			taxYear: this.taxYear,
			states: [...this.states],
			passphrase: pass,
			resume: resume ? structuredClone(resume) : undefined
		});
		pruned += this.pruneMockHistory(nowMs);
		const retained = this.historyEntries.find((e) => e.meta.id === id)?.meta ?? null;
		return {
			saved: true,
			snapshot: retained ? structuredClone(retained) : null,
			pruned_count: pruned
		};
	}

	public async getAutoSaveSettings(): Promise<AutoSaveSettings> {
		return { ...this.autoSaveSettings };
	}

	public async saveAutoSaveSettings(
		update: AutoSaveSettingsUpdate
	): Promise<AutoSaveSettingsUpdateResult> {
		this.autoSaveSettings = {
			enabled: update.enabled ?? this.autoSaveSettings.enabled,
			interval_secs: Math.min(3600, Math.max(5, update.interval_secs ?? this.autoSaveSettings.interval_secs)),
			max_age_days: Math.min(365, Math.max(1, update.max_age_days ?? this.autoSaveSettings.max_age_days)),
			max_snapshots: Math.min(500, Math.max(1, update.max_snapshots ?? this.autoSaveSettings.max_snapshots))
		};
		const pruned_count = this.pruneMockHistory();
		return { settings: { ...this.autoSaveSettings }, pruned_count };
	}

	public async autosaveReturn(params: {
		path?: string;
		passphrase?: string;
		resume?: ResumeState;
		force?: boolean;
	} = {}): Promise<AutoSaveResult> {
		const nowMs = Date.now();
		if (!this.autoSaveSettings.enabled && !params.force) {
			return {
				saved_to_file: false,
				history_saved: false,
				snapshot: null,
				pruned_count: 0,
				autosaved_at_ms: nowMs
			};
		}
		if (params.path) {
			this.saved.set(params.path, {
				facts: structuredClone([...this.facts]),
				groups: { ...this.groups.counts },
				documents: structuredClone(this.documents),
				taxYear: this.taxYear,
				states: [...this.states],
				passphrase: params.passphrase || undefined,
				resume: params.resume ? structuredClone(params.resume) : undefined
			});
			this.mockReturnKey = `file-${params.path}`;
		}
		const outcome = this.recordMockHistory(
			'auto',
			params.path,
			params.passphrase,
			params.resume,
			Boolean(params.force),
			nowMs
		);
		return {
			saved_to_file: Boolean(params.path),
			history_saved: outcome.saved,
			snapshot: outcome.snapshot,
			pruned_count: outcome.pruned_count,
			autosaved_at_ms: nowMs
		};
	}

	public async listHistorySnapshots(): Promise<HistorySnapshotMeta[]> {
		this.pruneMockHistory();
		return structuredClone(this.historyEntries.map((e) => e.meta));
	}

	public async restoreHistorySnapshot(params: {
		id: string;
		passphrase?: string;
	}): Promise<RestoredHistoryResult> {
		const entry = this.historyEntries.find((e) => e.meta.id === params.id);
		if (!entry) throw new Error('History snapshot not found.');
		if (entry.passphrase) {
			if (!params.passphrase) {
				throw { code: 'crypto', message: 'encryption error: passphrase required to open encrypted file' };
			}
			if (params.passphrase !== entry.passphrase) {
				throw { code: 'crypto', message: 'encryption error: decryption failed: invalid passphrase or corrupted data' };
			}
		}
		this.facts.clear();
		for (const [id, value] of entry.facts) this.facts.set(id, value);
		this.groups.counts = { ...entry.groups };
		this.documents = structuredClone(entry.documents);
		this.taxYear = entry.taxYear;
		this.states = [...entry.states];
		this.undoStack = [];
		this.mockReturnKey = entry.meta.return_key;
		this.handle = `return-${entry.meta.id}`;
		return {
			handle: {
				id: this.handle,
				tax_year: this.taxYear,
				states: this.states,
				...(entry.resume ? { resume: structuredClone(entry.resume) } : {})
			},
			snapshot: structuredClone(entry.meta)
		};
	}

	public async deleteHistorySnapshot(params: { id: string }): Promise<{ deleted: boolean }> {
		const idx = this.historyEntries.findIndex((e) => e.meta.id === params.id);
		if (idx < 0) return { deleted: false };
		this.historyEntries.splice(idx, 1);
		return { deleted: true };
	}

	public async clearHistorySnapshots(): Promise<{ deleted_count: number }> {
		const count = this.historyEntries.length;
		this.historyEntries = [];
		return { deleted_count: count };
	}

	public async openReturnBytes(params: { bytes_base64: string; passphrase?: string }): Promise<ReturnHandle> {
		let parsed: {
			facts?: [string, FactValue][];
			groups?: Record<string, number>;
			documents?: TaxDocument[];
			taxYear?: number;
			states?: string[];
			passphrase?: string;
			resume?: ResumeState;
		};
		try {
			const jsonText = new TextDecoder().decode(base64ToBytes(params.bytes_base64));
			parsed = JSON.parse(jsonText);
		} catch {
			throw new Error('Invalid or corrupted return file bytes.');
		}
		if (!parsed || !Array.isArray(parsed.facts) || typeof parsed.taxYear !== 'number') {
			throw new Error('Invalid or corrupted return file bytes.');
		}
		if (parsed.passphrase) {
			if (!params.passphrase) {
				throw { code: 'crypto', message: 'encryption error: passphrase required to open encrypted file' };
			}
			if (params.passphrase !== parsed.passphrase) {
				throw { code: 'crypto', message: 'encryption error: decryption failed: invalid passphrase or corrupted data' };
			}
		}
		this.facts.clear();
		for (const [id, value] of parsed.facts) this.facts.set(id, value);
		this.groups.counts = { ...(parsed.groups ?? {}) };
		this.documents = structuredClone(parsed.documents ?? []);
		this.taxYear = parsed.taxYear;
		this.states = [...(parsed.states ?? [])];
		this.undoStack = [];
		this.handle = `return-${this.taxYear}-bytes`;
		return {
			id: this.handle,
			tax_year: this.taxYear,
			states: this.states,
			...(parsed.resume ? { resume: structuredClone(parsed.resume) } : {})
		};
	}

	public async setFact(params: { id: FactId; value: FactValue | null }): Promise<Delta> {
		if (params.value !== null) this.groups.validateFact(params.id);
		const prev = this.facts.get(params.id) ?? null;
		this.undoStack.push({ id: params.id, previousValue: prev });

		if (params.value === null) {
			this.facts.delete(params.id);
		} else {
			this.facts.set(params.id, params.value);
		}

		return this.calculateDelta();
	}

	public async addGroupInstance({ group }: { group: string }): Promise<GroupChange> {
		const index = this.groups.add(group);
		this.undoStack = [];
		return { group, index, delta: this.calculateDelta() };
	}

	public async removeGroupInstance({ group, index }: { group: string; index: number }): Promise<GroupChange> {
		this.groups.remove(group, index);
		if (group === 'us.rental.property' && this.carryoverHistory?.rental_assets) {
			const next = this.carryoverHistory.rental_assets
				.filter((r) => r.property_index !== index)
				.map((r) => (r.property_index > index ? { ...r, property_index: r.property_index - 1 } : r));
			this.carryoverHistory = { ...this.carryoverHistory, rental_assets: next };
		}
		this.undoStack = [];
		return { group, index, delta: this.calculateDelta() };
	}

	public async addDocument(params: { kind: string; owner?: string; data: Record<string, string> }): Promise<Delta> {
		const newId = `${params.kind}-${Date.now()}-${this.documents.length}`;
		const rawData: Record<string, string> = {};
		for (const [k, v] of Object.entries(params.data)) {
			rawData[k] = String(v ?? '');
		}
		const stringData = fromBoxes(rawData, params.kind);

		const title =
			params.kind === 'capital-sale'
				? `${stringData.digital_asset === 'true' ? 'Crypto Sale' : 'Capital Sale'}${stringData.description ? `: ${stringData.description}` : ''}`
				: stringData.employer_name || stringData.payer_name || `${params.kind.toUpperCase()} Document`;
		this.documents.push({
			id: newId,
			kind: params.kind,
			owner: params.owner ?? 'taxpayer',
			title,
			data: stringData
		});
		if (params.kind === '1099-nec' || params.kind === '1099-k') {
			const index = this.documents.filter(d => d.kind === params.kind).length - 1;
			const box = params.kind === '1099-nec' ? 'box1' : 'box1a';
			this.facts.set(`us.${params.kind}.${index}.${box}`, stringData[params.kind === '1099-nec' ? 'box1_compensation' : '1a'] ?? stringData['1'] ?? '0.00');
			this.groups.counts['us.schc'] = Math.max(1, this.groups.counts['us.schc'] ?? 0);
		}

		return this.calculateDelta();
	}

	public async removeDocument(params: { doc_id: string }): Promise<Delta> {
		const doc = this.documents.find(d => d.id === params.doc_id);
		if (doc) {
			const index = this.documents.filter(d => d.kind === doc.kind).findIndex(d => d.id === doc.id);
			const prefix = `us.${doc.kind}.`;
			const values = [...this.facts];
			for (const [id] of values) if (id.startsWith(prefix)) this.facts.delete(id);
			for (const [id, value] of values) {
				if (!id.startsWith(prefix)) continue;
				const rest = id.slice(prefix.length);
				const dot = rest.indexOf('.');
				const n = Number(rest.slice(0, dot));
				if (n !== index) this.facts.set(`${prefix}${n > index ? n - 1 : n}${rest.slice(dot)}`, value);
			}
			this.undoStack = [];
		}
		this.documents = this.documents.filter((d) => d.id !== params.doc_id);
		return this.calculateDelta();
	}

	public getDocuments(): TaxDocument[] {
		return this.documents.map((doc) => ({ ...doc, data: { ...doc.data } }));
	}

	public async updateDocument(doc: TaxDocument): Promise<Delta> {
		const idx = this.documents.findIndex((d) => d.id === doc.id);
		if (idx >= 0) {
			this.documents[idx] = {
				...doc,
				owner: doc.owner ?? this.documents[idx].owner ?? 'taxpayer',
				data: { ...doc.data }
			};
		}
		return this.calculateDelta();
	}

	public canUndo(): boolean {
		return this.undoStack.length > 0;
	}

	public async undo(): Promise<Delta | null> {
		const last = this.undoStack.pop();
		if (!last) return null;

		if (last.previousValue === null) {
			this.facts.delete(last.id);
		} else {
			this.facts.set(last.id, last.previousValue);
		}
		return this.calculateDelta();
	}

	// Compute full return facts and return Delta
	private calculateDelta(): Delta {
		const computed = this.computeReturn();

		const changed: { id: LineId; value: string | null }[] = [
			{ id: 'us.f1040.l1z', value: computed.w2Wages },
			{ id: 'us.f1040.l2b', value: computed.interestIncome },
			{ id: 'us.f1040.l3b', value: computed.ordinaryDividends },
			{ id: 'us.f1040.l9', value: computed.totalIncome },
			{ id: 'us.f1040.l11', value: computed.agi },
			{ id: 'us.f1040.l12', value: computed.standardDeduction },
			{ id: 'us.f1040.l15', value: computed.taxableIncome },
			{ id: 'us.f1040.l16', value: computed.tax },
			{ id: 'us.f1040.l24', value: computed.totalTax },
			{ id: 'us.f1040.l25a', value: computed.fedWithholding },
			{ id: 'us.f1040.l33', value: computed.fedWithholding },
			{ id: 'us.f1040.l34', value: computed.usRefundOrOwed.startsWith('+') ? computed.usRefundOrOwed.slice(1) : '0.00' },
			{ id: 'ca.f540.l12', value: computed.caWages },
			{ id: 'ca.f540.l13', value: computed.caAgi },
			{ id: 'ca.f540.l18', value: computed.caDeduction },
			{ id: 'ca.f540.l19', value: computed.caTaxableIncome },
			{ id: 'ca.f540.l31', value: computed.caTax },
			{ id: 'ca.f540.l48', value: computed.totalCaTax },
			{ id: 'ca.f540.l71', value: computed.caWithholding },
			{ id: 'ca.f540.l111', value: computed.caRefundOrOwed }
		];

		const summary: Summary = {
			jurisdictions: this.buildSummaryJurisdictions(computed)
		};

		return {
			changed,
			summary,
			diagnostics_changed: true
		};
	}

	private buildSummaryJurisdictions(computed: ReturnType<MockEngine['computeReturn']>): SummaryJurisdiction[] {
		const jurisdictions: SummaryJurisdiction[] = [
			{
				id: 'us',
				label: 'Federal Form 1040',
				refund_or_owed: computed.usRefundOrOwed,
				total_tax: computed.totalTax,
				agi: computed.agi
			}
		];
		if (this.states.includes('ca')) {
			jurisdictions.push({
				id: 'ca',
				label: 'California Form 540',
				refund_or_owed: computed.caRefundOrOwed,
				total_tax: computed.totalCaTax,
				agi: computed.caAgi
			});
		}
		if (this.states.includes('ny')) {
			jurisdictions.push({
				id: 'ny',
				label: 'New York Form IT-201',
				refund_or_owed: computed.nyRefundOrOwed,
				total_tax: computed.nyTotalTax,
				agi: computed.agi
			});
		}
		return jurisdictions;
	}

	private computeReturn() {
		// Aggregate W-2s
		let w2WagesCents = 0n;
		let fedWithholdingCents = 0n;
		let caWagesCents = 0n;
		let caWithholdingCents = 0n;
		let nyWagesCents = 0n;
		let nyWithholdingCents = 0n;

		for (const doc of this.documents) {
			if (doc.kind === 'w2') {
				w2WagesCents += moneyToCents(doc.data.wages_tips || '0.00');
				fedWithholdingCents += moneyToCents(doc.data.fed_withholding || '0.00');
				if (doc.data.state === 'CA' || !doc.data.state) {
					caWagesCents += moneyToCents(doc.data.state_wages || doc.data.wages_tips || '0.00');
					caWithholdingCents += moneyToCents(doc.data.state_withholding || '0.00');
				}
				if (doc.data.state === 'NY') {
					nyWagesCents += moneyToCents(doc.data.state_wages || doc.data.wages_tips || '0.00');
					nyWithholdingCents += moneyToCents(doc.data.state_withholding || '0.00');
				}
			}
		}

		// Aggregate 1099-INT
		let interestCents = 0n;
		for (const doc of this.documents) {
			if (doc.kind === '1099-int') {
				interestCents += moneyToCents(doc.data.box1_interest || '0.00');
			}
		}

		// Aggregate 1099-DIV
		let ordinaryDivCents = 0n;
		let qualifiedDivCents = 0n;
		for (const doc of this.documents) {
			if (doc.kind === '1099-div') {
				ordinaryDivCents += moneyToCents(doc.data.box1a_ordinary_dividends || '0.00');
				qualifiedDivCents += moneyToCents(doc.data.box1b_qualified_dividends || '0.00');
			}
		}

		const totalIncomeCents = w2WagesCents + interestCents + ordinaryDivCents + this.computeMockCapitalGainLossCents();

		// Adjustments (e.g. Student loan interest cap $2,500)
		const studentLoanFact = (this.facts.get('us.deductions.student_loan_interest') as string) || '0.00';
		let studentLoanCents = moneyToCents(studentLoanFact);
		if (studentLoanCents > 250000n) studentLoanCents = 250000n;
		if (studentLoanCents < 0n) studentLoanCents = 0n;

		const agiCents = totalIncomeCents > studentLoanCents ? totalIncomeCents - studentLoanCents : 0n;

		// Standard deduction (cents)
		const filingStatus = (this.facts.get('us.filing_status') as string) || 'single';
		const standardDeductionCents =
			this.taxYear === 2026
				? filingStatus === 'mfj' || filingStatus === 'qss'
					? 3220000n
					: filingStatus === 'hoh'
						? 2415000n
						: 1610000n
				: filingStatus === 'mfj'
					? 3000000n
					: 1500000n;

		// Taxable income
		const taxableIncomeCents = agiCents > standardDeductionCents ? agiCents - standardDeductionCents : 0n;

		// Federal Tax: single brackets (exact integer cents math)
		let taxCents: bigint;
		if (this.taxYear === 2026) {
			if (taxableIncomeCents <= 1240000n) {
				taxCents = (taxableIncomeCents * 10n) / 100n;
			} else if (taxableIncomeCents <= 5040000n) {
				taxCents = 124000n + ((taxableIncomeCents - 1240000n) * 12n) / 100n;
			} else if (taxableIncomeCents <= 10570000n) {
				taxCents = 124000n + 456000n + ((taxableIncomeCents - 5040000n) * 22n) / 100n;
			} else {
				taxCents = 124000n + 456000n + 1216600n + ((taxableIncomeCents - 10570000n) * 24n) / 100n;
			}
		} else if (taxableIncomeCents <= 1192500n) {
			taxCents = (taxableIncomeCents * 10n) / 100n;
		} else if (taxableIncomeCents <= 4847500n) {
			taxCents = 119250n + ((taxableIncomeCents - 1192500n) * 12n) / 100n;
		} else if (taxableIncomeCents <= 10335000n) {
			taxCents = 119250n + 438600n + ((taxableIncomeCents - 4847500n) * 22n) / 100n;
		} else {
			taxCents = 119250n + 438600n + 1207250n + ((taxableIncomeCents - 10335000n) * 24n) / 100n;
		}

		const totalTaxCents = taxCents;
		const usDeltaCents = fedWithholdingCents - totalTaxCents;
		const usRefundOrOwed =
			usDeltaCents >= 0n ? `+${centsToMoney(usDeltaCents)}` : centsToMoney(usDeltaCents);

		// California computations
		const caDeductionCents =
			this.taxYear === 2026
				? filingStatus === 'mfj'
					? 1141200n
					: 570600n
				: filingStatus === 'mfj'
					? 1108000n
					: 554000n;
		const caTaxableCents = agiCents > caDeductionCents ? agiCents - caDeductionCents : 0n;

		// CA tax approx ~5.5% effective on taxable bracket - exemption credit $153
		let caTaxGrossCents = (caTaxableCents * 55n) / 1000n;
		const caCreditCents = 15300n; // $153 exemption credit
		if (caTaxGrossCents > caCreditCents) {
			caTaxGrossCents -= caCreditCents;
		} else {
			caTaxGrossCents = 0n;
		}

		const totalCaTaxCents = caTaxGrossCents;
		const caDeltaCents = caWithholdingCents - totalCaTaxCents;
		const caRefundOrOwed =
			caDeltaCents >= 0n ? `+${centsToMoney(caDeltaCents)}` : centsToMoney(caDeltaCents);

		// New York preview computations
		const nyDeductionCents = filingStatus === 'mfj' ? 1605000n : 800000n;
		const nyTaxableCents = agiCents > nyDeductionCents ? agiCents - nyDeductionCents : 0n;
		const nyTaxCents = (nyTaxableCents * 53n) / 1000n;
		const nyDeltaCents = nyWithholdingCents - nyTaxCents;
		const nyRefundOrOwed =
			nyDeltaCents >= 0n ? `+${centsToMoney(nyDeltaCents)}` : centsToMoney(nyDeltaCents);

		return {
			w2Wages: centsToMoney(w2WagesCents),
			interestIncome: centsToMoney(interestCents),
			ordinaryDividends: centsToMoney(ordinaryDivCents),
			qualifiedDividends: centsToMoney(qualifiedDivCents),
			totalIncome: centsToMoney(totalIncomeCents),
			studentLoanDeduction: centsToMoney(studentLoanCents),
			agi: centsToMoney(agiCents),
			standardDeduction: centsToMoney(standardDeductionCents),
			taxableIncome: centsToMoney(taxableIncomeCents),
			tax: centsToMoney(taxCents),
			totalTax: centsToMoney(totalTaxCents),
			fedWithholding: centsToMoney(fedWithholdingCents),
			usRefundOrOwed,
			caWages: centsToMoney(caWagesCents),
			caAgi: centsToMoney(agiCents),
			caDeduction: centsToMoney(caDeductionCents),
			caTaxableIncome: centsToMoney(caTaxableCents),
			caTax: centsToMoney(caTaxGrossCents),
			totalCaTax: centsToMoney(totalCaTaxCents),
			caWithholding: centsToMoney(caWithholdingCents),
			caRefundOrOwed,
			nyWages: centsToMoney(nyWagesCents > 0n ? nyWagesCents : w2WagesCents),
			nyDeduction: centsToMoney(nyDeductionCents),
			nyTaxableIncome: centsToMoney(nyTaxableCents),
			nyTotalTax: centsToMoney(nyTaxCents),
			nyWithholding: centsToMoney(nyWithholdingCents),
			nyRefundOrOwed
		};
	}

	public async getInterview(params?: { section?: string }): Promise<InterviewPage> {
		const page = await this.getSection(params);
		page.groups = page.section === 'income' ? [this.groups.view('us.schc'), this.groups.view('us.rental.property')]
			: page.section === 'credits' ? [this.groups.view('us.edu.student')] : [];
		const questions = [...page.questions];
		const visit = (groups: typeof page.groups) => {
			for (const group of groups) for (const instance of group.instances) {
				questions.push(...instance.questions);
				visit(instance.groups);
			}
		};
		visit(page.groups);
		page.progress = { done: questions.filter(q => q.value !== null).length, total: questions.length };
		return page;
	}

	private async getSection(params?: { section?: string }): Promise<InterviewPage> {
		const section = params?.section || 'personal';

		const sectionsList = [
			'personal',
			'income',
			'deductions',
			'credits',
			...this.states.map((s) => `state_${s}`),
			'review'
		];
		const currentIndex = sectionsList.indexOf(section);
		const prev = currentIndex > 0 ? sectionsList[currentIndex - 1] : undefined;
		const next = currentIndex < sectionsList.length - 1 ? sectionsList[currentIndex + 1] : undefined;

		const progress = {
			done: currentIndex,
			total: sectionsList.length
		};

		if (section === 'personal') {
			return {
				groups: [],
				section: 'personal',
				title: 'Personal Information & Filing Status',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'us.personal.first_name',
						kind: 'text',
						label: 'First name',
						value: this.facts.get('us.personal.first_name') ?? null,
						required: true
					},
					{
						fact: 'us.personal.last_name',
						kind: 'text',
						label: 'Last name',
						value: this.facts.get('us.personal.last_name') ?? null,
						required: true
					},
					{
						fact: 'us.personal.dob',
						kind: 'date',
						label: 'Date of birth',
						value: this.facts.get('us.personal.dob') ?? null,
						required: true
					},
					{
						fact: 'us.personal.occupation',
						kind: 'text',
						label: 'Your occupation',
						value: this.facts.get('us.personal.occupation') ?? null,
						required: false
					},
					{
						fact: 'us.filing_status',
						kind: 'choice',
						label: 'Filing Status for Tax Year 2025',
						help: 'Most taxpayers without a spouse file as Single. If married, Married Filing Jointly usually yields lower tax.',
						choices: [
							{ value: 'single', label: 'Single' },
							{ value: 'mfj', label: 'Married Filing Jointly' },
							{ value: 'mfs', label: 'Married Filing Separately' },
							{ value: 'hoh', label: 'Head of Household' }
						],
						value: this.facts.get('us.filing_status') ?? 'single',
						required: true,
						citation: 'i1040 (2025) p. 15, Filing Status'
					},
					{
						fact: 'us.personal.can_be_claimed_dependent',
						kind: 'bool',
						label: 'Can anyone claim you as a dependent on their tax return?',
						help: 'Check yes if your parents or another person can claim you under IRC §152.',
						value: this.facts.get('us.personal.can_be_claimed_dependent') ?? false,
						required: true,
						citation: 'IRC §152; i1040 (2025) p. 18'
					}
				]
			};
		}

		if (section === 'income') {
			return {
				groups: [],
				section: 'income',
				title: 'Income & Tax Documents',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'us.income.documents_overview',
						kind: 'document',
						label: 'Tax Documents (W-2s, 1099s)',
						help: 'Enter all Form W-2s from your employers and 1099s for interest and dividends.',
						value: `${this.documents.length} document(s) recorded`,
						required: true,
						citation: 'f1040 (2025) lines 1a, 2b, 3b'
					}
				]
			};
		}

		if (section === 'deductions') {
			return {
				groups: [],
				section: 'deductions',
				title: 'Deductions',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'us.deductions.method',
						kind: 'choice',
						label: 'Deduction Method',
						help: 'For 2025, the standard deduction is $15,000 for Single and $30,000 for Married Filing Jointly. Most taxpayers take the standard deduction.',
						choices: [
							{ value: 'standard', label: 'Standard Deduction (Recommended: $15,000.00)' },
							{ value: 'itemized', label: 'Itemized Deductions (Schedule A)' }
						],
						value: this.facts.get('us.deductions.method') ?? 'standard',
						required: true,
						citation: 'Rev. Proc. 2024-40 §3.15; i1040 (2025) p. 33'
					},
					{
						fact: 'us.deductions.student_loan_interest',
						kind: 'money',
						label: 'Student Loan Interest Deduction (Form 1098-E)',
						help: 'You can deduct up to $2,500 of interest paid on eligible higher education student loans.',
						value: this.facts.get('us.deductions.student_loan_interest') ?? '0.00',
						required: false,
						citation: 'IRC §221; i1040 (2025) Schedule 1, Line 21'
					}
				]
			};
		}

		if (section === 'credits') {
			return {
				groups: [],
				section: 'credits',
				title: 'Tax Credits',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'us.credits.num_qualifying_children',
						kind: 'count',
						label: 'Number of Qualifying Children for Child Tax Credit',
						help: 'Children under age 17 at the end of 2025 who lived with you for more than half the year.',
						value: (this.facts.get('us.credits.num_qualifying_children') as number) ?? 0,
						required: false,
						citation: 'IRC §24; Form 8812'
					},
					{
						fact: 'us.credits.clean_vehicle_purchased',
						kind: 'bool',
						label: 'Did you purchase a new qualified plug-in electric or fuel cell vehicle in 2025?',
						help: 'Qualifying vehicles may be eligible for the Clean Vehicle Credit up to $7,500 under IRC §30D.',
						value: this.facts.get('us.credits.clean_vehicle_purchased') ?? false,
						required: false,
						citation: 'IRC §30D; Form 8936'
					}
				]
			};
		}

		if (section === 'state_ca') {
			return {
				groups: [],
				section: 'state_ca',
				title: 'California State Return (Form 540)',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'ca.residency',
						kind: 'choice',
						label: 'California Residency Status for 2025',
						choices: [
							{ value: 'full_year', label: 'Full-Year Resident' },
							{ value: 'part_year', label: 'Part-Year Resident (Form 540NR)' },
							{ value: 'nonresident', label: 'Nonresident (Form 540NR)' }
						],
						value: this.facts.get('ca.residency') ?? 'full_year',
						required: true,
						citation: 'FTB 540 Booklet (2025) p. 8'
					},
					{
						fact: 'ca.renters_credit_eligible',
						kind: 'bool',
						label: 'Did you pay rent for at least 6 months on California property you occupied as principal residence?',
						help: 'Eligible California renters may receive a nonrefundable credit ($60 single, $120 joint).',
						value: this.facts.get('ca.renters_credit_eligible') ?? false,
						required: false,
						citation: 'R&TC §17053.5; FTB 540 Line 46'
					},
					{
						fact: 'ca.use_tax',
						kind: 'money',
						label: 'California Use Tax (purchases from out-of-state retailers without sales tax)',
						help: 'If you made purchases online from sellers that did not collect CA sales tax, report the use tax owed here.',
						value: this.facts.get('ca.use_tax') ?? '0.00',
						required: false,
						citation: 'FTB 540 Booklet (2025) Line 91'
					}
				]
			};
		}

		if (section === 'state_ny') {
			return {
				groups: [],
				section: 'state_ny',
				title: 'New York State Return (Form IT-201)',
				progress,
				next,
				prev,
				questions: [
					{
						fact: 'ny.residency',
						kind: 'choice',
						label: 'New York Residency Status for 2025',
						choices: [
							{ value: 'full_year', label: 'Full-year resident' },
							{ value: 'part_year', label: 'Part-year resident (Form IT-203)' },
							{ value: 'nonresident', label: 'Nonresident (Form IT-203)' }
						],
						value: this.facts.get('ny.residency') ?? 'full_year',
						required: true,
						citation: 'IT-201-I (2025) p. 6'
					},
					{
						fact: 'ny.county',
						kind: 'text',
						label: 'New York County of Residence',
						value: this.facts.get('ny.county') ?? 'Albany',
						required: true
					}
				]
			};
		}

		// Review section
		return {
			groups: [],
			section: 'review',
			title: 'Review & Ready to File',
			progress,
			next,
			prev,
			questions: [
				{
					fact: 'review.ready_to_export',
					kind: 'bool',
					label: 'I have verified that all income, deductions, and tax withholdings are accurate.',
					value: true,
					required: true,
					citation: 'Perjury statement, Form 1040 p. 2'
				}
			]
		};
	}

	public async getForm(params: { form: string }): Promise<FormView> {
		const comp = this.computeReturn();

		if (params.form === 'us.f1040') {
			return {
				form: 'us.f1040',
				title: `Form 1040 — U.S. Individual Income Tax Return (${this.taxYear})`,
				lines: [
					{ id: 'us.f1040.l1a', label: 'Total amount from Form(s) W-2, box 1', value: comp.w2Wages, computed: true },
					{ id: 'us.f1040.l1z', label: 'Add lines 1a through 1h (Total wages)', value: comp.w2Wages, computed: true },
					{ id: 'us.f1040.l2b', label: 'Taxable interest (Schedule B if over $1,500)', value: comp.interestIncome, computed: true },
					{ id: 'us.f1040.l3a', label: 'Qualified dividends', value: comp.qualifiedDividends, computed: true },
					{ id: 'us.f1040.l3b', label: 'Ordinary dividends', value: comp.ordinaryDividends, computed: true },
					{ id: 'us.f1040.l9', label: 'Total income (add lines 1z, 2b, 3b, 4b, 5b, 6b, 7, 8)', value: comp.totalIncome, computed: true },
					{ id: 'us.f1040.l10', label: 'Adjustments to income from Schedule 1, line 26', value: comp.studentLoanDeduction, computed: true },
					{ id: 'us.f1040.l11', label: 'Adjusted Gross Income (subtract line 10 from line 9)', value: comp.agi, computed: true },
					{ id: 'us.f1040.l12', label: 'Standard deduction or itemized deductions (Schedule A)', value: comp.standardDeduction, computed: true },
					{ id: 'us.f1040.l15', label: 'Taxable income (subtract line 12 from line 11)', value: comp.taxableIncome, computed: true },
					{ id: 'us.f1040.l16', label: 'Tax (tax table or tax computation worksheet)', value: comp.tax, computed: true },
					{ id: 'us.f1040.l24', label: 'Total tax (add line 22 and line 23)', value: comp.totalTax, computed: true },
					{ id: 'us.f1040.l25a', label: 'Federal income tax withheld from Form(s) W-2', value: comp.fedWithholding, computed: true },
					{ id: 'us.f1040.l33', label: 'Total payments (add lines 25d, 26, 32)', value: comp.fedWithholding, computed: true },
					{ id: 'us.f1040.l34', label: 'Overpayment / Refund (line 33 minus line 24)', value: comp.usRefundOrOwed.startsWith('+') ? comp.usRefundOrOwed.slice(1) : '0.00', computed: true },
					{ id: 'us.f1040.l37', label: 'Amount you owe (line 24 minus line 33)', value: comp.usRefundOrOwed.startsWith('-') ? comp.usRefundOrOwed.slice(1) : '0.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.f540') {
			return {
				form: 'ca.f540',
				title: `California Form 540 — Resident Income Tax Return (${this.taxYear})`,
				lines: [
					{ id: 'ca.f540.l12', label: 'State wages from Form W-2, box 16', value: comp.caWages, computed: true },
					{ id: 'ca.f540.l13', label: 'California Adjusted Gross Income', value: comp.caAgi, computed: true },
					{ id: 'ca.f540.l18', label: 'California Standard Deduction', value: comp.caDeduction, computed: true },
					{ id: 'ca.f540.l19', label: 'Taxable Income (subtract line 18 from line 17)', value: comp.caTaxableIncome, computed: true },
					{ id: 'ca.f540.l31', label: 'Tax computed from tax table', value: comp.caTax, computed: true },
					{ id: 'ca.f540.l32', label: 'Exemption credits', value: '153.00', computed: true },
					{ id: 'ca.f540.l48', label: 'Total California Tax', value: comp.totalCaTax, computed: true },
					{ id: 'ca.f540.l71', label: 'California income tax withheld (Form W-2, box 17)', value: comp.caWithholding, computed: true },
					{ id: 'ca.f540.l111', label: 'Refund or amount you owe', value: comp.caRefundOrOwed, computed: true }
				]
			};
		}

		if (params.form === 'ny.it201') {
			return {
				form: 'ny.it201',
				title: `Form IT-201 — New York Resident Income Tax Return (${this.taxYear})`,
				lines: [
					{ id: 'ny.it201.l1', label: 'Wages, salaries, tips, etc.', value: comp.w2Wages, computed: true },
					{ id: 'ny.it201.l17', label: 'Total federal income', value: comp.totalIncome, computed: true },
					{ id: 'ny.it201.l19', label: 'Federal adjusted gross income', value: comp.agi, computed: true },
					{ id: 'ny.it201.l24', label: 'New York adjusted gross income', value: comp.agi, computed: true },
					{ id: 'ny.it201.l33', label: 'New York adjusted gross income', value: comp.agi, computed: true },
					{ id: 'ny.it201.l34', label: 'Standard or itemized deduction', value: comp.nyDeduction, computed: true },
					{ id: 'ny.it201.l37', label: 'Taxable income', value: comp.nyTaxableIncome, computed: true },
					{ id: 'ny.it201.l39', label: 'New York State tax', value: comp.nyTotalTax, computed: true },
					{ id: 'ny.it201.l46', label: 'Total New York State taxes', value: comp.nyTotalTax, computed: true },
					{ id: 'ny.it201.l72', label: 'Total New York State tax withheld', value: comp.nyWithholding, computed: true },
					{ id: 'ny.it201.l77', label: 'Overpayment / Refund', value: comp.nyRefundOrOwed.startsWith('+') ? comp.nyRefundOrOwed.slice(1) : '0.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it196') {
			return {
				form: 'ny.it196',
				title: 'Form IT-196 — New York Resident, Nonresident, and Part-Year Resident Itemized Deductions',
				lines: [
					{ id: 'ny.it196.l1', label: 'Medical and dental expenses', value: '12000.00', computed: true },
					{ id: 'ny.it196.l2', label: 'Federal AGI', value: comp.agi, computed: true },
					{ id: 'ny.it196.l3', label: '10% of federal AGI', value: '8500.00', computed: true },
					{ id: 'ny.it196.l4', label: 'Medical and dental deduction', value: '3500.00', computed: true },
					{ id: 'ny.it196.l5', label: 'State and local income or general sales taxes', value: '4500.00', computed: true },
					{ id: 'ny.it196.l6', label: 'State and local real estate taxes', value: '8500.00', computed: true },
					{ id: 'ny.it196.l9', label: 'Total taxes paid', value: '13000.00', computed: true },
					{ id: 'ny.it196.l10', label: 'Home mortgage interest and points reported on Form 1098', value: '14000.00', computed: true },
					{ id: 'ny.it196.l15', label: 'Total interest paid', value: '14000.00', computed: true },
					{ id: 'ny.it196.l19', label: 'Total gifts to charity', value: '3000.00', computed: true },
					{ id: 'ny.it196.l40', label: 'Total itemized deductions before adjustments', value: '33500.00', computed: true },
					{ id: 'ny.it196.l41', label: 'Subtraction adjustments', value: '4500.00', computed: true },
					{ id: 'ny.it196.l49', label: 'New York State itemized deduction', value: '29000.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it225') {
			return {
				form: 'ny.it225',
				title: 'Form IT-225 — New York State Modifications',
				lines: [
					{ id: 'ny.it225.l1a.code', label: 'Schedule A Part 1 addition code', value: 'A-201', computed: true },
					{ id: 'ny.it225.l1a.a', label: 'Schedule A Part 1 addition amount', value: '1500.00', computed: true },
					{ id: 'ny.it225.l2', label: 'Total Part 1 additions', value: '1500.00', computed: true },
					{ id: 'ny.it225.l9', label: 'Total New York additions', value: '1500.00', computed: true },
					{ id: 'ny.it225.l10a.code', label: 'Schedule B Part 1 subtraction code', value: 'S-210', computed: true },
					{ id: 'ny.it225.l10a.a', label: 'Schedule B Part 1 subtraction amount', value: '1200.00', computed: true },
					{ id: 'ny.it225.l11', label: 'Total Part 1 subtractions', value: '1200.00', computed: true },
					{ id: 'ny.it225.l18', label: 'Total New York subtractions', value: '1200.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it213') {
			return {
				form: 'ny.it213',
				title: 'Form IT-213 — Claim for Empire State Child Credit',
				lines: [
					{ id: 'ny.it213.l1', label: 'Number of qualifying children under age 4', value: '1', computed: true },
					{ id: 'ny.it213.l2', label: 'Line 1 multiplied by $1,000', value: '1000.00', computed: true },
					{ id: 'ny.it213.l3', label: 'Number of qualifying children age 4 to 16', value: '1', computed: true },
					{ id: 'ny.it213.l4', label: 'Line 3 multiplied by $330', value: '330.00', computed: true },
					{ id: 'ny.it213.l5', label: 'Tentative Empire State child credit', value: '1330.00', computed: true },
					{ id: 'ny.it213.l6', label: 'Federal AGI', value: comp.agi, computed: true },
					{ id: 'ny.it213.l9', label: 'Empire State child credit', value: '1330.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it214') {
			return {
				form: 'ny.it214',
				title: 'Form IT-214 — Claim for Real Property Tax Credit',
				lines: [
					{ id: 'ny.it214.l11', label: 'Total rent paid', value: '18000.00', computed: true },
					{ id: 'ny.it214.l17', label: 'Adjusted rent of residence', value: '4500.00', computed: true },
					{ id: 'ny.it214.l29', label: 'Real property tax credit', value: '375.00', computed: true },
					{ id: 'ny.it214.l33', label: 'Credit allowable', value: '375.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it215') {
			return {
				form: 'ny.it215',
				title: 'Form IT-215 — Claim for Earned Income Credit',
				lines: [
					{ id: 'ny.it215.l1', label: 'Federal earned income credit claimed', value: '2400.00', computed: true },
					{ id: 'ny.it215.l12', label: 'Allowable New York State percentage (30%)', value: '720.00', computed: true },
					{ id: 'ny.it215.l16', label: 'New York State earned income credit', value: '720.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it216') {
			return {
				form: 'ny.it216',
				title: 'Form IT-216 — Claim for Child and Dependent Care Credit',
				lines: [
					{ id: 'ny.it216.l3', label: 'Total number of qualifying persons', value: '2', computed: true },
					{ id: 'ny.it216.l3a', label: 'Qualified expenses paid in 2025', value: '6000.00', computed: true },
					{ id: 'ny.it216.l8', label: 'Federal child care credit percentage', value: '20.00', computed: true },
					{ id: 'ny.it216.l14', label: 'New York State child and dependent care credit', value: '1200.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it272') {
			return {
				form: 'ny.it272',
				title: 'Form IT-272 — Claim for College Tuition Credit or Itemized Deduction',
				lines: [
					{ id: 'ny.it272.l3', label: 'Number of eligible students', value: '1', computed: true },
					{ id: 'ny.it272.l4', label: 'Qualified college tuition expenses paid', value: '10000.00', computed: true },
					{ id: 'ny.it272.l5', label: 'Allowable tuition expenses capped at $10,000 per student', value: '10000.00', computed: true },
					{ id: 'ny.it272.l7', label: 'College tuition credit allowable', value: '400.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.y203') {
			return {
				form: 'ny.y203',
				title: 'Form Y-203 — Yonkers Nonresident Earnings Tax Return',
				lines: [
					{ id: 'ny.y203.l1', label: 'Gross wages and other employee compensation', value: '24000.00', computed: true },
					{ id: 'ny.y203.l4', label: 'Allowable exclusion', value: '1000.00', computed: true },
					{ id: 'ny.y203.l5', label: 'Net wages subject to tax', value: '23000.00', computed: true },
					{ id: 'ny.y203.l6', label: 'Yonkers nonresident earnings tax on wages', value: '115.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it112r') {
			return {
				form: 'ny.it112r',
				title: 'Form IT-112-R — New York State Resident Credit',
				lines: [
					{ id: 'ny.it112r.col_a.l22', label: 'Total income (Column A - New York)', value: '81000.00', computed: true },
					{ id: 'ny.it112r.col_b.l22', label: 'Total income (Column B - Other State)', value: '80000.00', computed: true },
					{ id: 'ny.it112r.l24', label: 'Income tax imposed by other state', value: '3200.00', computed: true },
					{ id: 'ny.it112r.l27', label: 'Tentative New York State resident credit', value: '3804.00', computed: true },
					{ id: 'ny.it112r.l34', label: 'Resident credit allowable', value: '3200.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it201att') {
			return {
				form: 'ny.it201att',
				title: 'Form IT-201-ATT — Other Tax Credits and Taxes',
				lines: [
					{ id: 'ny.it201att.l1', label: 'Accumulation distribution credit', value: '0.00', computed: true },
					{ id: 'ny.it201att.l18', label: 'Total other New York State tax credits', value: '0.00', computed: true },
					{ id: 'ny.it201att.l21', label: 'Part-year NYC resident tax', value: '0.00', computed: true },
					{ id: 'ny.it201att.l32', label: 'Total other New York City and Yonkers taxes', value: '0.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it203') {
			return {
				form: 'ny.it203',
				title: 'Form IT-203 — Nonresident and Part-Year Resident Income Tax Return',
				lines: [
					{ id: 'ny.it203.l1.fed', label: 'Wages, salaries, tips, etc. (Federal)', value: '60000.00', computed: true },
					{ id: 'ny.it203.l1.nys', label: 'Wages, salaries, tips, etc. (NYS)', value: '60000.00', computed: true },
					{ id: 'ny.it203.l31.fed', label: 'Federal adjusted gross income', value: '60000.00', computed: true },
					{ id: 'ny.it203.l31.nys', label: 'New York State adjusted gross income', value: '60000.00', computed: true },
					{ id: 'ny.it203.l50', label: 'New York State tax', value: '2697.00', computed: true },
					{ id: 'ny.it203.l58', label: 'Total New York State and local taxes', value: '2997.00', computed: true },
					{ id: 'ny.it203.l66', label: 'Total payments', value: '3100.00', computed: true },
					{ id: 'ny.it203.l67', label: 'Overpayment / Refund', value: '103.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it203b') {
			return {
				form: 'ny.it203b',
				title: 'Form IT-203-B — Nonresident and Part-Year Resident Income Allocation and College Tuition Itemized Deduction',
				lines: [
					{ id: 'ny.it203b.sch_a.1.l1a', label: 'Total days in year', value: '365', computed: true },
					{ id: 'ny.it203b.sch_a.1.l1h', label: 'Total days worked in year', value: '235', computed: true },
					{ id: 'ny.it203b.sch_a.1.l1l', label: 'Days worked in New York State', value: '235', computed: true },
					{ id: 'ny.it203b.sch_a.1.l1p', label: 'Allocated New York State wages', value: '60000.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it203att') {
			return {
				form: 'ny.it203att',
				title: 'Form IT-203-ATT — Other Tax Credits and Taxes',
				lines: [
					{ id: 'ny.it203att.l8', label: 'Total other New York State nonrefundable credits', value: '150.00', computed: true },
					{ id: 'ny.it203att.l17', label: 'Total other New York State refundable credits', value: '0.00', computed: true },
					{ id: 'ny.it203att.l20', label: 'Total other New York City taxes', value: '0.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it360_1') {
			return {
				form: 'ny.it360_1',
				title: 'Form IT-360.1 — Change of City Resident Status',
				lines: [
					{ id: 'ny.it360_1.l1.col_a', label: 'Wages, salaries, tips (Federal)', value: '60000.00', computed: true },
					{ id: 'ny.it360_1.l1.col_b', label: 'Wages, salaries, tips (NYC resident period)', value: '30000.00', computed: true },
					{ id: 'ny.it360_1.l50', label: 'Part-year NYC resident tax', value: '850.00', computed: true },
					{ id: 'ny.it360_1.l56', label: 'Total part-year City of New York tax', value: '850.00', computed: true }
				]
			};
		}

		if (params.form === 'us.sche') {
			return {
				form: 'us.sche',
				title: 'Schedule E (Form 1040) — Supplemental Income and Loss',
				lines: [
					{ id: 'us.sche.l23a', label: 'Total rents received', value: '24000.00', computed: true },
					{ id: 'us.sche.l23c', label: 'Total auto and travel expenses', value: '6000.00', computed: true },
					{ id: 'us.sche.l23d', label: 'Total cleaning and maintenance', value: '4500.00', computed: true },
					{ id: 'us.sche.l23e', label: 'Total other expenses', value: '18000.00', computed: true },
					{ id: 'us.sche.l24', label: 'Total rental real estate and royalty income', value: '6000.00', computed: true },
					{ id: 'us.sche.l25', label: 'Total rental real estate and royalty losses', value: '0.00', computed: true },
					{ id: 'us.sche.l26', label: 'Total rental real estate and royalty income or (loss)', value: '6000.00', computed: true }
				]
			};
		}

		if (params.form === 'us.f8582') {
			return {
				form: 'us.f8582',
				title: 'Form 8582 — Passive Activity Loss Limitations',
				lines: [
					{ id: 'us.f8582.l1a', label: 'Rental real estate activities with net income', value: '0.00', computed: true },
					{ id: 'us.f8582.l1b', label: 'Rental real estate activities with net loss', value: '15000.00', computed: true },
					{ id: 'us.f8582.l1d', label: 'Combine lines 1a, 1b, and 1c', value: '-15000.00', computed: true },
					{ id: 'us.f8582.l3', label: 'Combine lines 1d and 2d', value: '-15000.00', computed: true },
					{ id: 'us.f8582.l5', label: 'Base allowance', value: '150000.00', computed: true },
					{ id: 'us.f8582.l6', label: 'Modified adjusted gross income', value: comp.agi, computed: true },
					{ id: 'us.f8582.l9', label: 'Special allowance for rental real estate', value: '15000.00', computed: true },
					{ id: 'us.f8582.l11', label: 'Total losses allowed from all passive activities', value: '15000.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.schca') {
			return {
				form: 'ca.schca',
				title: 'Schedule CA (540) — California Adjustments',
				lines: [
					{ id: 'ca.schca.l1a.a', label: 'Federal wages from Form 1040 line 1z', value: comp.w2Wages, computed: true },
					{ id: 'ca.schca.s1.l5.b', label: 'Schedule 1 line 5 Subtractions', value: '0.00', computed: true },
					{ id: 'ca.schca.s1.l5.c', label: 'Schedule 1 line 5 Additions', value: '3000.00', computed: true },
					{ id: 'ca.schca.s1.l27.b', label: 'Total subtractions', value: '0.00', computed: true },
					{ id: 'ca.schca.s1.l27.c', label: 'Total additions', value: '3000.00', computed: true },
					{ id: 'ca.schca.s2.l29', label: 'California itemized deductions', value: '14000.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.f3801' || params.form === 'ca.ftb3801') {
			return {
				form: 'ca.f3801',
				title: 'Form FTB 3801 — Passive Activity Loss Limitations',
				lines: [
					{ id: 'ca.ftb3801.l1a', label: 'Rental real estate net income', value: '0.00', computed: true },
					{ id: 'ca.ftb3801.l1b', label: 'Rental real estate net loss', value: '12000.00', computed: true },
					{ id: 'ca.ftb3801.l1d', label: 'Combine lines 1a, 1b, and 1c', value: '-12000.00', computed: true },
					{ id: 'ca.ftb3801.l3', label: 'Passive activity loss', value: '-12000.00', computed: true },
					{ id: 'ca.ftb3801.l9', label: 'Special allowance for rental real estate', value: '12000.00', computed: true },
					{ id: 'ca.ftb3801.l11', label: 'Total losses allowed', value: '12000.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.f3885a' || params.form === 'ca.ftb3885a') {
			return {
				form: 'ca.f3885a',
				title: 'Form FTB 3885A — Depreciation and Amortization Adjustments',
				lines: [
					{ id: 'ca.ftb3885a.0.l6', label: 'Federal depreciation', value: '9000.00', computed: true },
					{ id: 'ca.ftb3885a.0.l7', label: 'California depreciation', value: '12000.00', computed: true },
					{ id: 'ca.ftb3885a.0.l8a', label: 'California adjustment subtraction', value: '0.00', computed: true },
					{ id: 'ca.ftb3885a.0.l8b', label: 'California adjustment addition', value: '3000.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.f540nr') {
			return {
				form: 'ca.f540nr',
				title: 'Form 540NR — California Nonresident or Part-Year Resident Income Tax Return',
				lines: [
					{ id: 'ca.f540nr.l12', label: 'California wages from Form W-2, box 16', value: '60000.00', computed: true },
					{ id: 'ca.f540nr.l13', label: 'Federal adjusted gross income', value: comp.agi, computed: true },
					{ id: 'ca.f540nr.l32', label: 'California adjusted gross income', value: '60000.00', computed: true },
					{ id: 'ca.f540nr.l35', label: 'California taxable income', value: '56196.00', computed: true },
					{ id: 'ca.f540nr.l74', label: 'Total tax (Form 540NR Line 74)', value: '2753.00', computed: true },
					{ id: 'ca.f540nr.l81', label: 'California income tax withheld (Form 540NR Line 81)', value: '3000.00', computed: true },
					{ id: 'ca.f540nr.l101', label: 'Overpaid tax (Form 540NR Line 101)', value: '247.00', computed: true }
				]
			};
		}

		if (params.form === 'ca.schcanr') {
			return {
				form: 'ca.schcanr',
				title: 'Schedule CA (540NR) — California Adjustments — Nonresidents or Part-Year Residents',
				lines: [
					{ id: 'ca.schcanr.l1a.a', label: 'Schedule CA (540NR) Line 1a Column A', value: comp.w2Wages, computed: true },
					{ id: 'ca.schcanr.l1a.e', label: 'California W-2 wages (Schedule CA (540NR) Line 1a Column E)', value: '60000.00', computed: true },
					{ id: 'ca.schcanr.l3', label: 'Deduction percentage (Schedule CA (540NR) Part IV Line 3)', value: '6667/10000', computed: true },
					{ id: 'ca.schcanr.l4', label: 'California prorated deductions (Schedule CA (540NR) Part IV Line 4)', value: '3804.00', computed: true },
					{ id: 'ca.schcanr.l5', label: 'California taxable income (Schedule CA (540NR) Part IV Line 5)', value: '56196.00', computed: true }
				]
			};
		}

		if (params.form === 'us.f4562') {
			return {
				form: 'us.f4562',
				title: 'Form 4562 — Depreciation and Amortization',
				lines: [
					{ id: 'us.f4562.l12', label: 'Form 4562 Line 12: Section 179 expense deduction', value: '0.00', computed: true },
					{ id: 'us.f4562.l17', label: 'Form 4562 Line 17: MACRS deductions for prior-year assets', value: '5000.00', computed: true },
					{ id: 'us.f4562.l19i.g', label: 'Form 4562 l19i(g): Residential rental property (27.5 yrs) deduction', value: '3751.00', computed: true },
					{ id: 'us.f4562.l22', label: 'Form 4562 Line 22: Total depreciation deduction', value: '8751.00', computed: true }
				]
			};
		}

		if (params.form === 'us.f8283') {
			return {
				form: 'us.f8283',
				title: 'Form 8283 — Noncash Charitable Contributions',
				lines: [
					{ id: 'us.f8283.a.l1.0.fmv', label: 'Form 8283 Section A Row 1 fair market value', value: '1600.00', computed: true },
					{ id: 'us.f8283.a.l1.0.col_g', label: 'Form 8283 Section A Col (g) donor cost or adjusted basis', value: '2000.00', computed: true },
					{ id: 'us.f8283.a.l1.0.col_h', label: 'Form 8283 Section A Col (h) fair market value / claimed amount', value: '1600.00', computed: true },
					{ id: 'us.f8283.a.l1_total_claimed', label: 'Sum of Form 8283 Section A Line 1 Col (h) claimed amounts', value: '1600.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it2105_9') {
			return {
				form: 'ny.it2105_9',
				title: 'Form IT-2105.9 — Underpayment of Estimated Tax by Individuals and Fiduciaries',
				lines: [
					{ id: 'ny.it2105_9.l14', label: 'Total required annual payment', value: '2700.00', computed: true },
					{ id: 'ny.it2105_9.l17', label: 'Total underpayment', value: '700.00', computed: true },
					{ id: 'ny.it2105_9.l24', label: 'Penalty for underpayment of estimated tax', value: '63.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it209') {
			return {
				form: 'ny.it209',
				title: 'Form IT-209 — Claim for Noncustodial Parent New York State Earned Income Credit',
				lines: [
					{ id: 'ny.it209.l32', label: 'Allowable federal earned income credit', value: '83.00', computed: true },
					{ id: 'ny.it209.l42', label: 'Noncustodial parent New York State EIC before limitation', value: '866.00', computed: true },
					{ id: 'ny.it209.l43', label: 'Noncustodial parent New York State earned income credit', value: '866.00', computed: true }
				]
			};
		}

		if (params.form === 'ny.it227') {
			return {
				form: 'ny.it227',
				title: 'Form IT-227 — New York State Voluntary Contributions',
				lines: [
					{ id: 'ny.it227.l1', label: 'Form IT-227 Line 1: Return a Gift to Wildlife', value: '25.00', computed: true },
					{ id: 'ny.it227.p2.l1', label: 'Total New York State voluntary contributions', value: '25.00', computed: true }
				]
			};
		}

		// Fallback for schedule
		return {
			form: params.form,
			title: `Form ${params.form}`,
			lines: [
				{ id: `${params.form}.l1`, label: 'General Line Item', value: '0.00', computed: true }
			]
		};
	}

	public async explain(params: { id: LineId }): Promise<Explanation> {
		const comp = this.computeReturn();

		if (params.id === 'us.f1040.l11' || params.id === 'us.f1040.agi') {
			return {
				id: 'us.f1040.l11',
				label: 'Form 1040, Line 11 — Adjusted Gross Income (AGI)',
				value: comp.agi,
				formula: 'Line 9 (Total Income: $85,550.00) − Line 10 (Adjustments: $0.00)',
				inputs: [
					{ id: 'us.f1040.l9', label: 'Total income (Line 9)', value: comp.totalIncome },
					{ id: 'us.f1040.l10', label: 'Adjustments to income (Line 10)', value: comp.studentLoanDeduction }
				],
				citations: [
					{ text: 'IRC §62(a) — Adjusted gross income defined', url: 'https://www.law.cornell.edu/uscode/text/26/62' },
					{ text: '2025 Instructions for Form 1040, Line 11, p. 32' }
				]
			};
		}

		if (params.id === 'us.f1040.l15') {
			return {
				id: 'us.f1040.l15',
				label: 'Form 1040, Line 15 — Taxable Income',
				value: comp.taxableIncome,
				formula: 'max(0, Line 11 (AGI: $85,550.00) − Line 12 (Standard Deduction: $15,000.00))',
				inputs: [
					{ id: 'us.f1040.l11', label: 'Adjusted Gross Income (Line 11)', value: comp.agi },
					{ id: 'us.f1040.l12', label: 'Standard deduction (Line 12)', value: comp.standardDeduction }
				],
				citations: [
					{ text: 'IRC §63 — Taxable income defined' },
					{ text: 'Rev. Proc. 2024-40 §3.15 — 2025 Standard Deduction Amounts' },
					{ text: '2025 Instructions for Form 1040, Line 15, p. 34' }
				]
			};
		}

		if (params.id === 'us.f1040.l16') {
			return {
				id: 'us.f1040.l16',
				label: 'Form 1040, Line 16 — Income Tax',
				value: comp.tax,
				formula: '10% on $11,925 ($1,192.50) + 12% on ($48,475 − $11,925 = $36,550 → $4,386.00) + 22% on ($70,550 − $48,475 = $22,075 → $4,856.50)',
				inputs: [
					{ id: 'us.f1040.l15', label: 'Taxable income (Line 15)', value: comp.taxableIncome }
				],
				citations: [
					{ text: 'IRC §1(j) — Tax imposed on individuals (2025 rates)' },
					{ text: 'Rev. Proc. 2024-40 §3.01 — Tax Rate Tables for Tax Year 2025' }
				]
			};
		}

		if (params.id === 'us.f1040.l34') {
			return {
				id: 'us.f1040.l34',
				label: 'Form 1040, Line 34 — Amount Overpaid (Federal Refund)',
				value: comp.usRefundOrOwed.startsWith('+') ? comp.usRefundOrOwed.slice(1) : '0.00',
				formula: 'Line 33 (Total Payments: $11,200.00) − Line 24 (Total Tax: $10,435.00)',
				inputs: [
					{ id: 'us.f1040.l33', label: 'Total Payments (Line 33)', value: comp.fedWithholding },
					{ id: 'us.f1040.l24', label: 'Total Tax (Line 24)', value: comp.totalTax }
				],
				citations: [
					{ text: 'IRC §6401 — Amounts treated as overpayments' },
					{ text: '2025 Instructions for Form 1040, Line 34, p. 61' }
				]
			};
		}

		if (params.id === 'ca.f540.l111') {
			return {
				id: 'ca.f540.l111',
				label: 'California Form 540, Line 111 — Amount You Owe',
				value: comp.caRefundOrOwed,
				formula: 'Line 71 (California Tax Withheld: $4,120.00) − Line 48 (Total CA Tax: $4,297.00)',
				inputs: [
					{ id: 'ca.f540.l71', label: 'California Income Tax Withheld (Line 71)', value: comp.caWithholding },
					{ id: 'ca.f540.l48', label: 'Total California Tax (Line 48)', value: comp.totalCaTax }
				],
				citations: [
					{ text: 'California Revenue & Taxation Code §19001' },
					{ text: '2025 FTB 540 Booklet, Line 111, p. 19' }
				]
			};
		}

		// Generic explanation fallback
		return {
			id: params.id,
			label: `Line ${params.id}`,
			value: '0.00',
			formula: 'Direct fact or sum from supporting schedules',
			inputs: [],
			citations: [{ text: 'Official 2025 IRS/FTB Tax Forms & Instructions' }]
		};
	}

	public async getSummary(): Promise<Summary> {
		const comp = this.computeReturn();
		return {
			jurisdictions: this.buildSummaryJurisdictions(comp)
		};
	}

	public async getDiagnostics(): Promise<Diagnostic[]> {
		return [
			{
				severity: 'info',
				message: 'Direct deposit bank details have not been entered yet; refund will be issued via paper check.',
				ids: ['us.f1040.l35b', 'us.f1040.l35d'],
				citation: 'i1040 (2025) p. 62, Lines 35b through 35d'
			},
			{
				severity: 'warning',
				message: 'California Form 540 indicates an amount owed of $177.00. Payment voucher FTB 3582 will be generated.',
				ids: ['ca.f540.l111'],
				citation: '2025 FTB 540 Booklet, Line 111'
			},
			{
				severity: 'info',
				message: 'Form 1099-INT interest income ($450.00) is below $1,500 threshold; Schedule B is optional but included for clarity.',
				ids: ['us.f1040.l2b', 'us.schb'],
				citation: '2025 Instructions for Schedule B (Form 1040)'
			}
		];
	}

	private computeMockCapitalGainLossCents(): bigint {
		let netCents = 0n;
		const lotIndices = new Set<string>();
		for (const key of this.facts.keys()) {
			const match = /^us\.1099-b\.(\d+)\./.exec(key);
			if (match) lotIndices.add(match[1]);
		}
		for (const idx of lotIndices) {
			const complete = this.facts.get(`us.1099-b.${idx}.records_complete`) === true;
			const reviewed = this.facts.get(`us.1099-b.${idx}.wash_sale_reviewed`) === true;
			const proceeds = this.facts.get(`us.1099-b.${idx}.box1d`);
			const basis = this.facts.get(`us.1099-b.${idx}.box1e`);
			if (complete && reviewed && typeof proceeds === 'string' && typeof basis === 'string') {
				netCents += moneyToCents(proceeds) - moneyToCents(basis);
			}
		}
		const priorL16 = this.facts.get('us.capital_loss.prior.schd_l16');
		const priorL21 = this.facts.get('us.capital_loss.prior.schd_l21');
		if (typeof priorL16 === 'string' && typeof priorL21 === 'string') {
			const carryoverCents = moneyToCents(priorL16) - moneyToCents(priorL21);
			if (carryoverCents < 0n) {
				netCents += carryoverCents;
			}
		}
		const filingStatus = (this.facts.get('us.filing_status') as string) || 'single';
		const lossLimitCents = filingStatus === 'mfs' ? -150000n : -300000n;
		return netCents < lossLimitCents ? lossLimitCents : netCents;
	}

	public async import1099bCsv(params: {
		path: string;
		start_index?: number;
		wash_sale_reviewed?: boolean;
	}): Promise<Import1099bResult> {
		if (!params.path.trim()) {
			throw new Error('CSV file path is required.');
		}
		const startIndex = params.start_index ?? 0;
		const washSaleReviewed = params.wash_sale_reviewed ?? false;
		const root = `us.1099-b.${startIndex}`;
		this.facts.set(`${root}.box1a`, 'SYNTHETIC DEMO LOT');
		this.facts.set(`${root}.box1d`, '5000.00');
		this.facts.set(`${root}.box1e`, '3500.00');
		this.facts.set(`${root}.box2`, 'short');
		this.facts.set(`${root}.box12`, true);
		this.facts.set(`${root}.records_complete`, true);
		this.facts.set(`${root}.wash_sale_reviewed`, washSaleReviewed);

		const warnings: ImportWarning[] = [];
		if (!washSaleReviewed) {
			warnings.push({
				kind: 'wash_sale_review_required',
				lot_index: startIndex,
				row: 2,
				field: 'wash_sale_reviewed',
				message: `Cross-account/spouse/IRA wash-sale review not yet confirmed for lot ${startIndex}`
			});
		}

		return {
			imported_lots: 1,
			facts_applied: 7,
			skipped_facts: [],
			warnings,
			delta: this.calculateDelta()
		};
	}

	public async getCarryoverHistory(): Promise<CarryoverHistory | null> {
		return this.carryoverHistory ? structuredClone(this.carryoverHistory) : null;
	}

	public async setCarryoverHistory(
		history: CarryoverHistory | null
	): Promise<CarryoverHistory | null> {
		this.carryoverHistory = history ? structuredClone(history) : null;
		return this.carryoverHistory ? structuredClone(this.carryoverHistory) : null;
	}

	public async importPriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<ImportPriorReturnResult> {
		if (!params.path.trim()) {
			throw new Error('Prior-year return file path is required.');
		}
		void params.passphrase;
		const priorYear = this.taxYear - 1;
		this.facts.set('us.capital_loss.prior.taxable_income', '45000.00');
		this.facts.set('us.capital_loss.prior.schd_l7', '-1500.00');
		this.facts.set('us.capital_loss.prior.schd_l15', '-4500.00');
		this.facts.set('us.capital_loss.prior.schd_l16', '-6000.00');
		this.facts.set('us.capital_loss.prior.schd_l21', '-3000.00');
		const history: CarryoverHistory = {
			capital_loss: {
				origin_year: priorYear,
				original_short_term_loss: '1500.00',
				original_long_term_loss: '4500.00',
				notes: `Imported from ${priorYear} return`,
				prior_years: [
					{
						tax_year: priorYear,
						opening_short_term: '0.00',
						opening_long_term: '0.00',
						current_year_net_gain_or_loss: '-6000.00',
						deducted_against_ordinary_income: '3000.00',
						ending_short_term: '1500.00',
						ending_long_term: '1500.00',
						source: 't4a_import'
					}
				]
			},
			charitable: [],
			digital_assets_answer: this.carryoverHistory?.digital_assets_answer ?? null,
			rental_assets: this.carryoverHistory?.rental_assets ? structuredClone(this.carryoverHistory.rental_assets) : [],
			mortgage_points: this.carryoverHistory?.mortgage_points ? structuredClone(this.carryoverHistory.mortgage_points) : []
		};
		this.carryoverHistory = structuredClone(history);

		return {
			prior_tax_year: priorYear,
			facts_applied: 5,
			skipped_facts: [],
			capital_loss: {
				taxable_income: '45000.00',
				schd_l7: '-1500.00',
				schd_l15: '-4500.00',
				schd_l16: '-6000.00',
				schd_l21: '-3000.00',
				short_term_carryover: '1500.00',
				long_term_carryover: '1500.00'
			},
			charitable_count: 0,
			rental_passive_count: 0,
			asset_count: 0,
			carryover_history: history,
			warnings: [],
			delta: this.calculateDelta()
		};
	}

	public async comparePriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<YearOverYearComparison> {
		const path = params.path.trim();
		if (!path) {
			throw new Error('Prior-year return file path is required.');
		}
		const saved = this.saved.get(path);
		if (saved?.passphrase) {
			if (!params.passphrase) {
				throw { code: 'crypto', message: 'encryption error: passphrase required to open encrypted file' };
			}
			if (params.passphrase !== saved.passphrase) {
				throw { code: 'crypto', message: 'encryption error: decryption failed: invalid passphrase or corrupted data' };
			}
		}

		const comp = this.computeReturn();
		const makeLine = (
			id: LineId,
			label: string,
			category: YearOverYearLine['category'],
			priorValue: string | null,
			currentValue: string | null
		): YearOverYearLine => ({
			id,
			label,
			category,
			prior_value: priorValue,
			current_value: currentValue,
			delta: priorValue !== null && currentValue !== null ? subMoney(currentValue, priorValue) : null
		});

		const lines: YearOverYearLine[] = [
			makeLine('us.f1040.l1z', 'Wages, salaries, tips', 'income', '78000.00', comp.w2Wages),
			makeLine('us.f1040.l2b', 'Taxable interest', 'income', '320.00', comp.interestIncome),
			makeLine('us.f1040.l3b', 'Ordinary dividends', 'income', '500.00', comp.ordinaryDividends),
			makeLine('us.f1040.l9', 'Total income', 'income', '78820.00', comp.totalIncome),
			makeLine('us.f1040.l11', 'Adjusted gross income (AGI)', 'income', '78820.00', comp.agi),
			makeLine('us.f1040.l12', 'Standard or itemized deduction', 'deductions', '14600.00', comp.standardDeduction),
			makeLine('us.f1040.l15', 'Taxable income', 'deductions', '64220.00', comp.taxableIncome),
			makeLine('us.f1040.l24', 'Total federal tax', 'tax_and_credits', '9150.00', comp.totalTax),
			makeLine('us.f1040.l33', 'Total federal payments & withholding', 'payments', '9800.00', comp.fedWithholding)
		];

		if (this.states.includes('ca')) {
			lines.push(
				makeLine('ca.f540.l13', 'California AGI', 'state', '78820.00', comp.caAgi),
				makeLine('ca.f540.l48', 'Total California tax', 'state', '3850.00', comp.totalCaTax),
				makeLine('ca.f540.l71', 'California tax withheld', 'state', '3700.00', comp.caWithholding)
			);
		}
		if (this.states.includes('ny')) {
			lines.push(
				makeLine('ny.it201.l33', 'New York AGI', 'state', '78820.00', comp.agi),
				makeLine('ny.it201.l46', 'Total New York State tax', 'state', '3900.00', comp.nyTotalTax),
				makeLine('ny.it201.l72', 'New York tax withheld', 'state', '4100.00', comp.nyWithholding)
			);
		}

		return {
			prior_tax_year: this.taxYear - 1,
			current_tax_year: this.taxYear,
			lines
		};
	}

	public async previewPdfDocuments(params: { path: string }): Promise<PdfDocumentPreviewResult> {
		if (!params.path.trim()) {
			throw new Error('PDF file path is required.');
		}
		return {
			documents: [
				{
					kind: 'w2',
					page: 1,
					boxes: {
						c: 'Northstar Labs Inc',
						b: '00-0000099', // pii-ok synthetic mock EIN
						'1': '92000.00',
						'2': '13400.00',
						'3': '92000.00',
						'4': '5704.00',
						'5': '92000.00',
						'6': '1334.00',
						'15': 'CA',
						'16': '92000.00',
						'17': '4650.00'
					},
					confidence_notes: [
						'Parsed local PDF text layer on page 1 without OCR.',
						'Verify Box 1 wages and Box 2 withholding against your printed Form W-2.'
					]
				}
			],
			warnings: [
				{
					kind: 'pii_column_stripped',
					field: 'a',
					message: 'Employee SSN (Box a) was masked and omitted during local PDF text extraction.'
				}
			]
		};
	}

	public async listExportForms(): Promise<ExportFormPreview[]> {
		const year = this.taxYear;
		const summary = this.calculateDelta().summary;
		const items: ExportFormPreview[] = [
			{
				jurisdiction: 'us',
				form: 'f1040',
				code: `Form 1040 (${year})`,
				name: 'U.S. Individual Income Tax Return',
				copies: 1
			}
		];
		const has1099b = this.getDocuments().some((doc) => doc.kind.toLowerCase() === '1099-b');
		if (has1099b && year === 2025) {
			items.push(
				{
					jurisdiction: 'us',
					form: 'schd',
					code: 'Schedule D (Form 1040)',
					name: 'Capital Gains and Losses',
					copies: 1
				},
				{
					jurisdiction: 'us',
					form: 'f8949',
					code: `Form 8949 (${year})`,
					name: 'Sales and Other Dispositions of Capital Assets',
					copies: 1
				}
			);
		}
		if (this.facts.get('us.schb.required') === true || this.getDocuments().some((d) => d.kind === '1099-int' || d.kind === '1099-div')) {
			items.push({
				jurisdiction: 'us',
				form: 'schb',
				code: 'Schedule B (Form 1040)',
				name: 'Interest and Ordinary Dividends',
				copies: 1
			});
		}
		const usJur = summary.jurisdictions.find((j) => j.id === 'us');
		if (usJur?.refund_or_owed.startsWith('-')) {
			items.push({
				jurisdiction: 'us',
				form: 'f1040v',
				code: `Form 1040-V (${year})`,
				name: 'Federal Payment Voucher (balance due)',
				copies: 1
			});
		}
		for (const jur of summary.jurisdictions) {
			if (jur.id === 'us') continue;
			if (jur.id === 'ca') {
				items.push({
					jurisdiction: 'ca',
					form: 'f540',
					code: `California Form 540 (${year})`,
					name: 'California Resident Income Tax Return',
					copies: 1
				});
				if (year === 2025) {
					items.push({
						jurisdiction: 'ca',
						form: 'schca',
						code: `CA Schedule CA (540) (${year})`,
						name: 'California Adjustments — Residents',
						copies: 1
					});
				}
			} else if (jur.id === 'ny') {
				items.push({
					jurisdiction: 'ny',
					form: 'it201',
					code: `New York Form IT-201 (${year})`,
					name: 'Resident Income Tax Return',
					copies: 1
				});
			} else {
				items.push({
					jurisdiction: jur.id,
					form: 'return',
					code: `${jur.label} Return (${year})`,
					name: 'State individual income tax return & schedules',
					copies: 1
				});
			}
		}
		return items;
	}

	public async exportPdf(params: { path: string }): Promise<ExportPdfResult> {
		void params;
		if (this.taxYear !== 2025) {
			throw new Error(
				`Official fillable IRS PDFs for tax year ${this.taxYear} have not been published yet; paper-filing PDF export requires final ${this.taxYear} forms.`
			);
		}
		return {
			pages: 6,
			forms: ['Form 1040', 'Schedule B (Form 1040)', 'California Form 540', 'CA Schedule CA (540)', 'Payment Voucher FTB 3582']
		};
	}

	private mockAgentSettings: PublicAgentSettings = {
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

	public async listAgentProviders(): Promise<ProviderMetaOption[]> {
		return DEFAULT_AGENT_PROVIDERS.map((p) => ({
			...p,
			recommended_models: p.recommended_models ? [...p.recommended_models] : []
		}));
	}

	public async getAgentSettings(): Promise<PublicAgentSettings> {
		return { ...this.mockAgentSettings };
	}

	public async saveAgentSettings(update: SettingsUpdatePayload): Promise<PublicAgentSettings> {
		this.mockAgentSettings = {
			...this.mockAgentSettings,
			provider_id: update.provider_id ?? this.mockAgentSettings.provider_id,
			model: update.model ?? this.mockAgentSettings.model,
			has_api_key: update.clear_api_key
				? false
				: Boolean(update.api_key?.trim() || this.mockAgentSettings.has_api_key),
			base_url: update.base_url ?? this.mockAgentSettings.base_url,
			mcp_enabled: update.mcp_enabled ?? this.mockAgentSettings.mcp_enabled,
			pseudonymize_pii: update.pseudonymize_pii ?? this.mockAgentSettings.pseudonymize_pii,
			cli_binary_override: update.clear_cli_binary_override
				? null
				: (update.cli_binary_override ?? this.mockAgentSettings.cli_binary_override),
			configured: true
		};
		return { ...this.mockAgentSettings };
	}

	public async extractDocumentWithAgent(params: {
		provider_id?: string;
		prompt_note?: string;
		attachments: AgentAttachmentInput[];
		run_id?: string;
		onProgress?: (event: AgentProgressEvent) => void;
	}): Promise<ExtractOutcomePayload> {
		const providerId = params.provider_id || this.mockAgentSettings.provider_id;
		const runId = params.run_id ?? 'mock-run';
		params.onProgress?.({
			run_id: runId,
			kind: 'status',
			phase: 'prepare',
			message: `Preparing ${params.attachments.length} attachment(s) for ${providerId}…`
		});
		if (providerId.startsWith('free:')) {
			return {
				outcome: 'prompt_for_user',
				prompt: `Extract tax form boxes for TY${this.taxYear} as StagedIntake JSON. ${params.prompt_note ?? ''}`.trim(),
				schema_json: JSON.stringify({ schema_version: 1, tax_year: this.taxYear, source_provider: providerId, documents: [], facts: {} }, null, 2),
				target_url: providerId === 'free:claude' ? 'https://claude.ai/' : providerId === 'free:gemini' ? 'https://gemini.google.com/' : 'https://chatgpt.com/'
			};
		}
		params.onProgress?.({
			run_id: runId,
			kind: 'thinking',
			phase: 'invoke',
			message: `Running ${providerId} (demo preview)…`
		});
		const intake: StagedIntakeDraft = {
			schema_version: 1,
			tax_year: this.taxYear,
			source_provider: providerId,
			documents: [
				{
					kind: 'w2',
					owner: 'taxpayer',
					boxes: { '1': '78500.00', '2': '10400.00' },
					confidence_notes: ['Demo preview extraction']
				}
			],
			facts: {},
			notes: []
		};
		const rawText = JSON.stringify(intake, null, 2);
		params.onProgress?.({
			run_id: runId,
			kind: 'completed',
			phase: 'done',
			message: 'Extracted 1 document (2 boxes). Ready for review.',
			detail: rawText
		});
		return {
			outcome: 'staged',
			raw_text: rawText,
			intake
		};
	}

	public async validateStagedIntake(intake: StagedIntakeDraft): Promise<ValidationReport> {
		const sanitized = structuredClone(intake);
		sanitized.documents = coalesceStaged1099BDocuments(sanitized.documents);
		const duplicates = detectDuplicateStagedDocuments(sanitized.documents, this.documents);
		const issues = duplicates.map((d) => ({
			severity: 'warning' as const,
			field: `documents[${d.staged_index}]`,
			message: d.reason
		}));
		return {
			valid: true,
			sanitized,
			warnings: [],
			issues,
			duplicates
		};
	}

	public async applyStagedIntake(intake: StagedIntakeDraft): Promise<ApplyStagedIntakeResult> {
		let documentsAdded = 0;
		for (const doc of intake.documents) {
			await this.addDocument({ kind: doc.kind, owner: doc.owner, data: doc.boxes });
			documentsAdded += 1;
		}
		let factsApplied = 0;
		for (const [id, value] of Object.entries(intake.facts)) {
			await this.setFact({ id, value });
			factsApplied += 1;
		}
		const delta = this.calculateDelta();
		return {
			documents_added: documentsAdded,
			facts_applied: factsApplied,
			warnings: [],
			summary: delta.summary
		};
	}

	public async exportPdfBytes(): Promise<ExportPdfBytesResult> {
		const res = await this.exportPdf({ path: 'demo.pdf' });
		return { bytes_base64: bytesToBase64(MOCK_PDF_STUB_BYTES), pages: res.pages, forms: res.forms };
	}

	public async listStateFormBlanks(params: { jurisdiction: string }): Promise<BlankCacheEntry[]> {
		const jur = params.jurisdiction.trim().toLowerCase();
		return [...this.blankCache.values()]
			.filter((entry) => entry.jurisdiction === jur)
			.map((entry) => ({ ...entry }));
	}

	public async downloadStateFormBlank(params: { source_id: string }): Promise<BlankCacheEntry> {
		const existing = this.blankCache.get(params.source_id);
		if (!existing) {
			throw new Error(`Unknown official state blank: ${params.source_id}`);
		}
		const updated: BlankCacheEntry = { ...existing, cached: true, verified: true };
		this.blankCache.set(params.source_id, updated);
		return { ...updated };
	}

	public async computeAmendment(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView> {
		return this.buildMockAmendment(params.inputs);
	}

	public async computeAmendmentBytes(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView> {
		return this.buildMockAmendment(params.inputs);
	}

	public async exportAmendmentPdf(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
		path: string;
	}): Promise<ExportPdfResult> {
		const view = this.buildMockAmendment(params.inputs);
		if (!view.export_ready) {
			throw new Error(view.export_blocked_reason ?? 'Form 1040-X export blocked.');
		}
		return { pages: 3, forms: ['f1040x'] };
	}

	public async exportAmendmentPdfBytes(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<ExportPdfBytesResult> {
		const view = this.buildMockAmendment(params.inputs);
		if (!view.export_ready) {
			throw new Error(view.export_blocked_reason ?? 'Form 1040-X export blocked.');
		}
		return {
			bytes_base64: bytesToBase64(MOCK_PDF_STUB_BYTES),
			pages: 3,
			forms: ['f1040x']
		};
	}

	private buildMockAmendment(inputs: AmendInputs): AmendReturnView {
		const agi = String(this.facts.get('us.f1040.l11a') ?? '0.00');
		const status = String(this.facts.get('us.filing_status') ?? 'single');
		const is2025 = this.taxYear === 2025;
		const ready = is2025 && inputs.explanation.trim().length > 0;
		return {
			tax_year: this.taxYear,
			filing_status_original: status,
			filing_status_amended: status,
			tax_method: 'Table.',
			lines: [
				{
					line: '1',
					label: 'Adjusted gross income',
					col_a: agi,
					col_b: '0.00',
					col_c: agi,
					citation: 'irs.f1040x.2025'
				}
			],
			amount_you_owe: '0.00',
			overpayment: '0.00',
			refund: '0.00',
			applied_to_estimated_tax: inputs.apply_to_next_year_est ?? '0.00',
			dependents_children_counts: [0, 0, 0],
			dependents_other_counts: [0, 0, 0],
			explanation: inputs.explanation,
			mailing_address: ['Department of the Treasury', 'Internal Revenue Service'],
			diagnostics: [],
			export_ready: ready,
			export_blocked_reason: !is2025
				? `Official fillable IRS Form 1040-X PDF for tax year ${this.taxYear} is still draft/unpublished.`
				: inputs.explanation.trim().length === 0
					? 'Enter a Part II Explanation of Changes before exporting Form 1040-X.'
					: null
		};
	}

	private mockUpdateSettings: UpdateSettings = { auto_check: true };

	public async getUpdateSettings(): Promise<UpdateSettings> {
		return { ...this.mockUpdateSettings };
	}

	public async saveUpdateSettings(settings: UpdateSettings): Promise<UpdateSettings> {
		this.mockUpdateSettings = { auto_check: Boolean(settings.auto_check) };
		return { ...this.mockUpdateSettings };
	}

	public async checkForUpdates(currentVersionOverride?: string): Promise<UpdateCheckResult> {
		const ver = currentVersionOverride || '0.1.1';
		return {
			current_version: ver,
			latest_version: ver,
			update_available: false,
			release_url: 'https://github.com/shyoo/taxreturn4all/releases',
			release_notes: '',
			published_at: null,
			asset_name: null,
			asset_url: null,
			asset_size: null,
			asset_sha256: null,
			install_kind: 'per_user_nsis',
			can_auto_install_no_uac: true,
			install_note: 'Per-user install · Updates automatically with no UAC admin prompt.'
		};
	}

	public async installUpdate(): Promise<void> {
		// No-op in offline mock engine.
	}

	public async openExternalUrl(): Promise<void> {
		// No-op in offline mock engine.
	}
}
