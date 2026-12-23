import type { YearOverYearLine, YoyCategory } from '../engine/types';
import { formatMoney, moneyToCents } from './money';

export const YOY_CATEGORY_ORDER: YoyCategory[] = [
	'income',
	'deductions',
	'tax_and_credits',
	'payments',
	'state'
];

export const YOY_CATEGORY_LABELS: Record<YoyCategory, string> = {
	income: 'Income',
	deductions: 'Deductions',
	tax_and_credits: 'Tax & Credits',
	payments: 'Payments & Withholding',
	state: 'State'
};

/** Formats a YoY value cell, returning "—" when missing (null/empty). */
export function formatYoyValue(value: string | null | undefined): string {
	if (value === null || value === undefined || value.trim() === '') {
		return '—';
	}
	return formatMoney(value);
}

/** Formats a signed YoY delta cell ("+$1,234.56", "-$500.00", "$0.00", or "—" when null). */
export function formatYoyDelta(delta: string | null | undefined): string {
	if (delta === null || delta === undefined || delta.trim() === '') {
		return '—';
	}
	return formatMoney(delta, { showSign: true });
}

/** Classifies a YoY delta for visual styling. */
export function yoyDeltaSign(delta: string | null | undefined): 'positive' | 'negative' | 'zero' | 'missing' {
	if (delta === null || delta === undefined || delta.trim() === '') {
		return 'missing';
	}
	const cents = moneyToCents(delta);
	if (cents > 0n) return 'positive';
	if (cents < 0n) return 'negative';
	return 'zero';
}

/** Groups YoY lines in canonical category order, omitting empty categories. */
export function groupYoyLines(lines: YearOverYearLine[]): Array<{
	category: YoyCategory;
	label: string;
	lines: YearOverYearLine[];
}> {
	const buckets = new Map<YoyCategory, YearOverYearLine[]>();
	for (const line of lines) {
		const list = buckets.get(line.category);
		if (list) {
			list.push(line);
		} else {
			buckets.set(line.category, [line]);
		}
	}
	return YOY_CATEGORY_ORDER.filter((cat) => (buckets.get(cat)?.length ?? 0) > 0).map((cat) => ({
		category: cat,
		label: YOY_CATEGORY_LABELS[cat],
		lines: buckets.get(cat) ?? []
	}));
}
