<script lang="ts">
	import { appState, errorMessage } from '../engine/state.svelte';
	import { isPassphraseRequiredError } from '../util/crypto';
	import AiIntakePanel from './AiIntakePanel.svelte';
	import Icon from './Icon.svelte';
	import UnlockReturnDialog from './UnlockReturnDialog.svelte';
	import type {
		DocumentOwner,
		ExtractedPdfDocument,
		Import1099bResult,
		ImportPriorReturnResult,
		ImportWarningKind,
		PdfDocumentPreviewResult
	} from '../engine/types';
	import { sortBoxEntries } from '../util/boxSort';
	import {
		detectDuplicateStagedDocuments,
		type DuplicateDocumentMatch
	} from '../util/duplicateDocs';
	import { formatMoney } from '../util/money';

	interface Props {
		focusKind?: string | null;
		focusLabel?: string | null;
		defaultOwner?: DocumentOwner;
		ownerLabels?: Partial<Record<DocumentOwner, string>>;
		onImported?: (info: {
			source: 'ai' | 'pdf' | 'csv';
			count: number;
			kinds?: string[];
		}) => void | Promise<void>;
	}

	let {
		focusKind = null,
		focusLabel = null,
		defaultOwner,
		ownerLabels,
		onImported
	}: Props = $props();

	const CONSOLIDATED_1099_KINDS = new Set(['1099-int', '1099-div', '1099-b', '1099-misc']);

	const PDF_SCAN_KINDS = new Set([
		'w2',
		'1099-int',
		'1099-div',
		'1099-misc',
		'1099-nec',
		'1099-r',
		'1099-g',
		'1099-sa',
		'5498-sa',
		'ssa-1099',
		'1098',
		'consolidated-1099'
	]);
	const normalizedFocusKind = $derived(focusKind ? focusKind.toLowerCase() : null);
	const isFocused = $derived(Boolean(normalizedFocusKind));
	const isDedicatedConsolidated = $derived(normalizedFocusKind === 'consolidated-1099');
	const isConsolidatedMember = $derived(
		normalizedFocusKind !== null && CONSOLIDATED_1099_KINDS.has(normalizedFocusKind)
	);
	let includeAllConsolidatedForms = $state(true);
	let extractIndividual1099B = $state(true);
	const extractAllConsolidated = $derived(
		isDedicatedConsolidated || (isConsolidatedMember && includeAllConsolidatedForms)
	);
	const show1099BDetailToggle = $derived(
		normalizedFocusKind === '1099-b' || isDedicatedConsolidated || extractAllConsolidated
	);
	const showCsv = $derived(!isFocused || normalizedFocusKind === '1099-b' || isDedicatedConsolidated);
	const showPrior = $derived(!isFocused);
	const showPdf = $derived(
		!isFocused || (normalizedFocusKind ? PDF_SCAN_KINDS.has(normalizedFocusKind) : false)
	);
	const aiDefaultPromptNote = $derived.by(() => {
		const detailInstruction = extractIndividual1099B
			? 'emit ONE "1099-b" entry per individual sale row with "entry_mode": "individual", "1a" (description of property), "1b" (date acquired as YYYY-MM-DD or "Various"), "1c" (date sold as YYYY-MM-DD), "1d", "1e" (covered only; omit "1e" for noncovered securities and put broker-informational basis in "correct_basis"), "1f", "1g", "2", "4", "5", "12" (only fall back to "entry_mode": "summary" if the statement has only summary pages)'
			: 'emit one "1099-b" entry per Short-Term / Long-Term covered or noncovered summary category with nonzero proceeds and "entry_mode": "summary"; put IRS-reported covered basis in "1e", omit "1e" for noncovered securities and put broker-informational noncovered basis in "correct_basis"';
		if (extractAllConsolidated) {
			return `This may be a consolidated brokerage 1099 statement. Extract EVERY form section with nonzero activity into separate documents[] entries: "1099-int", "1099-div", "1099-b" (${detailInstruction}), and "1099-misc" (including Box 8 substitute payments). Omit sections where all amounts are $0.00 and list skipped $0.00 sections in notes.`;
		}
		if (focusKind === '1099-b') {
			return `Extract ONLY the Form 1099-B section(s) into documents[] with kind "1099-b" (${detailInstruction}; omit unrelated 1099-DIV/1099-INT sections).`;
		}
		if (focusLabel) {
			return `Extract ONLY the Form ${focusLabel} document boxes (if this is a consolidated statement, omit unrelated form sections).`;
		}
		return undefined;
	});

	const PDF_BOX_LABELS: Record<string, Record<string, string>> = {
		w2: {
			c: 'Box c — Employer name',
			b: 'Box b — Employer EIN',
			'1': 'Box 1 — Wages, tips, other compensation',
			'2': 'Box 2 — Federal income tax withheld',
			'3': 'Box 3 — Social security wages',
			'4': 'Box 4 — Social security tax withheld',
			'5': 'Box 5 — Medicare wages and tips',
			'6': 'Box 6 — Medicare tax withheld',
			'10': 'Box 10 — Dependent care benefits',
			'12a.code': 'Box 12a — Code',
			'12a.amount': 'Box 12a — Amount',
			'13.retirement': 'Box 13 — Retirement plan',
			'15': 'Box 15 — State',
			'16': 'Box 16 — State wages, tips, etc.',
			'17': 'Box 17 — State income tax withheld'
		},
		'1099-int': {
			payer: 'Payer name',
			'1': 'Box 1 — Interest income',
			'2': 'Box 2 — Early withdrawal penalty',
			'3': 'Box 3 — Interest on U.S. Savings Bonds',
			'4': 'Box 4 — Federal income tax withheld',
			'6': 'Box 6 — Foreign tax paid',
			'7': 'Box 7 — Foreign country or U.S. territory',
			'8': 'Box 8 — Tax-exempt interest'
		},
		'1099-div': {
			payer: 'Payer name',
			'1a': 'Box 1a — Total ordinary dividends',
			'1b': 'Box 1b — Qualified dividends',
			'2a': 'Box 2a — Total capital gain distributions',
			'2b': 'Box 2b — Unrecaptured Sec. 1250 gain',
			'2c': 'Box 2c — Section 1202 gain',
			'2d': 'Box 2d — Collectibles (28%) gain',
			'2e': 'Box 2e — Section 897 ordinary dividends',
			'2f': 'Box 2f — Section 897 capital gain',
			'3': 'Box 3 — Nondividend distributions',
			'4': 'Box 4 — Federal income tax withheld',
			'5': 'Box 5 — Section 199A dividends',
			'6': 'Box 6 — Investment expenses',
			'7': 'Box 7 — Foreign tax paid',
			'8': 'Box 8 — Foreign country or U.S. possession',
			'9': 'Box 9 — Cash liquidation distributions',
			'10': 'Box 10 — Noncash liquidation distributions',
			'11': 'Box 11 — FATCA filing requirement',
			'12': 'Box 12 — Exempt-interest dividends',
			'13': 'Box 13 — Specified private activity bond interest dividends',
			'14': 'Box 14 — State',
			'15': 'Box 15 — State identification no.',
			'16': 'Box 16 — State tax withheld'
		},
		'1099-misc': {
			payer: 'Payer name',
			'1': 'Box 1 — Rents',
			'2': 'Box 2 — Royalties',
			'3': 'Box 3 — Other income',
			'4': 'Box 4 — Federal income tax withheld',
			'8': 'Box 8 — Substitute payments in lieu of dividends or interest',
			'16': 'Box 16 — State tax withheld'
		},
		'1099-nec': {
			payer: 'Payer name',
			'1': 'Box 1 — Nonemployee compensation',
			'4': 'Box 4 — Federal income tax withheld'
		},
		'1099-r': {
			payer: 'Payer name',
			'1': 'Box 1 — Gross distribution',
			'2a': 'Box 2a — Taxable amount',
			'4': 'Box 4 — Federal income tax withheld',
			'7': 'Box 7 — Distribution code',
			'7.ira_sep_simple': 'Box 7 — IRA / SEP / SIMPLE',
			'14': 'Box 14 — State tax withheld'
		},
		'1098': {
			payer: 'Lender / recipient name',
			'1': 'Box 1 — Mortgage interest received',
			'2': 'Box 2 — Outstanding mortgage principal',
			'3': 'Box 3 — Mortgage origination date',
			'4': 'Box 4 — Refund of overpaid interest',
			'5': 'Box 5 — Mortgage insurance premiums',
			'6': 'Box 6 — Points paid on purchase of principal residence',
			'7': 'Box 7 — Property address same as borrower',
			'9': 'Box 9 — Number of securing properties',
			'10': 'Box 10 — Other (escrow / property taxes)',
			'11': 'Box 11 — Mortgage acquisition date'
		},
		'1099-sa': {
			payer: 'Trustee / payer name',
			'1': 'Box 1 — Gross distribution',
			'2': 'Box 2 — Earnings on excess contributions',
			'3': 'Box 3 — Distribution code',
			'4': 'Box 4 — FMV on date of death',
			'5.hsa': 'Box 5 — HSA account',
			'5.archer_msa': 'Box 5 — Archer MSA',
			'5.ma_msa': 'Box 5 — Medicare Advantage MSA'
		},
		'5498-sa': {
			payer: 'Trustee name',
			'1': 'Box 1 — Archer MSA contributions',
			'2': 'Box 2 — Total contributions made in tax year',
			'3': 'Box 3 — Contributions made after year-end for tax year',
			'4': 'Box 4 — Rollover contributions',
			'5': 'Box 5 — Year-end fair market value',
			'6.hsa': 'Box 6 — HSA account',
			'6.archer_msa': 'Box 6 — Archer MSA',
			'6.ma_msa': 'Box 6 — Medicare Advantage MSA'
		}
	};

	function formatPdfBoxLabel(kind: string, boxKey: string): string {
		const exact = PDF_BOX_LABELS[kind]?.[boxKey];
		if (exact) return exact;
		if (kind === 'w2') {
			const letterMatch = /^12([a-d])\.(code|amount)$/.exec(boxKey);
			if (letterMatch) {
				return `Box 12${letterMatch[1]} — ${letterMatch[2] === 'code' ? 'Code' : 'Amount'}`;
			}
			const indexedMatch = /^12\.(\d+)\.(code|amount)$/.exec(boxKey);
			if (indexedMatch) {
				return `Box 12 item ${Number(indexedMatch[1]) + 1} — ${indexedMatch[2] === 'code' ? 'Code' : 'Amount'}`;
			}
			const box14Match = /^14\.(\d+)\.(label|code|amount)$/.exec(boxKey);
			if (box14Match) {
				return `Box 14 item ${Number(box14Match[1]) + 1} — ${box14Match[2] === 'amount' ? 'Amount' : 'Description'}`;
			}
		}
		return `Box ${boxKey}`;
	}

	let csvPath = $state('');
	let washSaleReviewed = $state(false);
	let csvBusy = $state(false);
	let csvError = $state('');
	let csvResult = $state<Import1099bResult | null>(null);

	let priorPath = $state('');
	let priorBusy = $state(false);
	let priorError = $state('');
	let priorResult = $state<ImportPriorReturnResult | null>(null);
	let pendingPriorUnlockPath = $state<string | null>(null);
	let priorUnlockBusy = $state(false);
	let priorUnlockError = $state('');

	let pdfPath = $state('');
	let pdfBusy = $state(false);
	let pdfAdding = $state(false);
	let pdfError = $state('');
	let pdfPreview = $state<PdfDocumentPreviewResult | null>(null);
	let pdfStatusMessage = $state('');

	function isHighlightWarning(kind: ImportWarningKind): boolean {
		return (
			kind === 'missing_basis' ||
			kind === 'wash_sale_review_required' ||
			kind === 'missing_term' ||
			kind === 'missing_proceeds' ||
			kind === 'carryover_review_required'
		);
	}

	async function browseCsv() {
		if (appState.isMock) return;
		csvError = '';
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'CSV files', extensions: ['csv'] }]
			});
			if (typeof selected === 'string' && selected) {
				csvPath = selected;
			}
		} catch (err) {
			csvError = errorMessage(err);
		}
	}

	async function handleImportCsv() {
		if (!csvPath.trim()) return;
		csvBusy = true;
		csvError = '';
		try {
			csvResult = await appState.import1099bCsv({
				path: csvPath.trim(),
				wash_sale_reviewed: washSaleReviewed
			});
			await onImported?.({ source: 'csv', count: csvResult.imported_lots });
		} catch (err) {
			csvError = errorMessage(err);
		} finally {
			csvBusy = false;
		}
	}

	async function browsePrior() {
		if (appState.isMock) return;
		priorError = '';
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Tax return or PDF', extensions: ['t4a', 'pdf'] }]
			});
			if (typeof selected === 'string' && selected) {
				priorPath = selected;
			}
		} catch (err) {
			priorError = errorMessage(err);
		}
	}

	async function handleImportPrior() {
		const path = priorPath.trim();
		if (!path) return;
		priorBusy = true;
		priorError = '';
		try {
			priorResult = await appState.importPriorReturn({ path });
		} catch (err) {
			if (isPassphraseRequiredError(err)) {
				pendingPriorUnlockPath = path;
				priorUnlockError = '';
			} else {
				priorError = errorMessage(err);
			}
		} finally {
			priorBusy = false;
		}
	}

	async function handleUnlockPrior(passphrase: string) {
		if (!pendingPriorUnlockPath) return;
		priorUnlockBusy = true;
		priorUnlockError = '';
		try {
			priorResult = await appState.importPriorReturn({
				path: pendingPriorUnlockPath,
				passphrase
			});
			pendingPriorUnlockPath = null;
		} catch (err) {
			priorUnlockError = errorMessage(err);
		} finally {
			priorUnlockBusy = false;
		}
	}

	function handleUnlockPriorCancel() {
		pendingPriorUnlockPath = null;
		priorUnlockError = '';
	}

	async function browsePdf() {
		if (appState.isMock) return;
		pdfError = '';
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'PDF files', extensions: ['pdf'] }]
			});
			if (typeof selected === 'string' && selected) {
				pdfPath = selected;
			}
		} catch (err) {
			pdfError = errorMessage(err);
		}
	}

	let pdfDuplicates = $state<DuplicateDocumentMatch[]>([]);
	let skippedPdfDocIndices = $state<Set<number>>(new Set());
	const pdfDupByIndex = $derived.by(() => {
		const map = new Map<number, DuplicateDocumentMatch>();
		for (const m of pdfDuplicates) map.set(m.staged_index, m);
		return map;
	});
	const activePdfDocCount = $derived.by(() => {
		if (!pdfPreview) return 0;
		return pdfPreview.documents.filter((_, idx) => !skippedPdfDocIndices.has(idx)).length;
	});

	function refreshPdfDuplicates(docs: ExtractedPdfDocument[], resetSkipped: boolean) {
		const matches = detectDuplicateStagedDocuments(
			docs.map((d) => ({
				kind: d.kind,
				owner: defaultOwner ?? 'taxpayer',
				boxes: d.boxes
			})),
			appState.progressDocuments
		);
		pdfDuplicates = matches;
		if (resetSkipped) {
			const autoSkip = new Set<number>();
			for (const m of matches) {
				if (m.confidence === 'exact') autoSkip.add(m.staged_index);
			}
			skippedPdfDocIndices = autoSkip;
		}
	}

	function toggleSkipPdfDoc(docIndex: number) {
		const next = new Set(skippedPdfDocIndices);
		if (next.has(docIndex)) next.delete(docIndex);
		else next.add(docIndex);
		skippedPdfDocIndices = next;
	}

	async function handleScanPdf() {
		const path = pdfPath.trim();
		if (!path) return;
		pdfBusy = true;
		pdfError = '';
		pdfStatusMessage = '';
		try {
			const result = await appState.previewPdfDocuments({ path });
			const mapped = result.documents.map((doc: ExtractedPdfDocument) => ({
				...doc,
				boxes: { ...doc.boxes },
				confidence_notes: [...doc.confidence_notes]
			}));
			pdfPreview = {
				documents: mapped,
				warnings: [...result.warnings]
			};
			refreshPdfDuplicates(mapped, true);
		} catch (err) {
			pdfPreview = null;
			pdfDuplicates = [];
			skippedPdfDocIndices = new Set();
			pdfError = errorMessage(err);
		} finally {
			pdfBusy = false;
		}
	}

	function updatePdfBoxValue(docIndex: number, boxKey: string, value: string) {
		if (!pdfPreview) return;
		const doc = pdfPreview.documents[docIndex];
		if (!doc) return;
		doc.boxes[boxKey] = value;
		refreshPdfDuplicates(pdfPreview.documents, false);
	}

	function removePdfPreviewDocument(docIndex: number) {
		if (!pdfPreview) return;
		const nextDocs = pdfPreview.documents.filter((_, idx) => idx !== docIndex);
		pdfPreview = {
			...pdfPreview,
			documents: nextDocs
		};
		const shifted = new Set<number>();
		for (const idx of skippedPdfDocIndices) {
			if (idx < docIndex) shifted.add(idx);
			else if (idx > docIndex) shifted.add(idx - 1);
		}
		skippedPdfDocIndices = shifted;
		refreshPdfDuplicates(nextDocs, false);
	}

	async function handleConfirmAddPdfDocuments() {
		if (!pdfPreview || pdfPreview.documents.length === 0) return;
		const docsToAdd = pdfPreview.documents.filter((_, idx) => !skippedPdfDocIndices.has(idx));
		if (docsToAdd.length === 0) return;
		pdfAdding = true;
		pdfError = '';
		try {
			const count = docsToAdd.length;
			const kinds = docsToAdd.map((d) => d.kind);
			for (const doc of docsToAdd) {
				await appState.addDocument({
					kind: doc.kind,
					owner: defaultOwner,
					data: { ...doc.boxes }
				});
			}
			pdfPreview = null;
			pdfDuplicates = [];
			skippedPdfDocIndices = new Set();
			pdfStatusMessage = `Added ${count} ${count === 1 ? 'document' : 'documents'} from PDF preview to your return.`;
			await onImported?.({ source: 'pdf', count, kinds });
		} catch (err) {
			pdfError = errorMessage(err);
		} finally {
			pdfAdding = false;
		}
	}

	function handleDiscardPdfPreview() {
		pdfPreview = null;
		pdfDuplicates = [];
		skippedPdfDocIndices = new Set();
		pdfError = '';
	}
