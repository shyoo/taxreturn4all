<script lang="ts">
	import { appState, errorMessage, type DocumentsSectionId } from '../engine/state.svelte';
	import {
		diagnosticsForDocument,
		documentSectionAttentionItems,
		resolveDocumentForDiagnosticIndex,
		sanitizeDiagnosticMessage,
		type CompletedSectionKey
	} from '../engine/progress';
	import { MockEngine } from '../engine/mock';
	import { TauriEngine, toBoxes } from '../engine/tauri';
	import type { DocumentOwner, TaxDocument } from '../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../util/money';
	import AttentionBanner from '../components/AttentionBanner.svelte';
	import Form1099BLineDialog from '../components/Form1099BLineDialog.svelte';
	import ImportPanels from '../components/ImportPanels.svelte';
	import Icon from '../components/Icon.svelte';
	import InfoPopover from '../components/InfoPopover.svelte';
	import MoneyInput from '../components/MoneyInput.svelte';
	import ProgressDot from '../components/ProgressDot.svelte';
	import GuidedExample from '../components/guided/GuidedExample.svelte';
	import { analyzeForm1098Statements, formatBpsPercent } from '../components/guided/mortgageHelper';
	import { getBoxHelp } from '../util/boxHelp';
	import {
		analyze1099BReporting,
		extract1099BLines,
		format1099BCategoryBadge,
		isMultiLine1099B,
		normalize1099BDateInput,
		serialize1099BLinesToData,
		summarize1099BDocument,
		type Form1099BLine
	} from '../util/form1099b';
	import {
		W2_BOX12_FIXED_SLOTS,
		type W2Box12Row,
		box12KeysForIndex,
		box12SlotLabel,
		extractBox12Entries,
		formatEmployerEin,
		isBlankOrZeroMoney,
		isBox12DataKey,
		removeBox12AndCompact,
		validateEmployerEin
	} from '../util/w2';

	type SupportedDocKind =
		| 'w2'
		| '1099-int'
		| '1099-div'
		| '1099-b'
		| '1099-nec'
		| '1099-misc'
		| '1099-k'
		| '1099-r'
		| '1099-g'
		| 'ssa-1099'
		| 'w2g'
		| '1098'
		| '1098-e'
		| '1098-t'
		| '1099-sa'
		| '5498-sa';

	interface DocumentTypeMeta {
		kind: SupportedDocKind;
		category: 'income' | 'deductions';
		code: string;
		name: string;
		description: string;
		addLabel: string;
	}

	const DOCUMENT_CATALOG: DocumentTypeMeta[] = [
		// Income documents
		{
			kind: 'w2',
			category: 'income',
			code: 'W-2',
			name: 'Wages & Tax Statement',
			description: 'Employer wages, tips, and federal/state withholding',
			addLabel: '+ Add W-2 Form'
		},
		{
			kind: '1099-int',
			category: 'income',
			code: '1099-INT',
			name: 'Interest Income',
			description: 'Bank, savings, and Treasury interest',
			addLabel: '+ Add 1099-INT'
		},
		{
			kind: '1099-div',
			category: 'income',
			code: '1099-DIV',
			name: 'Dividends & Distributions',
			description: 'Ordinary & qualified dividends, capital gain distributions',
			addLabel: '+ Add 1099-DIV'
		},
		{
			kind: '1099-b',
			category: 'income',
			code: '1099-B',
			name: 'Brokerage & Capital Gains',
			description: 'Proceeds from broker and barter exchange transactions',
			addLabel: '+ Add 1099-B'
		},
		{
			kind: '1099-nec',
			category: 'income',
			code: '1099-NEC',
			name: 'Nonemployee Compensation',
			description: 'Freelance, contractor, and gig income',
			addLabel: '+ Add 1099-NEC'
		},
		{
			kind: '1099-misc',
			category: 'income',
			code: '1099-MISC',
			name: 'Miscellaneous Income',
			description: 'Rents, royalties, prizes, and other income',
			addLabel: '+ Add 1099-MISC'
		},
		{
			kind: '1099-k',
			category: 'income',
			code: '1099-K',
			name: 'Payment Card & Third-Party',
			description: 'Marketplace and payment processor transactions',
			addLabel: '+ Add 1099-K'
		},
		{
			kind: '1099-r',
			category: 'income',
			code: '1099-R',
			name: 'Retirement & Pensions',
			description: '401(k), IRA, annuity, and pension distributions',
			addLabel: '+ Add 1099-R'
		},
		{
			kind: '1099-g',
			category: 'income',
			code: '1099-G',
			name: 'Government Payments',
			description: 'Unemployment compensation & state tax refunds',
			addLabel: '+ Add 1099-G'
		},
		{
			kind: 'ssa-1099',
			category: 'income',
			code: 'SSA-1099',
			name: 'Social Security Benefits',
			description: 'Annual Social Security benefit statement',
			addLabel: '+ Add SSA-1099'
		},
		{
			kind: 'w2g',
			category: 'income',
			code: 'W-2G',
			name: 'Gambling Winnings',
			description: 'Certain gambling winnings and withholding',
			addLabel: '+ Add W-2G'
		},
		// Deductions & Credits documents
		{
			kind: '1098',
			category: 'deductions',
			code: '1098',
			name: 'Mortgage Interest Statement',
			description: 'Home mortgage interest, points, and principal balance',
			addLabel: '+ Add Form 1098'
		},
		{
			kind: '1098-e',
			category: 'deductions',
			code: '1098-E',
			name: 'Student Loan Interest',
			description: 'Qualified student loan interest paid to lender',
			addLabel: '+ Add 1098-E'
		},
		{
			kind: '1098-t',
			category: 'deductions',
			code: '1098-T',
			name: 'Tuition Statement',
			description: 'Qualified tuition payments and scholarships/grants',
			addLabel: '+ Add 1098-T'
		},
		{
			kind: '1099-sa',
			category: 'deductions',
			code: '1099-SA',
			name: 'HSA / MSA Distributions',
			description: 'Distributions from an HSA, Archer MSA, or MA MSA',
			addLabel: '+ Add 1099-SA'
		},
		{
			kind: '5498-sa',
			category: 'deductions',
			code: '5498-SA',
			name: 'HSA / MSA Contributions',
			description: 'Annual HSA/MSA contribution and rollover statement',
			addLabel: '+ Add 5498-SA'
		}
	];

	const DEDUCTION_KINDS = new Set(
		DOCUMENT_CATALOG.filter((d) => d.category === 'deductions').map((d) => d.kind as string)
	);

	function categoryForKind(kind: string): 'income' | 'deductions' {
		return DEDUCTION_KINDS.has(kind.toLowerCase()) ? 'deductions' : 'income';
	}

	let documents = $state<TaxDocument[]>([]);
	let editingDocId = $state<string | null>(null);
	let freshDocId = $state<string | null>(null);
	let consolidatedImportMode = $state(false);
	let consolidatedOwner = $state<DocumentOwner>('taxpayer');
	let entryMode = $state<'manual' | 'import'>('manual');
	let categoryTab = $state<'list' | 'add'>('add');
	let userPickedTab = $state(false);
	let importNotice = $state('');
	let lastSection = $state<DocumentsSectionId>(appState.activeDocumentsSection);
	let loadSeq = 0;
	let appliedSeq = 0;
	let editEpoch = 0;
	let pendingUpdates = 0;
	let reloadAfterUpdates = false;
	let updateQueue: Promise<void> = Promise.resolve();

	const activeSection = $derived<DocumentsSectionId>(appState.activeDocumentsSection);
	const sectionCompletionKey = $derived<CompletedSectionKey | null>(
		activeSection === 'income'
			? 'docs:income'
			: activeSection === 'deductions'
				? 'docs:deductions'
				: null
	);
	const isSectionDone = $derived(
		sectionCompletionKey ? appState.isSectionCompleted(sectionCompletionKey) : false
	);
	const incomeDocs = $derived(documents.filter((d) => categoryForKind(d.kind) === 'income'));
	const deductionDocs = $derived(documents.filter((d) => categoryForKind(d.kind) === 'deductions'));
	const visibleCatalog = $derived(
		activeSection === 'deductions'
			? DOCUMENT_CATALOG.filter((item) => item.category === 'deductions')
			: DOCUMENT_CATALOG.filter((item) => item.category === 'income')
	);
	const visibleDocs = $derived(activeSection === 'deductions' ? deductionDocs : incomeDocs);

	const JOINT_CAPABLE_KINDS = new Set([
		'1099-int',
		'1099-div',
		'1099-b',
		'1099-misc',
		'1098',
		'1099-k',
		'w2g'
	]);

	function federalFactStr(factId: string): string {
		const q = appState.progressFederalPage?.questions.find((item) => item.fact === factId);
		return typeof q?.value === 'string' ? q.value.trim() : '';
	}

	const filingStatus = $derived(federalFactStr('us.filing_status'));
	const maritalStatus = $derived(federalFactStr('us.taxpayer.marital_status_dec31'));
	const taxpayerFirstName = $derived(
		federalFactStr('id.taxpayer.name.first') ||
			federalFactStr('id.taxpayer.name').split(/\s+/)[0] ||
			''
	);
	const spouseFirstName = $derived(
		federalFactStr('id.spouse.name.first') ||
			federalFactStr('id.spouse.name').split(/\s+/)[0] ||
			''
	);
	const hasSpouseContext = $derived(
		filingStatus === 'mfj' ||
			filingStatus === 'mfs' ||
			maritalStatus === 'married' ||
			documents.some((d) => d.owner === 'spouse' || d.owner === 'joint')
	);
	const showOwnerControl = $derived(
		hasSpouseContext || (filingStatus !== 'single' && filingStatus !== 'hoh' && filingStatus !== 'qss')
	);

	function ownerOptionLabel(owner: DocumentOwner): string {
		if (owner === 'spouse') return spouseFirstName ? `${spouseFirstName} (Spouse)` : 'Spouse';
		if (owner === 'joint') return 'Joint (Both)';
		return taxpayerFirstName ? `${taxpayerFirstName} (You)` : 'You';
	}

	function ownerBadgeLabel(owner: string | undefined): string {
		if (owner === 'spouse') return spouseFirstName || 'Spouse';
		if (owner === 'joint') return 'Joint';
		return taxpayerFirstName || 'You';
	}

	function ownerOptionsForKind(kind: string, currentOwner?: string): { value: DocumentOwner; label: string }[] {
		const options: { value: DocumentOwner; label: string }[] = [
			{ value: 'taxpayer', label: ownerOptionLabel('taxpayer') },
			{ value: 'spouse', label: ownerOptionLabel('spouse') }
		];
		if (JOINT_CAPABLE_KINDS.has(kind.toLowerCase()) || currentOwner === 'joint') {
			options.push({ value: 'joint', label: ownerOptionLabel('joint') });
		}
		return options;
	}

	interface OwnerDocGroup {
		owner: DocumentOwner;
		label: string;
		docs: TaxDocument[];
	}

	function normalizeDocOwner(owner: string | undefined): DocumentOwner {
		if (owner === 'spouse') return 'spouse';
		if (owner === 'joint') return 'joint';
		return 'taxpayer';
	}

	function groupDocsByOwner(docs: TaxDocument[], groupByOwner: boolean): OwnerDocGroup[] {
		if (!groupByOwner) {
			return [{ owner: 'taxpayer', label: '', docs }];
		}
		const buckets: Record<DocumentOwner, TaxDocument[]> = {
			taxpayer: [],
			spouse: [],
			joint: []
		};
		for (const doc of docs) {
			buckets[normalizeDocOwner(doc.owner)].push(doc);
		}
		const order: DocumentOwner[] = ['taxpayer', 'spouse', 'joint'];
		return order
			.filter((owner) => buckets[owner].length > 0)
			.map((owner) => ({
				owner,
				label: ownerOptionLabel(owner),
				docs: buckets[owner]
			}));
	}

	async function handleOwnerChange(nextOwner: string) {
		if (!editingDoc) return;
		const doc = editingDoc;
		doc.owner = nextOwner as DocumentOwner;
		await commitDocMutation(doc);
	}

	function docsForSection(sec: DocumentsSectionId, list: TaxDocument[] = documents): TaxDocument[] {
		return sec === 'deductions'
			? list.filter((d) => categoryForKind(d.kind) === 'deductions')
			: list.filter((d) => categoryForKind(d.kind) === 'income');
	}

	function selectCategoryTab(tab: 'list' | 'add') {
		categoryTab = tab;
		userPickedTab = true;
	}

	async function loadDocs() {
		if (pendingUpdates > 0) {
			reloadAfterUpdates = true;
			return;
		}
		const seq = ++loadSeq;
		const epoch = editEpoch;
		if (appState.engine instanceof TauriEngine) {
			const fetched = await appState.engine.getDocuments();
			if (epoch !== editEpoch || pendingUpdates > 0) {
				if (pendingUpdates > 0) reloadAfterUpdates = true;
				return;
			}
			if (seq > appliedSeq) {
				appliedSeq = seq;
				documents = fetched;
				appState.progressDocuments = fetched;
				appState.documentKinds = fetched.map((d) => d.kind);
				if (!userPickedTab && !editingDocId && activeSection !== 'import') {
					categoryTab = docsForSection(activeSection, fetched).length > 0 ? 'list' : 'add';
				}
			}
		} else if (appState.engine instanceof MockEngine) {
			const fetched = appState.engine.getDocuments();
			documents = fetched;
			appState.progressDocuments = fetched;
			appState.documentKinds = fetched.map((d) => d.kind);
			if (!userPickedTab && !editingDocId && !consolidatedImportMode && activeSection !== 'import') {
				categoryTab = docsForSection(activeSection, fetched).length > 0 ? 'list' : 'add';
			}
		}
	}

	$effect(() => {
		// Re-fetch documents on mount or delta
		void appState.deltaCounter;
		void loadDocs().catch((error) => (appState.error = errorMessage(error)));
	});

	$effect(() => {
		const sec = activeSection;
		if (sec !== lastSection) {
			lastSection = sec;
			editingDocId = null;
			freshDocId = null;
			consolidatedImportMode = false;
			entryMode = 'manual';
			importNotice = '';
			userPickedTab = false;
			if (sec !== 'import') {
				categoryTab = docsForSection(sec).length > 0 ? 'list' : 'add';
			}
		}
	});

	const editingDoc = $derived(
		editingDocId ? visibleDocs.find((d) => d.id === editingDocId) ?? null : null
	);
	const editingMeta = $derived(
		editingDoc
			? DOCUMENT_CATALOG.find((item) => item.kind === editingDoc.kind.toLowerCase()) ?? null
			: null
	);
	const editingDocIssues = $derived(
		editingDoc ? diagnosticsForDocument(editingDoc, documents, appState.diagnostics) : []
	);
	const sectionAttentionItems = $derived(
		activeSection === 'income' || activeSection === 'deductions'
			? documentSectionAttentionItems(activeSection, documents, appState.diagnostics)
			: []
	);
	const editingAttentionBoxes = $derived.by(() => {
		const baseKeys = editingDocIssues
			.map((i) => i.boxKey)
			.filter((k): k is string => Boolean(k));
		const extraKeys: string[] = [];
		if (editingDoc?.kind.toLowerCase() === '1099-b') {
			const proceedsRaw = (editingDoc.data.box1d_proceeds ?? editingDoc.data.box1d ?? '').trim();
			const hasProceeds = proceedsRaw !== '' && !isBlankOrZeroMoney(proceedsRaw);
			const isNoncovered =
				editingDoc.data.box5_noncovered === 'true' ||
				editingDoc.data.box12_basis_reported === 'false';
			const box1eBlank = !(editingDoc.data.box1e_basis ?? editingDoc.data.box1e ?? '').trim();
			const correctBlank = !(editingDoc.data.correct_basis ?? '').trim();
			if (hasProceeds && (isNoncovered ? box1eBlank && correctBlank : box1eBlank)) {
				extraKeys.push('box-1e');
			}
		}
		return new Set([...baseKeys, ...extraKeys]);
	});

	let editorFormRoot = $state<HTMLElement | null>(null);
	let highlightedBoxKey = $state<string | null>(null);
	const DIV_EXTRA_BOX_KEYS = new Set([
		'box-2e',
		'box-2f',
		'box-3',
		'box-6',
		'box-9',
		'box-10',
		'box-11',
		'box-14',
		'box-15',
		'box-16'
	]);
	let divExtraBoxesOpen = $state(false);
	let lastDivExtraDocId: string | null = null;

	function hasPopulatedDivExtraBoxes(data: Record<string, string>): boolean {
		const moneyFields = [
			'box2e_section_897_ordinary',
			'box2f_section_897_cap_gain',
			'box3_nondividend_dist',
			'box6_investment_expenses',
			'box9_cash_liquidation',
			'box10_noncash_liquidation',
			'box16_div_state_withholding'
		];
		if (moneyFields.some((field) => !isBlankOrZeroMoney(data[field]))) {
			return true;
		}
		if (data.box11_fatca === 'true') {
			return true;
		}
		return Boolean(data.box14_div_state?.trim() || data.box15_div_state_id?.trim());
	}

	$effect(() => {
		const doc = editingDoc;
		const docId = doc?.id ?? null;
		const needsAttentionOpen =
			doc?.kind === '1099-div' &&
			([...editingAttentionBoxes].some((k) => DIV_EXTRA_BOX_KEYS.has(k)) ||
				Boolean(highlightedBoxKey && DIV_EXTRA_BOX_KEYS.has(highlightedBoxKey)));
		if (docId !== lastDivExtraDocId) {
			lastDivExtraDocId = docId;
			divExtraBoxesOpen =
				doc?.kind === '1099-div'
					? hasPopulatedDivExtraBoxes(doc.data) || needsAttentionOpen
					: false;
		} else if (needsAttentionOpen) {
			divExtraBoxesOpen = true;
		}
	});

	$effect(() => {
		const target = appState.focusDocumentTarget;
		if (!target) return;
		if (target.mode === 'import' && target.index < 0) {
			appState.focusDocumentTarget = null;
			const catalogMatch = DOCUMENT_CATALOG.find(
				(item) => item.kind.toLowerCase() === target.kind.toLowerCase()
			);
			if (catalogMatch) {
				void handleAddDocument(catalogMatch.kind, 'import');
			}
			return;
		}
		const resolved = resolveDocumentForDiagnosticIndex(documents, target.kind, target.index);
		if (!resolved) return;
		appState.focusDocumentTarget = null;
		consolidatedImportMode = false;
		editingDocId = resolved.id;
		freshDocId = null;
		entryMode = target.mode ?? 'manual';
		importNotice = '';
		highlightedBoxKey = target.boxKey;
	});

	function scrollToAttentionBox(boxKey: string | null) {
		if (!boxKey || !editorFormRoot) return;
		const target =
			editorFormRoot.querySelector<HTMLElement>(`[data-attention-box="${boxKey}"]`) ??
			editorFormRoot.querySelector<HTMLElement>(`.box.${boxKey}`);
		if (!target) return;
		target.scrollIntoView?.({ behavior: 'smooth', block: 'center' });
		const focusable = target.querySelector<HTMLElement>(
			'input:not(:disabled), select:not(:disabled)'
		);
		focusable?.focus({ preventScroll: true });
	}

	function jumpToEditorBox(boxKey: string | null) {
		entryMode = 'manual';
		if (boxKey && DIV_EXTRA_BOX_KEYS.has(boxKey)) {
			divExtraBoxesOpen = true;
		}
		highlightedBoxKey = boxKey;
		queueMicrotask(() => scrollToAttentionBox(boxKey));
	}

	function highlightAttentionBoxes(
		node: HTMLElement,
		params: { keys: Set<string>; focusKey: string | null }
	) {
		const sync = (next: { keys: Set<string>; focusKey: string | null }) => {
			for (const el of node.querySelectorAll<HTMLElement>('[data-attention-box], .box')) {
				const explicitKey = el.getAttribute('data-attention-box');
				let matched = Boolean(explicitKey && next.keys.has(explicitKey));
				if (!matched) {
					for (const key of next.keys) {
						if (key === 'payer' && el.classList.contains('payer-box')) {
							matched = true;
							break;
						}
						if (el.classList.contains(key)) {
							matched = true;
							break;
						}
					}
				}
				el.classList.toggle('box-attention', matched);
			}
			if (next.focusKey) {
				queueMicrotask(() => scrollToAttentionBox(next.focusKey));
			}
		};
		sync(params);
		return {
			update(next: { keys: Set<string>; focusKey: string | null }) {
				sync(next);
			}
		};
	}

	function docCountForKind(kind: string): number {
		return documents.filter((d) => d.kind.toLowerCase() === kind.toLowerCase()).length;
	}

	function formatNonZeroParts(parts: Array<[string, string | undefined]>): string {
		const nonZero = parts
			.filter(([, val]) => !isBlankOrZeroMoney(val))
			.map(([label, val]) => `${label}: ${formatMoney(val!)}`);
		return nonZero.length > 0 ? nonZero.join(' · ') : 'No amounts entered';
	}

	function docSummaryLine(doc: TaxDocument): string {
		switch (doc.kind.toLowerCase()) {
			case 'w2':
				return formatNonZeroParts([['Wages', doc.data.wages_tips]]);
			case '1099-int':
				return formatNonZeroParts([
					['Interest', doc.data.box1_interest],
					['US Treasury', doc.data.box3_us_savings],
					['Tax-exempt', doc.data.box8_tax_exempt]
				]);
			case '1099-div':
				if (!isBlankOrZeroMoney(doc.data.box1a_ordinary_dividends)) {
					return `Dividends: ${formatMoney(doc.data.box1a_ordinary_dividends)}`;
				}
				return formatNonZeroParts([
					['Cap gain dist', doc.data.box2a_cap_gain_dist],
					['Exempt-int div', doc.data.box12_exempt_interest]
				]);
			case '1099-b': {
				const summary = summarize1099BDocument(doc.data);
				if (summary.isMultiLine || summary.lineCount > 1) {
					const proceedsText =
						summary.totalProceedsCents !== 0n
							? ` · Proceeds: ${formatMoney(centsToMoney(summary.totalProceedsCents))}`
							: '';
					return `${summary.lineCount} transactions${proceedsText}`;
				}
				const desc = (doc.data.box1a_description ?? '').trim();
				const modeTag =
					doc.data.entry_mode === 'summary' ? 'Summary' : desc ? desc : '';
				const proceedsPart = formatNonZeroParts([['Proceeds', doc.data.box1d_proceeds]]);
				return modeTag ? `${modeTag} · ${proceedsPart}` : proceedsPart;
			}
			case 'capital-sale':
				return formatNonZeroParts([
					['Proceeds', doc.data.proceeds],
					['Cost basis', doc.data.basis]
				]);
			case '1099-g': {
				const yr = (doc.data.box3_tax_year ?? '').trim();
				const refundLabel = yr ? `State refund (${yr})` : 'State refund';
				return formatNonZeroParts([
					['Unemployment', doc.data.box1_unemployment],
					[refundLabel, doc.data.box2_state_refund]
				]);
			}
			case '1099-r':
				if (!isBlankOrZeroMoney(doc.data.box1_gross)) {
					return `Gross: ${formatMoney(doc.data.box1_gross)}`;
				}
				return formatNonZeroParts([
					['Taxable', doc.data.box2a_taxable],
					['Fed withheld', doc.data.box4_withholding],
					['State withheld', doc.data.box14_state_withholding]
				]);
			case 'ssa-1099':
				if (!isBlankOrZeroMoney(doc.data.box5_net_benefits)) {
					return `Net benefits: ${formatMoney(doc.data.box5_net_benefits)}`;
				}
				return formatNonZeroParts([['Benefits paid', doc.data.box3_benefits_paid]]);
			case '1099-nec':
				return formatNonZeroParts([['Nonemployee comp', doc.data.box1_compensation]]);
			case '1099-misc':
				return formatNonZeroParts([
					['Rents', doc.data.box1_rents],
					['Royalties', doc.data.box2_royalties],
					['Other income', doc.data.box3_other_income],
					['Substitute payments', doc.data.box8_substitute_payments],
					['State withheld', doc.data.box16_state_withholding]
				]);
			case '1099-k':
				return formatNonZeroParts([['Gross', doc.data.box1a_gross_payment_card]]);
			case 'w2g':
				return formatNonZeroParts([['Winnings', doc.data.box1_winnings]]);
			case '1098': {
				const parts: string[] = [];
				if (!isBlankOrZeroMoney(doc.data.box1_mortgage_interest)) {
					parts.push(`Mortgage int: ${formatMoney(doc.data.box1_mortgage_interest)}`);
				}
				if (!isBlankOrZeroMoney(doc.data.box2_mortgage_principal)) {
					parts.push(`Principal: ${formatMoney(doc.data.box2_mortgage_principal)}`);
				}
				if (doc.data.box11_acquisition_date?.trim()) {
					parts.push('Transferred');
				}
				if (parts.length > 0) return parts.join(' · ');
				return formatNonZeroParts([
					['Points', doc.data.box6_points_paid ?? doc.data.box6_points],
					['Property tax', doc.data.box10_property_tax]
				]);
			}
			case '1098-e':
				return formatNonZeroParts([['Loan int', doc.data.box1_student_loan_interest]]);
			case '1098-t':
				return formatNonZeroParts([
					['Tuition', doc.data.box1_tuition_paid],
					['Scholarships', doc.data.box5_scholarships]
				]);
			case '1099-sa':
				return formatNonZeroParts([['Distribution', doc.data.box1_hsa_distribution]]);
			case '5498-sa':
				return formatNonZeroParts([
					['Contributions', doc.data.box2_hsa_contributions],
					['Rollover', doc.data.box4_rollover]
				]);
			default:
				return formatNonZeroParts([['Amount', doc.data.box1_compensation || doc.data.box1_rents]]);
		}
	}

	const W2_BOX12_CODES: Array<{ code: string; label: string }> = [
		{ code: 'A', label: 'A — Uncollected Social Security / RRTA tax on tips' },
		{ code: 'B', label: 'B — Uncollected Medicare tax on tips' },
		{ code: 'C', label: 'C — Taxable group-term life insurance (> $50k)' },
		{ code: 'D', label: 'D — 401(k) elective deferrals' },
		{ code: 'E', label: 'E — 403(b) elective deferrals' },
		{ code: 'F', label: 'F — 408(k)(6) SARSEP deferrals' },
		{ code: 'G', label: 'G — 457(b) deferred compensation' },
		{ code: 'H', label: 'H — 501(c)(18)(D) deferrals' },
		{ code: 'J', label: 'J — Nontaxable sick pay' },
		{ code: 'K', label: 'K — 20% excise tax on golden parachute' },
		{ code: 'L', label: 'L — Substantiated employee business expense reimbursements' },
		{ code: 'M', label: 'M — Uncollected Social Security tax on group-term life' },
		{ code: 'N', label: 'N — Uncollected Medicare tax on group-term life' },
		{ code: 'P', label: 'P — Excludable moving expense reimbursements (military)' },
		{ code: 'Q', label: 'Q — Nontaxable combat pay' },
		{ code: 'R', label: 'R — Employer contributions to an Archer MSA' },
		{ code: 'S', label: 'S — SIMPLE retirement account deferrals' },
		{ code: 'T', label: 'T — Adoption benefits' },
		{ code: 'V', label: 'V — Income from exercise of nonstatutory stock options' },
		{ code: 'W', label: 'W — Employer HSA contributions (incl. payroll)' },
		{ code: 'Y', label: 'Y — Section 409A nonqualified deferrals' },
		{ code: 'Z', label: 'Z — Section 409A nonqualified income' },
		{ code: 'AA', label: 'AA — Designated Roth 401(k) contributions' },
		{ code: 'BB', label: 'BB — Designated Roth 403(b) contributions' },
		{ code: 'DD', label: 'DD — Cost of employer-sponsored health coverage' },
		{ code: 'EE', label: 'EE — Designated Roth 457(b) contributions' },
		{ code: 'FF', label: 'FF — Permitted benefits under a QSEHRA' },
		{ code: 'GG', label: 'GG — Income from qualified equity grants (sec. 83(i))' },
		{ code: 'HH', label: 'HH — Aggregate deferrals under sec. 83(i) elections' },
		{ code: 'II', label: 'II — Medicaid waiver payments excluded from gross income' },
		{ code: 'TP', label: 'TP — Qualified tips (TY2026)' },
		{ code: 'TT', label: 'TT — Qualified overtime compensation (TY2026)' }
	];
	const W2_BOX12_CODE_SET = new Set(W2_BOX12_CODES.map((entry) => entry.code));

	interface W2Box14Row {
		index: number;
		label: string;
		amount: string;
	}

	let einDraft = $state('');
	let lastSyncedEinDocId: string | null = null;
	let lastSyncedEinValue = '';
	let minVisibleBox12Rows = $state(1);
	let pendingBox14Rows = $state(0);

	$effect(() => {
		void editingDocId;
		minVisibleBox12Rows = 1;
		pendingBox14Rows = 0;
	});

	$effect(() => {
		const doc = editingDoc;
		const docId = doc?.id ?? null;
		const persisted = doc?.kind === 'w2' ? (doc.data.employer_ein ?? '') : '';
		if (docId !== lastSyncedEinDocId || persisted !== lastSyncedEinValue) {
			lastSyncedEinDocId = docId;
			lastSyncedEinValue = persisted;
			einDraft = persisted;
		}
	});

	const w2EinStatus = $derived(validateEmployerEin(einDraft));
	const w2EinHint = $derived.by(() => {
		if (w2EinStatus === 'invalid') {
			return 'Enter a 9-digit EIN (XX-XXXXXXX).';
		}
		if (w2EinStatus === 'blank') {
			const nyActive =
				appState.summary.jurisdictions.some((j) => j.id.toUpperCase() === 'NY') ||
				(editingDoc?.data.state || '').trim().toUpperCase() === 'NY';
			if (nyActive) {
				return 'Recommended — required on NY Form IT-2.';
			}
			if (docCountForKind('w2') >= 2) {
				return 'Recommended — used to group employers for Excess Social Security tax.';
			}
			return 'Optional for paper Form 1040; recommended for employer matching & state forms.';
		}
		return '';
	});

	function extractBox14Entries(data: Record<string, string>): W2Box14Row[] {
		const byIndex: Record<number, { label: string; amount: string }> = {};
		for (const [key, value] of Object.entries(data)) {
			const match = /^14\.(\d+)\.(label|amount)$/.exec(key);
			if (!match) continue;
			const idx = Number(match[1]);
			const part = match[2] as 'label' | 'amount';
			const entry = byIndex[idx] ?? { label: '', amount: '' };
			entry[part] = value;
			byIndex[idx] = entry;
		}
		if (Object.keys(byIndex).length === 0 && data['14'] && data['14'].trim() !== '') {
			byIndex[0] = { label: 'Other', amount: data['14'] };
		}
		return Object.entries(byIndex)
			.sort(([a], [b]) => Number(a) - Number(b))
			.map(([idx, entry]) => ({ index: Number(idx), label: entry.label, amount: entry.amount }));
	}

	const w2Box12Rows = $derived.by((): W2Box12Row[] => {
		if (!editingDoc || editingDoc.kind !== 'w2') return [];
		const persisted = extractBox12Entries(editingDoc.data);
		const byIndex: Record<number, W2Box12Row> = {};
		for (const row of persisted) {
			byIndex[row.index] = row;
		}
		let count = persisted.length;
		const totalDesired = Math.max(1, minVisibleBox12Rows, persisted.length);
		for (let idx = 0; count < totalDesired; idx += 1) {
			if (!byIndex[idx]) {
				byIndex[idx] = {
					index: idx,
					slotLabel: box12SlotLabel(idx),
					code: '',
					amount: ''
				};
				count += 1;
			}
		}
		return Object.values(byIndex).sort((a, b) => a.index - b.index);
	});

	const w2Box14Rows = $derived.by((): W2Box14Row[] => {
		if (!editingDoc || editingDoc.kind !== 'w2') return [];
		const persisted = extractBox14Entries(editingDoc.data);
		const rows = [...persisted];
		const nextStart = rows.length > 0 ? Math.max(...rows.map((r) => r.index)) + 1 : 0;
		for (let i = 0; i < pendingBox14Rows; i += 1) {
			rows.push({ index: nextStart + i, label: '', amount: '' });
		}
		return rows;
	});

	async function commitDocMutation(doc: TaxDocument) {
		editEpoch += 1;
		const snapshot: TaxDocument = { ...doc, data: { ...doc.data } };
		if (appState.engine instanceof MockEngine || appState.engine instanceof TauriEngine) {
			pendingUpdates += 1;
			const run = async () => {
				try {
					await appState.updateDocument(snapshot);
				} catch (error) {
					appState.error = errorMessage(error);
				} finally {
					pendingUpdates -= 1;
					if (pendingUpdates === 0 && reloadAfterUpdates) {
						reloadAfterUpdates = false;
						void loadDocs().catch((error) => (appState.error = errorMessage(error)));
					}
				}
			};
			updateQueue = updateQueue.then(run, run);
			await updateQueue;
		}
	}

	async function handleFieldChange(field: string, val: string) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		if (val.trim() === '') {
			delete doc.data[field];
		} else {
			doc.data[field] = val;
		}
		if (doc.kind === 'w2' && field === 'employer_name') {
			doc.title = `W-2: ${val || 'Unnamed Employer'}`;
		} else if (doc.kind !== 'w2' && field === 'payer_name') {
			doc.title = `${doc.kind.toUpperCase()}: ${val || 'Unnamed Payer'}`;
		}
		await commitDocMutation(doc);
	}

	async function handleSaAccountTypeChange(
		kind: '1099-sa' | '5498-sa',
		selected: 'hsa' | 'archer_msa' | 'ma_msa'
	) {
		if (!editingDoc || editingDoc.kind !== kind) return;
		const doc = editingDoc;
		freshDocId = null;
		const prefix = kind === '5498-sa' ? 'box6' : 'box5';
		const rawKey = kind === '5498-sa' ? '6' : '5';
		doc.data[`${prefix}_hsa`] = selected === 'hsa' ? 'true' : 'false';
		doc.data[`${prefix}_archer_msa`] = selected === 'archer_msa' ? 'true' : 'false';
		doc.data[`${prefix}_ma_msa`] = selected === 'ma_msa' ? 'true' : 'false';
		delete doc.data[rawKey];
		await commitDocMutation(doc);
	}

	function saAccountTypeValue(doc: TaxDocument): 'hsa' | 'archer_msa' | 'ma_msa' {
		const prefix = doc.kind === '5498-sa' ? 'box6' : 'box5';
		if (doc.data[`${prefix}_archer_msa`] === 'true') return 'archer_msa';
		if (doc.data[`${prefix}_ma_msa`] === 'true') return 'ma_msa';
		return 'hsa';
	}

	async function handle1099RIraToggle(checked: boolean) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		doc.data.box7_ira_sep_simple = checked ? 'true' : 'false';
		if (!checked) {
			doc.data.is_conversion = 'false';
			doc.data.has_qcd = 'false';
			delete doc.data.qcd_amount;
		}
		await commitDocMutation(doc);
	}

	async function handle1099RQcdToggle(checked: boolean) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		doc.data.has_qcd = checked ? 'true' : 'false';
		if (checked) {
			if (doc.data.box7_ira_sep_simple !== 'true') {
				doc.data.box7_ira_sep_simple = 'true';
			}
			doc.data.is_conversion = 'false';
		} else {
			delete doc.data.qcd_amount;
		}
		await commitDocMutation(doc);
	}

	async function handle1099RConversionToggle(checked: boolean) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		doc.data.is_conversion = checked ? 'true' : 'false';
		if (checked && doc.data.box7_ira_sep_simple !== 'true') {
			doc.data.box7_ira_sep_simple = 'true';
		}
		await commitDocMutation(doc);
	}

	function show1099RForm8606Section(doc: TaxDocument | null): boolean {
		if (!doc || doc.kind.toLowerCase() !== '1099-r') return false;
		if (doc.data.is_conversion === 'true') return true;
		const code = doc.data.box7_code || '7';
		return (
			doc.data.box7_ira_sep_simple === 'true' &&
			['1', '2', '7', 'S'].includes(code) &&
			moneyToCents(doc.data.box1_gross ?? '0') > 0n
		);
	}

	function f8606FactIds(owner: 'taxpayer' | 'spouse', taxYear: number) {
		if (taxYear >= 2026) {
			return {
				contrib: `us.ira.${owner}.traditional_contribution`,
				priorBasis: `us.f8606.${owner}.l2`,
				yearEnd: `us.ira.${owner}.year_end_value`
			};
		}
		return {
			contrib: `us.ira_contributions.${owner}`,
			priorBasis: `us.ira.${owner}.prior_basis`,
			yearEnd: `us.ira.${owner}.year_end_value`
		};
	}

	let f8606Contrib = $state('');
	let f8606PriorBasis = $state('');
	let f8606YearEnd = $state('');
	let f8606PriorBasisSet = $state(false);
	let f8606YearEndSet = $state(false);
	let f8606ConvGross = $state('0.00');
	let f8606ConvTaxable = $state('0.00');
	let last1099RIraOwner = '';
	let lastSeen1099RIra: Record<string, unknown> = {};
	// eslint-disable-next-line svelte/prefer-svelte-reactivity -- intentionally non-reactive internal async write queue
	const f8606PendingWrites = new Map<string, string | null>();
	let f8606FlushPromise: Promise<void> | null = null;

	function flush1099RF8606Writes(): Promise<void> {
		if (f8606FlushPromise) return f8606FlushPromise;
		f8606FlushPromise = (async () => {
			try {
				while (f8606PendingWrites.size > 0) {
					let waited = 0;
					while (appState.interviewPending && waited < 5000) {
						await new Promise((r) => setTimeout(r, 20));
						waited += 20;
					}
					const batch = Array.from(f8606PendingWrites.entries());
					if (batch.length === 0) break;
					const ok =
						batch.length === 1
							? await appState.setFact(batch[0][0], batch[0][1])
							: await appState.setFacts(batch);
					for (const [k, v] of batch) {
						if (f8606PendingWrites.get(k) === v) {
							f8606PendingWrites.delete(k);
						}
					}
					if (!ok) break;
				}
			} finally {
				f8606FlushPromise = null;
			}
		})();
		return f8606FlushPromise;
	}

	$effect(() => {
		const doc = editingDoc;
		const shouldLoad =
			doc !== null &&
			doc.kind.toLowerCase() === '1099-r' &&
			show1099RForm8606Section(doc) &&
			doc.owner !== 'joint';
		void appState.deltaCounter;
		if (!shouldLoad || !doc) {
			return;
		}
		const owner: 'taxpayer' | 'spouse' = doc.owner === 'spouse' ? 'spouse' : 'taxpayer';
		if (owner !== last1099RIraOwner) {
			last1099RIraOwner = owner;
			lastSeen1099RIra = {};
			f8606Contrib = '';
			f8606PriorBasis = '';
			f8606YearEnd = '';
			f8606PriorBasisSet = false;
			f8606YearEndSet = false;
			f8606ConvGross = '0.00';
			f8606ConvTaxable = '0.00';
		}
		const ids = f8606FactIds(owner, appState.taxYear);
		const section = appState.isMock
			? 'deductions'
			: appState.taxYear >= 2026
				? 'adjustments'
				: 'federal';
		let cancelled = false;
		void Promise.all([
			appState.engine.getInterview({ section }).catch(() => appState.progressFederalPage),
			appState.engine.explain({ id: `us.f8606.${owner}.l16` }).catch(() => null),
			appState.engine.explain({ id: `us.f8606.${owner}.l18` }).catch(() => null)
		]).then(([page, grossExp, taxExp]) => {
			if (cancelled) return;
			const questions = page?.questions ?? appState.progressFederalPage?.questions ?? [];
			const readVal = (factId: string) => questions.find((q) => q.fact === factId)?.value;

			const contribVal = readVal(ids.contrib);
			const cKey = `${owner}:${ids.contrib}`;
			if (
				!f8606PendingWrites.has(ids.contrib) &&
				(!(cKey in lastSeen1099RIra) || lastSeen1099RIra[cKey] !== contribVal)
			) {
				lastSeen1099RIra[cKey] = contribVal;
				f8606Contrib = typeof contribVal === 'string' && contribVal.trim() !== '' ? contribVal : '';
			}

			const basisVal = readVal(ids.priorBasis);
			const bKey = `${owner}:${ids.priorBasis}`;
			if (
				!f8606PendingWrites.has(ids.priorBasis) &&
				(!(bKey in lastSeen1099RIra) || lastSeen1099RIra[bKey] !== basisVal)
			) {
				lastSeen1099RIra[bKey] = basisVal;
				if (typeof basisVal === 'string' && basisVal.trim() !== '') {
					f8606PriorBasis = basisVal;
					f8606PriorBasisSet = true;
				} else {
					f8606PriorBasis = '';
					f8606PriorBasisSet = false;
				}
			}

			const yeVal = readVal(ids.yearEnd);
			const yKey = `${owner}:${ids.yearEnd}`;
			if (
				!f8606PendingWrites.has(ids.yearEnd) &&
				(!(yKey in lastSeen1099RIra) || lastSeen1099RIra[yKey] !== yeVal)
			) {
				lastSeen1099RIra[yKey] = yeVal;
				if (typeof yeVal === 'string' && yeVal.trim() !== '') {
					f8606YearEnd = yeVal;
					f8606YearEndSet = true;
				} else {
					f8606YearEnd = '';
					f8606YearEndSet = false;
				}
			}

			f8606ConvGross = grossExp?.value ?? '0.00';
			f8606ConvTaxable = taxExp?.value ?? '0.00';
		});
		return () => {
			cancelled = true;
		};
	});

	async function handle1099RF8606Fact(
		owner: 'taxpayer' | 'spouse',
		field: 'contrib' | 'priorBasis' | 'yearEnd',
		val: string
	) {
		const ids = f8606FactIds(owner, appState.taxYear);
		const factId = ids[field];
		const allowExplicitZero = field === 'priorBasis' || field === 'yearEnd';
		const trimmed = val.trim();
		let normalized: string | null = null;
		if (trimmed !== '') {
			const cents = moneyToCents(trimmed);
			if (cents > 0n) {
				normalized = val;
			} else if (allowExplicitZero) {
				normalized = '0.00';
			} else {
				normalized = null;
			}
		}
		if (field === 'contrib') {
			f8606Contrib = normalized ?? '';
		} else if (field === 'priorBasis') {
			f8606PriorBasis = normalized ?? '';
			f8606PriorBasisSet = normalized !== null;
		} else {
			f8606YearEnd = normalized ?? '';
			f8606YearEndSet = normalized !== null;
		}
		lastSeen1099RIra[`${owner}:${factId}`] = normalized;
		f8606PendingWrites.set(factId, normalized);
		await flush1099RF8606Writes();
	}

	async function handle1099RSetZero(
		owner: 'taxpayer' | 'spouse',
		field: 'priorBasis' | 'yearEnd'
	) {
		await handle1099RF8606Fact(owner, field, '0.00');
	}

	async function handleToggle1099BReviewFlag(
		field: 'records_complete' | 'wash_sale_reviewed',
		checked: boolean
	) {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const doc = editingDoc;
		freshDocId = null;
		if (checked) {
			doc.data[field] = 'true';
		} else {
			delete doc.data[field];
		}
		await commitDocMutation(doc);
	}

	async function handle1099BEntryModeChange(mode: 'individual' | 'summary') {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const doc = editingDoc;
		freshDocId = null;
		doc.data.entry_mode = mode;
		await commitDocMutation(doc);
	}

	async function handle1099BTextChange(
		field: 'box1a_description' | 'box1b_date_acquired' | 'box1c_date_sold',
		rawVal: string
	) {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const doc = editingDoc;
		freshDocId = null;
		const normalized =
			field === 'box1b_date_acquired' || field === 'box1c_date_sold'
				? normalize1099BDateInput(rawVal)
				: rawVal.trim();
		if (normalized === '') {
			delete doc.data[field];
		} else {
			doc.data[field] = normalized;
		}
		await commitDocMutation(doc);
	}

	let lineDialogState = $state<{
		mode: 'add' | 'edit';
		lineIndex: number | null;
		initial: Form1099BLine;
	} | null>(null);
	let lineDialogBusy = $state(false);

	function makeBlank1099BLine(template?: Partial<Form1099BLine>): Form1099BLine {
		const isNoncovered =
			template?.box5_noncovered === 'true' || template?.box12_basis_reported === 'false';
		return {
			entry_mode: 'individual',
			box1a_description: '',
			box1b_date_acquired: '',
			box1c_date_sold: '',
			box1d_proceeds: '',
			box1e_basis: '',
			correct_basis: '',
			box1f_market_discount: '',
			box1g_wash_sale: '',
			box2_term: template?.box2_term || 'long',
			box4_withholding: '',
			box5_noncovered: isNoncovered ? 'true' : 'false',
			box12_basis_reported: isNoncovered ? 'false' : 'true'
		};
	}

	function openAdd1099BLineDialog() {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const lines = extract1099BLines(editingDoc.data);
		const lastLine = lines[lines.length - 1];
		lineDialogState = {
			mode: 'add',
			lineIndex: null,
			initial: makeBlank1099BLine(lastLine)
		};
	}

	function openEdit1099BLineDialog(idx: number) {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const lines = extract1099BLines(editingDoc.data);
		const target = lines[idx];
		if (!target) return;
		lineDialogState = {
			mode: 'edit',
			lineIndex: idx,
			initial: { ...target }
		};
	}

	async function handleSave1099BLine(savedLine: Form1099BLine, addAnother: boolean) {
		if (!editingDoc || editingDoc.kind !== '1099-b' || !lineDialogState) return;
		lineDialogBusy = true;
		try {
			const doc = editingDoc;
			const lines = extract1099BLines(doc.data);
			if (lineDialogState.mode === 'add' || lineDialogState.lineIndex === null) {
				lines.push(savedLine);
			} else if (lineDialogState.lineIndex >= 0 && lineDialogState.lineIndex < lines.length) {
				lines[lineDialogState.lineIndex] = savedLine;
			}
			const nextData = serialize1099BLinesToData(lines, {
				payer_name: doc.data.payer_name,
				records_complete: doc.data.records_complete,
				wash_sale_reviewed: doc.data.wash_sale_reviewed
			});
			doc.data = nextData;
			freshDocId = null;
			await commitDocMutation(doc);
			if (addAnother) {
				lineDialogState = {
					mode: 'add',
					lineIndex: null,
					initial: makeBlank1099BLine(savedLine)
				};
			} else {
				lineDialogState = null;
			}
		} finally {
			lineDialogBusy = false;
		}
	}

	async function handleRemove1099BLine(lineIdx: number) {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const doc = editingDoc;
		const lines = extract1099BLines(doc.data);
		if (lines.length <= 1) return;
		lines.splice(lineIdx, 1);
		doc.data = serialize1099BLinesToData(lines, {
			payer_name: doc.data.payer_name,
			records_complete: doc.data.records_complete,
			wash_sale_reviewed: doc.data.wash_sale_reviewed
		});
		freshDocId = null;
		lineDialogState = null;
		await commitDocMutation(doc);
	}

	function handleSaveAndAddAnother1099B() {
		openAdd1099BLineDialog();
	}

	async function handle1099BCoveredToggle(covered: boolean) {
		if (!editingDoc || editingDoc.kind !== '1099-b') return;
		const doc = editingDoc;
		freshDocId = null;
		if (covered) {
			doc.data.box12_basis_reported = 'true';
			delete doc.data.box5_noncovered;
		} else {
			doc.data.box12_basis_reported = 'false';
			doc.data.box5_noncovered = 'true';
			if (doc.data.box1e_basis && !doc.data.correct_basis) {
				if (!isBlankOrZeroMoney(doc.data.box1e_basis)) {
					doc.data.correct_basis = doc.data.box1e_basis;
				}
				delete doc.data.box1e_basis;
			}
		}
		await commitDocMutation(doc);
	}

	async function handleOptionalMoneyChange(field: string, val: string) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		if (isBlankOrZeroMoney(val)) {
			delete doc.data[field];
			await commitDocMutation(doc);
		} else {
			doc.data[field] = val;
			await commitDocMutation(doc);
		}
	}

	const requiresExplicitForeignTaxDisallowances = $derived(appState.taxYear <= 2025);

	const returnLevelForeignTaxDiagnostic = $derived(
		appState.diagnostics.find(
			(d) =>
				(d.severity === 'error' || d.severity === 'unsupported') &&
				(d.ids ?? []).some((id) => id.startsWith('us.foreign_tax.'))
		) ?? null
	);

	function showForeignTaxCreditabilitySection(doc: TaxDocument | null): boolean {
		if (!doc) return false;
		const kind = doc.kind.toLowerCase();
		if (kind !== '1099-div' && kind !== '1099-int') return false;
		const taxPaid = kind === '1099-div' ? doc.data.box7_foreign_tax : doc.data.box6_int_foreign_tax;
		return (
			!isBlankOrZeroMoney(taxPaid) ||
			editingAttentionBoxes.has('foreign-tax') ||
			Boolean(doc.data.foreign_tax_eligible?.trim()) ||
			Boolean(doc.data.foreign_tax_refundable_excess?.trim()) ||
			Boolean(doc.data.foreign_tax_related_payment?.trim())
		);
	}

	function hasNonZeroForeignTaxDisallowance(doc: TaxDocument | null): boolean {
		if (!doc) return false;
		return (
			!isBlankOrZeroMoney(doc.data.foreign_tax_refundable_excess) ||
			!isBlankOrZeroMoney(doc.data.foreign_tax_related_payment)
		);
	}

	function isForeignTaxStatementConfirmed(doc: TaxDocument | null): boolean {
		if (!doc) return false;
		if (doc.data.foreign_tax_eligible !== 'true') return false;
		if (!requiresExplicitForeignTaxDisallowances) return true;
		return (
			Boolean(doc.data.foreign_tax_refundable_excess?.trim()) &&
			Boolean(doc.data.foreign_tax_related_payment?.trim())
		);
	}

	async function handleConfirmForeignTaxEligible() {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		doc.data.foreign_tax_eligible = 'true';
		if (requiresExplicitForeignTaxDisallowances) {
			if (!doc.data.foreign_tax_refundable_excess?.trim()) {
				doc.data.foreign_tax_refundable_excess = '0.00';
			}
			if (!doc.data.foreign_tax_related_payment?.trim()) {
				doc.data.foreign_tax_related_payment = '0.00';
			}
		}
		await commitDocMutation(doc);
	}

	async function handleToggleForeignTaxEligible(checked: boolean) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		if (checked) {
			doc.data.foreign_tax_eligible = 'true';
		} else {
			delete doc.data.foreign_tax_eligible;
		}
		await commitDocMutation(doc);
	}

	async function handleBox12Change(index: number, part: 'code' | 'amount', rawVal: string) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		const { codeKey, amountKey } = box12KeysForIndex(index);
		if (part === 'code') {
			const normalized = rawVal.trim().toUpperCase();
			if (normalized === '') {
				delete doc.data[codeKey];
				if (isBlankOrZeroMoney(doc.data[amountKey])) {
					delete doc.data[amountKey];
				}
			} else {
				doc.data[codeKey] = normalized;
			}
		} else if (isBlankOrZeroMoney(rawVal) && !(doc.data[codeKey]?.trim())) {
			delete doc.data[amountKey];
		} else if (rawVal.trim() === '') {
			delete doc.data[amountKey];
		} else {
			doc.data[amountKey] = rawVal;
		}
		await commitDocMutation(doc);
	}

	async function handleRemoveBox12(index: number) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		const visibleCountBefore = w2Box12Rows.length;
		const persisted = extractBox12Entries(doc.data);
		const isPersisted = persisted.some((r) => r.index === index);
		minVisibleBox12Rows = Math.max(1, visibleCountBefore - 1);
		if (!isPersisted) {
			return;
		}
		const compacted = removeBox12AndCompact(doc.data, index);
		for (const key of Object.keys(doc.data)) {
			if (isBox12DataKey(key)) {
				delete doc.data[key];
			}
		}
		for (const [key, value] of Object.entries(compacted)) {
			if (isBox12DataKey(key)) {
				doc.data[key] = value;
			}
		}
		await commitDocMutation(doc);
	}

	function handleAddBox12Slot() {
		minVisibleBox12Rows = w2Box12Rows.length + 1;
	}

	function handleAddBox14Row() {
		pendingBox14Rows += 1;
	}

	async function handleBox14Change(index: number, part: 'label' | 'amount', rawVal: string) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		if ('14' in doc.data) {
			const legacyAmt = doc.data['14'];
			delete doc.data['14'];
			if (!doc.data['14.0.label']) doc.data['14.0.label'] = 'Other';
			if (!doc.data['14.0.amount'] && legacyAmt) doc.data['14.0.amount'] = legacyAmt;
		}
		const persistedBefore = extractBox14Entries(doc.data).some((r) => r.index === index);
		const labelKey = `14.${index}.label`;
		const amountKey = `14.${index}.amount`;
		if (part === 'label') {
			const trimmed = rawVal.trim();
			if (trimmed === '') delete doc.data[labelKey];
			else doc.data[labelKey] = trimmed;
		} else if (isBlankOrZeroMoney(rawVal)) {
			delete doc.data[amountKey];
		} else {
			doc.data[amountKey] = rawVal;
		}
		if (!doc.data[labelKey] && isBlankOrZeroMoney(doc.data[amountKey])) {
			delete doc.data[labelKey];
			delete doc.data[amountKey];
		} else if (!persistedBefore && pendingBox14Rows > 0) {
			pendingBox14Rows -= 1;
		}
		await commitDocMutation(doc);
	}

	async function handleRemoveBox14(index: number) {
		if (!editingDoc) return;
		const doc = editingDoc;
		freshDocId = null;
		const persisted = extractBox14Entries(doc.data);
		const isPersisted = persisted.some((r) => r.index === index);
		if (!isPersisted) {
			if (pendingBox14Rows > 0) pendingBox14Rows -= 1;
			return;
		}
		const remaining = persisted.filter((r) => r.index !== index);
		for (const key of Object.keys(doc.data)) {
			if (key === '14' || /^14\.\d+\.(label|amount)$/.test(key)) {
				delete doc.data[key];
			}
		}
		remaining.forEach((row, newIdx) => {
			if (row.label) doc.data[`14.${newIdx}.label`] = row.label;
			if (row.amount) doc.data[`14.${newIdx}.amount`] = row.amount;
		});
		await commitDocMutation(doc);
	}

	async function handleAddDocument(
		kind: SupportedDocKind,
		initialMode: 'manual' | 'import' = 'manual'
	) {
		await updateQueue;
		const initialByKind: Record<SupportedDocKind, Record<string, string>> = {
			w2: {
				employer_name: 'New Employer Corp',
				employer_ein: '',
				wages_tips: '0.00',
				fed_withholding: '0.00',
				ss_wages: '0.00',
				ss_tax: '0.00',
				medicare_wages: '0.00',
				medicare_tax: '0.00',
				state: 'CA',
				state_wages: '0.00',
				state_withholding: '0.00'
			},
			'1099-int': { payer_name: 'New Financial Institution', box1_interest: '0.00' },
			'1099-div': {
				payer_name: 'New Financial Institution',
				box1a_ordinary_dividends: '0.00',
				box1b_qualified_dividends: '0.00'
			},
			'1099-b': {
				payer_name: 'Brokerage Firm',
				entry_mode: 'individual',
				box1d_proceeds: '0.00',
				box1e_basis: '0.00',
				box2_term: 'long',
				box4_withholding: '0.00',
				box12_basis_reported: 'true'
			},
			'1099-nec': {
				payer_name: 'Client / Business Payer',
				box1_compensation: '0.00',
				box4_withholding: '0.00'
			},
			'1099-misc': {
				payer_name: 'New Payer',
				box1_rents: '0.00',
				box4_withholding: '0.00'
			},
			'1099-k': {
				payer_name: 'Payment Settlement Entity',
				box1a_gross_payment_card: '0.00',
				box4_withholding: '0.00'
			},
			'1099-r': {
				payer_name: 'Retirement Plan Custodian',
				box1_gross: '0.00',
				box2a_taxable: '0.00',
				box4_withholding: '0.00',
				box7_code: '7',
				box7_ira_sep_simple: 'false'
			},
			'1099-g': { box1_unemployment: '0.00', box4_withholding: '0.00' },
			'ssa-1099': { box5_net_benefits: '0.00', box6_withholding: '0.00' },
			w2g: {
				payer_name: 'Payer / Casino',
				box1_winnings: '0.00',
				box4_withholding: '0.00'
			},
			'1098': {
				payer_name: 'Mortgage Lender',
				box1_mortgage_interest: '0.00',
				box2_mortgage_principal: '0.00'
			},
			'1098-e': {
				payer_name: 'Student Loan Servicer',
				box1_student_loan_interest: '0.00'
			},
			'1098-t': {
				payer_name: 'Educational Institution',
				box1_tuition_paid: '0.00',
				box5_scholarships: '0.00'
			},
			'1099-sa': {
				payer_name: 'HSA Trustee',
				box1_hsa_distribution: '0.00',
				box3_hsa_dist_code: '1',
				box5_hsa: 'true'
			},
			'5498-sa': {
				payer_name: 'HSA Trustee',
				box2_hsa_contributions: '0.00',
				box6_hsa: 'true'
			}
		};

		const initialData = initialByKind[kind];
		await appState.addDocument({
			kind,
			data: appState.isMock ? initialData : toBoxes(initialData)
		});
		editEpoch += 1;
		await loadDocs();
		appState.activeDocumentsSection = categoryForKind(kind);
		const added = documents[documents.length - 1];
		editingDocId = added ? added.id : null;
		freshDocId = added ? added.id : null;
		entryMode = initialMode;
		importNotice = '';
	}

	function openDocumentEditor(docId: string, boxKey: string | null = null) {
		const target = documents.find((d) => d.id === docId);
		if (target && target.kind.toLowerCase() === 'capital-sale') {
			appState.openGuidedTopic('income', 'investments', appState.isMock ? 'income' : 'federal');
			return;
		}
		editingDocId = docId;
		freshDocId = null;
		entryMode = 'manual';
		importNotice = '';
		highlightedBoxKey = boxKey;
	}

	async function closeDocumentEditor() {
		await updateQueue;
		editingDocId = null;
		freshDocId = null;
		entryMode = 'manual';
		highlightedBoxKey = null;
		userPickedTab = true;
		categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
	}

	async function handleDeleteDocument(docId: string) {
		const wasEditing = editingDocId === docId;
		await updateQueue;
		await appState.removeDocument({ doc_id: docId });
		editEpoch += 1;
		await loadDocs();
		if (wasEditing) {
			editingDocId = null;
			freshDocId = null;
			entryMode = 'manual';
			userPickedTab = true;
			categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
		} else if (visibleDocs.length === 0) {
			userPickedTab = false;
			categoryTab = 'add';
		}
	}

	function openConsolidatedImport() {
		editingDocId = null;
		freshDocId = null;
		consolidatedOwner = 'taxpayer';
		consolidatedImportMode = true;
		importNotice = '';
		highlightedBoxKey = null;
	}

	function closeConsolidatedImport() {
		consolidatedImportMode = false;
		userPickedTab = true;
		categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
	}

	async function handleInlineImported(info: {
		source: 'ai' | 'pdf' | 'csv';
		count: number;
		kinds?: string[];
	}) {
		const wasConsolidated = consolidatedImportMode;
		consolidatedImportMode = false;
		if (freshDocId && freshDocId === editingDocId) {
			await appState.removeDocument({ doc_id: freshDocId });
			freshDocId = null;
		}
		editEpoch += 1;
		await loadDocs();
		if (info.source === 'csv') {
			editingDocId = null;
			entryMode = 'manual';
			userPickedTab = true;
			categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
			importNotice = `Imported ${info.count} brokerage lot(s) into Schedule D.`;
			return;
		}
		if (info.count > 1 || wasConsolidated) {
			editingDocId = null;
			entryMode = 'manual';
			userPickedTab = true;
			categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
			const uniqueKinds = Array.from(
				new Set((info.kinds ?? []).map((k) => k.trim().toUpperCase()).filter(Boolean))
			);
			const kindsSummary = uniqueKinds.length > 0 ? ` (${uniqueKinds.join(', ')})` : '';
			importNotice = `Imported ${info.count} ${info.count === 1 ? 'document' : 'documents'}${kindsSummary}. Click any form below to review or edit its boxes.`;
			return;
		}
		const latest = visibleDocs[visibleDocs.length - 1];
		if (latest && info.count > 0) {
			editingDocId = latest.id;
			entryMode = 'manual';
			importNotice = `Imported ${info.count} document(s). Review the extracted boxes below.`;
		} else {
			editingDocId = null;
			entryMode = 'manual';
			userPickedTab = true;
			categoryTab = visibleDocs.length > 0 ? 'list' : 'add';
			importNotice = 'Import applied to your return.';
		}
	}
