export type Form1099BEntryMode = 'individual' | 'summary';

export interface Form1099BLine {
	entry_mode: Form1099BEntryMode;
	box1a_description: string;
	box1b_date_acquired: string;
	box1c_date_sold: string;
	box1d_proceeds: string;
	box1e_basis: string;
	correct_basis: string;
	box1f_market_discount: string;
	box1g_wash_sale: string;
	box2_term: string;
	box4_withholding: string;
	box5_noncovered: string;
	box12_basis_reported: string;
	records_complete?: string;
	wash_sale_reviewed?: string;
	adjustment_codes?: string;
	correct_term?: string;
	selling_expenses?: string;
	'3.collectibles'?: string;
	'16'?: string;
}

export interface Form1099BReportingAnalysis {
	effectiveEntryMode: Form1099BEntryMode;
	isCovered: boolean;
	hasAdjustment: boolean;
	isDirect: boolean;
	hasActivity: boolean;
	missing1a: boolean;
	missing1b: boolean;
	missing1c: boolean;
	hasVariousDate: boolean;
	missingDetailFields: boolean;
	isSummarized: boolean;
	requiresAttachmentWarning: boolean;
}

export interface Form1099BDocumentSummary {
	isMultiLine: boolean;
	lineCount: number;
	lines: Form1099BLine[];
	analyses: Form1099BReportingAnalysis[];
	totalProceedsCents: bigint;
	totalBasisCents: bigint;
	totalWashSaleCents: bigint;
	totalWithholdingCents: bigint;
	hasMissingBasis: boolean;
	hasMissingProceeds: boolean;
	hasNoncoveredOrMissingBasisLine: boolean;
	hasAnyNonDirectLine: boolean;
	requiresAttachmentWarning: boolean;
	summarizedCount: number;
	missingBasisLineIndices: number[];
	missingProceedsLineIndices: number[];
}

const LINE_KEY_RE = /^lines\.(\d+)\.(.+)$/;

function moneyStrToCents(raw: string | undefined): bigint {
	if (!raw) return 0n;
	const cleaned = raw.trim().replace(/[$,\s]/g, '');
	if (!cleaned) return 0n;
	const neg = cleaned.startsWith('-');
	const abs = neg ? cleaned.slice(1) : cleaned;
	const parts = abs.split('.');
	if (parts.length > 2 || !/^\d*$/.test(parts[0]) || (parts[1] && !/^\d+$/.test(parts[1]))) {
		return 0n;
	}
	const dollars = BigInt(parts[0] || '0');
	const frac = (parts[1] ?? '').padEnd(2, '0').slice(0, 2);
	const cents = dollars * 100n + BigInt(frac || '0');
	return neg ? -cents : cents;
}

function isNonZeroMoney(raw: string | undefined): boolean {
	if (!raw) return false;
	const cleaned = raw.trim().replace(/[$,\s]/g, '');
	if (!cleaned) return false;
	const parsed = Number(cleaned);
	return Number.isFinite(parsed) && Math.abs(parsed) > 0.0001;
}

export function isMultiLine1099B(data: Record<string, string | undefined>): boolean {
	return Object.keys(data).some((k) => LINE_KEY_RE.test(k));
}

export function count1099BLots(data: Record<string, string | undefined> | undefined): number {
	if (!data) return 1;
	const indices = new Set<number>();
	for (const k of Object.keys(data)) {
		const m = LINE_KEY_RE.exec(k);
		if (m) indices.add(Number.parseInt(m[1], 10));
	}
	return indices.size === 0 ? 1 : indices.size;
}

