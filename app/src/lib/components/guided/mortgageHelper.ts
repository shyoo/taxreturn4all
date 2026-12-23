import type { FactId, FactValue, MortgagePointsHistory, TaxDocument } from '../../engine/types';
import { centsToMoney, moneyToCents } from '../../util/money';

export type MortgageVintage = 'newer' | 'older' | 'grandfathered';

export interface Form1098StatementSummary {
	doc: TaxDocument;
	index: number;
	lender: string;
	box1Cents: bigint;
	box2Cents: bigint;
	box3Date: string;
	box4Cents: bigint;
	box5Cents: bigint;
	box6Cents: bigint;
	box10Text: string;
	box11Date: string;
	isTransferredIn: boolean;
}

export interface TransferredLoanAnalysis {
	statements: Form1098StatementSummary[];
	totalBox1Cents: bigint;
	totalBox6Cents: bigint;
	sumBox2Cents: bigint;
	/** True when >=2 statements exist and at least one carries a Box 11 acquisition date. */
	isServicingTransfer: boolean;
	/** True when only 1 Form 1098 exists and it carries a Box 11 acquisition date. */
	hasSingleTransferredIn: boolean;
	/** Box 1 / Box 2 ratio in basis points (e.g. 170n = 1.7%) when exactly 1 statement has both > 0. */
	impliedAnnualRateBps: bigint | null;
	/** Reason a single Form 1098 may be missing a sibling servicer statement. */
	suspectedTransferReason: 'box11_single' | 'low_interest_ratio' | null;
	/** True when a single Form 1098 looks like part of a mid-year transfer or refinance. */
	suspectedMissingTransferForm: boolean;
	/** True when a transfer pair shares the same Box 3 origination date (or exactly 2 statements with 1 Box 11). */
	sameLoanLikely: boolean;
	/** Single-loan balance suggestion (earlier/Jan 1 servicer Box 2 for a transfer, never summed!). */
	suggestedBalanceCents: bigint;
	suggestedBalanceSource: string;
	/** Highest non-transferred or inferred vintage from Box 3 origination dates. */
	inferredVintage: MortgageVintage;
	earliestOriginationDate: string;
	/** True when sum of Box 2 exceeds the cap while single-loan balance does NOT (would falsely limit interest!). */
	doubleCountWouldTriggerCap: boolean;
	federalCapCents: bigint;
}

/** Formats basis points (BigInt) as a percentage string rounded to 1 decimal place (no floats). */
export function formatBpsPercent(bps: bigint): string {
	const tenths = (bps + 5n) / 10n;
	return `${tenths / 10n}.${tenths % 10n}%`;
}

/** Federal acquisition debt limit per IRS Pub. 936 Table 1 (halved for MFS). */
export function federalDebtCapCents(vintage: MortgageVintage, isMfs: boolean): bigint {
	if (vintage === 'grandfathered') return 999_999_999_00n;
	const base = vintage === 'older' ? 1_000_000_00n : 750_000_00n;
	return isMfs ? base / 2n : base;
}

/** Classifies a Form 1098 Box 3 origination date (`YYYY-MM-DD`) into its Pub. 936 vintage. */
export function inferMortgageVintage(originationDate: string): MortgageVintage {
	const d = originationDate.trim();
	if (!/^\d{4}-\d{2}-\d{2}$/.test(d)) return 'newer';
	if (d <= '1987-10-13') return 'grandfathered';
	if (d <= '2017-12-15') return 'older';
	return 'newer';
}

/**
 * Analyzes all Form 1098 documents on the return using exact BigInt-cent arithmetic.
 *
 * Key Pub. 936 rule for transferred mortgages (servicer A -> servicer B mid-year):
 * - Box 1 (interest paid) IS summed across both servicers.
 * - Box 2 (outstanding principal) is NOT summed across both servicers — Servicer A reports Jan 1
 *   and Servicer B reports the acquisition-date balance on Box 11.
 */
