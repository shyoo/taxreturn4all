import { describe, expect, it } from 'vitest';
import {
	DECEASED_PERSONAL_FACTS,
	MFS_ONLY_PERSONAL_FACTS,
	filterComputableProgressQuestions,
	formatFormLineValue,
	isInternalFormLine,
	normalizeInterviewPage,
	partitionPersonInstanceQuestions,
	partitionPersonalStepQuestions,
	resolveFactTarget,
	resolveFormLineDescription,
	sanitizeHelpText,
	sortFormLines,
	topicsForStage
} from './guided';
import { formatCitation } from '../util/citation';
import { classifyDiagnostic, sanitizeDiagnosticMessage } from './progress';
import type { FormLine, InterviewPage, Question } from './types';

function makePersonalQuestion(overrides: Partial<Question> & { fact: string }): Question {
	return {
		kind: 'bool',
		label: overrides.label ?? overrides.fact,
		required: false,
		stage: 'personal',
		topic: overrides.topic ?? 'marital_life_events',
		order: overrides.order ?? 100,
		advanced: false,
		value: null,
		...overrides
	};
}

const SAMPLE_MARRIED_QUESTIONS: Question[] = [
	makePersonalQuestion({
		fact: 'us.taxpayer.dob',
		kind: 'date',
		topic: 'about_you',
		label: 'Your date of birth'
	}),
	makePersonalQuestion({
		fact: 'us.taxpayer.marital_status_dec31',
		kind: 'choice',
		topic: 'marital_life_events',
		label: 'What was your marital status on December 31, 2025?',
		value: 'married'
	}),
	makePersonalQuestion({
		fact: 'us.taxpayer.spouse_date_of_death',
		kind: 'date',
		topic: 'marital_life_events',
		label: 'If your spouse passed away in 2023, 2024, or 2025, enter their date of death'
	}),
	makePersonalQuestion({
		fact: 'us.taxpayer.date_of_death',
		kind: 'date',
		topic: 'marital_life_events',
		label: 'Date of death (only if filing for a deceased taxpayer)'
	}),
	makePersonalQuestion({
		fact: 'us.spouse.dob',
		kind: 'date',
		topic: 'spouse',
		label: "Spouse's date of birth"
	}),
	makePersonalQuestion({
		fact: 'us.spouse.date_of_death',
		kind: 'date',
		topic: 'spouse',
		label: "Spouse's date of death (if applicable)"
	}),
	makePersonalQuestion({
		fact: 'us.spouse.itemizes_separate',
		kind: 'bool',
		topic: 'spouse',
		label: 'Spouse itemizes separate'
	}),
	makePersonalQuestion({
		fact: 'us.spouse.lived_apart_all_year',
		kind: 'bool',
		topic: 'spouse',
		label: 'Spouse lived apart all year'
	}),
	makePersonalQuestion({
		fact: 'us.filing_status',
		kind: 'choice',
		topic: 'filing_status',
		label: 'Choose your 2025 filing status',
		value: 'mfj'
	})
];