function normalizeRawLineMap(raw: Record<string, string | undefined>): Form1099BLine {
	const rawMode = (raw.entry_mode ?? '').trim().toLowerCase();
	const entry_mode: Form1099BEntryMode = rawMode === 'summary' ? 'summary' : 'individual';
	const line: Form1099BLine = {
		entry_mode,
		box1a_description: (raw.box1a_description ?? raw['1a'] ?? '').trim(),
		box1b_date_acquired: normalize1099BDateInput(raw.box1b_date_acquired ?? raw['1b'] ?? ''),
		box1c_date_sold: normalize1099BDateInput(raw.box1c_date_sold ?? raw['1c'] ?? ''),
		box1d_proceeds: (raw.box1d_proceeds ?? raw['1d'] ?? raw.box1d ?? '').trim(),
		box1e_basis: (raw.box1e_basis ?? raw['1e'] ?? raw.box1e ?? '').trim(),
		correct_basis: (raw.correct_basis ?? '').trim(),
		box1f_market_discount: (raw.box1f_market_discount ?? raw['1f'] ?? raw.box1f ?? '').trim(),
		box1g_wash_sale: (raw.box1g_wash_sale ?? raw['1g'] ?? raw.box1g ?? '').trim(),
		box2_term: (raw.box2_term ?? raw['2'] ?? raw.box2 ?? '').trim().toLowerCase(),
		box4_withholding: (raw.box4_withholding ?? raw['4'] ?? raw.box4 ?? '').trim(),
		box5_noncovered: (raw.box5_noncovered ?? raw['5'] ?? raw.box5 ?? '').trim().toLowerCase(),
		box12_basis_reported: (raw.box12_basis_reported ?? raw['12'] ?? raw.box12 ?? '').trim().toLowerCase()
	};
	if (raw.records_complete) line.records_complete = raw.records_complete;
	if (raw.wash_sale_reviewed) line.wash_sale_reviewed = raw.wash_sale_reviewed;
	if (raw.adjustment_codes) line.adjustment_codes = raw.adjustment_codes;
	if (raw.correct_term) line.correct_term = raw.correct_term;
	if (raw.selling_expenses) line.selling_expenses = raw.selling_expenses;
	if (raw['3.collectibles'] ?? raw['box3.collectibles']) {
		line['3.collectibles'] = (raw['3.collectibles'] ?? raw['box3.collectibles'] ?? '').trim().toLowerCase();
	}
	if (raw['16']) line['16'] = raw['16'];
	return line;
}

/**
 * Extracts normalized transaction lines from either a flat single-line Form 1099-B
 * or a multi-line Form 1099-B (`lines.<idx>.*`) in ascending index order.
 */
export function extract1099BLines(data: Record<string, string | undefined>): Form1099BLine[] {
	const grouped = new Map<number, Record<string, string | undefined>>();
	for (const [k, v] of Object.entries(data)) {
		const m = LINE_KEY_RE.exec(k);
		if (!m || v === undefined) continue;
		const idx = Number.parseInt(m[1], 10);
		let bucket = grouped.get(idx);
		if (!bucket) {
			bucket = {};
			grouped.set(idx, bucket);
		}
		bucket[m[2]] = v;
	}
	if (grouped.size === 0) {
		return [normalizeRawLineMap(data)];
	}
	const sorted = [...grouped.entries()].sort((a, b) => a[0] - b[0]);
	return sorted.map(([, map]) => {
		const merged: Record<string, string | undefined> = { ...map };
		if (!merged.records_complete && data.records_complete) {
			merged.records_complete = data.records_complete;
		}
		if (!merged.wash_sale_reviewed && data.wash_sale_reviewed) {
			merged.wash_sale_reviewed = data.wash_sale_reviewed;
		}
		return normalizeRawLineMap(merged);
	});
}

function writeLineToRecord(
	out: Record<string, string>,
	line: Form1099BLine,
	prefix: string,
	useRawBoxKeys: boolean
): void {
	const put = (normKey: string, rawKey: string, val: string | undefined) => {
		const clean = (val ?? '').trim();
		if (!clean) return;
		out[`${prefix}${useRawBoxKeys ? rawKey : normKey}`] = clean;
	};
	put('entry_mode', 'entry_mode', line.entry_mode);
	put('box1a_description', '1a', line.box1a_description);
	put('box1b_date_acquired', '1b', normalize1099BDateInput(line.box1b_date_acquired));
	put('box1c_date_sold', '1c', normalize1099BDateInput(line.box1c_date_sold));
	put('box1d_proceeds', '1d', line.box1d_proceeds);
	put('box1e_basis', '1e', line.box1e_basis);
	put('correct_basis', 'correct_basis', line.correct_basis);
	put('box1f_market_discount', '1f', line.box1f_market_discount);
	put('box1g_wash_sale', '1g', line.box1g_wash_sale);
	put('box2_term', '2', line.box2_term);
	put('box4_withholding', '4', line.box4_withholding);
	if (line.box5_noncovered === 'true') {
		put('box5_noncovered', '5', 'true');
	} else if (line.box5_noncovered === 'false') {
		put('box5_noncovered', '5', 'false');
	}
	if (line.box12_basis_reported === 'true') {
		put('box12_basis_reported', '12', 'true');
	} else if (line.box12_basis_reported === 'false') {
		put('box12_basis_reported', '12', 'false');
	}
	put('adjustment_codes', 'adjustment_codes', line.adjustment_codes);
	put('correct_term', 'correct_term', line.correct_term);
	put('selling_expenses', 'selling_expenses', line.selling_expenses);
	if (line['3.collectibles'] === 'true') {
		out[`${prefix}3.collectibles`] = 'true';
	}
	put('16', '16', line['16']);
}

