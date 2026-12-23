import { describe, expect, it } from 'vitest';
import type { TopicBucket } from './guided';
import {
	computeIncomeDocCardSummary,
	computeTopicCardAmount,
	signedMoneyToCents
} from './hubAmounts';
import type { Question, RepeatGroup, TaxDocument } from './types';

function makeDoc(kind: string, data: Record<string, string>, id = `${kind}-1`): TaxDocument {
	return { id, kind, title: kind, data };
}

function makeQuestion(
	fact: string,
	value: Question['value'],
	kind: Question['kind'] = 'money'
): Question {
	return {
		fact,
		kind,
		label: fact,
		required: false,
		advanced: false,
		value
	};
}

function makeBucket(
	id: string,
	stage: TopicBucket['meta']['stage'],
	questions: Question[] = [],
	groups: RepeatGroup[] = []
): TopicBucket {
	return {
		meta: { id, stage, title: id, subtitle: id },
		questions,
		groups,
		doneCount: 0,
		totalCount: questions.length,
		hasActivity: false
	};
}

describe('hubAmounts', () => {
	it('parses signed money strings with exact BigInt cents', () => {
		expect(signedMoneyToCents('1234.56')).toBe(123456n);
		expect(signedMoneyToCents('-3000.00')).toBe(-300000n);
		expect(signedMoneyToCents('+500.25')).toBe(50025n);
		expect(signedMoneyToCents('')).toBe(0n);
		expect(signedMoneyToCents(undefined)).toBe(0n);
	});

	it('sums all 8 Wages & Income document card kinds with exact fallbacks', () => {
		const docs: TaxDocument[] = [
			makeDoc('w2', { wages_tips: '92000.10' }, 'w2-1'),
			makeDoc('w2', { wages_tips: '8000.20' }, 'w2-2'),
			makeDoc('1099-int', {
				box1_interest: '1000.00',
				box3_us_savings: '200.00',
				box8_tax_exempt: '50.00'
			}),
			makeDoc('1099-div', { box1a_ordinary_dividends: '450.00', box2a_cap_gain_dist: '99.00' }),
			makeDoc('1099-r', { box1_gross: '12000.00', box2a_taxable: '3000.00' }),
			makeDoc('ssa-1099', { box5_net_benefits: '18000.00', box3_benefits_paid: '19000.00' }),
			makeDoc('1099-g', { box1_unemployment: '2500.00', box2_state_refund: '400.00' }),
			makeDoc('1099-nec', { box1_compensation: '5000.00' }),
			makeDoc('1099-misc', { box1_rents: '1000.00', box2_royalties: '250.00', box3_other_income: '50.00' }),
			makeDoc('1099-b', { box1d_proceeds: '18500.00' })
		];

		expect(computeIncomeDocCardSummary('w2', docs)).toEqual({
			count: 2,
			cents: 10000030n,
			prefix: null,
			formatted: '$100,000.30'
		});
		expect(computeIncomeDocCardSummary('1099-int', docs).formatted).toBe('$1,250.00');
		expect(computeIncomeDocCardSummary('1099-div', docs).formatted).toBe('$450.00');
		expect(computeIncomeDocCardSummary('1099-r', docs)).toEqual({
			count: 1,
			cents: 1200000n,
			prefix: 'Gross',
			formatted: '$12,000.00'
		});
		expect(computeIncomeDocCardSummary('ssa-1099', docs)).toEqual({
			count: 1,
			cents: 1800000n,
			prefix: 'Benefits',
			formatted: '$18,000.00'
		});
		expect(computeIncomeDocCardSummary('1099-g', docs).formatted).toBe('$2,900.00');
		expect(computeIncomeDocCardSummary('1099-nec', docs)).toEqual({
			count: 2,
			cents: 630000n,
			prefix: null,
			formatted: '$6,300.00'
		});
		expect(computeIncomeDocCardSummary('1099-b', docs)).toEqual({
			count: 1,
			cents: 1850000n,
			prefix: 'Proceeds',
			formatted: '$18,500.00'
		});

		// Fallback boxes when primary boxes are zero
		const fallbackDocs: TaxDocument[] = [
			makeDoc('1099-div', { box2a_cap_gain_dist: '300.00', box12_exempt_interest: '100.00' }),
			makeDoc('1099-r', { box2a_taxable: '4200.00' }),
			makeDoc('ssa-1099', { box3_benefits_paid: '9500.00' })
		];
		expect(computeIncomeDocCardSummary('1099-div', fallbackDocs).formatted).toBe('$400.00');
		expect(computeIncomeDocCardSummary('1099-r', fallbackDocs)).toEqual({
			count: 1,
			cents: 420000n,
			prefix: 'Taxable',
			formatted: '$4,200.00'
		});
		expect(computeIncomeDocCardSummary('ssa-1099', fallbackDocs)).toEqual({
			count: 1,
			cents: 950000n,
			prefix: 'Benefits',
			formatted: '$9,500.00'
		});
	});

	it('returns null formatted amount for missing or zero-value docs', () => {
		expect(computeIncomeDocCardSummary('w2', [])).toEqual({
			count: 0,
			cents: 0n,
			prefix: null,
			formatted: null
		});
		expect(computeIncomeDocCardSummary('w2', [makeDoc('w2', { wages_tips: '0.00' })])).toEqual({
			count: 1,
			cents: 0n,
			prefix: null,
			formatted: null
		});
	});

	it('computes charitable and medical topic amounts with computed-vs-entered fallback', () => {
		const charityBucket = makeBucket('itemized_charity', 'deductions', [
			makeQuestion('us.scha.charity.cash_first.0.amount', '500.00')
		]);
		expect(computeTopicCardAmount(charityBucket, { 'us.scha.l14': '500.00' }, [])).toEqual({
			prefix: null,
			formatted: '$500.00',
			cents: 50000n,
			tone: 'positive'
		});
		// Unconfirmed charity still shows Entered fallback so user knows t4a captured it
		expect(computeTopicCardAmount(charityBucket, { 'us.scha.l14': '0.00' }, [])).toEqual({
			prefix: 'Entered',
			formatted: '$500.00',
			cents: 50000n,
			tone: 'neutral'
		});

		const medBucket = makeBucket('itemized_medical', 'deductions', [
			makeQuestion('us.scha.medical.0.paid', '9000.00')
		]);
		expect(
			computeTopicCardAmount(medBucket, { 'us.scha.l4': '2100.00', 'us.scha.l1': '9000.00' }, [])
		).toEqual({
			prefix: 'Deductible',
			formatted: '$2,100.00',
			cents: 210000n,
			tone: 'positive'
		});
		expect(
			computeTopicCardAmount(medBucket, { 'us.scha.l4': '0.00', 'us.scha.l1': '9000.00' }, [])
		).toEqual({
			prefix: 'Entered',
			formatted: '$9,000.00',
			cents: 900000n,
			tone: 'neutral'
		});
	});

	it('computes other deduction, income, and other-taxes topic amounts including losses', () => {
		expect(
			computeTopicCardAmount(
				makeBucket('charity_f8283', 'deductions', [makeQuestion('us.f8283.a.l1.0.fmv', '750.00')]),
				{},
				[]
			)
		).toMatchObject({ prefix: 'FMV', formatted: '$750.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('itemized_home', 'deductions'),
				{ 'us.scha.l7': '4100.00', 'us.scha.l10': '12000.00' },
				[]
			)
		).toMatchObject({ prefix: null, formatted: '$16,100.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('hsa', 'deductions'),
				{ 'us.sch1.l13': '3850.00' },
				[]
			)
		).toMatchObject({ prefix: 'Deduction', formatted: '$3,850.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('education', 'deductions'),
				{ 'us.sch3.l3': '1500.00', 'us.f1040.l29': '1000.00' },
				[]
			)
		).toMatchObject({ prefix: 'Credit', formatted: '$2,500.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('dependent_care', 'deductions'),
				{ 'us.sch3.l2': '600.00' },
				[]
			)
		).toMatchObject({ prefix: 'Credit', formatted: '$600.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('family_credits', 'deductions'),
				{ 'us.f1040.l19': '2000.00', 'us.f1040.l27a': '500.00' },
				[]
			)
		).toMatchObject({ prefix: 'Credits', formatted: '$2,500.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('obbba_2025', 'deductions'),
				{ 'us.f1040.l13b': '1200.00' },
				[]
			)
		).toMatchObject({ prefix: 'Deduction', formatted: '$1,200.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('retirement_contrib', 'deductions'),
				{ 'us.sch1.l20': '7000.00', 'us.sch3.l4': '200.00' },
				[]
			)
		).toMatchObject({ prefix: null, formatted: '$7,200.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('self_employment', 'income'),
				{ 'us.sch1.l3': '-1500.00' },
				[]
			)
		).toEqual({
			prefix: 'Net loss',
			formatted: '-$1,500.00',
			cents: -150000n,
			tone: 'negative'
		});

		const schcGroup: RepeatGroup = {
			group: 'us.schc',
			kind: 'us.schc',
			label: 'Business',
			help: '',
			citation: '',
			count: 1,
			max: 5,
			can_add: true,
			instances: [
				{
					index: 0,
					id: 'us.schc.0',
					title: 'Design',
					questions: [makeQuestion('us.schc.0.l1', '4000.00')],
					groups: [],
					removable: true,
					blocked_by: []
				}
			]
		};
		expect(
			computeTopicCardAmount(makeBucket('self_employment', 'income', [], [schcGroup]), {}, [])
		).toMatchObject({ prefix: 'Receipts', formatted: '$4,000.00', tone: 'neutral' });

		expect(
			computeTopicCardAmount(makeBucket('rental', 'income'), { 'us.sch1.l5': '6500.00' }, [])
		).toMatchObject({ prefix: 'Net', formatted: '$6,500.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(makeBucket('investments', 'income'), { 'us.f1040.l7a': '-3000.00' }, [])
		).toMatchObject({ prefix: 'Net loss', formatted: '-$3,000.00', tone: 'negative' });

		expect(
			computeTopicCardAmount(
				makeBucket('retirement_income', 'income'),
				{ 'us.f1040.l5b': '14000.00', 'us.f1040.l6b': '5000.00' },
				[]
			)
		).toMatchObject({ prefix: 'Taxable', formatted: '$19,000.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(makeBucket('other_income', 'income'), { 'us.sch1.l8z': '800.00' }, [])
		).toMatchObject({ prefix: null, formatted: '$800.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(
				makeBucket('payments_penalties', 'other'),
				{ 'us.f1040.l26': '2500.00' },
				[]
			)
		).toMatchObject({ prefix: 'Paid', formatted: '$2,500.00', tone: 'positive' });

		expect(
			computeTopicCardAmount(makeBucket('foreign_tax', 'other'), { 'us.sch3.l1': '48.00' }, [])
		).toMatchObject({ prefix: 'Credit', formatted: '$48.00', tone: 'positive' });

		expect(computeTopicCardAmount(makeBucket('itemized_charity', 'deductions'), {}, [])).toBeNull();
	});

	it('sums proceeds across multi-line Form 1099-B statements', () => {
		const multi1099b = makeDoc('1099-b', {
			payer_name: 'Synthetic Broker',
			'lines.0.1d': '14250.50',
			'lines.1.1d': '31000.25'
		});
		expect(computeIncomeDocCardSummary('1099-b', [multi1099b])).toEqual({
			count: 1,
			cents: 4525075n,
			prefix: 'Proceeds',
			formatted: '$45,250.75'
		});
		expect(computeTopicCardAmount(makeBucket('investments', 'income'), {}, [multi1099b])).toMatchObject({
			prefix: 'Proceeds',
			formatted: '$45,250.75',
			tone: 'neutral'
		});
	});
});
