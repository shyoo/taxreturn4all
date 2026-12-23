import { describe, expect, it } from 'vitest';
import {
	box12KeysForIndex,
	extractBox12Entries,
	formatEmployerEin,
	removeBox12AndCompact,
	validateEmployerEin
} from './w2';

describe('W-2 Box 12 helpers', () => {
	it('maps indices 0..3 to box12a..d and >=4 to dynamic 12.<n>.* keys', () => {
		expect(box12KeysForIndex(0)).toEqual({ codeKey: 'box12a_code', amountKey: 'box12a_amount' });
		expect(box12KeysForIndex(3)).toEqual({ codeKey: 'box12d_code', amountKey: 'box12d_amount' });
		expect(box12KeysForIndex(4)).toEqual({ codeKey: '12.4.code', amountKey: '12.4.amount' });
		expect(box12KeysForIndex(6)).toEqual({ codeKey: '12.6.code', amountKey: '12.6.amount' });
	});

	it('extracts sorted Box 12 entries across fixed, letter overflow, and indexed forms', () => {
		const rows = extractBox12Entries({
			box12a_code: 'C',
			box12a_amount: '180.00',
			'12b.code': 'D',
			'12b.amount': '23500.00',
			'12e.code': 'W',
			'12e.amount': '4300.00',
			'12.5.code': 'Q',
			'12.5.amount': '1200.00',
			box12d_code: '',
			box12d_amount: '0.00'
		});
		expect(rows).toEqual([
			{ index: 0, slotLabel: '12a', code: 'C', amount: '180.00' },
			{ index: 1, slotLabel: '12b', code: 'D', amount: '23500.00' },
			{ index: 4, slotLabel: '12', code: 'W', amount: '4300.00' },
			{ index: 5, slotLabel: '12', code: 'Q', amount: '1200.00' }
		]);
	});

	it('compacts remaining Box 12 entries after removal while preserving non-Box-12 fields', () => {
		const compacted = removeBox12AndCompact(
			{
				wages_tips: '100000.00',
				box12a_code: 'C',
				box12a_amount: '180.00',
				box12b_code: 'D',
				box12b_amount: '23500.00',
				box12c_code: 'DD',
				box12c_amount: '14200.00',
				box12d_code: 'V',
				box12d_amount: '5000.00',
				'12.4.code': 'W',
				'12.4.amount': '4300.00'
			},
			1
		);
		expect(compacted).toEqual({
			wages_tips: '100000.00',
			box12a_code: 'C',
			box12a_amount: '180.00',
			box12b_code: 'DD',
			box12b_amount: '14200.00',
			box12c_code: 'V',
			box12c_amount: '5000.00',
			box12d_code: 'W',
			box12d_amount: '4300.00'
		});
	});
});

describe('W-2 Box b Employer EIN helpers', () => {
	it('classifies blank, valid 9-digit, and invalid EIN values', () => {
		expect(validateEmployerEin(undefined)).toBe('blank');
		expect(validateEmployerEin('   ')).toBe('blank');
		expect(validateEmployerEin('12-3456789')).toBe('valid'); // pii-ok: synthetic test EIN
		expect(validateEmployerEin('123456789')).toBe('valid'); // pii-ok: synthetic test EIN
		expect(validateEmployerEin('12-34')).toBe('invalid');
		expect(validateEmployerEin('12-345678A')).toBe('invalid');
		expect(validateEmployerEin('1234567890')).toBe('invalid');
	});

	it('formats valid 9-digit EINs as XX-XXXXXXX and leaves blank/invalid untouched', () => {
		expect(formatEmployerEin('')).toBe('');
		expect(formatEmployerEin('  ')).toBe('');
		expect(formatEmployerEin(' 123456789 ')).toBe('12-3456789'); // pii-ok: synthetic test EIN
		expect(formatEmployerEin('12-34')).toBe('12-34');
	});
});
