import { describe, expect, it } from 'vitest';
import {
	buildClearRentalDepreciationFactPatch,
	buildRentalDepreciationFactPatch,
	buildRentalDepreciationHistory,
	computeCurrentYearDepreciationCents,
	computeRentalBuildingBasis,
	estimatePriorDepreciationCents,
	formatDateForDisplay,
	normalizeDateToIso,
	parseYearMonth
} from './rentalDepreciation';

describe('rentalDepreciation helpers', () => {
	it('computes domestic building basis and caps on FMV for personal-home conversion', () => {
		const standard = computeRentalBuildingBasis({
			purchasePrice: '400000',
			landValue: '125000',
			capitalImprovements: '10000',
			convertedFromPersonal: false,
			fmvAtConversion: '',
			landFmvAtConversion: ''
		});
		expect(standard.buildingBasisCents).toBe(28_500_000n);
		expect(standard.limitedByFmv).toBe(false);
		expect(standard.landExceedsCost).toBe(false);

		const converted = computeRentalBuildingBasis({
			purchasePrice: '500000',
			landValue: '100000',
			capitalImprovements: '0',
			convertedFromPersonal: true,
			fmvAtConversion: '420000',
			landFmvAtConversion: '100000'
		});
		expect(converted.costBasisCents).toBe(40_000_000n);
		expect(converted.fmvBuildingCents).toBe(32_000_000n);
		expect(converted.buildingBasisCents).toBe(32_000_000n);
		expect(converted.limitedByFmv).toBe(true);

		const invalidLand = computeRentalBuildingBasis({
			purchasePrice: '200000',
			landValue: '250000',
			capitalImprovements: '0',
			convertedFromPersonal: false,
			fmvAtConversion: '',
			landFmvAtConversion: ''
		});
		expect(invalidLand.landExceedsCost).toBe(true);
		expect(invalidLand.buildingBasisCents).toBe(0n);
	});

	it('matches IRS Table A-6 Year 1 ($3,751) and full-year 27.5-yr GDS ($10,000)', () => {
		const y1 = computeCurrentYearDepreciationCents({
			buildingBasisCents: 27_500_000n,
			placedYear: 2025,
			placedMonth: 8,
			taxYear: 2025,
			isForeign: false,
			priorDepreciationCents: 0n
		});
		expect(y1.deductionCents).toBe(375_100n);
		expect(y1.requiresForm4562).toBe(true);

		const y2 = computeCurrentYearDepreciationCents({
			buildingBasisCents: 27_500_000n,
			placedYear: 2025,
			placedMonth: 8,
			taxYear: 2026,
			isForeign: false,
			priorDepreciationCents: 375_100n
		});
		expect(y2.deductionCents).toBe(1_000_000n);
		expect(y2.requiresForm4562).toBe(false);
	});

	it('computes foreign 30-year ADS Year 1 and subsequent-year deductions', () => {
		const y1 = computeCurrentYearDepreciationCents({
			buildingBasisCents: 36_000_000n,
			placedYear: 2025,
			placedMonth: 7,
			taxYear: 2025,
			isForeign: true,
			priorDepreciationCents: 0n
		});
		// 2*(12-7)+1 = 11 half-months; 360,000 * 11 / 720 = 5,500
		expect(y1.deductionCents).toBe(550_000n);
		expect(y1.requiresForm4562).toBe(true);

		const y2 = computeCurrentYearDepreciationCents({
			buildingBasisCents: 36_000_000n,
			placedYear: 2025,
			placedMonth: 7,
			taxYear: 2026,
			isForeign: true,
			priorDepreciationCents: 550_000n
		});
		// Opening 354,500 * 24 / (720 - 11 = 709) = 12,000
		expect(y2.deductionCents).toBe(1_200_000n);
		expect(y2.requiresForm4562).toBe(false);
	});

	it('computes pre-2018 foreign 40-year ADS deductions and prior estimates', () => {
		const est = estimatePriorDepreciationCents({
			buildingBasisCents: 48_000_000n,
			placedYear: 2016,
			placedMonth: 8,
			taxYear: 2025,
			isForeign: true
		});
		// 2016 Aug = 9/960 * 480,000 = 4,500; 8 full years * 12,000 = 96,000 -> total 100,500
		expect(est).toBe(10_050_000n);

		const res = computeCurrentYearDepreciationCents({
			buildingBasisCents: 48_000_000n,
			placedYear: 2016,
			placedMonth: 8,
			taxYear: 2025,
			isForeign: true,
			priorDepreciationCents: est
		});
		expect(res.deductionCents).toBe(1_200_000n);
		expect(res.methodLabel).toBe('40-yr ADS (foreign, pre-2018)');
		expect(res.requiresForm4562).toBe(false);
	});

	it('estimates prior depreciation for earlier placement years', () => {
		const est = estimatePriorDepreciationCents({
			buildingBasisCents: 27_500_000n,
			placedYear: 2023,
			placedMonth: 8,
			taxYear: 2025,
			isForeign: false
		});
		// 2023 Year 1 ($3,751) + 2024 full year ($10,000) = $13,751
		expect(est).toBe(1_375_100n);
	});

	it('emits Form 4562 facts in Year 1 only and clears them in subsequent years', () => {
		const base = {
			purchaseDate: '2025-08-01',
			purchasePrice: '400000',
			landValue: '125000',
			capitalImprovements: '',
			convertedFromPersonal: false,
			fmvAtConversion: '',
			landFmvAtConversion: '',
			placedInServiceYear: 2025,
			placedInServiceMonth: 8,
			isForeign: false,
			priorDepreciation: '5000',
			notes: 'Closing statement'
		};

		const patchY1 = Object.fromEntries(buildRentalDepreciationFactPatch(0, base, 2025));
		expect(patchY1['us.rental.property.0.building_basis']).toBe('275000.00');
		expect(patchY1['us.rental.property.0.prior_depreciation']).toBe('0.00');
		expect(patchY1['us.f4562.sche.0.gds.l19i.basis']).toBe('275000.00');
		expect(patchY1['us.f4562.sche.0.gds.l19i.placed_in_service_month']).toBe(8);
		expect(patchY1['us.rental.property.0.l18_user']).toBeNull();

		const patchY2 = Object.fromEntries(
			buildRentalDepreciationFactPatch(0, { ...base, priorDepreciation: '3751' }, 2026)
		);
		expect(patchY2['us.rental.property.0.prior_depreciation']).toBe('3751.00');
		expect(patchY2['us.f4562.sche.0.gds.l19i.basis']).toBeNull();

		const hist = buildRentalDepreciationHistory(0, base, 2025);
		expect(hist.purchase_price).toBe('400000.00');
		expect(hist.land_value).toBe('125000.00');
		expect(hist.building_basis).toBe('275000.00');
		expect(hist.purchase_date).toBe('2025-08-01');
		expect(hist.prior_depreciation).toBe('0.00');

		const cleared = Object.fromEntries(buildClearRentalDepreciationFactPatch(1));
		expect(cleared['us.rental.property.1.building_basis']).toBeNull();
		expect(cleared['us.f4562.sche.1.gds.l19i.basis']).toBeNull();
	});

	it('parses and converts MM/DD/YYYY and YYYY-MM-DD purchase dates cleanly', () => {
		expect(parseYearMonth('2025-08-01')).toEqual({ year: 2025, month: 8 });
		expect(parseYearMonth('08/01/2025')).toEqual({ year: 2025, month: 8 });
		expect(parseYearMonth('2021-12')).toEqual({ year: 2021, month: 12 });
		expect(parseYearMonth('2025-13-01')).toBeNull();
		expect(parseYearMonth('invalid')).toBeNull();
		expect(formatDateForDisplay('2025-08-01')).toBe('08/01/2025');
		expect(normalizeDateToIso('08/01/2025')).toBe('2025-08-01');
		expect(normalizeDateToIso('8/5/2024')).toBe('2024-08-05');
	});
});
