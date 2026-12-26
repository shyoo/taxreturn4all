import { invoke } from '@tauri-apps/api/core';
import type { EngineClient } from './client';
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

/**
 * TauriEngine connects to the desktop Rust engine via Tauri invoke IPC commands.
 */
export class TauriEngine implements EngineClient {
	public async listJurisdictions(params?: { tax_year?: number }): Promise<StateMeta[]> {
		return await invoke<StateMeta[]>('list_jurisdictions', {
			tax_year: params?.tax_year
		});
	}

	public async listForms(): Promise<StateFormMeta[]> {
		return await invoke<StateFormMeta[]>('list_forms', {});
	}

	public async newReturn(params: { tax_year: number; states: string[] }): Promise<ReturnHandle> {
		return await invoke<ReturnHandle>('new_return', {
			tax_year: params.tax_year,
			states: params.states
		});
	}

	public async openReturn(params: { path: string; passphrase?: string }): Promise<ReturnHandle> {
		return await invoke<ReturnHandle>('open_return', {
			path: params.path,
			passphrase: params.passphrase
		});
	}

	public async saveReturn(params: {
		path: string;
		passphrase?: string;
		resume?: ResumeState;
	}): Promise<void> {
		await invoke('save_return', {
			path: params.path,
			passphrase: params.passphrase,
			...(params.resume ? { resume: params.resume } : {})
		});
	}

	public async setUnsavedChanges(dirty: boolean): Promise<void> {
		await invoke('set_unsaved_changes', { dirty });
	}

	public async confirmCloseWindow(): Promise<void> {
		await invoke('confirm_close_window', {});
	}

	public async setFact(params: { id: FactId; value: FactValue | null }): Promise<Delta> {
		return await invoke<Delta>('set_fact', {
			id: params.id,
			value: params.value
		});
	}

	public async addDocument(params: { kind: string; owner?: string; data: Record<string, string> }): Promise<Delta> {
		return await invoke<Delta>('add_document', {
			kind: params.kind,
			owner: params.owner,
			data: params.data
		});
	}

	public async removeDocument(params: { doc_id: string }): Promise<Delta> {
		return await invoke<Delta>('remove_document', {
			doc_id: params.doc_id
		});
	}

	public async getInterview(params?: { section?: string }): Promise<InterviewPage> {
		return await invoke<InterviewPage>('get_interview', {
			section: params?.section
		});
	}

	public async getForm(params: { form: string }): Promise<FormView> {
		return await invoke<FormView>('get_form', {
			form: params.form
		});
	}

	public async explain(params: { id: LineId }): Promise<Explanation> {
		return await invoke<Explanation>('explain', {
			id: params.id
		});
	}

	public async getSummary(): Promise<Summary> {
		return await invoke<Summary>('get_summary', {});
	}

	public async getDiagnostics(): Promise<Diagnostic[]> {
		return await invoke<Diagnostic[]>('get_diagnostics', {});
	}

	public async exportPdf(params: { path: string }): Promise<ExportPdfResult> {
		return await invoke<ExportPdfResult>('export_pdf', {
			path: params.path
		});
	}
	public async addGroupInstance(params: { group: string }): Promise<GroupChange> {
		return await invoke<GroupChange>('add_group_instance', { group: params.group });
	}

	public async removeGroupInstance(params: { group: string; index: number }): Promise<GroupChange> {
		return await invoke<GroupChange>('remove_group_instance', {
			group: params.group,
			index: params.index
		});
	}

    public async getDocuments(): Promise<TaxDocument[]> {
        const docs = await invoke<{ id: string; kind: string; owner: string; data: Record<string, string> }[]>('get_documents');
        return docs.map((doc) => {
            const data = fromBoxes(doc.data, doc.kind);
            if (doc.kind === 'capital-sale') {
                const label = data.digital_asset === 'true' ? 'Crypto Sale' : 'Capital Sale';
                const desc = (data.description || '').trim();
                return { ...doc, title: desc ? `${label}: ${desc}` : label, data };
            }
            const label = doc.kind === 'w2' ? 'W-2' : doc.kind.toUpperCase();
            const party = doc.kind === 'w2' ? data.employer_name : data.payer_name;
            return { ...doc, title: party ? `${label}: ${party}` : label, data };
        });
    }
    public async updateDocument(doc: TaxDocument): Promise<Delta> {
        return invoke<Delta>('update_document', {
            doc_id: doc.id,
            data: toBoxes(doc.data),
            ...(doc.owner ? { owner: doc.owner } : {})
        });
    }