describe('Personal interview UX invariants', () => {
	it('hides MFS-only questions and deduplicates/gates death-date questions on Step 2', () => {
		const step2 = partitionPersonalStepQuestions(SAMPLE_MARRIED_QUESTIONS, 'marital_life_events', 'mfj');
		const primaryFacts = step2.primaryQuestions.map((q) => q.fact);
		const deceasedFacts = step2.deceasedQuestions.map((q) => q.fact);

		expect(step2.hasDeceasedAnswers).toBe(false);
		expect(primaryFacts).toContain('us.taxpayer.marital_status_dec31');
		expect(primaryFacts).toContain('us.spouse.dob');
		for (const id of DECEASED_PERSONAL_FACTS) {
			expect(primaryFacts).not.toContain(id);
		}
		for (const id of MFS_ONLY_PERSONAL_FACTS) {
			expect(primaryFacts).not.toContain(id);
			expect(deceasedFacts).not.toContain(id);
		}
		// Duplicate us.spouse.date_of_death is suppressed when us.taxpayer.spouse_date_of_death is present.
		expect(deceasedFacts).toEqual([
			'us.taxpayer.spouse_date_of_death',
			'us.taxpayer.date_of_death'
		]);
		expect(step2.deceasedQuestions.map((q) => q.label)).toEqual([
			"Spouse's date of death (2023–2025)",
			"Taxpayer's date of death (only if filing for a deceased taxpayer)"
		]);
	});

	it('marks hasDeceasedAnswers true when a saved return already has a death date', () => {
		const withDate = SAMPLE_MARRIED_QUESTIONS.map((q) =>
			q.fact === 'us.taxpayer.spouse_date_of_death' ? { ...q, value: '2024-06-15' } : q
		);
		const step2 = partitionPersonalStepQuestions(withDate, 'marital_life_events', 'qss');
		expect(step2.hasDeceasedAnswers).toBe(true);
		expect(step2.deceasedQuestions.map((q) => q.fact)).toEqual([
			'us.taxpayer.spouse_date_of_death',
			'us.taxpayer.date_of_death'
		]);
	});

	it('places MFS-only spouse questions on Step 4 only when Married Filing Separately is chosen', () => {
		for (const status of [null, 'single', 'mfj', 'hoh', 'qss']) {
			const step4 = partitionPersonalStepQuestions(SAMPLE_MARRIED_QUESTIONS, 'filing_status', status);
			expect(step4.primaryQuestions.map((q) => q.fact)).toEqual(['us.filing_status']);
		}

		const mfsStep4 = partitionPersonalStepQuestions(SAMPLE_MARRIED_QUESTIONS, 'filing_status', 'mfs');
		expect(mfsStep4.primaryQuestions.map((q) => q.fact)).toEqual([
			'us.filing_status',
			'us.spouse.itemizes_separate',
			'us.spouse.lived_apart_all_year'
		]);
		expect(mfsStep4.primaryQuestions[1].label).toBe(
			'Does your spouse itemize deductions on a separate return?'
		);
		expect(mfsStep4.primaryQuestions[2].label).toBe(
			'Did you and your spouse live apart for the entire tax year?'
		);
	});

	it('routes MFS-only spouse facts to Step 4 in Audit Check jumpToFix targets', () => {
		expect(resolveFactTarget('us.spouse.itemizes_separate', false).personalStep).toBe(3);
		expect(resolveFactTarget('us.spouse.lived_apart_all_year', false).personalStep).toBe(3);
		expect(resolveFactTarget('us.spouse.dob', false).personalStep).toBe(1);
	});
});