export function analyzeForm1098Statements(
	docs: readonly TaxDocument[],
	isMfs = false,
	taxYear = 2025
): TransferredLoanAnalysis {
	const raw1098 = docs.filter((d) => d.kind.toLowerCase() === '1098');
	const statements: Form1098StatementSummary[] = raw1098.map((doc, index) => {
		const box1Cents = moneyToCents(doc.data.box1_mortgage_interest ?? doc.data['1'] ?? '0');
		const box2Cents = moneyToCents(doc.data.box2_mortgage_principal ?? doc.data['2'] ?? '0');
		const box3Date = (doc.data.box3_origination_date ?? doc.data['3'] ?? '').trim();
		const box4Cents = moneyToCents(doc.data.box4_overpaid_refund ?? doc.data['4'] ?? '0');
		const box5Cents = moneyToCents(doc.data.box5_mortgage_insurance ?? doc.data['5'] ?? '0');
		const box6Cents = moneyToCents(doc.data.box6_points_paid ?? doc.data['6'] ?? '0');
		const box10Text = (doc.data.box10_other ?? doc.data['10'] ?? '').trim();
		const box11Date = (doc.data.box11_acquisition_date ?? doc.data['11'] ?? '').trim();
		const lender = (doc.data.payer_name ?? doc.data.payer ?? '').trim() || `Form 1098 #${index + 1}`;
		return {
			doc,
			index,
			lender,
			box1Cents: box1Cents > 0n ? box1Cents : 0n,
			box2Cents: box2Cents > 0n ? box2Cents : 0n,
			box3Date,
			box4Cents: box4Cents > 0n ? box4Cents : 0n,
			box5Cents: box5Cents > 0n ? box5Cents : 0n,
			box6Cents: box6Cents > 0n ? box6Cents : 0n,
			box10Text,
			box11Date,
			isTransferredIn: box11Date.length > 0
		};
	});

	const totalBox1Cents = statements.reduce((s, r) => s + r.box1Cents, 0n);
	const totalBox6Cents = statements.reduce((s, r) => s + r.box6Cents, 0n);
	const sumBox2Cents = statements.reduce((s, r) => s + r.box2Cents, 0n);

	const transferredIn = statements.filter((s) => s.isTransferredIn);
	const nonTransferred = statements.filter((s) => !s.isTransferredIn);
	const isServicingTransfer = statements.length >= 2 && transferredIn.length >= 1;
	const hasSingleTransferredIn = statements.length === 1 && transferredIn.length === 1;

	let impliedAnnualRateBps: bigint | null = null;
	let suspectedTransferReason: 'box11_single' | 'low_interest_ratio' | null = null;
	if (statements.length === 1) {
		const s = statements[0];
		if (s.box1Cents > 0n && s.box2Cents > 0n) {
			impliedAnnualRateBps = (s.box1Cents * 10000n + s.box2Cents / 2n) / s.box2Cents;
		}
		if (hasSingleTransferredIn) {
			suspectedTransferReason = 'box11_single';
		} else {
			const originatedInTaxYear = s.box3Date.startsWith(`${taxYear}-`);
			if (
				!originatedInTaxYear &&
				s.box1Cents > 0n &&
				s.box2Cents >= 50_000_00n &&
				impliedAnnualRateBps !== null &&
				impliedAnnualRateBps < 225n
			) {
				suspectedTransferReason = 'low_interest_ratio';
			}
		}
	}
	const suspectedMissingTransferForm = suspectedTransferReason !== null;

	const validBox3Dates = statements
		.map((s) => s.box3Date)
		.filter((d) => /^\d{4}-\d{2}-\d{2}$/.test(d))
		.sort();
	const earliestOriginationDate = validBox3Dates[0] ?? '';
	const uniqueBox3 = new Set(validBox3Dates);
	const sameLoanLikely =
		isServicingTransfer &&
		((uniqueBox3.size === 1 && validBox3Dates.length >= 2) ||
			(statements.length === 2 && transferredIn.length === 1 && nonTransferred.length === 1));

	let suggestedBalanceCents = 0n;
	let suggestedBalanceSource = '';
	if (sameLoanLikely) {
		const original = nonTransferred.find((s) => s.box2Cents > 0n);
		if (original) {
			suggestedBalanceCents = original.box2Cents;
			suggestedBalanceSource = `${original.lender} Box 2 (Jan. 1 balance before transfer)`;
		} else {
			const maxOne = statements.reduce((m, s) => (s.box2Cents > m.box2Cents ? s : m), statements[0]);
			suggestedBalanceCents = maxOne.box2Cents;
			suggestedBalanceSource = `${maxOne.lender} Box 2 (single-loan balance)`;
		}
	} else if (statements.length === 1 && statements[0].box2Cents > 0n) {
		suggestedBalanceCents = statements[0].box2Cents;
		suggestedBalanceSource = `${statements[0].lender} Box 2`;
	} else if (statements.length >= 2 && !sameLoanLikely) {
		suggestedBalanceCents = sumBox2Cents;
		suggestedBalanceSource = 'Combined Box 2 balances (separate loans)';
	}

	const inferredVintage = earliestOriginationDate
		? inferMortgageVintage(earliestOriginationDate)
		: 'newer';
	const federalCapCents = federalDebtCapCents(inferredVintage, isMfs);
	const doubleCountWouldTriggerCap =
		isServicingTransfer &&
		inferredVintage !== 'grandfathered' &&
		suggestedBalanceCents > 0n &&
		suggestedBalanceCents <= federalCapCents &&
		sumBox2Cents > federalCapCents;

	return {
		statements,
		totalBox1Cents,
		totalBox6Cents,
		sumBox2Cents,
		isServicingTransfer,
		hasSingleTransferredIn,
		impliedAnnualRateBps,
		suspectedTransferReason,
		suspectedMissingTransferForm,
		sameLoanLikely,
		suggestedBalanceCents,
		suggestedBalanceSource,
		inferredVintage,
		earliestOriginationDate,
		doubleCountWouldTriggerCap,
		federalCapCents
	};
}

