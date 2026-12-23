import {
	GUIDED_TOPICS,
	HEALTH_PERSONAL_STEP_INDEX,
	HSA_MONTHS,
	HSA_OWNERS,
	PERSONAL_STEPS,
	effectiveQuestionTopic,
	filterComputableProgressQuestions,
	hsaMonthCoverageFact,
	isHealthCoverageFact,
	isQuestionAnswered,
	isStateHealthCoverageFact,
	partitionPersonalStepQuestions,
	resolveFactTarget,
	resolveStateFormTab,
	topicsForStage,
	type GuidedStageId,
	type HsaOwner,
	type TopicBucket
} from './guided';
import { count1099BLots, summarize1099BDocument } from '../util/form1099b';
import type { Diagnostic, InterviewPage, Question, TaxDocument } from './types';

/**
 * Sidebar progress state for a navigation node.
 * - `todo`: nothing entered yet
 * - `started`: something entered, but required answers are still missing
 * - `done`: answers entered and nothing blocking points here
 * - `attention`: answers entered, but an error/unsupported diagnostic points here
 */
export type ProgressStatus = 'todo' | 'started' | 'done' | 'attention';

export type TopicStageId = Exclude<GuidedStageId, 'personal' | 'state'>;

export type CompletedSectionKey =
	| 'docs:income'
	| 'docs:deductions'
	| 'stage:income'
	| 'stage:deductions'
	| 'stage:other';

export const COMPLETED_SECTION_KEYS: readonly CompletedSectionKey[] = [
	'docs:income',
	'docs:deductions',
	'stage:income',
	'stage:deductions',
	'stage:other'
];

/** Key used to persist per-topic "Not needed" (skipped) state scoped to an interview section. */
export function topicSkipKey(section: string, topicId: string): string {
	return `${section}:${topicId}`;
}

export interface ReturnProgress {
	personalSteps: ProgressStatus[];
	stages: Record<'personal' | TopicStageId, ProgressStatus>;
	states: Record<string, ProgressStatus>;
	documents: { income: number; deductions: number };
	documentStatuses: { income: ProgressStatus; deductions: ProgressStatus };
}

export interface ProgressInput {
	federal: InterviewPage | null;
	statePages: Record<string, InterviewPage>;
	diagnostics: Diagnostic[];
	documentKinds: string[];
	documents?: readonly TaxDocument[];
	taxYear: number;
	completedSections?: Record<string, boolean>;
	skippedTopics?: Record<string, boolean>;
}

/**
 * Single actionable warning item shared between sidebar `attention` dots and in-view banners.
 * Every left-pane node showing `Needs attention` derives its badge and banner from these helpers.
 */
export interface AttentionItem {
	key: string;
	diagnostic: Diagnostic;
	message: string;
	location: string;
	actionLabel: string;
	topicId: string | null;
	documentTarget?: { kind: string; index: number; boxKey: string | null };
	personalStep?: number;
	guidance?: string;
	isScopeLimit?: boolean;
	openReview?: boolean;
}

export interface DiagnosticGuidance {
	isScopeLimit: boolean;
	whatToDo: string;
}

export const QBI_F8995A_ZERO_CONFIRMED_FACT = 'us.qbi.f8995a_zero_deduction_confirmed';

/**
 * Plain-English next-step guidance for `unsupported` diagnostics so users never hit
 * a circular "Fix issue →" button without knowing what to do.
 */
export function describeDiagnosticGuidance(
	d: Diagnostic,
	opts: { taxYear?: number; hasActionableQuestion?: boolean } = {}
): DiagnosticGuidance | null {
	if (d.severity !== 'unsupported') return null;
	const ids = d.ids ?? [];
	const primary = ids[0] ?? '';

	if (primary === QBI_F8995A_ZERO_CONFIRMED_FACT) {
		return {
			isScopeLimit: false,
			whatToDo:
				'Answer Yes below if none of your Schedule C businesses paid W-2 wages or held depreciable business property (UBIA) (or if they are SSTBs) to confirm a $0 QBI deduction and clear this blocker.'
		};
	}

	if (ids.includes('unsupported.qbi.form_8995a')) {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: Double-check your Schedule C profit/expenses and Form 1099-DIV Box 5 (REIT dividends). Because Form 8995-A is not automated for TY2025, Form 1040 Line 13a stays $0 and PDF export is paused rather than risking an under-claimed deduction — complete Form 8995-A manually or with a CPA/other tax software (full Form 8995-A is built into TY2026).'
		};
	}

	if (isCaSchedulePDiagnostic(d)) {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: California Schedule P (540) AMT adjustments are not automated in this tax year, so PDF export is paused rather than guessing. Verify whether your return has California AMT items; if so, complete Schedule P (540) manually or with a CPA/tax preparer.'
		};
	}

	if (primary === 'unsupported.qbi.suspended_losses') {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: If you enabled prior-year suspended business losses by mistake, turn it off in this business’s optional fields. Otherwise, IRS FIFO suspended-loss tracking requires a manual QBI Loss Tracking Worksheet, so PDF export is paused.'
		};
	}

	if (primary === 'unsupported.sehi.ptc_interaction') {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: Combining Self-Employed Health Insurance (Form 7206) with Marketplace Premium Tax Credit (Form 8962) requires the IRS Pub. 974 iterative worksheet, which is not automated here. Verify both entries or complete this return manually / with a CPA.'
		};
	}

	if (primary.startsWith('unsupported.f2210.')) {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: If you turned on a Form 2210 waiver or annualized-income option by mistake, switch it back to No under Prior-year safe harbor. Otherwise, this Form 2210 election requires a separate manual statement/Schedule AI, so PDF export is paused.'
		};
	}

	if (opts.hasActionableQuestion === false || primary.startsWith('unsupported.')) {
		return {
			isScopeLimit: true,
			whatToDo:
				'What to do: Double-check the entries that triggered this rule. Because this IRS/state form or special calculation is not automated in this tax year, Tax Return 4 All pauses PDF export rather than guessing — complete this form manually or with a CPA/other tax software.'
		};
	}

	return null;
}

export function isScopeLimitDiagnostic(
	d: Diagnostic,
	hasActionableQuestion?: boolean
): boolean {
	return Boolean(describeDiagnosticGuidance(d, { hasActionableQuestion })?.isScopeLimit);
}

/** Topics with activity OR blocking diagnostics can never be marked "Not needed". */
export function canSkipTopic(
	hasRealActivity: boolean,
	topicIssues: readonly Diagnostic[]
): boolean {
	return !hasRealActivity && topicIssues.length === 0;
}

const STATE_INTERVIEW_SECTION_IDS: Record<string, string> = {
	ca: 'california',
	ny: 'new_york'
};

/** Interview section id used by the engine for a state jurisdiction code. */
export function stateInterviewSectionId(code: string): string {
	return STATE_INTERVIEW_SECTION_IDS[code.toLowerCase()] ?? code.toLowerCase();
}

/** Deduction & credit statements; every other document kind counts as income. */
export const DEDUCTION_DOCUMENT_KINDS = new Set([
	'1098',
	'1098-e',
	'1098-t',
	'1099-sa',
	'5498-sa'
]);

export function documentCategory(kind: string): 'income' | 'deductions' {
	return DEDUCTION_DOCUMENT_KINDS.has(kind.toLowerCase()) ? 'deductions' : 'income';
}

export function countDocuments(kinds: string[]): { income: number; deductions: number } {
	let income = 0;
	let deductions = 0;
	for (const kind of kinds) {
		if (documentCategory(kind) === 'deductions') deductions += 1;
		else income += 1;
	}
	return { income, deductions };
}

function blockingFacts(diagnostics: Diagnostic[]): Set<string> {
	const ids = new Set<string>();
	for (const d of diagnostics) {
		if (d.severity !== 'error' && d.severity !== 'unsupported') continue;
		for (const id of d.ids) ids.add(id);
	}
	return ids;
}

function statusFor(
	questions: Question[],
	blocking: Set<string>,
	opts: { extraActivity?: boolean; extraFacts?: string[] } = {}
): ProgressStatus {
	const answered = questions.filter(isQuestionAnswered).length;
	if (answered === 0 && !opts.extraActivity) return 'todo';
	const facts = [...questions.map((q) => q.fact), ...(opts.extraFacts ?? [])];
	if (facts.some((f) => blocking.has(f))) return 'attention';
	if (questions.some((q) => q.required && !isQuestionAnswered(q))) return 'started';
	return 'done';
}

function rollUp(statuses: ProgressStatus[]): ProgressStatus {
	if (statuses.length === 0) return 'todo';
	if (statuses.some((s) => s === 'attention')) return 'attention';
	if (statuses.every((s) => s === 'done')) return 'done';
	if (statuses.every((s) => s === 'todo')) return 'todo';
	return 'started';
}

function isMarried(page: InterviewPage): boolean {
	const fs = page.questions.find((q) => q.fact === 'us.filing_status')?.value;
	return fs === 'mfj' || fs === 'mfs';
}

/** Owners whose HDHP coverage the Health Coverage step asks about. */
export function hsaOwnersFor(page: InterviewPage): HsaOwner[] {
	return HSA_OWNERS.filter((owner) => owner === 'taxpayer' || isMarried(page));
}

