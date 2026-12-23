import type { FactId, FactValue, RentalDepreciationHistory } from '../../engine/types';
import { centsToMoney, moneyToCents } from '../../util/money';

/**
 * IRS Pub 946 (2025) Table A-6 — 27.5-year GDS residential rental real property,
 * Year 1 mid-month convention percentages expressed in thousandths of a percent
 * (divide by 100_000 to get the decimal rate; matches `t4a-fed-2025/params.toml`).
 */
export const GDS_27_5_Y1_BPS: readonly bigint[] = [
	3485n, // Jan (3.485%)
	3182n, // Feb (3.182%)
	2879n, // Mar (2.879%)
	2576n, // Apr (2.576%)
	2273n, // May (2.273%)
	1970n, // Jun (1.970%)
	1667n, // Jul (1.667%)
	1364n, // Aug (1.364%)
	1061n, // Sep (1.061%)
	758n, // Oct (0.758%)
	455n, // Nov (0.455%)
	152n // Dec (0.152%)
];

export const MONTH_NAMES: readonly string[] = [
	'January',
	'February',
	'March',
	'April',
	'May',
	'June',
	'July',
	'August',
	'September',
	'October',
	'November',
	'December'
];

export interface RentalBasisInput {
	purchasePrice: string;
	landValue: string;
	capitalImprovements: string;
	convertedFromPersonal: boolean;
	fmvAtConversion: string;
	landFmvAtConversion: string;
}

export interface RentalBasisResult {
	purchasePriceCents: bigint;
	landValueCents: bigint;
	improvementsCents: bigint;
	costBasisCents: bigint;
	fmvBuildingCents: bigint;
	buildingBasisCents: bigint;
	limitedByFmv: boolean;
	landExceedsCost: boolean;
	landExceedsFmv: boolean;
}

export interface RentalDepreciationInput extends RentalBasisInput {
	purchaseDate: string;
	placedInServiceYear: number | null;
	placedInServiceMonth: number | null;
	isForeign: boolean;
	priorDepreciation: string;
	notes: string;
}

/** Exact integer-cent multiplication rounded half away from zero to cents, then whole dollars. */
function mulRatioRoundDollars(cents: bigint, num: bigint, den: bigint): bigint {
	if (cents <= 0n || num <= 0n || den <= 0n) return 0n;
	// Round to cents first (matching Money::mul_rate), then to whole dollars (matching .round_dollars())
	const scaledCents = (cents * num + den / 2n) / den;
	const dollars = (scaledCents + 50n) / 100n;
	return dollars * 100n;
}

function maxBigInt(a: bigint, b: bigint): bigint {
	return a >= b ? a : b;
}

function minBigInt(a: bigint, b: bigint): bigint {
	return a <= b ? a : b;
}

/**
 * Computes depreciable residential building basis (excluding land) in exact integer cents.
 *
 * Citations:
 * - `irs.p527.2025`, pp. 8–11 (Separating land from building cost basis; capital improvements)
 * - `irs.p527.2025`, p. 16 (Property converted from personal use: lesser of adjusted basis or FMV)
 */
export function computeRentalBuildingBasis(input: RentalBasisInput): RentalBasisResult {
	const purchasePriceCents = maxBigInt(0n, moneyToCents(input.purchasePrice));
	const landValueCents = maxBigInt(0n, moneyToCents(input.landValue));
	const improvementsCents = maxBigInt(0n, moneyToCents(input.capitalImprovements));

	const landExceedsCost = purchasePriceCents > 0n && landValueCents > purchasePriceCents;
	const costBasisCents = maxBigInt(0n, purchasePriceCents - landValueCents + improvementsCents);

	let fmvBuildingCents = 0n;
	let landExceedsFmv = false;
	let buildingBasisCents = costBasisCents;
	let limitedByFmv = false;

	if (input.convertedFromPersonal) {
		const fmvTotal = maxBigInt(0n, moneyToCents(input.fmvAtConversion));
		const fmvLand = maxBigInt(0n, moneyToCents(input.landFmvAtConversion));
		if (fmvTotal > 0n) {
			landExceedsFmv = fmvLand > fmvTotal;
			fmvBuildingCents = maxBigInt(0n, fmvTotal - fmvLand);
			if (fmvBuildingCents < costBasisCents && !landExceedsFmv) {
				buildingBasisCents = fmvBuildingCents;
				limitedByFmv = true;
			}
		}
	}

	return {
		purchasePriceCents,
		landValueCents,
		improvementsCents,
		costBasisCents,
		fmvBuildingCents,
		buildingBasisCents,
		limitedByFmv,
		landExceedsCost,
		landExceedsFmv
	};
}

