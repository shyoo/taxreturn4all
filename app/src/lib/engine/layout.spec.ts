import { describe, expect, it } from 'vitest';
import { getQuestionGridSpan, getTextInputSize, isCompactChoiceList, needsExplainButton } from './layout';
import type { Question } from './types';

function makeQ(fact: string, overrides: Partial<Question> = {}): Question {
	return {
		fact,
		kind: 'text',
		label: fact,
		value: null,
		required: false,
		help: 'Some help',
		citation: 'Pub 1',
		...overrides
	};
}

describe('question density and layout helpers', () => {
	it('suppresses explain button for basic identity/address text inputs while keeping tax-rule explain', () => {
		expect(needsExplainButton(makeQ('id.taxpayer.name.first', { label: 'Your first name' }))).toBe(false);
		expect(needsExplainButton(makeQ('id.taxpayer.name.last', { label: 'Your last name' }))).toBe(false);
		expect(needsExplainButton(makeQ('id.taxpayer.ssn', { label: 'Your SSN' }))).toBe(false);
		expect(needsExplainButton(makeQ('id.address.street', { label: 'Mailing street address' }))).toBe(false);
		expect(needsExplainButton(makeQ('id.spouse.name.first', { label: "Spouse's first name" }))).toBe(false);

		expect(needsExplainButton(makeQ('us.taxpayer.dob', { kind: 'date', label: 'Your date of birth' }))).toBe(true);
		expect(needsExplainButton(makeQ('us.taxpayer.is_blind', { kind: 'bool', label: 'Were you legally blind?' }))).toBe(true);
		expect(needsExplainButton(makeQ('us.scha.medical.expenses', { kind: 'money', help: undefined, citation: undefined }))).toBe(false);
		expect(needsExplainButton(makeQ('us.scha.medical.expenses', { kind: 'money', help: undefined, citation: 'IRS Pub 502' }))).toBe(false);
		expect(needsExplainButton(makeQ('us.scha.medical.expenses', { kind: 'money', help: '   ', citation: 'IRS Pub 502' }))).toBe(false);
	});

	it('packs About You identity and address rows tightly into 12-column rows', () => {
		const row1 =
			getQuestionGridSpan(makeQ('id.taxpayer.name.first')) +
			getQuestionGridSpan(makeQ('id.taxpayer.name.last')) +
			getQuestionGridSpan(makeQ('id.taxpayer.ssn'));
		expect(row1).toBe(12);

		const row2 =
			getQuestionGridSpan(makeQ('id.address.street')) +
			getQuestionGridSpan(makeQ('id.address.city')) +
			getQuestionGridSpan(makeQ('id.address.state')) +
			getQuestionGridSpan(makeQ('id.address.zip'));
		expect(row2).toBe(12);

		expect(getQuestionGridSpan(makeQ('us.taxpayer.dob', { kind: 'date' }))).toBe(6);
		expect(
			getQuestionGridSpan(
				makeQ('us.taxpayer.is_blind', {
					kind: 'bool',
					label: 'Were you legally blind on December 31, 2025?'
				})
			)
		).toBe(6);
	});

	it('detects compact horizontal choice pills vs full-width choice lists', () => {
		const compact = makeQ('us.person.0.relationship', {
			kind: 'choice',
			label: 'Relationship',
			choices: [
				{ value: 'son', label: 'Son' },
				{ value: 'daughter', label: 'Daughter' },
				{ value: 'other', label: 'Other' }
			]
		});
		expect(isCompactChoiceList(compact)).toBe(true);
		expect(getQuestionGridSpan(compact)).toBe(6);

		const verbose = makeQ('us.filing_status', {
			kind: 'choice',
			label: 'Filing status',
			choices: [
				{ value: 'single', label: 'Single — Unmarried on Dec 31 and no qualifying dependents' },
				{ value: 'mfj', label: 'Married Filing Jointly — Combine income with your spouse' }
			]
		});
		expect(isCompactChoiceList(verbose)).toBe(false);
		expect(getQuestionGridSpan(verbose)).toBe(12);
	});

	it('packs Schedule C details and Part I income into compact 12-column rows with bounded text sizes', () => {
		const activity = makeQ('us.schc.0.l0.business.activity', {
			kind: 'text',
			label: 'Type of business or profession (Line A)'
		});
		const name = makeQ('us.schc.0.business_name', {
			kind: 'text',
			label: 'Business name (Line C, optional)'
		});
		const naics = makeQ('us.schc.0.l0.business.code', {
			kind: 'text',
			label: 'Principal business code (Line B, 6-digit NAICS)'
		});
		expect(getQuestionGridSpan(activity) + getQuestionGridSpan(name) + getQuestionGridSpan(naics)).toBe(12);
		expect(getQuestionGridSpan(naics)).toBe(3);
		expect(getTextInputSize(naics)).toBe('code');
		expect(getTextInputSize(activity)).toBe('medium');
		expect(getTextInputSize(makeQ('id.address.state'))).toBe('short');
		expect(getTextInputSize(makeQ('id.address.street'))).toBe('long');
		expect(getTextInputSize(makeQ('ca.use_tax.local_rate'))).toBe('code');
		expect(getQuestionGridSpan(makeQ('ca.use_tax.local_rate'))).toBe(4);

		const incomeRow =
			getQuestionGridSpan(
				makeQ('us.schc.0.gross_receipts', {
					kind: 'money',
					label: 'Gross receipts, tuition, or sales not on a 1099 (Line 1)'
				})
			) +
			getQuestionGridSpan(
				makeQ('us.schc.0.returns_and_allowances', {
					kind: 'money',
					label: 'Returns, refunds, and allowances (Line 2)'
				})
			) +
			getQuestionGridSpan(
				makeQ('us.schc.0.other_income', {
					kind: 'money',
					label: 'Other business income (Line 6)'
				})
			);
		expect(incomeRow).toBe(12);
	});
});
