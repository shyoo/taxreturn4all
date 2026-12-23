import { describe, it, expect } from 'vitest';
import { parseMoney, formatMoney, addMoney, subMoney, moneyToCents, centsToMoney } from './money';

describe('money utilities', () => {
	describe('parseMoney', () => {
		it('parses plain numbers without symbols', () => {
			expect(parseMoney('1234')).toBe('1234.00');
			expect(parseMoney('1234.5')).toBe('1234.50');
			expect(parseMoney('1234.56')).toBe('1234.56');
			expect(parseMoney('0')).toBe('0.00');
			expect(parseMoney('.50')).toBe('0.50');
		});

		it('parses formatted currency strings with $ and commas', () => {
			expect(parseMoney('$1234')).toBe('1234.00');
			expect(parseMoney('$1,234.56')).toBe('1234.56');
			expect(parseMoney('1,234.56')).toBe('1234.56');
			expect(parseMoney('$ 25,000.00')).toBe('25000.00');
			expect(parseMoney('$ 0.00')).toBe('0.00');
		});

		it('handles negative amounts', () => {
			expect(parseMoney('-500')).toBe('-500.00');
			expect(parseMoney('-$207.50')).toBe('-207.50');
			expect(parseMoney('($150.00)')).toBe('-150.00');
			expect(parseMoney('(1234.56)')).toBe('-1234.56');
		});

		it('returns null for invalid inputs', () => {
			expect(parseMoney('')).toBeNull();
			expect(parseMoney('   ')).toBeNull();
			expect(parseMoney('abc')).toBeNull();
			expect(parseMoney('$12.345')).toBeNull(); // More than 2 decimal digits
			expect(parseMoney('12..34')).toBeNull();
			expect(parseMoney('$$$')).toBeNull();
		});
	});

	describe('formatMoney', () => {
		it('formats standard amounts with dollar sign and commas', () => {
			expect(formatMoney('1234.56')).toBe('$1,234.56');
			expect(formatMoney('1000000.00')).toBe('$1,000,000.00');
			expect(formatMoney('0.00')).toBe('$0.00');
		});

		it('formats negative amounts correctly', () => {
			expect(formatMoney('-207.00')).toBe('-$207.00');
			expect(formatMoney('-1234.56')).toBe('-$1,234.56');
		});

		it('supports showSign option for refund display', () => {
			expect(formatMoney('718.00', { showSign: true })).toBe('+$718.00');
			expect(formatMoney('-207.00', { showSign: true })).toBe('-$207.00');
			expect(formatMoney('0.00', { showSign: true })).toBe('$0.00');
		});

		it('supports hiding cents', () => {
			expect(formatMoney('1234.56', { showCents: false })).toBe('$1,234');
		});
	});

	describe('exact cents arithmetic (no floating point errors)', () => {
		it('converts to/from integer cents accurately', () => {
			expect(moneyToCents('1234.56')).toBe(123456n);
			expect(moneyToCents('-207.00')).toBe(-20700n);
			expect(centsToMoney(123456n)).toBe('1234.56');
			expect(centsToMoney(-20700n)).toBe('-207.00');
			expect(centsToMoney(5n)).toBe('0.05');
		});

		it('adds amounts without float precision issues', () => {
			// In JS float: 0.1 + 0.2 = 0.30000000000000004
			expect(addMoney('0.10', '0.20')).toBe('0.30');
			expect(addMoney('84500.00', '450.00')).toBe('84950.00');
			expect(addMoney('100.50', '-50.25')).toBe('50.25');
		});

		it('subtracts amounts exactly', () => {
			expect(subMoney('11200.00', '10482.00')).toBe('718.00');
			expect(subMoney('4120.00', '4327.00')).toBe('-207.00');
		});
	});
});