export interface DepreciationPreview {
	deductionCents: bigint;
	requiresForm4562: boolean;
	methodLabel: string;
	formulaNote: string;
}

/**
 * Computes current-year Schedule E Line 18 depreciation deduction in exact integer cents,
 * matching `t4a-fed-2025` / `t4a-fed-2026` (`f4562.rs`, `sche.rs`, and `rental_depreciation.rs`).
 */
export function computeCurrentYearDepreciationCents(params: {
	buildingBasisCents: bigint;
	placedYear: number | null;
	placedMonth: number | null;
	taxYear: number;
	isForeign: boolean;
	priorDepreciationCents: bigint;
}): DepreciationPreview {
	const { buildingBasisCents, placedYear, placedMonth, taxYear, isForeign } = params;
	const priorCents = maxBigInt(0n, params.priorDepreciationCents);
	const isPre2018Foreign = isForeign && placedYear !== null && placedYear < 2018;
	const minYear = isForeign ? 1987 : 1998;
	const methodLabel = isForeign
		? isPre2018Foreign
			? '40-yr ADS (foreign, pre-2018)'
			: '30-yr ADS (foreign)'
		: '27.5-yr GDS (U.S.)';

	if (
		buildingBasisCents <= 0n ||
		placedYear === null ||
		placedYear < minYear ||
		placedYear > taxYear ||
		placedMonth === null ||
		placedMonth < 1 ||
		placedMonth > 12
	) {
		return {
			deductionCents: 0n,
			requiresForm4562: false,
			methodLabel,
			formulaNote: 'Enter building basis and placed-in-service month/year to calculate.'
		};
	}

	if (isForeign) {
		const recoveryYears = isPre2018Foreign ? 40n : 30n;
		const totalHalfMonths = recoveryYears * 24n;
		const y1HalfMonths = BigInt(2 * (12 - placedMonth) + 1);
		if (placedYear === taxYear) {
			const ded = mulRatioRoundDollars(buildingBasisCents, y1HalfMonths, totalHalfMonths);
			return {
				deductionCents: ded,
				requiresForm4562: true,
				methodLabel,
				formulaNote: `Year 1 mid-month (${y1HalfMonths}/${totalHalfMonths} of building basis) · Form 4562 required`
			};
		}
		const opening = maxBigInt(0n, buildingBasisCents - priorCents);
		const elapsed = y1HalfMonths + 24n * BigInt(taxYear - placedYear - 1);
		const remaining = totalHalfMonths - elapsed;
		if (remaining <= 0n || opening <= 0n) {
			return {
				deductionCents: 0n,
				requiresForm4562: false,
				methodLabel,
				formulaNote: 'Fully depreciated.'
			};
		}
		const raw = mulRatioRoundDollars(opening, 24n, remaining);
		const ded = minBigInt(opening, raw);
		return {
			deductionCents: ded,
			requiresForm4562: false,
			methodLabel,
			formulaNote: `Opening basis × (24 / ${remaining} remaining half-months) · No Form 4562 needed`
		};
	}

	// Domestic 27.5-year GDS
	if (placedYear === taxYear) {
		const bps = GDS_27_5_Y1_BPS[placedMonth - 1];
		const ded = mulRatioRoundDollars(buildingBasisCents, bps, 100_000n);
		const pctWhole = bps / 1000n;
		const pctFrac = String(bps % 1000n).padStart(3, '0');
		return {
			deductionCents: ded,
			requiresForm4562: true,
			methodLabel,
			formulaNote: `IRS Table A-6 Year 1 (${MONTH_NAMES[placedMonth - 1]}: ${pctWhole}.${pctFrac}%) · Form 4562 required`
		};
	}

	const ded = mulRatioRoundDollars(buildingBasisCents, 2n, 55n);
	return {
		deductionCents: ded,
		requiresForm4562: false,
		methodLabel,
		formulaNote: 'Full year (building basis ÷ 27.5 years) · No Form 4562 needed'
	};
}

/**
 * Estimates cumulative prior straight-line depreciation taken before `taxYear`
 * (Year 1 mid-month + full intervening years, capped at `buildingBasisCents`).
 */