	public async import1099bCsv(params: {
		path: string;
		start_index?: number;
		wash_sale_reviewed?: boolean;
	}): Promise<Import1099bResult> {
		return await invoke<Import1099bResult>('import_1099b_csv', {
			path: params.path,
			start_index: params.start_index,
			wash_sale_reviewed: params.wash_sale_reviewed
		});
	}

	public async importPriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<ImportPriorReturnResult> {
		return await invoke<ImportPriorReturnResult>('import_prior_return', {
			path: params.path,
			passphrase: params.passphrase
		});
	}

	public async getCarryoverHistory(): Promise<CarryoverHistory | null> {
		return await invoke<CarryoverHistory | null>('get_carryover_history', {});
	}

	public async setCarryoverHistory(
		history: CarryoverHistory | null
	): Promise<CarryoverHistory | null> {
		return await invoke<CarryoverHistory | null>('set_carryover_history', { history });
	}

	public async comparePriorReturn(params: {
		path: string;
		passphrase?: string;
	}): Promise<YearOverYearComparison> {
		return await invoke<YearOverYearComparison>('compare_prior_return', {
			path: params.path,
			passphrase: params.passphrase
		});
	}

	public async previewPdfDocuments(params: { path: string }): Promise<PdfDocumentPreviewResult> {
		return await invoke<PdfDocumentPreviewResult>('preview_pdf_documents', {
			path: params.path
		});
	}

	public async openReturnBytes(params: {
		bytes_base64: string;
		passphrase?: string;
	}): Promise<ReturnHandle> {
		return await invoke<ReturnHandle>('open_return_bytes', {
			bytes_base64: params.bytes_base64,
			passphrase: params.passphrase
		});
	}

	public async saveReturnBytes(params: {
		passphrase?: string;
		resume?: ResumeState;
	}): Promise<string> {
		return await invoke<string>('save_return_bytes', {
			passphrase: params.passphrase,
			...(params.resume ? { resume: params.resume } : {})
		});
	}

	public async getDefaultSaveDir(): Promise<string> {
		return await invoke<string>('get_default_save_dir', {});
	}

	public async getAutoSaveSettings(): Promise<AutoSaveSettings> {
		return await invoke<AutoSaveSettings>('get_autosave_settings', {});
	}

	public async saveAutoSaveSettings(
		update: AutoSaveSettingsUpdate
	): Promise<AutoSaveSettingsUpdateResult> {
		return await invoke<AutoSaveSettingsUpdateResult>('save_autosave_settings', { update });
	}

	public async autosaveReturn(params: {
		path?: string;
		passphrase?: string;
		resume?: ResumeState;
		force?: boolean;
	} = {}): Promise<AutoSaveResult> {
		return await invoke<AutoSaveResult>('autosave_return', {
			path: params.path ?? null,
			passphrase: params.passphrase ?? null,
			...(params.resume ? { resume: params.resume } : {}),
			force: params.force ?? false
		});
	}

	public async listHistorySnapshots(): Promise<HistorySnapshotMeta[]> {
		return await invoke<HistorySnapshotMeta[]>('list_history_snapshots', {});
	}

	public async restoreHistorySnapshot(params: {
		id: string;
		passphrase?: string;
	}): Promise<RestoredHistoryResult> {
		return await invoke<RestoredHistoryResult>('restore_history_snapshot', {
			id: params.id,
			passphrase: params.passphrase ?? null
		});
	}

	public async deleteHistorySnapshot(params: { id: string }): Promise<{ deleted: boolean }> {
		return await invoke<{ deleted: boolean }>('delete_history_snapshot', { id: params.id });
	}

	public async clearHistorySnapshots(): Promise<{ deleted_count: number }> {
		return await invoke<{ deleted_count: number }>('clear_history_snapshots', {});
	}

	public async import1099bCsvBytes(params: {
		bytes_base64: string;
		start_index?: number;
		wash_sale_reviewed?: boolean;
	}): Promise<Import1099bResult> {
		return await invoke<Import1099bResult>('import_1099b_csv_bytes', {
			bytes_base64: params.bytes_base64,
			start_index: params.start_index,
			wash_sale_reviewed: params.wash_sale_reviewed
		});
	}