/** Exact BigInt-cent First + Last average: `(first + last) / 2` rounded half-away-from-zero. */
export function computeFirstLastAverageCents(firstCents: bigint, lastCents: bigint): bigint {
	if (firstCents <= 0n && lastCents <= 0n) return 0n;
	const sum = (firstCents > 0n ? firstCents : 0n) + (lastCents > 0n ? lastCents : 0n);
	return (sum + 1n) / 2n;
}

export interface MortgagePointsInput {
	label: string;
	loanType: 'refinance' | 'purchase';
	pointsDate: string;
	pointsPaid: string;
	isReported: boolean;
	termMonths: number;
	paymentsThisYear: number;
	eligibleImmediateShare: string;
	previouslyDeducted: string;
	hasEnded: boolean;
	isSameLenderRefinance: boolean;
	isEligible: boolean;
	notes: string;
}

export interface PointsDeductionPreview {
	deductibleThisYearCents: bigint;
	remainingAfterYearCents: bigint;
	targetLine: '8a' | '8c';
	warning: string | null;
}

/**
 * Exact BigInt-cent preview mirroring `crates/t4a-fed-2025/src/rules/scha.rs:557-616`
 * (`irs.p936.2025` pp. 8–9, 16).
 */
export function computePointsDeduction(input: MortgagePointsInput): PointsDeductionPreview {
	const paid = moneyToCents(input.pointsPaid);
	const paidPos = paid > 0n ? paid : 0n;
	const targetLine: '8a' | '8c' = input.isReported ? '8a' : '8c';

	if (paidPos === 0n) {
		return { deductibleThisYearCents: 0n, remainingAfterYearCents: 0n, targetLine, warning: null };
	}

	if (input.hasEnded && input.isSameLenderRefinance) {
		return {
			deductibleThisYearCents: 0n,
			remainingAfterYearCents: paidPos - (moneyToCents(input.previouslyDeducted) > 0n ? moneyToCents(input.previouslyDeducted) : 0n),
			targetLine,
			warning:
				'Same-lender refinancing requires spreading remaining unamortized points over the new loan term (IRS Pub. 936 p. 9).'
		};
	}

	if (input.hasEnded && !input.isSameLenderRefinance) {
		const prev = moneyToCents(input.previouslyDeducted);
		const prevPos = prev > 0n ? prev : 0n;
		const accel = paidPos > prevPos ? paidPos - prevPos : 0n;
		return {
			deductibleThisYearCents: accel,
			remainingAfterYearCents: 0n,
			targetLine,
			warning: null
		};
	}

	const rawImm = moneyToCents(input.eligibleImmediateShare);
	const immediate = rawImm > 0n ? (rawImm < paidPos ? rawImm : paidPos) : 0n;
	const term = Math.max(0, Math.trunc(input.termMonths));
	const payments = Math.max(0, Math.trunc(input.paymentsThisYear));

	if (paidPos > immediate && (term <= 0 || payments < 0 || payments > term)) {
		return {
			deductibleThisYearCents: immediate,
			remainingAfterYearCents: paidPos - immediate,
			targetLine,
			warning: 'Enter a valid loan term (months) and number of payments made this year.'
		};
	}

	const amortBase = paidPos - immediate;
	const ratable =
		term > 0 && payments > 0
			? (amortBase * BigInt(payments) + BigInt(term) / 2n) / BigInt(term)
			: 0n;
	const prev = moneyToCents(input.previouslyDeducted);
	const prevPos = prev > 0n ? prev : 0n;
	const maxAllowed = paidPos > prevPos ? paidPos - prevPos : 0n;
	const rawDed = immediate + ratable;
	const deductible = rawDed < maxAllowed ? rawDed : maxAllowed;
	const remaining = maxAllowed > deductible ? maxAllowed - deductible : 0n;

	return {
		deductibleThisYearCents: deductible,
		remainingAfterYearCents: remaining,
		targetLine,
		warning: null
	};
}

