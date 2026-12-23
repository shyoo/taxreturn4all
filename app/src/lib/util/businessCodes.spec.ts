import { describe, expect, it } from 'vitest';
import {
	BUSINESS_CODES,
	lookupBusinessCode,
	searchBusinessCodes,
	suggestBusinessCodesFromActivity
} from './businessCodes';

describe('Schedule C principal business codes (NAICS)', () => {
	it('contains official 6-digit IRS Schedule C codes including 611000, 541510, and 999000', () => {
		expect(BUSINESS_CODES.length).toBeGreaterThan(250);
		expect(BUSINESS_CODES.every((entry) => /^\d{6}$/.test(entry.code))).toBe(true);
		expect(lookupBusinessCode('611000')?.description).toContain('Educational services');
		expect(lookupBusinessCode('541510')?.description).toContain('Computer systems design');
		expect(lookupBusinessCode('999000')?.description).toContain('Unclassified');
	});

	it('suggests 611000 first for private piano tutoring and 485300 for Uber driving', () => {
		const music = suggestBusinessCodesFromActivity('Piano Private Tutoring');
		expect(music.length).toBeGreaterThan(0);
		expect(music[0].code).toBe('611000');

		const rideshare = suggestBusinessCodesFromActivity('Uber driver');
		expect(rideshare.length).toBeGreaterThan(0);
		expect(rideshare[0].code).toBe('485300');
	});

	it('searches by everyday keywords, official descriptions, category, and 6-digit code', () => {
		expect(searchBusinessCodes('software developer')[0]?.code).toBe('541510');
		expect(searchBusinessCodes('doordash')[0]?.code).toBe('492000');
		expect(searchBusinessCodes('611000')[0]?.code).toBe('611000');
		expect(
			searchBusinessCodes('', 'Educational Services').every(
				(entry) => entry.category === 'Educational Services'
			)
		).toBe(true);
	});
});