/**
 * Serializes Form 1099-B lines plus statement metadata into a `TaxDocument.data` map.
 * Single-line statements stay flat for backward compatibility; 2+ lines use `lines.<idx>.*`.
 */
export function serialize1099BLinesToData(
	lines: readonly Form1099BLine[],
	statementMeta: {
		payer_name?: string;
		records_complete?: string;
		wash_sale_reviewed?: string;
	}
): Record<string, string> {
	const out: Record<string, string> = {};
	const payer = (statementMeta.payer_name ?? '').trim();
	if (payer) out.payer_name = payer;
	if (statementMeta.records_complete) out.records_complete = statementMeta.records_complete;
	if (statementMeta.wash_sale_reviewed) out.wash_sale_reviewed = statementMeta.wash_sale_reviewed;

	if (lines.length === 1) {
		writeLineToRecord(out, lines[0], '', false);
		return out;
	}
	for (let i = 0; i < lines.length; i += 1) {
		writeLineToRecord(out, lines[i], `lines.${i}.`, true);
	}
	return out;
}

export function format1099BCategoryBadge(line: Pick<Form1099BLine, 'box2_term' | 'box5_noncovered' | 'box12_basis_reported'>): string {
	const isLong = line.box2_term === 'long';
	const isCovered = line.box12_basis_reported === 'true' && line.box5_noncovered !== 'true';
	if (isLong) return isCovered ? 'Box D · LT Covered' : 'Box E · LT Noncovered';
	if (line.box2_term === 'short') return isCovered ? 'Box A · ST Covered' : 'Box B · ST Noncovered';
	return isCovered ? 'Covered' : 'Noncovered';
}

export function summarize1099BDocument(
	data: Record<string, string | undefined>
): Form1099BDocumentSummary {
	const lines = extract1099BLines(data);
	const isMultiLine = isMultiLine1099B(data);
	const analyses = lines.map((line) => analyze1099BReporting(line as unknown as Record<string, string | undefined>));

	let totalProceedsCents = 0n;
	let totalBasisCents = 0n;
	let totalWashSaleCents = 0n;
	let totalWithholdingCents = 0n;
	const missingBasisLineIndices: number[] = [];
	const missingProceedsLineIndices: number[] = [];
	let hasNoncoveredOrMissingBasisLine = false;
	let hasAnyNonDirectLine = false;
	let summarizedCount = 0;

	lines.forEach((line, idx) => {
		const analysis = analyses[idx];
		totalProceedsCents += moneyStrToCents(line.box1d_proceeds);
		const basisRaw = line.correct_basis || line.box1e_basis;
		totalBasisCents += moneyStrToCents(basisRaw);
		totalWashSaleCents += moneyStrToCents(line.box1g_wash_sale);
		totalWithholdingCents += moneyStrToCents(line.box4_withholding);

		const hasProceeds = line.box1d_proceeds.trim() !== '';
		const hasBox1e = line.box1e_basis.trim() !== '';
		const hasCorrect = line.correct_basis.trim() !== '';
		const missingBasis = !hasBox1e && (analysis.isCovered || !hasCorrect);
		if (!hasProceeds) missingProceedsLineIndices.push(idx);
		if (missingBasis) missingBasisLineIndices.push(idx);
		if (!analysis.isCovered && (hasBox1e || hasCorrect || missingBasis)) {
			hasNoncoveredOrMissingBasisLine = true;
		}
		if (!analysis.isDirect) hasAnyNonDirectLine = true;
		if (analysis.requiresAttachmentWarning) summarizedCount += 1;
	});

	return {
		isMultiLine,
		lineCount: lines.length,
		lines,
		analyses,
		totalProceedsCents,
		totalBasisCents,
		totalWashSaleCents,
		totalWithholdingCents,
		hasMissingBasis: missingBasisLineIndices.length > 0,
		hasMissingProceeds: missingProceedsLineIndices.length > 0,
		hasNoncoveredOrMissingBasisLine,
		hasAnyNonDirectLine,
		requiresAttachmentWarning: summarizedCount > 0,
		summarizedCount,
		missingBasisLineIndices,
		missingProceedsLineIndices
	};
}

