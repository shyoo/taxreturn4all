import { describe, expect, it } from 'vitest';
import type { TaxDocument } from '../../engine/types';
import {
	analyzeForm1098Statements,
	buildClearPointsFactPatch,
	buildPointsFactPatch,
	buildPointsHistoryRecord,
	computeFirstLastAverageCents,
	computePointsDeduction,
	formatBpsPercent,
	inferMortgageVintage
} from './mortgageHelper';

function make1098(id: string, data: Record<string, string>): TaxDocument {
	return { id, kind: '1098', title: data.payer_name || id, owner: 'taxpayer', data };
}

describe('mortgageHelper', () => {
	it('classifies loan origination dates into Pub. 936 vintages', () => {
		expect(inferMortgageVintage('1987-10-13')).toBe('grandfathered');
		expect(inferMortgageVintage('2015-05-01')).toBe('older');
		expect(inferMortgageVintage('2017-12-15')).toBe('older');
		expect(inferMortgageVintage('2017-12-16')).toBe('newer');
		expect(inferMortgageVintage('2020-07-01')).toBe('newer');
	});

	it('detects mid-year servicing transfer, sums Box 1, and avoids double-counting Box 2', () => {
		const res = analyzeForm1098Statements([
			make1098('m0', {
				payer_name: 'Harbor Mortgage Servicing',
				box1_mortgage_interest: '7500.00',
				box2_mortgage_principal: '628000.00',
				box3_origination_date: '2020-07-01'
			}),
			make1098('m1', {
				payer_name: 'Summit Home Lending',
				box1_mortgage_interest: '10200.00',
				box2_mortgage_principal: '621000.00',
				box3_origination_date: '2020-07-01',
				box11_acquisition_date: '2025-06-01'
			})
		]);

		expect(res.isServicingTransfer).toBe(true);
		expect(res.sameLoanLikely).toBe(true);
		expect(res.totalBox1Cents).toBe(17_700_00n);
		expect(res.sumBox2Cents).toBe(1_249_000_00n);
		expect(res.suggestedBalanceCents).toBe(628_000_00n);
		expect(res.inferredVintage).toBe('newer');
		expect(res.doubleCountWouldTriggerCap).toBe(true);
	});

	it('computes exact BigInt First + Last average balance', () => {
		expect(computeFirstLastAverageCents(628_000_00n, 614_000_00n)).toBe(621_000_00n);
		expect(computeFirstLastAverageCents(101n, 100n)).toBe(101n);
	});

	it('computes refinance points amortization, early payoff acceleration, and same-lender warning', () => {
		const amort = computePointsDeduction({
			label: '2020 Refinance',
			loanType: 'refinance',
			pointsDate: '2020-07-01',
			pointsPaid: '3600.00',
			isReported: false,
			termMonths: 360,
			paymentsThisYear: 12,
			eligibleImmediateShare: '0.00',
			previouslyDeducted: '480.00',
			hasEnded: false,
			isSameLenderRefinance: false,
			isEligible: true,
			notes: ''
		});
		expect(amort.targetLine).toBe('8c');
		expect(amort.deductibleThisYearCents).toBe(120_00n);
		expect(amort.remainingAfterYearCents).toBe(3000_00n);
		expect(amort.warning).toBeNull();

		const payoff = computePointsDeduction({
			label: '2020 Refinance',
			loanType: 'refinance',
			pointsDate: '2020-07-01',
			pointsPaid: '3600.00',
			isReported: false,
			termMonths: 360,
			paymentsThisYear: 6,
			eligibleImmediateShare: '0.00',
			previouslyDeducted: '600.00',
			hasEnded: true,
			isSameLenderRefinance: false,
			isEligible: true,
			notes: ''
		});
		expect(payoff.deductibleThisYearCents).toBe(3000_00n);
		expect(payoff.remainingAfterYearCents).toBe(0n);

		const sameLender = computePointsDeduction({
			label: '2020 Refinance',
			loanType: 'refinance',
			pointsDate: '2020-07-01',
			pointsPaid: '3600.00',
			isReported: false,
			termMonths: 360,
			paymentsThisYear: 6,
			eligibleImmediateShare: '0.00',
			previouslyDeducted: '600.00',
			hasEnded: true,
			isSameLenderRefinance: true,
			isEligible: true,
			notes: ''
		});
		expect(sameLender.warning).toMatch(/same-lender/i);
	});

	it('builds atomic fact patches, clear patches, and history records', () => {
		const input = {
			label: '2020 Refinance',
			loanType: 'refinance' as const,
			pointsDate: '2020-07-01',
			pointsPaid: '3600.00',
			isReported: false,
			termMonths: 360,
			paymentsThisYear: 12,
			eligibleImmediateShare: '0.00',
			previouslyDeducted: '0.00',
			hasEnded: false,
			isSameLenderRefinance: false,
			isEligible: true,
			notes: 'Closing Disclosure'
		};
		const patch = Object.fromEntries(buildPointsFactPatch(0, input));
		expect(patch['us.scha.mortgage.points.0.paid']).toBe('3600.00');
		expect(patch['us.scha.mortgage.points.0.term_months']).toBe(360);
		expect(patch['us.scha.mortgage.points.0.payments_this_year']).toBe(12);
		expect(patch['us.scha.mortgage.points.0.is_reported']).toBe(false);

		const cleared = Object.fromEntries(buildClearPointsFactPatch(0));
		expect(Object.keys(cleared)).toHaveLength(9);
		expect(cleared['us.scha.mortgage.points.0.paid']).toBeNull();

		const hist = buildPointsHistoryRecord(0, input);
		expect(hist.points_paid).toBe('3600.00');
		expect(hist.term_months).toBe(360);
		expect(hist.label).toBe('2020 Refinance');
	});

	it('flags suspected missing transfer Form 1098 for single Box 11 or low Box 1/Box 2 ratio', () => {
		expect(formatBpsPercent(168n)).toBe('1.7%');
		expect(formatBpsPercent(225n)).toBe('2.3%');
		expect(formatBpsPercent(0n)).toBe('0.0%');

		// Single Form 1098 with Box 11 acquisition date
		const box11Only = analyzeForm1098Statements(
			[
				make1098('m0', {
					payer_name: 'Summit Home Lending',
					box1_mortgage_interest: '14000.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2020-07-01',
					box11_acquisition_date: '2025-05-01'
				})
			],
			false,
			2025
		);
		expect(box11Only.hasSingleTransferredIn).toBe(true);
		expect(box11Only.suspectedTransferReason).toBe('box11_single');
		expect(box11Only.suspectedMissingTransferForm).toBe(true);

		// Single Form 1098 with unusually low Box 1 / Box 2 ratio (< 2.25%)
		const lowRatio = analyzeForm1098Statements(
			[
				make1098('m0', {
					payer_name: 'Harbor Mortgage Servicing',
					box1_mortgage_interest: '10000.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2020-07-01'
				})
			],
			false,
			2025
		);
		expect(lowRatio.hasSingleTransferredIn).toBe(false);
		expect(lowRatio.impliedAnnualRateBps).toBe(161n);
		expect(lowRatio.suspectedTransferReason).toBe('low_interest_ratio');
		expect(lowRatio.suspectedMissingTransferForm).toBe(true);

		// Originated during tax year -> no false positive
		const originatedThisYear = analyzeForm1098Statements(
			[
				make1098('m0', {
					payer_name: 'New Purchase Bank',
					box1_mortgage_interest: '4500.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2025-10-15'
				})
			],
			false,
			2025
		);
		expect(originatedThisYear.suspectedMissingTransferForm).toBe(false);
		expect(originatedThisYear.suspectedTransferReason).toBeNull();

		// Normal full-year rate (>= 2.25%) -> no false positive
		const normalRate = analyzeForm1098Statements(
			[
				make1098('m0', {
					payer_name: 'Steady Home Bank',
					box1_mortgage_interest: '18000.00',
					box2_mortgage_principal: '620000.00',
					box3_origination_date: '2020-07-01'
				})
			],
			false,
			2025
		);
		expect(normalRate.impliedAnnualRateBps).toBe(290n);
		expect(normalRate.suspectedMissingTransferForm).toBe(false);
	});
});
