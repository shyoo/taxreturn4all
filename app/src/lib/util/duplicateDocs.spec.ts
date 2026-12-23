import { describe, expect, it } from 'vitest';
import type { TaxDocument } from '../engine/types';
import {
	coalesceStaged1099BDocuments,
	detectDuplicateStagedDocuments,
	payersMatch
} from './duplicateDocs';

function makeDoc(
	id: string,
	kind: string,
	owner: string,
	data: Record<string, string>
): TaxDocument {
	return {
		id,
		kind,
		owner,
		title: `${kind.toUpperCase()}`,
		data
	};
}

describe('duplicateDocs', () => {
	it('matches payers across corporate suffixes and brokerage wording variations', () => {
		expect(payersMatch('Fidelity', 'Fidelity Brokerage Services LLC')).toBe(true);
		expect(payersMatch('Synthetic Broker LLC', 'Synthetic Broker')).toBe(true);
		expect(payersMatch('Charles Schwab', 'Fidelity Brokerage Services LLC')).toBe(false);
		expect(payersMatch('', 'Fidelity')).toBe(false);
	});

	it('coalesces same-broker 1099-B entries while separating distinct brokers and owners', () => {
		const coalesced = coalesceStaged1099BDocuments([
			{
				kind: '1099-b',
				owner: 'taxpayer',
				boxes: {
					payer: 'Broker Alpha LLC',
					'1a': '10 sh AAA',
					'1d': '1000.00',
					'1e': '800.00',
					'2': 'short',
					'12': 'true'
				},
				confidence_notes: ['row 1']
			},
			{
				kind: '1099-b',
				owner: 'taxpayer',
				boxes: {
					payer: 'Broker Alpha',
					'1a': '20 sh BBB',
					'1d': '2000.00',
					'1e': '1500.00',
					'2': 'long',
					'12': 'true'
				},
				confidence_notes: ['row 2']
			},
			{
				kind: '1099-b',
				owner: 'spouse',
				boxes: {
					payer: 'Broker Alpha LLC',
					'1a': '5 sh CCC',
					'1d': '500.00',
					'1e': '400.00',
					'2': 'short',
					'12': 'true'
				},
				confidence_notes: []
			},
			{
				kind: '1099-b',
				owner: 'taxpayer',
				boxes: {
					payer: 'Broker Beta Inc',
					'1a': '30 sh DDD',
					'1d': '3000.00',
					'1e': '2500.00',
					'2': 'long',
					'12': 'true'
				},
				confidence_notes: []
			}
		]);

		expect(coalesced).toHaveLength(3);
		expect(coalesced[0].boxes['lines.0.1a']).toBe('10 sh AAA');
		expect(coalesced[0].boxes['lines.1.1a']).toBe('20 sh BBB');
		expect(coalesced[0].confidence_notes).toEqual(['row 1', 'row 2']);
		expect(coalesced[1].owner).toBe('spouse');
		expect(coalesced[1].boxes['1a']).toBe('5 sh CCC');
		expect(coalesced[2].boxes.payer).toBe('Broker Beta Inc');
	});

	it('detects exact and possible 1099-DIV duplicates with normalized frontend keys and ignores placeholders', () => {
		const existing: TaxDocument[] = [
			makeDoc('doc-div-1', '1099-div', 'taxpayer', {
				payer_name: 'Fidelity Brokerage Services LLC',
				box1a_ordinary_dividends: '420.50',
				box1b_qualified_dividends: '310.00'
			}),
			makeDoc('doc-int-blank', '1099-int', 'taxpayer', {
				payer_name: 'Placeholder Bank'
			})
		];

		const matches = detectDuplicateStagedDocuments(
			[
				// Exact duplicate (payer wording variation + raw keys + zero optional box)
				{
					kind: '1099-div',
					owner: 'taxpayer',
					boxes: { payer: 'Fidelity', '1a': '420.50', '1b': '310.00', '2a': '0.00' }
				},
				// Possible duplicate (same payer, different amounts)
				{
					kind: '1099-div',
					owner: 'taxpayer',
					boxes: { payer: 'Fidelity Investments', '1a': '500.00', '1b': '350.00' }
				},
				// Possible duplicate (different payer, matching amounts)
				{
					kind: '1099-div',
					owner: 'taxpayer',
					boxes: { payer: 'Vanguard', '1a': '420.50', '1b': '310.00' }
				},
				// Non-duplicate vs blank placeholder
				{
					kind: '1099-int',
					owner: 'taxpayer',
					boxes: { payer: 'Placeholder Bank', '1': '88.25' }
				},
				// Intra-draft exact duplicate of index 3
				{
					kind: '1099-int',
					owner: 'taxpayer',
					boxes: { payer: 'Placeholder Bank', '1': '88.25' }
				}
			],
			existing
		);

		expect(matches).toHaveLength(4);
		expect(matches[0]).toMatchObject({ staged_index: 0, confidence: 'exact', existing_doc_id: 'doc-div-1' });
		expect(matches[1]).toMatchObject({ staged_index: 1, confidence: 'possible', existing_doc_id: 'doc-div-1' });
		expect(matches[2]).toMatchObject({ staged_index: 2, confidence: 'possible', existing_doc_id: 'doc-div-1' });
		expect(matches[3]).toMatchObject({ staged_index: 4, confidence: 'exact', existing_doc_id: 'staged:3' });
	});

	it('detects exact duplicate multi-line 1099-B statements', () => {
		const existing: TaxDocument[] = [
			makeDoc('doc-b-1', '1099-b', 'taxpayer', {
				payer_name: 'Synthetic Broker LLC',
				'lines.0.1a': '10 sh AAPL',
				'lines.0.1d': '1800.00',
				'lines.0.1e': '1500.00',
				'lines.0.2': 'long',
				'lines.0.12': 'true',
				'lines.1.1a': '5 sh MSFT',
				'lines.1.1d': '2000.00',
				'lines.1.1e': '1900.00',
				'lines.1.2': 'short',
				'lines.1.12': 'true'
			})
		];

		const matches = detectDuplicateStagedDocuments(
			[
				{
					kind: '1099-b',
					owner: 'taxpayer',
					boxes: {
						payer: 'Synthetic Broker',
						'lines.0.1a': '10 sh AAPL',
						'lines.0.1d': '1800.00',
						'lines.0.1e': '1500.00',
						'lines.0.2': 'long',
						'lines.0.12': 'true',
						'lines.1.1a': '5 sh MSFT',
						'lines.1.1d': '2000.00',
						'lines.1.1e': '1900.00',
						'lines.1.2': 'short',
						'lines.1.12': 'true'
					}
				}
			],
			existing
		);

		expect(matches).toHaveLength(1);
		expect(matches[0]).toMatchObject({ staged_index: 0, confidence: 'exact', existing_doc_id: 'doc-b-1' });
	});
});
