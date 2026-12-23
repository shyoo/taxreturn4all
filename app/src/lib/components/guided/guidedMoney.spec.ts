import { describe, expect, it } from 'vitest';
import {
	buildCarryoverFromOrigin,
	computeCapitalSaleNetCents,
	computeCarryoverWorksheetCents,
	inferHoldingTermFromDates
} from './guidedMoney';
import { moneyToCents } from '../../util/money';

describe('guidedMoney capital loss carryover and crypto sale helpers', () => {
	it('reconstructs exact IRS worksheet facts and multi-year ledger for a $12,000 TY2024 LT loss with $3,000 used', () => {
		const out = buildCarryoverFromOrigin({
			currentTaxYear: 2025,
			originYear: 2024,
			originalShortTermCents: 0n,
			originalLongTermCents: 1_200_000n,
			priorUsedTotalCents: 300_000n,
			priorYearDeductionCents: 300_000n,
			priorTaxableIncomeCents: 5_000_000n,
			notes: '2024 stock loss from prior return'
		});

		expect(out.remainingShortTermCents).toBe(0n);
		expect(out.remainingLongTermCents).toBe(900_000n);
		expect(out.history.origin_year).toBe(2024);
		expect(out.history.original_long_term_loss).toBe('12000.00');
		expect(out.history.notes).toBe('2024 stock loss from prior return');
		expect(out.history.prior_years).toHaveLength(1);
		expect(out.history.prior_years[0]).toMatchObject({
			tax_year: 2024,
			deducted_against_ordinary_income: '3000.00',
			ending_long_term: '9000.00'
		});

		const map = Object.fromEntries(out.priorFacts);
		expect(map['us.capital_loss.prior.schd_l7']).toBe('0.00');
		expect(map['us.capital_loss.prior.schd_l15']).toBe('-12000.00');
		expect(map['us.capital_loss.prior.schd_l16']).toBe('-12000.00');
		expect(map['us.capital_loss.prior.schd_l21']).toBe('-3000.00');

		// Feeding the generated 5 facts back through the IRS Carryover Worksheet reproduces $9,000 LT
		const ws = computeCarryoverWorksheetCents({
			taxableIncomeCents: moneyToCents(map['us.capital_loss.prior.taxable_income']),
			schdL7Cents: moneyToCents(map['us.capital_loss.prior.schd_l7']),
			schdL15Cents: moneyToCents(map['us.capital_loss.prior.schd_l15']),
			schdL21Cents: moneyToCents(map['us.capital_loss.prior.schd_l21'])
		});
		expect(ws.shortTermCarryoverCents).toBe(0n);
		expect(ws.longTermCarryoverCents).toBe(900_000n);
	});

	it('tracks multi-year carryover origins across multiple prior years (2022 -> 2025) and absorbs ST before LT', () => {
		const out = buildCarryoverFromOrigin({
			currentTaxYear: 2025,
			originYear: 2022,
			originalShortTermCents: 200_000n,
			originalLongTermCents: 1_000_000n,
			priorUsedTotalCents: 900_000n,
			priorYearDeductionCents: 300_000n,
			priorTaxableIncomeCents: 6_000_000n,
			notes: ''
		});

		// $2,000 ST fully absorbed first, then $7,000 LT absorbed -> $3,000 LT left entering 2025
		expect(out.remainingShortTermCents).toBe(0n);
		expect(out.remainingLongTermCents).toBe(300_000n);
		expect(out.history.prior_years.map((r) => r.tax_year)).toEqual([2022, 2023, 2024]);
		expect(out.history.prior_years[2].ending_long_term).toBe('3000.00');

		const map = Object.fromEntries(out.priorFacts);
		const ws = computeCarryoverWorksheetCents({
			taxableIncomeCents: moneyToCents(map['us.capital_loss.prior.taxable_income']),
			schdL7Cents: moneyToCents(map['us.capital_loss.prior.schd_l7']),
			schdL15Cents: moneyToCents(map['us.capital_loss.prior.schd_l15']),
			schdL21Cents: moneyToCents(map['us.capital_loss.prior.schd_l21'])
		});
		expect(ws.shortTermCarryoverCents).toBe(0n);
		expect(ws.longTermCarryoverCents).toBe(300_000n);
	});

	it('preserves full carryover when prior-year taxable income is negative per IRS worksheet lines 1-4', () => {
		const ws = computeCarryoverWorksheetCents({
			taxableIncomeCents: -1_000_000n,
			schdL7Cents: 0n,
			schdL15Cents: -1_200_000n,
			schdL21Cents: -300_000n
		});
		expect(ws.line4LossUsedCents).toBe(0n);
		expect(ws.longTermCarryoverCents).toBe(1_200_000n);
	});

	it('computes exact crypto gain ($435.13) and respects IRS >1-year holding period boundary', () => {
		expect(
			computeCapitalSaleNetCents({
				proceeds: '1435.13',
				basis: '1000.00',
				selling_expenses: ''
			})
		).toBe(43513n);

		expect(
			computeCapitalSaleNetCents({
				proceeds: '1450.13',
				basis: '1000.00',
				selling_expenses: '15.00'
			})
		).toBe(43513n);

		// Exactly 1 year is still short-term; 1 year + 1 day is long-term (`irs.i1040sd.2025` p. 3)
		expect(inferHoldingTermFromDates('2024-03-15', '2025-03-15')).toBe('short');
		expect(inferHoldingTermFromDates('2024-03-15', '2025-03-16')).toBe('long');
		expect(inferHoldingTermFromDates('Various', '2025-05-01')).toBeNull();
	});
});
