import { summarize1099BDocument } from '../util/form1099b';
import { centsToMoney, formatMoney, moneyToCents } from '../util/money';
import type { TopicBucket } from './guided';
import type { Question, TaxDocument } from './types';

export interface DocCardAmountSummary {
	count: number;
	cents: bigint;
	prefix: string | null;
	formatted: string | null;
}

export interface TopicCardAmountSummary {
	prefix: string | null;
	formatted: string;
	cents: bigint;
	tone: 'positive' | 'negative' | 'neutral';
}

export const TOPIC_EXPLAIN_IDS_BY_STAGE: Record<'income' | 'deductions' | 'other', readonly string[]> = {
	income: [
		'us.sch1.l3',
		'us.sch1.l5',
		'us.f1040.l7a',
		'us.f1040.l4b',
		'us.f1040.l5b',
		'us.f1040.l6b',
		'us.sch1.l1',
		'us.sch1.l7',
		'us.sch1.l8b',
		'us.sch1.l8z'
	],
	deductions: [
		'us.f1040.l19',
		'us.f1040.l27a',
		'us.f1040.l28',
		'us.f1040.l29',
		'us.sch3.l2',
		'us.sch3.l3',
		'us.sch3.l4',
		'us.sch1.l11',
		'us.sch1.l13',
		'us.sch1.l20',
		'us.scha.l1',
		'us.scha.l4',
		'us.scha.l7',
		'us.scha.l10',
		'us.scha.l14',
		'us.f1040.l13b'
	],
	other: ['us.f1040.l26', 'us.sch3.l1', 'us.sch3.l10']
};

export function signedMoneyToCents(raw: string | null | undefined): bigint {
	if (!raw) return 0n;
	const trimmed = raw.trim();
	if (!trimmed) return 0n;
	const isNeg = trimmed.startsWith('-');
	const unsigned = trimmed.replace(/^[+-]/, '').trim();
	if (!unsigned) return 0n;
	const cents = moneyToCents(unsigned);
	return isNeg ? -cents : cents;
}

function formatSignedCents(cents: bigint): string {
	const abs = cents < 0n ? -cents : cents;
	const money = formatMoney(centsToMoney(abs));
	return cents < 0n ? `-${money}` : money;
}

function sumDocField(docs: readonly TaxDocument[], field: string): bigint {
	let sum = 0n;
	for (const doc of docs) {
		sum += signedMoneyToCents(doc.data[field]);
	}
	return sum;
}

function sumDocFieldsByKind(
	docs: readonly TaxDocument[],
	kind: string,
	fields: readonly string[]
): bigint {
	const target = kind.toLowerCase();
	let sum = 0n;
	for (const doc of docs) {
		if (doc.kind.toLowerCase() !== target) continue;
		for (const field of fields) {
			sum += signedMoneyToCents(doc.data[field]);
		}
	}
	return sum;
}

function sumBucketMoneyQuestions(
	bucket: TopicBucket,
	predicate?: (q: Question) => boolean
): bigint {
	let sum = 0n;
	for (const q of bucket.questions) {
		if (q.kind !== 'money') continue;
		if (predicate && !predicate(q)) continue;
		if (typeof q.value === 'string') {
			sum += signedMoneyToCents(q.value);
		}
	}
	return sum;
}

function sumGroupMoneyQuestions(
	bucket: TopicBucket,
	groupKind: string,
	suffix: string
): bigint {
	let sum = 0n;
	for (const group of bucket.groups) {
		if (group.kind !== groupKind) continue;
		for (const inst of group.instances) {
			for (const q of inst.questions) {
				if (q.kind !== 'money') continue;
				if (!q.fact.endsWith(suffix)) continue;
				if (typeof q.value === 'string') {
					sum += signedMoneyToCents(q.value);
				}
			}
		}
	}
	return sum;
}

function lineCents(lineValues: Record<string, string>, id: string): bigint {
	return signedMoneyToCents(lineValues[id]);
}

function makeSummary(
	cents: bigint,
	prefix: string | null,
	tone: 'positive' | 'negative' | 'neutral'
): TopicCardAmountSummary {
	return {
		prefix,
		formatted: formatSignedCents(cents),
		cents,
		tone
	};
}

/**
 * Computes the count and exact BigInt-cent total for a Wages & Income document card.
 * Box rules match `DocumentsView.svelte#docSummaryLine`.
 */
