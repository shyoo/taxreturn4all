<script lang="ts">
	import { appState, errorMessage } from '../../engine/state.svelte';
	import type {
		CapitalLossCarryover,
		CapitalLossHistory,
		CarryoverHistory,
		ImportPriorReturnResult,
		Question,
		TaxDocument
	} from '../../engine/types';
	import { capitalSaleMissingFields } from '../../engine/progress';
	import { summarize1099BDocument } from '../../util/form1099b';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import { isPassphraseRequiredError } from '../../util/crypto';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import ProgressDot from '../ProgressDot.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import UnlockReturnDialog from '../UnlockReturnDialog.svelte';
	import CapitalSaleDialog from './CapitalSaleDialog.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import YesNoGate from './YesNoGate.svelte';
	import {
		absBigInt,
		buildCarryoverFromOrigin,
		computeCapitalSaleNetCents,
		computeCarryoverWorksheetCents,
		maxBigInt
	} from './guidedMoney';

	interface Props {
		questions: Question[];
		disabled?: boolean;
	}

	let { questions, disabled = false }: Props = $props();

	const PRIOR_FACTS = new Set([
		'us.capital_loss.prior.taxable_income',
		'us.capital_loss.prior.schd_l7',
		'us.capital_loss.prior.schd_l15',
		'us.capital_loss.prior.schd_l16',
		'us.capital_loss.prior.schd_l21'
	]);

	const byFact = $derived(new Map(questions.map((q) => [q.fact, q])));
	const specialtyQuestions = $derived(
		questions.filter((q) => !PRIOR_FACTS.has(q.fact))
	);
	const hasSpecialtyValues = $derived(
		specialtyQuestions.some(
			(q) =>
				q.value !== null &&
				q.value !== undefined &&
				q.value !== '' &&
				q.value !== '0' &&
				q.value !== '0.00' &&
				q.value !== false
		)
	);

	const form1099bDocs = $derived(
		appState.progressDocuments.filter((d) => d.kind.toLowerCase() === '1099-b')
	);
	const unverified1099bDocs = $derived(
		form1099bDocs.filter((d) => {
			const summary = summarize1099BDocument(d.data);
			return (
				summary.hasNoncoveredOrMissingBasisLine &&
				(d.data.records_complete !== 'true' || d.data.wash_sale_reviewed !== 'true')
			);
		})
	);
	const capitalSaleDocs = $derived(
		appState.progressDocuments.filter((d) => d.kind.toLowerCase() === 'capital-sale')
	);
	const hasCaJurisdiction = $derived(
		appState.summary.jurisdictions.some((j) => j.id.toLowerCase() === 'ca')
	);
	const filingStatus = $derived.by(() => {
		const q = appState.progressFederalPage?.questions.find((item) => item.fact === 'us.filing_status');
		return typeof q?.value === 'string' ? q.value : '';
	});
	const annualLossLimitCents = $derived(filingStatus === 'mfs' ? 150_000n : 300_000n);
	const annualLossLimitLabel = $derived(filingStatus === 'mfs' ? '$1,500' : '$3,000');

	// Live engine Schedule D / carryover numbers
	let liveSchd = $state({
		enteringSt: '0.00',
		enteringLt: '0.00',
		netSt: '0.00',
		netLt: '0.00',
		combined: '0.00',
		allowedLoss: '0.00',
		f1040L7a: '0.00',
		nextSt: '0.00',
		nextLt: '0.00'
	});

	$effect(() => {
		void appState.deltaCounter;
		let cancelled = false;
		const ids = [
			'us.schd.ws.carryover.l8',
			'us.schd.ws.carryover.l13',
			'us.schd.l7',
			'us.schd.l15',
			'us.schd.l16',
			'us.schd.l21',
			'us.f1040.l7a',
			'us.schd.ws.next_carryover.l8',
			'us.schd.ws.next_carryover.l13'
		] as const;
		void Promise.all(
			ids.map(async (id) => {
				try {
					const res = await appState.engine.explain({ id });
					return res.value ?? '0.00';
				} catch {
					return '0.00';
				}
			})
		).then((vals) => {
			if (cancelled) return;
			liveSchd = {
				enteringSt: vals[0],
				enteringLt: vals[1],
				netSt: vals[2],
				netLt: vals[3],
				combined: vals[4],
				allowedLoss: vals[5],
				f1040L7a: vals[6],
				nextSt: vals[7],
				nextLt: vals[8]
			};
		});
		return () => {
			cancelled = true;
		};
	});

	// --- Section 2: Crypto & Non-1099-B Sales ---
	// docs/UI_GUIDELINES.md Rule 4b: adding or editing a sale opens CapitalSaleDialog (a modal);
	// the page itself only lists the saved sales, so nothing expands inline mid-page.
	type SaleDialogFocusField = 'proceeds' | 'basis' | 'verification' | null;
	type SaleDialogState = {
		mode: 'add' | 'edit';
		docId: string | null;
		initial: Record<string, string>;
		highlightIssues?: boolean;
		focusField?: SaleDialogFocusField;
	};
	let saleDialog = $state<SaleDialogState | null>(null);
	let saleDialogError = $state('');
	let saleBusy = $state(false);
	let saleError = $state('');
	let has1099Da = $state<boolean | null>(null);

	const digitalAssetsGate = $derived.by<boolean | null>(() => {
		if (capitalSaleDocs.some((d) => d.data.digital_asset === 'true')) return true;
		return appState.carryoverHistory?.digital_assets_answer ?? null;
	});

	function saleLabel(doc: TaxDocument, idx: number): string {
		const desc = (doc.data.description ?? '').trim();
		if (desc) return desc;
		return doc.data.digital_asset === 'true' ? `Crypto sale ${idx + 1}` : `Sale ${idx + 1}`;
	}

	function saleBox(data: Record<string, string>): string {
		const long = data.term === 'long';
		const box = data.digital_asset === 'true' ? (long ? 'L' : 'I') : long ? 'F' : 'C';
		return `${long ? 'Long-term' : 'Short-term'} · Form 8949 ${long ? 'Part II' : 'Part I'}, Box ${box}`;
	}

	async function handleDigitalAssetsAnswer(answer: boolean) {
		const next: CarryoverHistory = {
			capital_loss: appState.carryoverHistory?.capital_loss ?? null,
			charitable: appState.carryoverHistory?.charitable ?? [],
			digital_assets_answer: answer
		};
		await appState.saveCarryoverHistory(next);
	}

	function openAddSaleDialog(isDigital: boolean) {
		if (saleBusy || disabled) return;
		saleError = '';
		saleDialogError = '';
		saleDialog = {
			mode: 'add',
			docId: null,
			initial: {
				description: '',
				exchange: '',
				asset_class: isDigital ? 'crypto' : 'other',
				digital_asset: isDigital ? 'true' : 'false',
				term: 'short',
				date_acquired: '',
				date_sold: '',
				proceeds: '',
				basis: '',
				selling_expenses: '',
				records_complete: 'false',
				wash_sale_reviewed: 'false'
			}
		};
	}

	function openEditSaleDialog(doc: TaxDocument, focusField: SaleDialogFocusField = null) {
		if (saleBusy || disabled) return;
		saleError = '';
		saleDialogError = '';
		const issues = capitalSaleMissingFields(doc.data);
		const resolvedFocus: SaleDialogFocusField =
			focusField ??
			(issues.missingProceeds
				? 'proceeds'
				: issues.missingBasis
					? 'basis'
					: issues.missingRecords || issues.missingWash
						? 'verification'
						: null);
		saleDialog = {
			mode: 'edit',
			docId: doc.id,
			initial: { ...doc.data },
			highlightIssues: issues.reasons.length > 0,
			focusField: resolvedFocus
		};
	}

	$effect(() => {
		const target = appState.focusCapitalSaleTarget;
		if (!target) return;
		const doc = capitalSaleDocs.find((d) => d.id === target.docId);
		if (!doc) return;
		appState.focusCapitalSaleTarget = null;
		openEditSaleDialog(doc, target.field);
	});

	function closeSaleDialog() {
		if (saleBusy) return;
		saleDialog = null;
		saleDialogError = '';
	}

	async function handleSaveSale(data: Record<string, string>) {
		const dialog = saleDialog;
		if (!dialog || saleBusy || disabled) return;
		saleBusy = true;
		saleDialogError = '';
		try {
			const isDigital = data.digital_asset === 'true';
			if (dialog.mode === 'add') {
				await appState.addDocument({ kind: 'capital-sale', owner: 'taxpayer', data });
			} else {
				const existing = appState.progressDocuments.find((d) => d.id === dialog.docId);
				if (!existing) throw new Error('This sale no longer exists. Close the dialog and try again.');
				const desc = (data.description ?? '').trim();
				const label = isDigital ? 'Crypto Sale' : 'Capital Sale';
				await appState.updateDocument({
					...existing,
					title: desc ? `${label}: ${desc}` : label,
					data
				});
			}
			if (isDigital && digitalAssetsGate !== true) {
				await handleDigitalAssetsAnswer(true);
			}
			saleDialog = null;
		} catch (err) {
			saleDialogError = errorMessage(err);
		} finally {
			saleBusy = false;
		}
	}

	async function handleRemoveSale(docId: string) {
		if (saleBusy || disabled) return;
		saleBusy = true;
		saleError = '';
		saleDialogError = '';
		try {
			await appState.removeDocument({ doc_id: docId });
			if (saleDialog?.docId === docId) saleDialog = null;
		} catch (err) {
			if (saleDialog) saleDialogError = errorMessage(err);
			else saleError = errorMessage(err);
		} finally {
			saleBusy = false;
		}
	}

	// --- Section 3: Capital Loss Carryover Wizard & Multi-Year Ledger ---
	function priorFactMoneyStr(fact: string): string {
		const raw = byFact.get(fact)?.value;
		return typeof raw === 'string' ? raw : '';
	}

	const hasActivePriorFacts = $derived(
		moneyToCents(priorFactMoneyStr('us.capital_loss.prior.schd_l7')) !== 0n ||
			moneyToCents(priorFactMoneyStr('us.capital_loss.prior.schd_l15')) !== 0n ||
			moneyToCents(priorFactMoneyStr('us.capital_loss.prior.schd_l21')) !== 0n
	);

	let carryoverGateOverride = $state<boolean | null>(null);
	const hasCarryoverGate = $derived<boolean | null>(
		carryoverGateOverride !== null
			? carryoverGateOverride
			: hasActivePriorFacts || Boolean(appState.carryoverHistory?.capital_loss)
				? true
				: null
	);

	let carryoverEntryMode = $state<'origin' | 'return_lines'>('origin');
	let priorImportPath = $state('');
	let priorImportBusy = $state(false);
	let priorImportError = $state('');
	let priorImportNotice = $state('');
	let priorImportWarnings = $state<string[]>([]);
	let priorImportIsWarning = $state(false);
	let pendingPriorUnlockPath = $state<string | null>(null);
	let priorUnlockBusy = $state(false);
	let priorUnlockError = $state('');

	// Origin & History Assistant local form state
	let originYear = $state(appState.taxYear - 1);
	let origLtLoss = $state('');
	let origStLoss = $state('');
	let priorUsedTotal = $state('3000.00');
	let priorYearDeduction = $state('3000.00');
	let priorTiPositive = $state<boolean>(true);
	let priorTiAmount = $state('50000.00');
	let carryoverNotes = $state('');
	let originInitialized = false;

	// Return Lines local form state (always positive magnitude + Gain/Loss selector!)
	let rlTaxableIncome = $state('');
	let rlL7Sign = $state<'loss' | 'gain'>('loss');
	let rlL7Amount = $state('');
	let rlL15Sign = $state<'loss' | 'gain'>('loss');
	let rlL15Amount = $state('');
	let rlL21Amount = $state('');
	let rlSyncedSignature = '';

	let carryoverSaving = $state(false);
	let carryoverSavedNotice = $state('');
	let carryoverSaveError = $state('');

	function syncOriginFromHistory(hist: CapitalLossHistory, taxableIncome?: string | null) {
		originYear = hist.origin_year ?? appState.taxYear - 1;
		origLtLoss = moneyToCents(hist.original_long_term_loss) > 0n ? hist.original_long_term_loss : '';
		origStLoss = moneyToCents(hist.original_short_term_loss) > 0n ? hist.original_short_term_loss : '';
		const totalDed = hist.prior_years.reduce(
			(sum, row) => sum + moneyToCents(row.deducted_against_ordinary_income),
			0n
		);
		priorUsedTotal = centsToMoney(totalDed);
		const lastRow = hist.prior_years[hist.prior_years.length - 1];
		priorYearDeduction = lastRow
			? lastRow.deducted_against_ordinary_income
			: centsToMoney(annualLossLimitCents);
		carryoverNotes = hist.notes ?? '';
		if (taxableIncome !== null && taxableIncome !== undefined && taxableIncome !== '') {
			const tiCents = moneyToCents(taxableIncome);
			priorTiPositive = tiCents > 0n;
			priorTiAmount = centsToMoney(absBigInt(tiCents));
		}
	}

	function syncReturnLinesFromCapitalLoss(cap: CapitalLossCarryover) {
		rlTaxableIncome = cap.taxable_income;
		const l7c = moneyToCents(cap.schd_l7);
		rlL7Sign = l7c > 0n ? 'gain' : 'loss';
		rlL7Amount = l7c !== 0n ? centsToMoney(absBigInt(l7c)) : '';
		const l15c = moneyToCents(cap.schd_l15);
		rlL15Sign = l15c > 0n ? 'gain' : 'loss';
		rlL15Amount = l15c !== 0n ? centsToMoney(absBigInt(l15c)) : '';
		const l21c = moneyToCents(cap.schd_l21);
		rlL21Amount = l21c !== 0n ? centsToMoney(absBigInt(l21c)) : '';
		rlSyncedSignature = `${cap.taxable_income}|${cap.schd_l7}|${cap.schd_l15}|${cap.schd_l21}`;
	}

	// Sync initial Origin Assistant values from persisted carryoverHistory or existing facts
	$effect(() => {
		const hist = appState.carryoverHistory?.capital_loss;
		if (!originInitialized && hist) {
			originInitialized = true;
			syncOriginFromHistory(hist);
		}
	});

	// Sync Return Lines inputs from graph facts when facts change externally (e.g., prior-year import)
	$effect(() => {
		const ti = priorFactMoneyStr('us.capital_loss.prior.taxable_income');
		const l7 = priorFactMoneyStr('us.capital_loss.prior.schd_l7');
		const l15 = priorFactMoneyStr('us.capital_loss.prior.schd_l15');
		const l21 = priorFactMoneyStr('us.capital_loss.prior.schd_l21');
		const sig = `${ti}|${l7}|${l15}|${l21}`;
		if (sig === rlSyncedSignature) return;
		rlSyncedSignature = sig;
		if (ti) rlTaxableIncome = ti;
		const l7c = moneyToCents(l7);
		rlL7Sign = l7c > 0n ? 'gain' : 'loss';
		rlL7Amount = l7c !== 0n ? centsToMoney(absBigInt(l7c)) : '';
		const l15c = moneyToCents(l15);
		rlL15Sign = l15c > 0n ? 'gain' : 'loss';
		rlL15Amount = l15c !== 0n ? centsToMoney(absBigInt(l15c)) : '';
		const l21c = moneyToCents(l21);
		rlL21Amount = l21c !== 0n ? centsToMoney(absBigInt(l21c)) : '';
	});

	const originPreview = $derived(
		buildCarryoverFromOrigin({
			currentTaxYear: appState.taxYear,
			originYear,
			originalShortTermCents: absBigInt(moneyToCents(origStLoss)),
			originalLongTermCents: absBigInt(moneyToCents(origLtLoss)),
			priorUsedTotalCents: absBigInt(moneyToCents(priorUsedTotal)),
			priorYearDeductionCents:
				absBigInt(moneyToCents(priorYearDeduction)) || annualLossLimitCents,
			priorTaxableIncomeCents: maxBigInt(
				10_000n,
				absBigInt(moneyToCents(priorTiAmount)) || 500_000n
			),
			notes: carryoverNotes
		})
	);

	const returnLinesPreview = $derived.by(() => {
		const ti = moneyToCents(rlTaxableIncome);
		const l7Mag = absBigInt(moneyToCents(rlL7Amount));
		const l7 = rlL7Sign === 'loss' ? -l7Mag : l7Mag;
		const l15Mag = absBigInt(moneyToCents(rlL15Amount));
		const l15 = rlL15Sign === 'loss' ? -l15Mag : l15Mag;
		const l21 = -absBigInt(moneyToCents(rlL21Amount));
		return {
			ti,
			l7,
			l15,
			l16: l7 + l15,
			l21,
			ws: computeCarryoverWorksheetCents({
				taxableIncomeCents: ti,
				schdL7Cents: l7,
				schdL15Cents: l15,
				schdL21Cents: l21
			})
		};
	});

	async function browsePriorFile() {
		if (appState.isMock) return;
		priorImportError = '';
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Prior return (.t4a or .pdf)', extensions: ['t4a', 'pdf'] }]
			});
			if (typeof selected === 'string' && selected) {
				priorImportPath = selected;
			}
		} catch (err) {
			priorImportError = errorMessage(err);
		}
	}

	async function applyPriorImportResult(res: ImportPriorReturnResult) {
		const st = res.capital_loss?.short_term_carryover ?? '0.00';
		const lt = res.capital_loss?.long_term_carryover ?? '0.00';
		const warnings = (res.warnings ?? []).map((w) => w.message).filter(Boolean);
		const hasCarryover = moneyToCents(st) > 0n || moneyToCents(lt) > 0n;
		priorImportWarnings = warnings;
		priorImportIsWarning = warnings.length > 0 || !hasCarryover;
		priorImportNotice = hasCarryover
			? `Imported ${res.prior_tax_year} return: ${formatMoney(st)} short-term and ${formatMoney(lt)} long-term carryover loaded.`
			: `Imported ${res.prior_tax_year} return, but no capital loss carryover was detected ($0.00 short-term, $0.00 long-term). Review the extracted lines below if you expected a carryover.`;
		if (res.carryover_history?.capital_loss) {
			originInitialized = true;
			syncOriginFromHistory(
				res.carryover_history.capital_loss,
				res.capital_loss?.taxable_income ?? null
			);
		} else {
			originInitialized = false;
		}
		if (res.capital_loss) {
			syncReturnLinesFromCapitalLoss(res.capital_loss);
		}
		const needsReturnLines =
			!hasCarryover ||
			warnings.length > 0 ||
			Boolean(
				res.capital_loss &&
					(moneyToCents(res.capital_loss.taxable_income) <= 0n ||
						moneyToCents(res.capital_loss.schd_l7) > 0n ||
						moneyToCents(res.capital_loss.schd_l15) > 0n)
			);
		if (needsReturnLines) {
			carryoverEntryMode = 'return_lines';
		}
		carryoverGateOverride = true;
	}

	async function handleImportPrior() {
		const path = priorImportPath.trim();
		if (!path) return;
		priorImportBusy = true;
		priorImportError = '';
		priorImportNotice = '';
		priorImportWarnings = [];
		priorImportIsWarning = false;
		try {
			const res = await appState.importPriorReturn({ path });
			await applyPriorImportResult(res);
		} catch (err) {
			if (isPassphraseRequiredError(err)) {
				pendingPriorUnlockPath = path;
				priorUnlockError = '';
			} else {
				priorImportError = errorMessage(err);
			}
		} finally {
			priorImportBusy = false;
		}
	}

	async function handleUnlockPrior(passphrase: string) {
		if (!pendingPriorUnlockPath) return;
		priorUnlockBusy = true;
		priorUnlockError = '';
		priorImportWarnings = [];
		priorImportIsWarning = false;
		try {
			const res = await appState.importPriorReturn({
				path: pendingPriorUnlockPath,
				passphrase
			});
			pendingPriorUnlockPath = null;
			await applyPriorImportResult(res);
		} catch (err) {
			priorUnlockError = errorMessage(err);
		} finally {
			priorUnlockBusy = false;
		}
	}

	async function handleApplyOriginAssistant() {
		if (carryoverSaving || disabled) return;
		carryoverSaveError = '';
		carryoverSavedNotice = '';
		const totalOrig = absBigInt(moneyToCents(origStLoss)) + absBigInt(moneyToCents(origLtLoss));
		if (totalOrig <= 0n) {
			carryoverSaveError = 'Enter your original short-term or long-term loss amount first.';
			return;
		}
		if (!priorTiPositive) {
			carryoverEntryMode = 'return_lines';
			carryoverSaveError =
				'For a zero or negative prior-year taxable income year, enter your exact prior-year return lines below so the IRS worksheet computes the extra preserved carryover accurately.';
			return;
		}
		carryoverSaving = true;
		try {
			const built = originPreview;
			await appState.setFacts(built.priorFacts);
			const nextHistory: CarryoverHistory = {
				capital_loss: built.history,
				charitable: appState.carryoverHistory?.charitable ?? [],
				digital_assets_answer: appState.carryoverHistory?.digital_assets_answer ?? null
			};
			await appState.saveCarryoverHistory(nextHistory);
			carryoverSavedNotice = `Saved ${formatMoney(centsToMoney(built.remainingShortTermCents))} short-term and ${formatMoney(centsToMoney(built.remainingLongTermCents))} long-term carryover into ${appState.taxYear}, plus your multi-year history in .t4a.`;
		} catch (err) {
			carryoverSaveError = errorMessage(err);
		} finally {
			carryoverSaving = false;
		}
	}

	async function handleApplyReturnLines() {
		if (carryoverSaving || disabled) return;
		carryoverSaveError = '';
		carryoverSavedNotice = '';
		const { ti, l7, l15, l16, l21, ws } = returnLinesPreview;
		if (l21 < 0n && (l16 >= 0n || absBigInt(l21) > absBigInt(l16))) {
			carryoverSaveError =
				'Prior-year Schedule D Line 21 loss deduction cannot exceed your combined net capital loss (Lines 7 + 15).';
			return;
		}
		carryoverSaving = true;
		try {
			await appState.setFacts([
				['us.capital_loss.prior.taxable_income', centsToMoney(ti)],
				['us.capital_loss.prior.schd_l7', centsToMoney(l7)],
				['us.capital_loss.prior.schd_l15', centsToMoney(l15)],
				['us.capital_loss.prior.schd_l16', centsToMoney(l16)],
				['us.capital_loss.prior.schd_l21', centsToMoney(l21)]
			]);
			const priorYear = appState.taxYear - 1;
			const existingCap = appState.carryoverHistory?.capital_loss;
			const nextCap: CapitalLossHistory = {
				origin_year: existingCap?.origin_year ?? priorYear,
				original_short_term_loss:
					existingCap && moneyToCents(existingCap.original_short_term_loss) > 0n
						? existingCap.original_short_term_loss
						: centsToMoney(maxBigInt(0n, -l7)),
				original_long_term_loss:
					existingCap && moneyToCents(existingCap.original_long_term_loss) > 0n
						? existingCap.original_long_term_loss
						: centsToMoney(maxBigInt(0n, -l15)),
				notes: carryoverNotes.trim() || existingCap?.notes || null,
				prior_years: [
					...(existingCap?.prior_years.filter((r) => r.tax_year !== priorYear) ?? []),
					{
						tax_year: priorYear,
						opening_short_term: '0.00',
						opening_long_term: '0.00',
						current_year_net_gain_or_loss: centsToMoney(l16),
						deducted_against_ordinary_income: centsToMoney(absBigInt(l21)),
						ending_short_term: centsToMoney(ws.shortTermCarryoverCents),
						ending_long_term: centsToMoney(ws.longTermCarryoverCents),
						source: 'manual'
					}
				].sort((a, b) => a.tax_year - b.tax_year)
			};
			await appState.saveCarryoverHistory({
				capital_loss: nextCap,
				charitable: appState.carryoverHistory?.charitable ?? [],
				digital_assets_answer: appState.carryoverHistory?.digital_assets_answer ?? null
			});
			carryoverSavedNotice = `Applied ${priorYear} Schedule D lines: ${formatMoney(centsToMoney(ws.shortTermCarryoverCents))} short-term and ${formatMoney(centsToMoney(ws.longTermCarryoverCents))} long-term carryover.`;
		} catch (err) {
			carryoverSaveError = errorMessage(err);
		} finally {
			carryoverSaving = false;
		}
	}

	async function handleClearCarryover() {
		if (carryoverSaving || disabled) return;
		carryoverSaving = true;
		carryoverSaveError = '';
		carryoverSavedNotice = '';
		try {
			await appState.setFacts([
				['us.capital_loss.prior.taxable_income', null],
				['us.capital_loss.prior.schd_l7', null],
				['us.capital_loss.prior.schd_l15', null],
				['us.capital_loss.prior.schd_l16', null],
				['us.capital_loss.prior.schd_l21', null]
			]);
			await appState.saveCarryoverHistory({
				capital_loss: null,
				charitable: appState.carryoverHistory?.charitable ?? [],
				digital_assets_answer: appState.carryoverHistory?.digital_assets_answer ?? null
			});
			origLtLoss = '';
			origStLoss = '';
			carryoverNotes = '';
			carryoverGateOverride = false;
		} catch (err) {
			carryoverSaveError = errorMessage(err);
		} finally {
			carryoverSaving = false;
		}
	}

	const timelineHistory = $derived(appState.carryoverHistory?.capital_loss ?? null);
	const showLiveOverview = $derived(
		form1099bDocs.length > 0 ||
			capitalSaleDocs.length > 0 ||
			hasActivePriorFacts ||
			moneyToCents(liveSchd.combined) !== 0n ||
			moneyToCents(liveSchd.enteringSt) > 0n ||
			moneyToCents(liveSchd.enteringLt) > 0n
	);
	const totalEnteringCarryoverCents = $derived(
		moneyToCents(liveSchd.enteringSt) + moneyToCents(liveSchd.enteringLt)
	);
	const totalNextCarryoverCents = $derived(
		moneyToCents(liveSchd.nextSt) + moneyToCents(liveSchd.nextLt)
	);
	const currentYearNetBeforeCarryoverCents = $derived(
		moneyToCents(liveSchd.combined) + totalEnteringCarryoverCents
	);
