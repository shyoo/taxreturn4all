import { centsToMoney, moneyToCents } from '../../util/money';
import type { CapitalLossHistory, CapitalLossYearRecord } from '../../engine/types';

export function absBigInt(v: bigint): bigint {
	return v < 0n ? -v : v;
}

export function maxBigInt(a: bigint, b: bigint): bigint {
	return a >= b ? a : b;
}

export function minBigInt(a: bigint, b: bigint): bigint {
	return a <= b ? a : b;
}

export interface CarryoverWorksheetPreview {
	shortTermCarryoverCents: bigint;
	longTermCarryoverCents: bigint;
	line1TaxableIncomeCents: bigint;
	line2PriorDeductionCents: bigint;
	line3AdjustedIncomeCents: bigint;
	line4LossUsedCents: bigint;
}

/**
 * Exact BigInt-cent implementation of the IRS Schedule D Capital Loss Carryover Worksheet
 * (`irs.i1040sd.2025`, p. 10) for live UI previews. Zero floating-point arithmetic.
 */
export function computeCarryoverWorksheetCents(params: {
	taxableIncomeCents: bigint;
	schdL7Cents: bigint;
	schdL15Cents: bigint;
	schdL21Cents: bigint;
}): CarryoverWorksheetPreview {
	const { taxableIncomeCents, schdL7Cents, schdL15Cents, schdL21Cents } = params;
	const totalCents = schdL7Cents + schdL15Cents;
	const l1 = taxableIncomeCents;
	const l2 = maxBigInt(0n, -schdL21Cents);
	const l3 = maxBigInt(0n, l1 + l2);
	const l4 = minBigInt(l2, l3);

	if (schdL21Cents >= 0n || (l2 >= absBigInt(totalCents) && l1 >= 0n)) {
		return {
			shortTermCarryoverCents: 0n,
			longTermCarryoverCents: 0n,
			line1TaxableIncomeCents: l1,
			line2PriorDeductionCents: l2,
			line3AdjustedIncomeCents: l3,
			line4LossUsedCents: l4
		};
	}

	let l5 = 0n;
	let stCarryover = 0n;
	if (schdL7Cents < 0n) {
		l5 = -schdL7Cents;
		const l6 = maxBigInt(0n, schdL15Cents);
		const l7 = l4 + l6;
		stCarryover = maxBigInt(0n, l5 - l7);
	}

	let ltCarryover = 0n;
	if (schdL15Cents < 0n) {
		const l9 = -schdL15Cents;
		const l10 = maxBigInt(0n, schdL7Cents);
		const l11 = maxBigInt(0n, l4 - l5);
		const l12 = l10 + l11;
		ltCarryover = maxBigInt(0n, l9 - l12);
	}

	return {
		shortTermCarryoverCents: stCarryover,
		longTermCarryoverCents: ltCarryover,
		line1TaxableIncomeCents: l1,
		line2PriorDeductionCents: l2,
		line3AdjustedIncomeCents: l3,
		line4LossUsedCents: l4
	};
}

export interface OriginAssistantInput {
	currentTaxYear: number;
	originYear: number;
	originalShortTermCents: bigint;
	originalLongTermCents: bigint;
	priorUsedTotalCents: bigint;
	priorYearDeductionCents: bigint;
	priorTaxableIncomeCents: bigint;
	notes: string;
}

export interface OriginAssistantOutput {
	remainingShortTermCents: bigint;
	remainingLongTermCents: bigint;
	priorFacts: [string, string][];
	history: CapitalLossHistory;
}

/**
 * Converts a taxpayer's multi-year carryover origin summary (e.g., "$12,000 long-term loss in 2024,
 * $3,000 realized in 2024") into both:
 *  1) the exact 5 signed `us.capital_loss.prior.*` facts required by the IRS Schedule D Capital
 *     Loss Carryover Worksheet (`irs.i1040sd.2025` p. 10), and
 *  2) a structured `CapitalLossHistory` persisted in `.t4a` for multi-year roll-forward.
 */
