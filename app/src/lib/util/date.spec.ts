import { describe, expect, it } from 'vitest';
import { formatDateDisplay, parseDateInput } from './date';

describe('date parsing and formatting', () => {
	it('parses US slash, dash, and dot formats into canonical YYYY-MM-DD', () => {
		expect(parseDateInput('08/14/1992')).toBe('1992-08-14');
		expect(parseDateInput('8/4/1992')).toBe('1992-08-04');
		expect(parseDateInput('08-14-1992')).toBe('1992-08-14');
		expect(parseDateInput('8-4-1992')).toBe('1992-08-04');
		expect(parseDateInput('08.14.1992')).toBe('1992-08-14');
	});

	it('parses ISO and separator-less 8-digit inputs cleanly', () => {
		expect(parseDateInput('1992-08-14')).toBe('1992-08-14');
		expect(parseDateInput('1992/8/4')).toBe('1992-08-04');
		expect(parseDateInput('08141992')).toBe('1992-08-14');
		expect(parseDateInput('19920814')).toBe('1992-08-14');
	});

	it('validates leap years and calendar bounds accurately', () => {
		expect(parseDateInput('02/29/2024')).toBe('2024-02-29');
		expect(parseDateInput('02/29/2000')).toBe('2000-02-29');
		expect(parseDateInput('02/29/2025')).toBeNull();
		expect(parseDateInput('02/29/1900')).toBeNull();
		expect(parseDateInput('04/31/2025')).toBeNull();
		expect(parseDateInput('13/01/2025')).toBeNull();
		expect(parseDateInput('00/15/2025')).toBeNull();
		expect(parseDateInput('1849-12-31')).toBeNull();
		expect(parseDateInput('not a date')).toBeNull();
		expect(parseDateInput('   ')).toBeNull();
	});

	it('formats ISO dates as MM/DD/YYYY and handles null/empty', () => {
		expect(formatDateDisplay('1992-08-14')).toBe('08/14/1992');
		expect(formatDateDisplay('')).toBe('');
		expect(formatDateDisplay(null)).toBe('');
		expect(formatDateDisplay(undefined)).toBe('');
	});
});
