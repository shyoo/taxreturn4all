import { centsToMoney, moneyToCents } from '../util/money';

/**
 * Annual statutory HSA family contribution limit in cents (BigInt, no float math).
 * - TY2025: $8,550.00 (Rev. Proc. 2024-25 §2.01(1); IRS Form 8889 Instructions p.4)
 * - TY2026: $8,750.00 (Rev. Proc. 2025-19 §2.01)
 */
export function annualHsaFamilyLimitCents(taxYear: number): bigint {
	return taxYear >= 2026 ? 875000n : 855000n;
}

export interface SharedHsaFamilyPoolInput {
	taxYear: number;
	taxpayerMonths: readonly (string | null | undefined)[];
	spouseMonths: readonly (string | null | undefined)[];
	taxpayerLastMonthRule?: boolean;
	spouseLastMonthRule?: boolean;
}

export interface SharedHsaFamilyPool {
	sharedFamilyMonths: number;
	asymmetric: boolean;
	poolCents: bigint;
	halfTaxpayerCents: bigint;
	halfSpouseCents: bigint;
	lastMonthApplied: boolean;
}

function isEligibleCoverage(v: string | null | undefined): boolean {
	return v === 'self_only' || v === 'family';
}

function normalizeCoverage(v: string | null | undefined): string | null {
	if (typeof v !== 'string') return null;
	const norm = v.trim().toLowerCase();
	if (norm === 'self') return 'self_only';
	if (norm === 'self_only' || norm === 'family' || norm === 'none') return norm;
	return null;
}

/**
 * Computes the shared IRS Form 8889 Line 6 family contribution pool across 12 monthly slots.
 * Uses exact BigInt integer arithmetic only (no floating point).
 */
export function computeSharedHsaFamilyPool(input: SharedHsaFamilyPoolInput): SharedHsaFamilyPool {
	const annualLimit = annualHsaFamilyLimitCents(input.taxYear);
	let sharedFamilyMonths = 0;
	let asymmetric = false;

	for (let i = 0; i < 12; i++) {
		const tp = normalizeCoverage(input.taxpayerMonths[i]);
		const sp = normalizeCoverage(input.spouseMonths[i]);
		const tpElig = isEligibleCoverage(tp);
		const spElig = isEligibleCoverage(sp);
		const anyFamily = tp === 'family' || sp === 'family';

		if (anyFamily && tp !== null && sp !== null && tpElig !== spElig) {
			asymmetric = true;
		}
		if (tpElig && spElig && anyFamily) {
			sharedFamilyMonths += 1;
		}
	}

	const decTp = normalizeCoverage(input.taxpayerMonths[11]);
	const decSp = normalizeCoverage(input.spouseMonths[11]);
	const lastMonthApplied = Boolean(
		input.taxpayerLastMonthRule &&
			input.spouseLastMonthRule &&
			isEligibleCoverage(decTp) &&
			isEligibleCoverage(decSp) &&
			(decTp === 'family' || decSp === 'family')
	);

	let poolCents = 0n;
	if (sharedFamilyMonths > 0) {
		if (sharedFamilyMonths >= 12 || lastMonthApplied) {
			poolCents = annualLimit;
		} else {
			poolCents = (((annualLimit * BigInt(sharedFamilyMonths)) / 12n + 50n) / 100n) * 100n;
		}
	}

	const halfTaxpayerCents = poolCents / 2n;
	const halfSpouseCents = poolCents - halfTaxpayerCents;

	return {
		sharedFamilyMonths,
		asymmetric,
		poolCents,
		halfTaxpayerCents,
		halfSpouseCents,
		lastMonthApplied
	};
}

export type FamilySplitMode = 'default_half' | 'all_taxpayer' | 'half' | 'all_spouse' | 'custom';

export function parseOptionalMoneyCents(raw: unknown): bigint | null {
	if (raw === null || raw === undefined) return null;
	if (typeof raw === 'string') {
		const trimmed = raw.trim();
		if (!trimmed) return null;
		return moneyToCents(trimmed);
	}
	return null;
}

export function detectFamilySplitMode(params: {
	taxpayerAllocRaw: unknown;
	spouseAllocRaw: unknown;
	poolCents: bigint;
}): FamilySplitMode {
	const tp = parseOptionalMoneyCents(params.taxpayerAllocRaw);
	const sp = parseOptionalMoneyCents(params.spouseAllocRaw);
	if (tp === null && sp === null) return 'default_half';
	if (tp !== null && sp !== null) {
		if (tp === params.poolCents && sp === 0n) return 'all_taxpayer';
		if (tp === 0n && sp === params.poolCents) return 'all_spouse';
		const halfTp = params.poolCents / 2n;
		const halfSp = params.poolCents - halfTp;
		if (tp === halfTp && sp === halfSp) return 'half';
	}
	return 'custom';
}

export interface ExcessBySplitInput {
	sharedFamilyMonths: number;
	poolCents: bigint;
	taxpayerTotalContribCents: bigint;
	spouseTotalContribCents: bigint;
	taxpayerCatchUpCents: bigint;
	spouseCatchUpCents: bigint;
	taxpayerExcessCents: bigint;
	spouseExcessCents: bigint;
}

/**
 * Returns true when reported HSA excess contributions are strictly caused by the
 * default 50/50 spousal split rather than genuinely exceeding the shared family pool.
 */
export function isExcessCausedByFamilySplit(input: ExcessBySplitInput): boolean {
	if (input.sharedFamilyMonths <= 0) return false;
	const totalExcess = input.taxpayerExcessCents + input.spouseExcessCents;
	if (totalExcess <= 0n) return false;

	const maxCombined = input.poolCents + input.taxpayerCatchUpCents + input.spouseCatchUpCents;
	const combinedContrib = input.taxpayerTotalContribCents + input.spouseTotalContribCents;
	if (combinedContrib > maxCombined) return false;

	if (input.taxpayerTotalContribCents > input.poolCents + input.taxpayerCatchUpCents) return false;
	if (input.spouseTotalContribCents > input.poolCents + input.spouseCatchUpCents) return false;

	return true;
}

export function recommendedFamilySplit(params: {
	poolCents: bigint;
	taxpayerTotalContribCents: bigint;
	spouseTotalContribCents: bigint;
}): { preset: 'all_taxpayer' | 'all_spouse' | 'custom'; taxpayerCents: bigint; spouseCents: bigint } {
	const tp = params.taxpayerTotalContribCents > 0n ? params.taxpayerTotalContribCents : 0n;
	const sp = params.spouseTotalContribCents > 0n ? params.spouseTotalContribCents : 0n;

	if (tp > 0n && sp === 0n) {
		return { preset: 'all_taxpayer', taxpayerCents: params.poolCents, spouseCents: 0n };
	}
	if (sp > 0n && tp === 0n) {
		return { preset: 'all_spouse', taxpayerCents: 0n, spouseCents: params.poolCents };
	}
	const tpShare = tp <= params.poolCents ? tp : params.poolCents;
	return {
		preset: 'custom',
		taxpayerCents: tpShare,
		spouseCents: params.poolCents - tpShare
	};
}

export function allocationFactPairs(
	taxpayerCents: bigint,
	spouseCents: bigint,
	confirmed = true
): [string, string | boolean][] {
	return [
		['us.hsa.taxpayer.family_allocation', centsToMoney(taxpayerCents)],
		['us.hsa.spouse.family_allocation', centsToMoney(spouseCents)],
		['us.hsa.taxpayer.is_family_allocation_confirmed', confirmed],
		['us.hsa.spouse.is_family_allocation_confirmed', confirmed]
	];
}