/** Questions the Personal & Family Health Coverage step collects, across federal + state pages. */
export function healthStepQuestions(
	federal: InterviewPage,
	statePages: Record<string, InterviewPage>
): { hsa: Record<HsaOwner, Question[]>; state: Question[] } {
	const byFact = new Map(federal.questions.map((q) => [q.fact, q]));
	const hsa = { taxpayer: [], spouse: [] } as Record<HsaOwner, Question[]>;
	for (const owner of hsaOwnersFor(federal)) {
		for (const month of HSA_MONTHS) {
			const q = byFact.get(hsaMonthCoverageFact(owner, month));
			if (q) hsa[owner].push(q);
		}
	}
	const seen = new Set<string>();
	const state: Question[] = [];
	for (const page of Object.values(statePages)) {
		for (const q of page.questions) {
			if (isStateHealthCoverageFact(q.fact) && !seen.has(q.fact)) {
				seen.add(q.fact);
				state.push(q);
			}
		}
	}
	return { hsa, state };
}

const DOC_FACT_RE =
	/^(?:us|id)\.(w2|1099-int|1099-div|1099-b|1099-nec|1099-misc|1099-k|1099-r|1099-g|ssa-1099|w2g|1098-e|1098-t|1098|1099-sa|5498-sa)\.(\d+)(?:\.(.+))?$/;

export interface ParsedDocumentFact {
	kind: string;
	index: number;
	field: string | null;
}

/** Parses a tax-graph fact id (e.g. `us.w2.0.box14`) into `(kind, per-kind 0-based index, field)`. */
export function parseDocumentFactId(id: string): ParsedDocumentFact | null {
	const m = DOC_FACT_RE.exec(id.trim());
	if (!m) return null;
	const index = Number.parseInt(m[2], 10);
	if (!Number.isSafeInteger(index) || index < 0) return null;
	return {
		kind: m[1].toLowerCase(),
		index,
		field: m[3] ?? null
	};
}

export interface DocumentIndexEntry {
	kind: string;
	index: number;
}

/** Builds per-kind 0-based document indices matching `t4a_model::document::populate_documents_graph_facts`. */
export function buildDocumentIndexMap(
	docs: readonly (Pick<TaxDocument, 'id' | 'kind'> & { data?: Record<string, string | undefined> })[]
): Map<string, DocumentIndexEntry> {
	const counts = new Map<string, number>();
	const map = new Map<string, DocumentIndexEntry>();
	for (const doc of docs) {
		const kind = doc.kind.toLowerCase();
		const idx = counts.get(kind) ?? 0;
		const span = kind === '1099-b' ? count1099BLots(doc.data) : 1;
		counts.set(kind, idx + span);
		map.set(doc.id, { kind, index: idx });
	}
	return map;
}

function hasOverflowW2Box12(doc: TaxDocument): boolean {
	return Object.keys(doc.data).some((k) => {
		const m = /^12\.(\d+)\./.exec(k);
		return Boolean(m && Number.parseInt(m[1], 10) >= 4);
	});
}

/** Resolves the document corresponding to a graph `(kind, index)`, including multi-line 1099-B lots and TY2025 W-2 Box 12 continuations. */
export function resolveDocumentForDiagnosticIndex(
	docs: readonly TaxDocument[],
	kind: string,
	index: number
): TaxDocument | null {
	const kindLower = kind.toLowerCase();
	const matching = docs.filter((d) => d.kind.toLowerCase() === kindLower);
	if (kindLower === '1099-b') {
		let cursor = 0;
		for (const doc of matching) {
			const span = count1099BLots(doc.data);
			if (index >= cursor && index < cursor + span) {
				return doc;
			}
			cursor += span;
		}
		return null;
	}
	if (index >= 0 && index < matching.length) {
		return matching[index];
	}
	if (kindLower === 'w2' && index >= matching.length) {
		const overflow = matching.filter(hasOverflowW2Box12);
		return overflow[index - matching.length] ?? null;
	}
	return null;
}

function isBlockingDiagnostic(d: Diagnostic): boolean {
	return d.severity === 'error' || d.severity === 'unsupported';
}

export function formatDocumentFieldLabel(kind: string, field: string | null): string | null {
	if (!field) return null;
	const lower = field.toLowerCase();
	const kindLower = kind.toLowerCase();
	if (lower === 'employer.ein' || lower === 'employer_key' || lower === 'boxb') {
		return 'Box b (Employer EIN)';
	}
	if (lower === 'employer.name' || lower === 'boxc') {
		return 'Box c (Employer)';
	}
	if (lower === 'payer') {
		return 'Payer / Filer';
	}
	if (lower === 'owner') {
		return 'Belongs to';
	}
	if (/^box14[a-z]?(?:\.|$)/.test(lower)) {
		return 'Box 14 (Other)';
	}
	const box12Fixed = /^box12([a-d])(?:\.|$)/.exec(lower);
	if (box12Fixed) {
		return `Box 12${box12Fixed[1]}`;
	}
	const box12Dyn = /^box12\.(\d+)(?:\.|$)/.exec(lower);
	if (box12Dyn) {
		return `Box 12 (item ${Number.parseInt(box12Dyn[1], 10) + 1})`;
	}
	if (lower === 'box13' || lower.startsWith('box13.')) {
		if (lower === 'box13.retirement') return 'Box 13 (Retirement plan)';
		if (lower === 'box13.statutory') return 'Box 13 (Statutory employee)';
		if (lower === 'box13.sick_pay') return 'Box 13 (Third-party sick pay)';
		return 'Box 13';
	}
	const boxNum = /^box(\d+[a-z]?)(?:\.|$)/.exec(lower);
	if (boxNum) {
		return `Box ${boxNum[1]}`;
	}
	if (kindLower === '1099-b' && (lower === 'loss' || lower === 'wash_sale' || lower === 'basis')) {
		return lower === 'wash_sale' ? 'Wash sale' : lower === 'basis' ? 'Cost basis' : 'Capital gain / loss';
	}
	if ((kindLower === '1099-nec' || kindLower === '1099-k') && lower === 'schc') {
		return 'Schedule C assignment';
	}
	if (lower === 'foreign_tax' || lower.startsWith('foreign_tax.')) {
		return 'Foreign Tax Creditability';
	}
	if (lower === 'account_type') {
		if (kindLower === '5498-sa') return 'Box 6 (Account type)';
		if (kindLower === '1099-sa') return 'Box 5 (Account type)';
	}
	return null;
}

/** Maps a document diagnostic field suffix to an editor `box-*` key for highlighting & scrolling. */
export function documentBoxKeyFromField(kind: string, field: string | null): string | null {
	if (!field) return null;
	const lower = field.toLowerCase();
	const kindLower = kind.toLowerCase();
	if (lower === 'employer.ein' || lower === 'employer_key' || lower === 'boxb') return 'box-b';
	if (lower === 'employer.name' || lower === 'boxc') return 'box-c';
	if (lower === 'payer') return 'payer';
	if (/^box14[a-z]?(?:\.|$)/.test(lower)) return 'box-14';
	if (lower.startsWith('box12')) return 'box-12';
	if (lower === 'box13' || lower.startsWith('box13.')) return 'box-13';
	if (lower === 'foreign_tax' || lower.startsWith('foreign_tax.')) return 'foreign-tax';
	if (lower === 'account_type') {
		if (kindLower === '5498-sa') return 'box-6';
		if (kindLower === '1099-sa') return 'box-5';
	}
	const boxNum = /^box(\d+[a-z]?)(?:\.|$)/.exec(lower);
	if (boxNum) return `box-${boxNum[1]}`;
	return null;
}

export interface DocumentIssue {
	diagnostic: Diagnostic;
	field: string | null;
	fieldLabel: string | null;
	boxKey: string | null;
}

export function isCaSchedulePDiagnostic(d: Diagnostic): boolean {
	const cite = (d.citation ?? '').toLowerCase();
	const msg = d.message ?? '';
	const isCaOrSchP = /\bftb(?:\.|\s)/i.test(cite) || /\bSchedule\s+P\b/i.test(msg);
	return isCaOrSchP && /\bSchedule\s+P\b|\bAMT\b|alternative minimum/i.test(msg);
}

const CA_CITATION_RE = /^\s*(?:ftb(?:\.|\s)|schedule\s+ca\b)/i;
const NY_CITATION_RE = /^\s*(?:nys(?:\.|\s)|ny\s+it-|it-(?:201|203|196|225|112|360))/i;
const CA_RENTAL_PROP_RE = /^ca\.rental\.property\.\d+\./;
const STATE_NON_US_ID_RE = /^(pa40|[a-z]{2})\./;

function isFederalExceptionStateId(id: string): boolean {
	return isHealthCoverageFact(id) || CA_RENTAL_PROP_RE.test(id) || id.startsWith('id.dependent.');
}