	public async importPriorReturnBytes(params: {
		bytes_base64: string;
		filename?: string;
		passphrase?: string;
	}): Promise<ImportPriorReturnResult> {
		return await invoke<ImportPriorReturnResult>('import_prior_return_bytes', {
			bytes_base64: params.bytes_base64,
			filename: params.filename,
			passphrase: params.passphrase
		});
	}

	public async previewPdfDocumentsBytes(params: {
		bytes_base64: string;
	}): Promise<PdfDocumentPreviewResult> {
		return await invoke<PdfDocumentPreviewResult>('preview_pdf_documents_bytes', {
			bytes_base64: params.bytes_base64
		});
	}

	public async listExportForms(): Promise<ExportFormPreview[]> {
		return await invoke<ExportFormPreview[]>('list_export_forms', {});
	}

	public async exportPdfBytes(): Promise<ExportPdfBytesResult> {
		return await invoke<ExportPdfBytesResult>('export_pdf_bytes', {});
	}

	public async listAgentProviders(): Promise<ProviderMetaOption[]> {
		return await invoke<ProviderMetaOption[]>('list_agent_providers', {});
	}

	public async getAgentSettings(): Promise<PublicAgentSettings> {
		return await invoke<PublicAgentSettings>('get_agent_settings', {});
	}

	public async saveAgentSettings(
		update: SettingsUpdatePayload
	): Promise<PublicAgentSettings> {
		return await invoke<PublicAgentSettings>('save_agent_settings', { update });
	}

