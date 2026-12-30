import { toBoxes } from '../engine/tauri';
import type { StagedDocumentDraft, TaxDocument } from '../engine/types';
import { extract1099BLines } from './form1099b';

export type DuplicateConfidence = 'exact' | 'possible';

export interface DuplicateDocumentMatch {
	staged_index: number;
	existing_doc_id: string;
	existing_label: string;
	confidence: DuplicateConfidence;
	reason: string;
}

const ENTITY_SUFFIXES = new Set([
	'llc',
	'inc',
	'incorporated',
	'corp',
	'corporation',
	'co',
	'company',
	'ltd',
	'limited',
	'lp',
	'llp',
	'na',
	'plc'
]);

const PAYER_NOISE_WORDS = new Set([
	'the',
	...ENTITY_SUFFIXES,
	'brokerage',
	'securities',
	'services',
	'service',
	'financial',
	'investments',
	'investment',
	'wealth',
	'management',
	'clearing',
	'bank',
	'trust',
	'group',
	'holdings',
	'advisors',
	'advisory',
	'capital',
	'markets',
	'of',
	'and'
]);

const LINE_KEY_RE = /^lines\.(\d+)\.(.+)$/;

/**
 * Per-kind allowlist of monetary IRS box keys mirroring `classify_doc_box` in
 * `crates/t4a-agent/src/staged.rs`.
 */
const MONEY_BOX_KEYS_BY_KIND: Record<string, ReadonlySet<string>> = {
	w2: new Set([
		'1', '2', '3', '4', '5', '6', '7', '8', '10', '11',
		'12a.amount', '12b.amount', '12c.amount', '12d.amount',
		'14', '16', '17', '18', '19'
	]),
	'1099-int': new Set([
		'1', '2', '3', '4', '5', '6', '8', '9', '10', '11', '12', '13', '17',
		'foreign_tax.refundable_excess', 'foreign_tax.related_payment_tax'
	]),
	'1099-div': new Set([
		'1a', '1b', '2a', '2b', '2c', '2d', '2e', '2f', '3', '4', '5', '6', '7',
		'9', '10', '12', '13', '16',
		'foreign_tax.refundable_excess', 'foreign_tax.related_payment_tax'
	]),
	'1099-b': new Set(['1d', '1e', 'correct_basis', '1f', '1g', '4', '16']),
	'1099-nec': new Set(['1', '4', '5', '7']),
	'1099-misc': new Set([
		'1', '2', '3', '4', '5', '6', '8', '10', '12', '14', '15', '16', '18'
	]),
	'1099-r': new Set([
		'1', '2a', '3', '4', '5', '6', '8.amount', '8.percent',
		'9a', '9b', '10', '14', '16', '17', '19'
	]),
	'1099-g': new Set(['1', '2', '4', '5', '6', '7', '9', '11', 'interest']),
	'ssa-1099': new Set(['3', '4', '5', '6']),
	'1098': new Set(['1', '2', '4', '5', '6']),
	'1098-e': new Set(['1']),
	'1098-t': new Set(['1', '4', '5', '6']),
	'1099-sa': new Set(['1', '2', '4', 'qualified_medical_expenses']),
	'5498-sa': new Set(['1', '2', '3', '4', '5']),
	'1099-k': new Set([
		'1a', '1b', '1c', '1d', '4',
		'5a', '5b', '5c', '5d', '5e', '5f', '5g', '5h', '5i', '5j', '5k', '5l', '8'
	]),
	w2g: new Set(['1', '4', '15'])
};

const W2_INDEXED_AMOUNT_RE = /^(?:12|14)\.\d+\.amount$/;

function isMoneyBoxKey(kind: string, key: string): boolean {
	if (kind === 'w2' && W2_INDEXED_AMOUNT_RE.test(key)) return true;
	return MONEY_BOX_KEYS_BY_KIND[kind]?.has(key) ?? false;
}

function normalizeBoxMap(boxes: Record<string, string | undefined>): Record<string, string> {
	const cleaned: Record<string, string> = {};
	for (const [k, v] of Object.entries(boxes)) {
		if (typeof v === 'string' && v.trim() !== '') {
			cleaned[k] = v;
		}
	}
	return toBoxes(cleaned);
}

