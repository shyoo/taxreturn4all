import { describe, expect, it } from 'vitest';
import { compareBoxKeys, sortBoxEntries } from './boxSort';

describe('boxSort', () => {
	it('sorts 1099-R box keys in natural alphanumeric order', () => {
		const boxes: Record<string, string> = {
			'1': '7003.27',
			'7': '2',
			'12': 'false',
			'16': '7003.27',
			'2a': '7003.27',
			'2b.taxable_not_determined': 'true',
			'2b.total_distribution': 'true',
			'7.ira_sep_simple': 'true',
			payer: 'VANGUARD FIDUCIARY TRUST COMPANY'
		};

		expect(sortBoxEntries(boxes).map(([k]) => k)).toEqual([
			'1',
			'2a',
			'2b.taxable_not_determined',
			'2b.total_distribution',
			'7',
			'7.ira_sep_simple',
			'12',
			'16',
			'payer'
		]);
	});

	it('sorts W-2 box keys and multi-digit indices naturally', () => {
		const keys = ['10', '2', '1', '12b.amount', '12a.code', '12a.amount', '16', 'b', 'c', '7'];
		expect([...keys].sort(compareBoxKeys)).toEqual([
			'1',
			'2',
			'7',
			'10',
			'12a.amount',
			'12a.code',
			'12b.amount',
			'16',
			'b',
			'c'
		]);
	});

	it('sorts indexed fact IDs naturally', () => {
		const facts = {
			'us.1099-b.10.box1d': '100',
			'us.1099-b.2.box1d': '200',
			'us.1099-b.1.box1d': '300'
		};
		expect(sortBoxEntries(facts).map(([k]) => k)).toEqual([
			'us.1099-b.1.box1d',
			'us.1099-b.2.box1d',
			'us.1099-b.10.box1d'
		]);
	});
});