function inferStateCitationOwner(
	d: Diagnostic,
	isMock: boolean
): { code: string; section: string; topic: string; focusFactId: string } | null {
	const ids = d.ids ?? [];
	if (ids.some((id) => isHealthCoverageFact(id) || CA_RENTAL_PROP_RE.test(id))) {
		return null;
	}
	const cite = d.citation ?? '';
	const msg = d.message ?? '';
	const first = ids[0] ?? '';

	if (isCaSchedulePDiagnostic(d)) {
		return {
			code: 'ca',
			section: isMock ? 'state_ca' : 'california',
			topic: 'state_adjustments',
			focusFactId: first
		};
	}

	// If a diagnostic explicitly carries a non-US state fact alongside a US fact (e.g.
	// ['ca.filing_status', 'us.filing_status'] or ['us.f1040.l2b', 'ms.muni_interest_non_ms']),
	// let that state fact determine ownership instead of leaking onto Federal.
	const explicitStateId = ids.find((id) => {
		const m = STATE_NON_US_ID_RE.exec(id);
		return Boolean(m && m[1] !== 'us' && !isFederalExceptionStateId(id));
	});
	if (explicitStateId && !first.startsWith(explicitStateId.split('.')[0] + '.')) {
		const t = resolveFactTarget(explicitStateId, isMock);
		const m = STATE_NON_US_ID_RE.exec(explicitStateId)!;
		const code = m[1] === 'pa40' ? 'pa' : m[1];
		return {
			code,
			section: t.section,
			topic: t.topic ?? 'state_core',
			focusFactId: explicitStateId
		};
	}

	// State-cited diagnostics that reference US fact IDs (e.g. CA Schedule CA citing us.scha.gambling_losses
	// or us.schd.l4, or NY citing a US fact) belong to the citing state, never Federal.
	if (CA_CITATION_RE.test(cite)) {
		const caId = ids.find((id) => id.startsWith('ca.') && !isFederalExceptionStateId(id));
		if (caId) {
			const t = resolveFactTarget(caId, isMock);
			return {
				code: 'ca',
				section: t.section,
				topic: t.topic ?? 'state_core',
				focusFactId: caId
			};
		}
		if (first.startsWith('us.') || first.startsWith('unsupported.')) {
			return {
				code: 'ca',
				section: isMock ? 'state_ca' : 'california',
				topic: 'state_adjustments',
				focusFactId: first
			};
		}
	}

	if (NY_CITATION_RE.test(cite)) {
		const nyId = ids.find((id) => id.startsWith('ny.') && !isFederalExceptionStateId(id));
		if (nyId) {
			const t = resolveFactTarget(nyId, isMock);
			return {
				code: 'ny',
				section: t.section,
				topic: t.topic ?? 'state_core',
				focusFactId: nyId
			};
		}
		if (first.startsWith('us.') || first.startsWith('unsupported.')) {
			return {
				code: 'ny',
				section: isMock ? 'state_ny' : 'new_york',
				topic: /itemiz|gambl/i.test(msg) ? 'state_itemized' : 'state_core',
				focusFactId: first
			};
		}
	}

	return null;
}

export type DiagnosticRoute =
	| {
			kind: 'document';
			docKind: string;
			index: number;
			boxKey: string | null;
			label: string;
			fieldLabel: string | null;
	  }
	| {
			kind: 'capital_sale';
			docId: string;
			field: 'proceeds' | 'basis' | 'verification' | null;
			label: string;
			section: string;
			stage: 'income';
			topic: 'investments';
	  }
	| {
			kind: 'forms';
			formId: string;
			explainId: string;
	  }
	| {
			kind: 'personal';
			section: string;
			stage: 'personal';
			personalStep: number;
			focusFactId: string;
			groupId?: string;
			instanceIndex?: number;
			advanced: boolean;
			isFallback?: boolean;
	  }
	| {
			kind: 'topic';
			section: string;
			stage: Exclude<GuidedStageId, 'personal'>;
			topic: string;
			focusFactId: string;
			groupId?: string;
			instanceIndex?: number;
			advanced: boolean;
			isFallback?: boolean;
	  };

/**
 * Single canonical diagnostic router shared by `TaxAppState.jumpToFix`,
 * `describeDiagnosticLocation`, `topicBlockingDiagnostics`, `stageAttentionItems`,
 * and `personalStepAttentionItems` so every badge, banner, and Fix button agrees.
 */