function normalizeText(raw: string): string {
	return raw
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, ' ')
		.trim()
		.replace(/\s+/g, ' ');
}

function stripEntitySuffixes(raw: string): string {
	const tokens = normalizeText(raw).split(' ').filter(Boolean);
	while (tokens.length > 1 && ENTITY_SUFFIXES.has(tokens[tokens.length - 1])) {
		tokens.pop();
	}
	return tokens.join(' ');
}

function coreTokens(raw: string): Set<string> {
	const all = new Set(normalizeText(raw).split(' ').filter(Boolean));
	const core = new Set([...all].filter((t) => !PAYER_NOISE_WORDS.has(t)));
	return core.size > 0 ? core : all;
}

export function payersMatch(a: string, b: string): boolean {
	const na = normalizeText(a);
	const nb = normalizeText(b);
	if (!na || !nb) return false;
	if (na === nb || stripEntitySuffixes(na) === stripEntitySuffixes(nb)) return true;
	const ca = coreTokens(na);
	const cb = coreTokens(nb);
	if (ca.size === 0 || cb.size === 0) return false;
	const aSubB = [...ca].every((t) => cb.has(t));
	const bSubA = [...cb].every((t) => ca.has(t));
	return aSubB || bSubA;
}

function parseMoneyCents(raw: string | undefined): number | null {
	if (!raw) return null;
	const cleaned = raw.trim().replace(/[$,\s]/g, '');
	if (!cleaned || !/^-?\d+(?:\.\d{1,2})?$/.test(cleaned)) return null;
	const parsed = Math.round(Number(cleaned) * 100);
	return Number.isFinite(parsed) ? parsed : null;
}

function extractMoneySignature(kind: string, boxes: Record<string, string | undefined>): Map<string, number> {
	const raw = normalizeBoxMap(boxes);
	const sig = new Map<string, number>();
	for (const [key, rawVal] of Object.entries(raw)) {
		if (!isMoneyBoxKey(kind, key)) continue;
		const cents = parseMoneyCents(rawVal);
		if (cents !== null && cents !== 0) {
			sig.set(key, cents);
		}
	}
	return sig;
}

function mapsEqual(a: Map<string, number>, b: Map<string, number>): boolean {
	if (a.size !== b.size) return false;
	for (const [k, v] of a.entries()) {
		if (b.get(k) !== v) return false;
	}
	return true;
}

function lotFingerprint(line: ReturnType<typeof extract1099BLines>[number]): string | null {
	const amounts: Array<[string, number]> = [];
	const pairs: Array<[string, string]> = [
		['1d', line.box1d_proceeds],
		['1e', line.box1e_basis],
		['correct_basis', line.correct_basis],
		['1f', line.box1f_market_discount],
		['1g', line.box1g_wash_sale],
		['4', line.box4_withholding],
		['16', line['16'] ?? '']
	];
	for (const [k, raw] of pairs) {
		const cents = parseMoneyCents(raw);
		if (cents !== null && cents !== 0) amounts.push([k, cents]);
	}
	if (amounts.length === 0) return null;
	return JSON.stringify({
		a: normalizeText(line.box1a_description),
		b: normalizeText(line.box1b_date_acquired),
		c: normalizeText(line.box1c_date_sold),
		m: amounts,
		t: normalizeText(line.box2_term),
		nc: line.box5_noncovered === 'true',
		cv: line.box12_basis_reported === 'true'
	});
}

function extractStaged1099BLotMaps(boxes: Record<string, string>): Array<Record<string, string>> {
	const grouped = new Map<number, Record<string, string>>();
	for (const [k, v] of Object.entries(boxes)) {
		const m = LINE_KEY_RE.exec(k);
		if (!m) continue;
		const idx = Number.parseInt(m[1], 10);
		let bucket = grouped.get(idx);
		if (!bucket) {
			bucket = {};
			grouped.set(idx, bucket);
		}
		bucket[m[2]] = v;
	}
	if (grouped.size === 0) return [{ ...boxes }];
	const inheritedKeys = ['payer', 'records_complete', 'wash_sale_reviewed'];
	return [...grouped.entries()]
		.sort((a, b) => a[0] - b[0])
		.map(([, lot]) => {
			const merged = { ...lot };
			for (const k of inheritedKeys) {
				if (!(k in merged) && k in boxes) merged[k] = boxes[k];
			}
			return merged;
		});
}

