import { describe, expect, it } from 'vitest';
import { BOX_HELP, getBoxHelp } from './boxHelp';

describe('boxHelp', () => {
	it('provides plain-English summaries and examples for all 16 supported document kinds', () => {
		const expectedKinds = [
			'w2',
			'1099-b',
			'1099-div',
			'1099-int',
			'1099-g',
			'1099-r',
			'ssa-1099',
			'1099-nec',
			'1099-misc',
			'1099-k',
			'w2g',
			'1098',
			'1098-e',
			'1098-t',
			'1099-sa',
			'5498-sa'
		];

		for (const kind of expectedKinds) {
			const entries = BOX_HELP[kind];
			expect(entries, `expected help catalog for ${kind}`).toBeDefined();
			expect(Object.keys(entries).length).toBeGreaterThan(0);
			for (const [boxKey, entry] of Object.entries(entries)) {
				expect(entry.summary.trim().length, `${kind}.${boxKey} summary`).toBeGreaterThan(10);
				expect(entry.example.trim().length, `${kind}.${boxKey} example`).toBeGreaterThan(10);
			}
		}
	});

	it('normalizes kind and box keys when looking up help entries', () => {
		const basis = getBoxHelp('1099-B', 'correct_basis');
		expect(basis?.summary).toContain('cost basis');
		expect(basis?.example).toContain('RSU');
		expect(basis?.formNote).toContain('Form 8949');

		const w2Wages = getBoxHelp('W2', '1');
		expect(w2Wages?.summary).toContain('Box 1');
		expect(w2Wages?.example).toContain('$');

		expect(getBoxHelp('1099-b', '1a')?.formNote).toContain('Box 1a');
		expect(getBoxHelp('1099-b', '1b')?.example).toContain('Various');
		expect(getBoxHelp('1099-b', '1c')?.formNote).toContain('Box 1c');
		expect(getBoxHelp('1099-b', 'entry_mode')?.example).toContain('Exception 2');

		expect(getBoxHelp('1099-b', 'nonexistent')).toBeUndefined();
	});
});