export function resolveDiagnosticRoute(
	d: Diagnostic,
	opts: { docs?: readonly TaxDocument[]; isMock?: boolean } = {}
): DiagnosticRoute | null {
	const ids = d.ids ?? [];
	if (ids.length === 0) return null;
	const docs = opts.docs ?? [];
	const isMock = opts.isMock ?? false;
	const msg = d.message ?? '';
	const targetId = ids[0];

	// 1. California Schedule P / AMT (even when referencing us.sch1.l3, us.taxpayer.dob, etc.)
	if (isCaSchedulePDiagnostic(d)) {
		return {
			kind: 'topic',
			section: isMock ? 'state_ca' : 'california',
			stage: 'state',
			topic: 'state_adjustments',
			focusFactId: targetId,
			advanced: false
		};
	}

	// 2. Missing proceeds or substantiated cost basis on capital-sale or 1099-B
	if (/Missing proceeds or substantiated basis/i.test(msg)) {
		const hits = findCapitalDocsMissingBasis(docs);
		const capitalHit = hits.find((h) => h.kind === 'capital-sale');
		const bHit = hits.find((h) => h.kind === '1099-b');
		if (capitalHit) {
			return {
				kind: 'capital_sale',
				docId: capitalHit.doc.id,
				field: capitalHit.missingProceeds ? 'proceeds' : 'basis',
				label: capitalHit.label,
				section: isMock ? 'income' : 'federal',
				stage: 'income',
				topic: 'investments'
			};
		}
		if (bHit) {
			return {
				kind: 'document',
				docKind: '1099-b',
				index: bHit.kindIndex,
				boxKey: bHit.missingProceeds && !bHit.missingBasis ? 'box-1d' : 'box-1e',
				label: bHit.label,
				fieldLabel: bHit.missingProceeds && !bHit.missingBasis ? 'Proceeds' : 'Cost basis'
			};
		}
	}

	// 3. Explicit us.capital_sales.<idx>.<field>
	const capitalSaleIdMatch = /^us\.capital_sales\.(\d+)(?:\.(.+))?$/.exec(targetId);
	if (capitalSaleIdMatch) {
		const idx = Number.parseInt(capitalSaleIdMatch[1], 10);
		const fieldSuffix = (capitalSaleIdMatch[2] ?? '').toLowerCase();
		const capitalSales = docs.filter((doc) => doc.kind.toLowerCase() === 'capital-sale');
		const targetDoc = capitalSales[idx];
		if (targetDoc) {
			const field: 'proceeds' | 'basis' | 'verification' | null =
				fieldSuffix === 'proceeds'
					? 'proceeds'
					: fieldSuffix === 'basis'
						? 'basis'
						: fieldSuffix === 'records_complete' || fieldSuffix === 'wash_sale_reviewed'
							? 'verification'
							: null;
			return {
				kind: 'capital_sale',
				docId: targetDoc.id,
				field,
				label: targetDoc.data.description?.trim() || targetDoc.title || `Capital sale #${idx + 1}`,
				section: isMock ? 'income' : 'federal',
				stage: 'income',
				topic: 'investments'
			};
		}
		return {
			kind: 'topic',
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'investments',
			focusFactId: targetId,
			advanced: false
		};
	}

	// 4. Concrete document instance fact IDs (excluding wildcard patterns like us.1099-int.*.box9
	// and us.1098.*.box6) always belong to their document editor, even when emitted by a state rule.
	const docParsed = targetId === 'us.1098.*.box6' ? null : parseDocumentFactId(targetId);
	if (docParsed) {
		const doc = resolveDocumentForDiagnosticIndex(docs, docParsed.kind, docParsed.index);
		const formCode = docParsed.kind === 'w2' ? 'W-2' : docParsed.kind.toUpperCase();
		const label = doc?.title || `${formCode} #${docParsed.index + 1}`;
		return {
			kind: 'document',
			docKind: docParsed.kind,
			index: docParsed.index,
			boxKey: documentBoxKeyFromField(docParsed.kind, docParsed.field),
			label,
			fieldLabel: formatDocumentFieldLabel(docParsed.kind, docParsed.field)
		};
	}

	// 5. State-cited or mixed state+US diagnostics (excluding health coverage & ca.rental.property.*)
	const stateOwner = inferStateCitationOwner(d, isMock);
	if (stateOwner) {
		// Still allow genuine state form-line IDs (like ca.schca.* or ny.it201.l*) to jump to Forms View.
		const stateFormCandidate = stateOwner.focusFactId;
		if (stateFormCandidate.startsWith('ca.')) {
			if (stateFormCandidate.startsWith('ca.schcanr')) {
				return { kind: 'forms', formId: 'ca.schcanr', explainId: stateFormCandidate };
			}
			if (stateFormCandidate.startsWith('ca.schca')) {
				return { kind: 'forms', formId: 'ca.schca', explainId: stateFormCandidate };
			}
			if (stateFormCandidate.startsWith('ca.f3801') || stateFormCandidate.startsWith('ca.ftb3801')) {
				return { kind: 'forms', formId: 'ca.f3801', explainId: stateFormCandidate };
			}
			if (stateFormCandidate.startsWith('ca.f3885a') || stateFormCandidate.startsWith('ca.ftb3885a')) {
				return { kind: 'forms', formId: 'ca.f3885a', explainId: stateFormCandidate };
			}
			if (stateFormCandidate.startsWith('ca.f540nr')) {
				return { kind: 'forms', formId: 'ca.f540nr', explainId: stateFormCandidate };
			}
			if (stateFormCandidate.includes('f540')) {
				return { kind: 'forms', formId: 'ca.f540', explainId: stateFormCandidate };
			}
		}
		const nyFormOwner = /^ny\.(it(?:201att|201|203att|203b|203|360_1|196|225|213|214|215|216|272|112r|2105_9|209|227)|y203)(?:\.|$)/.exec(
			stateFormCandidate
		);
		if (
			nyFormOwner &&
			(stateFormCandidate.includes('.l') ||
				stateFormCandidate.includes('.p2.') ||
				stateFormCandidate.includes('item_') ||
				stateFormCandidate.includes('.col_') ||
				stateFormCandidate.includes('sch_'))
		) {
			return { kind: 'forms', formId: `ny.${nyFormOwner[1]}`, explainId: stateFormCandidate };
		}
		return {
			kind: 'topic',
			section: stateOwner.section,
			stage: 'state',
			topic: stateOwner.topic,
			focusFactId: stateOwner.focusFactId,
			advanced: false
		};
	}

	// 6. Backdoor Roth IRA (Form 8606) facts route to the matching owner's Form 1099-R
	const iraBasisMatch =
		/^us\.ira\.(taxpayer|spouse)\.(prior_basis|account_value|year_end_value)$/.exec(targetId);
	if (iraBasisMatch) {
		const owner = iraBasisMatch[1];
		let rIndex = 0;
		for (const doc of docs) {
			if (doc.kind.toLowerCase() !== '1099-r') continue;
			const docOwner = doc.owner || 'taxpayer';
			if (
				docOwner === owner &&
				(doc.data.is_conversion === 'true' || doc.data.box7_ira_sep_simple === 'true')
			) {
				return {
					kind: 'document',
					docKind: '1099-r',
					index: rIndex,
					boxKey: 'f8606',
					label: doc.title || `1099-R #${rIndex + 1}`,
					fieldLabel: 'Form 8606'
				};
			}
			rIndex += 1;
		}
	}

	// 7. Computed form-line routes -> Forms View + Explain Drawer
	const nyFormMatch =
		/^ny\.(it(?:201att|201|203att|203b|203|360_1|196|225|213|214|215|216|272|112r|2105_9|209|227)|y203)(?:\.|$)/.exec(
			targetId
		);
	if (
		nyFormMatch &&
		(targetId.includes('.l') ||
			targetId.includes('.p2.') ||
			targetId.includes('item_') ||
			targetId.includes('.col_') ||
			targetId.includes('sch_'))
	) {
		return { kind: 'forms', formId: `ny.${nyFormMatch[1]}`, explainId: targetId };
	}
	if (targetId.startsWith('ca.')) {
		if (targetId.startsWith('ca.schcanr')) {
			return { kind: 'forms', formId: 'ca.schcanr', explainId: targetId };
		}
		if (targetId.startsWith('ca.schca')) {
			return { kind: 'forms', formId: 'ca.schca', explainId: targetId };
		}
		if (targetId.startsWith('ca.f3801') || targetId.startsWith('ca.ftb3801')) {
			return { kind: 'forms', formId: 'ca.f3801', explainId: targetId };
		}
		if (targetId.startsWith('ca.f3885a') || targetId.startsWith('ca.ftb3885a')) {
			return { kind: 'forms', formId: 'ca.f3885a', explainId: targetId };
		}
		if (targetId.startsWith('ca.f540nr')) {
			return { kind: 'forms', formId: 'ca.f540nr', explainId: targetId };
		}
		if (targetId.includes('f540')) {
			return { kind: 'forms', formId: 'ca.f540', explainId: targetId };
		}
	}
	const stateFormTab = resolveStateFormTab(targetId);
	if (stateFormTab) {
		return { kind: 'forms', formId: stateFormTab, explainId: targetId };
	}
	if (targetId.startsWith('us.')) {
		if (/^us\.sche\.l\d/.test(targetId)) {
			return { kind: 'forms', formId: 'us.sche', explainId: targetId };
		}
		if (targetId.startsWith('us.f8582')) {
			return { kind: 'forms', formId: 'us.f8582', explainId: targetId };
		}
		if (targetId.startsWith('us.f4562') && !targetId.startsWith('us.f4562.sche.')) {
			return { kind: 'forms', formId: 'us.f4562', explainId: targetId };
		}
		if (targetId.startsWith('us.f8283')) {
			return { kind: 'forms', formId: 'us.f8283', explainId: targetId };
		}
		if (targetId.startsWith('us.f8960.l')) {
			return { kind: 'forms', formId: 'us.f1040', explainId: targetId };
		}
		if (targetId.includes('f1040') || targetId.includes('sch')) {
			const isInterviewSchInput =
				targetId.startsWith('us.schc.') ||
				targetId.startsWith('us.sche.') ||
				targetId.startsWith('us.edu.') ||
				targetId.startsWith('us.f8863.') ||
				targetId === 'us.sch1.l3' ||
				targetId === 'us.sch1.l5' ||
				(targetId.startsWith('us.scha.') && !/^us\.scha\.l\d/.test(targetId));
			if (!isInterviewSchInput) {
				return {
					kind: 'forms',
					formId: targetId.startsWith('us.schb') ? 'us.schb' : 'us.f1040',
					explainId: targetId
				};
			}
		}
	}

	// 8. Guided Interview route via resolveFactTarget
	const target = resolveFactTarget(targetId, isMock);
	if (target.stage === 'personal') {
		return {
			kind: 'personal',
			section: target.section,
			stage: 'personal',
			personalStep: target.personalStep ?? 0,
			focusFactId: targetId,
			groupId: target.groupId,
			instanceIndex: target.instanceIndex,
			advanced: Boolean(target.advanced && !isMock),
			isFallback: target.isFallback
		};
	}
	return {
		kind: 'topic',
		section: target.section,
		stage: target.stage,
		topic: target.topic ?? 'state_core',
		focusFactId: targetId,
		groupId: target.groupId,
		instanceIndex: target.instanceIndex,
		advanced: Boolean(target.advanced && !isMock),
		isFallback: target.isFallback
	};
}

function isBlankOrMissingField(val: string | undefined): boolean {
	return val === undefined || val === null || val.trim() === '';
}

export interface CapitalDocMissingBasisMatch {
	doc: TaxDocument;
	kind: string;
	kindIndex: number;
	label: string;
	missingProceeds: boolean;
	missingBasis: boolean;
}

export interface CapitalSaleFieldIssues {
	missingProceeds: boolean;
	missingBasis: boolean;
	missingRecords: boolean;
	missingWash: boolean;
	reasons: string[];
}

export function capitalSaleMissingFields(
	data: Record<string, string | undefined>
): CapitalSaleFieldIssues {
	const missingProceeds = isBlankOrMissingField(data.proceeds);
	const missingBasis = isBlankOrMissingField(data.basis);
	const missingRecords = data.records_complete !== 'true';
	const missingWash = data.wash_sale_reviewed !== 'true';
	const reasons: string[] = [];
	if (missingProceeds) reasons.push('Missing proceeds (required)');
	if (missingBasis) reasons.push('Missing cost basis (required)');
	if (missingRecords || missingWash) reasons.push('Records not yet verified');
	return { missingProceeds, missingBasis, missingRecords, missingWash, reasons };
}

export function findCapitalDocsMissingBasis(
	docs: readonly TaxDocument[]
): CapitalDocMissingBasisMatch[] {
	const matches: CapitalDocMissingBasisMatch[] = [];
	const counts = new Map<string, number>();
	for (const doc of docs) {
		const kind = doc.kind.toLowerCase();
		const kindIndex = counts.get(kind) ?? 0;
		counts.set(kind, kindIndex + 1);
		if (kind === '1099-b') {
			const summary = summarize1099BDocument(doc.data);
			if (summary.hasMissingProceeds || summary.hasMissingBasis) {
				matches.push({
					doc,
					kind,
					kindIndex,
					label: doc.title || `1099-B #${kindIndex + 1}`,
					missingProceeds: summary.hasMissingProceeds,
					missingBasis: summary.hasMissingBasis
				});
			}
		} else if (kind === 'capital-sale') {
			const missingProceeds = isBlankOrMissingField(doc.data.proceeds);
			const missingBasis = isBlankOrMissingField(doc.data.basis);
			if (missingProceeds || missingBasis) {
				matches.push({
					doc,
					kind,
					kindIndex,
					label: doc.data.description?.trim() || doc.title || `Capital sale #${kindIndex + 1}`,
					missingProceeds,
					missingBasis
				});
			}
		}
	}
	return matches;
}

export function findCapitalDocMissingBasis(
	docs: readonly TaxDocument[]
): CapitalDocMissingBasisMatch | null {
	const matches = findCapitalDocsMissingBasis(docs);
	return matches.length === 1 ? matches[0] : null;
}