/**
 * Coalesces multiple staged Form 1099-B entries sharing `(owner, normalized_payer)` into
 * a single multi-line `1099-b` entry (`lines.<idx>.*`). Single-line entries and blank-payer
 * entries remain untouched.
 */
export function coalesceStaged1099BDocuments(
	docs: readonly StagedDocumentDraft[]
): StagedDocumentDraft[] {
	const result: StagedDocumentDraft[] = [];
	const groupPos = new Map<string, number>();

	for (const doc of docs) {
		if (doc.kind.trim().toLowerCase() !== '1099-b') {
			result.push(structuredClone(doc));
			continue;
		}
		const ownerKey = doc.owner.trim().toLowerCase();
		const payerRaw = doc.boxes.payer ?? doc.boxes.payer_name ?? '';
		const payerKey = stripEntitySuffixes(payerRaw);
		if (!payerKey) {
			result.push(structuredClone(doc));
			continue;
		}
		const gkey = `${ownerKey}::${payerKey}`;
		const existingIdx = groupPos.get(gkey);
		if (existingIdx === undefined) {
			groupPos.set(gkey, result.length);
			result.push(structuredClone(doc));
			continue;
		}

		const target = result[existingIdx];
		const existingLots = extractStaged1099BLotMaps(target.boxes);
		const incomingLots = extractStaged1099BLotMaps(doc.boxes);
		const allLots = [...existingLots, ...incomingLots];
		const rebuilt: Record<string, string> = {};
		const stmtPayer = target.boxes.payer ?? target.boxes.payer_name ?? payerRaw;
		if (stmtPayer) rebuilt.payer = stmtPayer;
		for (const stmtKey of ['records_complete', 'wash_sale_reviewed']) {
			if (target.boxes[stmtKey]) rebuilt[stmtKey] = target.boxes[stmtKey];
		}
		allLots.forEach((lot, idx) => {
			for (const [k, v] of Object.entries(lot)) {
				if (k === 'payer' || k === 'payer_name') continue;
				if ((k === 'records_complete' || k === 'wash_sale_reviewed') && rebuilt[k] === v) {
					continue;
				}
				rebuilt[`lines.${idx}.${k}`] = v;
			}
		});
		target.boxes = rebuilt;
		for (const note of doc.confidence_notes ?? []) {
			if (!target.confidence_notes.includes(note)) {
				target.confidence_notes.push(note);
			}
		}
	}

	return result;
}

function formatAmountPreview(sig: Map<string, number>): string {
	return [...sig.entries()]
		.sort((a, b) => a[0].localeCompare(b[0]))
		.slice(0, 3)
		.map(([k, cents]) => `${k}: $${(cents / 100).toFixed(2)}`)
		.join(', ');
}

function formatDocLabel(kind: string, data: Record<string, string | undefined>): string {
	const upper = kind.toUpperCase();
	const raw = normalizeBoxMap(data);
	const payer = (raw.payer ?? raw.c ?? '').trim();
	return payer ? `${upper} (${payer})` : upper;
}

/**
 * Detects exact and possible duplicates among candidate staged documents (or local PDF
 * scan candidates) compared against existing return documents and earlier entries in the
 * same batch.
 */
