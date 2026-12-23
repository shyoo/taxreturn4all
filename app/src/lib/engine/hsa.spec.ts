import { describe, expect, it } from 'vitest';
import {
	allocationFactPairs,
	annualHsaFamilyLimitCents,
	computeSharedHsaFamilyPool,
	detectFamilySplitMode,
	isExcessCausedByFamilySplit,
	recommendedFamilySplit
} from './hsa';

describe('HSA Form 8889 shared family limit helpers', () => {
	it('returns statutory family limits for TY2025 and TY2026', () => {
		expect(annualHsaFamilyLimitCents(2025)).toBe(855000n);
		expect(annualHsaFamilyLimitCents(2026)).toBe(875000n);
	});

	it('computes full-year, partial-year, mixed, asymmetric, and last-month pools without floats', () => {
		const full = computeSharedHsaFamilyPool({
			taxYear: 2025,
			taxpayerMonths: Array(12).fill('family'),
			spouseMonths: Array(12).fill('family')
		});
		expect(full.sharedFamilyMonths).toBe(12);
		expect(full.asymmetric).toBe(false);
		expect(full.poolCents).toBe(855000n);
		expect(full.halfTaxpayerCents).toBe(427500n);
		expect(full.halfSpouseCents).toBe(427500n);

		const mixed = computeSharedHsaFamilyPool({
			taxYear: 2026,
			taxpayerMonths: Array(12).fill('family'),
			spouseMonths: [...Array(6).fill('self_only'), ...Array(6).fill('none')]
		});
		expect(mixed.sharedFamilyMonths).toBe(6);
		expect(mixed.asymmetric).toBe(true);
		expect(mixed.poolCents).toBe(437500n);
		expect(mixed.halfTaxpayerCents).toBe(218750n);
		expect(mixed.halfSpouseCents).toBe(218750n);

		const lastMonth = computeSharedHsaFamilyPool({
			taxYear: 2025,
			taxpayerMonths: [...Array(11).fill('none'), 'family'],
			spouseMonths: [...Array(11).fill('none'), 'self_only'],
			taxpayerLastMonthRule: true,
			spouseLastMonthRule: true
		});
		expect(lastMonth.sharedFamilyMonths).toBe(1);
		expect(lastMonth.lastMonthApplied).toBe(true);
		expect(lastMonth.poolCents).toBe(855000n);

		const partialOdd = computeSharedHsaFamilyPool({
			taxYear: 2025,
			taxpayerMonths: [...Array(5).fill('family'), ...Array(7).fill('none')],
			spouseMonths: [...Array(5).fill('family'), ...Array(7).fill('none')]
		});
		expect(partialOdd.sharedFamilyMonths).toBe(5);
		expect(partialOdd.poolCents).toBe(356300n);
	});

	it('detects split mode accurately', () => {
		expect(
			detectFamilySplitMode({
				taxpayerAllocRaw: null,
				spouseAllocRaw: null,
				poolCents: 855000n
			})
		).toBe('default_half');
		expect(
			detectFamilySplitMode({
				taxpayerAllocRaw: '8550.00',
				spouseAllocRaw: '0.00',
				poolCents: 855000n
			})
		).toBe('all_taxpayer');
		expect(
			detectFamilySplitMode({
				taxpayerAllocRaw: '0.00',
				spouseAllocRaw: '8550.00',
				poolCents: 855000n
			})
		).toBe('all_spouse');
		expect(
			detectFamilySplitMode({
				taxpayerAllocRaw: '4275.00',
				spouseAllocRaw: '4275.00',
				poolCents: 855000n
			})
		).toBe('half');
		expect(
			detectFamilySplitMode({
				taxpayerAllocRaw: '6000.00',
				spouseAllocRaw: '2550.00',
				poolCents: 855000n
			})
		).toBe('custom');
	});

	it('identifies excess strictly caused by the default 50/50 split', () => {
		expect(
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: 12,
				poolCents: 855000n,
				taxpayerTotalContribCents: 855000n,
				spouseTotalContribCents: 0n,
				taxpayerCatchUpCents: 0n,
				spouseCatchUpCents: 0n,
				taxpayerExcessCents: 427500n,
				spouseExcessCents: 0n
			})
		).toBe(true);

		expect(
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: 12,
				poolCents: 855000n,
				taxpayerTotalContribCents: 900000n,
				spouseTotalContribCents: 0n,
				taxpayerCatchUpCents: 0n,
				spouseCatchUpCents: 0n,
				taxpayerExcessCents: 472500n,
				spouseExcessCents: 0n
			})
		).toBe(false);

		expect(
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: 12,
				poolCents: 855000n,
				taxpayerTotalContribCents: 500000n,
				spouseTotalContribCents: 400000n,
				taxpayerCatchUpCents: 0n,
				spouseCatchUpCents: 0n,
				taxpayerExcessCents: 72500n,
				spouseExcessCents: 0n
			})
		).toBe(false);

		// With age 55+ $1,000 catch-up for both, $9,000 combined is within $10,550 pool+catchup.
		expect(
			isExcessCausedByFamilySplit({
				sharedFamilyMonths: 12,
				poolCents: 855000n,
				taxpayerTotalContribCents: 700000n,
				spouseTotalContribCents: 200000n,
				taxpayerCatchUpCents: 100000n,
				spouseCatchUpCents: 100000n,
				taxpayerExcessCents: 172500n,
				spouseExcessCents: 0n
			})
		).toBe(true);
	});

	it('recommends preset and builds atomic allocation fact pairs', () => {
		expect(
			recommendedFamilySplit({
				poolCents: 855000n,
				taxpayerTotalContribCents: 855000n,
				spouseTotalContribCents: 0n
			})
		).toEqual({ preset: 'all_taxpayer', taxpayerCents: 855000n, spouseCents: 0n });

		expect(
			recommendedFamilySplit({
				poolCents: 855000n,
				taxpayerTotalContribCents: 0n,
				spouseTotalContribCents: 500000n
			})
		).toEqual({ preset: 'all_spouse', taxpayerCents: 0n, spouseCents: 855000n });

		expect(
			recommendedFamilySplit({
				poolCents: 855000n,
				taxpayerTotalContribCents: 600000n,
				spouseTotalContribCents: 255000n
			})
		).toEqual({ preset: 'custom', taxpayerCents: 600000n, spouseCents: 255000n });

		expect(allocationFactPairs(855000n, 0n, true)).toEqual([
			['us.hsa.taxpayer.family_allocation', '8550.00'],
			['us.hsa.spouse.family_allocation', '0.00'],
			['us.hsa.taxpayer.is_family_allocation_confirmed', true],
			['us.hsa.spouse.is_family_allocation_confirmed', true]
		]);
	});
});