/** Builds the atomic fact patch writing one mortgage/refinance points schedule to `us.scha.mortgage.points.<index>.*`. */
export function buildPointsFactPatch(
	index: number,
	input: MortgagePointsInput
): Array<[FactId, FactValue]> {
	const base = `us.scha.mortgage.points.${index}`;
	const paidCents = moneyToCents(input.pointsPaid);
	const immCents = moneyToCents(input.eligibleImmediateShare);
	const prevCents = moneyToCents(input.previouslyDeducted);
	return [
		[`${base}.paid`, centsToMoney(paidCents > 0n ? paidCents : 0n)],
		[`${base}.is_reported`, input.isReported],
		[`${base}.is_eligible`, input.isEligible],
		[`${base}.has_ended`, input.hasEnded],
		[`${base}.is_same_lender_refinance`, input.hasEnded ? input.isSameLenderRefinance : false],
		[`${base}.eligible_immediate_share`, centsToMoney(immCents > 0n ? immCents : 0n)],
		[`${base}.previously_deducted`, centsToMoney(prevCents > 0n ? prevCents : 0n)],
		[`${base}.term_months`, Math.max(0, Math.trunc(input.termMonths))],
		[`${base}.payments_this_year`, Math.max(0, Math.trunc(input.paymentsThisYear))]
	];
}

/** Clears all graph facts for `us.scha.mortgage.points.<index>.*`. */
export function buildClearPointsFactPatch(index: number): Array<[FactId, FactValue | null]> {
	const base = `us.scha.mortgage.points.${index}`;
	return [
		[`${base}.paid`, null],
		[`${base}.is_reported`, null],
		[`${base}.is_eligible`, null],
		[`${base}.has_ended`, null],
		[`${base}.is_same_lender_refinance`, null],
		[`${base}.eligible_immediate_share`, null],
		[`${base}.previously_deducted`, null],
		[`${base}.term_months`, null],
		[`${base}.payments_this_year`, null]
	];
}

/** Builds a persisted `MortgagePointsHistory` entry stored inside `.t4a` carryover history. */
export function buildPointsHistoryRecord(
	index: number,
	input: MortgagePointsInput
): MortgagePointsHistory {
	const paidCents = moneyToCents(input.pointsPaid);
	const immCents = moneyToCents(input.eligibleImmediateShare);
	const prevCents = moneyToCents(input.previouslyDeducted);
	return {
		points_index: index,
		label: input.label.trim() || null,
		loan_type: input.loanType,
		points_date: input.pointsDate.trim() || null,
		points_paid: centsToMoney(paidCents > 0n ? paidCents : 0n),
		is_reported: input.isReported,
		term_months: Math.max(0, Math.trunc(input.termMonths)),
		eligible_immediate_share: centsToMoney(immCents > 0n ? immCents : 0n),
		previously_deducted: centsToMoney(prevCents > 0n ? prevCents : 0n),
		payments_this_year: Math.max(0, Math.trunc(input.paymentsThisYear)),
		has_ended: input.hasEnded,
		is_same_lender_refinance: input.hasEnded ? input.isSameLenderRefinance : false,
		notes: input.notes.trim() || null
	};
}

/** Converts a persisted `MortgagePointsHistory` entry back into editable modal input. */
export function historyRecordToPointsInput(record: MortgagePointsHistory): MortgagePointsInput {
	return {
		label: record.label ?? '',
		loanType: record.loan_type === 'purchase' ? 'purchase' : 'refinance',
		pointsDate: record.points_date ?? '',
		pointsPaid: record.points_paid ?? '0.00',
		isReported: Boolean(record.is_reported),
		termMonths: record.term_months || 360,
		paymentsThisYear: record.payments_this_year ?? 12,
		eligibleImmediateShare: record.eligible_immediate_share ?? '0.00',
		previouslyDeducted: record.previously_deducted ?? '0.00',
		hasEnded: Boolean(record.has_ended),
		isSameLenderRefinance: Boolean(record.is_same_lender_refinance),
		isEligible: true,
		notes: record.notes ?? ''
	};
}