</script>

<section class="import-section" aria-label="Import Tax Data">
	{#if isConsolidatedMember}
		<label class="consolidated-toggle-row" for="consolidated-all-forms-switch">
			<input
				id="consolidated-all-forms-switch"
				type="checkbox"
				role="switch"
				class="t4a-switch"
				bind:checked={includeAllConsolidatedForms}
			/>
			<span>
				Extract all nonzero forms if this is a consolidated 1099 (1099-INT, 1099-DIV, 1099-B,
				1099-MISC)
			</span>
		</label>
	{/if}
	{#if show1099BDetailToggle}
		<label class="consolidated-toggle-row" for="extract-individual-1099b-switch">
			<input
				id="extract-individual-1099b-switch"
				type="checkbox"
				role="switch"
				class="t4a-switch"
				bind:checked={extractIndividual1099B}
			/>
			<span>
				Extract individual 1099-B transactions (recommended — avoids attaching broker 1099-B pages)
			</span>
		</label>
	{/if}
	<AiIntakePanel
		taxYear={appState.taxYear}
		focusFormLabel={isDedicatedConsolidated ? 'Consolidated 1099' : (focusLabel ?? undefined)}
		{defaultOwner}
		{ownerLabels}
		existingDocuments={appState.progressDocuments}
		defaultPromptNote={aiDefaultPromptNote}
		onLoadProviders={appState.engine.listAgentProviders
			? () => appState.engine.listAgentProviders!()
			: undefined}
		onLoadSettings={appState.engine.getAgentSettings
			? () => appState.engine.getAgentSettings!()
			: undefined}
		onSaveSettings={appState.engine.saveAgentSettings
			? (update) => appState.engine.saveAgentSettings!(update)
			: undefined}
		onExtractWithAi={appState.engine.extractDocumentWithAgent
			? (req) =>
					appState.engine.extractDocumentWithAgent!({
						provider_id: req.providerId,
						prompt_note: req.promptNote,
						attachments: req.files,
						run_id: req.runId,
						onProgress: req.onProgress
					})
			: undefined}
		onValidateStaged={appState.engine.validateStagedIntake
			? (intake) => appState.engine.validateStagedIntake!(intake)
			: undefined}
		onApplyStaged={appState.engine.applyStagedIntake
			? async (intake) => {
					const res = await appState.engine.applyStagedIntake!(intake);
					const clearKeys: ('docs:income' | 'docs:deductions' | 'stage:income' | 'stage:deductions' | 'stage:other')[] = [];
					if (res.documents_added > 0) {
						clearKeys.push('docs:income', 'docs:deductions', 'stage:income', 'stage:deductions');
					}
					if (res.facts_applied > 0) {
						clearKeys.push('stage:income', 'stage:deductions', 'stage:other');
					}
					appState.applySummaryUpdate(res.summary, clearKeys);
					return res;
				}
			: undefined}
		onApplied={async (res) => {
			await onImported?.({ source: 'ai', count: res.documents_added, kinds: res.kinds });
		}}
	/>
	{#if showCsv || showPrior || showPdf}
		<div class="import-grid">
			{#if showCsv}
				<!-- Import Brokerage 1099-B CSV -->
				<div class="import-card" role="region" aria-labelledby="import-1099b-title">
			<div class="import-header">
				<h3 id="import-1099b-title" class="import-title">Import Brokerage 1099-B CSV</h3>
				<p class="import-desc">
					Import realized capital gain/loss lots from a brokerage CSV export. Missing basis or
					holding periods are never invented.
				</p>
			</div>

			<div class="inline-import-row">
				<label for="csv-file-path" class="inline-import-label">1099-B CSV File Path</label>
				<div class="path-row">
					<input
						id="csv-file-path"
						type="text"
						class="text-input path-input"
						placeholder="C:\...\brokerage-1099b.csv"
						bind:value={csvPath}
						disabled={csvBusy}
					/>
					<button
						type="button"
						class="btn-browse"
						onclick={browseCsv}
						disabled={csvBusy || appState.isMock}
						aria-label="Browse for 1099-B CSV file"
					>
						Browse...
					</button>
					<button
						type="button"
						class="btn-import"
						onclick={handleImportCsv}
						disabled={csvBusy || !csvPath.trim()}
					>
						{csvBusy ? 'Importing 1099-B CSV...' : 'Import 1099-B CSV'}
					</button>
				</div>
			</div>

			<label class="checkbox-row" for="wash-sale-reviewed">
				<input
					id="wash-sale-reviewed"
					type="checkbox"
					class="t4a-checkbox is-verified"
					bind:checked={washSaleReviewed}
					disabled={csvBusy}
				/>
				<span>Cross-account / spouse / IRA wash-sale review completed</span>
			</label>

			{#if csvError}
				<p class="import-error" role="alert">{csvError}</p>
			{/if}

			{#if csvResult}
				<div class="import-result" role="status" aria-live="polite">
					<div class="stats-row">
						<div class="stat-chip">
							<span class="stat-label">Imported lots</span>
							<span class="stat-val">{csvResult.imported_lots}</span>
						</div>
						<div class="stat-chip">
							<span class="stat-label">Facts applied</span>
							<span class="stat-val">{csvResult.facts_applied}</span>
						</div>
						{#if csvResult.skipped_facts.length > 0}
							<div class="stat-chip">
								<span class="stat-label">Skipped facts</span>
								<span class="stat-val">{csvResult.skipped_facts.length}</span>
							</div>
						{/if}
					</div>

					{#if csvResult.warnings.length > 0}
						<ul class="warning-list" aria-label="1099-B import warnings">
							{#each csvResult.warnings as warning, idx (`${warning.kind}-${idx}`)}
								<li
									class="warning-item"
									class:is-highlighted={isHighlightWarning(warning.kind)}
								>
									<div class="warning-meta">
										<code class="warning-kind">{warning.kind}</code>
										{#if warning.lot_index !== undefined}
											<span class="warning-loc">Lot {warning.lot_index}</span>
										{/if}
										{#if warning.row !== undefined}
											<span class="warning-loc">Row {warning.row}</span>
										{/if}
										{#if warning.field}
											<code class="warning-field">{warning.field}</code>
										{/if}
									</div>
									<p class="warning-msg">{warning.message}</p>
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			{/if}
		</div>
			{/if}

			{#if showPrior}
		<!-- Import Prior-Year Return Carryovers (.t4a / .pdf) -->
		<div class="import-card" role="region" aria-labelledby="import-prior-title">
			<div class="import-header">
				<h3 id="import-prior-title" class="import-title">
					Import Prior-Year Carryovers (.t4a / .pdf)
				</h3>
				<p class="import-desc">
					Extract Schedule D capital loss carryovers, charitable carryovers, rental passive losses,
					and depreciable asset roll-forwards from a saved .t4a return or a flattened Form 1040 /
					Schedule D PDF.
				</p>
			</div>

			<div class="inline-import-row">
				<label for="prior-file-path" class="inline-import-label">Prior-Year .t4a or .pdf File Path</label>
				<div class="path-row">
					<input
						id="prior-file-path"
						type="text"
						class="text-input path-input"
						placeholder="C:\...\return-2024.t4a or return-2024.pdf"
						bind:value={priorPath}
						disabled={priorBusy}
					/>
					<button
						type="button"
						class="btn-browse"
						onclick={browsePrior}
						disabled={priorBusy || appState.isMock}
						aria-label="Browse for prior-year .t4a or .pdf file"
					>
						Browse...
					</button>
					<button
						type="button"
						class="btn-import"
						onclick={handleImportPrior}
						disabled={priorBusy || !priorPath.trim()}
					>
						{priorBusy ? 'Importing Prior Return...' : 'Import Prior Return'}
					</button>
				</div>
			</div>

			{#if priorError}
				<p class="import-error" role="alert">{priorError}</p>
			{/if}

			{#if priorResult}
				<div class="import-result" role="status" aria-live="polite">
					<div class="stats-row">
						<div class="stat-chip">
							<span class="stat-label">Prior tax year</span>
							<span class="stat-val">{priorResult.prior_tax_year}</span>
						</div>
						<div class="stat-chip">
							<span class="stat-label">Facts applied</span>
							<span class="stat-val">{priorResult.facts_applied}</span>
						</div>
						<div class="stat-chip">
							<span class="stat-label">Skipped facts</span>
							<span class="stat-val">{priorResult.skipped_facts.length}</span>
						</div>
					</div>

					<div class="carryover-summary">
						{#if priorResult.capital_loss}
							<div class="summary-line">
								<span class="summary-key">Capital loss carryover (ST / LT)</span>
								<span class="summary-val">
									{formatMoney(priorResult.capital_loss.short_term_carryover)} /
									{formatMoney(priorResult.capital_loss.long_term_carryover)}
								</span>
							</div>
						{/if}
						<div class="summary-line">
							<span class="summary-key">Charitable carryovers</span>
							<span class="summary-val">{priorResult.charitable_count}</span>
						</div>
						<div class="summary-line">
							<span class="summary-key">Rental passive carryovers</span>
							<span class="summary-val">{priorResult.rental_passive_count}</span>
						</div>
						<div class="summary-line">
							<span class="summary-key">Depreciable assets</span>
							<span class="summary-val">{priorResult.asset_count}</span>
						</div>
					</div>

					{#if priorResult.skipped_facts.length > 0}
						<p class="skipped-note">
							Skipped informational/unregistered facts:
							{#each priorResult.skipped_facts as factId, idx (factId)}
								{idx > 0 ? ', ' : ' '}<code>{factId}</code>
							{/each}
						</p>
					{/if}

					{#if priorResult.warnings.length > 0}
						<ul class="warning-list" aria-label="Prior return import warnings">
							{#each priorResult.warnings as warning, idx (`${warning.kind}-${idx}`)}
								<li
									class="warning-item"
									class:is-highlighted={isHighlightWarning(warning.kind)}
								>
									<div class="warning-meta">
										<code class="warning-kind">{warning.kind}</code>
									</div>
									<p class="warning-msg">{warning.message}</p>
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			{/if}
		</div>
			{/if}

			{#if showPdf}
		<!-- Import W-2 / 1099 PDF (Local Text) -->
		<div class="import-card" role="region" aria-labelledby="import-pdf-title">
			<div class="import-header">
				<h3 id="import-pdf-title" class="import-title">Import W-2 / 1099 PDF (Local Text)</h3>
				<p class="import-desc">
					Scan local text-based W-2 or 1099 PDFs on your machine, review and edit extracted box
					values, and confirm before adding them to your return.
				</p>
			</div>

			<div class="inline-import-row">
				<label for="tax-pdf-file-path" class="inline-import-label">W-2 / 1099 PDF File Path</label>
				<div class="path-row">
					<input
						id="tax-pdf-file-path"
						type="text"
						class="text-input path-input"
						placeholder="C:\...\w2-2025.pdf"
						bind:value={pdfPath}
						disabled={pdfBusy || pdfAdding}
					/>
					<button
						type="button"
						class="btn-browse"
						onclick={browsePdf}
						disabled={pdfBusy || pdfAdding || appState.isMock}
						aria-label="Browse for W-2 or 1099 PDF file"
					>
						Browse...
					</button>
					<button
						type="button"
						class="btn-import"
						onclick={handleScanPdf}
						disabled={pdfBusy || pdfAdding || !pdfPath.trim()}
					>
						{pdfBusy ? 'Scanning PDF...' : 'Scan PDF'}
					</button>
				</div>
			</div>

			{#if pdfError}
				<p class="import-error" role="alert">{pdfError}</p>
			{/if}

			{#if pdfStatusMessage}
				<p class="pdf-status-banner" role="status" aria-live="polite">{pdfStatusMessage}</p>
			{/if}

			{#if pdfPreview}
				<div class="import-result" aria-live="polite">
					<p class="pdf-confirm-prompt">
						Verify every extracted box against your original statement before adding.
					</p>

					{#if pdfPreview.warnings.length > 0}
						<ul class="warning-list" aria-label="PDF scan warnings">
							{#each pdfPreview.warnings as warning, idx (`${warning.kind}-${idx}`)}
								<li
									class="warning-item"
									class:is-highlighted={warning.kind === 'pii_column_stripped'}
								>
									<div class="warning-meta">
										<code class="warning-kind">{warning.kind}</code>
										{#if warning.field}
											<code class="warning-field">{warning.field}</code>
										{/if}
									</div>
									<p class="warning-msg">
										{#if warning.kind === 'pii_column_stripped'}
											<strong>PII Masked:</strong>
										{/if}
										{warning.message}
									</p>
								</li>
							{/each}
						</ul>
					{/if}

					{#if pdfDuplicates.length > 0}
						<div
							class="pdf-dup-banner"
							role="status"
							data-testid="pdf-preview-duplicate-banner"
						>
							<Icon name="warning" size={14} />
							<span>
								{pdfDuplicates.filter((d) => d.confidence === 'exact').length > 0
									? 'Exact duplicate form(s) already in your return are skipped automatically. Use “Include anyway” to add a second copy.'
									: 'Possible duplicate form(s) detected against your return. Verify before adding.'}
							</span>
						</div>
					{/if}

					{#if pdfPreview.documents.length === 0}
						<p class="skipped-note">
							No supported W-2 or 1099 text blocks were detected in this PDF.
						</p>
					{:else}
						<div class="pdf-candidates">
							{#each pdfPreview.documents as doc, docIdx (`${doc.kind}-${doc.page}-${docIdx}`)}
								{@const dupMatch = pdfDupByIndex.get(docIdx)}
								{@const isSkipped = skippedPdfDocIndices.has(docIdx)}
								<div class="pdf-candidate-card" class:is-skipped={isSkipped}>
									<div class="pdf-candidate-header">
										<span class="pdf-kind-badge">{doc.kind.toUpperCase()}</span>
										<span class="pdf-page-badge">Page {doc.page}</span>
										{#if dupMatch}
											<span class="pdf-dup-pill">
												{dupMatch.confidence === 'exact'
													? isSkipped
														? 'Duplicate — skipped'
														: 'Duplicate — included'
													: 'Possible duplicate'}
											</span>
											<button
												type="button"
												class="pdf-dup-toggle"
												onclick={() => toggleSkipPdfDoc(docIdx)}
												disabled={pdfAdding}
											>
												{isSkipped ? 'Include anyway' : 'Skip duplicate'}
											</button>
										{/if}
										<button
											type="button"
											class="pdf-remove-btn"
											onclick={() => removePdfPreviewDocument(docIdx)}
											aria-label={`Remove ${doc.kind} PDF preview`}
											title="Remove form from preview"
											disabled={pdfAdding}
										>
											<Icon name="trash" size={13} />
										</button>
									</div>

									{#if dupMatch}
										<p class="pdf-dup-reason">{dupMatch.reason}</p>
									{/if}

									{#if !isSkipped}
										{#if doc.confidence_notes.length > 0}
											<ul class="pdf-notes-list">
												{#each doc.confidence_notes as note, noteIdx (`${docIdx}-note-${noteIdx}`)}
													<li>{note}</li>
												{/each}
											</ul>
										{/if}

										<div class="pdf-boxes-grid">
											{#each sortBoxEntries(doc.boxes) as [boxKey, boxValue] (`${docIdx}-${boxKey}`)}
												<div class="pdf-box-field">
													<label
														for={`pdf-doc-${docIdx}-box-${boxKey}`}
														class="pdf-box-label"
													>
														{formatPdfBoxLabel(doc.kind, boxKey)}
													</label>
													<input
														id={`pdf-doc-${docIdx}-box-${boxKey}`}
														type="text"
														class="text-input tabular-nums"
														value={boxValue}
														disabled={pdfAdding}
														oninput={(e) =>
															updatePdfBoxValue(
																docIdx,
																boxKey,
																(e.target as HTMLInputElement).value
															)}
													/>
												</div>
											{/each}
										</div>
									{/if}
								</div>
							{/each}
						</div>

						<div class="pdf-preview-actions">
							<button
								type="button"
								class="btn-import"
								onclick={handleConfirmAddPdfDocuments}
								disabled={pdfAdding || activePdfDocCount === 0}
							>
								{pdfAdding ? 'Adding Documents...' : 'Confirm & Add Documents'}
							</button>
							<button
								type="button"
								class="btn-browse"
								onclick={handleDiscardPdfPreview}
								disabled={pdfAdding}
							>
								Discard Preview
							</button>
						</div>
					{/if}
				</div>
			{/if}
		</div>
			{/if}
		</div>
	{/if}
</section>

{#if pendingPriorUnlockPath}
	<UnlockReturnDialog
		filePath={pendingPriorUnlockPath}
		title="Unlock prior-year return"
		submitLabel="Unlock and import"
		busy={priorUnlockBusy}
		error={priorUnlockError}
		onUnlock={handleUnlockPrior}
		onCancel={handleUnlockPriorCancel}
	/>
{/if}

<style>
	.import-section {
		margin-top: var(--space-1);
		display: flex;
		flex-direction: column;
		gap: var(--space-3-5);
	}

	.import-grid {
		display: flex;
		flex-direction: column;
		gap: var(--space-3-5);
	}

	.import-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-3-5) var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.import-header {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.import-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.import-desc {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.inline-import-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.inline-import-label {
		flex: 0 0 162px;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.path-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		flex: 1 1 260px;
		gap: var(--space-2);
		min-width: 0;
	}

	.text-input {
		flex: 1;
		min-width: 0;
		padding: var(--space-1-5) var(--space-2-5);
		min-height: 32px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-family: var(--font-mono);
	}

	.path-input {
		flex: 1 1 200px;
		max-width: 24rem;
	}

	.text-input:focus {
		border-color: var(--primary);
		outline: none;
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.btn-browse {
		min-height: 32px;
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

	.checkbox-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.btn-import {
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
	}

	@media (max-width: 640px) {
		.inline-import-label {
			flex-basis: 100%;
		}
		.path-input {
			max-width: 100%;
		}
	}

	.btn-import:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-import:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.import-error {
		margin: 0;
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		color: var(--error);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.import-result {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.stats-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.stat-chip {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1) var(--space-2-5);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
	}

	.stat-label {
		color: var(--text-secondary);
	}

	.stat-val {
		font-family: var(--font-mono);
		font-weight: 700;
		color: var(--text-primary);
	}

	.carryover-summary {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		font-size: var(--text-xs);
	}

	.summary-line {
		display: flex;
		justify-content: space-between;
		gap: var(--space-2);
		padding: 2px 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.summary-line:last-child {
		border-bottom: none;
	}

	.summary-key {
		color: var(--text-secondary);
	}

	.summary-val {
		font-family: var(--font-mono);
		font-weight: 600;
		color: var(--text-primary);
	}

	.skipped-note {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.warning-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.warning-item {
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-sm);
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.warning-item.is-highlighted {
		border-left: 4px solid var(--warning);
	}

	.warning-meta {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1-5);
	}

	.warning-kind {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		font-weight: 700;
		color: var(--warning);
	}

	.warning-loc,
	.warning-field {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-secondary);
	}

	.warning-msg {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.4;
	}

	.pdf-status-banner {
		margin: 0;
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		border: 1px solid var(--refund-border, var(--border-default));
		background: var(--refund-bg);
		color: var(--refund);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.pdf-confirm-prompt {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.pdf-candidates {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.pdf-candidate-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.pdf-candidate-header {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.pdf-remove-btn {
		margin-left: auto;
		width: 24px;
		height: 24px;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}

	.pdf-remove-btn:hover:not(:disabled) {
		color: var(--danger);
		border-color: var(--danger-border);
		background: var(--danger-bg);
	}

	.consolidated-toggle-row {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		align-self: flex-start;
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--text-secondary);
		cursor: pointer;
	}

	.pdf-kind-badge {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.pdf-page-badge {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-secondary);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		padding: 2px 6px;
		border-radius: var(--radius-sm);
	}

	.pdf-notes-list {
		margin: 0;
		padding-left: var(--space-4);
		font-size: var(--text-2xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.pdf-boxes-grid {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
		gap: var(--space-2);
	}

	.pdf-box-field {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.pdf-box-label {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.pdf-preview-actions {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
		align-items: stretch;
	}

	.pdf-dup-banner {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		border-radius: var(--radius-sm);
		background: var(--warning-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.4;
	}

	.pdf-candidate-card.is-skipped {
		background: var(--bg-surface-sunken);
		border-color: var(--border-default);
	}

	.pdf-dup-pill {
		display: inline-flex;
		align-items: center;
		padding: 1px 6px;
		border-radius: var(--radius-sm);
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		color: var(--warning);
		font-size: var(--text-2xs);
		font-weight: 600;
	}

	.pdf-dup-toggle {
		padding: 2px 8px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-2xs);
		font-weight: 600;
		cursor: pointer;
	}

	.pdf-dup-reason {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}
</style>
