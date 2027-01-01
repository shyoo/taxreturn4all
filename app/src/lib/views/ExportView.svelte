<script lang="ts">
	import Icon from '../components/Icon.svelte';
	import { MockEngine } from '../engine/mock';
	import { appState, errorMessage } from '../engine/state.svelte';
	import { TauriEngine } from '../engine/tauri';
	import type {
		AmendInputs,
		AmendReturnView,
		BlankCacheEntry,
		ExportFormPreview,
		ExportPdfResult,
		TaxDocument
	} from '../engine/types';
	import { base64ToBytes, bytesToBase64, downloadBytesAsFile } from '../util/bytes';
	import { summarize1099BDocument } from '../util/form1099b';

	let exporting = $state(false);
	let downloadingPdf = $state(false);
	let exportResult = $state<ExportPdfResult | null>(null);
	let downloadedPdfMeta = $state<{ filename: string; pages: number } | null>(null);
	let exportError = $state<string | null>(null);
	let exportPath = $state('');

	const isDraftYear = $derived(appState.taxYear >= 2026);
	const blockingDiagnostics = $derived(
		appState.diagnostics.filter((d) => d.severity === 'error' || d.severity === 'unsupported')
	);
	const usSummary = $derived(appState.summary.jurisdictions.find((j) => j.id === 'us'));
	const caSummary = $derived(appState.summary.jurisdictions.find((j) => j.id === 'ca'));
	const nySummary = $derived(appState.summary.jurisdictions.find((j) => j.id === 'ny'));
	const stateJurisdictions = $derived(
		appState.summary.jurisdictions.filter((j) => j.id !== 'us')
	);
	const isPositiveAmount = (val?: string) => {
		if (!val || val.startsWith('-')) return false;
		const n = Number(String(val).replace(/[^0-9.]/g, ''));
		return Number.isFinite(n) && n > 0;
	};
	const usOwed = $derived(Boolean(usSummary?.refund_or_owed?.startsWith('-')));
	const caOwed = $derived(Boolean(caSummary?.refund_or_owed?.startsWith('-')));
	const nyOwed = $derived(Boolean(nySummary?.refund_or_owed?.startsWith('-')));
	const anyOwed = $derived(
		appState.summary.jurisdictions.some((j) => j.refund_or_owed?.startsWith('-'))
	);
	const usRefund = $derived(isPositiveAmount(usSummary?.refund_or_owed));
	const caRefund = $derived(isPositiveAmount(caSummary?.refund_or_owed));
	const nyRefund = $derived(isPositiveAmount(nySummary?.refund_or_owed));
	const otherRefundStates = $derived(
		stateJurisdictions.filter(
			(j) => j.id !== 'ca' && j.id !== 'ny' && isPositiveAmount(j.refund_or_owed)
		)
	);
	const otherStates = $derived(
		stateJurisdictions.filter((j) => j.id !== 'ca' && j.id !== 'ny')
	);
	const anyRefund = $derived(usRefund || caRefund || nyRefund || otherRefundStates.length > 0);
	const priorTaxYear = $derived(appState.taxYear - 1);

	function formatExportErrorMessage(err: unknown): string {
		const raw = errorMessage(err);
		return raw.replace(/^graph error:\s*/i, '');
	}

	async function pickSavePdfPath(defaultFilename: string): Promise<string | null> {
		if (appState.isMock) return null;
		const { save } = await import('@tauri-apps/plugin-dialog');
		let defaultPath = defaultFilename;
		try {
			const dir = (await appState.engine.getDefaultSaveDir?.())?.trim().replace(/[\\/]+$/, '');
			if (dir) {
				const sep = dir.includes('\\') || /^[a-zA-Z]:$/.test(dir) ? '\\' : '/';
				defaultPath = `${dir}${sep}${defaultFilename}`;
			}
		} catch {
			// Fall back to bare filename if default save dir lookup fails.
		}
		const selected = await save({
			defaultPath,
			filters: [{ name: 'PDF Document', extensions: ['pdf'] }]
		});
		return typeof selected === 'string' && selected ? selected : null;
	}

	async function browseExportPath() {
		try {
			const picked = await pickSavePdfPath(`TaxReturn-${appState.taxYear}.pdf`);
			if (picked) {
				exportPath = picked;
				exportError = null;
			}
		} catch (err) {
			exportError = formatExportErrorMessage(err);
		}
	}

	let scheduleBRequired = $state(false);
	let form1116Required = $state(false);
	let filingStatus = $state('');
	let caResidencyStatus = $state('');
	let caRequiresFederalCopy = $state(false);
	let nyIsIt203 = $state(false);
	let exportDocuments = $state<TaxDocument[]>([]);
	let engineExportForms = $state<ExportFormPreview[] | null>(null);
	let checklistChecked = $state<Record<string, boolean>>({});
	let checklistDetailsOpen = $state(false);
	let lastChecklistContext = '';

	const isMfj = $derived(filingStatus === 'mfj');
	const isCa540Nr = $derived(
		caResidencyStatus === 'nonresident' ||
			caResidencyStatus === 'part_year' ||
			caResidencyStatus === 'part_year_resident'
	);
	const checklistKeys = $derived.by(() => {
		const keys = ['sign'];
		if (anyRefund) keys.push('direct_deposit');
		keys.push('ip_pin', 'attachments', 'payment', 'address');
		return keys;
	});
	const completedChecklistCount = $derived(
		checklistKeys.filter((k) => Boolean(checklistChecked[k])).length
	);
	const totalChecklistCount = $derived(checklistKeys.length);

	$effect(() => {
		const ctx = `${appState.hasReturn}:${appState.taxYear}`;
		if (ctx !== lastChecklistContext) {
			lastChecklistContext = ctx;
			checklistChecked = {};
		}
	});

	$effect(() => {
		void appState.deltaCounter;
		void appState.hasReturn;
		const fallbackDocs = appState.progressDocuments;
		let cancelled = false;
		if (appState.engine instanceof MockEngine) {
			exportDocuments = appState.engine.getDocuments();
		} else if (appState.engine instanceof TauriEngine && appState.hasReturn) {
			appState.engine
				.getDocuments()
				.then((docs) => {
					if (!cancelled) {
						exportDocuments = Array.isArray(docs) ? docs : fallbackDocs;
					}
				})
				.catch(() => {
					if (!cancelled) exportDocuments = fallbackDocs;
				});
		} else {
			exportDocuments = fallbackDocs;
		}
		return () => {
			cancelled = true;
		};
	});

	const summarized1099BDocs = $derived(
		exportDocuments.filter((doc) => {
			if (doc.kind.toLowerCase() !== '1099-b') return false;
			const summary = summarize1099BDocument(doc.data);
			return (
				summary.requiresAttachmentWarning &&
				(summary.totalProceedsCents !== 0n || summary.totalBasisCents !== 0n)
			);
		})
	);

	$effect(() => {
		void appState.deltaCounter;
		void appState.hasReturn;
		let cancelled = false;
		Promise.all([
			appState.engine.explain({ id: 'us.schb.required' }).catch(() => null),
			appState.engine.explain({ id: 'us.f1116.full_form_active' }).catch(() => null),
			appState.engine.explain({ id: 'us.f1116.ws.election.l3' }).catch(() => null),
			appState.engine.explain({ id: 'us.filing_status' }).catch(() => null)
		]).then(([schbRes, f1116ActiveRes, f1116DirectRes, filingStatusRes]) => {
			if (!cancelled) {
				scheduleBRequired = schbRes?.value === 'true';
				form1116Required =
					f1116ActiveRes?.value === 'true' && f1116DirectRes?.value !== 'true';
				filingStatus = String(filingStatusRes?.value ?? '')
					.replace(/^"|"$/g, '')
					.toLowerCase();
			}
		});
		if (nySummary) {
			appState.engine
				.explain({ id: 'ny.it203.required' })
				.catch(() => null)
				.then((res) => {
					if (!cancelled) nyIsIt203 = res?.value === 'true';
				});
		} else {
			nyIsIt203 = false;
		}
		if (caSummary) {
			Promise.all([
				appState.engine.explain({ id: 'ca.residency.status' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l7a' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l8' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l10' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l17' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l20' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l23' }).catch(() => null),
				appState.engine.explain({ id: 'us.f1040.l31' }).catch(() => null)
			]).then(([residency, l7a, l8, l10, l17, l20, l23, l31]) => {
				if (cancelled) return;
				const status = String(residency?.value ?? '').replace(/^"|"$/g, '');
				caResidencyStatus = status;
				const isNr =
					status === 'nonresident' || status === 'part_year' || status === 'part_year_resident';
				const nonZero = (v: string | null | undefined) => {
					if (!v) return false;
					const n = Number(String(v).replace(/[^0-9.-]/g, ''));
					return Number.isFinite(n) && n !== 0;
				};
				caRequiresFederalCopy =
					isNr ||
					[l7a, l8, l10, l17, l20, l23, l31].some((r) => nonZero(r?.value));
			});
		} else {
			caResidencyStatus = '';
			caRequiresFederalCopy = false;
		}
		return () => {
			cancelled = true;
		};
	});

	$effect(() => {
		void appState.deltaCounter;
		void appState.hasReturn;
		void appState.taxYear;
		const listForms = appState.engine.listExportForms?.bind(appState.engine);
		if (!listForms || !appState.hasReturn) {
			engineExportForms = null;
			return;
		}
		let cancelled = false;
		listForms()
			.then((forms) => {
				if (!cancelled) {
					engineExportForms = Array.isArray(forms) && forms.length > 0 ? forms : null;
				}
			})
			.catch(() => {
				if (!cancelled) engineExportForms = null;
			});
		return () => {
			cancelled = true;
		};
	});

	const includedForms = $derived.by((): ExportFormPreview[] => {
		if (engineExportForms && engineExportForms.length > 0) {
			return engineExportForms;
		}
		const year = appState.taxYear;
		const items: ExportFormPreview[] = [
			{
				jurisdiction: 'us',
				form: 'f1040',
				code: `Form 1040 (${year})`,
				name: 'U.S. Individual Income Tax Return',
				copies: 1
			}
		];
		if (scheduleBRequired) {
			items.push({
				jurisdiction: 'us',
				form: 'schb',
				code: 'Schedule B (Form 1040)',
				name: 'Interest and Ordinary Dividends',
				copies: 1
			});
		}
		if (form1116Required) {
			items.push({
				jurisdiction: 'us',
				form: 'f1116',
				code: `Form 1116 (${year})`,
				name: 'Foreign Tax Credit',
				copies: 1
			});
		}
		if (usOwed) {
			items.push({
				jurisdiction: 'us',
				form: 'f1040v',
				code: `Form 1040-V (${year})`,
				name: 'Federal Payment Voucher (balance due)',
				copies: 1
			});
		}
		for (const jur of stateJurisdictions) {
			if (jur.id === 'ca') {
				items.push({
					jurisdiction: 'ca',
					form: 'f540',
					code: `California Form 540 (${year})`,
					name: 'California Resident Income Tax Return',
					copies: 1
				});
				if (caOwed) {
					items.push({
						jurisdiction: 'ca',
						form: 'f3582',
						code: `FTB 3582 (${year})`,
						name: 'California Payment Voucher for Individuals',
						copies: 1
					});
				}
			} else if (jur.id === 'ny') {
				items.push({
					jurisdiction: 'ny',
					form: 'it201',
					code: `New York Form IT-201 (${year})`,
					name: 'New York Resident Income Tax Return',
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
	});

	const stateCodesKey = $derived(stateJurisdictions.map((j) => j.id).join(','));

	let selectedBlankState = $state<string>('all');
	let blankEntries = $state<BlankCacheEntry[]>([]);
	let loadingBlanks = $state(false);
	let blankError = $state<string | null>(null);
	let downloadingBlankIds = $state<Record<string, boolean>>({});

	const visibleBlankEntries = $derived(
		selectedBlankState === 'all'
			? blankEntries
			: blankEntries.filter((entry) => entry.jurisdiction === selectedBlankState)
	);
	function isOptionalNrBlank(entry: BlankCacheEntry): boolean {
		return /\bnr\b|540nr|schcanr|it203|nr\.|_nr\./i.test(`${entry.form} ${entry.filename}`);
	}

	const primaryBlankEntries = $derived(
		visibleBlankEntries.filter((entry) => !isOptionalNrBlank(entry))
	);
	const optionalNrBlankEntries = $derived(
		visibleBlankEntries.filter((entry) => isOptionalNrBlank(entry))
	);
	const allVisibleBlanksVerified = $derived(
		visibleBlankEntries.length > 0 &&
			visibleBlankEntries.every((entry) => entry.cached && entry.verified)
	);

	$effect(() => {
		const key = stateCodesKey;
		const listBlanks = appState.engine.listStateFormBlanks?.bind(appState.engine);
		if (!key || !listBlanks) {
			blankEntries = [];
			loadingBlanks = false;
			blankError = null;
			return;
		}
		const codes = key.split(',').filter(Boolean);
		if (selectedBlankState !== 'all' && !codes.includes(selectedBlankState)) {
			selectedBlankState = 'all';
		}
		let cancelled = false;
		loadingBlanks = true;
		blankError = null;
		Promise.all(codes.map((jurisdiction) => listBlanks({ jurisdiction })))
			.then((lists) => {
				if (!cancelled) {
					blankEntries = lists.flat();
				}
			})
			.catch((err) => {
				if (!cancelled) {
					blankError = errorMessage(err);
				}
			})
			.finally(() => {
				if (!cancelled) {
					loadingBlanks = false;
				}
			});
		return () => {
			cancelled = true;
		};
	});

	async function ensurePrimaryBlanksCached() {
		const downloadBlank = appState.engine.downloadStateFormBlank?.bind(appState.engine);
		if (!downloadBlank || stateJurisdictions.length === 0) return;
		if (blankEntries.length === 0 && appState.engine.listStateFormBlanks) {
			const listBlanks = appState.engine.listStateFormBlanks.bind(appState.engine);
			const lists = await Promise.all(
				stateJurisdictions.map((jur) => listBlanks({ jurisdiction: jur.id }))
			);
			blankEntries = lists.flat();
		}
		const missing = blankEntries.filter(
			(entry) => !isOptionalNrBlank(entry) && !(entry.cached && entry.verified)
		);
		for (const entry of missing) {
			blankError = null;
			downloadingBlankIds = { ...downloadingBlankIds, [entry.source_id]: true };
			try {
				const updated = await downloadBlank({ source_id: entry.source_id });
				blankEntries = blankEntries.map((item) =>
					item.source_id === entry.source_id ? updated : item
				);
			} catch (err) {
				const detail = errorMessage(err);
				blankError = detail;
				throw new Error(
					`Could not download official blank PDF for ${entry.jurisdiction.toUpperCase()} ${entry.form} (${entry.filename}). Check your internet connection or click "Download & Verify" under Official State Blank PDFs below. Details: ${detail}`,
					{ cause: err }
				);
			} finally {
				const next = { ...downloadingBlankIds };
				delete next[entry.source_id];
				downloadingBlankIds = next;
			}
		}
	}

	async function handleExport() {
		exporting = true;
		// A refused export must not leave an earlier success on screen.
		exportResult = null;
		downloadedPdfMeta = null;
		exportError = null;
		try {
			await ensurePrimaryBlanksCached();
			let targetPath = exportPath.trim();
			if (!targetPath) {
				const picked = await pickSavePdfPath(`TaxReturn-${appState.taxYear}.pdf`);
				if (!picked) return;
				exportPath = picked;
				targetPath = picked;
			}
			const res = await appState.engine.exportPdf({ path: targetPath });
			exportResult = res;
		} catch (err) {
			exportError = formatExportErrorMessage(err);
		} finally {
			exporting = false;
		}
	}

	async function handleDownloadPdfBytes() {
		if (!appState.engine.exportPdfBytes) return;
		downloadingPdf = true;
		exportResult = null;
		downloadedPdfMeta = null;
		exportError = null;
		try {
			await ensurePrimaryBlanksCached();
			const res = await appState.engine.exportPdfBytes();
			const bytes = base64ToBytes(res.bytes_base64);
			const filename = `TaxReturn-${appState.taxYear}.pdf`;
			downloadBytesAsFile(bytes, filename, 'application/pdf');
			downloadedPdfMeta = { filename, pages: res.pages };
		} catch (err) {
			exportError = formatExportErrorMessage(err);
		} finally {
			downloadingPdf = false;
		}
	}

	async function handleDownloadBlank(sourceId: string) {
		const downloadBlank = appState.engine.downloadStateFormBlank?.bind(appState.engine);
		if (!downloadBlank) return;
		blankError = null;
		downloadingBlankIds = { ...downloadingBlankIds, [sourceId]: true };
		try {
			const updated = await downloadBlank({ source_id: sourceId });
			blankEntries = blankEntries.map((entry) =>
				entry.source_id === sourceId ? updated : entry
			);
		} catch (err) {
			blankError = errorMessage(err);
		} finally {
			const next = { ...downloadingBlankIds };
			delete next[sourceId];
			downloadingBlankIds = next;
		}
	}

	// Form 1040-X Amended Return state & handlers
	let amendOriginalPath = $state('');
	let amendOriginalPassphrase = $state('');
	let amendOriginalBytesBase64 = $state<string | null>(null);
	let amendOriginalFilename = $state<string | null>(null);
	let amendPaidWithOriginal = $state('0.00');
	let amendAdditionalPaid = $state('0.00');
	let amendPriorOverpayment = $state('');
	let amendApplyEst = $state('0.00');
	let amendExplanation = $state('');
	let amendPdfPath = $state('');
	let amendComputing = $state(false);

	async function browseAmendOriginalPath() {
		if (appState.isMock) return;
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Tax return (.t4a)', extensions: ['t4a'] }]
			});
			if (typeof selected === 'string' && selected) {
				amendOriginalPath = selected;
				amendError = null;
			}
		} catch (err) {
			amendError = formatExportErrorMessage(err);
		}
	}

	async function browseAmendPdfPath() {
		try {
			const picked = await pickSavePdfPath(`Form1040X-${appState.taxYear}.pdf`);
			if (picked) {
				amendPdfPath = picked;
				amendError = null;
			}
		} catch (err) {
			amendError = formatExportErrorMessage(err);
		}
	}
	let amendExporting = $state(false);
	let amendError = $state<string | null>(null);
	let amendView = $state<AmendReturnView | null>(null);
	let amendDetailsOpen = $state(false);
	let amendExportResult = $state<ExportPdfResult | null>(null);
	let amendDownloadedMeta = $state<{ filename: string; pages: number } | null>(null);

	$effect(() => {
		if (amendView !== null || amendError !== null) {
			amendDetailsOpen = true;
		}
	});

	function currentAmendInputs(): AmendInputs {
		const prior = amendPriorOverpayment.trim();
		return {
			tax_paid_with_original: amendPaidWithOriginal.trim() || '0.00',
			additional_tax_paid: amendAdditionalPaid.trim() || '0.00',
			prior_overpayment_received: prior.length > 0 ? prior : null,
			apply_to_next_year_est: amendApplyEst.trim() || '0.00',
			explanation: amendExplanation
		};
	}

	async function handleAmendFileChange(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		const buf = await file.arrayBuffer();
		amendOriginalBytesBase64 = bytesToBase64(new Uint8Array(buf));
		amendOriginalFilename = file.name;
		amendError = null;
	}

	async function handleComputeAmendment() {
		amendComputing = true;
		amendError = null;
		amendExportResult = null;
		amendDownloadedMeta = null;
		try {
			const inputs = currentAmendInputs();
			if (amendOriginalBytesBase64 && appState.engine.computeAmendmentBytes) {
				amendView = await appState.engine.computeAmendmentBytes({
					original_bytes_base64: amendOriginalBytesBase64,
					original_passphrase: amendOriginalPassphrase || undefined,
					inputs
				});
			} else if (amendOriginalPath.trim() && appState.engine.computeAmendment) {
				amendView = await appState.engine.computeAmendment({
					original_path: amendOriginalPath.trim(),
					original_passphrase: amendOriginalPassphrase || undefined,
					inputs
				});
			} else {
				throw new Error('Select or enter an original .t4a return file first.');
			}
		} catch (err) {
			amendError = errorMessage(err);
		} finally {
			amendComputing = false;
		}
	}

	async function handleExportAmendmentPdf() {
		amendExporting = true;
		amendError = null;
		amendExportResult = null;
		amendDownloadedMeta = null;
		try {
			const inputs = currentAmendInputs();
			if (amendOriginalBytesBase64 && appState.engine.exportAmendmentPdfBytes) {
				const res = await appState.engine.exportAmendmentPdfBytes({
					original_bytes_base64: amendOriginalBytesBase64,
					original_passphrase: amendOriginalPassphrase || undefined,
					inputs
				});
				const filename = `Form1040X-${appState.taxYear}.pdf`;
				downloadBytesAsFile(base64ToBytes(res.bytes_base64), filename, 'application/pdf');
				amendDownloadedMeta = { filename, pages: res.pages };
			} else if (amendOriginalPath.trim() && appState.engine.exportAmendmentPdf) {
				let outPath = amendPdfPath.trim();
				if (!outPath) {
					const picked = await pickSavePdfPath(`Form1040X-${appState.taxYear}.pdf`);
					if (!picked) return;
					amendPdfPath = picked;
					outPath = picked;
				}
				amendExportResult = await appState.engine.exportAmendmentPdf({
					original_path: amendOriginalPath.trim(),
					original_passphrase: amendOriginalPassphrase || undefined,
					inputs,
					path: outPath
				});
			} else {
				throw new Error('Select or enter an original .t4a return file first.');
			}
		} catch (err) {
			amendError = formatExportErrorMessage(err);
		} finally {
			amendExporting = false;
		}
	}
</script>

<div class="export-layout">
	<div class="export-header">
		<h1 class="export-title">Export Filled Tax Forms (TY{appState.taxYear})</h1>
		<p class="export-subtitle">
			Filled, flattened official IRS{stateJurisdictions.length > 0 ? ' and state' : ''} PDFs arranged in attachment order for side-by-side verification and record-keeping.
		</p>
	</div>

	<div
		class="export-verification-notice"
		role="region"
		aria-label="Verification and reference notice"
		data-testid="export-verification-notice"
	>
		<span class="verification-notice-icon" aria-hidden="true"><Icon name="warning" size={16} /></span>
		<p class="verification-notice-text">
			<strong>For verification and reference only — not recommended for filing.</strong>
			Rules are not CPA/EA-reviewed, long-tail edge cases may be out of scope, and e-file is not
			supported (with no plans to add it). Use these filled PDFs to cross-check your separately
			prepared return — <strong>use at your own risk</strong>.
		</p>
	</div>

	{#if isDraftYear}
		<div class="draft-gate-banner ty2026-draft-gate" role="region" aria-label="TY2026 PDF export locked notice">
			<div class="banner-icon" aria-hidden="true"><Icon name="info" size={18} /></div>
			<div class="banner-body">
				<strong>TY{appState.taxYear} Preview — Filled PDF Export Pending Final Forms</strong>
				<p>
					All tax calculations, Forms View tracing, Review & Audit checks, encrypted <code>.t4a</code> saves, and Form 1040-X diff computation work now. Filled TY{appState.taxYear} PDF forms will become available once final IRS and state forms are ready — use generated PDFs for verification only, not real filing.
				</p>
			</div>
		</div>
	{:else if blockingDiagnostics.length > 0}
		<div class="pre-export-warn" role="status">
			<div>
				<strong>{blockingDiagnostics.length} Review {blockingDiagnostics.length === 1 ? 'item' : 'items'} still open:</strong>
				Resolve errors or unsupported scope items in Review & Audit before generating filled PDF forms.
			</div>
			<button
				type="button"
				class="btn-warn-link"
				onclick={() => (appState.activeScreen = 'review')}
			>
				Go to Review & Audit →
			</button>
		</div>
	{/if}

	{#if summarized1099BDocs.length > 0}
		<div
			class="export-exception2-warn"
			role="status"
			data-testid="export-1099b-exception2-warning"
		>
			<div class="exception2-warn-body">
				<span class="exception2-warn-icon" aria-hidden="true">
					<Icon name="warning" size={16} />
				</span>
				<div>
					<strong>
						{summarized1099BDocs.length} summarized Form 1099-B
						{summarized1099BDocs.length === 1 ? 'entry requires' : 'entries require'} an attached
						broker statement (IRS Exception 2)
					</strong>
					<p class="exception2-warn-text">
						Under IRS Form 8949 Exception 2, non-direct sales (noncovered Box B/E or adjusted Box
						A/D) entered as a summary, missing Boxes 1a/1b/1c, or using “Various” print as
						<em>“See Attached Statement”</em> with Code <strong>M</strong>. You
						<strong>must attach your broker’s original Form 1099-B transaction detail statement</strong>
						when mailing your paper return. (Covered Box A/D sales with no adjustments go directly
						to Schedule D Lines 1a/8a without an attachment.)
					</p>
				</div>
			</div>
			<button
				type="button"
				class="btn-exception2-link"
				onclick={() => appState.openDocumentsSection('income')}
			>
				Review Form 1099-B entries →
			</button>
		</div>
	{/if}

	<div class="package-grid">
		<!-- Forms Package Card -->
		<section class="card package-card" aria-labelledby="included-forms-heading">
			<div class="card-title-row">
				<span class="card-icon" aria-hidden="true"><Icon name="document" /></span>
				<h2 id="included-forms-heading" class="card-title">
					Included Official Forms
					<span class="forms-count tabular-nums" data-testid="included-forms-count">
						({includedForms.length})
					</span>
				</h2>
			</div>

			<ul class="forms-checklist" data-testid="included-forms-list">
				{#each includedForms as item (`${item.jurisdiction}:${item.form}`)}
					<li class="form-item">
						<span class="check-icon"><Icon name="check" /></span>
						<div class="form-details">
							<span class="f-code">
								{item.code}
								{#if item.copies > 1}
									<span class="f-copies tabular-nums">
										· {item.copies} {item.form === 'f8949' ? 'sheets' : 'copies'}
									</span>
								{/if}
							</span>
							<span class="f-name">{item.name}</span>
						</div>
					</li>
				{/each}
			</ul>

			<div class="export-form-group">
				<label for="export-path-input" class="form-label">Save PDF To</label>
				<div class="path-input-row export-path-row">
					<input
						id="export-path-input"
						type="text"
						class="form-input path-field"
						placeholder={`TaxReturn-${appState.taxYear}.pdf`}
						disabled={isDraftYear}
						bind:value={exportPath}
					/>
					<button
						type="button"
						class="btn-browse"
						disabled={isDraftYear || appState.isMock}
						onclick={browseExportPath}
					>
						Browse...
					</button>
				</div>
			</div>

			<div class="export-actions export-actions-inline">
				<button
					type="button"
					class="btn-export"
					class:is-blocked={!isDraftYear && blockingDiagnostics.length > 0}
					disabled={isDraftYear || exporting || downloadingPdf}
					title={isDraftYear
						? `Official TY${appState.taxYear} PDF forms are not published yet.`
						: blockingDiagnostics.length > 0
							? `Resolve ${blockingDiagnostics.length} open Review item(s) before exporting.`
							: undefined}
					onclick={handleExport}
				>
					{#if exporting}
						Generating Filled Tax Forms...
					{:else if isDraftYear}
						<span class="btn-export-lock">
							<Icon name="lock" size={14} />
							<span>PDF Export Locked (TY{appState.taxYear} Preview)</span>
						</span>
					{:else}
						Generate Filled Tax Forms (PDF)
					{/if}
				</button>

				{#if appState.engine.exportPdfBytes}
					<button
						type="button"
						class="btn-export-secondary"
						disabled={isDraftYear || exporting || downloadingPdf}
						onclick={handleDownloadPdfBytes}
					>
						{#if downloadingPdf}
							Preparing PDF Download...
						{:else}
							Download / Share PDF
						{/if}
					</button>
				{/if}
			</div>
			{#if !isDraftYear && blockingDiagnostics.length > 0}
				<p class="export-gate-note">
					Export will be refused until the {blockingDiagnostics.length} open Review {blockingDiagnostics.length === 1 ? 'item is' : 'items are'} resolved.
					<button type="button" class="inline-review-link" onclick={() => (appState.activeScreen = 'review')}>
						Review open items →
					</button>
				</p>
			{/if}

			{#if exportError}
				<p class="export-error" role="alert">Export failed. {exportError}</p>
			{/if}

			{#if exportResult}
				<div class="export-success" role="status" aria-live="polite">
					<div class="success-icon" aria-hidden="true"><Icon name="check" /></div>
					<div class="success-body">
						<div class="success-title">Filled PDF forms generated successfully!</div>
						<div class="success-meta">
							{exportResult.pages} total pages assembled in attachment-sequence order for review.
						</div>
					</div>
				</div>
			{/if}

			{#if downloadedPdfMeta}
				<div class="export-success" role="status" aria-live="polite">
					<div class="success-icon" aria-hidden="true"><Icon name="check" /></div>
					<div class="success-body">
						<div class="success-title">Filled PDF forms downloaded!</div>
						<div class="success-meta">
							Saved {downloadedPdfMeta.filename} ({downloadedPdfMeta.pages} pages).
						</div>
					</div>
				</div>
			{/if}
		</section>

		<!-- Collapsed Reference Mailing Checklist Card -->
		<section class="card checklist-card" aria-labelledby="reference-mailing-checklist-title">
			<details class="checklist-details" bind:open={checklistDetailsOpen}>
				<summary class="amend-summary-toggle checklist-summary-toggle">
					<span class="card-title-row">
						<span class="card-icon" aria-hidden="true"><Icon name="mail" /></span>
						<span id="reference-mailing-checklist-title" class="card-title">
							Reference Mailing Checklist
						</span>
					</span>
					<span class="checklist-summary-meta">
						<span class="checklist-toggle-hint">
							Optional reference — only if you choose to mail paper forms (not recommended)
						</span>
						<span
							class="checklist-progress"
							class:is-complete={completedChecklistCount === totalChecklistCount}
							data-testid="mailing-checklist-progress"
						>
							{completedChecklistCount} of {totalChecklistCount} completed
						</span>
					</span>
				</summary>
				<div class="checklist-body">
					<p class="checklist-intro">
						We recommend e-filing through commercial tax software or a qualified tax professional. If you choose to mail paper forms anyway, this optional checklist is also printed on page 1 of your generated PDF.
					</p>

			<div class="checklist-list">
				<label class="checklist-row" class:is-checked={Boolean(checklistChecked.sign)}>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified checklist-box"
						bind:checked={checklistChecked.sign}
					/>
					<div class="step-text">
						<strong>Sign and date in ink (required):</strong>
						{isMfj
							? 'Both spouses must handwrite signatures and date in ink — typed or stamped signatures are invalid.'
							: 'Handwrite your signature and date in ink — typed or stamped signatures are invalid.'}
						<ul class="checklist-sublist">
							<li><strong>Federal:</strong> Form 1040, Page 2 ("Sign Here")</li>
							{#if caSummary}
								<li>
									<strong>California:</strong> Form {isCa540Nr ? '540NR' : '540'}, Side 6 ("Sign Here")
								</li>
							{/if}
							{#if nySummary}
								<li>
									<strong>New York:</strong> Form {nyIsIt203 ? 'IT-203' : 'IT-201'}, Page 4 ("Taxpayers must sign here")
								</li>
							{/if}
							{#each otherStates as st (st.id)}
								<li><strong>{st.label}:</strong> Signature page of your state return</li>
							{/each}
						</ul>
					</div>
				</label>

				{#if anyRefund}
					<label class="checklist-row" class:is-checked={Boolean(checklistChecked.direct_deposit)}>
						<input
							type="checkbox"
							class="t4a-checkbox is-verified checklist-box"
							bind:checked={checklistChecked.direct_deposit}
						/>
						<div class="step-text">
							<strong>Write bank routing &amp; account numbers for direct deposit:</strong>
							Fill in your 9-digit routing number, account type (Checking or Savings), and account number on each refund form below. Leave blank if you prefer a paper check.
							<ul class="checklist-sublist">
								{#if usRefund}
									<li><strong>Federal:</strong> Form 1040, Page 2 — Lines 35b–35d (routing 35b, type 35c, account 35d)</li>
								{/if}
								{#if caRefund}
									<li>
										<strong>California:</strong> Form {isCa540Nr ? '540NR, Side 5 — Line 126' : '540, Side 5 — Line 116'} (use Line {isCa540Nr ? '127' : '117'} for a 2nd account; whole dollars)
									</li>
								{/if}
								{#if nyRefund}
									<li>
										<strong>New York:</strong> Form {nyIsIt203 ? 'IT-203, Page 4 — Lines 73a–73c (check direct deposit on Line 68b)' : 'IT-201, Page 4 — Lines 83a–83c (check direct deposit on Line 78b)'}
									</li>
								{/if}
								{#each otherRefundStates as st (st.id)}
									<li><strong>{st.label}:</strong> Direct Deposit section of your state return</li>
								{/each}
							</ul>
						</div>
					</label>
				{/if}

				<label class="checklist-row" class:is-checked={Boolean(checklistChecked.ip_pin)}>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified checklist-box"
						bind:checked={checklistChecked.ip_pin}
					/>
					<div class="step-text">
						<strong>Check Identity Protection PIN (IP PIN) box:</strong>
						On <strong>Form 1040, Page 2 ("Sign Here", right of Occupation)</strong>, enter your 6-digit IRS Identity Protection PIN (from Notice CP01A or IRS.gov/IPPIN) <em>only</em> if the IRS issued one; otherwise leave blank.
						<div class="step-sub-note">
							<strong>Prior-year AGI note:</strong> Do <em>not</em> write last year's AGI in the paper IP PIN box. If you need your prior-year AGI for e-file or IRS account verification, find it on <strong>{priorTaxYear} Form 1040, Line 11</strong>.
						</div>
					</div>
				</label>

				<label class="checklist-row" class:is-checked={Boolean(checklistChecked.attachments)}>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified checklist-box"
						bind:checked={checklistChecked.attachments}
					/>
					<div class="step-text">
						<strong>Attach required forms &amp; statements:</strong>
						Staple Copy B of each Form W-2 (plus original W-2 and W-2c, or Form 2439 if received) and any Form W-2G or 1099-R with federal tax withheld to the front of Form 1040.
						{#if caSummary}
							<div class="step-sub-note">
								{#if caRequiresFederalCopy}
									<strong>California federal copy:</strong> A copy of federal Form 1040 and schedules (excluding Form 1040-V) is automatically appended behind your California return per FTB instructions.
								{:else}
									<strong>California federal copy:</strong> Per FTB 540 Booklet p. 23, do not attach federal Form 1040 when no federal schedules beyond Schedule A or B are filed.
								{/if}
							</div>
						{/if}
						{#if summarized1099BDocs.length > 0}
							<div class="step-sub-warn">
								<strong>Attach original broker Form 1099-B transaction detail statement(s)</strong>
								for your summarized Form 8949 Code M sales (IRS Exception 2).
							</div>
						{/if}
					</div>
				</label>

				<label class="checklist-row" class:is-checked={Boolean(checklistChecked.payment)}>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified checklist-box"
						bind:checked={checklistChecked.payment}
					/>
					<div class="step-text">
						{#if anyOwed}
							{#if usOwed && caOwed}
								<strong>Enclose payments (loose, do not staple):</strong> Mail federal payment with Form 1040-V to <em>"United States Treasury"</em>, and state payment with FTB 3582 to <em>"Franchise Tax Board"</em>.
							{:else if usOwed}
								<strong>Enclose federal payment (loose, do not staple):</strong> Make check payable to <em>"United States Treasury"</em> with voucher Form 1040-V.
							{:else if caOwed}
								<strong>Enclose California payment (loose, do not staple):</strong> Make check payable to <em>"Franchise Tax Board"</em> with voucher FTB 3582.
							{:else}
								<strong>Enclose state payment:</strong> Follow your state agency's payment instructions for any balance due.
							{/if}
						{:else}
							<strong>No payment check needed:</strong> Based on your computed totals, no payment voucher or check is required.
						{/if}
					</div>
				</label>

				<label class="checklist-row" class:is-checked={Boolean(checklistChecked.address)}>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified checklist-box"
						bind:checked={checklistChecked.address}
					/>
					<div class="step-text">
						<strong>Verify mailing address(es) &amp; keep a signed copy:</strong>
						<div class="address-box">
							<!-- Source: 2025 Instructions for Form 1040 p.126 (irs.i1040gi.2025), California row;
							     see research/specs/2025/us/paper-filing-federal.md §2. -->
							{#if !usOwed}
								<div class="addr-group">
									<span class="addr-label">IRS (Federal, refund or no payment):</span>
									<p class="addr-p">
										Department of the Treasury<br />
										Internal Revenue Service<br />
										Ogden, UT 84201-0002
									</p>
								</div>
							{:else}
								<div class="addr-group">
									<span class="addr-label">IRS (Federal, with check and Form 1040-V):</span>
									<p class="addr-p">
										Internal Revenue Service<br />
										P.O. Box 931000<br />
										Louisville, KY 40293-1000
									</p>
								</div>
							{/if}
							<!-- Form 540 (2025) lines 111 and 115; research/specs/2025/ca/paper-filing-ca.md. -->
							{#if caSummary && !caOwed}
								<div class="addr-group">
									<span class="addr-label">FTB (California, refund or no payment):</span>
									<p class="addr-p">
										Franchise Tax Board<br />
										PO Box 942840<br />
										Sacramento, CA 94240-0001
									</p>
								</div>
							{:else if caSummary}
								<div class="addr-group">
									<span class="addr-label">FTB (California, with payment):</span>
									<p class="addr-p">
										Franchise Tax Board<br />
										PO Box 942867<br />
										Sacramento, CA 94267-0001
									</p>
								</div>
							{/if}
							{#if nySummary && !nyOwed}
								<div class="addr-group">
									<span class="addr-label">NY State (refund or no payment):</span>
									<p class="addr-p">
										State Processing Center<br />
										PO Box 61000<br />
										Albany, NY 12261-0001
									</p>
								</div>
							{:else if nySummary}
								<div class="addr-group">
									<span class="addr-label">NY State (with payment):</span>
									<p class="addr-p">
										State Processing Center<br />
										PO Box 15555<br />
										Albany, NY 12212-5555
									</p>
								</div>
							{/if}
						</div>
						<div class="step-sub-note">
							Exact mailing addresses for every included federal and state package are also printed on each package's PDF cover page.
						</div>
					</div>
				</label>
			</div>
				</div>
			</details>
		</section>
	</div>

	{#if !isDraftYear && stateJurisdictions.length > 0 && appState.engine.listStateFormBlanks}
		<section class="card blanks-card" aria-labelledby="state-blanks-title">
			<div class="blanks-header">
				<div class="card-title-row">
					<span class="card-icon" aria-hidden="true"><Icon name="export" /></span>
					<h2 id="state-blanks-title" class="card-title">
						Official State Blank PDFs
					</h2>
				</div>

				{#if stateJurisdictions.length > 1}
					<div class="blanks-filter" role="group" aria-label="Filter state blank PDFs">
						<button
							type="button"
							class="blank-filter-btn"
							class:active={selectedBlankState === 'all'}
							onclick={() => (selectedBlankState = 'all')}
						>
							All states
						</button>
						{#each stateJurisdictions as jur (jur.id)}
							<button
								type="button"
								class="blank-filter-btn"
								class:active={selectedBlankState === jur.id}
								onclick={() => (selectedBlankState = jur.id)}
							>
								{jur.id.toUpperCase()}
							</button>
						{/each}
					</div>
				{/if}
			</div>

			<p class="blanks-desc">
				{#if allVisibleBlanksVerified}
					All official state blank PDFs for your return are bundled offline and verified against
					pinned SHA-256 checksums.
				{:else}
					Missing official state blank PDFs can be fetched from state revenue agencies and
					verified against pinned SHA-256 checksums before filling.
				{/if}
			</p>

			{#if blankError}
				<p class="export-error" role="alert">{blankError}</p>
			{/if}

			{#if loadingBlanks}
				<p class="blanks-status">Checking local state blank cache...</p>
			{:else if visibleBlankEntries.length === 0}
				<p class="blanks-status">No optional downloadable blank PDFs are registered for the selected state.</p>
			{:else}
				{#if primaryBlankEntries.length > 0}
					<ul class="blanks-list">
						{#each primaryBlankEntries as entry (entry.source_id)}
							{@const isDownloading = Boolean(downloadingBlankIds[entry.source_id])}
							<li class="blank-item">
								<div class="blank-meta">
									<div class="blank-title-row">
										<span class="blank-jur">{entry.jurisdiction.toUpperCase()}</span>
										<span class="blank-form">{entry.form}</span>
										<code class="blank-filename" title={`SHA-256: ${entry.sha256}`}>{entry.filename}</code>
									</div>
								</div>

								<div class="blank-actions">
									<span
										class="blank-badge"
										class:verified={entry.cached && entry.verified}
										class:unverified={entry.cached && !entry.verified}
										title={`SHA-256: ${entry.sha256}`}
									>
										{#if entry.cached && entry.verified}
											Verified SHA-256
										{:else if entry.cached}
											Cached (unverified)
										{:else}
											Not downloaded
										{/if}
									</span>

									{#if appState.engine.downloadStateFormBlank}
										<button
											type="button"
											class="btn-blank-download"
											disabled={isDownloading || (entry.cached && entry.verified)}
											onclick={() => handleDownloadBlank(entry.source_id)}
										>
											{#if isDownloading}
												Downloading...
											{:else if entry.cached && entry.verified}
												Cached
											{:else}
												Download & Verify
											{/if}
										</button>
									{/if}
								</div>
							</li>
						{/each}
					</ul>
				{/if}
				{#if optionalNrBlankEntries.length > 0}
					<details class="optional-blanks-details">
						<summary class="optional-blanks-summary">
							Optional nonresident / part-year blank PDFs ({optionalNrBlankEntries.length})
						</summary>
						<ul class="blanks-list">
							{#each optionalNrBlankEntries as entry (entry.source_id)}
								{@const isDownloading = Boolean(downloadingBlankIds[entry.source_id])}
								<li class="blank-item">
									<div class="blank-meta">
										<div class="blank-title-row">
											<span class="blank-jur">{entry.jurisdiction.toUpperCase()}</span>
											<span class="blank-form">{entry.form}</span>
											<code class="blank-filename" title={`SHA-256: ${entry.sha256}`}>{entry.filename}</code>
										</div>
									</div>

									<div class="blank-actions">
										<span
											class="blank-badge"
											class:verified={entry.cached && entry.verified}
											class:unverified={entry.cached && !entry.verified}
											title={`SHA-256: ${entry.sha256}`}
										>
											{#if entry.cached && entry.verified}
												Verified SHA-256
											{:else if entry.cached}
												Cached (unverified)
											{:else}
												Not downloaded
											{/if}
										</span>

										{#if appState.engine.downloadStateFormBlank}
											<button
												type="button"
												class="btn-blank-download"
												disabled={isDownloading || (entry.cached && entry.verified)}
												onclick={() => handleDownloadBlank(entry.source_id)}
											>
												{#if isDownloading}
													Downloading...
												{:else if entry.cached && entry.verified}
													Cached
												{:else}
													Download & Verify
												{/if}
											</button>
										{/if}
									</div>
								</li>
							{/each}
						</ul>
					</details>
				{/if}
			{/if}
		</section>
	{/if}

	<section class="card amend-card" aria-labelledby="amend-1040x-title">
		<details class="amend-details" bind:open={amendDetailsOpen}>
			<summary class="amend-summary-toggle">
				<span class="card-title-row">
					<span class="card-icon" aria-hidden="true"><Icon name="document" /></span>
					<span id="amend-1040x-title" class="card-title">
						Amend Return (Form 1040-X)
					</span>
				</span>
				<span class="amend-toggle-hint">Optional — only needed if changing an already-filed return</span>
			</summary>
		<div class="amend-body">
		<p class="blanks-desc">
			Compare the currently open return against your originally filed <code>.t4a</code> archive to compute Form 1040-X Columns A, B, and C, refund or balance due.
			{#if appState.taxYear !== 2025}
				TY{appState.taxYear} Form 1040-X calculations are active; filled IRS PDF export will become available once final TY{appState.taxYear} Form 1040-X is ready (for verification only).
			{/if}
		</p>

		<div class="amend-form-grid">
			<div class="export-form-group">
				<label for="amend-original-path" class="form-label">Original Return File (.t4a Path)</label>
				<div class="path-input-row">
					<input
						id="amend-original-path"
						type="text"
						class="form-input path-field"
						placeholder={`original-return-${appState.taxYear}.t4a`}
						bind:value={amendOriginalPath}
					/>
					<button
						type="button"
						class="btn-browse"
						disabled={appState.isMock}
						onclick={browseAmendOriginalPath}
					>
						Browse...
					</button>
				</div>
			</div>
			<div class="export-form-group">
				<label for="amend-original-upload" class="form-label">Or Upload Original .t4a File</label>
				<input
					id="amend-original-upload"
					type="file"
					accept=".t4a"
					class="form-input"
					onchange={handleAmendFileChange}
				/>
				{#if amendOriginalFilename}
					<span class="blank-sha">Loaded archive: <code>{amendOriginalFilename}</code></span>
				{/if}
			</div>
			<div class="export-form-group">
				<label for="amend-original-passphrase" class="form-label">Original Return Passphrase (if encrypted)</label>
				<input
					id="amend-original-passphrase"
					type="password"
					class="form-input"
					bind:value={amendOriginalPassphrase}
				/>
			</div>
			<div class="export-form-group">
				<label for="amend-paid-original" class="form-label">Tax Paid with Original Return (Line 16)</label>
				<input id="amend-paid-original" type="text" class="form-input" bind:value={amendPaidWithOriginal} />
			</div>
			<div class="export-form-group">
				<label for="amend-additional-paid" class="form-label">Additional Tax Paid After Filing (Line 16)</label>
				<input id="amend-additional-paid" type="text" class="form-input" bind:value={amendAdditionalPaid} />
			</div>
			<div class="export-form-group">
				<label for="amend-prior-overpayment" class="form-label">Original Overpayment Override (Line 18, optional)</label>
				<input
					id="amend-prior-overpayment"
					type="text"
					class="form-input"
					placeholder="Auto from original return"
					bind:value={amendPriorOverpayment}
				/>
			</div>
			<div class="export-form-group">
				<label for="amend-apply-est" class="form-label">Apply Overpayment to Next Year Est Tax (Line 23)</label>
				<input id="amend-apply-est" type="text" class="form-input" bind:value={amendApplyEst} />
			</div>
			<div class="export-form-group">
				<label for="amend-pdf-path" class="form-label">Save Form 1040-X PDF To</label>
				<div class="path-input-row">
					<input
						id="amend-pdf-path"
						type="text"
						class="form-input path-field"
						placeholder={`Form1040X-${appState.taxYear}.pdf`}
						disabled={isDraftYear}
						bind:value={amendPdfPath}
					/>
					<button
						type="button"
						class="btn-browse"
						disabled={isDraftYear || appState.isMock}
						onclick={browseAmendPdfPath}
					>
						Browse...
					</button>
				</div>
			</div>
		</div>

		<div class="export-form-group">
			<label for="amend-explanation" class="form-label">Part II — Explanation of Changes</label>
			<textarea
				id="amend-explanation"
				rows="3"
				class="form-input"
				placeholder="Explain why you are filing Form 1040-X (required before PDF export)."
				bind:value={amendExplanation}
			></textarea>
		</div>

		<div class="export-actions export-actions-inline">
			<button
				type="button"
				class="btn-export-secondary"
				disabled={amendComputing || amendExporting}
				onclick={handleComputeAmendment}
			>
				{amendComputing ? 'Computing Form 1040-X...' : 'Compute Form 1040-X Diff'}
			</button>
			<button
				type="button"
				class="btn-export"
				disabled={isDraftYear || amendComputing || amendExporting || (amendView !== null && !amendView.export_ready)}
				onclick={handleExportAmendmentPdf}
			>
				{amendExporting ? 'Exporting Form 1040-X PDF...' : isDraftYear ? `PDF Export Locked (TY${appState.taxYear})` : 'Export Form 1040-X PDF'}
			</button>
		</div>

		{#if amendError}
			<p class="export-error" role="alert">{amendError}</p>
		{/if}
		{#if amendView && amendView.export_blocked_reason}
			<p class="export-error" role="status">{amendView.export_blocked_reason}</p>
		{/if}
		{#if amendExportResult}
			<div class="export-success" role="status" aria-live="polite">
				<div class="success-icon" aria-hidden="true"><Icon name="check" /></div>
				<div class="success-body">
					<div class="success-title">Form 1040-X PDF exported successfully!</div>
					<div class="success-meta">{amendExportResult.pages} total pages generated.</div>
				</div>
			</div>
		{/if}
		{#if amendDownloadedMeta}
			<div class="export-success" role="status" aria-live="polite">
				<div class="success-icon" aria-hidden="true"><Icon name="check" /></div>
				<div class="success-body">
					<div class="success-title">Form 1040-X PDF downloaded!</div>
					<div class="success-meta">Saved {amendDownloadedMeta.filename} ({amendDownloadedMeta.pages} pages).</div>
				</div>
			</div>
		{/if}

		{#if amendView}
			<div class="amend-summary-strip">
				<span><strong>Line 20 (You Owe):</strong> ${amendView.amount_you_owe}</span>
				<span><strong>Line 21 (Overpayment):</strong> ${amendView.overpayment}</span>
				<span><strong>Line 22 (Refund):</strong> ${amendView.refund}</span>
				<span><strong>Line 23 (Next-Year Est):</strong> ${amendView.applied_to_estimated_tax}</span>
			</div>
			<div class="amend-table-wrap">
				<table class="amend-table">
					<thead>
						<tr>
							<th scope="col">Line</th>
							<th scope="col">Description</th>
							<th scope="col">Col A (Original)</th>
							<th scope="col">Col B (Net Change)</th>
							<th scope="col">Col C (Correct)</th>
						</tr>
					</thead>
					<tbody>
						{#each amendView.lines as row (row.line)}
							<tr>
								<td class="mono">{row.line}</td>
								<td>{row.label}</td>
								<td class="mono num">{row.col_a ?? '—'}</td>
								<td class="mono num">{row.col_b ?? '—'}</td>
								<td class="mono num">{row.col_c}</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
		</div>
		</details>
	</section>
</div>

<style>
	.export-layout {
		max-width: 1120px;
		margin: 0 auto;
		padding: var(--space-4) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.export-header {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.export-title {
		margin: 0;
		font-size: var(--text-xl);
		font-weight: var(--weight-heading);
		letter-spacing: var(--tracking-tight);
		color: var(--text-primary);
	}

	.export-subtitle {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		max-width: 720px;
		line-height: 1.4;
	}

	.package-grid {
		display: grid;
		grid-template-columns: minmax(0, 1fr);
		gap: var(--space-4);
	}

	.export-verification-notice {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		padding: var(--space-2-5) var(--space-3-5);
		border-radius: var(--radius-md);
		background: var(--warning-bg);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.verification-notice-icon {
		display: inline-flex;
		color: var(--warning);
		margin-top: 1px;
		flex-shrink: 0;
	}

	.verification-notice-text {
		margin: 0;
	}

	.export-path-row {
		max-width: 30rem;
	}

	.card {
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-lg);
		padding: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		box-shadow: var(--shadow-sm);
	}

	.card-title-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.card-icon {
		font-size: var(--text-xl);
	}

	.card-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.forms-count {
		font-weight: 500;
		color: var(--text-muted);
		font-size: var(--text-sm);
		margin-left: var(--space-1);
	}

	.forms-checklist {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 0;
		border-top: 1px solid var(--border-subtle);
		max-height: 24rem;
		overflow-y: auto;
	}

	.form-item {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		padding: var(--space-2) 0;
		background: transparent;
		border: none;
		border-bottom: 1px solid var(--border-subtle);
		border-radius: 0;
	}

	.check-icon {
		color: var(--refund);
		font-weight: 700;
		font-size: var(--text-sm);
	}

	.form-details {
		display: flex;
		flex-direction: column;
	}

	.f-code {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.f-copies {
		font-weight: 500;
		color: var(--text-muted);
	}

	.f-name {
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.export-form-group {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		margin-top: var(--space-2);
	}

	.form-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.form-input {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		outline: none;
	}

	.form-input:focus {
		border-color: var(--primary);
	}

	.export-actions {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.export-actions-inline {
		flex-direction: row;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2-5);
	}

	.export-actions-inline .btn-export,
	.export-actions-inline .btn-export-secondary {
		width: auto;
		align-self: flex-start;
	}

	.export-gate-note {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.btn-export {
		padding: var(--space-2-5) var(--space-4);
		border-radius: var(--radius-md);
		border: none;
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
		transition: background-color 0.15s ease;
		text-align: center;
	}

	.btn-export:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-export-lock {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.btn-export.is-blocked {
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		border: 1px solid var(--border-default);
	}

	.btn-export.is-blocked:hover:not(:disabled) {
		background: var(--bg-surface);
		border-color: var(--border-strong);
	}

	.btn-export:disabled,
	.btn-export-secondary:disabled {
		background: var(--bg-surface-sunken);
		color: var(--text-muted);
		border: 1px solid var(--border-default);
		opacity: 1;
		cursor: not-allowed;
	}

	.inline-review-link {
		background: none;
		border: none;
		padding: 0;
		margin-left: var(--space-1-5);
		font-size: inherit;
		font-weight: 600;
		color: var(--primary);
		cursor: pointer;
		text-decoration: underline;
	}

	.path-input-row {
		display: flex;
		gap: var(--space-2);
		align-items: stretch;
	}

	.path-field {
		flex: 1 1 0;
		min-width: 0;
	}

	.btn-browse {
		padding: 0 var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-browse:hover:not(:disabled) {
		border-color: var(--primary);
		color: var(--primary);
	}

	.btn-browse:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.draft-gate-banner {
		display: flex;
		align-items: flex-start;
		gap: var(--space-3);
		padding: var(--space-3-5) var(--space-4);
		border-radius: var(--radius-lg);
		border: 1px solid var(--warning-border, #f59e0b);
		background: var(--warning-bg, #fffbeb);
		color: var(--text-primary);
	}

	.draft-gate-banner .banner-icon {
		color: var(--warning, #d97706);
		flex-shrink: 0;
		margin-top: 2px;
	}

	.draft-gate-banner p {
		margin: 4px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.pre-export-warn {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-lg);
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		font-size: var(--text-xs);
		color: var(--text-primary);
	}

	.export-exception2-warn {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border-radius: var(--radius-lg);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		background: var(--warning-bg);
		font-size: var(--text-xs);
		color: var(--text-primary);
	}

	.exception2-warn-body {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		flex: 1 1 320px;
	}

	.exception2-warn-icon {
		display: inline-flex;
		align-items: center;
		color: var(--warning);
		margin-top: 2px;
		flex-shrink: 0;
	}

	.exception2-warn-body strong {
		color: var(--warning);
	}

	.exception2-warn-text {
		margin: 3px 0 0;
		line-height: 1.45;
		color: var(--text-primary);
	}

	.btn-exception2-link {
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--warning-border);
		background: var(--bg-surface);
		color: var(--warning);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		width: auto;
	}

	.btn-exception2-link:hover {
		border-color: var(--warning);
	}

	.step-sub-warn {
		margin-top: 4px;
		color: var(--warning);
		font-size: var(--text-xs);
	}

	.step-sub-note {
		margin-top: 4px;
		color: var(--text-secondary);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.btn-warn-link {
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--error);
		background: var(--bg-surface);
		color: var(--error);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-export-secondary {
		padding: var(--space-2-5) var(--space-4);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: var(--text-sm);
		font-weight: 500;
		cursor: pointer;
		transition: border-color 0.15s ease, background-color 0.15s ease, color 0.15s ease;
		text-align: center;
	}

	.btn-export-secondary:hover:not(:disabled) {
		background: var(--bg-hover);
		border-color: var(--border-strong);
		color: var(--text-primary);
	}

	.export-success {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-3);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		border-radius: var(--radius-md);
		color: var(--refund);
	}

	.success-icon {
		font-size: var(--text-xl);
		font-weight: 700;
	}

	.success-title {
		font-size: var(--text-xs);
		font-weight: 700;
	}

	.success-meta {
		font-size: var(--text-2xs);
		opacity: 0.9;
	}

	.checklist-summary-meta {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2-5);
		margin-left: auto;
	}

	.checklist-toggle-hint {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.checklist-details[open] .checklist-summary-toggle::before {
		transform: rotate(90deg);
	}

	.checklist-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		margin-top: var(--space-3);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.checklist-progress {
		font-size: var(--text-xs);
		font-weight: 600;
		font-variant-numeric: tabular-nums;
		color: var(--text-muted);
	}

	.checklist-progress.is-complete {
		color: var(--refund);
	}

	.checklist-intro {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
		line-height: 1.45;
	}

	.checklist-list {
		display: flex;
		flex-direction: column;
	}

	.checklist-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		padding: var(--space-2-5) 0;
		border-top: 1px solid var(--border-subtle);
		cursor: pointer;
	}

	.checklist-box {
		margin-top: 2px;
		flex-shrink: 0;
	}

	.checklist-row.is-checked .step-text {
		color: var(--text-muted);
	}

	.checklist-row.is-checked .step-text strong {
		color: var(--text-secondary);
	}

	.checklist-sublist {
		margin: var(--space-1-5) 0 0;
		padding-left: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.step-text {
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.5;
		min-width: 0;
		flex: 1 1 auto;
	}

	.address-box {
		margin-top: var(--space-2);
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: var(--space-3);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.addr-label {
		font-weight: 700;
		font-size: var(--text-2xs);
		color: var(--text-primary);
	}

	.addr-p {
		margin: var(--space-1) 0 0 0;
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		line-height: 1.4;
		color: var(--text-secondary);
	}

	.export-error {
		white-space: pre-line;
		overflow-wrap: anywhere;
		margin: var(--space-4) 0 0;
		padding: var(--space-3) var(--space-4);
		border: 1px solid var(--error-border);
		border-radius: var(--radius-md);
		background: var(--error-bg);
		color: var(--error);
		font-size: var(--text-sm);
	}

	.blanks-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.blanks-filter {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.blank-filter-btn {
		padding: var(--space-1) var(--space-2-5);
		border-radius: var(--radius-full);
		border: 1px solid var(--border-default);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.blank-filter-btn.active {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.blanks-desc,
	.blanks-status {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.blanks-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.blank-item {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-3);
		padding: var(--space-2-5) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.blank-item:last-child {
		border-bottom: none;
	}

	.optional-blanks-details {
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-2-5);
	}

	.optional-blanks-summary {
		cursor: pointer;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		list-style: disclosure-closed inside;
	}

	.optional-blanks-details[open] .optional-blanks-summary {
		list-style: disclosure-open inside;
		margin-bottom: var(--space-2);
	}

	.amend-summary-toggle {
		display: flex;
		align-items: center;
		justify-content: flex-start;
		flex-wrap: wrap;
		gap: var(--space-2);
		cursor: pointer;
		list-style: none;
	}

	@media (max-width: 640px) {
		.checklist-summary-meta,
		.amend-toggle-hint {
			margin-left: 0;
			flex: 1 1 100%;
		}
	}

	.amend-summary-toggle::-webkit-details-marker {
		display: none;
	}

	.amend-summary-toggle::before {
		content: '▸';
		color: var(--text-muted);
		font-size: var(--text-xs);
		margin-right: var(--space-1);
		transition: transform 0.14s ease;
	}

	.amend-details[open] .amend-summary-toggle::before {
		transform: rotate(90deg);
	}

	.amend-toggle-hint {
		font-size: var(--text-xs);
		color: var(--text-muted);
		margin-left: auto;
	}

	.amend-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		margin-top: var(--space-3);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.blank-meta {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.blank-title-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.blank-jur {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 1px var(--space-1-5);
		border-radius: var(--radius-sm);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.blank-form {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.blank-filename,
	.blank-sha code {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-secondary);
	}

	.blank-sha {
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.blank-actions {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.blank-badge {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px var(--space-2);
		border-radius: var(--radius-full);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-secondary);
	}

	.blank-badge.verified {
		border-color: var(--refund-border);
		background: var(--refund-bg);
		color: var(--refund);
	}

	.blank-badge.unverified {
		border-color: var(--warning-border);
		background: var(--warning-bg);
		color: var(--warning);
	}

	.btn-blank-download {
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--primary);
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-blank-download:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-blank-download:disabled {
		opacity: 0.6;
		cursor: not-allowed;
	}

	.amend-form-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
		gap: var(--space-3);
	}

	.amend-summary-strip {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-3);
		background: var(--bg-subtle);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		color: var(--text-primary);
	}

	.amend-table-wrap {
		overflow-x: auto;
	}

	.amend-table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-xs);
	}

	.amend-table th,
	.amend-table td {
		padding: var(--space-1-5) var(--space-2);
		border-bottom: 1px solid var(--border-default);
		text-align: left;
	}

	.amend-table th {
		font-weight: 700;
		color: var(--text-secondary);
	}

	.amend-table td.mono {
		font-family: var(--font-mono);
	}

	.amend-table td.num {
		text-align: right;
	}
</style>
