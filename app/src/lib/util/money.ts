/**
 * Money utilities: parsing, formatting, and exact fixed-point integer arithmetic.
 *
 * House rule: No floats in tax math. Money is kept as exact decimal strings ("1234.56").
 * All calculations use BigInt cents internally.
 */

/**
 * Parses user input into a canonical decimal string with two decimal places ("1234.56").
 * Accepts "$1,234.56", "1234", "$1234", "1,234.5", ".50", "-500.00", etc.
 * Returns null if the string cannot be parsed as a valid money amount.
 */
export function parseMoney(input: string): string | null {
	if (!input) return null;
	const trimmed = input.trim();
	if (!trimmed) return null;

	// Strip currency symbols and whitespace
	let sanitized = trimmed.replace(/[$€£\s]/g, '');

	// Handle accounting negative format: (1234.56) -> -1234.56
	let isNegative = false;
	if (sanitized.startsWith('(') && sanitized.endsWith(')')) {
		isNegative = true;
		sanitized = sanitized.slice(1, -1).trim();
	} else if (sanitized.startsWith('-')) {
		isNegative = true;
		sanitized = sanitized.slice(1).trim();
	} else if (sanitized.startsWith('+')) {
		sanitized = sanitized.slice(1).trim();
	}

	// Remove thousands comma separators
	sanitized = sanitized.replace(/,/g, '');

	// Match integer and optional fractional part
	// Valid patterns: "123", "123.4", "123.45", ".45", "0"
	if (!/^(?:\d+|\d*\.\d{1,2})$/.test(sanitized)) {
		return null;
	}

	let [intPart, fracPart = ''] = sanitized.split('.');
	if (!intPart) intPart = '0';

	// Strip leading zeros unless "0"
	intPart = intPart.replace(/^0+(?=\d)/, '');

	// Pad or truncate fractional part to exactly 2 digits
	if (fracPart.length === 0) {
		fracPart = '00';
	} else if (fracPart.length === 1) {
		fracPart = fracPart + '0';
	} else if (fracPart.length > 2) {
		fracPart = fracPart.slice(0, 2);
	}

	// Handle -0.00
	if (isNegative && (intPart !== '0' || fracPart !== '00')) {
		return `-${intPart}.${fracPart}`;
	}
	return `${intPart}.${fracPart}`;
}

/**
 * Converts a canonical decimal string ("1234.56" or "-207.00") to integer cents.
 */
export function moneyToCents(amount: string): bigint {
	const parsed = parseMoney(amount);
	if (!parsed) return 0n;

	const isNeg = parsed.startsWith('-');
	const raw = isNeg ? parsed.slice(1) : parsed;
	const [intPart, fracPart] = raw.split('.');
	const cents = BigInt(intPart) * 100n + BigInt(fracPart);
	return isNeg ? -cents : cents;
}

/**
 * Converts integer cents to a canonical decimal string ("1234.56").
 */
export function centsToMoney(cents: bigint): string {
	const isNeg = cents < 0n;
	const absCents = isNeg ? -cents : cents;
	const dollars = absCents / 100n;
	const rem = absCents % 100n;
	const remStr = rem < 10n ? `0${rem}` : `${rem}`;
	return `${isNeg ? '-' : ''}${dollars}.${remStr}`;
}

/**
 * Exact addition of two decimal money strings.
 */
export function addMoney(a: string, b: string): string {
	const centsA = moneyToCents(a);
	const centsB = moneyToCents(b);
	return centsToMoney(centsA + centsB);
}

/**
 * Exact subtraction of two decimal money strings (a - b).
 */
export function subMoney(a: string, b: string): string {
	const centsA = moneyToCents(a);
	const centsB = moneyToCents(b);
	return centsToMoney(centsA - centsB);
}

export interface FormatMoneyOptions {
	showSign?: boolean; // prepend + for positive numbers
	showCents?: boolean; // defaults to true
	currencySymbol?: string; // defaults to "$"
}

/**
 * Formats a decimal money string for display, e.g. "$1,234.56" or "+$718.00".
 */
export function formatMoney(
	value: string | null | undefined,
	options: FormatMoneyOptions = {}
): string {
	if (value === null || value === undefined || value === '') {
		return options.currencySymbol ?? '$' + '0.00';
	}

	const parsed = parseMoney(value);
	if (!parsed) return value; // Return as-is if unparseable

	const isNeg = parsed.startsWith('-');
	const absValue = isNeg ? parsed.slice(1) : parsed;
	const [intPart, fracPart] = absValue.split('.');

	// Add thousands separators
	const withCommas = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, ',');
	const symbol = options.currencySymbol ?? '$';

	let formattedNumber = withCommas;
	if (options.showCents !== false) {
		formattedNumber += `.${fracPart}`;
	}

	if (isNeg) {
		return `-${symbol}${formattedNumber}`;
	}
	if (options.showSign && (intPart !== '0' || fracPart !== '00')) {
		return `+${symbol}${formattedNumber}`;
	}
	return `${symbol}${formattedNumber}`;
}