describe('FormsView & interview normalization UX invariants', () => {
	it('sorts IRS/FTB lines in natural numerical order rather than lexicographic ASCII', () => {
		const input: FormLine[] = [
			{ id: 'us.f1040.agi_before_passive_loss', label: 'f1040 agi before passive loss', value: '0.00', computed: false },
			{ id: 'us.f1040.l37', label: 'Amount you owe', value: '0.00', computed: true },
			{ id: 'us.f1040.l10', label: 'Adjustments', value: '0.00', computed: true },
			{ id: 'us.f1040.l11b', label: 'Adjusted gross income', value: '93250.00', computed: true },
			{ id: 'us.f1040.l1b', label: 'Taxable interest', value: '1250.00', computed: true },
			{ id: 'us.f1040.l1a', label: 'Wages, salaries, tips', value: '92000.00', computed: true },
			{ id: 'us.f1040.ws.tax', label: 'Worksheet line', value: '0.00', computed: true }
		];
		expect(sortFormLines(input).map((l) => l.id)).toEqual([
			'us.f1040.l1a',
			'us.f1040.l1b',
			'us.f1040.l10',
			'us.f1040.l11b',
			'us.f1040.l37',
			'us.f1040.agi_before_passive_loss',
			'us.f1040.ws.tax'
		]);
		expect(isInternalFormLine('us.f1040', input[0])).toBe(true);
		expect(isInternalFormLine('us.f1040', input[6])).toBe(true);
		expect(isInternalFormLine('us.f1040', input[5])).toBe(false);
	});

	it('formats count lines as plain integers and resolves raw CA 540 descriptions', () => {
		expect(
			formatFormLineValue({
				id: 'ca.f540.l7.count',
				label: 'ca.f540.l7.count',
				value: '2',
				computed: true
			})
		).toBe('2');
		expect(
			formatFormLineValue({
				id: 'ca.f540.l17',
				label: 'California AGI',
				value: '93250.00',
				computed: true
			})
		).toBe('$93,250.00');
		expect(
			resolveFormLineDescription({
				id: 'ca.f540.l13',
				label: 'us.f1040.l11b',
				value: '93250.00',
				computed: true
			})
		).toBe('Federal adjusted gross income (from Form 1040 Line 11)');
		expect(
			resolveFormLineDescription({
				id: 'ca.f540.is_blind',
				label: 'is_blind',
				value: 'false',
				computed: true
			})
		).not.toMatch(/is_blind/);
	});

	it('normalizes Form 2210 bools, hides duplicate/computed facts, and prevents duplicate Educator labels', () => {
		const rawPage: InterviewPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 11 },
			groups: [
				{
					group: 'us.rental.property',
					kind: 'us.rental.property',
					label: 'Rental property',
					help: '',
					citation: '',
					count: 0,
					max: 3,
					can_add: true,
					instances: []
				},
				{
					group: 'us.person',
					kind: 'us.person',
					label: 'Household person',
					help: '',
					citation: '',
					count: 1,
					max: 8,
					can_add: true,
					instances: [
						{
							id: '0',
							index: 0,
							title: 'Household person 1',
							removable: true,
							blocked_by: [],
							groups: [],
							questions: [
								makePersonalQuestion({
									fact: 'us.person.0.eic_claim_relinquished',
									topic: 'family',
									label: 'Person 0 EIC claim relinquished'
								})
							]
						}
					]
				}
			],
			questions: [
				makePersonalQuestion({
					fact: 'us.prior.no_tax_liability_2024',
					kind: 'money',
					stage: 'other',
					topic: 'payments_penalties',
					label: 'Prior no tax liability 2024'
				}),
				makePersonalQuestion({
					fact: 'us.prior.tax_2025',
					kind: 'money',
					stage: 'other',
					topic: 'payments_penalties',
					label: 'Prior tax 2025'
				}),
				makePersonalQuestion({
					fact: 'us.estimated_payments_made',
					kind: 'money',
					stage: undefined,
					topic: undefined,
					advanced: true,
					label: 'Estimated tax payments made'
				}),
				makePersonalQuestion({
					fact: 'ca.residency.status',
					kind: 'choice',
					stage: 'state',
					topic: 'state_core',
					label: 'California residency status',
					choices: [{ value: 'full_year', label: 'Full-year California resident (Form 540)' }]
				}),
				makePersonalQuestion({
					fact: 'ca.residency',
					kind: 'choice',
					stage: 'state',
					topic: 'state_core',
					label: 'California residency (full_year_resident, part_year_resident, nonresident)'
				}),
				makePersonalQuestion({
					fact: 'us.sche.l23a',
					kind: 'money',
					stage: 'income',
					topic: 'rental',
					value: '0.00',
					label: 'Schedule E line l23a'
				}),
				makePersonalQuestion({
					fact: 'us.f4562.sche.building_basis',
					kind: 'money',
					stage: 'income',
					topic: 'rental',
					label: '27.5-year residential rental building basis'
				}),
				makePersonalQuestion({
					fact: 'us.scha.mortgage.no_interest',
					kind: 'money',
					stage: 'deductions',
					topic: 'itemized_home',
					label: 'Schedule A mortgage no interest'
				}),
				makePersonalQuestion({
					fact: 'us.taxpayer.educator_expenses',
					kind: 'money',
					stage: 'deductions',
					topic: 'education',
					label: 'Your qualified educator expenses (up to $300)'
				}),
				makePersonalQuestion({
					fact: 'us.taxpayer.is_eligible_educator',
					kind: 'bool',
					stage: 'deductions',
					topic: 'education',
					label: 'Your qualified educator expenses (up to $300)'
				}),
				makePersonalQuestion({
					fact: 'us.capital_loss.prior.schd_l7',
					kind: 'money',
					stage: 'income',
					topic: 'investments',
					help: 'Enter schd_l7. Repeat * for each document or person.',
					label: 'Capital loss prior schd_l7'
				})
			]
		};

		const normalized = normalizeInterviewPage(rawPage, 2025);
		const facts = normalized.questions.map((q) => q.fact);

		expect(facts).not.toContain('us.prior.tax_2025');
		expect(facts).not.toContain('ca.residency');
		expect(facts).not.toContain('us.sche.l23a');
		expect(facts).not.toContain('us.f4562.sche.building_basis');
		expect(facts).not.toContain('us.scha.mortgage.no_interest');

		const f2210Bool = normalized.questions.find((q) => q.fact === 'us.prior.no_tax_liability_2024');
		expect(f2210Bool?.kind).toBe('bool');

		const estPay = normalized.questions.find((q) => q.fact === 'us.estimated_payments_made');
		expect(estPay?.advanced).toBe(false);
		expect(estPay?.topic).toBe('payments_penalties');

		// Educator bool comes before dollar input and labels are unique
		const eduIdx = facts.indexOf('us.taxpayer.is_eligible_educator');
		const expIdx = facts.indexOf('us.taxpayer.educator_expenses');
		expect(eduIdx).toBeGreaterThanOrEqual(0);
		expect(eduIdx).toBeLessThan(expIdx);
		const eduLabels = normalized.questions
			.filter((q) => q.topic === 'education')
			.map((q) => q.label);
		expect(new Set(eduLabels).size).toBe(eduLabels.length);

		// Zero snake_case or Repeat * boilerplate or Person 0 leaks
		for (const q of normalized.questions) {
			expect(q.label).not.toMatch(/schd_l7|Person\s+0\b/i);
			expect(q.help ?? '').not.toMatch(/Repeat\s+\*/i);
		}
		expect(normalized.groups[1].instances[0].questions[0].label).not.toMatch(/Person\s+0\b/);
		expect(normalized.groups[1].instances[0].questions[0].label).toContain('Person 1:');

		// Income topics do not report phantom activity with computed Schedule E lines removed, and include K-1 on TY2025
		const incomeBuckets = topicsForStage('income', normalized.questions, normalized.groups, 2025);
		const rentalBucket = incomeBuckets.find((b) => b.meta.id === 'rental');
		expect(rentalBucket?.hasActivity).toBe(false);
		expect(rentalBucket?.meta.subtitle).toContain('K-1');
		expect(filterComputableProgressQuestions(normalized.questions).some((q) => q.fact === 'us.sche.l23a')).toBe(false);
	});

	it('keeps visible ca.residency on TY2026 when ca.residency.status is advanced and hides it on TY2025', () => {
		const ty2026CaPage = {
			section: 'california',
			title: 'California resident return',
			progress: { done: 0, total: 2 },
			groups: [],
			questions: [
				makePersonalQuestion({
					fact: 'ca.residency.status',
					kind: 'choice',
					stage: 'state',
					topic: 'state_core',
					advanced: true,
					label: 'California residency status'
				}),
				makePersonalQuestion({
					fact: 'ca.residency',
					kind: 'choice',
					stage: 'state',
					topic: 'state_core',
					advanced: false,
					label: 'California residency'
				})
			]
		};
		const normalized2026 = normalizeInterviewPage(ty2026CaPage, 2026);
		expect(normalized2026.questions.map((q) => q.fact)).toContain('ca.residency');

		const ty2025CaPage = {
			...ty2026CaPage,
			questions: ty2026CaPage.questions.map((q) =>
				q.fact === 'ca.residency.status' ? { ...q, advanced: false } : q
			)
		};
		const normalized2025 = normalizeInterviewPage(ty2025CaPage, 2025);
		expect(normalized2025.questions.map((q) => q.fact)).not.toContain('ca.residency');
		expect(normalized2025.questions.map((q) => q.fact)).toContain('ca.residency.status');
	});

	it('tailors Step 3 us.person questions by age, relationship, and months lived together', () => {
		const makeDependentQuestions = (overrides: Record<string, Question['value']> = {}): Question[] => {
			const defs: Array<[string, Question['kind']]> = [
				['relationship', 'choice'],
				['citizenship', 'choice'],
				['dob', 'date'],
				['months_lived_with_taxpayer', 'count'],
				['lived_with_taxpayer_more_than_half_year', 'bool'],
				['residency_birth_death_exception_confirmed', 'bool'],
				['is_full_time_student', 'bool'],
				['is_permanently_totally_disabled', 'bool'],
				['provided_over_half_own_support', 'bool'],
				['taxpayer_provided_over_half_support', 'bool'],
				['gross_income', 'money'],
				['ssn_valid_for_employment', 'bool'],
				['ssn_valid_for_eic', 'bool'],
				['has_valid_tin', 'bool'],
				['eic_home_in_us_confirmed', 'bool'],
				['files_joint_return', 'bool'],
				['is_married', 'bool'],
				['taxpayer_paid_over_half_parent_home', 'bool'],
				['has_competing_claim', 'bool'],
				['custodial_parent_released_claim', 'bool']
			];
			return defs.map(([suffix, kind]) =>
				makePersonalQuestion({
					fact: `us.person.0.${suffix}`,
					kind,
					value: suffix in overrides ? overrides[suffix] : null
				})
			);
		};

		// Age 7 child (2018-01-01): adult/college/support/newborn questions are tucked into optional
		const age7 = partitionPersonInstanceQuestions(
			makeDependentQuestions({
				relationship: 'son',
				dob: { date: '2018-01-01' },
				months_lived_with_taxpayer: 12,
				ssn_valid_for_employment: true
			}),
			2025
		);
		expect(age7.age).toBe(7);
		expect(age7.tailoringNote).toContain('Age 7');
		const core7 = age7.core.map((q) => q.fact.split('.').pop());
		expect(core7).toEqual([
			'relationship',
			'citizenship',
			'dob',
			'months_lived_with_taxpayer',
			'ssn_valid_for_employment',
			'eic_home_in_us_confirmed'
		]);

		// Newborn (2025-04-02, 4 months) keeps birth/death exception and >half-year check visible
		const newborn = partitionPersonInstanceQuestions(
			makeDependentQuestions({
				relationship: 'daughter',
				dob: { date: '2025-04-02' },
				months_lived_with_taxpayer: 4
			}),
			2025
		);
		const coreNewborn = newborn.core.map((q) => q.fact.split('.').pop());
		expect(coreNewborn).toContain('lived_with_taxpayer_more_than_half_year');
		expect(coreNewborn).toContain('residency_birth_death_exception_confirmed');
		expect(coreNewborn).not.toContain('is_full_time_student');

		// Age 21 student (2004-03-01) shows student/income/support/SSN checks
		const student21 = partitionPersonInstanceQuestions(
			makeDependentQuestions({
				relationship: 'son',
				dob: { date: '2004-03-01' },
				months_lived_with_taxpayer: 12
			}),
			2025
		);
		const coreStudent = student21.core.map((q) => q.fact.split('.').pop());
		expect(coreStudent).toContain('is_full_time_student');
		expect(coreStudent).toContain('gross_income');
		expect(coreStudent).toContain('has_valid_tin');
		expect(coreStudent).not.toContain('ssn_valid_for_employment');

		// Parent shows parent-home upkeep & support checks
		const parent = partitionPersonInstanceQuestions(
			makeDependentQuestions({
				relationship: 'parent',
				dob: { date: '1955-06-01' }
			}),
			2025
		);
		const coreParent = parent.core.map((q) => q.fact.split('.').pop());
		expect(coreParent).toContain('taxpayer_paid_over_half_parent_home');
		expect(coreParent).toContain('taxpayer_provided_over_half_support');
		expect(coreParent).toContain('gross_income');
	});

	it('rewrites raw EIC, CalEITC, and HSA catalog jargon into plain English', () => {
		const rawPage: InterviewPage = {
			section: 'federal',
			title: 'Federal return facts',
			progress: { done: 0, total: 8 },
			groups: [],
			questions: [
				makePersonalQuestion({ fact: 'us.eic.opt_out', kind: 'bool', stage: 'deductions', topic: 'family_credits', label: 'EIC opt out' }),
				makePersonalQuestion({ fact: 'us.eic.worksheet1_required', kind: 'bool', stage: 'deductions', topic: 'family_credits', label: 'EIC worksheet1 required' }),
				makePersonalQuestion({ fact: 'us.main_home_in_us_over_half_year', kind: 'bool', stage: 'deductions', topic: 'family_credits', label: 'Main home in us over half year' }),
				makePersonalQuestion({ fact: 'us.taxpayer.is_qualifying_child_of_another', kind: 'bool', stage: 'deductions', topic: 'family_credits', label: 'Taxpayer is qualifying child of another' }),
				makePersonalQuestion({ fact: 'us.taxpayer.ssn_valid_for_eic', kind: 'bool', stage: 'deductions', topic: 'family_credits', label: 'Taxpayer SSN valid for EIC' }),
				makePersonalQuestion({ fact: 'us.eic.prior_disallowance', kind: 'choice', stage: 'deductions', topic: 'family_credits', label: 'EIC disallowance status for 2025' }),
				makePersonalQuestion({ fact: 'ca.ftb3514.opt_out', kind: 'bool', stage: 'state', topic: 'state_credits', label: 'CalEITC opt out' }),
				makePersonalQuestion({ fact: 'us.hsa.taxpayer.year_end_value', kind: 'money', stage: 'deductions', topic: 'hsa', label: 'HSA year end value' })
			]
		};
		const normalized = normalizeInterviewPage(rawPage, 2025);
		for (const q of normalized.questions) {
			expect(q.label, q.fact).not.toMatch(/\bopt\s+out\b/i);
			expect(q.label, q.fact).not.toMatch(/\bworksheet\d+\b/i);
			expect(q.label, q.fact).not.toMatch(/\bin\s+us\b/);
			expect(q.label, q.fact).not.toMatch(/^Taxpayer is qualifying child/i);
		}
	});

	it('guards Round-2 citation, routing, diagnostic classification, and jargon invariants', () => {
		const cited = formatCitation(
			'irs.blank.f8889.2025 p.1; irs.i5329.2025 p.8 line 43; i1116 (2025) p.2; i8960 (2025) p.18'
		);
		expect(cited).not.toMatch(/irs\.blank\./i);
		expect(cited).not.toMatch(/\bi(?:1116|5329|8960)\b/i);
		expect(cited).not.toMatch(/p\.8line/i);

		expect(resolveFactTarget('us.f8960.l9b', false).stage).not.toBe('personal');
		expect(
			resolveFactTarget('us.investment_expenses.state_local_tax_alloc', false).stage
		).not.toBe('personal');

		expect(
			classifyDiagnostic({
				severity: 'error',
				message: 'Select a valid filing status',
				ids: ['us.filing_status']
			})
		).toBe('upcoming');
		expect(
			classifyDiagnostic({
				severity: 'unsupported',
				message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
				ids: ['ca.health_coverage.full_year']
			})
		).toBe('upcoming');
		expect(
			classifyDiagnostic({
				severity: 'info',
				message: 'Form 8960 note',
				ids: ['us.f8960.l9b']
			})
		).toBe('info');

		const hsaMsg = sanitizeDiagnosticMessage(
			'Enter first-day eligible coverage (none includes Medicare/disqualifying coverage)'
		);
		expect(hsaMsg).not.toMatch(/none includes Medicare/i);
		expect(hsaMsg).toMatch(/choose 'None'/i);

		const niitMsg = sanitizeDiagnosticMessage(
			'Form 8960 line 9b allocates the deducted income taxes by the ratio of line 8 to AGI, the method the IRS illustrates; enter an allocation to use another reasonable method or to add investment property taxes'
		);
		expect(niitMsg).toMatch(/automatically allocated/i);
		expect(niitMsg).not.toMatch(/method the IRS illustrates/i);
	});

	it('strips boilerplate return-input and citation-only stubs in sanitizeHelpText while preserving plain English', () => {
		expect(
			sanitizeHelpText('California return input. See FTB 540 Booklet (2025) pp.12-21, Form 540 lines 6-115.')
		).toBeUndefined();
		expect(
			sanitizeHelpText('New York return input. See Form IT-201 (2025); IT-201-I (2025).')
		).toBeUndefined();
		expect(
			sanitizeHelpText('Enter this value if it applies to your 2025 return. See IRS Pub 17.')
		).toBeUndefined();
		expect(
			sanitizeHelpText('Enter foo bar. Use the cited instructions to establish eligibility; amounts are dollars. Repeat * for each document or person.')
		).toBeUndefined();
		expect(sanitizeHelpText('See Form 1040 instructions.')).toBeUndefined();
		expect(
			sanitizeHelpText(
				'California use tax applies only to untaxed out-of-state items. Repeat * for each document or person.'
			)
		).toBe('California use tax applies only to untaxed out-of-state items.');
	});
});