</script>

<div class="docs-page">
	{#if !editingDoc && !consolidatedImportMode}
		<header class="docs-header">
			<div class="header-copy">
				<h2 class="page-title">
					{#if activeSection === 'income'}
						Income Documents
					{:else if activeSection === 'deductions'}
						Deductions &amp; Credits Documents
					{:else}
						AI &amp; File Imports
					{/if}
				</h2>
				<p class="page-subtitle">
					{#if activeSection === 'income'}
						Add and edit your W-2s, 1099s, brokerage statements, retirement distributions, and other income forms.
					{:else if activeSection === 'deductions'}
						Add mortgage interest (1098), student loan (1098-E), tuition (1098-T), and HSA (1099-SA / 5498-SA) statements.
					{:else}
						Import tax statements using your own AI account, brokerage 1099-B CSVs, prior-year returns, or local PDFs.
					{/if}
				</p>
			</div>
		</header>
	{/if}

	{#if activeSection === 'import'}
		<ImportPanels />
	{:else if consolidatedImportMode}
		<section class="editor-page" aria-label="Consolidated Brokerage 1099 Import">
			<div class="editor-topbar">
				<button type="button" class="btn-back" onclick={closeConsolidatedImport}>
					<Icon name="arrowLeft" size={14} />
					<span>Back to Income Documents</span>
				</button>
			</div>

			<div class="editor-header-block">
				<div class="paper-header editor-heading-bar">
					<div class="form-title-badge">
						<span class="form-code">Consolidated 1099</span>
						<span class="form-year">
							Multi-form Brokerage Statement ({appState.taxYear})
						</span>
					</div>
				</div>

				{#if showOwnerControl}
					<div class="editor-controls-bar">
						<div class="doc-owner-row">
							<label for="consolidated-owner-select" class="doc-owner-label">Belongs to</label>
							<select
								id="consolidated-owner-select"
								class="doc-owner-select"
								bind:value={consolidatedOwner}
							>
								<option value="taxpayer">{ownerOptionLabel('taxpayer')}</option>
								<option value="spouse">{ownerOptionLabel('spouse')}</option>
								<option value="joint">{ownerOptionLabel('joint')}</option>
							</select>
						</div>
					</div>
				{/if}
			</div>

			<ImportPanels
				focusKind="consolidated-1099"
				focusLabel="Consolidated 1099"
				defaultOwner={consolidatedOwner}
				ownerLabels={{
					taxpayer: ownerOptionLabel('taxpayer'),
					spouse: ownerOptionLabel('spouse'),
					joint: ownerOptionLabel('joint')
				}}
				onImported={handleInlineImported}
			/>
		</section>
	{:else if editingDoc}
		<!-- Dedicated Form Entry / Ingestion Page -->
		<section class="editor-page" aria-label="Document Ingestion and Editor">
			<div class="editor-topbar">
				<button type="button" class="btn-back" onclick={closeDocumentEditor}>
					<Icon name="arrowLeft" size={14} />
					<span>Back to {activeSection === 'income' ? 'Income Documents' : 'Deductions & Credits'}</span>
				</button>
			</div>

			<div class="editor-header-block">
				<div class="paper-header editor-heading-bar">
					<div class="form-title-badge">
						<span class="form-code">
							Form {editingMeta?.code ?? editingDoc.kind.toUpperCase()}
						</span>
						<span class="form-year">
							{editingMeta?.name ?? 'Information Return'} ({appState.taxYear})
						</span>
					</div>
				</div>

				<div class="editor-controls-bar">
					{#if showOwnerControl}
						<div class="doc-owner-row">
							<label for="doc-owner-select" class="doc-owner-label">Belongs to</label>
							<select
								id="doc-owner-select"
								class="doc-owner-select"
								value={editingDoc.owner || 'taxpayer'}
								onchange={(e) => handleOwnerChange((e.currentTarget as HTMLSelectElement).value)}
							>
								{#each ownerOptionsForKind(editingDoc.kind, editingDoc.owner) as opt (opt.value)}
									<option value={opt.value}>{opt.label}</option>
								{/each}
							</select>
						</div>
					{/if}

					<div class="entry-mode-tabs" role="tablist" aria-label="Document Entry Method">
						<button
							type="button"
							role="tab"
							class="entry-mode-tab"
							class:active={entryMode === 'manual'}
							aria-selected={entryMode === 'manual'}
							onclick={() => (entryMode = 'manual')}
						>
							<Icon name="edit" size={14} />
							<span>Enter boxes manually</span>
						</button>
						<button
							type="button"
							role="tab"
							class="entry-mode-tab"
							class:active={entryMode === 'import'}
							aria-selected={entryMode === 'import'}
							onclick={() => (entryMode = 'import')}
						>
							<Icon name="sparkles" size={14} />
							<span>Import with AI / File</span>
						</button>
					</div>
				</div>
			</div>

			{#if importNotice}
				<p class="import-notice-banner" role="status" aria-live="polite">{importNotice}</p>
			{/if}

			{#if editingDocIssues.length > 0}
				<div class="doc-attention-banner" role="region" aria-label="Document items needing attention">
					<div class="doc-attention-head">
						<ProgressDot status="attention" />
						<span class="doc-attention-title">
							Needs attention in {editingDoc.title} ({editingDocIssues.length}
							{editingDocIssues.length === 1 ? 'item' : 'items'})
						</span>
					</div>
					<ul class="doc-attention-list">
						{#each editingDocIssues as issue, idx (idx)}
							<li class="doc-attention-item">
								<span class="doc-attention-msg">
									{#if issue.fieldLabel}
										<strong>{issue.fieldLabel}:</strong>
									{/if}
									{sanitizeDiagnosticMessage(issue.diagnostic.message)}
								</span>
								{#if issue.boxKey}
									<button
										type="button"
										class="btn-attention-jump"
										onclick={() => jumpToEditorBox(issue.boxKey)}
									>
										Go to {issue.fieldLabel ?? 'field'} →
									</button>
								{/if}
							</li>
						{/each}
					</ul>
				</div>
			{/if}

			{#if entryMode === 'import'}
				<ImportPanels
					focusKind={editingDoc.kind}
					focusLabel={editingMeta?.code ?? editingDoc.kind.toUpperCase()}
					defaultOwner={(editingDoc.owner || 'taxpayer') as DocumentOwner}
					ownerLabels={{
						taxpayer: ownerOptionLabel('taxpayer'),
						spouse: ownerOptionLabel('spouse'),
						joint: ownerOptionLabel('joint')
					}}
					onImported={handleInlineImported}
				/>
			{:else if editingDoc.kind === 'w2'}
				<!-- Compact Flattened Form W-2 Layout -->
				<div
					class="paper-w2-card"
					bind:this={editorFormRoot}
					use:highlightAttentionBoxes={{ keys: editingAttentionBoxes, focusKey: highlightedBoxKey }}
				>
					<div class="form-section">
						<h3 class="form-section-title">Employee &amp; Employer</h3>
						<div class="w2-identity-grid">
							<div class="box box-a">
								{@render boxHeader(editingDoc.kind, "a", "a", "Employee's SSN")}
								<input type="text" class="box-input" aria-label="Employee's SSN (masked)" value="***-**-**** (Masked)" disabled />
							</div>

							<div class="box box-b">
								{@render boxHeader(editingDoc.kind, "b", "b", "Employer EIN")}
								<input
									type="text"
									class="box-input"
									class:box-input-warning={w2EinStatus === 'blank'}
									class:box-input-error={w2EinStatus === 'invalid'}
									aria-label="Employer EIN"
									aria-invalid={w2EinStatus === 'invalid' ? 'true' : undefined}
									aria-describedby={w2EinHint ? 'w2-ein-hint' : undefined}
									value={einDraft}
									placeholder="XX-XXXXXXX"
									oninput={(e) => {
										einDraft = (e.target as HTMLInputElement).value;
									}}
									onchange={(e) => {
										const formatted = formatEmployerEin((e.target as HTMLInputElement).value);
										einDraft = formatted;
										lastSyncedEinValue = formatted;
										void handleFieldChange('employer_ein', formatted);
									}}
								/>
								{#if w2EinHint}
									<p
										id="w2-ein-hint"
										class="w2-field-hint"
										class:w2-field-hint-warning={w2EinStatus === 'blank'}
										class:w2-field-hint-error={w2EinStatus === 'invalid'}
										role={w2EinStatus === 'invalid' ? 'alert' : undefined}
									>
										{w2EinHint}
									</p>
								{/if}
							</div>

							<div class="box box-c">
								{@render boxHeader(editingDoc.kind, "c", "c", "Employer's name, address, and ZIP code")}
								<input
									type="text"
									class="box-input"
									aria-label="Employer's name, address, and ZIP code"
									value={editingDoc.data.employer_name || ''}
									placeholder="Employer Name & Address"
									onchange={(e) => handleFieldChange('employer_name', (e.target as HTMLInputElement).value)}
								/>
							</div>
						</div>
					</div>

					<div class="form-section">
						<h3 class="form-section-title">Federal Wages &amp; Withholding</h3>
						<div class="w2-grid">
							<div class="box box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Wages, tips, other compensation")}
								<MoneyInput
									value={editingDoc.data.wages_tips}
									onchange={(val) => handleFieldChange('wages_tips', val)}
								/>
							</div>

							<div class="box box-2">
								{@render boxHeader(editingDoc.kind, "2", "2", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.fed_withholding}
									onchange={(val) => handleFieldChange('fed_withholding', val)}
								/>
							</div>

							<div class="box box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", "Social security wages")}
								<MoneyInput
									value={editingDoc.data.ss_wages}
									onchange={(val) => handleFieldChange('ss_wages', val)}
								/>
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Social security tax withheld")}
								<MoneyInput
									value={editingDoc.data.ss_tax}
									onchange={(val) => handleFieldChange('ss_tax', val)}
								/>
							</div>

							<div class="box box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", "Medicare wages and tips")}
								<MoneyInput
									value={editingDoc.data.medicare_wages}
									onchange={(val) => handleFieldChange('medicare_wages', val)}
								/>
							</div>

							<div class="box box-6">
								{@render boxHeader(editingDoc.kind, "6", "6", "Medicare tax withheld")}
								<MoneyInput
									value={editingDoc.data.medicare_tax}
									onchange={(val) => handleFieldChange('medicare_tax', val)}
								/>
							</div>

							<div class="box box-7">
								{@render boxHeader(editingDoc.kind, "7", "7", "Social security tips")}
								<MoneyInput
									ariaLabel="Box 7 Social security tips"
									value={editingDoc.data.box7_ss_tips || ''}
									onchange={(val) => handleOptionalMoneyChange('box7_ss_tips', val)}
								/>
							</div>

							<div class="box box-8">
								{@render boxHeader(editingDoc.kind, "8", "8", "Allocated tips")}
								<MoneyInput
									ariaLabel="Box 8 Allocated tips"
									value={editingDoc.data.box8_allocated_tips || ''}
									onchange={(val) => handleOptionalMoneyChange('box8_allocated_tips', val)}
								/>
							</div>

							<div class="box box-10">
								{@render boxHeader(editingDoc.kind, "10", "10", "Dependent care benefits")}
								<MoneyInput
									ariaLabel="Box 10 Dependent care benefits"
									value={editingDoc.data.box10_dependent_care || ''}
									onchange={(val) => handleOptionalMoneyChange('box10_dependent_care', val)}
								/>
							</div>

							<div class="box box-11">
								{@render boxHeader(editingDoc.kind, "11", "11", "Nonqualified plans")}
								<MoneyInput
									ariaLabel="Box 11 Nonqualified plans"
									value={editingDoc.data.box11_nonqualified_plans || ''}
									onchange={(val) => handleOptionalMoneyChange('box11_nonqualified_plans', val)}
								/>
							</div>
						</div>
					</div>

					<div class="form-section">
						<div class="box box-13">
							{@render boxHeader(editingDoc.kind, "13", "13", "Check all that apply on your Form W-2")}
							<div class="w2-box13-row">
								<label class="box-check-row">
									<input
										type="checkbox"
										class="t4a-checkbox"
										checked={editingDoc.data.box13_statutory === 'true'}
										onchange={(e) =>
											handleFieldChange('box13_statutory', (e.target as HTMLInputElement).checked ? 'true' : '')}
									/>
									<span>Statutory employee</span>
								</label>

								<label class="box-check-row">
									<input
										type="checkbox"
										class="t4a-checkbox"
										checked={editingDoc.data.box13_retirement === 'true'}
										onchange={(e) =>
											handleFieldChange('box13_retirement', (e.target as HTMLInputElement).checked ? 'true' : 'false')}
									/>
									<span>Retirement plan</span>
								</label>

								<label class="box-check-row">
									<input
										type="checkbox"
										class="t4a-checkbox"
										checked={editingDoc.data.box13_sick_pay === 'true'}
										onchange={(e) =>
											handleFieldChange('box13_sick_pay', (e.target as HTMLInputElement).checked ? 'true' : '')}
									/>
									<span>Third-party sick pay</span>
								</label>
							</div>
						</div>
					</div>

					<div class="form-section" data-attention-box="box-12">
						<div class="form-section-head">
							<div class="section-title-with-info">
								<h3 class="form-section-title">Box 12 — Codes</h3>
								{#if getBoxHelp('w2', '12')}
									{@const h = getBoxHelp('w2', '12')!}
									<InfoPopover
										id="w2-12"
										label="Box 12 Codes"
										summary={h.summary}
										example={h.example}
										formNote={h.formNote}
									/>
								{/if}
							</div>
							<button type="button" class="btn-inline-add" onclick={handleAddBox12Slot}>
								+ Add Box 12 item
							</button>
						</div>
						<div class="w2-box12-grid">
							{#each w2Box12Rows as row (row.index)}
								{@const currentCode = row.code.toUpperCase()}
								{@const currentAmount = row.amount}
								{@const isFixed = row.index < W2_BOX12_FIXED_SLOTS.length}
								{@const fixedSlot = isFixed ? W2_BOX12_FIXED_SLOTS[row.index] : null}
								<div
									class="w2-box12-row"
									data-testid={fixedSlot ? `w2-box12${fixedSlot}` : `w2-box12-${row.index}`}
								>
									<span class="box-num">{row.slotLabel}</span>
									<select
										class="box-input w2-code-select"
										aria-label={fixedSlot ? `Box 12${fixedSlot} code` : `Box 12 item ${row.index + 1} code`}
										value={currentCode}
										onchange={(e) => handleBox12Change(row.index, 'code', (e.target as HTMLSelectElement).value)}
									>
										<option value="">Code…</option>
										{#if currentCode && !W2_BOX12_CODE_SET.has(currentCode)}
											<option value={currentCode}>{currentCode} — Other code</option>
										{/if}
										{#each W2_BOX12_CODES as item (item.code)}
											<option value={item.code}>{item.label}</option>
										{/each}
									</select>
									<div class="w2-box12-amount">
										<MoneyInput
											ariaLabel={fixedSlot ? `Box 12${fixedSlot} amount` : `Box 12 item ${row.index + 1} amount`}
											value={currentAmount}
											onchange={(val) => handleBox12Change(row.index, 'amount', val)}
										/>
									</div>
									{#if w2Box12Rows.length > 1 || currentCode !== '' || !isBlankOrZeroMoney(currentAmount)}
										<button
											type="button"
											class="btn-row-remove"
											aria-label={fixedSlot ? `Remove Box 12${fixedSlot}` : `Remove Box 12 item ${row.index + 1}`}
											title={fixedSlot ? `Remove Box 12${fixedSlot}` : `Remove Box 12 item ${row.index + 1}`}
											onclick={() => handleRemoveBox12(row.index)}
										>
											<Icon name="trash" size={14} />
										</button>
									{/if}
								</div>
							{/each}
						</div>
					</div>

					<div class="form-section" data-attention-box="box-14">
						<div class="form-section-head">
							<div class="section-title-with-info">
								<h3 class="form-section-title">Box 14 — Other</h3>
								{#if getBoxHelp('w2', '14')}
									{@const h = getBoxHelp('w2', '14')!}
									<InfoPopover
										id="w2-14"
										label="Box 14 Other"
										summary={h.summary}
										example={h.example}
										formNote={h.formNote}
									/>
								{/if}
							</div>
							<button type="button" class="btn-inline-add" onclick={handleAddBox14Row}>
								+ Add Box 14 item
							</button>
						</div>
						{#if w2Box14Rows.length === 0}
							<p class="w2-section-note">
								Add any Box 14 items printed on your W-2 (such as VPDI, CA SDI, union dues, or 414(h) contributions).
							</p>
						{:else}
							<div class="w2-box14-list">
								{#each w2Box14Rows as row (row.index)}
									<div class="w2-box14-row" data-testid={`w2-box14-${row.index}`}>
										<span class="box-num">14</span>
										<input
											type="text"
											class="box-input w2-box14-label"
											aria-label={`Box 14 item ${row.index + 1} description`}
											placeholder="e.g. VPDI, CA SDI, Union dues"
											value={row.label}
											onchange={(e) => handleBox14Change(row.index, 'label', (e.target as HTMLInputElement).value)}
										/>
										<div class="w2-box14-amount">
											<MoneyInput
												ariaLabel={`Box 14 item ${row.index + 1} amount`}
												value={row.amount}
												onchange={(val) => handleBox14Change(row.index, 'amount', val)}
											/>
										</div>
										<button
											type="button"
											class="btn-row-remove"
											aria-label={`Remove Box 14 item ${row.index + 1}`}
											title={`Remove Box 14 item ${row.index + 1}`}
											onclick={() => handleRemoveBox14(row.index)}
										>
											<Icon name="trash" size={14} />
										</button>
									</div>
								{/each}
							</div>
							<p class="w2-section-note">
								Enter each label exactly as printed on your W-2. Recognized items (such as California VPDI) are applied automatically; any others are flagged in Review &amp; Audit.
							</p>
						{/if}
					</div>

					<div class="form-section">
						<h3 class="form-section-title">State &amp; Local Tax</h3>
						<div class="w2-state-grid">
							<div class="box box-15">
								{@render boxHeader(editingDoc.kind, "15", "15", "State")}
								<input
									type="text"
									class="box-input"
									aria-label="Box 15 State (2-letter code)"
									value={editingDoc.data.state || 'CA'}
									maxlength="2"
									onchange={(e) => handleFieldChange('state', (e.target as HTMLInputElement).value.toUpperCase())}
								/>
							</div>

							<div class="box box-16">
								{@render boxHeader(editingDoc.kind, "16", "16", "State wages, tips, etc.")}
								<MoneyInput
									value={editingDoc.data.state_wages || editingDoc.data.wages_tips}
									onchange={(val) => handleFieldChange('state_wages', val)}
								/>
							</div>

							<div class="box box-17">
								{@render boxHeader(editingDoc.kind, "17", "17", "State income tax")}
								<MoneyInput
									value={editingDoc.data.state_withholding}
									onchange={(val) => handleFieldChange('state_withholding', val)}
								/>
							</div>
						</div>

						<div class="w2-local-grid">
							<div class="box box-18">
								{@render boxHeader(editingDoc.kind, "18", "18", "Local wages, tips, etc.")}
								<MoneyInput
									ariaLabel="Box 18 Local wages, tips, etc."
									value={editingDoc.data.local_wages || ''}
									onchange={(val) => handleOptionalMoneyChange('local_wages', val)}
								/>
							</div>

							<div class="box box-19">
								{@render boxHeader(editingDoc.kind, "19", "19", "Local income tax")}
								<MoneyInput
									ariaLabel="Box 19 Local income tax"
									value={editingDoc.data.local_withholding || ''}
									onchange={(val) => handleOptionalMoneyChange('local_withholding', val)}
								/>
							</div>

							<div class="box box-20">
								{@render boxHeader(editingDoc.kind, "20", "20", "Locality name")}
								<input
									type="text"
									class="box-input"
									aria-label="Box 20 Locality name"
									placeholder="e.g. NYC, Yonkers"
									value={editingDoc.data.locality || ''}
									onchange={(e) => handleFieldChange('locality', (e.target as HTMLInputElement).value)}
								/>
							</div>
						</div>
					</div>
				</div>
			{:else if editingDoc.kind === '1099-div'}
				<!-- Compact Flattened Form 1099-DIV Layout -->
				<div
					class="paper-w2-card"
					bind:this={editorFormRoot}
					use:highlightAttentionBoxes={{ keys: editingAttentionBoxes, focusKey: highlightedBoxKey }}
				>
					<div class="form-section">
						<h3 class="form-section-title">Payer &amp; Dividends</h3>
						<div class="w2-grid">
							<div class="box payer-box" data-attention-box="payer">
								<div class="box-label-row">
									<span class="box-label">Payer / Filer / Lender name</span>
								</div>
								<input
									type="text"
									class="box-input"
									aria-label="Payer / Filer / Lender name"
									value={editingDoc.data.payer_name || ''}
									placeholder="Institution or Payer Name"
									onchange={(e) => handleFieldChange('payer_name', (e.target as HTMLInputElement).value)}
								/>
							</div>

							<div class="box box-1a" data-attention-box="box-1a">
								{@render boxHeader(editingDoc.kind, "1a", "1a", "Total ordinary dividends")}
								<MoneyInput
									ariaLabel="Box 1a Total ordinary dividends"
									value={editingDoc.data.box1a_ordinary_dividends}
									onchange={(val) => handleFieldChange('box1a_ordinary_dividends', val)}
								/>
							</div>

							<div class="box box-1b" data-attention-box="box-1b">
								{@render boxHeader(editingDoc.kind, "1b", "1b", "Qualified dividends")}
								<MoneyInput
									ariaLabel="Box 1b Qualified dividends"
									value={editingDoc.data.box1b_qualified_dividends}
									onchange={(val) => handleFieldChange('box1b_qualified_dividends', val)}
								/>
								<p class="box-hint">Already included in Box 1a (subset, not added on top).</p>
							</div>

							<div class="box box-2a" data-attention-box="box-2a">
								{@render boxHeader(editingDoc.kind, "2a", "2a", "Total capital gain distributions")}
								<MoneyInput
									ariaLabel="Box 2a Total capital gain distributions"
									value={editingDoc.data.box2a_cap_gain_dist}
									onchange={(val) => handleFieldChange('box2a_cap_gain_dist', val)}
								/>
							</div>

							<div class="box box-4" data-attention-box="box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									ariaLabel="Box 4 Federal income tax withheld"
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-5" data-attention-box="box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", "Section 199A dividends")}
								<MoneyInput
									ariaLabel="Box 5 Section 199A dividends"
									value={editingDoc.data.box5_section_199a || ''}
									onchange={(val) => handleOptionalMoneyChange('box5_section_199a', val)}
								/>
							</div>

							<div class="box box-7" data-attention-box="box-7">
								{@render boxHeader(editingDoc.kind, "7", "7", "Foreign tax paid")}
								<MoneyInput
									ariaLabel="Box 7 Foreign tax paid"
									value={editingDoc.data.box7_foreign_tax || ''}
									onchange={(val) => handleOptionalMoneyChange('box7_foreign_tax', val)}
								/>
							</div>
						</div>
					</div>

					{#if showForeignTaxCreditabilitySection(editingDoc)}
						{@render foreignTaxCreditabilitySection(editingDoc)}
					{/if}

					<div class="form-section">
						<h3 class="form-section-title">Capital Gain Subsets, Exempt Dividends &amp; Foreign Country</h3>
						<div class="w2-grid">
							<div class="box box-2b" data-attention-box="box-2b">
								{@render boxHeader(editingDoc.kind, "2b", "2b", "Unrecaptured Sec. 1250 gain")}
								<MoneyInput
									ariaLabel="Box 2b Unrecaptured section 1250 gain"
									value={editingDoc.data.box2b_unrecap_1250 || ''}
									onchange={(val) => handleOptionalMoneyChange('box2b_unrecap_1250', val)}
								/>
							</div>

							<div class="box box-2c" data-attention-box="box-2c">
								{@render boxHeader(editingDoc.kind, "2c", "2c", "Section 1202 gain")}
								<MoneyInput
									ariaLabel="Box 2c Section 1202 gain"
									value={editingDoc.data.box2c_section_1202 || ''}
									onchange={(val) => handleOptionalMoneyChange('box2c_section_1202', val)}
								/>
							</div>

							<div class="box box-2d" data-attention-box="box-2d">
								{@render boxHeader(editingDoc.kind, "2d", "2d", "Collectibles (28%) gain")}
								<MoneyInput
									ariaLabel="Box 2d Collectibles (28%) gain"
									value={editingDoc.data.box2d_collectibles || ''}
									onchange={(val) => handleOptionalMoneyChange('box2d_collectibles', val)}
								/>
							</div>

							<div class="box box-12" data-attention-box="box-12">
								{@render boxHeader(editingDoc.kind, "12", "12", "Exempt-interest dividends")}
								<MoneyInput
									ariaLabel="Box 12 Exempt-interest dividends"
									value={editingDoc.data.box12_exempt_interest_div || ''}
									onchange={(val) => handleOptionalMoneyChange('box12_exempt_interest_div', val)}
								/>
							</div>

							<div class="box box-13" data-attention-box="box-13">
								{@render boxHeader(editingDoc.kind, "13", "13", "Private activity bond dividends")}
								<MoneyInput
									ariaLabel="Box 13 Private activity bond dividends"
									value={editingDoc.data.box13_private_activity_div || ''}
									onchange={(val) => handleOptionalMoneyChange('box13_private_activity_div', val)}
								/>
							</div>

							<div class="box box-8" data-attention-box="box-8">
								{@render boxHeader(editingDoc.kind, "8", "8", "Foreign country or U.S. possession")}
								<input
									type="text"
									class="box-input"
									aria-label="Box 8 Foreign country or U.S. possession"
									placeholder="e.g. Various / RIC"
									value={editingDoc.data.box8_foreign_country || ''}
									onchange={(e) => handleFieldChange('box8_foreign_country', (e.target as HTMLInputElement).value)}
								/>
							</div>
						</div>
					</div>

					<div class="form-section">
						<button
							type="button"
							class="div-extra-summary"
							aria-expanded={divExtraBoxesOpen}
							onclick={() => (divExtraBoxesOpen = !divExtraBoxesOpen)}
						>
							<span class="div-extra-chevron" aria-hidden="true">{divExtraBoxesOpen ? '▾' : '▸'}</span>
							<span>Additional &amp; State Boxes (2e–3, 6, 9–11, 14–16)</span>
						</button>
						{#if divExtraBoxesOpen}
							<div class="div-extra-body">
								<div class="w2-grid">
									<div class="box box-2e" data-attention-box="box-2e">
										{@render boxHeader(editingDoc.kind, "2e", "2e", "Section 897 ordinary dividends")}
										<MoneyInput
											ariaLabel="Box 2e Section 897 ordinary dividends"
											value={editingDoc.data.box2e_section_897_ordinary || ''}
											onchange={(val) => handleOptionalMoneyChange('box2e_section_897_ordinary', val)}
										/>
									</div>

									<div class="box box-2f" data-attention-box="box-2f">
										{@render boxHeader(editingDoc.kind, "2f", "2f", "Section 897 capital gain")}
										<MoneyInput
											ariaLabel="Box 2f Section 897 capital gain"
											value={editingDoc.data.box2f_section_897_cap_gain || ''}
											onchange={(val) => handleOptionalMoneyChange('box2f_section_897_cap_gain', val)}
										/>
									</div>

									<div class="box box-3" data-attention-box="box-3">
										{@render boxHeader(editingDoc.kind, "3", "3", "Nondividend distributions")}
										<MoneyInput
											ariaLabel="Box 3 Nondividend distributions"
											value={editingDoc.data.box3_nondividend_dist || ''}
											onchange={(val) => handleOptionalMoneyChange('box3_nondividend_dist', val)}
										/>
									</div>

									<div class="box box-6" data-attention-box="box-6">
										{@render boxHeader(editingDoc.kind, "6", "6", "Investment expenses")}
										<MoneyInput
											ariaLabel="Box 6 Investment expenses"
											value={editingDoc.data.box6_investment_expenses || ''}
											onchange={(val) => handleOptionalMoneyChange('box6_investment_expenses', val)}
										/>
									</div>

									<div class="box box-9" data-attention-box="box-9">
										{@render boxHeader(editingDoc.kind, "9", "9", "Cash liquidation distributions")}
										<MoneyInput
											ariaLabel="Box 9 Cash liquidation distributions"
											value={editingDoc.data.box9_cash_liquidation || ''}
											onchange={(val) => handleOptionalMoneyChange('box9_cash_liquidation', val)}
										/>
									</div>

									<div class="box box-10" data-attention-box="box-10">
										{@render boxHeader(editingDoc.kind, "10", "10", "Noncash liquidation distributions")}
										<MoneyInput
											ariaLabel="Box 10 Noncash liquidation distributions"
											value={editingDoc.data.box10_noncash_liquidation || ''}
											onchange={(val) => handleOptionalMoneyChange('box10_noncash_liquidation', val)}
										/>
									</div>

									<div class="box box-11" data-attention-box="box-11">
										{@render boxHeader(editingDoc.kind, "11", "11", "FATCA filing requirement")}
										<label class="box-check-row">
											<input
												type="checkbox"
												class="t4a-checkbox"
												checked={editingDoc.data.box11_fatca === 'true'}
												onchange={(e) =>
													handleFieldChange('box11_fatca', (e.target as HTMLInputElement).checked ? 'true' : '')}
											/>
											<span>FATCA box checked on statement</span>
										</label>
									</div>
								</div>

								<div class="w2-state-grid div-state-grid">
									<div class="box box-14" data-attention-box="box-14">
										{@render boxHeader(editingDoc.kind, "14", "14", "State")}
										<input
											type="text"
											class="box-input"
											aria-label="Box 14 State"
											maxlength="2"
											placeholder="CA"
											value={editingDoc.data.box14_div_state || ''}
											onchange={(e) =>
												handleFieldChange('box14_div_state', (e.target as HTMLInputElement).value.toUpperCase())}
										/>
									</div>

									<div class="box box-15" data-attention-box="box-15">
										{@render boxHeader(editingDoc.kind, "15", "15", "State identification no.")}
										<input
											type="text"
											class="box-input"
											aria-label="Box 15 State identification number"
											value={editingDoc.data.box15_div_state_id || ''}
											onchange={(e) => handleFieldChange('box15_div_state_id', (e.target as HTMLInputElement).value)}
										/>
									</div>

									<div class="box box-16" data-attention-box="box-16">
										{@render boxHeader(editingDoc.kind, "16", "16", "State tax withheld")}
										<MoneyInput
											ariaLabel="Box 16 State tax withheld"
											value={editingDoc.data.box16_div_state_withholding || ''}
											onchange={(val) => handleOptionalMoneyChange('box16_div_state_withholding', val)}
										/>
									</div>
								</div>
							</div>
						{/if}
					</div>
				</div>
			{:else}
				<!-- Compact Flattened Information Return / Deduction Form -->
				<div
					class="paper-w2-card"
					bind:this={editorFormRoot}
					use:highlightAttentionBoxes={{ keys: editingAttentionBoxes, focusKey: highlightedBoxKey }}
				>
					<div class="w2-grid">
						{#if editingDoc.kind !== '1099-g' && editingDoc.kind !== 'ssa-1099'}
							<div class="box payer-box" data-attention-box="payer">
								<div class="box-label-row">
									<span class="box-label">Payer / Filer / Lender name</span>
								</div>
								<input
									type="text"
									class="box-input"
									aria-label="Payer / Filer / Lender name"
									value={editingDoc.data.payer_name || ''}
									placeholder="Institution or Payer Name"
									onchange={(e) => handleFieldChange('payer_name', (e.target as HTMLInputElement).value)}
								/>
							</div>
						{/if}

						{#if editingDoc.kind === '1099-g'}
							{@const box3YearRaw = (editingDoc.data.box3_tax_year ?? '').trim()}
							{@const box3YearNum = /^\d{4}$/.test(box3YearRaw) ? Number(box3YearRaw) : null}
							{@const box3YearInvalid =
								box3YearRaw !== '' &&
								(box3YearNum === null || box3YearNum >= appState.taxYear || box3YearNum < 1990)}
							<div class="box box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Unemployment compensation")}
								<MoneyInput
									value={editingDoc.data.box1_unemployment}
									onchange={(val) => handleFieldChange('box1_unemployment', val)}
								/>
							</div>

							<div class="box box-2">
								{@render boxHeader(editingDoc.kind, "2", "2", "State or local income tax refunds")}
								<MoneyInput
									value={editingDoc.data.box2_state_refund}
									onchange={(val) => handleFieldChange('box2_state_refund', val)}
								/>
							</div>

							<div class="box box-3" data-attention-box="box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", "Box 2 amount is for tax year")}
								<input
									type="text"
									inputmode="numeric"
									maxlength="4"
									class="box-input"
									class:box-input-warning={box3YearInvalid}
									aria-label="Box 3 tax year for Box 2 refund"
									placeholder={String(appState.taxYear - 1)}
									value={editingDoc.data.box3_tax_year ?? ''}
									onchange={(e) => {
										const cleaned = (e.currentTarget as HTMLInputElement).value.trim();
										if (!editingDoc) return;
										freshDocId = null;
										if (cleaned) {
											editingDoc.data.box3_tax_year = cleaned;
										} else {
											delete editingDoc.data.box3_tax_year;
										}
										commitDocMutation(editingDoc);
									}}
								/>
								{#if box3YearInvalid}
									<p class="w2-field-hint w2-field-hint-warning">
										Enter a 4-digit prior tax year before {appState.taxYear} (e.g. {appState.taxYear - 1}).
									</p>
								{/if}
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-11">
								{@render boxHeader(editingDoc.kind, "11", "11", "State income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box11_state_withholding}
									onchange={(val) => handleFieldChange('box11_state_withholding', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-int'}
							<div class="box box-1" data-attention-box="box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Interest income")}
								<MoneyInput
									value={editingDoc.data.box1_interest}
									onchange={(val) => handleFieldChange('box1_interest', val)}
								/>
							</div>

							<div class="box box-2" data-attention-box="box-2">
								{@render boxHeader(editingDoc.kind, "2", "2", "Early withdrawal penalty")}
								<MoneyInput
									value={editingDoc.data.box2_early_withdrawal}
									onchange={(val) => handleFieldChange('box2_early_withdrawal', val)}
								/>
							</div>

							<div class="box box-3" data-attention-box="box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", "Interest on U.S. Savings Bonds and Treasury")}
								<MoneyInput
									value={editingDoc.data.box3_us_savings}
									onchange={(val) => handleFieldChange('box3_us_savings', val)}
								/>
							</div>

							<div class="box box-4" data-attention-box="box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-6" data-attention-box="box-6">
								{@render boxHeader(editingDoc.kind, "6", "6", "Foreign tax paid")}
								<MoneyInput
									ariaLabel="Box 6 Foreign tax paid"
									value={editingDoc.data.box6_int_foreign_tax || ''}
									onchange={(val) => handleOptionalMoneyChange('box6_int_foreign_tax', val)}
								/>
							</div>

							<div class="box box-7" data-attention-box="box-7">
								{@render boxHeader(editingDoc.kind, "7", "7", "Foreign country or U.S. territory")}
								<input
									type="text"
									class="box-input"
									aria-label="Box 7 Foreign country or U.S. territory"
									placeholder="e.g. Various"
									value={editingDoc.data.box7_int_foreign_country || ''}
									onchange={(e) =>
										handleFieldChange('box7_int_foreign_country', (e.target as HTMLInputElement).value)}
								/>
							</div>

							<div class="box box-8" data-attention-box="box-8">
								{@render boxHeader(editingDoc.kind, "8", "8", "Tax-exempt interest")}
								<MoneyInput
									value={editingDoc.data.box8_tax_exempt}
									onchange={(val) => handleFieldChange('box8_tax_exempt', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-b'}
							{@const multi1099B = isMultiLine1099B(editingDoc.data)}
							{#if multi1099B}
								{@const bSummary = summarize1099BDocument(editingDoc.data)}
								<div class="box box-full b-stmt-totals" data-testid="form-1099b-totals">
									<div class="b-total-item">
										<span class="b-total-label">Transactions</span>
										<strong class="b-total-val tabular-nums">{bSummary.lineCount}</strong>
									</div>
									<div class="b-total-item">
										<span class="b-total-label">Total proceeds</span>
										<strong class="b-total-val tabular-nums">
											{formatMoney(centsToMoney(bSummary.totalProceedsCents))}
										</strong>
									</div>
									<div class="b-total-item">
										<span class="b-total-label">Total basis</span>
										<strong class="b-total-val tabular-nums">
											{formatMoney(centsToMoney(bSummary.totalBasisCents))}
										</strong>
									</div>
									{#if bSummary.totalWashSaleCents !== 0n}
										<div class="b-total-item">
											<span class="b-total-label">Wash sales</span>
											<strong class="b-total-val tabular-nums">
												{formatMoney(centsToMoney(bSummary.totalWashSaleCents))}
											</strong>
										</div>
									{/if}
									{#if bSummary.totalWithholdingCents !== 0n}
										<div class="b-total-item">
											<span class="b-total-label">Tax withheld</span>
											<strong class="b-total-val tabular-nums">
												{formatMoney(centsToMoney(bSummary.totalWithholdingCents))}
											</strong>
										</div>
									{/if}
								</div>

								{#if bSummary.requiresAttachmentWarning}
									<div
										class="box box-full exception2-callout"
										role="status"
										data-testid="form-1099b-exception2-warning"
									>
										<div class="exception2-callout-body">
											<span class="exception2-icon" aria-hidden="true">
												<Icon name="warning" size={16} />
											</span>
											<div class="exception2-copy">
												<strong>
													IRS Form 8949 Exception 2 — Attachment Required ({bSummary.summarizedCount}
													{bSummary.summarizedCount === 1 ? 'line' : 'lines'})
												</strong>
												<p>
													One or more non-direct lines on this statement are in summary mode,
													missing Boxes 1a/1b/1c, or using “Various” dates. Form 8949 prints
													<em>“See Attached Statement”</em> with Code <strong>M</strong>, so you
													<strong>must attach your broker’s original Form 1099-B transaction detail statement</strong>
													when mailing your paper return.
												</p>
											</div>
										</div>
									</div>
								{/if}

								<div class="box box-full b-lines-section" data-testid="form-1099b-lines-list">
									<div class="b-lines-head">
										<h3 class="b-lines-title">Transactions ({bSummary.lineCount})</h3>
										<button
											type="button"
											class="btn-add-line"
											aria-haspopup="dialog"
											data-testid="btn-add-1099b-line"
											onclick={openAdd1099BLineDialog}
										>
											<Icon name="plus" size={13} />
											<span>Add transaction line</span>
										</button>
									</div>

									<ul class="b-lines-list">
										{#each bSummary.lines as line, lIdx (lIdx)}
											{@const lineAnalysis = bSummary.analyses[lIdx]}
											{@const missingBasis = bSummary.missingBasisLineIndices.includes(lIdx)}
											{@const basisText = line.correct_basis || line.box1e_basis}
											<li class="b-line-row" class:is-attention={missingBasis}>
												<div class="b-line-main">
													<div class="b-line-title-row">
														<span class="b-line-desc">
															{line.entry_mode === 'summary'
																? 'Category summary'
																: line.box1a_description || `Transaction #${lIdx + 1}`}
														</span>
														<span class="b-cat-badge">{format1099BCategoryBadge(line)}</span>
														{#if lineAnalysis.requiresAttachmentWarning}
															<span class="b-warn-badge">Code M · Attach 1099-B</span>
														{/if}
														{#if missingBasis}
															<span class="b-err-badge">Needs basis</span>
														{/if}
													</div>
													<div class="b-line-meta">
														{#if line.entry_mode === 'individual'}
															<span class="tabular-nums">
																{line.box1b_date_acquired || '—'} → {line.box1c_date_sold || '—'}
															</span>
															<span class="meta-dot" aria-hidden="true">·</span>
														{/if}
														<span class="tabular-nums">
															Proceeds: {line.box1d_proceeds ? formatMoney(line.box1d_proceeds) : '—'}
														</span>
														<span class="meta-dot" aria-hidden="true">·</span>
														<span class="tabular-nums">
															Basis: {basisText ? formatMoney(basisText) : '—'}
														</span>
														{#if line.box1g_wash_sale && moneyToCents(line.box1g_wash_sale) > 0n}
															<span class="meta-dot" aria-hidden="true">·</span>
															<span class="tabular-nums">
																Wash: {formatMoney(line.box1g_wash_sale)}
															</span>
														{/if}
													</div>
												</div>
												<div class="b-line-actions">
													<button
														type="button"
														class="btn-line-edit"
														aria-haspopup="dialog"
														aria-label={`Edit transaction line ${lIdx + 1}`}
														onclick={() => openEdit1099BLineDialog(lIdx)}
													>
														Edit
													</button>
													<button
														type="button"
														class="btn-line-remove"
														aria-label={`Remove transaction line ${lIdx + 1}`}
														title="Remove transaction line"
														onclick={() => handleRemove1099BLine(lIdx)}
													>
														<Icon name="trash" size={13} />
													</button>
												</div>
											</li>
										{/each}
									</ul>
								</div>
							{:else}
							{@const report1099B = analyze1099BReporting(editingDoc.data)}
							{@const entryMode1099B = report1099B.effectiveEntryMode}
							{@const isNoncovered1099B = !report1099B.isCovered && (
								editingDoc.data.box5_noncovered === 'true' ||
								editingDoc.data.box12_basis_reported === 'false'
							)}
							<div class="box box-full box-1099b-mode" data-testid="form-1099b-entry-mode">
								{@render boxHeader('1099-b', 'entry_mode', null, 'Entry mode')}
								<div
									class="radio-mode-row"
									role="radiogroup"
									aria-label="Form 1099-B entry mode"
								>
									<label class="mode-radio-label">
										<input
											type="radio"
											name={`1099b-entry-mode-${editingDoc.id}`}
											value="individual"
											checked={entryMode1099B === 'individual'}
											onchange={() => handle1099BEntryModeChange('individual')}
										/>
										<span>Individual transaction (recommended — prints on Form 8949)</span>
									</label>
									<label class="mode-radio-label">
										<input
											type="radio"
											name={`1099b-entry-mode-${editingDoc.id}`}
											value="summary"
											checked={entryMode1099B === 'summary'}
											onchange={() => handle1099BEntryModeChange('summary')}
										/>
										<span>Category summary (totals only)</span>
									</label>
								</div>
							</div>

							{#if entryMode1099B === 'individual'}
								<div class="box" data-attention-box="box-1a">
									{@render boxHeader('1099-b', '1a', '1a', 'Description of property')}
									<input
										type="text"
										class="box-input"
										aria-label="Box 1a Description of property"
										placeholder="e.g. 100 sh AAPL"
										value={editingDoc.data.box1a_description ?? ''}
										onchange={(e) =>
											handle1099BTextChange(
												'box1a_description',
												(e.currentTarget as HTMLInputElement).value
											)}
									/>
								</div>

								<div class="box" data-attention-box="box-1b">
									{@render boxHeader('1099-b', '1b', '1b', 'Date acquired')}
									<input
										type="text"
										class="box-input"
										aria-label="Box 1b Date acquired"
										placeholder="YYYY-MM-DD or Various"
										value={editingDoc.data.box1b_date_acquired ?? ''}
										onchange={(e) =>
											handle1099BTextChange(
												'box1b_date_acquired',
												(e.currentTarget as HTMLInputElement).value
											)}
									/>
								</div>

								<div class="box" data-attention-box="box-1c">
									{@render boxHeader('1099-b', '1c', '1c', 'Date sold or disposed')}
									<input
										type="text"
										class="box-input"
										aria-label="Box 1c Date sold or disposed"
										placeholder="YYYY-MM-DD"
										value={editingDoc.data.box1c_date_sold ?? ''}
										onchange={(e) =>
											handle1099BTextChange(
												'box1c_date_sold',
												(e.currentTarget as HTMLInputElement).value
											)}
									/>
								</div>
							{/if}

							<div class="box" data-attention-box="box-1d">
								{@render boxHeader('1099-b', '1d', '1d', 'Proceeds')}
								<MoneyInput
									value={editingDoc.data.box1d_proceeds}
									invalid={editingAttentionBoxes.has('box-1d')}
									onchange={(val) => handleFieldChange('box1d_proceeds', val)}
								/>
							</div>

							{@const isCovered1099B =
								editingDoc.data.box12_basis_reported === 'true' &&
								editingDoc.data.box5_noncovered !== 'true'}
							{#if !isNoncovered1099B || Boolean(editingDoc.data.box1e_basis)}
								<div class="box" data-attention-box="box-1e">
									{@render boxHeader('1099-b', '1e', '1e', 'Cost or other basis')}
									<MoneyInput
										value={editingDoc.data.box1e_basis}
										invalid={editingAttentionBoxes.has('box-1e')}
										onchange={(val) =>
											isNoncovered1099B
												? handleOptionalMoneyChange('box1e_basis', val)
												: handleFieldChange('box1e_basis', val)}
									/>
								</div>
							{/if}

							{#if isNoncovered1099B || Boolean(editingDoc.data.correct_basis)}
								<div class="box" data-attention-box="box-1e">
									{@render boxHeader(
										'1099-b',
										'correct_basis',
										null,
										'Cost basis (not reported to IRS)'
									)}
									<MoneyInput
										value={editingDoc.data.correct_basis}
										invalid={editingAttentionBoxes.has('box-1e')}
										onchange={(val) => handleOptionalMoneyChange('correct_basis', val)}
									/>
									{#if editingAttentionBoxes.has('box-1e')}
										<p class="t4a-field-error" role="alert">
											Required — enter cost basis (blank is never treated as $0).
										</p>
									{/if}
									<p class="box-hint">
										Enter your cost basis from your broker's supplemental statement. For RSU/ESPP sales, check it matches the income taxed on your W-2.
									</p>
								</div>
							{/if}

							<div class="box">
								{@render boxHeader('1099-b', '1g', '1g', 'Wash sale loss disallowed')}
								<MoneyInput
									value={editingDoc.data.box1g_wash_sale}
									onchange={(val) => handleFieldChange('box1g_wash_sale', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader('1099-b', '2', '2', 'Holding period')}
								<select
									class="box-input"
									aria-label="Box 2 Holding period"
									value={editingDoc.data.box2_term || 'long'}
									onchange={(e) => handleFieldChange('box2_term', (e.target as HTMLSelectElement).value)}
								>
									<option value="short">Short-term (held 1 year or less)</option>
									<option value="long">Long-term (held more than 1 year)</option>
								</select>
							</div>

							<div class="box">
								{@render boxHeader('1099-b', '4', '4', 'Federal income tax withheld')}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-full box-1099b-covered">
								{@render boxHeader('1099-b', '5_12', '5 / 12', 'Did your broker report cost basis to the IRS?')}
								<label class="box-check-row">
									<input
										type="checkbox"
										role="switch"
										class="t4a-switch"
										checked={isCovered1099B}
										onchange={(e) =>
											handle1099BCoveredToggle((e.target as HTMLInputElement).checked)}
									/>
									<span>
										{#if isCovered1099B}
											Yes — Covered security (basis reported to IRS)
										{:else}
											No — Noncovered security (basis not reported to IRS)
										{/if}
									</span>
								</label>
								<p class="box-hint">
									{#if isNoncovered1099B}
										Turn OFF if Box 5 is checked (basis not sent to IRS). Enter your cost basis in the Cost basis box above.
									{:else}
										Leave ON if Box 12 is checked (basis sent to IRS). Copy Box 1e from your 1099-B above.
									{/if}
								</p>
							</div>

							{#if report1099B.requiresAttachmentWarning}
								<div
									class="box box-full exception2-callout"
									role="status"
									data-testid="form-1099b-exception2-warning"
								>
									<div class="exception2-callout-body">
										<span class="exception2-icon" aria-hidden="true">
											<Icon name="warning" size={16} />
										</span>
										<div class="exception2-copy">
											<strong>IRS Form 8949 Exception 2 — Attachment Required</strong>
											<p>
												Because this non-direct sale (noncovered Box B/E or adjusted Box A/D) is
												{entryMode1099B === 'summary'
													? 'in category summary mode'
													: report1099B.hasVariousDate
														? 'using “Various” for a date'
														: 'missing Box 1a, 1b, or 1c'}, Form 8949 will print
												<em>“See Attached Statement”</em> with Code <strong>M</strong>, and you
												<strong>must attach your broker’s original Form 1099-B transaction detail statement</strong>
												when mailing your paper return. (Covered Box A/D sales with no adjustments go
												directly to Schedule D Lines 1a/8a without Form 8949 or an attachment.)
											</p>
										</div>
									</div>
									{#if entryMode1099B === 'summary'}
										<button
											type="button"
											class="btn-exception2-switch"
											onclick={() => handle1099BEntryModeChange('individual')}
										>
											Switch to Individual transaction
										</button>
									{/if}
								</div>
							{:else if report1099B.isDirect && entryMode1099B === 'summary'}
								<div class="box box-full">
									<p class="box-hint">
										Covered Box A/D sales with no adjustments go directly to Schedule D Lines 1a/8a
										without Form 8949 or attaching broker 1099-B pages.
									</p>
								</div>
							{/if}
							{/if}
						{:else if editingDoc.kind === '1099-r'}
							<div class="box box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Gross distribution")}
								<MoneyInput
									value={editingDoc.data.box1_gross}
									onchange={(val) => handleFieldChange('box1_gross', val)}
								/>
							</div>

							<div class="box box-2a">
								{@render boxHeader(editingDoc.kind, "2a", "2a", "Taxable amount")}
								<MoneyInput
									value={editingDoc.data.box2a_taxable}
									onchange={(val) => handleFieldChange('box2a_taxable', val)}
								/>
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-5" data-attention-box="box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", "Employee / Roth contributions")}
								<MoneyInput
									value={editingDoc.data.box5_employee_contrib}
									onchange={(val) => handleOptionalMoneyChange('box5_employee_contrib', val)}
								/>
							</div>

							<div class="box box-7">
								{@render boxHeader(editingDoc.kind, "7", "7", "Distribution code & plan type")}
								<select
									class="box-input"
									aria-label="Box 7 Distribution code"
									value={editingDoc.data.box7_code || '7'}
									onchange={(e) => handleFieldChange('box7_code', (e.target as HTMLSelectElement).value)}
								>
									<option value="7">7 — Normal distribution</option>
									<option value="1">1 — Early distribution (no exception)</option>
									<option value="2">2 — Early distribution (exception applies)</option>
									<option value="G">G — Direct rollover and direct payment</option>
									<option value="H">H — Direct rollover of designated Roth to Roth IRA</option>
									<option value="4">4 — Death</option>
									<option value="B">B — Designated Roth account distribution</option>
									<option value="Q">Q — Qualified distribution from a Roth IRA</option>
									<option value="S">S — SIMPLE IRA early distribution (&lt; 2 yrs)</option>
									{#if editingDoc.data.box7_code && !['7', '1', '2', 'G', 'H', '4', 'B', 'Q', 'S'].includes(editingDoc.data.box7_code)}
										<option value={editingDoc.data.box7_code}>{editingDoc.data.box7_code}</option>
									{/if}
								</select>
								<label class="box-check-row">
									<input
										type="checkbox"
										class="t4a-checkbox"
										checked={editingDoc.data.box7_ira_sep_simple === 'true'}
										onchange={(e) => handle1099RIraToggle((e.target as HTMLInputElement).checked)}
									/>
									<span>IRA / SEP / SIMPLE box checked</span>
								</label>
								{#if !['G', 'H', 'Q'].includes(editingDoc.data.box7_code || '7') || editingDoc.data.is_conversion === 'true'}
									{@const convHelp = getBoxHelp('1099-r', 'is_conversion')}
									<div class="box-check-row box-check-row-help">
										<label class="box-check-label">
											<input
												type="checkbox"
												class="t4a-checkbox"
												checked={editingDoc.data.is_conversion === 'true'}
												onchange={(e) =>
													handle1099RConversionToggle((e.target as HTMLInputElement).checked)}
											/>
											<span>Converted to a Roth IRA (Form 8606)</span>
										</label>
										{#if convHelp}
											<InfoPopover
												id="1099-r-is_conversion"
												label="Converted to a Roth IRA"
												summary={convHelp.summary}
												example={convHelp.example}
												formNote={convHelp.formNote}
											/>
										{/if}
									</div>
								{/if}
								{#if editingDoc.data.box7_ira_sep_simple === 'true' && editingDoc.data.is_conversion !== 'true' && !['G', 'H', 'Q'].includes(editingDoc.data.box7_code || '7')}
									{@const qcdHelp = getBoxHelp('1099-r', 'has_qcd')}
									{@const qcdAmtHelp = getBoxHelp('1099-r', 'qcd_amount')}
									<div class="box-check-row box-check-row-help">
										<label class="box-check-label">
											<input
												type="checkbox"
												class="t4a-checkbox"
												checked={editingDoc.data.has_qcd === 'true'}
												onchange={(e) =>
													handle1099RQcdToggle((e.target as HTMLInputElement).checked)}
											/>
											<span>Qualified charitable distribution (QCD)</span>
										</label>
										{#if qcdHelp}
											<InfoPopover
												id="1099-r-has_qcd"
												label="Qualified charitable distribution (QCD)"
												summary={qcdHelp.summary}
												example={qcdHelp.example}
												formNote={qcdHelp.formNote}
											/>
										{/if}
									</div>
									{#if editingDoc.data.has_qcd === 'true'}
										<div class="box-qcd-amount" data-attention-box="qcd_amount">
											<div class="box-qcd-label-row">
												<label class="box-label" for="doc-1099r-qcd-amount">QCD amount transferred to charity</label>
												{#if qcdAmtHelp}
													<InfoPopover
														id="1099-r-qcd_amount"
														label="QCD amount"
														summary={qcdAmtHelp.summary}
														example={qcdAmtHelp.example}
														formNote={qcdAmtHelp.formNote}
													/>
												{/if}
											</div>
											<MoneyInput
												id="doc-1099r-qcd-amount"
												ariaLabel="QCD amount transferred to charity"
												value={editingDoc.data.qcd_amount ?? ''}
												onchange={(val) => handleFieldChange('qcd_amount', val)}
											/>
										</div>
									{/if}
								{/if}
								{#if editingDoc.data.box7_code === 'G' || editingDoc.data.box7_code === 'H'}
									<p class="box-hint rollover-note" role="note">
										{#if editingDoc.data.box7_ira_sep_simple !== 'true'}
											Direct rollover (Code {editingDoc.data.box7_code}, e.g., Mega Backdoor Roth 401(k)) — generally not taxable when Box 2a is $0; no Form 8606 needed.
										{:else}
											Direct rollover (Code {editingDoc.data.box7_code}) — generally not taxable when Box 2a is $0.
										{/if}
									</p>
								{/if}
							</div>

							<div class="box" data-attention-box="14">
								{@render boxHeader(editingDoc.kind, "14", "14", "State tax withheld")}
								<MoneyInput
									value={editingDoc.data.box14_state_withholding}
									onchange={(val) => handleFieldChange('box14_state_withholding', val)}
								/>
							</div>

							<div class="box box-15" data-attention-box="15">
								{@render boxHeader(editingDoc.kind, "15", "15", "State (2-letter code)")}
								<input
									type="text"
									class="box-input box-state-code"
									maxlength="2"
									placeholder="e.g. CA"
									aria-label="Form 1099-R Box 15 state code"
									value={editingDoc.data.box15_state || ''}
									onchange={(e) =>
										handleFieldChange(
											'box15_state',
											(e.target as HTMLInputElement).value.trim().toUpperCase()
										)}
								/>
							</div>
						{:else if editingDoc.kind === 'ssa-1099'}
							<div class="box box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", `Net benefits for ${appState.taxYear}`)}
								<MoneyInput
									value={editingDoc.data.box5_net_benefits}
									onchange={(val) => handleFieldChange('box5_net_benefits', val)}
								/>
							</div>

							<div class="box box-6">
								{@render boxHeader(editingDoc.kind, "6", "6", "Voluntary federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box6_withholding}
									onchange={(val) => handleFieldChange('box6_withholding', val)}
								/>
							</div>

							<div class="box box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", `Benefits paid in ${appState.taxYear}`)}
								<MoneyInput
									value={editingDoc.data.box3_benefits_paid}
									onchange={(val) => handleFieldChange('box3_benefits_paid', val)}
								/>
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Benefits repaid to SSA")}
								<MoneyInput
									value={editingDoc.data.box4_benefits_repaid}
									onchange={(val) => handleFieldChange('box4_benefits_repaid', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-nec'}
							<div class="box box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Nonemployee compensation")}
								<MoneyInput
									value={editingDoc.data.box1_compensation}
									onchange={(val) => handleFieldChange('box1_compensation', val)}
								/>
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-misc'}
							<div class="box box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Rents")}
								<MoneyInput
									value={editingDoc.data.box1_rents}
									onchange={(val) => handleFieldChange('box1_rents', val)}
								/>
							</div>

							<div class="box box-2">
								{@render boxHeader(editingDoc.kind, "2", "2", "Royalties")}
								<MoneyInput
									value={editingDoc.data.box2_royalties}
									onchange={(val) => handleFieldChange('box2_royalties', val)}
								/>
							</div>

							<div class="box box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", "Other income")}
								<MoneyInput
									value={editingDoc.data.box3_other_income}
									onchange={(val) => handleFieldChange('box3_other_income', val)}
								/>
							</div>

							<div class="box box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box box-8">
								{@render boxHeader(editingDoc.kind, "8", "8", "Substitute payments in lieu of dividends or interest")}
								<MoneyInput
									value={editingDoc.data.box8_substitute_payments}
									onchange={(val) => handleFieldChange('box8_substitute_payments', val)}
								/>
							</div>

							<div class="box box-16">
								{@render boxHeader(editingDoc.kind, "16", "16", "State income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box16_state_withholding}
									onchange={(val) => handleFieldChange('box16_state_withholding', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-k'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "1a", "1a", "Gross amount of payment card/third-party network transactions")}
								<MoneyInput
									value={editingDoc.data.box1a_gross_payment_card}
									onchange={(val) => handleFieldChange('box1a_gross_payment_card', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>
						{:else if editingDoc.kind === 'w2g'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "1", "1", "Reportable winnings")}
								<MoneyInput
									value={editingDoc.data.box1_winnings}
									onchange={(val) => handleFieldChange('box1_winnings', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "4", "4", "Federal income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box4_withholding}
									onchange={(val) => handleFieldChange('box4_withholding', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "15", "15", "State income tax withheld")}
								<MoneyInput
									value={editingDoc.data.box15_state_withholding}
									onchange={(val) => handleFieldChange('box15_state_withholding', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1098'}
							{@const count1098 = documents.filter((d) => d.kind === '1098').length}
							{@const isSingle1098 = count1098 === 0 || (count1098 === 1 && documents.some((d) => d.kind === '1098' && d.id === editingDoc?.id))}
							{@const singleAnalysis = isSingle1098 ? analyzeForm1098Statements([editingDoc], false, appState.taxYear || 2025) : null}
							{#if editingDoc.data.box11_acquisition_date?.trim() || count1098 >= 2}
								<div class="doc-1098-transfer-note span-full" role="note">
									<strong>Transferred mortgage note:</strong>
									{#if isSingle1098}
										This Form 1098 lists a Box 11 acquisition date — double-check whether your previous
										servicer also sent a Form 1098 for earlier months in {appState.taxYear}.
									{/if}
									If this loan moved from one servicer to another in {appState.taxYear}, enter each Form 1098 as printed.
									Both <strong>Box 1</strong> interest amounts are summed automatically on Schedule A Line 8a, and
									<strong>Box 2</strong> balances are <em>not</em> double-counted when you confirm your single-loan average balance in Schedule A.
								</div>
							{:else if singleAnalysis?.suspectedTransferReason === 'low_interest_ratio'}
								<div class="doc-1098-transfer-note span-full" role="note">
									<strong>Double-check for a mortgage transfer:</strong>
									Box 1 interest is only about <strong>{formatBpsPercent(singleAnalysis.impliedAnnualRateBps ?? 0n)}</strong> of Box 2 principal.
									If your loan was transferred to a new servicer or refinanced in {appState.taxYear}, make sure you add the second Form 1098 as well so you don’t miss part of your interest deduction.
								</div>
							{/if}

							<div class="box" data-attention-box="box-1">
								{@render boxHeader(editingDoc.kind, "1", "1", "Mortgage interest received")}
								<MoneyInput
									value={editingDoc.data.box1_mortgage_interest ?? ''}
									onchange={(val) => handleFieldChange('box1_mortgage_interest', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-2">
								{@render boxHeader(editingDoc.kind, "2", "2", "Outstanding mortgage principal")}
								<MoneyInput
									value={editingDoc.data.box2_mortgage_principal ?? ''}
									onchange={(val) => handleFieldChange('box2_mortgage_principal', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-3">
								{@render boxHeader(editingDoc.kind, "3", "3", "Mortgage origination date")}
								<input
									type="text"
									class="box-input box-date-bound"
									placeholder="YYYY-MM-DD"
									aria-label="Mortgage origination date (Box 3)"
									value={editingDoc.data.box3_origination_date ?? ''}
									oninput={(e) => handleFieldChange('box3_origination_date', (e.currentTarget as HTMLInputElement).value)}
								/>
							</div>

							<div class="box" data-attention-box="box-11">
								{@render boxHeader(editingDoc.kind, "11", "11", "Mortgage acquisition date (if transferred)")}
								<input
									type="text"
									class="box-input box-date-bound"
									placeholder="YYYY-MM-DD"
									aria-label="Mortgage acquisition date (Box 11)"
									value={editingDoc.data.box11_acquisition_date ?? ''}
									oninput={(e) => handleFieldChange('box11_acquisition_date', (e.currentTarget as HTMLInputElement).value)}
								/>
							</div>

							<div class="box" data-attention-box="box-4">
								{@render boxHeader(editingDoc.kind, "4", "4", "Refund of overpaid interest")}
								<MoneyInput
									value={editingDoc.data.box4_overpaid_refund ?? ''}
									onchange={(val) => handleFieldChange('box4_overpaid_refund', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", "Mortgage insurance premiums")}
								<MoneyInput
									value={editingDoc.data.box5_mortgage_insurance ?? ''}
									onchange={(val) => handleFieldChange('box5_mortgage_insurance', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-6">
								{@render boxHeader(editingDoc.kind, "6", "6", "Points paid on purchase of home")}
								<MoneyInput
									value={editingDoc.data.box6_points_paid ?? ''}
									onchange={(val) => handleFieldChange('box6_points_paid', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-9">
								{@render boxHeader(editingDoc.kind, "9", "9", "Number of properties securing loan")}
								<input
									type="number"
									min="1"
									max="99"
									class="box-input box-count-bound"
									placeholder="1"
									aria-label="Number of properties securing mortgage (Box 9)"
									value={editingDoc.data.box9_num_properties ?? ''}
									oninput={(e) => handleFieldChange('box9_num_properties', (e.currentTarget as HTMLInputElement).value)}
								/>
							</div>

							<div class="box" data-attention-box="box-10">
								{@render boxHeader(editingDoc.kind, "10", "10", "Other (escrow / property taxes)")}
								<input
									type="text"
									class="box-input box-text-bound"
									placeholder="Optional note from lender"
									aria-label="Other information (Box 10)"
									value={editingDoc.data.box10_other ?? ''}
									oninput={(e) => handleFieldChange('box10_other', (e.currentTarget as HTMLInputElement).value)}
								/>
							</div>

							<div class="box span-full" data-attention-box="box-7">
								<label class="box-check-row">
									<input
										type="checkbox"
										class="t4a-checkbox"
										checked={editingDoc.data.box7_same_address === 'true'}
										onchange={(e) =>
											handleFieldChange('box7_same_address', (e.currentTarget as HTMLInputElement).checked ? 'true' : '')}
									/>
									<span><strong>Box 7</strong> — Address of property securing mortgage is the same as borrower address</span>
								</label>
							</div>

							<div class="foreign-tax-next-row span-full">
								<span class="w2-section-note">
									Next step: confirm loan eligibility, single-loan average balance, and any refinance points (Line 8c).
								</span>
								<button
									type="button"
									class="btn-attention-jump"
									onclick={() => appState.openGuidedTopic('deductions', 'itemized_home')}
								>
									Review mortgage balance &amp; refinance points in Schedule A →
								</button>
							</div>
						{:else if editingDoc.kind === '1098-e'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "1", "1", "Student loan interest received by lender")}
								<MoneyInput
									value={editingDoc.data.box1_student_loan_interest}
									onchange={(val) => handleFieldChange('box1_student_loan_interest', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1098-t'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "1", "1", "Payments received for qualified tuition and related expenses")}
								<MoneyInput
									value={editingDoc.data.box1_tuition_paid}
									onchange={(val) => handleFieldChange('box1_tuition_paid', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "5", "5", "Scholarships or grants")}
								<MoneyInput
									value={editingDoc.data.box5_scholarships}
									onchange={(val) => handleFieldChange('box5_scholarships', val)}
								/>
							</div>
						{:else if editingDoc.kind === '1099-sa'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "1", "1", "Gross distribution")}
								<MoneyInput
									value={editingDoc.data.box1_hsa_distribution}
									onchange={(val) => handleFieldChange('box1_hsa_distribution', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "2", "2", "Earnings on excess contributions")}
								<MoneyInput
									value={editingDoc.data.box2_hsa_earnings}
									onchange={(val) => handleFieldChange('box2_hsa_earnings', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "3", "3", "Distribution code")}
								<select
									class="box-input"
									aria-label="Box 3 Distribution code"
									value={editingDoc.data.box3_hsa_dist_code || '1'}
									onchange={(e) => handleFieldChange('box3_hsa_dist_code', (e.target as HTMLSelectElement).value)}
								>
									<option value="1">1 — Normal distribution</option>
									<option value="2">2 — Excess contributions</option>
									<option value="3">3 — Disability</option>
									<option value="4">4 — Death (spouse beneficiary)</option>
									<option value="6">6 — Death (non-spouse beneficiary)</option>
								</select>
							</div>

							<div class="box" data-attention-box="box-5">
								{@render boxHeader(editingDoc.kind, "5", "5", "Account type")}
								<select
									class="box-input"
									aria-label="Box 5 Account type"
									value={saAccountTypeValue(editingDoc)}
									onchange={(e) =>
										handleSaAccountTypeChange(
											'1099-sa',
											(e.target as HTMLSelectElement).value as 'hsa' | 'archer_msa' | 'ma_msa'
										)}
								>
									<option value="hsa">HSA (Health Savings Account)</option>
									<option value="archer_msa">Archer MSA (not supported)</option>
									<option value="ma_msa">Medicare Advantage MSA (not supported)</option>
								</select>
							</div>
						{:else if editingDoc.kind === '5498-sa'}
							<div class="box">
								{@render boxHeader(editingDoc.kind, "2", "2", `Total contributions made in ${appState.taxYear}`)}
								<MoneyInput
									value={editingDoc.data.box2_hsa_contributions}
									onchange={(val) => handleFieldChange('box2_hsa_contributions', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "3", "3", `Total contributions made in ${appState.taxYear + 1} for ${appState.taxYear}`)}
								<MoneyInput
									value={editingDoc.data.box3_hsa_prior_year_contributions}
									onchange={(val) => handleFieldChange('box3_hsa_prior_year_contributions', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "4", "4", "Rollover contributions")}
								<MoneyInput
									value={editingDoc.data.box4_hsa_rollover}
									onchange={(val) => handleFieldChange('box4_hsa_rollover', val)}
								/>
							</div>

							<div class="box">
								{@render boxHeader(editingDoc.kind, "5", "5", "Fair market value of HSA, Archer MSA, or MA MSA")}
								<MoneyInput
									value={editingDoc.data.box5_hsa_fmv}
									onchange={(val) => handleFieldChange('box5_hsa_fmv', val)}
								/>
							</div>

							<div class="box" data-attention-box="box-6">
								{@render boxHeader(editingDoc.kind, "6", "6", "Account type")}
								<select
									class="box-input"
									aria-label="Box 6 Account type"
									value={saAccountTypeValue(editingDoc)}
									onchange={(e) =>
										handleSaAccountTypeChange(
											'5498-sa',
											(e.target as HTMLSelectElement).value as 'hsa' | 'archer_msa' | 'ma_msa'
										)}
								>
									<option value="hsa">HSA (Health Savings Account)</option>
									<option value="archer_msa">Archer MSA (not supported)</option>
									<option value="ma_msa">Medicare Advantage MSA (not supported)</option>
								</select>
							</div>
						{/if}
					</div>
					{#if editingDoc.kind === '1099-int' && showForeignTaxCreditabilitySection(editingDoc)}
						{@render foreignTaxCreditabilitySection(editingDoc)}
					{/if}
					{#if editingDoc.kind === '1099-b'}
						{@render form1099BReviewSection(editingDoc)}
					{/if}
					{#if editingDoc.kind === '1099-r' && show1099RForm8606Section(editingDoc)}
						{@render form1099RBackdoorRothSection(editingDoc)}
					{/if}
				</div>
			{/if}

			{#snippet form1099RBackdoorRothSection(doc: TaxDocument)}
				{@const isConv = doc.data.is_conversion === 'true'}
				{@const isJoint = doc.owner === 'joint'}
				{@const owner = doc.owner === 'spouse' ? 'spouse' : 'taxpayer'}
				{@const ownerLabel = ownerOptionLabel(owner)}
				{@const ownerShort = ownerBadgeLabel(owner)}
				{@const needsBasisConfirm = !isJoint && (!f8606PriorBasisSet || !f8606YearEndSet)}
				{@const siblingConvCount = documents.filter(
					(d) =>
						d.kind.toLowerCase() === '1099-r' &&
						d.data.is_conversion === 'true' &&
						normalizeDocOwner(d.owner) === owner
				).length}
				{@const priorBasisIsZero = f8606PriorBasisSet && moneyToCents(f8606PriorBasis) === 0n}
				{@const yearEndIsZero = f8606YearEndSet && moneyToCents(f8606YearEnd) === 0n}
				<div
					class="form-section form-section-divided"
					class:box-attention={needsBasisConfirm}
					data-attention-box="f8606"
					data-testid="form-1099r-f8606-section"
				>
					{#if isJoint}
						<div class="form-section-head">
							<h3 class="form-section-title review-action-title needs-action">
								<span class="review-action-icon" aria-hidden="true">
									<Icon name="handPointer" size={15} />
								</span>
								<span>Select an owner in “Belongs to” above for Form 8606</span>
							</h3>
						</div>
						<p class="box-hint">
							IRAs and Form 8606 belong to one individual person — never joint. Choose {ownerOptionLabel('taxpayer')} or {ownerOptionLabel('spouse')} in <strong>Belongs to</strong> at the top of this Form 1099-R.
						</p>
					{:else}
						<div class="form-section-head">
							<h3 class="form-section-title">
								{#if isConv}
									Backdoor Roth IRA (Form 8606) — {ownerLabel}
								{:else}
									Traditional IRA Basis &amp; Balance (Form 8606) — {ownerLabel}
								{/if}
							</h3>
							{#if isConv && !needsBasisConfirm}
								<span class="foreign-tax-confirmed-label tabular-nums" data-testid="f8606-doc-status">
									<Icon name="check" size={13} />
									<span>Converted {formatMoney(f8606ConvGross)} · Taxable {formatMoney(f8606ConvTaxable)}</span>
								</span>
							{:else if needsBasisConfirm}
								<span class="review-action-title needs-action f8606-status-note">
									Confirm prior basis &amp; Dec 31 balance (click Set $0 if none)
								</span>
							{/if}
						</div>

						{#if !isConv}
							<p class="box-hint">
								Converted this Traditional IRA to a Roth IRA (Backdoor Roth)? Check <strong>Converted to a Roth IRA (Form 8606)</strong> in Box 7 above.
							</p>
						{/if}

						<div class="f8606-doc-grid">
							{#if isConv}
								<div class="f8606-field">
									<label class="box-label" for="f8606-doc-contrib">
										Traditional IRA contribution for {appState.taxYear}
									</label>
									<div class="f8606-money-row">
										<div class="f8606-money-bound">
											<MoneyInput
												id="f8606-doc-contrib"
												ariaLabel={`${ownerLabel} Traditional IRA contribution for ${appState.taxYear}`}
												value={f8606Contrib}
												onchange={(val) => handle1099RF8606Fact(owner, 'contrib', val)}
											/>
										</div>
									</div>
									<p class="box-hint">
										What {ownerShort} contributed to a Traditional IRA for {appState.taxYear} (e.g. $7,000, or $8,000 if 50+). Enter $0 if converting prior-year funds.
									</p>
								</div>
							{/if}

							<div class="f8606-field" class:t4a-field-attention={!f8606PriorBasisSet}>
								<label class="box-label" for="f8606-doc-prior-basis">
									Prior-year Traditional IRA basis (Form 8606 Line 2)
								</label>
								<div class="f8606-money-row">
									<div class="f8606-money-bound">
										<MoneyInput
											id="f8606-doc-prior-basis"
											ariaLabel={`${ownerLabel} prior-year Traditional IRA basis`}
											value={f8606PriorBasis}
											invalid={!f8606PriorBasisSet}
											onchange={(val) => handle1099RF8606Fact(owner, 'priorBasis', val)}
										/>
									</div>
									<button
										type="button"
										class="btn btn-sm f8606-zero-btn"
										class:is-set={priorBasisIsZero}
										aria-pressed={priorBasisIsZero}
										onclick={() => handle1099RSetZero(owner, 'priorBasis')}
									>
										{priorBasisIsZero ? '✓ $0' : 'Set $0'}
									</button>
								</div>
								{#if !f8606PriorBasisSet}
									<p class="t4a-field-error" role="alert">
										Required — enter prior basis or click Set $0.
									</p>
								{/if}
								<p class="box-hint">
									From last year’s Form 8606 Line 14. Click <strong>Set $0</strong> if none — the gray $0.00 placeholder is blank.
								</p>
							</div>

							<div class="f8606-field" class:t4a-field-attention={!f8606YearEndSet}>
								<label class="box-label" for="f8606-doc-year-end">
									Dec 31 total balance of all Traditional, SEP &amp; SIMPLE IRAs (Form 8606 Line 6)
								</label>
								<div class="f8606-money-row">
									<div class="f8606-money-bound">
										<MoneyInput
											id="f8606-doc-year-end"
											ariaLabel={`${ownerLabel} Dec 31 Traditional, SEP and SIMPLE IRA balance`}
											value={f8606YearEnd}
											invalid={!f8606YearEndSet}
											onchange={(val) => handle1099RF8606Fact(owner, 'yearEnd', val)}
										/>
									</div>
									<button
										type="button"
										class="btn btn-sm f8606-zero-btn"
										class:is-set={yearEndIsZero}
										aria-pressed={yearEndIsZero}
										onclick={() => handle1099RSetZero(owner, 'yearEnd')}
									>
										{yearEndIsZero ? '✓ $0' : 'Set $0'}
									</button>
								</div>
								{#if !f8606YearEndSet}
									<p class="t4a-field-error" role="alert">
										Required — enter Dec 31 balance or click Set $0.
									</p>
								{/if}
								<p class="box-hint">
									Add up Dec 31 balances across all Traditional, Rollover, SEP &amp; SIMPLE IRAs for {ownerShort} (exclude Roth IRAs &amp; 401(k)s). Click <strong>Set $0</strong> if emptied.
								</p>
							</div>
						</div>

						{#if siblingConvCount > 1}
							<p class="box-hint">
								Form 8606 totals are shared across all {siblingConvCount} Traditional IRA conversions for {ownerShort}.
							</p>
						{/if}

						<div class="f8606-guide-wrap">
							<GuidedExample title="Backdoor Roth IRA — Step-by-Step Guide (with $7,000 example)">
								<p class="f8606-guide-lead">
									A Backdoor Roth IRA has two steps: you put after-tax money into a Traditional IRA, then convert it to a Roth IRA (which generates this Form 1099-R).
								</p>
								<ol class="f8606-guide-steps">
									<li><strong>Box 1 (Gross distribution):</strong> amount converted (e.g. <code>$7,000.00</code>, or <code>$7,002.00</code> if it earned $2 interest before converting).</li>
									<li><strong>Box 7:</strong> select code <code>2</code> (under 59½) or <code>7</code> (59½+), and check <strong>Converted to a Roth IRA (Form 8606)</strong> (this also checks <em>IRA / SEP / SIMPLE</em>).</li>
									<li><strong>Traditional IRA contribution (above):</strong> enter what you contributed for {appState.taxYear} (e.g. <code>$7,000.00</code> — even if Box 1 is <code>$7,002.00</code>).</li>
									<li><strong>Prior-year basis &amp; Dec 31 IRA balance:</strong> click <strong>Set $0</strong> on both if you had no leftover basis from {appState.taxYear - 1} and your Traditional/Rollover/SEP/SIMPLE IRAs were empty on Dec 31.</li>
								</ol>
								<p class="f8606-guide-result">
									Result: <strong>Converted $7,000.00 · Taxable $0.00</strong> (only extra interest like $2 is taxed). If filing jointly, enter each spouse’s own Form 1099-R separately with <strong>Belongs to</strong> set to their name.
								</p>
								<p class="f8606-guide-note">
									<strong>Mega Backdoor Roth (401(k)):</strong> Set Box 7 = <code>G</code>, leave <em>IRA / SEP / SIMPLE</em> unchecked, and enter Box 2a = <code>$0</code> (or earnings) and Box 5 = after-tax basis. No Form 8606 needed.
								</p>
							</GuidedExample>
						</div>

						<div class="f8606-footer-link">
							<button
								type="button"
								class="btn-attention-jump"
								onclick={() =>
									appState.openGuidedTopic(
										'deductions',
										'retirement_contrib',
										appState.isMock ? 'deductions' : 'federal'
									)}
							>
								Need Jan–Apr {appState.taxYear + 1} timing or Roth withdrawals? Open IRA Contributions →
							</button>
						</div>
					{/if}
				</div>
			{/snippet}

			{#snippet boxHeader(kind: string, key: string, num: string | null, label: string)}
				{@const help = getBoxHelp(kind, key)}
				<div class="box-label-row">
					{#if num}
						<span class="box-num">{num}</span>
					{/if}
					<span class="box-label">{label}</span>
					{#if help}
						<InfoPopover
							id={`${kind}-${key}`}
							label={num && num.length <= 6 ? `Box ${num} ${label}` : label}
							summary={help.summary}
							example={help.example}
							formNote={help.formNote}
						/>
					{/if}
				</div>
			{/snippet}

			{#snippet form1099BReviewSection(doc: TaxDocument)}
				{@const recordsOk = doc.data.records_complete === 'true'}
				{@const washOk = doc.data.wash_sale_reviewed === 'true'}
				{@const bothOk = recordsOk && washOk}
				<div
					class="form-section form-section-divided"
					class:box-attention={!bothOk && editingDocIssues.length > 0}
					data-attention-box="review"
					data-testid="form-1099b-review-section"
				>
					<div class="form-section-head">
						<h3 class="form-section-title review-action-title" class:needs-action={!bothOk}>
							<span class="review-action-icon" aria-hidden="true">
								<Icon name={bothOk ? 'check' : 'handPointer'} size={15} />
							</span>
							<span>Required Lot Verification &amp; Wash-Sale Review</span>
						</h3>
						{#if bothOk}
							<span class="foreign-tax-confirmed-label">
								<Icon name="check" size={13} />
								<span>Statement verified</span>
							</span>
						{/if}
					</div>

					<label
						class="foreign-tax-switch-row"
						class:t4a-field-attention={!recordsOk}
					>
						<span class="verify-check-slot">
							{#if !recordsOk}
								<span class="verify-action-triangle" title="Action required" aria-hidden="true">
									<Icon name="warning" size={14} />
								</span>
							{/if}
							<input
								type="checkbox"
								class="t4a-checkbox is-verified"
								aria-label="Basis and holding period verified"
								checked={recordsOk}
								onchange={(e) =>
									handleToggle1099BReviewFlag(
										'records_complete',
										(e.currentTarget as HTMLInputElement).checked
									)}
							/>
						</span>
						<span class="foreign-tax-switch-copy">
							<span class="foreign-tax-switch-title-row">
								<span class="foreign-tax-switch-title">Basis &amp; holding period verified</span>
								{#if getBoxHelp('1099-b', 'records_complete')}
									{@const h = getBoxHelp('1099-b', 'records_complete')!}
									<InfoPopover
										id="1099b-records-complete"
										label="Basis and holding period verified"
										summary={h.summary}
										example={h.example}
										formNote={h.formNote}
									/>
								{/if}
							</span>
							<span class="w2-section-note">
								Verify your cost basis and holding period match your broker statement. If you sold RSU or ESPP shares, check that the W-2 taxed basis is entered above.
							</span>
						</span>
					</label>

					<label
						class="foreign-tax-switch-row"
						class:t4a-field-attention={!washOk}
					>
						<span class="verify-check-slot">
							{#if !washOk}
								<span class="verify-action-triangle" title="Action required" aria-hidden="true">
									<Icon name="warning" size={14} />
								</span>
							{/if}
							<input
								type="checkbox"
								class="t4a-checkbox is-verified"
								aria-label="Wash-sale review completed"
								checked={washOk}
								onchange={(e) =>
									handleToggle1099BReviewFlag(
										'wash_sale_reviewed',
										(e.currentTarget as HTMLInputElement).checked
									)}
							/>
						</span>
						<span class="foreign-tax-switch-copy">
							<span class="foreign-tax-switch-title-row">
								<span class="foreign-tax-switch-title">Wash-sale review completed</span>
								{#if getBoxHelp('1099-b', 'wash_sale_reviewed')}
									{@const h = getBoxHelp('1099-b', 'wash_sale_reviewed')!}
									<InfoPopover
										id="1099b-wash-sale"
										label="Wash-sale review completed"
										summary={h.summary}
										example={h.example}
										formNote={h.formNote}
									/>
								{/if}
							</span>
							<span class="w2-section-note">
								If you (or your spouse or IRA) bought the same or identical stock within 30 days before or after a loss sale, enter the disallowed loss in Box 1g above.
							</span>
						</span>
					</label>
				</div>
			{/snippet}

			{#snippet foreignTaxCreditabilitySection(doc: TaxDocument)}
				{@const confirmed = isForeignTaxStatementConfirmed(doc)}
				{@const boxLabel = doc.kind.toLowerCase() === '1099-div' ? 'Box 7' : 'Box 6'}
				{@const confirmBtnLabel =
					requiresExplicitForeignTaxDisallowances && !hasNonZeroForeignTaxDisallowance(doc)
						? 'Confirm eligible ($0 disallowances)'
						: 'Confirm eligible'}
				<div
					class="form-section form-section-divided"
					class:box-attention={editingAttentionBoxes.has('foreign-tax')}
					data-attention-box="foreign-tax"
					data-testid="foreign-tax-creditability-section"
				>
					<div class="form-section-head">
						<h3 class="form-section-title review-action-title" class:needs-action={!confirmed}>
							<span class="review-action-icon" aria-hidden="true">
								<Icon name={confirmed ? 'check' : 'handPointer'} size={15} />
							</span>
							<span>Foreign Tax Check ({boxLabel})</span>
						</h3>
						{#if confirmed}
							<span class="foreign-tax-confirmed-label">
								<Icon name="check" size={13} />
								<span>Statement confirmed</span>
							</span>
						{:else}
							<button
								type="button"
								class="btn-inline-confirm"
								onclick={handleConfirmForeignTaxEligible}
							>
								<Icon name="check" size={13} />
								<span>{confirmBtnLabel}</span>
							</button>
						{/if}
					</div>

					<label class="foreign-tax-switch-row">
						<span class="verify-check-slot">
							{#if doc.data.foreign_tax_eligible !== 'true'}
								<span class="verify-action-triangle" title="Action required" aria-hidden="true">
									<Icon name="warning" size={14} />
								</span>
							{/if}
							<input
								type="checkbox"
								class="t4a-checkbox is-verified"
								aria-label="Confirm statement creditability, holding period, and country eligibility"
								checked={doc.data.foreign_tax_eligible === 'true'}
								onchange={(e) =>
									handleToggleForeignTaxEligible((e.currentTarget as HTMLInputElement).checked)}
							/>
						</span>
						<span class="foreign-tax-switch-copy">
							<span class="foreign-tax-switch-title-row">
								<span class="foreign-tax-switch-title">
									Confirm statement creditability, holding period &amp; country eligibility
								</span>
								{#if getBoxHelp('1099-div', 'foreign_tax_eligible')}
									{@const h = getBoxHelp('1099-div', 'foreign_tax_eligible')!}
									<InfoPopover
										id="ftc-eligible"
										label="Foreign tax creditability"
										summary={h.summary}
										example={h.example}
										formNote={h.formNote}
									/>
								{/if}
							</span>
							<span class="w2-section-note">
								Verify this foreign income tax was legally owed to an eligible country, you held the shares at least 16 days around the dividend date, and none was refunded or subsidized.
							</span>
						</span>
					</label>

					{#if requiresExplicitForeignTaxDisallowances}
						<div class="foreign-tax-disallowance-grid">
							<div class="box">
								{@render boxHeader('1099-div', 'foreign_tax_refundable_excess', null, 'Refundable excess withholding')}
								<MoneyInput
									ariaLabel="Refundable excess foreign tax withholding"
									placeholder="$0.00"
									value={doc.data.foreign_tax_refundable_excess ?? ''}
									onchange={(val) => handleFieldChange('foreign_tax_refundable_excess', val)}
								/>
								<p class="w2-section-note">
									Enter any foreign tax above the treaty rate you can reclaim ($0.00 if none).
								</p>
							</div>

							<div class="box">
								{@render boxHeader('1099-div', 'foreign_tax_related_payment', null, 'Related-payment withholding')}
								<MoneyInput
									ariaLabel="Related-payment foreign tax withholding"
									placeholder="$0.00"
									value={doc.data.foreign_tax_related_payment ?? ''}
									onchange={(val) => handleFieldChange('foreign_tax_related_payment', val)}
								/>
								<p class="w2-section-note">
									Enter any foreign tax tied to a related payment obligation ($0.00 if none).
								</p>
							</div>
						</div>
					{/if}

					{#if returnLevelForeignTaxDiagnostic}
						<div class="foreign-tax-next-row">
							<span class="w2-section-note">
								{#if confirmed}
									Next step: answer the return-level Foreign Tax Credit eligibility questions to claim this credit.
								{:else}
									Also required to claim the credit: answer the return-level Foreign Tax Credit eligibility questions.
								{/if}
							</span>
							<button
								type="button"
								class="btn-attention-jump"
								onclick={() => {
									if (returnLevelForeignTaxDiagnostic) {
										appState.jumpToFix(returnLevelForeignTaxDiagnostic);
									}
								}}
							>
								Open Foreign Tax Credit questions →
							</button>
						</div>
					{/if}
				</div>
			{/snippet}

			<div class="editor-footer">
				<button
					type="button"
					class="btn-delete"
					onclick={() => handleDeleteDocument(editingDoc.id)}
				>
					<Icon name="trash" size={14} />
					<span>{editingDoc.kind === 'w2' ? 'Delete this W-2' : 'Delete this Document'}</span>
				</button>
				<div class="editor-footer-actions">
					{#if editingDoc.kind === '1099-b'}
						<button
							type="button"
							class="btn-save-add-another"
							aria-haspopup="dialog"
							data-testid="btn-save-add-another-1099b"
							onclick={handleSaveAndAddAnother1099B}
						>
							<Icon name="plus" size={14} />
							<span>Save &amp; add another 1099-B line</span>
						</button>
					{/if}
					<button type="button" class="btn-done" onclick={closeDocumentEditor}>
						Done
					</button>
				</div>
			</div>
		</section>
	{:else}
		{#snippet completionSwitch()}
			{#if sectionCompletionKey}
				<label
					class="completion-switch-label"
					title="Mark this section finished once all forms here are entered"
				>
					<input
						type="checkbox"
						class="t4a-checkbox is-verified"
						checked={isSectionDone}
						onchange={(e) => {
							if (sectionCompletionKey) {
								appState.setSectionCompleted(
									sectionCompletionKey,
									(e.currentTarget as HTMLInputElement).checked
								);
							}
						}}
					/>
					<span>Mark completed</span>
				</label>
			{/if}
		{/snippet}

		{#if importNotice}
			<p class="import-notice-banner" role="status" aria-live="polite">{importNotice}</p>
		{/if}

		{#if categoryTab === 'list'}
			<section class="added-overview-section" aria-label="Added Documents">
				<div class="section-bar">
					<h3 class="section-heading">
						Added {activeSection === 'income' ? 'Income' : 'Deduction & Credit'} Documents ({visibleDocs.length})
					</h3>
					<div class="section-bar-actions">
						{@render completionSwitch()}
						<button
							type="button"
							class="btn-done"
							onclick={() => selectCategoryTab('add')}
						>
							+ Add a Form
						</button>
					</div>
				</div>

				{#if sectionAttentionItems.length > 0}
					<AttentionBanner
						items={sectionAttentionItems}
						ariaLabel="Document section items needing attention"
						onaction={(item) => {
							if (item.documentTarget) {
								appState.openDocumentTarget(
									item.documentTarget.kind,
									item.documentTarget.index,
									item.documentTarget.boxKey
								);
							}
						}}
					/>
				{/if}

				{#if visibleDocs.length > 0}
					{@const grouped = groupDocsByOwner(visibleDocs, hasSpouseContext)}
					{#snippet addedDocRow(doc: TaxDocument)}
						{@const docIssues = diagnosticsForDocument(doc, documents, appState.diagnostics)}
						{@const firstIssue = docIssues[0] ?? null}
						<div
							class="added-doc-card"
							class:has-attention={docIssues.length > 0}
							role="listitem"
						>
							<div class="added-doc-info">
								<span class="doc-badge">
									{doc.kind === 'w2'
										? 'W-2'
										: doc.kind === 'capital-sale'
											? doc.data.digital_asset === 'true'
												? 'CRYPTO'
												: '8949'
											: doc.kind.toUpperCase()}
								</span>
								<div class="doc-chip-meta">
									<div class="doc-chip-title-row">
										{#if docIssues.length > 0}
											<ProgressDot status="attention" />
										{/if}
										<span class="doc-chip-title">{doc.title}</span>
										{#if hasSpouseContext || (doc.owner && doc.owner !== 'taxpayer')}
											<span class="doc-owner-pill">
												{ownerBadgeLabel(doc.owner)}
											</span>
										{/if}
									</div>
									<span class="doc-chip-sub">{docSummaryLine(doc)}</span>
									{#if firstIssue}
										<span
											class="doc-attention-line"
											title={docIssues
												.map((i) =>
													i.fieldLabel
														? `${i.fieldLabel}: ${sanitizeDiagnosticMessage(i.diagnostic.message)}`
														: sanitizeDiagnosticMessage(i.diagnostic.message)
												)
												.join(' · ')}
										>
											Needs attention{#if firstIssue.fieldLabel} · {firstIssue.fieldLabel}{/if}: {sanitizeDiagnosticMessage(firstIssue.diagnostic.message)}
											{#if docIssues.length > 1}
												({docIssues.length} issues)
											{/if}
										</span>
									{/if}
								</div>
							</div>
							<div class="added-doc-actions">
								<button
									type="button"
									class="btn-edit-doc"
									title={docIssues.length > 0 ? 'Fix items needing attention in this document' : 'View or edit document'}
									onclick={() => openDocumentEditor(doc.id, firstIssue?.boxKey ?? null)}
								>
									Edit
								</button>
								<button
									type="button"
									class="btn-delete-sm"
									onclick={() => handleDeleteDocument(doc.id)}
								>
									<Icon name="trash" size={13} />
									<span>Delete</span>
								</button>
							</div>
						</div>
					{/snippet}

					{#if hasSpouseContext}
						<div class="owner-doc-groups">
							{#each grouped as group (group.owner)}
								<section class="owner-doc-group" aria-label={group.label}>
									<h4 class="owner-group-heading">
										<span>{group.label}</span>
										<span class="owner-group-count">({group.docs.length})</span>
									</h4>
									<div
										class="added-overview-list"
										role="list"
										aria-label={`${group.label} documents`}
									>
										{#each group.docs as doc (doc.id)}
											{@render addedDocRow(doc)}
										{/each}
									</div>
								</section>
							{/each}
						</div>
					{:else}
						<div class="added-overview-list" role="list" aria-label="Added documents in this category">
							{#each visibleDocs as doc (doc.id)}
								{@render addedDocRow(doc)}
							{/each}
						</div>
					{/if}
				{:else}
					<div class="empty-docs-state">
						<p class="empty-docs-copy">
							No {activeSection === 'income' ? 'income' : 'deduction or credit'} documents added yet.
						</p>
						<button
							type="button"
							class="btn-done"
							onclick={() => selectCategoryTab('add')}
						>
							Choose a Form to Add
						</button>
					</div>
				{/if}
			</section>
		{:else}
			<section
				class="catalog-section"
				aria-label={activeSection === 'income' ? 'Add Income Document' : 'Add Deduction Document'}
			>
				{#if visibleDocs.length > 0}
					<div class="editor-topbar">
						<button type="button" class="btn-back" onclick={() => selectCategoryTab('list')}>
							<Icon name="arrowLeft" size={14} />
							<span>Back to Your Documents ({visibleDocs.length})</span>
						</button>
					</div>
				{/if}

				<div class="section-bar">
					<div>
						<h3 class="section-heading">
							{activeSection === 'income'
								? 'Select an income form to add'
								: 'Select a deduction or credit form to add'}
						</h3>
						<p class="catalog-subhint">
							Choose any form below to open its dedicated entry page (manual boxes or AI / file import).
						</p>
					</div>
					{#if sectionCompletionKey}
						<div class="section-bar-actions">
							{@render completionSwitch()}
						</div>
					{/if}
				</div>

				<div class="catalog-grid">
					{#each visibleCatalog as item (item.kind)}
						{@const count = docCountForKind(item.kind)}
						<div class="catalog-card">
							<div class="catalog-card-top">
								<span class="doc-badge">{item.code}</span>
								{#if count > 0}
									<span class="added-count-pill">{count} added</span>
								{/if}
							</div>
							<div class="catalog-card-body">
								<span class="catalog-name">{item.name}</span>
								<span class="catalog-desc">{item.description}</span>
							</div>
							<button
								type="button"
								class="btn-add-form"
								onclick={() => handleAddDocument(item.kind)}
							>
								{item.addLabel}
							</button>
						</div>
						{#if activeSection === 'income' && item.kind === 'w2'}
							<div class="catalog-card is-consolidated">
								<div class="catalog-card-top">
									<span class="doc-badge is-consolidated-badge">1099-CONS</span>
								</div>
								<div class="catalog-card-body">
									<span class="catalog-name">Consolidated Brokerage 1099</span>
									<span class="catalog-desc">
										Import 1099-INT, 1099-DIV, 1099-B &amp; 1099-MISC together from one brokerage PDF
										(Robinhood, Fidelity, Schwab, Vanguard…)
									</span>
								</div>
								<button
									type="button"
									class="btn-add-form"
									onclick={openConsolidatedImport}
								>
									+ Import Consolidated 1099
								</button>
							</div>
						{/if}
					{/each}
				</div>
			</section>
		{/if}
	{/if}
</div>

{#if lineDialogState && editingDoc && editingDoc.kind === '1099-b'}
	<Form1099BLineDialog
		mode={lineDialogState.mode}
		initial={lineDialogState.initial}
		payerName={editingDoc.data.payer_name ?? ''}
		lineNumber={lineDialogState.mode === 'edit' && lineDialogState.lineIndex !== null
			? lineDialogState.lineIndex + 1
			: extract1099BLines(editingDoc.data).length + 1}
		busy={lineDialogBusy}
		onsave={handleSave1099BLine}
		onremove={lineDialogState.mode === 'edit' && lineDialogState.lineIndex !== null
			? () => handleRemove1099BLine(lineDialogState!.lineIndex!)
			: undefined}
		onclose={() => {
			if (!lineDialogBusy) lineDialogState = null;
		}}
	/>
{/if}

<style>
	.docs-page {
		width: 100%;
		max-width: 980px;
		margin: 0 auto;
		padding: var(--space-3-5) var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.docs-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-4);
		flex-wrap: wrap;
	}

	.header-copy {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
		flex: 1 1 280px;
	}

	.page-title {
		margin: 0;
		font-size: var(--text-xl);
		font-weight: 700;
		color: var(--text-primary);
		letter-spacing: -0.02em;
	}

	.page-subtitle {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.catalog-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.section-bar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.section-bar-actions {
		display: inline-flex;
		align-items: center;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.completion-switch-label {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		white-space: nowrap;
	}

	.section-heading {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.catalog-subhint {
		margin: 4px 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.import-notice-banner {
		margin: 0;
		padding: var(--space-2-5) var(--space-3-5);
		border-radius: var(--radius-md);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		color: var(--refund);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.added-overview-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.owner-doc-groups {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.owner-doc-group {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.owner-group-heading {
		margin: 0;
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-secondary);
		letter-spacing: 0.02em;
	}

	.owner-group-count {
		font-weight: 500;
		color: var(--text-muted);
	}

	.added-overview-list {
		display: flex;
		flex-direction: column;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		background: var(--bg-surface);
		overflow: hidden;
	}

	.added-doc-card {
		position: relative;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
		padding: var(--space-2-5) var(--space-3-5);
		background: var(--bg-surface);
		transition: background-color 0.14s ease;
	}

	.added-doc-card:has(.btn-edit-doc:hover),
	.added-doc-card:has(.btn-edit-doc:focus-visible) {
		background: var(--bg-hover);
	}

	.added-doc-card + .added-doc-card {
		border-top: 1px solid var(--border-subtle);
	}

	.empty-docs-state {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--space-2-5);
		padding: var(--space-4);
		border: 1px dashed var(--border-default);
		border-radius: var(--radius-lg);
		background: var(--bg-surface);
	}

	.empty-docs-copy {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
	}

	.added-doc-info {
		display: flex;
		align-items: center;
		gap: var(--space-2-5);
		min-width: 0;
		flex: 1 1 240px;
	}

	.doc-chip-title-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.doc-owner-pill {
		display: inline-flex;
		align-items: center;
		padding: 1px 7px;
		border-radius: 999px;
		font-size: 11px;
		font-weight: 600;
		line-height: 1.4;
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		border: 1px solid var(--border-subtle);
	}

	.doc-owner-row {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		padding: 0 0 var(--space-1-5);
	}

	.doc-owner-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.doc-owner-select {
		width: auto;
		min-width: 9rem;
		max-width: 15rem;
		padding: 5px 10px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 500;
		font-family: var(--font-sans);
	}

	.added-doc-actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.btn-edit-doc,
	.btn-done {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: var(--space-1-5) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: all 0.14s ease;
	}

	.btn-back {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: var(--space-1) var(--space-2);
		margin-left: calc(var(--space-2) * -1);
		border: 1px solid transparent;
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: color 0.14s ease, background-color 0.14s ease;
	}

	.btn-edit-doc::after {
		content: '';
		position: absolute;
		inset: 0;
		z-index: 1;
	}

	.btn-edit-doc:focus-visible {
		outline: 2px solid var(--primary);
		outline-offset: 2px;
	}

	.btn-edit-doc:hover {
		border-color: var(--primary);
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.btn-back:hover {
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.btn-done {
		background: var(--primary);
		border-color: var(--primary);
		color: var(--primary-contrast);
	}

	.btn-done:hover {
		filter: brightness(0.95);
	}

	.btn-delete-sm {
		position: relative;
		z-index: 2;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid transparent;
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-muted);
		font-size: var(--text-xs);
		font-weight: 500;
		cursor: pointer;
		transition: background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
	}

	.btn-delete-sm:hover,
	.btn-delete-sm:focus-visible {
		border-color: var(--error-border);
		background: var(--error-bg);
		color: var(--error);
	}

	.editor-page {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.editor-topbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.editor-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
		margin-top: var(--space-1);
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}

	.editor-footer-actions {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.btn-save-add-another {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		width: auto;
		padding: var(--space-1-5) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-save-add-another:hover {
		border-color: var(--primary);
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.editor-header-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.editor-heading-bar {
		margin-bottom: 0;
		padding-bottom: 0;
		border-bottom: none;
	}

	.editor-controls-bar {
		display: flex;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--space-2) var(--space-3);
		flex-wrap: wrap;
		min-height: 36px;
		border-bottom: 1px solid var(--border-subtle);
	}

	.entry-mode-tabs {
		display: inline-flex;
		flex-wrap: wrap;
		gap: var(--space-1);
		margin-left: auto;
	}

	.entry-mode-tab {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1-5) var(--space-3);
		border: none;
		border-bottom: 2px solid transparent;
		border-radius: var(--radius-sm) var(--radius-sm) 0 0;
		background: transparent;
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		margin-bottom: -1px;
		transition: color 0.14s ease, border-color 0.14s ease, background-color 0.14s ease;
	}

	.entry-mode-tab:hover {
		color: var(--text-primary);
		background: var(--bg-hover);
	}

	.entry-mode-tab.active {
		background: transparent;
		color: var(--primary);
		border-bottom-color: var(--primary);
	}

	.catalog-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(215px, 1fr));
		gap: var(--space-2-5);
	}

	.catalog-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		transition: border-color 0.14s ease, box-shadow 0.14s ease;
	}

	.catalog-card:hover {
		border-color: var(--border-strong);
		box-shadow: var(--shadow-xs);
	}

	.catalog-card.is-consolidated {
		border-color: var(--primary-border, var(--border-strong));
	}

	.doc-badge.is-consolidated-badge {
		background: var(--info-bg);
		color: var(--info);
	}

	.catalog-card-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.doc-badge {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		background: var(--primary-subtle);
		color: var(--primary);
		font-family: var(--font-mono);
		white-space: nowrap;
	}

	.added-count-pill {
		font-size: var(--text-2xs);
		font-weight: 600;
		padding: 1px 6px;
		border-radius: var(--radius-full);
		background: var(--refund-bg);
		color: var(--refund);
		border: 1px solid var(--refund-border);
	}

	.catalog-card-body {
		display: flex;
		flex-direction: column;
		gap: 2px;
		flex: 1;
	}

	.catalog-name {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
	}

	.catalog-desc {
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.btn-add-form {
		margin-top: var(--space-1);
		width: 100%;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px dashed var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: all 0.14s ease;
	}

	.btn-add-form:hover {
		border-color: var(--primary);
		border-style: solid;
		color: var(--primary);
		background: var(--primary-subtle);
	}

	.doc-chip-meta {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.doc-chip-title {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
		max-width: 260px;
	}

	.doc-chip-sub {
		font-size: var(--text-xs);
		color: var(--text-secondary);
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
	}

	.paper-w2-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-3-5) var(--space-4);
	}

	.form-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.form-section + .form-section,
	.form-section-divided {
		margin-top: var(--space-3-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.form-section-title {
		margin: 0;
		font-size: 11px;
		font-weight: 700;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.paper-header {
		display: flex;
		justify-content: space-between;
		align-items: center;
		gap: var(--space-3);
		flex-wrap: wrap;
		padding-bottom: var(--space-2);
		margin-bottom: 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.form-title-badge {
		display: flex;
		align-items: baseline;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.form-code {
		font-size: var(--text-lg);
		font-weight: var(--weight-display);
		color: var(--text-primary);
		font-family: var(--font-mono);
	}

	.form-year {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.btn-delete {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: var(--space-1-5) var(--space-3);
		border: 1px solid var(--error-border);
		border-radius: var(--radius-md);
		background: var(--error-bg);
		color: var(--error);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-delete:hover {
		filter: brightness(0.96);
	}

	.w2-identity-grid {
		display: grid;
		grid-template-columns: minmax(165px, 195px) minmax(145px, 175px) minmax(220px, 26rem);
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
	}

	.w2-grid {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
	}

	.w2-state-grid {
		display: grid;
		grid-template-columns: 88px minmax(180px, 240px) minmax(180px, 240px);
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
	}

	.w2-local-grid {
		display: grid;
		grid-template-columns: minmax(180px, 240px) minmax(180px, 240px) minmax(160px, 220px);
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		margin-top: var(--space-2);
	}

	.form-section-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		flex-wrap: wrap;
	}

	.btn-inline-add {
		padding: 3px 10px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-inline-add:hover {
		border-color: var(--primary);
		background: var(--primary-subtle);
	}

	.w2-box13-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-5);
	}

	.w2-box12-grid {
		display: grid;
		grid-template-columns: 1fr;
		row-gap: var(--space-2);
	}

	.w2-box12-row,
	.w2-box14-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		min-width: 0;
	}

	.w2-code-select {
		flex: 1 1 320px;
		min-width: min(320px, 100%);
		max-width: 34rem;
	}

	.box-state-code {
		max-width: 6rem;
	}

	.rollover-note {
		color: var(--refund);
		font-weight: 600;
	}

	.box-check-row-help {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		margin-top: var(--space-1);
	}

	.box-check-label {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.box-qcd-amount {
		max-width: 16rem;
		margin-top: var(--space-2);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.box-qcd-label-row {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.w2-box12-amount {
		flex: 0 1 140px;
		min-width: 115px;
	}

	.w2-box14-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.w2-box14-label {
		flex: 1 1 170px;
		max-width: 16rem;
	}

	.w2-box14-amount {
		flex: 0 1 150px;
		min-width: 115px;
	}

	.btn-row-remove {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 30px;
		height: 30px;
		flex-shrink: 0;
		padding: 0;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.btn-row-remove:hover {
		border-color: var(--error-border);
		background: var(--error-bg);
		color: var(--error);
	}

	.w2-section-note {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
		line-height: 1.4;
	}

	.payer-box {
		grid-column: 1 / -1;
		max-width: 26rem;
	}

	.div-extra-summary {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		align-self: flex-start;
		border: none;
		background: transparent;
		cursor: pointer;
		font-size: 11px;
		font-weight: 700;
		letter-spacing: 0.05em;
		text-transform: uppercase;
		color: var(--text-muted);
		user-select: none;
		padding: 2px 0;
	}

	.div-extra-chevron {
		font-size: 12px;
		line-height: 1;
	}

	.div-extra-summary:hover {
		color: var(--text-primary);
	}

	.div-extra-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		margin-top: var(--space-1);
	}

	.div-state-grid {
		margin-top: var(--space-0-5);
	}

	.btn-inline-confirm {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		padding: 4px 11px;
		border: 1px solid var(--primary);
		border-radius: var(--radius-md);
		background: var(--primary);
		color: #ffffff;
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition: filter 0.14s ease;
	}

	.btn-inline-confirm:hover {
		filter: brightness(0.94);
	}

	.foreign-tax-confirmed-label {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--refund);
		white-space: nowrap;
	}

	.foreign-tax-switch-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2-5);
		cursor: pointer;
	}

	.review-action-title {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.review-action-title.needs-action {
		color: var(--error);
	}

	.review-action-icon {
		display: inline-flex;
		align-items: center;
		flex-shrink: 0;
	}

	.verify-check-slot {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		margin-top: 2px;
		flex-shrink: 0;
	}

	.verify-action-triangle {
		display: inline-flex;
		align-items: center;
		color: var(--error);
		flex-shrink: 0;
	}

	.box.box-1099b-mode {
		grid-column: 1 / -1;
		padding-bottom: var(--space-2);
		border-bottom: 1px solid var(--border-subtle);
	}

	.radio-mode-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2) var(--space-4);
		min-height: 30px;
	}

	.mode-radio-label {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--text-primary);
		cursor: pointer;
	}

	.mode-radio-label input[type='radio'] {
		margin: 0;
		accent-color: var(--primary);
		cursor: pointer;
	}

	.box.exception2-callout {
		grid-column: 1 / -1;
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		border-radius: var(--radius-sm);
		background: var(--warning-bg);
	}

	.exception2-callout-body {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
	}

	.exception2-icon {
		display: inline-flex;
		align-items: center;
		color: var(--warning);
		margin-top: 2px;
		flex-shrink: 0;
	}

	.exception2-copy {
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-primary);
	}

	.exception2-copy strong {
		color: var(--warning);
	}

	.exception2-copy p {
		margin: 2px 0 0;
	}

	.btn-exception2-switch {
		display: inline-flex;
		align-items: center;
		align-self: flex-start;
		width: auto;
		padding: var(--space-1) var(--space-2-5);
		border-radius: var(--radius-md);
		border: 1px solid var(--warning-border);
		background: var(--bg-surface);
		color: var(--warning);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-exception2-switch:hover {
		background: var(--warning-bg);
		border-color: var(--warning);
	}

	.box-1099b-covered {
		grid-column: 1 / -1;
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}

	.foreign-tax-switch-row .t4a-checkbox {
		flex-shrink: 0;
	}

	.foreign-tax-switch-copy {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.section-title-with-info {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.foreign-tax-switch-title-row {
		display: inline-flex;
		align-items: center;
		gap: 6px;
	}

	.foreign-tax-switch-title {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.35;
	}

	.foreign-tax-disallowance-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(210px, 280px));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2);
	}

	.foreign-tax-next-row {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
		padding-top: var(--space-1-5);
		border-top: 1px dashed var(--border-subtle);
	}

	@media (max-width: 720px) {
		.w2-identity-grid,
		.w2-state-grid,
		.w2-local-grid,
		.w2-box12-grid,
		.foreign-tax-disallowance-grid {
			grid-template-columns: 1fr;
		}
	}

	@media (max-width: 640px) {
		.docs-page {
			padding: var(--space-3);
		}
		.paper-w2-card {
			padding: var(--space-3);
		}
		.w2-grid {
			grid-template-columns: 1fr;
		}
		.w2-box12-row,
		.w2-box14-row {
			flex-wrap: wrap;
		}
		.w2-code-select,
		.w2-box14-label {
			max-width: none;
		}
		.payer-box {
			max-width: none;
		}
	}

	.box {
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 0;
		border: none;
		background: transparent;
		min-width: 0;
	}

	.box-label-row {
		display: flex;
		align-items: center;
		gap: 6px;
		min-height: 18px;
	}

	.box:not(.box-full) > .box-label-row :global(.info-popover-wrap) {
		margin-left: auto;
	}

	.box-num {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		min-width: 18px;
		height: 18px;
		padding: 0 5px;
		border-radius: 4px;
		background: var(--bg-surface-sunken);
		border: none;
		font-family: var(--font-mono);
		font-size: 11px;
		font-weight: 700;
		color: var(--text-secondary);
	}

	.box-label {
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--text-secondary);
		line-height: 1.3;
	}

	.box-input {
		width: 100%;
		min-width: 0;
		min-height: 34px;
		padding: 6px 10px;
		box-sizing: border-box;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		font-family: var(--font-sans);
	}

	.box-input:focus {
		border-color: var(--primary);
		outline: none;
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.box-input:disabled {
		opacity: 0.65;
		cursor: not-allowed;
		background: var(--bg-surface-sunken);
	}

	.box-input-warning {
		border-color: var(--warning);
		background: var(--warning-bg);
	}

	.box-input-error {
		border-color: var(--error);
		background: var(--error-bg);
	}

	.w2-field-hint,
	.box-hint {
		margin: 0;
		font-size: var(--text-2xs);
		line-height: 1.3;
	}

	.box-hint {
		color: var(--text-secondary);
	}

	.w2-field-hint-warning {
		color: var(--warning);
	}

	.w2-field-hint-error {
		color: var(--error);
	}

	:global(.paper-w2-card .input-wrapper) {
		min-height: 34px;
	}

	:global(.paper-w2-card .money-field) {
		padding: 5px 0;
	}

	.added-doc-card.has-attention {
		border-left: 3px solid var(--error);
	}

	.doc-attention-line {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--error);
		line-height: 1.35;
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
	}

	.doc-attention-banner {
		padding: var(--space-2-5) var(--space-3-5);
		border: 1px solid var(--error-border);
		border-left: 3px solid var(--error);
		border-radius: var(--radius-md);
		background: var(--error-bg);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.doc-attention-head {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.doc-attention-title {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--error);
	}

	.doc-attention-list {
		margin: 0;
		padding-left: 22px;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.doc-attention-item {
		display: flex;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.4;
	}

	.btn-attention-jump {
		border: none;
		background: transparent;
		padding: 0;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-attention-jump:hover {
		text-decoration: underline;
	}

	:global(.paper-w2-card .box-attention) {
		border-left: 3px solid var(--error);
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-sm);
		background: var(--error-bg);
	}

	:global(.paper-w2-card .box-attention .box-label),
	:global(.paper-w2-card .box-attention .form-section-title) {
		color: var(--error);
	}

	:global(.paper-w2-card .box-attention .box-input),
	:global(.paper-w2-card .box-attention select),
	:global(.paper-w2-card .box-attention .input-wrapper) {
		border-color: var(--error);
		background-color: var(--error-bg);
	}

	:global(.paper-w2-card .box-attention .t4a-checkbox:not(:checked)) {
		border-color: var(--error);
		background-color: var(--error-bg);
	}

	:global(.paper-w2-card .form-section.box-attention) {
		margin-top: var(--space-1-5);
		border-top-color: transparent;
	}

	:global(.paper-w2-card .box.box-attention) {
		padding: var(--space-2) var(--space-2-5);
	}

	.box-check-row {
		display: flex;
		align-items: center;
		min-height: 34px;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		margin-top: 0;
		cursor: pointer;
	}

	.span-full {
		grid-column: 1 / -1;
	}

	.doc-1098-transfer-note {
		padding: var(--space-2-5) var(--space-3);
		border-left: 3px solid var(--info);
		border-radius: var(--radius-sm);
		background: var(--info-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.box-date-bound {
		max-width: 11rem;
	}

	.box-count-bound {
		max-width: 6.5rem;
	}

	.box-text-bound {
		max-width: 22rem;
	}

	.f8606-status-note {
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.f8606-doc-grid {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--space-3) var(--space-4);
		align-items: start;
		margin-top: var(--space-2);
	}

	.f8606-field {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
	}

	.f8606-money-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.f8606-money-bound {
		width: 12rem;
		max-width: 100%;
	}

	.f8606-zero-btn {
		background: var(--bg-surface);
		color: var(--text-primary);
		border: 1px solid var(--border-strong);
		white-space: nowrap;
		flex-shrink: 0;
	}

	.f8606-zero-btn:hover {
		background: var(--bg-hover);
	}

	.f8606-zero-btn.is-set {
		background: var(--refund-bg);
		border-color: var(--refund-border);
		color: var(--refund);
		font-weight: 600;
	}

	.f8606-guide-wrap {
		margin-top: var(--space-2-5);
	}

	.f8606-guide-lead,
	.f8606-guide-result,
	.f8606-guide-note {
		margin: 0;
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-secondary);
	}

	.f8606-guide-steps {
		margin: var(--space-1-5) 0;
		padding-left: 1.25rem;
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-secondary);
	}

	.f8606-guide-result,
	.f8606-guide-note {
		margin-top: var(--space-1-5);
	}

	.f8606-footer-link {
		display: flex;
		align-items: center;
		margin-top: var(--space-2);
	}

	.f8606-footer-link .btn-attention-jump {
		white-space: normal;
		text-align: left;
	}

	.box.b-stmt-totals {
		grid-column: 1 / -1;
		display: flex;
		flex-direction: row;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-3) var(--space-6);
		padding: var(--space-2-5) var(--space-3);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
	}

	.b-total-item {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.b-total-label {
		font-size: var(--text-2xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.03em;
		color: var(--text-muted);
	}

	.b-total-val {
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.b-lines-section {
		grid-column: 1 / -1;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.b-lines-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.b-lines-title {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 700;
		color: var(--text-primary);
	}

	.btn-add-line {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		width: fit-content;
		padding: var(--space-1) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-add-line:hover {
		background: var(--bg-surface-sunken);
		border-color: var(--accent);
	}

	.b-lines-list {
		list-style: none;
		margin: 0;
		padding: 0;
		border-top: 1px solid var(--border-subtle);
	}

	.b-line-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2-5) var(--space-2);
		border-bottom: 1px solid var(--border-subtle);
	}

	.b-line-row.is-attention {
		border-left: 3px solid var(--error);
		background: var(--error-bg);
	}

	.b-line-main {
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}

	.b-line-title-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.b-line-desc {
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
	}

	.b-cat-badge,
	.b-warn-badge,
	.b-err-badge {
		display: inline-flex;
		align-items: center;
		padding: 1px 6px;
		border-radius: var(--radius-sm);
		font-size: var(--text-2xs);
		font-weight: 600;
	}

	.b-cat-badge {
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
	}

	.b-warn-badge {
		border: 1px solid var(--warning-border);
		background: var(--warning-bg);
		color: var(--warning);
	}

	.b-err-badge {
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		color: var(--error);
	}

	.b-line-meta {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.meta-dot {
		color: var(--text-muted);
	}

	.b-line-actions {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		flex-shrink: 0;
	}

	.btn-line-edit {
		padding: 4px 10px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-line-edit:hover {
		background: var(--bg-surface-sunken);
		border-color: var(--accent);
	}

	.btn-line-remove {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 28px;
		height: 28px;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.btn-line-remove:hover {
		color: var(--owed);
		background: var(--owed-bg);
	}

	@media (max-width: 640px) {
		.f8606-doc-grid {
			grid-template-columns: 1fr;
		}
		.b-line-row {
			flex-direction: column;
			align-items: flex-start;
		}
	}
</style>