export function estimatePriorDepreciationCents(params: {
	buildingBasisCents: bigint;
	placedYear: number | null;
	placedMonth: number | null;
	taxYear: number;
	isForeign: boolean;
}): bigint {
	const { buildingBasisCents, placedYear, placedMonth, taxYear, isForeign } = params;
	const minYear = isForeign ? 1987 : 1998;
	if (
		buildingBasisCents <= 0n ||
		placedYear === null ||
		placedYear < minYear ||
		placedYear >= taxYear ||
		placedMonth === null ||
		placedMonth < 1 ||
		placedMonth > 12
	) {
		return 0n;
	}

	let total = 0n;
	if (isForeign) {
		const recoveryYears = placedYear < 2018 ? 40n : 30n;
		const totalHalfMonths = recoveryYears * 24n;
		const y1HalfMonths = BigInt(2 * (12 - placedMonth) + 1);
		total += mulRatioRoundDollars(buildingBasisCents, y1HalfMonths, totalHalfMonths);
		const fullYears = taxYear - placedYear - 1;
		if (fullYears > 0) {
			const annual = mulRatioRoundDollars(buildingBasisCents, 1n, recoveryYears);
			total += annual * BigInt(fullYears);
		}
	} else {
		const bps = GDS_27_5_Y1_BPS[placedMonth - 1];
		total += mulRatioRoundDollars(buildingBasisCents, bps, 100_000n);
		const fullYears = taxYear - placedYear - 1;
		if (fullYears > 0) {
			const annual = mulRatioRoundDollars(buildingBasisCents, 2n, 55n);
			total += annual * BigInt(fullYears);
		}
	}

	return minBigInt(buildingBasisCents, total);
}

/**
 * Builds the fact patch for `us.rental.property.<p>.*` and Year-1 `us.f4562.sche.<p>.*`
 * when saving from `RentalDepreciationModal`.
 */
export function buildRentalDepreciationFactPatch(
	propertyIndex: number,
	input: RentalDepreciationInput,
	taxYear: number
): [FactId, FactValue | null][] {
	const pref = `us.rental.property.${propertyIndex}`;
	const f4562 = `us.f4562.sche.${propertyIndex}`;
	const basis = computeRentalBuildingBasis(input);
	const basisMoney = centsToMoney(basis.buildingBasisCents);
	const priorCents =
		input.placedInServiceYear !== null && input.placedInServiceYear === taxYear
			? 0n
			: maxBigInt(0n, moneyToCents(input.priorDepreciation));
	const priorMoney = centsToMoney(priorCents);
	const isYear1 =
		basis.buildingBasisCents > 0n &&
		input.placedInServiceYear === taxYear &&
		input.placedInServiceMonth !== null &&
		input.placedInServiceMonth >= 1 &&
		input.placedInServiceMonth <= 12;

	const patch: [FactId, FactValue | null][] = [
		[`${pref}.is_foreign`, input.isForeign],
		[`${pref}.building_basis`, basisMoney],
		[`${pref}.placed_in_service_year`, input.placedInServiceYear],
		[`${pref}.placed_in_service_month`, input.placedInServiceMonth],
		[`${pref}.prior_depreciation`, priorMoney],
		// Clear manual/override values so the computed depreciation drives Line 18 cleanly.
		[`${pref}.l18_user`, null],
		[`${pref}.depreciation_override`, null]
	];

	if (isYear1 && !input.isForeign) {
		patch.push(
			[`${f4562}.gds.l19i.basis`, basisMoney],
			[`${f4562}.gds.l19i.placed_in_service_month`, input.placedInServiceMonth],
			[`${f4562}.ads.l20c.basis`, null],
			[`${f4562}.ads.l20c.placed_in_service_month`, null]
		);
	} else if (isYear1 && input.isForeign) {
		patch.push(
			[`${f4562}.gds.l19i.basis`, null],
			[`${f4562}.gds.l19i.placed_in_service_month`, null],
			[`${f4562}.ads.l20c.basis`, basisMoney],
			[`${f4562}.ads.l20c.placed_in_service_month`, input.placedInServiceMonth]
		);
	} else {
		patch.push(
			[`${f4562}.gds.l19i.basis`, null],
			[`${f4562}.gds.l19i.placed_in_service_month`, null],
			[`${f4562}.ads.l20c.basis`, null],
			[`${f4562}.ads.l20c.placed_in_service_month`, null]
		);
	}

	return patch;
}