/**
 * Normalizes a Form 1099-B date field value: trims whitespace and normalizes
 * case-insensitive "various" to canonical "Various".
 */
export function normalize1099BDateInput(raw: string): string {
	const trimmed = raw.trim();
	if (/^various$/i.test(trimmed)) return 'Various';
	return trimmed;
}

function isVariousDate(raw: string): boolean {
	return /^various(?:\b|$)/i.test(raw.trim());
}

/**
 * Analyzes a Form 1099-B record (supporting either normalized `TaxDocument.data`
 * keys or raw staged `boxes` keys) to determine whether it goes directly to
 * Schedule D Lines 1a/8a or prints on Form 8949 — and whether IRS Form 8949
 * Exception 2 (Code M / "See Attached Statement") requires attaching the
 * broker's original transaction detail statement.
 *
 * Mirrors `crates/t4a-fed-2025/src/rules/capital.rs` direct-vs-Form-8949 rules.
 */
export function analyze1099BReporting(
	data: Record<string, string | undefined>
): Form1099BReportingAnalysis {
	const box1a = (data.box1a_description ?? data['1a'] ?? '').trim();
	const box1b = (data.box1b_date_acquired ?? data['1b'] ?? '').trim();
	const box1c = (data.box1c_date_sold ?? data['1c'] ?? '').trim();
	const box1d = data.box1d_proceeds ?? data['1d'] ?? data.box1d;
	const box1e = data.box1e_basis ?? data['1e'] ?? data.box1e;
	const box1f = data.box1f_market_discount ?? data['1f'] ?? data.box1f;
	const box1g = data.box1g_wash_sale ?? data['1g'] ?? data.box1g;
	const box5 = (data.box5_noncovered ?? data['5'] ?? data.box5 ?? '').trim().toLowerCase();
	const box12 = (data.box12_basis_reported ?? data['12'] ?? data.box12 ?? '').trim().toLowerCase();
	const correctBasis = (data.correct_basis ?? '').trim();
	const box3Collectibles = (data['3.collectibles'] ?? data['box3.collectibles'] ?? '')
		.trim()
		.toLowerCase();
	const adjustmentCodes = (data.adjustment_codes ?? '').trim();
	const correctTerm = (data.correct_term ?? '').trim();
	const sellingExpenses = data.selling_expenses;
	const rawEntryMode = (data.entry_mode ?? '').trim().toLowerCase();

	const isCovered = box12 === 'true' && box5 !== 'true';
	const hasAdjustment =
		correctBasis !== '' ||
		isNonZeroMoney(box1g) ||
		isNonZeroMoney(box1f) ||
		box3Collectibles === 'true' ||
		adjustmentCodes !== '' ||
		correctTerm !== '' ||
		isNonZeroMoney(sellingExpenses);

	const isDirect = isCovered && !hasAdjustment;
	const hasActivity =
		isNonZeroMoney(box1d) || isNonZeroMoney(box1e) || isNonZeroMoney(correctBasis);

	const effectiveEntryMode: Form1099BEntryMode =
		rawEntryMode === 'summary' ? 'summary' : 'individual';

	const missing1a = box1a === '';
	const missing1b = box1b === '';
	const missing1c = box1c === '';
	const hasVariousDate = isVariousDate(box1b) || isVariousDate(box1c);
	const missingDetailFields = missing1a || missing1b || missing1c || hasVariousDate;
	const isSummarized = effectiveEntryMode === 'summary' || missingDetailFields;
	const requiresAttachmentWarning = !isDirect && isSummarized;

	return {
		effectiveEntryMode,
		isCovered,
		hasAdjustment,
		isDirect,
		hasActivity,
		missing1a,
		missing1b,
		missing1c,
		hasVariousDate,
		missingDetailFields,
		isSummarized,
		requiresAttachmentWarning
	};
}
