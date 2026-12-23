const BOX_KEY_COLLATOR = new Intl.Collator('en', {
	numeric: true,
	sensitivity: 'base'
});

/**
 * Natural alphanumeric comparator for tax form box keys and fact IDs.
 *
 * Ensures numeric box prefixes sort in numeric order rather than JS object-key
 * order (e.g. `1 -> 2a -> 2b.taxable_not_determined -> 7 -> 7.ira_sep_simple -> 12 -> 16 -> payer`).
 */
export function compareBoxKeys(a: string, b: string): number {
	const primary = BOX_KEY_COLLATOR.compare(a, b);
	if (primary !== 0) return primary;
	return a < b ? -1 : a > b ? 1 : 0;
}

/**
 * Returns `[key, value]` entries sorted in natural alphanumeric order by key.
 */
export function sortBoxEntries<T>(record: Record<string, T>): [string, T][] {
	return Object.entries(record).sort(([a], [b]) => compareBoxKeys(a, b));
}