</script>

<div class="guided-surface" data-testid="investments-guided-topic">
	{#if showLiveOverview}
		<LiveCalcStrip
			ariaLabel="Live Schedule D & Capital Loss Carryover Summary"
			items={[
				{
					label: `Carryover Into ${appState.taxYear}`,
					value: formatMoney(centsToMoney(totalEnteringCarryoverCents)),
					hint:
						totalEnteringCarryoverCents > 0n
							? `ST ${formatMoney(liveSchd.enteringSt)} · LT ${formatMoney(liveSchd.enteringLt)}`
							: 'None'
				},
				{
					label: `${appState.taxYear} Net Gain / (Loss)`,
					value: formatMoney(centsToMoney(currentYearNetBeforeCarryoverCents)),
					hint: 'Current-year sales before carryover'
				},
				{
					label: 'Form 1040 Line 7a',
					value: formatMoney(liveSchd.f1040L7a),
					hint: `Max loss deduction ${annualLossLimitLabel}/yr`,
					tone: 'primary'
				},
				{
					label: `Carryover to ${appState.taxYear + 1}`,
					value: formatMoney(centsToMoney(totalNextCarryoverCents)),
					hint:
						totalNextCarryoverCents > 0n
							? `ST ${formatMoney(liveSchd.nextSt)} · LT ${formatMoney(liveSchd.nextLt)}`
							: 'Fully used',
					tone: totalNextCarryoverCents > 0n ? 'positive' : 'default'
				}
			]}
		/>
	{/if}

	<!-- SECTION 1: Form 1099-B Brokerage Statements -->
	<section class="guided-section" aria-labelledby="inv-1099b-heading">
		<div class="section-head-row">
			<div>
				<h4 id="inv-1099b-heading" class="section-kicker">1. Stock, ETF &amp; Mutual Fund Sales (Form 1099-B)</h4>
				<p class="section-copy">
					If your brokerage (Fidelity, Schwab, Vanguard, Robinhood, etc.) sent you a Form 1099-B, enter or import it in Tax Documents.
					{#if form1099bDocs.length > 0}
						<strong>{form1099bDocs.length} Form 1099-B {form1099bDocs.length === 1 ? 'statement' : 'statements'}</strong> currently entered.
					{/if}
				</p>
				{#if unverified1099bDocs.length > 0}
					<p class="section-copy unverified-1099b-note" role="note">
						<strong>{unverified1099bDocs.length} noncovered Form 1099-B {unverified1099bDocs.length === 1 ? 'statement awaits' : 'statements await'} lot verification</strong> — its gain/loss is excluded from the summary above until you confirm basis &amp; wash-sale review.
					</p>
				{/if}
			</div>
			<div class="inline-actions">
				{#each form1099bDocs as doc, idx (doc.id)}
					<button
						type="button"
						class="btn btn-secondary btn-sm"
						onclick={() => appState.openDocumentTarget('1099-b', idx, null)}
					>
						{doc.title || `1099-B #${idx + 1}`}
					</button>
				{/each}
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					onclick={() => appState.openDocumentImport('1099-b')}
				>
					<Icon name="sparkles" size={14} />
					<span>Import 1099-B CSV / PDF</span>
				</button>
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					onclick={() => appState.openDocumentsSection('income')}
				>
					<Icon name="document" size={14} />
					<span>Add 1099-B Manually</span>
				</button>
			</div>
		</div>
	</section>

	<!-- SECTION 2: Crypto, Digital Assets & Non-1099-B Sales -->
	<section class="guided-section" aria-labelledby="inv-crypto-heading">
		<h4 id="inv-crypto-heading" class="section-kicker">2. Cryptocurrency, Digital Assets &amp; Other Non-1099-B Sales</h4>

		<YesNoGate
			id="digital-assets"
			question={`Did you sell, exchange, spend, or receive cryptocurrency or other digital assets in ${appState.taxYear}?`}
			help="Form 1040 requires everyone to answer Yes or No. Choose Yes if you sold crypto for cash, swapped one coin for another, paid with crypto, or earned staking/mining rewards. Choose No if you only bought with USD and held, or moved coins between your own wallets."
			value={digitalAssetsGate}
			yesLabel="Yes — I sold, swapped, or earned crypto"
			noLabel="No — no taxable crypto activity"
			{disabled}
			onchange={handleDigitalAssetsAnswer}
		/>

		<GuidedExample
			title="How to enter a crypto gain (example: earned $435.13)"
			defaultOpen={digitalAssetsGate === true && capitalSaleDocs.length === 0}
		>
			<p>
				<strong>IRS Form 8949 requires both Proceeds and Cost Basis</strong> — you cannot enter only the net profit.
				For example, if you bought Ethereum for <strong>$1,000.00</strong> (Cost Basis) and sold it for
				<strong>$1,435.13</strong> (Proceeds), enter <strong>Proceeds = $1,435.13</strong> and
				<strong>Cost Basis = $1,000.00</strong>. The app computes your exact <strong>$435.13</strong> gain
				(and automatically offsets it against any capital loss carryover).
			</p>
			<p>
				<strong>Holding period:</strong> Held 1 year or less = <strong>Short-term</strong> (Form 8949 Part I, Box I).
				Held more than 1 year = <strong>Long-term</strong> (Form 8949 Part II, Box L).
			</p>
			<p>
				<strong>Staking, mining, or airdrops?</strong> Rewards received as income are reported as ordinary income on
				Schedule 1 Line 8v rather than as a capital sale.
				<button
					type="button"
					class="inline-link-btn"
					onclick={() =>
						appState.openGuidedTopic('income', 'other_income', appState.isMock ? 'income' : 'federal')}
				>
					Go to Other Income →
				</button>
			</p>
		</GuidedExample>

		{#if digitalAssetsGate === true || capitalSaleDocs.length > 0}
			<YesNoGate
				id="crypto-1099da"
				question="Did a crypto broker send you an official IRS Form 1099-DA for these sales?"
				help="Many exchanges provide a CSV or gain/loss summary instead of an IRS Form 1099-DA. If you only have an exchange summary or self-custody records, choose No and enter your sales right below."
				value={has1099Da}
				yesLabel="Yes, I received Form 1099-DA"
				noLabel="No — self-reported / exchange summary"
				{disabled}
				onchange={(val) => (has1099Da = val)}
			/>

			{#if has1099Da === true}
				<p class="guided-callout callout-info" role="note">
					<Icon name="info" size={14} />
					<span>
						<strong>Form 1099-DA note (irs.i8949.2025 pp. 1, 3–4):</strong> Dedicated Form 1099-DA broker-reported
						boxes (Form 8949 Boxes G/H/J/K) are not yet modeled as a standalone document importer in TY2025.
						For transactions where basis was not reported to the IRS, keep your Form 1099-DA statement for review
						or enter substantiated lots below and verify the Form 8949 category checkbox before filing.
					</span>
				</p>
			{/if}

			{#if saleError}
				<p class="guided-callout callout-error" role="alert">{saleError}</p>
			{/if}

			{#if capitalSaleDocs.length > 0}
				<ul class="sale-list" aria-label="Crypto and non-1099-B sales">
					{#each capitalSaleDocs as doc, idx (doc.id)}
						{@const netCents = computeCapitalSaleNetCents(doc.data)}
						{@const saleIssues = capitalSaleMissingFields(doc.data)}
						{@const hasSaleIssue = saleIssues.reasons.length > 0}
						<li
							class="sale-row"
							class:has-attention={hasSaleIssue}
							data-testid="capital-sale-row"
						>
							<div class="sale-row-info">
								<span class="sale-row-title-row">
									{#if hasSaleIssue}
										<ProgressDot status="attention" />
									{/if}
									<span class="sale-row-title">{saleLabel(doc, idx)}</span>
								</span>
								<span class="sale-row-meta">
									{saleBox(doc.data)}
									{#if hasSaleIssue}
										· <span class="sale-row-warn">{saleIssues.reasons.join(' · ')}</span>
									{/if}
								</span>
							</div>
							<strong
								class="sale-net-val tabular-nums"
								class:val-gain={netCents > 0n}
								class:val-loss={netCents < 0n}
							>
								{formatMoney(centsToMoney(netCents))}
							</strong>
							<div class="sale-row-actions">
								<button
									type="button"
									class="btn btn-secondary btn-sm"
									aria-label={`Edit ${saleLabel(doc, idx)}`}
									disabled={saleBusy || disabled}
									onclick={() => openEditSaleDialog(doc)}
								>
									<Icon name="edit" size={14} />
									<span>Edit</span>
								</button>
								<button
									type="button"
									class="btn-danger-ghost btn-icon"
									aria-label={`Remove ${saleLabel(doc, idx)}`}
									title="Remove sale"
									disabled={saleBusy || disabled}
									onclick={() => handleRemoveSale(doc.id)}
								>
									<Icon name="trash" size={14} />
								</button>
							</div>
						</li>
					{/each}
				</ul>
			{/if}

			<div class="inline-actions">
				<button
					type="button"
					class="btn btn-primary btn-sm"
					aria-haspopup="dialog"
					disabled={saleBusy || disabled}
					onclick={() => openAddSaleDialog(true)}
				>
					<Icon name="plus" size={14} />
					<span>{capitalSaleDocs.length > 0 ? 'Add another crypto sale' : 'Add crypto sale'}</span>
				</button>
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					aria-haspopup="dialog"
					disabled={saleBusy || disabled}
					onclick={() => openAddSaleDialog(false)}
				>
					<Icon name="plus" size={14} />
					<span>Add other non-1099-B sale</span>
				</button>
			</div>
		{:else if digitalAssetsGate === false}
			<div class="inline-actions">
				<button
					type="button"
					class="btn btn-secondary btn-sm"
					disabled={saleBusy || disabled}
					aria-haspopup="dialog"
					onclick={() => openAddSaleDialog(false)}
				>
					<Icon name="plus" size={14} />
					<span>Add a non-crypto capital sale not on 1099-B</span>
				</button>
			</div>
		{/if}
	</section>

	<!-- SECTION 3: Capital Loss Carryover & Persistent Multi-Year History -->
	<section class="guided-section" aria-labelledby="inv-carryover-heading">
		<h4 id="inv-carryover-heading" class="section-kicker">3. Prior-Year Capital Loss Carryover &amp; Multi-Year History</h4>

		<YesNoGate
			id="capital-loss-carryover"
			question={`Do you have unused stock or crypto capital losses carried forward from ${appState.taxYear - 1} or earlier?`}
			help={`The IRS lets you deduct up to ${annualLossLimitLabel}/year of net capital losses against ordinary income. Any remaining loss carries forward to future years until completely used (IRS Schedule D Instructions, p. 10).`}
			value={hasCarryoverGate}
			yesLabel="Yes — I have a capital loss carryover"
			noLabel="No prior capital loss carryover"
			{disabled}
			onchange={(val) => {
				carryoverGateOverride = val;
				if (!val && hasActivePriorFacts) {
					void handleClearCarryover();
				}
			}}
		/>

		{#if hasCarryoverGate === true}
			<GuidedExample
				title="Example: $12,000 long-term loss from 2024 carried over at $3,000/yr"
				defaultOpen={!hasActivePriorFacts}
			>
				<p>
					Suppose you realized a <strong>$12,000</strong> long-term stock loss in <strong>2024</strong> and
					deducted <strong>$3,000</strong> on your 2024 return, leaving <strong>$9,000</strong> to
					carry into <strong>2025</strong>.
				</p>
				<p>
					In <strong>2025</strong>, if you also earned a <strong>$435.13</strong> crypto gain, the $9,000
					carryover first offsets the $435.13 gain tax-free, then deducts up to <strong>$3,000</strong>
					against your wages, and automatically carries the remaining balance forward into <strong>2026</strong>.
					Saving your return stores this complete timeline inside your <code>.t4a</code> file so next year's
					import keeps all context intact.
				</p>
			</GuidedExample>

			<!-- Single-line compact prior-year import row -->
			<div class="prior-import-bar">
				<span class="field-label">Quickest option — Import prior-year <code>.t4a</code> or Form 1040 / Schedule D PDF:</span>
				<div class="compact-row">
					<input
						type="text"
						class="guided-input size-path"
						aria-label="Prior-year return file path"
						placeholder="Select prior-year .t4a or PDF return..."
						bind:value={priorImportPath}
						disabled={priorImportBusy || disabled}
					/>
					{#if !appState.isMock}
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							disabled={priorImportBusy || disabled}
							onclick={browsePriorFile}
						>
							<Icon name="folder" size={14} />
							<span>Browse…</span>
						</button>
					{/if}
					<button
						type="button"
						class="btn btn-primary btn-sm"
						disabled={!priorImportPath.trim() || priorImportBusy || disabled}
						onclick={handleImportPrior}
					>
						<span>{priorImportBusy ? 'Importing…' : 'Import Carryover'}</span>
					</button>
				</div>
				{#if priorImportNotice}
					<p
						class="guided-callout"
						class:callout-success={!priorImportIsWarning}
						class:callout-warning={priorImportIsWarning}
						role="status"
					>
						{priorImportNotice}
					</p>
				{/if}
				{#if priorImportWarnings.length > 0}
					<div class="guided-callout callout-warning warning-list" role="alert">
						{#each priorImportWarnings as warning (warning)}
							<p class="warning-item">{warning}</p>
						{/each}
					</div>
				{/if}
				{#if priorImportError}
					<p class="guided-callout callout-error" role="alert">{priorImportError}</p>
				{/if}
			</div>

			<!-- Flat underline mode tabs -->
			<div class="underline-tablist" role="tablist" aria-label="Carryover entry method">
				<button
					type="button"
					role="tab"
					class="underline-tab"
					class:active={carryoverEntryMode === 'origin'}
					aria-selected={carryoverEntryMode === 'origin'}
					onclick={() => (carryoverEntryMode = 'origin')}
				>
					Guided Origin &amp; History
				</button>
				<button
					type="button"
					role="tab"
					class="underline-tab"
					class:active={carryoverEntryMode === 'return_lines'}
					aria-selected={carryoverEntryMode === 'return_lines'}
					onclick={() => (carryoverEntryMode = 'return_lines')}
				>
					From {appState.taxYear - 1} Tax Return Lines
				</button>
			</div>

			{#if carryoverEntryMode === 'origin'}
				<div class="carryover-panel" role="tabpanel" data-testid="carryover-origin-panel">
					<p class="section-copy">
						Enter positive dollar amounts — we automatically apply the required negative IRS signs, compute
						your Schedule D carryover worksheet, and save your full origin timeline in <code>.t4a</code>.
					</p>

					<div class="guided-grid-12">
						<label class="field-cell span-3">
							<span class="field-label">Year loss started</span>
							<input
								type="number"
								class="guided-input size-year"
								min="1990"
								max={appState.taxYear - 1}
								bind:value={originYear}
								{disabled}
							/>
							<span class="field-hint">e.g. {appState.taxYear - 1}</span>
						</label>

						<div class="field-cell span-4">
							<span class="field-label">Original long-term loss</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Original long-term loss amount"
									placeholder="12000.00"
									value={origLtLoss}
									{disabled}
									onchange={(val) => (origLtLoss = val)}
								/>
							</div>
							<span class="field-hint">Investments held &gt; 1 year</span>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">Original short-term loss</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Original short-term loss amount"
									placeholder="0.00"
									value={origStLoss}
									{disabled}
									onchange={(val) => (origStLoss = val)}
								/>
							</div>
							<span class="field-hint">Investments held ≤ 1 year</span>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">Total already realized in prior years</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Total capital loss already realized in prior years"
									placeholder="3000.00"
									value={priorUsedTotal}
									{disabled}
									onchange={(val) => (priorUsedTotal = val)}
								/>
							</div>
							<span class="field-hint">e.g. $3,000 deducted in 2024</span>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">Deducted on {appState.taxYear - 1} return (Line 21)</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel={`Loss deducted on ${appState.taxYear - 1} return`}
									placeholder={centsToMoney(annualLossLimitCents)}
									value={priorYearDeduction}
									{disabled}
									onchange={(val) => (priorYearDeduction = val)}
								/>
							</div>
							<span class="field-hint">Usually {annualLossLimitLabel}</span>
						</div>

						<label class="field-cell span-4">
							<span class="field-label">Context note (saved in .t4a)</span>
							<input
								type="text"
								class="guided-input size-md"
								placeholder="e.g. 2024 stock loss from prior return"
								bind:value={carryoverNotes}
								{disabled}
							/>
						</label>
					</div>

					<YesNoGate
						id="prior-ti-positive"
						question={`Was your ${appState.taxYear - 1} Form 1040 Line 15 taxable income greater than $0?`}
						help="The IRS worksheet checks whether prior taxable income was negative (which preserves more carryover). If your prior taxable income was positive (true for most working households), the exact carryover equals Original Loss minus Amount Used."
						value={priorTiPositive}
						yesLabel="Yes — positive taxable income"
						noLabel="No — zero or negative taxable income"
						{disabled}
						onchange={(val) => (priorTiPositive = val)}
					/>

					{#if priorTiPositive}
						<div class="compact-row">
							<span class="field-label">{appState.taxYear - 1} Form 1040 Line 15 taxable income (optional):</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel={`${appState.taxYear - 1} taxable income`}
									placeholder="50000.00"
									value={priorTiAmount}
									{disabled}
									onchange={(val) => (priorTiAmount = val)}
								/>
							</div>
						</div>
					{/if}

					<div class="preview-line">
						<span>Calculated carryover entering {appState.taxYear}:</span>
						<strong class="tabular-nums">
							{formatMoney(centsToMoney(originPreview.remainingShortTermCents))} short-term ·
							{formatMoney(centsToMoney(originPreview.remainingLongTermCents))} long-term
						</strong>
					</div>

					<div class="inline-actions">
						<button
							type="button"
							class="btn btn-primary btn-sm"
							disabled={carryoverSaving || disabled}
							onclick={handleApplyOriginAssistant}
						>
							<Icon name="check" size={14} />
							<span>{carryoverSaving ? 'Saving…' : 'Apply Carryover & Save Timeline'}</span>
						</button>
						{#if hasActivePriorFacts || timelineHistory}
							<button
								type="button"
								class="btn btn-danger-ghost btn-sm"
								disabled={carryoverSaving || disabled}
								onclick={handleClearCarryover}
							>
								<Icon name="trash" size={14} />
								<span>Clear Carryover</span>
							</button>
						{/if}
					</div>
				</div>
			{:else}
				<div class="carryover-panel" role="tabpanel" data-testid="carryover-return-lines-panel">
					<p class="section-copy">
						Copy directly from your <strong>{appState.taxYear - 1} Form 1040</strong> and
						<strong>{appState.taxYear - 1} Schedule D</strong> (IRS Schedule D Instructions, p. 10).
						Choose <em>Loss</em> or <em>Gain</em> — we format the required negative signs and compute Line 16 automatically.
					</p>

					<div class="guided-grid-12">
						<div class="field-cell span-4">
							<span class="field-label">{appState.taxYear - 1} Form 1040 Line 15 (Taxable income)</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel={`${appState.taxYear - 1} Form 1040 Line 15 taxable income`}
									placeholder="50000.00"
									value={rlTaxableIncome}
									{disabled}
									onchange={(val) => (rlTaxableIncome = val)}
								/>
							</div>
							<span class="field-hint">Enter negative if Line 11b minus Line 14 was below $0.</span>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">{appState.taxYear - 1} Schedule D Line 7 (Net short-term)</span>
							<div class="sign-money-pair">
								<select
									class="guided-input size-sign"
									aria-label="Schedule D Line 7 gain or loss"
									bind:value={rlL7Sign}
									{disabled}
								>
									<option value="loss">Loss (−)</option>
									<option value="gain">Gain (+)</option>
								</select>
								<div class="money-bound">
									<MoneyInput
										ariaLabel={`${appState.taxYear - 1} Schedule D Line 7 amount`}
										placeholder="0.00"
										value={rlL7Amount}
										{disabled}
										onchange={(val) => (rlL7Amount = val)}
									/>
								</div>
							</div>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">{appState.taxYear - 1} Schedule D Line 15 (Net long-term)</span>
							<div class="sign-money-pair">
								<select
									class="guided-input size-sign"
									aria-label="Schedule D Line 15 gain or loss"
									bind:value={rlL15Sign}
									{disabled}
								>
									<option value="loss">Loss (−)</option>
									<option value="gain">Gain (+)</option>
								</select>
								<div class="money-bound">
									<MoneyInput
										ariaLabel={`${appState.taxYear - 1} Schedule D Line 15 amount`}
										placeholder="12000.00"
										value={rlL15Amount}
										{disabled}
										onchange={(val) => (rlL15Amount = val)}
									/>
								</div>
							</div>
						</div>

						<div class="field-cell span-4">
							<span class="field-label">{appState.taxYear - 1} Schedule D Line 21 (Loss deducted)</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel={`${appState.taxYear - 1} Schedule D Line 21 loss deducted`}
									placeholder="3000.00"
									value={rlL21Amount}
									{disabled}
									onchange={(val) => (rlL21Amount = val)}
								/>
							</div>
							<span class="field-hint">Enter as positive (usually $3,000, or $1,500 MFS); saved as negative.</span>
						</div>

						<label class="field-cell span-4">
							<span class="field-label">Optional note (saved in .t4a)</span>
							<input
								type="text"
								class="guided-input size-md"
								placeholder="e.g. Carried from 2024 return"
								bind:value={carryoverNotes}
								{disabled}
							/>
						</label>
					</div>

					<div class="preview-line">
						<span>IRS Worksheet result → entering {appState.taxYear}:</span>
						<strong class="tabular-nums">
							{formatMoney(centsToMoney(returnLinesPreview.ws.shortTermCarryoverCents))} short-term ·
							{formatMoney(centsToMoney(returnLinesPreview.ws.longTermCarryoverCents))} long-term
						</strong>
						<span class="field-hint">(Line 16 auto-set to {formatMoney(centsToMoney(returnLinesPreview.l16))})</span>
					</div>

					<div class="inline-actions">
						<button
							type="button"
							class="btn btn-primary btn-sm"
							disabled={carryoverSaving || disabled}
							onclick={handleApplyReturnLines}
						>
							<Icon name="check" size={14} />
							<span>{carryoverSaving ? 'Applying…' : 'Apply Return Lines'}</span>
						</button>
						{#if hasActivePriorFacts || timelineHistory}
							<button
								type="button"
								class="btn btn-danger-ghost btn-sm"
								disabled={carryoverSaving || disabled}
								onclick={handleClearCarryover}
							>
								<Icon name="trash" size={14} />
								<span>Clear Carryover</span>
							</button>
						{/if}
					</div>
				</div>
			{/if}

			{#if carryoverSavedNotice}
				<p class="guided-callout callout-success" role="status">{carryoverSavedNotice}</p>
			{/if}
			{#if carryoverSaveError}
				<p class="guided-callout callout-error" role="alert">{carryoverSaveError}</p>
			{/if}

			<!-- Multi-year carryover timeline ledger -->
			{#if timelineHistory || totalEnteringCarryoverCents > 0n}
				<div class="timeline-block" data-testid="carryover-timeline">
					<div class="timeline-head">
						<span class="timeline-title">
							<Icon name="history" size={14} />
							<span>
								Multi-Year Carryover Ledger
								{#if timelineHistory?.origin_year}
									(Originated TY{timelineHistory.origin_year})
								{/if}
							</span>
						</span>
						{#if timelineHistory && (moneyToCents(timelineHistory.original_long_term_loss) > 0n || moneyToCents(timelineHistory.original_short_term_loss) > 0n)}
							<span class="timeline-origin-meta tabular-nums">
								Original loss:
								{#if moneyToCents(timelineHistory.original_long_term_loss) > 0n}
									{formatMoney(timelineHistory.original_long_term_loss)} LT
								{/if}
								{#if moneyToCents(timelineHistory.original_short_term_loss) > 0n}
									{moneyToCents(timelineHistory.original_long_term_loss) > 0n ? ' + ' : ''}{formatMoney(timelineHistory.original_short_term_loss)} ST
								{/if}
							</span>
						{/if}
					</div>

					<div class="timeline-table-wrap">
						<table class="timeline-table">
							<thead>
								<tr>
									<th>Tax Year</th>
									<th class="num">Opening</th>
									<th class="num">Year Net Gain / (Loss)</th>
									<th class="num">Deducted (Ord. Inc.)</th>
									<th class="num">Ending Carryover</th>
									<th>Source</th>
								</tr>
							</thead>
							<tbody>
								{#each timelineHistory?.prior_years ?? [] as row (row.tax_year)}
									{@const openTotal = moneyToCents(row.opening_short_term) + moneyToCents(row.opening_long_term)}
									{@const endTotal = moneyToCents(row.ending_short_term) + moneyToCents(row.ending_long_term)}
									<tr>
										<td><strong>{row.tax_year}</strong></td>
										<td class="num tabular-nums">{formatMoney(centsToMoney(openTotal))}</td>
										<td class="num tabular-nums">{formatMoney(row.current_year_net_gain_or_loss)}</td>
										<td class="num tabular-nums">{formatMoney(row.deducted_against_ordinary_income)}</td>
										<td class="num tabular-nums">
											<strong>{formatMoney(centsToMoney(endTotal))}</strong>
										</td>
										<td class="source-col">{row.source === 't4a_import' ? '.t4a import' : row.source === 'pdf_import' ? 'PDF import' : 'Manual'}</td>
									</tr>
								{/each}
								<tr class="current-year-row">
									<td><strong>{appState.taxYear} (Live)</strong></td>
									<td class="num tabular-nums">{formatMoney(centsToMoney(totalEnteringCarryoverCents))}</td>
									<td class="num tabular-nums">{formatMoney(centsToMoney(currentYearNetBeforeCarryoverCents))}</td>
									<td class="num tabular-nums">
										{formatMoney(centsToMoney(absBigInt(moneyToCents(liveSchd.allowedLoss))))}
									</td>
									<td class="num tabular-nums">
										<strong>{formatMoney(centsToMoney(totalNextCarryoverCents))}</strong>
									</td>
									<td class="source-col">Computed live</td>
								</tr>
							</tbody>
						</table>
					</div>
					<p class="field-hint">
						Stored in your <code>.t4a</code> file. Next year, import this return to carry forward both the ending balance and this multi-year history automatically.
						{#if timelineHistory?.notes}
							· Note: {timelineHistory.notes}
						{/if}
					</p>
				</div>
			{/if}

			{#if hasCaJurisdiction}
				<p class="guided-callout callout-info" role="note">
					<Icon name="info" size={14} />
					<span>
						<strong>California return note:</strong> On TY2025 California Form 540, federal Schedule D net capital gain/loss
						flows through Federal AGI. Starting TY2026, California Schedule D (540) tracks a combined CA capital loss
						carryover pool without a short-term/long-term split (<code>ftb.ischd.2025</code>).
					</span>
				</p>
			{/if}
		{/if}
	</section>

	<!-- SECTION 4: Specialized & Pass-Through Capital Items (Collapsed by default) -->
	{#if specialtyQuestions.length > 0}
		<section class="guided-section">
			<details class="specialty-details" open={hasSpecialtyValues}>
				<summary class="specialty-summary">
					<span>Specialized &amp; Pass-Through Capital Items (Schedule K-1 / Forms 4797, 6252, 6781)</span>
					<span class="specialty-badge">Advanced / Rarely Needed</span>
				</summary>
				<p class="section-copy specialty-note">
					<strong>Do not enter stock or crypto sales here</strong> — use Form 1099-B (Section 1) or Crypto &amp; Non-1099-B Sales (Section 2) above.
					These fields are only for partnership/S-corp Schedule K-1 capital gains or installment/like-kind forms (currently flagged for manual review in TY2025).
				</p>
				<div class="guided-questions-12">
					{#each specialtyQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</details>
		</section>
	{/if}
</div>

{#if pendingPriorUnlockPath}
	<UnlockReturnDialog
		filePath={pendingPriorUnlockPath}
		title="Unlock prior-year return"
		submitLabel="Unlock and import"
		busy={priorUnlockBusy}
		error={priorUnlockError}
		onUnlock={handleUnlockPrior}
		onCancel={() => {
			pendingPriorUnlockPath = null;
			priorUnlockError = '';
		}}
	/>
{/if}

{#if saleDialog}
	<CapitalSaleDialog
		mode={saleDialog.mode}
		initial={saleDialog.initial}
		highlightIssues={saleDialog.highlightIssues ?? saleDialog.mode === 'edit'}
		focusField={saleDialog.focusField ?? null}
		busy={saleBusy}
		error={saleDialogError}
		onsave={handleSaveSale}
		onremove={saleDialog.docId ? () => handleRemoveSale(saleDialog!.docId!) : undefined}
		onclose={closeSaleDialog}
	/>
{/if}

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-3-5);
	}

	.guided-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.guided-section:first-child {
		padding-top: 0;
		border-top: none;
	}

	.section-head-row {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2-5);
	}

	.section-kicker {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.section-copy {
		margin: var(--space-1) 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.inline-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.compact-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.inline-link-btn {
		border: none;
		background: transparent;
		padding: 0 0 0 4px;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.inline-link-btn:hover {
		text-decoration: underline;
	}

	.underline-tablist {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1);
		border-bottom: 1px solid var(--border-subtle);
	}

	.underline-tab {
		padding: var(--space-1-5) var(--space-3);
		border: none;
		border-bottom: 2px solid transparent;
		margin-bottom: -1px;
		background: transparent;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
	}

	.underline-tab:hover {
		color: var(--text-primary);
	}

	.underline-tab.active {
		color: var(--primary);
		border-bottom-color: var(--primary);
	}

	.carryover-panel {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-1);
	}

	/* Saved sales list: compact hairline rows; the editor itself lives in CapitalSaleDialog. */
	.sale-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		border-top: 1px solid var(--border-subtle);
	}

	.sale-row {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		padding: var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.sale-row.has-attention {
		border-left: 3px solid var(--error);
		padding: var(--space-2) var(--space-2-5);
		background: var(--error-bg);
		border-radius: var(--radius-sm);
		margin: 2px 0;
	}

	.sale-row-title-row {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		min-width: 0;
	}

	.sale-row-info {
		flex: 1 1 auto;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.sale-row-title {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.sale-row-meta {
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.sale-row-warn {
		color: var(--error);
		font-weight: 600;
	}

	.sale-row-actions {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		flex-shrink: 0;
	}

	.sale-row-actions .btn {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}

	.btn-icon {
		width: 28px;
		height: 28px;
		padding: 0;
		justify-content: center;
	}

	.sale-net-val {
		font-family: var(--font-mono);
		font-size: var(--text-sm);
	}

	.sale-net-val.val-gain {
		color: var(--primary);
	}

	.sale-net-val.val-loss {
		color: var(--refund);
	}

	.guided-grid-12,
	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.field-cell {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.span-3 {
		grid-column: span 3;
	}
	.span-4 {
		grid-column: span 4;
	}

	@media (max-width: 760px) {
		.guided-grid-12,
		.guided-questions-12 {
			grid-template-columns: 1fr;
		}
		.span-3,
		.span-4 {
			grid-column: span 1;
		}
	}

	.field-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.field-hint {
		font-size: var(--text-2xs);
		color: var(--text-muted);
		line-height: 1.35;
	}

	.guided-input {
		width: 100%;
		min-height: 32px;
		padding: var(--space-1) var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.guided-input.size-year {
		max-width: 7.5rem;
	}

	.guided-input.size-sign {
		width: auto;
		max-width: 6.5rem;
		flex-shrink: 0;
	}

	.guided-input.size-md {
		max-width: 22rem;
	}

	.guided-input.size-path {
		max-width: 24rem;
	}

	.money-bound {
		width: 100%;
		max-width: 13.5rem;
	}

	.sign-money-pair {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		max-width: 18rem;
	}

	.prior-import-bar {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.preview-line {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.preview-line strong {
		color: var(--primary);
		font-family: var(--font-mono);
	}

	.timeline-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.timeline-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.timeline-title {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.timeline-origin-meta {
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.timeline-table-wrap {
		width: 100%;
		overflow-x: auto;
	}

	.timeline-table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-xs);
	}

	.timeline-table th,
	.timeline-table td {
		padding: var(--space-1-5) var(--space-2);
		border-bottom: 1px solid var(--border-subtle);
		text-align: left;
		white-space: nowrap;
	}

	.timeline-table th {
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.timeline-table .num {
		text-align: right;
		font-family: var(--font-mono);
	}

	.timeline-table .source-col {
		color: var(--text-muted);
	}

	.timeline-table .current-year-row {
		background: var(--primary-tint);
	}

	.guided-callout {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.callout-info {
		background: var(--bg-surface-sunken);
		border-left: 2px solid var(--primary);
		color: var(--text-secondary);
	}

	.callout-success {
		background: var(--refund-bg);
		border-left: 2px solid var(--refund);
		color: var(--refund);
	}

	.callout-warning {
		background: var(--warning-bg);
		border-left: 2px solid var(--warning);
		color: var(--warning);
	}

	.warning-list {
		flex-direction: column;
		gap: 4px;
	}

	.warning-item {
		margin: 0;
	}

	.callout-error {
		background: var(--error-bg);
		border-left: 2px solid var(--error);
		color: var(--error);
	}

	.specialty-details {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.specialty-summary {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-secondary);
		cursor: pointer;
		list-style: none;
	}

	.specialty-summary::-webkit-details-marker {
		display: none;
	}

	.specialty-summary::before {
		content: '▸';
		color: var(--text-muted);
		font-size: var(--text-xs);
		transition: transform 0.14s ease;
	}

	.specialty-details[open] .specialty-summary::before {
		transform: rotate(90deg);
	}

	.unverified-1099b-note {
		margin-top: var(--space-1-5);
		color: var(--error);
	}

	.specialty-badge {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--text-muted);
	}

	.specialty-note {
		margin-bottom: var(--space-1);
	}

	.btn-danger-ghost {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--owed);
		border-radius: var(--radius-sm);
		padding: var(--space-1) var(--space-2);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-danger-ghost:hover:not(:disabled) {
		background: var(--owed-bg);
		border-color: var(--owed-border);
	}
</style>