/** Builds the persistent `RentalDepreciationHistory` record saved in `.t4a` carryover history. */
export function buildRentalDepreciationHistory(
	propertyIndex: number,
	input: RentalDepreciationInput,
	taxYear: number
): RentalDepreciationHistory {
	const basis = computeRentalBuildingBasis(input);
	const priorCents =
		input.placedInServiceYear !== null && input.placedInServiceYear === taxYear
			? 0n
			: maxBigInt(0n, moneyToCents(input.priorDepreciation));
	const trimmedDate = input.purchaseDate.trim();
	const trimmedNotes = input.notes.trim();
	return {
		property_index: propertyIndex,
		purchase_date: trimmedDate || null,
		purchase_price: centsToMoney(basis.purchasePriceCents),
		land_value: centsToMoney(basis.landValueCents),
		capital_improvements: centsToMoney(basis.improvementsCents),
		converted_from_personal: input.convertedFromPersonal,
		fmv_at_conversion: input.convertedFromPersonal
			? centsToMoney(maxBigInt(0n, moneyToCents(input.fmvAtConversion)))
			: '0.00',
		land_fmv_at_conversion: input.convertedFromPersonal
			? centsToMoney(maxBigInt(0n, moneyToCents(input.landFmvAtConversion)))
			: '0.00',
		building_basis: centsToMoney(basis.buildingBasisCents),
		placed_in_service_year: input.placedInServiceYear,
		placed_in_service_month: input.placedInServiceMonth,
		is_foreign: input.isForeign,
		prior_depreciation: centsToMoney(priorCents),
		notes: trimmedNotes || null
	};
}

/** Clears all modal-managed depreciation facts for one rental property. */
export function buildClearRentalDepreciationFactPatch(
	propertyIndex: number
): [FactId, FactValue | null][] {
	const pref = `us.rental.property.${propertyIndex}`;
	const f4562 = `us.f4562.sche.${propertyIndex}`;
	return [
		[`${pref}.building_basis`, null],
		[`${pref}.placed_in_service_year`, null],
		[`${pref}.placed_in_service_month`, null],
		[`${pref}.prior_depreciation`, null],
		[`${pref}.l18_user`, null],
		[`${pref}.depreciation_override`, null],
		[`${f4562}.gds.l19i.basis`, null],
		[`${f4562}.gds.l19i.placed_in_service_month`, null],
		[`${f4562}.ads.l20c.basis`, null],
		[`${f4562}.ads.l20c.placed_in_service_month`, null]
	];
}

/** Parses `MM/DD/YYYY`, `YYYY-MM-DD`, or `YYYY-MM` into `{ year, month }` if valid. */
export function parseYearMonth(dateStr: string): { year: number; month: number } | null {
	const trimmed = dateStr.trim();
	const usMatch = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(trimmed);
	if (usMatch) {
		const month = Number(usMatch[1]);
		const day = Number(usMatch[2]);
		const year = Number(usMatch[3]);
		if (year < 1900 || year > 2100 || month < 1 || month > 12 || day < 1 || day > 31) return null;
		return { year, month };
	}
	const match = /^(\d{4})-(\d{2})(?:-\d{2})?$/.exec(trimmed);
	if (!match) return null;
	const year = Number(match[1]);
	const month = Number(match[2]);
	if (year < 1900 || year > 2100 || month < 1 || month > 12) return null;
	return { year, month };
}

/** Formats canonical ISO `YYYY-MM-DD` as `MM/DD/YYYY` for display; passes other strings through. */
export function formatDateForDisplay(dateStr: string): string {
	const trimmed = dateStr.trim();
	const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(trimmed);
	if (!match) return trimmed;
	return `${match[2]}/${match[3]}/${match[1]}`;
}

/** Normalizes `MM/DD/YYYY` into canonical ISO `YYYY-MM-DD` for persistence; passes other strings through. */
export function normalizeDateToIso(dateStr: string): string {
	const trimmed = dateStr.trim();
	const match = /^(\d{1,2})\/(\d{1,2})\/(\d{4})$/.exec(trimmed);
	if (!match) return trimmed;
	const mm = match[1].padStart(2, '0');
	const dd = match[2].padStart(2, '0');
	const yyyy = match[3];
	const month = Number(mm);
	const day = Number(dd);
	const year = Number(yyyy);
	if (year < 1900 || year > 2100 || month < 1 || month > 12 || day < 1 || day > 31) return trimmed;
	return `${yyyy}-${mm}-${dd}`;
}