	public async extractDocumentWithAgent(params: {
		provider_id?: string;
		prompt_note?: string;
		attachments: AgentAttachmentInput[];
		run_id?: string;
		onProgress?: (event: AgentProgressEvent) => void;
	}): Promise<ExtractOutcomePayload> {
		const runId =
			params.run_id ?? `run-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
		let unlisten: (() => void) | null = null;
		if (params.onProgress) {
			try {
				const { listen } = await import('@tauri-apps/api/event');
				unlisten = await listen<AgentProgressEvent>('t4a://agent-progress', (ev) => {
					const payload = ev.payload;
					if (!payload) return;
					if (!payload.run_id || payload.run_id === runId) {
						params.onProgress?.(payload);
					}
				});
			} catch {
				// Non-Tauri browser harness or event plugin unavailable; invoke still runs cleanly.
			}
		}
		try {
			return await invoke<ExtractOutcomePayload>('extract_document_with_agent', {
				provider_id: params.provider_id,
				prompt_note: params.prompt_note,
				attachments: params.attachments,
				run_id: runId
			});
		} finally {
			unlisten?.();
		}
	}

	public async validateStagedIntake(
		intake: StagedIntakeDraft
	): Promise<ValidationReport> {
		return await invoke<ValidationReport>('validate_staged_intake', { intake });
	}

	public async applyStagedIntake(
		intake: StagedIntakeDraft
	): Promise<ApplyStagedIntakeResult> {
		return await invoke<ApplyStagedIntakeResult>('apply_staged_intake', { intake });
	}

	public async listStateFormBlanks(params: { jurisdiction: string }): Promise<BlankCacheEntry[]> {
		return await invoke<BlankCacheEntry[]>('list_state_form_blanks', {
			jurisdiction: params.jurisdiction
		});
	}

	public async downloadStateFormBlank(params: { source_id: string }): Promise<BlankCacheEntry> {
		return await invoke<BlankCacheEntry>('download_state_form_blank', {
			source_id: params.source_id
		});
	}

	public async computeAmendment(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView> {
		return await invoke<AmendReturnView>('compute_amendment', {
			original_path: params.original_path,
			original_passphrase: params.original_passphrase,
			inputs: params.inputs
		});
	}

	public async computeAmendmentBytes(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<AmendReturnView> {
		return await invoke<AmendReturnView>('compute_amendment_bytes', {
			original_bytes_base64: params.original_bytes_base64,
			original_passphrase: params.original_passphrase,
			inputs: params.inputs
		});
	}

	public async exportAmendmentPdf(params: {
		original_path: string;
		original_passphrase?: string;
		inputs: AmendInputs;
		path: string;
	}): Promise<ExportPdfResult> {
		return await invoke<ExportPdfResult>('export_amendment_pdf', {
			original_path: params.original_path,
			original_passphrase: params.original_passphrase,
			inputs: params.inputs,
			path: params.path
		});
	}

	public async exportAmendmentPdfBytes(params: {
		original_bytes_base64: string;
		original_passphrase?: string;
		inputs: AmendInputs;
	}): Promise<ExportPdfBytesResult> {
		return await invoke<ExportPdfBytesResult>('export_amendment_pdf_bytes', {
			original_bytes_base64: params.original_bytes_base64,
			original_passphrase: params.original_passphrase,
			inputs: params.inputs
		});
	}

	public async getUpdateSettings(): Promise<UpdateSettings> {
		return await invoke<UpdateSettings>('get_update_settings');
	}

	public async saveUpdateSettings(settings: UpdateSettings): Promise<UpdateSettings> {
		return await invoke<UpdateSettings>('save_update_settings', { settings });
	}

	public async checkForUpdates(currentVersionOverride?: string): Promise<UpdateCheckResult> {
		return await invoke<UpdateCheckResult>('check_for_updates', {
			current_version_override: currentVersionOverride ?? null
		});
	}

	public async installUpdate(params: {
		asset_name: string;
		asset_url: string;
		expected_sha256: string;
		install_kind: UpdateCheckResult['install_kind'];
	}): Promise<void> {
		await invoke('install_update', {
			asset_name: params.asset_name,
			asset_url: params.asset_url,
			expected_sha256: params.expected_sha256,
			install_kind: params.install_kind
		});
	}

	public async openExternalUrl(url: string): Promise<void> {
		await invoke('open_external_url', { url });
	}
}

const KIND_BOX_MAPS: Record<string, Record<string, string>> = {
	w2: {
		employer_name: 'c',
		employer_ein: 'b',
		wages_tips: '1',
		fed_withholding: '2',
		ss_wages: '3',
		ss_tax: '4',
		medicare_wages: '5',
		medicare_tax: '6',
		box7_ss_tips: '7',
		box8_allocated_tips: '8',
		box10_dependent_care: '10',
		box11_nonqualified_plans: '11',
		box12a_code: '12a.code',
		box12a_amount: '12a.amount',
		box12b_code: '12b.code',
		box12b_amount: '12b.amount',
		box12c_code: '12c.code',
		box12c_amount: '12c.amount',
		box12d_code: '12d.code',
		box12d_amount: '12d.amount',
		box13_statutory: '13.statutory',
		box13_retirement: '13.retirement',
		box13_sick_pay: '13.sick_pay',
		state: '15',
		state_wages: '16',
		state_withholding: '17',
		local_wages: '18',
		local_withholding: '19',
		locality: '20'
	},
	'1099-int': {
		payer_name: 'payer',
		box1_interest: '1',
		box2_early_withdrawal: '2',
		box3_us_savings: '3',
		box4_withholding: '4',
		box6_int_foreign_tax: '6',
		box7_int_foreign_country: '7',
		box8_tax_exempt: '8',
		foreign_tax_eligible: 'foreign_tax.is_eligible',
		foreign_tax_refundable_excess: 'foreign_tax.refundable_excess',
		foreign_tax_related_payment: 'foreign_tax.related_payment_tax'
	},
	'1099-div': {
		payer_name: 'payer',
		box1a_ordinary_dividends: '1a',
		box1b_qualified_dividends: '1b',
		box2a_cap_gain_dist: '2a',
		box2b_unrecap_1250: '2b',
		box2c_section_1202: '2c',
		box2d_collectibles: '2d',
		box2e_section_897_ordinary: '2e',
		box2f_section_897_cap_gain: '2f',
		box3_nondividend_dist: '3',
		box4_withholding: '4',
		box5_section_199a: '5',
		box6_investment_expenses: '6',
		box7_foreign_tax: '7',
		box8_foreign_country: '8',
		box9_cash_liquidation: '9',
		box10_noncash_liquidation: '10',
		box11_fatca: '11',
		box12_exempt_interest_div: '12',
		box13_private_activity_div: '13',
		box14_div_state: '14',
		box15_div_state_id: '15',
		box16_div_state_withholding: '16',
		foreign_tax_eligible: 'foreign_tax.is_eligible',
		foreign_tax_refundable_excess: 'foreign_tax.refundable_excess',
		foreign_tax_related_payment: 'foreign_tax.related_payment_tax'
	},
	'1099-g': {
		box1_unemployment: '1',
		box2_state_refund: '2',
		box3_tax_year: '3',
		box4_withholding: '4',
		box11_state_withholding: '11'
	},
	'1099-r': {
		payer_name: 'payer',
		box1_gross: '1',
		box2a_taxable: '2a',
		box4_withholding: '4',
		box5_employee_contrib: '5',
		box7_code: '7',
		box7_ira_sep_simple: '7.ira_sep_simple',
		is_conversion: 'is_conversion',
		has_qcd: 'has_qcd',
		qcd_amount: 'qcd_amount',
		box14_state_withholding: '14',
		box15_state: '15'
	},
	'ssa-1099': {
		box3_benefits_paid: '3',
		box4_benefits_repaid: '4',
		box5_net_benefits: '5',
		box6_withholding: '6'
	},
	'1099-nec': {
		payer_name: 'payer',
		box1_compensation: '1',
		box4_withholding: '4'
	},
	'1099-misc': {
		payer_name: 'payer',
		box1_rents: '1',
		box2_royalties: '2',
		box3_other_income: '3',
		box4_withholding: '4',
		box8_substitute_payments: '8',
		box16_state_withholding: '16'
	},
	'1099-b': {
		payer_name: 'payer',
		entry_mode: 'entry_mode',
		box1a_description: '1a',
		box1b_date_acquired: '1b',
		box1c_date_sold: '1c',
		box1d_proceeds: '1d',
		box1e_basis: '1e',
		correct_basis: 'correct_basis',
		box1g_wash_sale: '1g',
		box2_term: '2',
		box4_withholding: '4',
		box5_noncovered: '5',
		box12_basis_reported: '12',
		records_complete: 'records_complete',
		wash_sale_reviewed: 'wash_sale_reviewed'
	},
	'1099-k': {
		payer_name: 'payer',
		box1a_gross_payment_card: '1a',
		box4_withholding: '4'
	},
	w2g: {
		payer_name: 'payer',
		box1_winnings: '1',
		box4_withholding: '4',
		box15_state_withholding: '15'
	},
	'1098': {
		payer_name: 'payer',
		box1_mortgage_interest: '1',
		box2_mortgage_principal: '2',
		box3_origination_date: '3',
		box4_overpaid_refund: '4',
		box5_mortgage_insurance: '5',
		box6_points_paid: '6',
		box7_same_address: '7',
		box9_num_properties: '9',
		box10_other: '10',
		box11_acquisition_date: '11'
	},
	'1098-e': {
		payer_name: 'payer',
		box1_student_loan_interest: '1'
	},
	'1098-t': {
		payer_name: 'payer',
		box1_tuition_paid: '1',
		box5_scholarships: '5'
	},
	'1099-sa': {
		payer_name: 'payer',
		box1_hsa_distribution: '1',
		box2_hsa_earnings: '2',
		box3_hsa_dist_code: '3',
		box5_hsa: '5.hsa',
		box5_archer_msa: '5.archer_msa',
		box5_ma_msa: '5.ma_msa'
	},
	'5498-sa': {
		payer_name: 'payer',
		box1_archer_msa: '1',
		box2_hsa_contributions: '2',
		box3_hsa_prior_year_contributions: '3',
		box4_hsa_rollover: '4',
		box5_hsa_fmv: '5',
		box6_hsa: '6.hsa',
		box6_archer_msa: '6.archer_msa',
		box6_ma_msa: '6.ma_msa'
	}
};

const ALL_FIELDS_TO_BOXES: Record<string, string> = Object.assign(
	{},
	...Object.values(KIND_BOX_MAPS)
);

export function toBoxes(data: Record<string, string>): Record<string, string> {
	return Object.fromEntries(
		Object.entries(data)
			.filter(([, value]) => typeof value === 'string' && value.trim() !== '')
			.map(([key, value]) => [ALL_FIELDS_TO_BOXES[key] ?? key, value])
	);
}

export function fromBoxes(data: Record<string, string>, kind: string): Record<string, string> {
	const result = { ...data };
	const map = KIND_BOX_MAPS[kind];
	if (!map) return result;
	for (const [field, box] of Object.entries(map)) {
		if (box in data) {
			result[field] = data[box];
			if (field !== box) {
				delete result[box];
			}
		}
	}
	return result;
}
