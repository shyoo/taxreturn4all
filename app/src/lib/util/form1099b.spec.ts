import { describe, expect, it } from 'vitest';
import {
	analyze1099BReporting,
	count1099BLots,
	extract1099BLines,
	format1099BCategoryBadge,
	isMultiLine1099B,
	normalize1099BDateInput,
	serialize1099BLinesToData,
	summarize1099BDocument
} from './form1099b';

describe('form1099b helpers', () => {
	it('normalizes Various case-insensitively and trims dates', () => {
		expect(normalize1099BDateInput('  various ')).toBe('Various');
		expect(normalize1099BDateInput('VARIOUS')).toBe('Various');
		expect(normalize1099BDateInput(' 2024-03-15 ')).toBe('2024-03-15');
	});

	it('classifies covered direct sales as exempt from Exception 2 attachment warning', () => {
		const res = analyze1099BReporting({
			entry_mode: 'summary',
			box1d_proceeds: '15000.00',
			box1e_basis: '12000.00',
			box12_basis_reported: 'true'
		});
		expect(res.isCovered).toBe(true);
		expect(res.hasAdjustment).toBe(false);
		expect(res.isDirect).toBe(true);
		expect(res.requiresAttachmentWarning).toBe(false);
	});

	it('flags noncovered and adjusted covered sales when summarized, missing 1a/1b/1c, or using Various', () => {
		const fullInd = analyze1099BReporting({
			entry_mode: 'individual',
			box1a_description: '100 sh AAPL',
			box1b_date_acquired: '2024-03-15',
			box1c_date_sold: '2025-08-20',
			box1d_proceeds: '18000.00',
			correct_basis: '16000.00',
			box5_noncovered: 'true',
			box12_basis_reported: 'false'
		});
		expect(fullInd.isDirect).toBe(false);
		expect(fullInd.isSummarized).toBe(false);
		expect(fullInd.requiresAttachmentWarning).toBe(false);

		const summaryNoncovered = analyze1099BReporting({
			entry_mode: 'summary',
			'1d': '18000.00',
			correct_basis: '16000.00',
			'5': 'true',
			'12': 'false'
		});
		expect(summaryNoncovered.isSummarized).toBe(true);
		expect(summaryNoncovered.requiresAttachmentWarning).toBe(true);

		const variousDate = analyze1099BReporting({
			entry_mode: 'individual',
			'1a': '50 sh MSFT',
			'1b': 'Various',
			'1c': '2025-07-01',
			'1d': '10000.00',
			'1e': '8000.00',
			'1g': '250.00',
			'12': 'true'
		});
		expect(variousDate.isDirect).toBe(false);
		expect(variousDate.hasVariousDate).toBe(true);
		expect(variousDate.requiresAttachmentWarning).toBe(true);

		const missingDesc = analyze1099BReporting({
			entry_mode: 'individual',
			'1b': '2024-01-10',
			'1c': '2025-02-10',
			'1d': '5000.00',
			correct_basis: '4000.00',
			'5': 'true',
			'12': 'false'
		});
		expect(missingDesc.missing1a).toBe(true);
		expect(missingDesc.requiresAttachmentWarning).toBe(true);
	});

	it('extracts, summarizes, counts, and round-trips multi-line 1099-B documents', () => {
		const multiData: Record<string, string> = {
			payer_name: 'Synthetic Multi Broker',
			records_complete: 'true',
			'lines.0.entry_mode': 'individual',
			'lines.0.1a': '10 sh AAPL',
			'lines.0.1b': '2024-01-15',
			'lines.0.1c': '2025-05-20',
			'lines.0.1d': '2000.00',
			'lines.0.1e': '1500.00',
			'lines.0.2': 'long',
			'lines.0.12': 'true',
			'lines.1.entry_mode': 'summary',
			'lines.1.1d': '5000.00',
			'lines.1.correct_basis': '4200.00',
			'lines.1.2': 'short',
			'lines.1.5': 'true',
			'lines.1.12': 'false'
		};

		expect(isMultiLine1099B(multiData)).toBe(true);
		expect(count1099BLots(multiData)).toBe(2);

		const lines = extract1099BLines(multiData);
		expect(lines).toHaveLength(2);
		expect(format1099BCategoryBadge(lines[0])).toBe('Box D · LT Covered');
		expect(format1099BCategoryBadge(lines[1])).toBe('Box B · ST Noncovered');

		const summary = summarize1099BDocument(multiData);
		expect(summary.lineCount).toBe(2);
		expect(summary.totalProceedsCents).toBe(700_000n);
		expect(summary.totalBasisCents).toBe(570_000n);
		expect(summary.requiresAttachmentWarning).toBe(true);
		expect(summary.summarizedCount).toBe(1);

		// Collapsing down to 1 line serializes flat.
		const flat = serialize1099BLinesToData([lines[0]], { payer_name: 'Synthetic Multi Broker' });
		expect(isMultiLine1099B(flat)).toBe(false);
		expect(flat.box1d_proceeds).toBe('2000.00');
		expect(flat.payer_name).toBe('Synthetic Multi Broker');

		// Serializing 2 lines uses lines.<idx>.* keys.
		const rebuilt = serialize1099BLinesToData(lines, {
			payer_name: 'Synthetic Multi Broker',
			records_complete: 'true'
		});
		expect(isMultiLine1099B(rebuilt)).toBe(true);
		expect(rebuilt['lines.1.correct_basis']).toBe('4200.00');
	});
});