export function computeIncomeDocCardSummary(
	kind: string,
	docs: readonly TaxDocument[]
): DocCardAmountSummary {
	const target = kind.toLowerCase();
	const matched =
		target === '1099-nec'
			? docs.filter((d) => {
					const k = d.kind.toLowerCase();
					return k === '1099-nec' || k === '1099-misc';
				})
			: docs.filter((d) => d.kind.toLowerCase() === target);

	if (matched.length === 0) {
		return { count: 0, cents: 0n, prefix: null, formatted: null };
	}

	let cents: bigint;
	let prefix: string | null = null;

	switch (target) {
		case 'w2':
			cents = sumDocField(matched, 'wages_tips');
			break;
		case '1099-int':
			cents =
				sumDocField(matched, 'box1_interest') +
				sumDocField(matched, 'box3_us_savings') +
				sumDocField(matched, 'box8_tax_exempt');
			break;
		case '1099-div': {
			const ord = sumDocField(matched, 'box1a_ordinary_dividends');
			cents =
				ord !== 0n
					? ord
					: sumDocField(matched, 'box2a_cap_gain_dist') +
						sumDocField(matched, 'box12_exempt_interest');
			break;
		}
		case '1099-r': {
			const gross = sumDocField(matched, 'box1_gross');
			if (gross !== 0n) {
				cents = gross;
				prefix = 'Gross';
			} else {
				cents = sumDocField(matched, 'box2a_taxable');
				if (cents !== 0n) prefix = 'Taxable';
			}
			break;
		}
		case 'ssa-1099': {
			const net = sumDocField(matched, 'box5_net_benefits');
			cents = net !== 0n ? net : sumDocField(matched, 'box3_benefits_paid');
			if (cents !== 0n) prefix = 'Benefits';
			break;
		}
		case '1099-g':
			cents =
				sumDocField(matched, 'box1_unemployment') +
				sumDocField(matched, 'box2_state_refund');
			break;
		case '1099-nec':
			cents =
				sumDocFieldsByKind(matched, '1099-nec', ['box1_compensation']) +
				sumDocFieldsByKind(matched, '1099-misc', [
					'box1_rents',
					'box2_royalties',
					'box3_other_income'
				]);
			break;
		case '1099-b':
			cents = matched.reduce((acc, doc) => acc + summarize1099BDocument(doc.data).totalProceedsCents, 0n);
			if (cents !== 0n) prefix = 'Proceeds';
			break;
		default:
			cents = 0n;
	}

	return {
		count: matched.length,
		cents,
		prefix,
		formatted: cents !== 0n ? formatSignedCents(cents) : null
	};
}

/**
 * Computes the recognized dollar amount (computed engine value with entered fallback)
 * for a topic card on the Deductions & Credits, Wages & Income, or Other Taxes hubs.
 */
