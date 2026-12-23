/**
 * Pure manual date parsing and formatting helpers (Greogrian calendar, no Date.parse quirks).
 * Canonical storage format matches Rust `Value::Date`: "YYYY-MM-DD".
 */

function isLeapYear(year: number): boolean {
	return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
}

function daysInMonth(year: number, month: number): number {
	switch (month) {
		case 2:
			return isLeapYear(year) ? 29 : 28;
		case 4:
		case 6:
		case 9:
		case 11:
			return 30;
		default:
			return 31;
	}
}

function toIsoDate(year: number, month: number, day: number): string | null {
	if (!Number.isInteger(year) || !Number.isInteger(month) || !Number.isInteger(day)) {
		return null;
	}
	if (year < 1850 || year > 2100 || month < 1 || month > 12 || day < 1) {
		return null;
	}
	if (day > daysInMonth(year, month)) {
		return null;
	}
	return `${String(year).padStart(4, '0')}-${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
}

/**
 * Parses a user-typed date string into canonical "YYYY-MM-DD" or returns null if invalid/empty.
 * Supports MM/DD/YYYY, M/D/YYYY, MM-DD-YYYY, MM.DD.YYYY, YYYY-MM-DD, YYYY/MM/DD, YYYYMMDD, and MMDDYYYY.
 */
export function parseDateInput(input: string): string | null {
	if (!input) return null;
	const trimmed = input.trim();
	if (!trimmed) return null;

	// ISO-first: YYYY-MM-DD or YYYY/M/D
	const ymd = /^(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})$/.exec(trimmed);
	if (ymd) {
		return toIsoDate(Number(ymd[1]), Number(ymd[2]), Number(ymd[3]));
	}

	// US-first: MM/DD/YYYY, M/D/YYYY, MM-DD-YYYY, MM.DD.YYYY
	const mdy = /^(\d{1,2})[-/.](\d{1,2})[-/.](\d{4})$/.exec(trimmed);
	if (mdy) {
		return toIsoDate(Number(mdy[3]), Number(mdy[1]), Number(mdy[2]));
	}

	// 8 raw digits without separators: YYYYMMDD or MMDDYYYY
	if (/^\d{8}$/.test(trimmed)) {
		const head4 = Number(trimmed.slice(0, 4));
		if (head4 >= 1850 && head4 <= 2100) {
			return toIsoDate(head4, Number(trimmed.slice(4, 6)), Number(trimmed.slice(6, 8)));
		}
		return toIsoDate(
			Number(trimmed.slice(4, 8)),
			Number(trimmed.slice(0, 2)),
			Number(trimmed.slice(2, 4))
		);
	}

	return null;
}

/**
 * Formats an ISO "YYYY-MM-DD" date string as "MM/DD/YYYY" for manual editing display.
 */
export function formatDateDisplay(iso: string | null | undefined): string {
	if (!iso) return '';
	const parsed = parseDateInput(iso);
	if (!parsed) return '';
	const [year, month, day] = parsed.split('-');
	return `${month}/${day}/${year}`;
}