export function detectDuplicateStagedDocuments(
	stagedDocs: ReadonlyArray<{ kind: string; owner: string; boxes: Record<string, string> }>,
	existingDocs: readonly TaxDocument[]
): DuplicateDocumentMatch[] {
	const matches: DuplicateDocumentMatch[] = [];

	for (let stagedIdx = 0; stagedIdx < stagedDocs.length; stagedIdx += 1) {
		const staged = stagedDocs[stagedIdx];
		const kind = staged.kind.trim().toLowerCase();
		const owner = staged.owner.trim().toLowerCase();
		const stagedBoxes = normalizeBoxMap(staged.boxes);
		const stagedPayer = (stagedBoxes.payer ?? stagedBoxes.c ?? '').trim();
		const stagedLabel = formatDocLabel(kind, stagedBoxes);

		const stagedLots =
			kind === '1099-b'
				? extract1099BLines(stagedBoxes).map(lotFingerprint).filter((x): x is string => x !== null).sort()
				: [];
		const stagedSig = kind === '1099-b' ? new Map<string, number>() : extractMoneySignature(kind, stagedBoxes);

		if ((kind === '1099-b' && stagedLots.length === 0) || (kind !== '1099-b' && stagedSig.size === 0)) {
			continue;
		}

		let best: DuplicateDocumentMatch | null = null;
		for (const existing of existingDocs) {
			if (
				existing.kind.trim().toLowerCase() !== kind ||
				(existing.owner ?? 'taxpayer').trim().toLowerCase() !== owner
			) {
				continue;
			}
			const existingBoxes = normalizeBoxMap(existing.data);
			const existingPayer = (existingBoxes.payer ?? existingBoxes.c ?? '').trim();
			const existingLabel = formatDocLabel(kind, existingBoxes);
			const payerOverlap = Boolean(stagedPayer && existingPayer && payersMatch(stagedPayer, existingPayer));
			const payerMissing = !stagedPayer || !existingPayer;
			const payerDistinct = !payerOverlap && !payerMissing;

			let amountsMatch: boolean;
			let summaryText: string;
			if (kind === '1099-b') {
				const existingLots = extract1099BLines(existingBoxes)
					.map(lotFingerprint)
					.filter((x): x is string => x !== null)
					.sort();
				if (existingLots.length === 0) continue;
				amountsMatch = stagedLots.every((l) => existingLots.includes(l));
				summaryText = `${stagedLots.length} transaction(s)`;
			} else {
				const existingSig = extractMoneySignature(kind, existingBoxes);
				if (existingSig.size === 0) continue;
				amountsMatch = mapsEqual(stagedSig, existingSig);
				summaryText = formatAmountPreview(stagedSig);
			}

			let candidate: DuplicateDocumentMatch | null = null;
			if (amountsMatch && (payerOverlap || payerMissing)) {
				candidate = {
					staged_index: stagedIdx,
					existing_doc_id: existing.id,
					existing_label: existingLabel,
					confidence: 'exact',
					reason: `Duplicate of existing ${existingLabel} — same owner and amounts (${summaryText}).`
				};
			} else if (amountsMatch && payerDistinct) {
				candidate = {
					staged_index: stagedIdx,
					existing_doc_id: existing.id,
					existing_label: existingLabel,
					confidence: 'possible',
					reason: `Possible duplicate of existing ${existingLabel} — different payer name, but matching amounts (${summaryText}).`
				};
			} else if (!amountsMatch && payerOverlap) {
				candidate = {
					staged_index: stagedIdx,
					existing_doc_id: existing.id,
					existing_label: existingLabel,
					confidence: 'possible',
					reason: `Possible duplicate of existing ${existingLabel} — same payer and owner, but different amounts (may be a corrected form).`
				};
			}

			if (candidate && (!best || (best.confidence === 'possible' && candidate.confidence === 'exact'))) {
				best = candidate;
			}
		}

		if (!best && kind !== '1099-b') {
			for (let prevIdx = 0; prevIdx < stagedIdx; prevIdx += 1) {
				const prev = stagedDocs[prevIdx];
				if (prev.kind.trim().toLowerCase() !== kind || prev.owner.trim().toLowerCase() !== owner) {
					continue;
				}
				const prevBoxes = normalizeBoxMap(prev.boxes);
				const prevPayer = (prevBoxes.payer ?? prevBoxes.c ?? '').trim();
				const payerOk = !prevPayer || !stagedPayer || payersMatch(prevPayer, stagedPayer);
				if (payerOk && mapsEqual(extractMoneySignature(kind, prevBoxes), stagedSig)) {
					best = {
						staged_index: stagedIdx,
						existing_doc_id: `staged:${prevIdx}`,
						existing_label: `earlier draft ${stagedLabel}`,
						confidence: 'exact',
						reason: `Duplicate of earlier draft entry (${stagedLabel}) in this import batch.`
					};
					break;
				}
			}
		}

		if (best) matches.push(best);
	}

	return matches;
}