export function computeTopicCardAmount(
	bucket: TopicBucket,
	lineValues: Record<string, string>,
	docs: readonly TaxDocument[]
): TopicCardAmountSummary | null {
	switch (bucket.meta.id) {
		// --- Deductions & Credits ---
		case 'itemized_charity': {
			const nonItemizerCash = sumBucketMoneyQuestions(
				bucket,
				(q) => q.fact === 'us.charity.non_itemizer_cash'
			);
			const computed = lineCents(lineValues, 'us.scha.l14') + nonItemizerCash;
			if (computed > 0n) return makeSummary(computed, null, 'positive');
			const entered = sumBucketMoneyQuestions(bucket);
			return entered > 0n ? makeSummary(entered, 'Entered', 'neutral') : null;
		}
		case 'charity_f8283': {
			const fmv = sumBucketMoneyQuestions(bucket, (q) => q.fact === 'us.f8283.a.l1.0.fmv');
			const cents = fmv > 0n ? fmv : sumBucketMoneyQuestions(bucket);
			return cents > 0n ? makeSummary(cents, 'FMV', 'positive') : null;
		}
		case 'itemized_home': {
			const computed = lineCents(lineValues, 'us.scha.l7') + lineCents(lineValues, 'us.scha.l10');
			if (computed > 0n) return makeSummary(computed, null, 'positive');
			const fallback =
				sumBucketMoneyQuestions(bucket) +
				sumDocFieldsByKind(docs, '1098', ['box1_mortgage_interest']);
			return fallback > 0n ? makeSummary(fallback, null, 'positive') : null;
		}
		case 'itemized_medical': {
			const deductible = lineCents(lineValues, 'us.scha.l4');
			if (deductible > 0n) return makeSummary(deductible, 'Deductible', 'positive');
			const linePaid = lineCents(lineValues, 'us.scha.l1');
			const paid =
				linePaid > 0n
					? linePaid
					: sumBucketMoneyQuestions(bucket, (q) => q.fact === 'us.scha.medical.0.paid');
			return paid > 0n ? makeSummary(paid, 'Entered', 'neutral') : null;
		}
		case 'hsa': {
			const ded = lineCents(lineValues, 'us.sch1.l13');
			if (ded > 0n) return makeSummary(ded, 'Deduction', 'positive');
			const fallback =
				sumBucketMoneyQuestions(bucket) +
				sumDocFieldsByKind(docs, '5498-sa', ['box2_hsa_contributions']);
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}
		case 'education': {
			const credits = lineCents(lineValues, 'us.sch3.l3') + lineCents(lineValues, 'us.f1040.l29');
			if (credits > 0n) return makeSummary(credits, 'Credit', 'positive');
			const educator = lineCents(lineValues, 'us.sch1.l11');
			if (educator > 0n) return makeSummary(educator, 'Deduction', 'positive');
			let studentMoney = 0n;
			for (const group of bucket.groups) {
				if (group.kind !== 'us.edu.student') continue;
				for (const inst of group.instances) {
					for (const q of inst.questions) {
						if (q.kind === 'money' && typeof q.value === 'string') {
							studentMoney += signedMoneyToCents(q.value);
						}
					}
				}
			}
			const fallback =
				sumBucketMoneyQuestions(bucket) +
				sumDocFieldsByKind(docs, '1098-t', ['box1_tuition_paid']) +
				studentMoney;
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}
		case 'dependent_care': {
			const credit = lineCents(lineValues, 'us.sch3.l2');
			if (credit > 0n) return makeSummary(credit, 'Credit', 'positive');
			const fallback = sumBucketMoneyQuestions(bucket);
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}
		case 'family_credits': {
			const credits =
				lineCents(lineValues, 'us.f1040.l19') +
				lineCents(lineValues, 'us.f1040.l27a') +
				lineCents(lineValues, 'us.f1040.l28');
			return credits > 0n ? makeSummary(credits, 'Credits', 'positive') : null;
		}
		case 'obbba_2025': {
			const ded = lineCents(lineValues, 'us.f1040.l13b');
			if (ded > 0n) return makeSummary(ded, 'Deduction', 'positive');
			const fallback = sumBucketMoneyQuestions(bucket);
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}
		case 'retirement_contrib': {
			const benefit = lineCents(lineValues, 'us.sch1.l20') + lineCents(lineValues, 'us.sch3.l4');
			if (benefit > 0n) return makeSummary(benefit, null, 'positive');
			const fallback = sumBucketMoneyQuestions(bucket);
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}

		// --- Wages & Income ---
		case 'self_employment': {
			const net = lineCents(lineValues, 'us.sch1.l3');
			if (net !== 0n) {
				return makeSummary(net, net > 0n ? 'Net profit' : 'Net loss', net > 0n ? 'positive' : 'negative');
			}
			const receipts = sumGroupMoneyQuestions(bucket, 'us.schc', '.l1');
			return receipts > 0n ? makeSummary(receipts, 'Receipts', 'neutral') : null;
		}
		case 'rental': {
			const net = lineCents(lineValues, 'us.sch1.l5');
			if (net !== 0n) {
				return makeSummary(net, 'Net', net > 0n ? 'positive' : 'negative');
			}
			const rents =
				sumGroupMoneyQuestions(bucket, 'us.rental.property', '.l3') +
				sumBucketMoneyQuestions(bucket, (q) => q.fact === 'us.sche.l41');
			return rents > 0n ? makeSummary(rents, 'Rents', 'neutral') : null;
		}
		case 'investments': {
			const cap = lineCents(lineValues, 'us.f1040.l7a');
			if (cap !== 0n) {
				return makeSummary(cap, cap > 0n ? 'Net gain' : 'Net loss', cap > 0n ? 'positive' : 'negative');
			}
			const proceeds =
				docs
					.filter((d) => d.kind.toLowerCase() === '1099-b')
					.reduce((acc, doc) => acc + summarize1099BDocument(doc.data).totalProceedsCents, 0n) +
				sumDocFieldsByKind(docs, 'capital-sale', ['proceeds']);
			return proceeds > 0n ? makeSummary(proceeds, 'Proceeds', 'neutral') : null;
		}
		case 'retirement_income': {
			const taxable =
				lineCents(lineValues, 'us.f1040.l4b') +
				lineCents(lineValues, 'us.f1040.l5b') +
				lineCents(lineValues, 'us.f1040.l6b');
			if (taxable > 0n) return makeSummary(taxable, 'Taxable', 'positive');
			const gross =
				sumDocFieldsByKind(docs, '1099-r', ['box1_gross']) +
				sumDocFieldsByKind(docs, 'ssa-1099', ['box5_net_benefits']);
			return gross > 0n ? makeSummary(gross, 'Gross', 'neutral') : null;
		}
		case 'other_income': {
			const other =
				lineCents(lineValues, 'us.sch1.l1') +
				lineCents(lineValues, 'us.sch1.l7') +
				lineCents(lineValues, 'us.sch1.l8b') +
				lineCents(lineValues, 'us.sch1.l8z');
			if (other !== 0n) {
				return makeSummary(other, null, other > 0n ? 'positive' : 'negative');
			}
			const fallback = sumBucketMoneyQuestions(bucket);
			return fallback > 0n ? makeSummary(fallback, 'Entered', 'neutral') : null;
		}

		// --- Other Taxes & Payments ---
		case 'payments_penalties': {
			const paid = lineCents(lineValues, 'us.f1040.l26') + lineCents(lineValues, 'us.sch3.l10');
			if (paid > 0n) return makeSummary(paid, 'Paid', 'positive');
			const fallback = sumBucketMoneyQuestions(bucket);
			return fallback > 0n ? makeSummary(fallback, 'Paid', 'positive') : null;
		}
		case 'foreign_tax': {
			const credit = lineCents(lineValues, 'us.sch3.l1');
			return credit > 0n ? makeSummary(credit, 'Credit', 'positive') : null;
		}
		default:
			return null;
	}
}
