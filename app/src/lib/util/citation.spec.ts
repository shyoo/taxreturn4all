import { describe, expect, it } from 'vitest';
import { formatCitation } from './citation';

describe('formatCitation', () => {
	it('converts raw TOML IRS and FTB source keys to readable publication titles', () => {
		expect(formatCitation('irs.f1040se.2025; irs.i1040se.2025 pp.1-12; irs.p527.2025')).toBe(
			'IRS Schedule E (2025) · IRS Schedule E Instructions (2025) pp.1–12 · IRS Pub. 527 (2025)'
		);
		expect(formatCitation('irs.i1040sd.2025 p. 10')).toBe(
			'IRS Schedule D Instructions (2025) p. 10'
		);
		expect(formatCitation('ftb.p540.2025')).toBe('CA FTB Form 540 Booklet (2025)');
		expect(formatCitation('irs.f8962.2025')).toBe('IRS Form 8962 (2025)');
		expect(formatCitation('irs.rp-25-25.2025')).toBe('IRS Rev. Proc. 25-25 (2025)');
	});

	it('humanizes blank form IDs, bare instruction tokens, and preserves spacing before line numbers', () => {
		expect(
			formatCitation('irs.blank.f8889.2025 p.1; irs.i8889.2025 pp.4-9; irs.i5329.2025 p.8 line 43')
		).toBe(
			'IRS Form 8889 (2025) p.1 · IRS Form 8889 Instructions (2025) pp.4–9 · IRS Form 5329 Instructions (2025) p.8 line 43'
		);
		expect(formatCitation('i1116 (2025) p.2; i5329 (2025) p.8; i8960 (2025) p.18')).toBe(
			'IRS Form 1116 Instructions (2025) p.2 · IRS Form 5329 Instructions (2025) p.8 · IRS Form 8960 Instructions (2025) p.18'
		);
		expect(formatCitation('i1040 (2025) pp.22-40,60-65')).toBe(
			'IRS Form 1040 Instructions (2025) pp.22–40,60–65'
		);
	});

	it('leaves already-human citations intact', () => {
		expect(formatCitation('IRS Instructions for Form 1040 (2025), Line 1a')).toBe(
			'IRS Instructions for Form 1040 (2025), Line 1a'
		);
		expect(formatCitation('')).toBe('');
		expect(formatCitation(null)).toBe('');
	});
});