export function buildCarryoverFromOrigin(input: OriginAssistantInput): OriginAssistantOutput {
	const origSt = maxBigInt(0n, input.originalShortTermCents);
	const origLt = maxBigInt(0n, input.originalLongTermCents);
	const totalOrig = origSt + origLt;
	const usedTotal = maxBigInt(0n, minBigInt(totalOrig, input.priorUsedTotalCents));

	// Per IRC § 1212(b) / IRS Schedule D Carryover Worksheet, short-term losses are absorbed before
	// long-term losses when carried forward across years.
	const stUsed = minBigInt(origSt, usedTotal);
	const ltUsed = minBigInt(origLt, maxBigInt(0n, usedTotal - stUsed));
	const remSt = maxBigInt(0n, origSt - stUsed);
	const remLt = maxBigInt(0n, origLt - ltUsed);

	const priorYear = input.currentTaxYear - 1;
	const originYear = Math.min(priorYear, Math.max(1990, Math.round(input.originYear)));

	// Deduction applied on the immediately preceding tax return (Schedule D Line 21).
	// Must be negative for the IRS worksheet to carry forward remaining losses when TI >= 0.
	const reqDed = maxBigInt(100n, input.priorYearDeductionCents);
	const lastYearDedCents =
		remSt + remLt > 0n
			? maxBigInt(100n, minBigInt(reqDed, usedTotal > 0n ? usedTotal : reqDed))
			: maxBigInt(0n, input.priorYearDeductionCents);

	// Reconstruct prior-year Schedule D Lines 7, 15, 16, and 21 so that running the IRS Capital
	// Loss Carryover Worksheet reproduces the exact remaining ST & LT balances entering this year.
	let priorL7Cents = 0n;
	let priorL15Cents = 0n;
	let priorL21Cents = 0n;
	if (remSt + remLt > 0n) {
		priorL21Cents = -lastYearDedCents;
		if (remSt > 0n) {
			priorL7Cents = -(remSt + lastYearDedCents);
			priorL15Cents = -remLt;
		} else {
			priorL7Cents = 0n;
			priorL15Cents = -(remLt + lastYearDedCents);
		}
	} else if (totalOrig > 0n) {
		priorL7Cents = -origSt;
		priorL15Cents = -origLt;
		priorL21Cents = -minBigInt(totalOrig, lastYearDedCents);
	}
	const priorL16Cents = priorL7Cents + priorL15Cents;
	const priorTiCents = maxBigInt(0n, input.priorTaxableIncomeCents);

	// Build prior-year ledger rows from originYear through priorYear so the user sees the full
	// multi-year realization schedule persisted inside their `.t4a` file.
	const priorYears: CapitalLossYearRecord[] = [];
	const yearsCount = Math.max(1, priorYear - originYear + 1);
	let curSt = origSt;
	let curLt = origLt;
	let remainingUsedToAllocate = usedTotal;

	for (let i = 0; i < yearsCount; i += 1) {
		const yr = originYear + i;
		const isOrigin = i === 0;
		const isLast = i === yearsCount - 1;
		const yearsLeft = BigInt(yearsCount - i);
		const perYearTarget =
			input.priorYearDeductionCents > 0n
				? input.priorYearDeductionCents
				: remainingUsedToAllocate / yearsLeft;
		const yearDed = isLast
			? remainingUsedToAllocate
			: minBigInt(remainingUsedToAllocate, maxBigInt(0n, perYearTarget));
		remainingUsedToAllocate = maxBigInt(0n, remainingUsedToAllocate - yearDed);

		const openSt = isOrigin ? 0n : curSt;
		const openLt = isOrigin ? 0n : curLt;
		const stAbsorbed = minBigInt(curSt, yearDed);
		const ltAbsorbed = minBigInt(curLt, maxBigInt(0n, yearDed - stAbsorbed));
		const endSt = maxBigInt(0n, curSt - stAbsorbed);
		const endLt = maxBigInt(0n, curLt - ltAbsorbed);

		priorYears.push({
			tax_year: yr,
			opening_short_term: centsToMoney(openSt),
			opening_long_term: centsToMoney(openLt),
			current_year_net_gain_or_loss: isOrigin ? centsToMoney(-totalOrig) : '0.00',
			deducted_against_ordinary_income: centsToMoney(yearDed),
			ending_short_term: centsToMoney(endSt),
			ending_long_term: centsToMoney(endLt),
			source: 'manual'
		});

		curSt = endSt;
		curLt = endLt;
	}

	const priorFacts: [string, string][] = [
		['us.capital_loss.prior.taxable_income', centsToMoney(priorTiCents)],
		['us.capital_loss.prior.schd_l7', centsToMoney(priorL7Cents)],
		['us.capital_loss.prior.schd_l15', centsToMoney(priorL15Cents)],
		['us.capital_loss.prior.schd_l16', centsToMoney(priorL16Cents)],
		['us.capital_loss.prior.schd_l21', centsToMoney(priorL21Cents)]
	];

	const history: CapitalLossHistory = {
		origin_year: originYear,
		original_short_term_loss: centsToMoney(origSt),
		original_long_term_loss: centsToMoney(origLt),
		notes: input.notes.trim() || null,
		prior_years: priorYears
	};

	return {
		remainingShortTermCents: remSt,
		remainingLongTermCents: remLt,
		priorFacts,
		history
	};
}

/**
 * Classifies holding period from ISO YYYY-MM-DD dates per `irs.i1040sd.2025` p. 3 and
 * `irs.p550.2025` p. 71: long-term only if held strictly MORE than 1 calendar year.
 * Returns `null` if either date is blank, `"Various"`, or malformed.
 */
export function inferHoldingTermFromDates(
	dateAcquired: string | undefined,
	dateSold: string | undefined
): 'short' | 'long' | null {
	const iso = /^(\d{4})-(\d{2})-(\d{2})$/;
	const acq = iso.exec((dateAcquired ?? '').trim());
	const sold = iso.exec((dateSold ?? '').trim());
	if (!acq || !sold) return null;
	const ay = Number(acq[1]);
	const am = Number(acq[2]);
	const ad = Number(acq[3]);
	const sy = Number(sold[1]);
	const sm = Number(sold[2]);
	const sd = Number(sold[3]);
	if (sy < ay) return null;
	if (sy > ay + 1) return 'long';
	if (sy < ay + 1) return 'short';
	if (sm > am) return 'long';
	if (sm < am) return 'short';
	return sd > ad ? 'long' : 'short';
}

export function computeCapitalSaleNetCents(data: Record<string, string>): bigint {
	const proceeds = moneyToCents(data.proceeds ?? '0');
	const basis = moneyToCents(data.basis ?? '0');
	const expenses = moneyToCents(data.selling_expenses ?? '0');
	const wash = moneyToCents(data.wash_disallowed ?? '0');
	return proceeds - basis - expenses + wash;
}