export function sanitizeDiagnosticMessage(
	msg: string,
	docs: readonly TaxDocument[] = []
): string {
	let out = msg.replace(
		/Illinois Form IL-1040 Tier 1 supports full-year residents only;[^.]*\.?/i,
		'Illinois full-year resident Form IL-1040 is supported; part-year and nonresident Schedule NR are not yet supported.'
	);
	out = out.replace(
		/Year-end account value required for excess contribution excise/i,
		'HSA excess contribution detected — check HDHP coverage in Step 5 or your married family HSA limit split in Deductions & Credits → HSA (Form 8889) before entering Dec 31 HSA account value (Form 5498-SA Box 5)'
	);
	out = out.replace(
		/Enter first-day eligible coverage\s*\(none includes Medicare\/disqualifying coverage\)/i,
		"Select your 1st-of-month HDHP health coverage in Step 5 (choose 'None' if you had Medicare or non-HDHP coverage)."
	);
	out = out.replace(
		/Form 8960 line 9b allocates the deducted income taxes by the ratio of line 8 to\s+AGI,\s*the method the IRS illustrates;\s*enter an allocation to use another\s+reasonable method or to add investment property taxes/i,
		'Net Investment Income Tax (Form 8960): your deducted state/local income taxes were automatically allocated to investment income using the standard IRS ratio. Only enter a manual override if you use another IRS-approved method or have investment property taxes.'
	);
	out = out.replace(
		/The SALT limit reduced Schedule A line 5e;\s*enter the state and local income\s+tax allocable to investment income for Form 8960 line 9b/i,
		'Because the SALT cap reduced your state and local tax deduction, enter how much state/local income tax applies to your investment income (Form 8960 Line 9b).'
	);
	out = out.replace(
		/\bus\.hsa\.(?:taxpayer|spouse)\.is_eligibility_confirmed(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Confirm HSA HDHP eligibility in Step 5 · Health Coverage (no disqualifying non-HDHP coverage or Medicare)'
	);
	out = out.replace(
		/\bus\.hsa\.(?:taxpayer|spouse)\.(?:is_family_allocation_confirmed|family_allocation)(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Confirm your shared family HSA limit split in Deductions & Credits → HSA (Form 8889)'
	);
	out = out.replace(
		/\bunsupported\.qbi\.form_8995a(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Qualified Business Income (QBI) deduction above the Form 8995 income threshold requires Form 8995-A (not yet supported in this tax year).'
	);
	out = out.replace(
		/\bunsupported\.qbi\.suspended_losses(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Prior-year suspended QBI losses require a separate Form 8995 / 8995-A loss tracking worksheet.'
	);
	out = out.replace(
		/\bunsupported\.sehi\.ptc_interaction(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Self-employed health insurance deduction combined with Premium Tax Credit (Form 8962) requires the IRS Pub. 974 iterative calculation.'
	);
	out = out.replace(
		/\bunsupported\.f2210\.full_waiver(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Form 2210 full penalty waiver (Box A) requires a separate waiver request statement.'
	);
	out = out.replace(
		/\bunsupported\.f2210\.partial_waiver(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Form 2210 partial penalty waiver (Box B) requires a separate waiver request statement.'
	);
	out = out.replace(
		/\bunsupported\.f2210\.annualized(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Form 2210 annualized income installment method (Schedule AI) requires separate quarterly income inputs.'
	);
	out = out.replace(
		/\bunsupported\.f2210\.actual_withholding(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Form 2210 actual-dates withholding election (Box D) requires per-period withholding dates.'
	);
	out = out.replace(
		/\bunsupported\.f2210\.disaster_relief(?:\s+requires\s+a\s+form\s+or\s+situation\s+not[^.]*\.?)?/i,
		'Form 2210 disaster relief penalty waiver requires a separate IRS relief determination.'
	);
	if (/Missing proceeds or substantiated basis;\s*absent basis is never zero basis/i.test(out)) {
		const hit = findCapitalDocMissingBasis(docs);
		out = hit
			? `Missing proceeds or cost basis on ${hit.label} (a blank basis is never treated as $0).`
			: 'Missing proceeds or cost basis on a 1099-B or capital sale (a blank basis is never treated as $0).';
	}
	out = out.replace(
		/\bus\.(w2|1099-[a-z]+|1098(?:-[a-z]+)?|5498(?:-sa)?|ssa-1099|w2g)\.(\d+)\.([a-z0-9_.]+)\b/gi,
		(_full, kind: string, _idx: string, field: string) => {
			const form = kind.toLowerCase() === 'w2' ? 'W-2' : kind.toUpperCase();
			const label = formatDocumentFieldLabel(kind.toLowerCase(), field);
			return label ? `Form ${form} (${label})` : `Form ${form}`;
		}
	);
	return out;
}

/** Returns blocking diagnostics tied to a specific document instance. */
export function diagnosticsForDocument(
	doc: Pick<TaxDocument, 'id' | 'kind'>,
	docs: readonly TaxDocument[],
	diagnostics: readonly Diagnostic[]
): DocumentIssue[] {
	const indexMap = buildDocumentIndexMap(docs);
	const entry = indexMap.get(doc.id);
	if (!entry) return [];
	const issues: DocumentIssue[] = [];
	const seen = new Set<string>();
	const missingBasisHits =
		entry.kind === '1099-b'
			? findCapitalDocsMissingBasis(docs).filter((m) => m.kind === '1099-b' && m.doc.id === doc.id)
			: [];
	for (const diagnostic of diagnostics) {
		if (!isBlockingDiagnostic(diagnostic)) continue;
		if (
			entry.kind === '1099-b' &&
			/Missing proceeds or substantiated basis/i.test(diagnostic.message) &&
			missingBasisHits.length > 0
		) {
			const hit = missingBasisHits[0];
			const boxKeys: Array<{ key: string; field: string; label: string }> = [];
			if (hit.missingProceeds) boxKeys.push({ key: 'box-1d', field: 'proceeds', label: 'Proceeds' });
			if (hit.missingBasis) boxKeys.push({ key: 'box-1e', field: 'basis', label: 'Cost basis' });
			if (boxKeys.length === 0) boxKeys.push({ key: 'box-1e', field: 'basis', label: 'Cost basis' });
			for (const b of boxKeys) {
				const dedupKey = `${diagnostic.severity}|${diagnostic.message}|${b.key}`;
				if (!seen.has(dedupKey)) {
					seen.add(dedupKey);
					issues.push({
						diagnostic,
						field: b.field,
						fieldLabel: b.label,
						boxKey: b.key
					});
				}
			}
			continue;
		}
		for (const id of diagnostic.ids ?? []) {
			const parsed = parseDocumentFactId(id);
			if (!parsed || parsed.kind !== entry.kind) continue;
			const resolved = resolveDocumentForDiagnosticIndex(docs, parsed.kind, parsed.index);
			if (!resolved || resolved.id !== doc.id) continue;
			const boxKey = documentBoxKeyFromField(parsed.kind, parsed.field);
			const dedupKey = `${diagnostic.severity}|${diagnostic.message}|${boxKey ?? ''}`;
			if (seen.has(dedupKey)) continue;
			seen.add(dedupKey);
			issues.push({
				diagnostic,
				field: parsed.field,
				fieldLabel: formatDocumentFieldLabel(parsed.kind, parsed.field),
				boxKey
			});
		}
	}
	return issues;
}

export interface StageDocumentIssueGroup {
	doc: TaxDocument | null;
	kind: string;
	index: number;
	label: string;
	issues: DocumentIssue[];
}

/** Groups blocking document diagnostics for a section (`income` or `deductions`) by document. */
export function stageDocumentIssues(
	category: 'income' | 'deductions',
	docs: readonly TaxDocument[],
	diagnostics: readonly Diagnostic[]
): StageDocumentIssueGroup[] {
	const byTarget = new Map<string, StageDocumentIssueGroup>();
	const seenPerTarget = new Set<string>();
	const missingBasisHits =
		category === 'income'
			? findCapitalDocsMissingBasis(docs).filter((m) => m.kind === '1099-b')
			: [];
	for (const diagnostic of diagnostics) {
		if (!isBlockingDiagnostic(diagnostic)) continue;
		if (
			category === 'income' &&
			/Missing proceeds or substantiated basis/i.test(diagnostic.message) &&
			missingBasisHits.length > 0
		) {
			for (const hit of missingBasisHits) {
				const key = `doc:${hit.doc.id}`;
				const boxKey = hit.missingProceeds && !hit.missingBasis ? 'box-1d' : 'box-1e';
				const field = boxKey === 'box-1d' ? 'proceeds' : 'basis';
				const fieldLabel = boxKey === 'box-1d' ? 'Proceeds' : 'Cost basis';
				const dedup = `${key}|${diagnostic.message}|${boxKey}`;
				if (!seenPerTarget.has(dedup)) {
					seenPerTarget.add(dedup);
					let group = byTarget.get(key);
					if (!group) {
						group = {
							doc: hit.doc,
							kind: '1099-b',
							index: hit.kindIndex,
							label: hit.label,
							issues: []
						};
						byTarget.set(key, group);
					}
					group.issues.push({
						diagnostic,
						field,
						fieldLabel,
						boxKey
					});
				}
			}
			continue;
		}
		for (const id of diagnostic.ids ?? []) {
			const parsed = parseDocumentFactId(id);
			if (!parsed || documentCategory(parsed.kind) !== category) continue;
			const resolved = resolveDocumentForDiagnosticIndex(docs, parsed.kind, parsed.index);
			const key = resolved ? `doc:${resolved.id}` : `kind:${parsed.kind}:${parsed.index}`;
			const boxKey = documentBoxKeyFromField(parsed.kind, parsed.field);
			const dedup = `${key}|${diagnostic.message}|${boxKey ?? ''}`;
			if (seenPerTarget.has(dedup)) continue;
			seenPerTarget.add(dedup);
			let group = byTarget.get(key);
			if (!group) {
				const formCode = parsed.kind === 'w2' ? 'W-2' : parsed.kind.toUpperCase();
				const label = resolved?.title || `${formCode} #${parsed.index + 1}`;
				group = { doc: resolved, kind: parsed.kind, index: parsed.index, label, issues: [] };
				byTarget.set(key, group);
			}
			group.issues.push({
				diagnostic,
				field: parsed.field,
				fieldLabel: formatDocumentFieldLabel(parsed.kind, parsed.field),
				boxKey
			});
		}
	}
	return Array.from(byTarget.values());
}

/** Actionable banner items for Tax Documents (`income` or `deductions`). */
export function documentSectionAttentionItems(
	category: 'income' | 'deductions',
	docs: readonly TaxDocument[],
	diagnostics: readonly Diagnostic[]
): AttentionItem[] {
	const groups = stageDocumentIssues(category, docs, diagnostics);
	const items: AttentionItem[] = [];
	for (const group of groups) {
		const first = group.issues[0];
		if (!first) continue;
		const location = first.fieldLabel
			? `Tax Documents · ${group.label} (${first.fieldLabel})`
			: `Tax Documents · ${group.label}`;
		items.push({
			key: `doc:${group.kind}:${group.index}:${first.boxKey ?? ''}:${first.diagnostic.message}`,
			diagnostic: first.diagnostic,
			message: sanitizeDiagnosticMessage(first.diagnostic.message, docs),
			location,
			actionLabel: 'Open document →',
			topicId: null,
			documentTarget: {
				kind: group.kind,
				index: group.index,
				boxKey: first.boxKey
			}
		});
	}
	return items;
}

export type DisplayDiagnosticSeverity = 'upcoming' | 'error' | 'unsupported' | 'warning' | 'info';

/** Shared severity classification for both Review & Audit and the Inspector sidebar. */
export function classifyDiagnostic(d: Diagnostic): DisplayDiagnosticSeverity {
	if (isUpcomingRequiredDiagnostic(d)) return 'upcoming';
	return d.severity;
}

export const UPCOMING_REQUIRED_FACT_RE =
	/^(?:us\.filing_status|us\.taxpayer\.marital_status_dec31|ca\.filing_status|ca\.health_coverage\.full_year|ny\.residency|[a-z]{2}\.residency(?:\.status)?)$/;

export function isUpcomingRequiredDiagnostic(d: Diagnostic): boolean {
	const hasUpcomingId = (d.ids ?? []).some((id) => UPCOMING_REQUIRED_FACT_RE.test(id));
	if (!hasUpcomingId) return false;
	return /(?:Select a valid|Marital status at year end is required|Confirm full-year household health coverage|supports full-year residents only)/i.test(
		d.message
	);
}

/** Human-readable target label for Audit Check and Review & Audit rows. */
export function describeDiagnosticLocation(
	d: Diagnostic,
	docs: readonly TaxDocument[] = [],
	jurisdictions: readonly { id: string; label: string }[] = []
): string {
	const route = resolveDiagnosticRoute(d, { docs, isMock: false });
	if (!route) return 'Guided Interview';

	if (isCaSchedulePDiagnostic(d)) {
		return 'California Return · Adjustments & AMT';
	}

	switch (route.kind) {
		case 'document':
			return route.fieldLabel
				? `Tax Documents · ${route.label} · ${route.fieldLabel}`
				: `Tax Documents · ${route.label}`;
		case 'capital_sale':
			return `Guided Interview · Investments · ${route.label}`;
		case 'personal': {
			const step = PERSONAL_STEPS[route.personalStep];
			if (step) return step.label.replace(/^(\d+)\.\s*/, 'Step $1 · ');
			return 'Personal & Family';
		}
		case 'forms': {
			if (route.formId.startsWith('ca.')) return 'California Return';
			if (route.formId.startsWith('ny.')) return 'New York Return';
			const st = /^([a-z]{2})\./.exec(route.formId);
			if (st && st[1] !== 'us') {
				const jur = jurisdictions.find((j) => j.id.toLowerCase() === st[1]);
				return `${jur ? jur.label : st[1].toUpperCase()} Return`;
			}
			return 'Forms View';
		}
		case 'topic': {
			if (route.stage === 'state') {
				if (route.section === 'california') return 'California Return';
				if (route.section === 'new_york') return 'New York Return';
				const jur = jurisdictions.find((j) => j.id.toLowerCase() === route.section.toLowerCase());
				return `${jur ? jur.label : route.section.toUpperCase()} Return`;
			}
			if (route.focusFactId.startsWith('us.f8960.') || route.focusFactId.startsWith('us.investment_expenses.')) {
				return 'Guided Interview · Investments & Form 8960';
			}
			const topic = GUIDED_TOPICS.find((t) => t.id === route.topic);
			if (topic) return `Guided Interview · ${topic.title}`;
			return 'Guided Interview';
		}
	}
}

function diagnosticDedupKey(d: Diagnostic): string {
	return `${d.severity}|${d.message}|${(d.ids ?? []).join(',')}`;
}

function isDiagnosticForTopicBucket(
	d: Diagnostic,
	params: {
		bucket: TopicBucket;
		allPageQuestions: readonly Question[];
		docs: readonly TaxDocument[];
		section: string;
		stage: Exclude<GuidedStageId, 'personal'>;
		bucketFacts: Set<string>;
		prefixes: string[];
		answeredFacts: Set<string>;
	}
): boolean {
	if (!isBlockingDiagnostic(d)) return false;
	const { bucket, allPageQuestions, docs, section, stage, bucketFacts, prefixes, answeredFacts } =
		params;
	const ids = d.ids ?? [];
	const route = resolveDiagnosticRoute(d, { docs, isMock: false });
	if (!route) return false;

	let matchesBucket = false;
	if (route.kind === 'capital_sale') {
		matchesBucket = stage === 'income' && bucket.meta.id === 'investments';
	} else if (route.kind === 'topic') {
		matchesBucket =
			stage === route.stage &&
			(stage !== 'state' || section === route.section) &&
			bucket.meta.id === route.topic;
	} else if (route.kind === 'personal' && route.isFallback) {
		// Unknown page-declared facts (e.g. an advanced override registered directly on the page)
		// still attribute to their declaring topic bucket instead of disappearing.
		matchesBucket = ids.some((id) => bucketFacts.has(id) || prefixes.some((p) => id.startsWith(p)));
	} else {
		// Non-fallback personal, document, and forms-view diagnostics belong strictly to their
		// canonical owner — never leak them onto unrelated interview topic cards.
		matchesBucket = false;
	}

	if (!matchesBucket) return false;
	if (isUpcomingRequiredDiagnostic(d) && !ids.some((id) => answeredFacts.has(id))) {
		return false;
	}
	void allPageQuestions;
	return true;
}

/**
 * Blocking diagnostics belonging to one topic bucket — including `advanced: true` facts
 * (like `us.hsa.*.year_end_value`), group prefixes, CA Schedule P, `capital-sale` missing
 * basis, and `resolveFactTarget`-routed diagnostics.
 */
export function topicBlockingDiagnostics(params: {
	bucket: TopicBucket;
	allPageQuestions: readonly Question[];
	diagnostics: readonly Diagnostic[];
	docs?: readonly TaxDocument[];
	section: string;
	stage: Exclude<GuidedStageId, 'personal'>;
}): Diagnostic[] {
	const { bucket, allPageQuestions, diagnostics, docs = [], section, stage } = params;
	const bucketQuestions = [
		...bucket.questions,
		...bucket.groups.flatMap((g) => g.instances.flatMap((i) => i.questions))
	];
	const bucketFacts = new Set<string>(bucketQuestions.map((q) => q.fact));
	const answeredFacts = new Set<string>(
		bucketQuestions.filter(isQuestionAnswered).map((q) => q.fact)
	);
	for (const q of allPageQuestions) {
		if (isHealthCoverageFact(q.fact)) continue;
		const matchesStage = stage === 'state' ? true : !q.stage || q.stage === stage;
		if (matchesStage && effectiveQuestionTopic(q, stage) === bucket.meta.id) {
			bucketFacts.add(q.fact);
			if (isQuestionAnswered(q)) answeredFacts.add(q.fact);
		}
	}
	const prefixes = (bucket.meta.groupKinds ?? []).map((gk) => `${gk}.`);
	const out: Diagnostic[] = [];
	const seen = new Set<string>();
	for (const d of diagnostics) {
		if (
			!isDiagnosticForTopicBucket(d, {
				bucket,
				allPageQuestions,
				docs,
				section,
				stage,
				bucketFacts,
				prefixes,
				answeredFacts
			})
		) {
			continue;
		}
		const key = diagnosticDedupKey(d);
		if (seen.has(key)) continue;
		seen.add(key);
		out.push(d);
	}
	return out;
}

/**
 * Single source of truth for actionable warnings on `income`, `deductions`, `other`,
 * and `state` stages — drives both the sidebar `attention` dot and `<AttentionBanner>`.
 */
export function stageAttentionItems(params: {
	stage: Exclude<GuidedStageId, 'personal'>;
	page: InterviewPage | null;
	buckets: readonly TopicBucket[];
	diagnostics: readonly Diagnostic[];
	docs?: readonly TaxDocument[];
	docCount?: number;
	jurisdictions?: readonly { id: string; label: string }[];
}): AttentionItem[] {
	const {
		stage,
		page,
		buckets,
		diagnostics,
		docs = [],
		docCount = 0,
		jurisdictions = []
	} = params;
	const items: AttentionItem[] = [];
	const seenDiagKeys = new Set<string>();

	// 1. Document issues tied to this stage (income / deductions).
	if ((stage === 'income' || stage === 'deductions') && (docs.length > 0 || docCount > 0)) {
		for (const item of documentSectionAttentionItems(stage, docs, diagnostics)) {
			const dk = diagnosticDedupKey(item.diagnostic);
			seenDiagKeys.add(dk);
			items.push(item);
		}
	}

	const allPageQuestions = page?.questions ?? [];
	const section = page?.section ?? (stage === 'state' ? '' : 'federal');

	// 2. Topic-level blocking diagnostics (including advanced facts & routed items).
	for (const bucket of buckets) {
		const topicDiags = topicBlockingDiagnostics({
			bucket,
			allPageQuestions,
			diagnostics,
			docs,
			section,
			stage
		});
		for (const d of topicDiags) {
			const dk = diagnosticDedupKey(d);
			if (seenDiagKeys.has(dk)) continue;
			seenDiagKeys.add(dk);
			const guidance = describeDiagnosticGuidance(d);
			items.push({
				key: `topic:${bucket.meta.id}:${dk}`,
				diagnostic: d,
				message: sanitizeDiagnosticMessage(d.message, docs),
				location: bucket.meta.title,
				actionLabel: 'Fix issue →',
				topicId: bucket.meta.id,
				...(guidance?.isScopeLimit ? { guidance: guidance.whatToDo, isScopeLimit: true } : {})
			});
		}
	}

	// 3. Unbucketed stage/section fallback so no sidebar `attention` lacks an explanation.
	if (page) {
		const allFactsInPage = new Set(allPageQuestions.map((q) => q.fact));
		const answeredInPage = new Set(
			allPageQuestions.filter(isQuestionAnswered).map((q) => q.fact)
		);
		const stageFacts =
			stage === 'state'
				? allFactsInPage
				: new Set(
						allPageQuestions
							.filter((q) => q.stage === stage && !isHealthCoverageFact(q.fact))
							.map((q) => q.fact)
					);
		for (const d of diagnostics) {
			if (!isBlockingDiagnostic(d)) continue;
			const dk = diagnosticDedupKey(d);
			if (seenDiagKeys.has(dk)) continue;
			const ids = d.ids ?? [];
			if (isUpcomingRequiredDiagnostic(d) && !ids.some((id) => answeredInPage.has(id))) {
				continue;
			}
			const route = resolveDiagnosticRoute(d, { docs, isMock: false });
			if (!route) continue;
			// Surface Backdoor Roth IRA (Form 8606) diagnostics routed to a 1099-R on Income with
			// a direct documentTarget so the user jumps straight into the right Form 1099-R.
			if (
				stage === 'income' &&
				route.kind === 'document' &&
				route.docKind === '1099-r' &&
				route.boxKey === 'f8606'
			) {
				seenDiagKeys.add(dk);
				items.push({
					key: `doc:${route.docKind}:${route.index}:${route.boxKey}:${d.message}`,
					diagnostic: d,
					message: sanitizeDiagnosticMessage(d.message, docs),
					location: `Tax Documents · ${route.label} (Form 8606)`,
					actionLabel: 'Open document →',
					topicId: null,
					documentTarget: {
						kind: route.docKind,
						index: route.index,
						boxKey: route.boxKey
					}
				});
				continue;
			}
			// Surface state health-coverage diagnostics (e.g. CA FTB 3853) on that state's
			// banner with an explicit "Go to Step 5 →" action so the state never shows Completed
			// while an unsupported state health-coverage penalty exists, with zero surprise jumps.
			if (
				stage === 'state' &&
				route.kind === 'personal' &&
				isHealthCoverageFact(route.focusFactId) &&
				stageFacts.has(route.focusFactId)
			) {
				seenDiagKeys.add(dk);
				items.push({
					key: `stage:${stage}:${section}:${dk}`,
					diagnostic: d,
					message: sanitizeDiagnosticMessage(d.message, docs),
					location: describeDiagnosticLocation(d, docs, jurisdictions),
					actionLabel: 'Go to Step 5 →',
					topicId: null,
					personalStep: route.personalStep
				});
				continue;
			}
			let matchesStage = false;
			if (route.kind === 'capital_sale') {
				matchesStage = stage === 'income';
			} else if (route.kind === 'topic') {
				matchesStage =
					stage === route.stage && (stage !== 'state' || section === route.section);
			} else if (route.kind === 'personal' && route.isFallback) {
				matchesStage = ids.some((id) => stageFacts.has(id));
			} else {
				matchesStage = false;
			}
			if (!matchesStage) continue;
			seenDiagKeys.add(dk);
			const guidance = describeDiagnosticGuidance(d);
			items.push({
				key: `stage:${stage}:${section}:${dk}`,
				diagnostic: d,
				message: sanitizeDiagnosticMessage(d.message, docs),
				location: describeDiagnosticLocation(d, docs, jurisdictions),
				actionLabel: 'Fix issue →',
				topicId: null,
				...(guidance?.isScopeLimit ? { guidance: guidance.whatToDo, isScopeLimit: true } : {})
			});
		}
	}

	return items;
}

/** Blocking non-upcoming diagnostics belonging to one of the 5 Personal & Family steps. */
export function personalStepAttentionItems(params: {
	stepIndex: number;
	currentStepIndex?: number;
	federal: InterviewPage;
	statePages: Record<string, InterviewPage>;
	diagnostics: readonly Diagnostic[];
	docs?: readonly TaxDocument[];
	jurisdictions?: readonly { id: string; label: string }[];
}): AttentionItem[] {
	const {
		stepIndex,
		currentStepIndex,
		federal,
		statePages,
		diagnostics,
		docs = []
	} = params;
	const step = PERSONAL_STEPS[stepIndex];
	if (!step) return [];

	const fsValue = federal.questions.find((q) => q.fact === 'us.filing_status')?.value;
	const filingStatus = typeof fsValue === 'string' ? fsValue : null;
	const facts = new Set<string>();
	const answeredFacts = new Set<string>();

	if (step.id === 'health') {
		const { hsa, state } = healthStepQuestions(federal, statePages);
		for (const q of state) {
			facts.add(q.fact);
			if (isQuestionAnswered(q)) answeredFacts.add(q.fact);
		}
		for (const owner of hsaOwnersFor(federal)) {
			for (const q of hsa[owner]) {
				facts.add(q.fact);
				if (isQuestionAnswered(q)) answeredFacts.add(q.fact);
			}
			facts.add(`us.hsa.${owner}.is_eligibility_confirmed`);
		}
	} else if (step.id === 'family') {
		for (const g of federal.groups.filter((gr) => gr.kind === 'us.person')) {
			for (const inst of g.instances) {
				for (const q of inst.questions) {
					facts.add(q.fact);
					if (isQuestionAnswered(q)) answeredFacts.add(q.fact);
				}
			}
		}
	} else {
		const { primaryQuestions } = partitionPersonalStepQuestions(
			federal.questions,
			step.id,
			filingStatus
		);
		for (const q of primaryQuestions) {
			facts.add(q.fact);
			if (isQuestionAnswered(q)) answeredFacts.add(q.fact);
		}
	}

	const location = step.label.replace(/^(\d+)\.\s*/, 'Step $1 · ');
	const actionLabel =
		currentStepIndex !== undefined && currentStepIndex !== stepIndex
			? `Go to Step ${stepIndex + 1} →`
			: 'Fix issue →';

	const items: AttentionItem[] = [];
	const seen = new Set<string>();
	for (const d of diagnostics) {
		if (!isBlockingDiagnostic(d)) continue;
		const route = resolveDiagnosticRoute(d, { docs, isMock: false });
		if (route && route.kind !== 'personal') {
			continue;
		}
		if (route?.kind === 'personal' && !route.isFallback && route.personalStep !== step.index) {
			continue;
		}
		const ids = d.ids ?? [];
		const matches = ids.some((id) => {
			if (facts.has(id)) return true;
			if (step.id === 'family' && (id.startsWith('us.person.') || id.startsWith('id.dependent.'))) {
				return true;
			}
			if (step.id === 'health' && isHealthCoverageFact(id)) return true;
			return false;
		});
		if (!matches) continue;
		if (isUpcomingRequiredDiagnostic(d) && !ids.some((id) => answeredFacts.has(id))) {
			continue;
		}
		const dk = diagnosticDedupKey(d);
		if (seen.has(dk)) continue;
		seen.add(dk);
		items.push({
			key: `personal:${step.index}:${dk}`,
			diagnostic: d,
			message: sanitizeDiagnosticMessage(d.message, docs),
			location,
			actionLabel,
			topicId: null,
			personalStep: step.index
		});
	}
	return items;
}

/** Actionable warnings across all 5 Personal & Family steps (for the Personal stage roll-up). */
export function personalStageAttentionItems(params: {
	currentStepIndex?: number;
	federal: InterviewPage;
	statePages: Record<string, InterviewPage>;
	diagnostics: readonly Diagnostic[];
	docs?: readonly TaxDocument[];
	jurisdictions?: readonly { id: string; label: string }[];
}): AttentionItem[] {
	const items: AttentionItem[] = [];
	const seen = new Set<string>();
	for (const step of PERSONAL_STEPS) {
		for (const item of personalStepAttentionItems({
			...params,
			stepIndex: step.index
		})) {
			const dk = diagnosticDedupKey(item.diagnostic);
			if (seen.has(dk)) continue;
			seen.add(dk);
			items.push(item);
		}
	}
	return items;
}

function hasDocumentBlockingDiagnostic(
	category: 'income' | 'deductions',
	docs: readonly TaxDocument[],
	diagnostics: readonly Diagnostic[]
): boolean {
	return stageDocumentIssues(category, docs, diagnostics).length > 0;
}

export function documentSectionStatus(
	category: 'income' | 'deductions',
	docCount: number,
	blocking: Set<string>,
	completedSections: Record<string, boolean>,
	docs: readonly TaxDocument[] = [],
	diagnostics: readonly Diagnostic[] = []
): ProgressStatus {
	const isExplicitDone = Boolean(completedSections[`docs:${category}`]);
	const hasDocBlocking =
		diagnostics.length > 0
			? hasDocumentBlockingDiagnostic(category, docs, diagnostics)
			: Array.from(blocking).some((id) => {
					const parsed = parseDocumentFactId(id);
					return Boolean(parsed && documentCategory(parsed.kind) === category);
				});
	if (docCount > 0 && hasDocBlocking) {
		return 'attention';
	}
	if (isExplicitDone) {
		return 'done';
	}
	if (docCount > 0) {
		return 'started';
	}
	return 'todo';
}

const STATE_RESIDENCY_FACT_RE = /^(?!us\.)[a-z]{2}\.residency(?:\.status)?$/;

export function isStateResidencyFact(fact: string): boolean {
	return STATE_RESIDENCY_FACT_RE.test(fact);
}

function stateSectionStatus(
	page: InterviewPage,
	diagnostics: readonly Diagnostic[],
	taxYear: number,
	docs: readonly TaxDocument[],
	opts: { extraActivity?: boolean } = {}
): ProgressStatus {
	const questions = filterComputableProgressQuestions(page.questions);
	const answered = questions.filter(isQuestionAnswered).length;
	const stateBuckets = topicsForStage('state', page.questions, page.groups, taxYear);
	const stateIssues = stageAttentionItems({
		stage: 'state',
		page,
		buckets: stateBuckets,
		diagnostics,
		docs
	});
	if (stateIssues.length > 0) return 'attention';
	if (answered === 0 && !opts.extraActivity) return 'todo';
	const allStateFacts = new Set(page.questions.map((q) => q.fact));
	const answeredFacts = new Set(page.questions.filter(isQuestionAnswered).map((q) => q.fact));
	let hasUpcomingMissing = false;
	for (const d of diagnostics) {
		if (!isBlockingDiagnostic(d)) continue;
		const ids = d.ids ?? [];
		if (!ids.some((id) => allStateFacts.has(id))) continue;
		if (isUpcomingRequiredDiagnostic(d) && !ids.some((id) => answeredFacts.has(id))) {
			hasUpcomingMissing = true;
		}
	}
	if (
		hasUpcomingMissing ||
		questions.some((q) => (q.required || isStateResidencyFact(q.fact)) && !isQuestionAnswered(q))
	) {
		return 'started';
	}
	return 'done';
}

export function computeReturnProgress(input: ProgressInput): ReturnProgress {
	const blocking = blockingFacts(input.diagnostics);
	const docs = input.documents ?? [];
	const completed = input.completedSections ?? {};
	const skippedTopics = input.skippedTopics ?? {};
	const documents = countDocuments(input.documentKinds);
	const documentStatuses = {
		income: documentSectionStatus(
			'income',
			documents.income,
			blocking,
			completed,
			docs,
			input.diagnostics
		),
		deductions: documentSectionStatus(
			'deductions',
			documents.deductions,
			blocking,
			completed,
			docs,
			input.diagnostics
		)
	};
	const personalSteps: ProgressStatus[] = PERSONAL_STEPS.map(() => 'todo');
	const fallbackStageStatus = (
		stage: 'income' | 'deductions' | 'other',
		docCount: number
	): ProgressStatus => {
		const isExplicitDone = Boolean(completed[`stage:${stage}`]);
		if (
			stage !== 'other' &&
			docCount > 0 &&
			hasDocumentBlockingDiagnostic(stage, docs, input.diagnostics)
		) {
			return 'attention';
		}
		if (isExplicitDone) return 'done';
		if (docCount > 0) return 'started';
		return 'todo';
	};
	const stages: ReturnProgress['stages'] = {
		personal: 'todo',
		income: fallbackStageStatus('income', documents.income),
		deductions: fallbackStageStatus('deductions', documents.deductions),
		other: fallbackStageStatus('other', 0)
	};
	const states: Record<string, ProgressStatus> = {};

	const federal = input.federal;
	if (federal) {
		const fsValue = federal.questions.find((q) => q.fact === 'us.filing_status')?.value;
		const filingStatus = typeof fsValue === 'string' ? fsValue : null;
		for (const step of PERSONAL_STEPS) {
			const stepIssues = personalStepAttentionItems({
				stepIndex: step.index,
				federal,
				statePages: input.statePages,
				diagnostics: input.diagnostics,
				docs
			});
			if (step.id === 'health') {
				const { hsa, state } = healthStepQuestions(federal, input.statePages);
				const owners = hsaOwnersFor(federal).filter((owner) => hsa[owner].length > 0);
				if (state.length === 0 && owners.length === 0 && stepIssues.length === 0) {
					personalSteps[step.index] = 'todo';
					continue;
				}
				let answered = state.filter(isQuestionAnswered).length;
				let missing = state.some((q) => !isQuestionAnswered(q));
				for (const owner of owners) {
					const months = hsa[owner];
					const done = months.filter(isQuestionAnswered).length;
					if (done > 0) answered += 1;
					if (done < months.length) missing = true;
				}
				if (stepIssues.length > 0) {
					personalSteps[step.index] = 'attention';
				} else if (answered === 0) {
					personalSteps[step.index] = 'todo';
				} else {
					personalSteps[step.index] = missing ? 'started' : 'done';
				}
				continue;
			}
			if (step.id === 'family') {
				const persons = federal.groups.filter((g) => g.kind === 'us.person');
				const count = persons.reduce((n, g) => n + g.count, 0);
				const instanceQuestions = persons.flatMap((g) =>
					g.instances.flatMap((inst) => inst.questions)
				);
				if (stepIssues.length > 0) {
					personalSteps[step.index] = 'attention';
				} else if (count > 0) {
					personalSteps[step.index] = statusFor(instanceQuestions, new Set(), {
						extraActivity: true
					});
				} else {
					// Having no dependents is a valid answer once the household moves on.
					personalSteps[step.index] = filingStatus ? 'done' : 'todo';
				}
				continue;
			}
			const { primaryQuestions } = partitionPersonalStepQuestions(
				federal.questions,
				step.id,
				filingStatus
			);
			if (stepIssues.length > 0) {
				personalSteps[step.index] = 'attention';
			} else {
				personalSteps[step.index] = statusFor(primaryQuestions, new Set());
			}
		}
		stages.personal = rollUp(personalSteps);

		for (const stage of ['income', 'deductions', 'other'] as const) {
			const buckets = topicsForStage(stage, federal.questions, federal.groups, input.taxYear);
			const active = buckets.filter((b) => b.hasActivity);
			const docCount =
				stage === 'income' ? documents.income : stage === 'deductions' ? documents.deductions : 0;
			const isExplicitDone = Boolean(completed[`stage:${stage}`]);
			const hasSkipped = buckets.some((b) =>
				Boolean(skippedTopics[topicSkipKey('federal', b.meta.id)])
			);
			const stageIssues = stageAttentionItems({
				stage,
				page: federal,
				buckets,
				diagnostics: input.diagnostics,
				docs,
				docCount
			});
			if (stageIssues.length > 0) {
				stages[stage] = 'attention';
			} else if (active.length === 0 && docCount === 0 && !hasSkipped && !isExplicitDone) {
				stages[stage] = 'todo';
			} else if (isExplicitDone) {
				stages[stage] = 'done';
			} else {
				stages[stage] = 'started';
			}
		}
	}

	for (const [section, page] of Object.entries(input.statePages)) {
		const hasStateSkipped = Object.keys(skippedTopics).some(
			(k) => skippedTopics[k] && k.startsWith(`${section}:`)
		);
		states[section] = stateSectionStatus(page, input.diagnostics, input.taxYear, docs, {
			extraActivity: hasStateSkipped
		});
	}

	return { personalSteps, stages, states, documents, documentStatuses };
}

export function progressLabel(status: ProgressStatus): string {
	switch (status) {
		case 'done':
			return 'Completed';
		case 'started':
			return 'In progress';
		case 'attention':
			return 'Needs attention';
		default:
			return 'Not started';
	}
}
