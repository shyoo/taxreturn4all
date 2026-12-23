import { describe, expect, it } from 'vitest';
import { describeDocumentBox } from './boxLabels';

describe('boxLabels', () => {
	it('describes Form 1099-B Box 5, Box 12, and correct_basis clearly', () => {
		expect(describeDocumentBox('1099-b', '5')).toBe(
			'Noncovered security (basis not reported to IRS)'
		);
		expect(describeDocumentBox('1099-b', '12')).toBe(
			'Basis reported to IRS (covered security)'
		);
		expect(describeDocumentBox('1099-b', 'correct_basis')).toBe(
			'Cost basis not reported to IRS (Form 8949 col. e)'
		);
		expect(describeDocumentBox('1099-b', '1d')).toBe('Proceeds');
		expect(describeDocumentBox('1099-b', '1a')).toBe('Description of property');
		expect(describeDocumentBox('1099-b', '1b')).toBe('Date acquired');
		expect(describeDocumentBox('1099-b', '1c')).toBe('Date sold or disposed');
		expect(describeDocumentBox('1099-b', 'entry_mode')).toBe('Entry mode (individual / summary)');
	});

	it('describes dynamic W-2 Box 12 and Box 14 keys', () => {
		expect(describeDocumentBox('w2', '12a.code')).toBe('Box 12a Code');
		expect(describeDocumentBox('w2', '12.4.amount')).toBe('Box 12 item 5 Amount');
		expect(describeDocumentBox('w2', '14.0.label')).toBe('Box 14 item 1 Label');
	});

	it('describes dynamic Form 1099-B multi-line keys', () => {
		expect(describeDocumentBox('1099-b', 'lines.0.1a')).toBe('Line 1 — Description of property');
		expect(describeDocumentBox('1099-b', 'lines.1.1d')).toBe('Line 2 — Proceeds');
	});

	it('returns null for unknown box keys', () => {
		expect(describeDocumentBox('1099-b', 'unknown_key')).toBeNull();
	});
});
