import { formatMoney } from '../util/money';
import type { FormLine, InterviewPage, Question, RepeatGroup, ResumeState } from './types';

export type GuidedStageId = 'personal' | 'income' | 'deductions' | 'other' | 'state';

export type PersonalStepId =
	| 'about_you'
	| 'marital_life_events'
	| 'family'
	| 'filing_status'
	| 'health';

/** Index of the Personal & Family "Health Coverage" step in {@link PERSONAL_STEPS}. */
export const HEALTH_PERSONAL_STEP_INDEX = 4;

export const HSA_OWNERS = ['taxpayer', 'spouse'] as const;
export type HsaOwner = (typeof HSA_OWNERS)[number];

/** Form 8889 first-day-of-month HDHP eligibility ledger months (irs.i8889.2025 pp.4-5). */
export const HSA_MONTHS = [
	'january',
	'february',
	'march',
	'april',
	'may',
	'june',
	'july',
	'august',
	'september',
	'october',
	'november',
	'december'
] as const;

export type HdhpCoverage = 'none' | 'self_only' | 'family';

export function hsaMonthCoverageFact(owner: HsaOwner, month: string): string {
	return `us.hsa.${owner}.months.${month}.coverage`;
}

const STATE_HEALTH_FACT_RE = /^[a-z]{2}\.(?:health_coverage\.[a-z0-9_]+|has_full_year_health_coverage)$/;
const HSA_HEALTH_FACT_RE =
	/^us\.hsa\.(?:taxpayer|spouse)\.(?:months\.[a-z]+\.coverage|coverage|is_eligibility_confirmed)$/;

/** State individual-mandate / household coverage questions (CA, DC, MA, NJ, RI). */
export function isStateHealthCoverageFact(fact: string): boolean {
	return STATE_HEALTH_FACT_RE.test(fact);
}

/** Facts collected by the Personal & Family "Health Coverage" step. */
export function isHealthCoverageFact(fact: string): boolean {
	return isStateHealthCoverageFact(fact) || HSA_HEALTH_FACT_RE.test(fact);
}

export type HdhpSelection = HdhpCoverage | 'mixed' | null;

/**
 * Summarize an owner's twelve monthly HDHP coverage answers: a single value when all
 * twelve agree, `mixed` when coverage changed or is partially entered, `null` when unanswered.
 */
export function summarizeHdhpMonths(values: (string | null | undefined)[]): HdhpSelection {
	const answered = values.filter(
		(v): v is HdhpCoverage => v === 'none' || v === 'self_only' || v === 'family'
	);
	if (answered.length === 0) return null;
	if (answered.length === values.length && answered.every((v) => v === answered[0])) {
		return answered[0];
	}
	return 'mixed';
}

export interface PersonalStepMeta {
	id: PersonalStepId;
	index: number;
	label: string;
	title: string;
	intro: string;
}

export interface TopicMeta {
	id: string;
	stage: Exclude<GuidedStageId, 'personal'>;
	title: string;
	subtitle: string;
	groupKinds?: string[];
}

export interface TopicBucket {
	meta: TopicMeta;
	questions: Question[];
	groups: RepeatGroup[];
	doneCount: number;
	totalCount: number;
	hasActivity: boolean;
}

export interface FilingStatusCard {
	value: 'single' | 'mfj' | 'mfs' | 'hoh' | 'qss';
	title: string;
	summary: string;
	qualified: boolean;
	recommended: boolean;
	selected: boolean;
}

export interface FactTarget {
	section: string;
	stage: GuidedStageId;
	personalStep?: number;
	topic?: string;
	groupId?: string;
	instanceIndex?: number;
	advanced?: boolean;
	isFallback?: boolean;
}

export const DECEASED_PERSONAL_FACT_IDS = [
	'us.taxpayer.date_of_death',
	'us.taxpayer.spouse_date_of_death',
	'us.spouse.date_of_death',
	'us.taxpayer.remarried_before_end_of_year',
	'us.taxpayer.qualified_mfj_in_death_year'
] as const;

export const DECEASED_PERSONAL_FACTS = new Set<string>(DECEASED_PERSONAL_FACT_IDS);

export const MFS_ONLY_PERSONAL_FACTS = new Set<string>([
	'us.spouse.itemizes_separate',
	'us.spouse.lived_apart_all_year'
]);

export interface PartitionedPersonalStep {
	primaryQuestions: Question[];
	deceasedQuestions: Question[];
	hasDeceasedAnswers: boolean;
}

function normalizePersonalQuestion(q: Question): Question {
	if (q.fact === 'us.taxpayer.date_of_death') {
		return {
			...q,
			label: "Taxpayer's date of death (only if filing for a deceased taxpayer)"
		};
	}
	if (q.fact === 'us.taxpayer.spouse_date_of_death' || q.fact === 'us.spouse.date_of_death') {
		return {
			...q,
			label: "Spouse's date of death (2023–2025)"
		};
	}
	if (q.fact === 'us.spouse.itemizes_separate') {
		return {
			...q,
			label: 'Does your spouse itemize deductions on a separate return?',
			help:
				q.help ??
				'If you file Married Filing Separately and your spouse itemizes, IRS rules set your standard deduction to $0 so you must also itemize.'
		};
	}
	if (q.fact === 'us.spouse.lived_apart_all_year') {
		return {
			...q,
			label: 'Did you and your spouse live apart for the entire tax year?',
			help:
				q.help ??
				'Affects Social Security taxation, IRA deductions, and credit limits on a Married Filing Separately return.'
		};
	}
	return q;
}

function isNonEmptyFactValue(val: unknown): boolean {
	if (val === null || val === undefined) return false;
	if (typeof val === 'string') return val.trim().length > 0;
	return true;
}

export function partitionPersonalStepQuestions(
	questions: Question[],
	stepId: PersonalStepId,
	filingStatus: string | null
): PartitionedPersonalStep {
	if (stepId === 'about_you') {
		return {
			primaryQuestions: questions.filter(
				(q) => !q.advanced && q.stage === 'personal' && q.topic === 'about_you'
			),
			deceasedQuestions: [],
			hasDeceasedAnswers: false
		};
	}

	if (stepId === 'marital_life_events') {
		const stepPool = questions.filter(
			(q) =>
				!q.advanced &&
				q.stage === 'personal' &&
				(q.topic === 'marital_life_events' || q.topic === 'spouse')
		);
		const hasPrimarySpouseDeath = stepPool.some(
			(q) => q.fact === 'us.taxpayer.spouse_date_of_death'
		);
		const primaryQuestions: Question[] = [];
		const deceasedQuestions: Question[] = [];
		let hasDeceasedAnswers = false;

		for (const q of stepPool) {
			if (MFS_ONLY_PERSONAL_FACTS.has(q.fact)) {
				continue;
			}
			if (DECEASED_PERSONAL_FACTS.has(q.fact)) {
				if (isNonEmptyFactValue(q.value)) {
					hasDeceasedAnswers = true;
				}
				if (q.fact === 'us.spouse.date_of_death' && hasPrimarySpouseDeath) {
					continue;
				}
				deceasedQuestions.push(normalizePersonalQuestion(q));
			} else {
				primaryQuestions.push(q);
			}
		}

		return { primaryQuestions, deceasedQuestions, hasDeceasedAnswers };
	}

	if (stepId === 'filing_status') {
		const primaryQuestions: Question[] = questions.filter(
			(q) => !q.advanced && q.stage === 'personal' && q.topic === 'filing_status'
		);
		if (filingStatus === 'mfs') {
			for (const factId of ['us.spouse.itemizes_separate', 'us.spouse.lived_apart_all_year']) {
				const q = questions.find((item) => item.fact === factId && !item.advanced);
				if (q) {
					primaryQuestions.push(normalizePersonalQuestion(q));
				}
			}
		}
		return {
			primaryQuestions,
			deceasedQuestions: [],
			hasDeceasedAnswers: false
		};
	}

	return {
		primaryQuestions: [],
		deceasedQuestions: [],
		hasDeceasedAnswers: false
	};
}

export const PERSONAL_STEPS: PersonalStepMeta[] = [
	{
		id: 'about_you',
		index: 0,
		label: '1. About You',
		title: 'About you',
		intro: 'Start with your name, address, date of birth, and basic eligibility details.'
	},
	{
		id: 'marital_life_events',
		index: 1,
		label: '2. Life Events',
		title: 'Marital status & life events',
		intro:
			'Tell us if you were married, divorced, legally separated, or experienced the death of a spouse so we can unlock the right tax rules.'
	},
	{
		id: 'family',
		index: 2,
		label: '3. Family & Dependents',
		title: 'Family, children & dependents',
		intro:
			'Add only children, parents, or other dependents you support — do not add yourself or your spouse (already entered in Steps 1 and 2). Leave blank if you have none.'
	},
	{
		id: 'filing_status',
		index: 3,
		label: '4. Filing Status',
		title: 'Choose your filing status',
		intro:
			'Based on IRS Publication 501 and your household answers above, select the filing status that fits your situation.'
	},
	{
		id: 'health',
		index: HEALTH_PERSONAL_STEP_INDEX,
		label: '5. Health Coverage',
		title: 'Health insurance coverage',
		intro:
			'Tell us about your health insurance during the year — including a High-Deductible Health Plan (HDHP) with an HSA, and any state coverage requirement.'
	}
];

export const GUIDED_TOPICS: TopicMeta[] = [
	// Wages & Income
	{
		id: 'self_employment',
		stage: 'income',
		title: 'Self-Employment & Freelance (Schedule C)',
		subtitle: '1099-NEC, sole proprietorship income, business expenses, and vehicles',
		groupKinds: ['us.schc']
	},
	{
		id: 'rental',
		stage: 'income',
		title: 'Rental Properties & Royalties (Schedule E)',
		subtitle: 'Rental properties (Form 4562) and Schedule K-1 pass-through income (1065 / 1120-S / 1041)',
		groupKinds: ['us.rental.property', 'us.k1']
	},
	{
		id: 'investments',
		stage: 'income',
		title: 'Stocks, Crypto & Investment Details',
		subtitle: 'Stock sales (1099-B), crypto & digital assets, and multi-year capital loss carryovers'
	},
	{
		id: 'retirement_income',
		stage: 'income',
		title: 'Retirement & Social Security Details',
		subtitle: 'Early distribution exceptions and additional 1099-R / Social Security adjustments'
	},
	{
		id: 'other_income',
		stage: 'income',
		title: 'Other Income & Prior-Year Refunds',
		subtitle: '2024 itemized deduction check and other Schedule 1 income'
	},

	// Deductions & Credits
	{
		id: 'family_credits',
		stage: 'deductions',
		title: 'Earned Income & Family Credits (EIC / Child Tax)',
		subtitle: 'Earned Income Credit questions and family credit confirmations'
	},
	{
		id: 'education',
		stage: 'deductions',
		title: 'Education Credits & Students (Form 8863)',
		subtitle: 'College tuition (AOTC / Lifetime Learning) per eligible student',
		groupKinds: ['us.edu.student']
	},
	{
		id: 'dependent_care',
		stage: 'deductions',
		title: 'Child & Dependent Care (Form 2441)',
		subtitle: 'Daycare, preschool, or care provider expenses paid so you could work'
	},
	{
		id: 'itemized_home',
		stage: 'deductions',
		title: 'Home Mortgage & Property Taxes (Schedule A)',
		subtitle: 'Mortgage interest (Form 1098), real estate taxes, and state/local taxes'
	},
	{
		id: 'itemized_charity',
		stage: 'deductions',
		title: 'Charitable Donations',
		subtitle: 'Cash and noncash contributions to qualified charitable organizations'
	},
	{
		id: 'charity_f8283',
		stage: 'deductions',
		title: 'Large Noncash Donations (Form 8283)',
		subtitle: 'Donated household items, clothing, or property totaling over $500'
	},
	{
		id: 'itemized_medical',
		stage: 'deductions',
		title: 'Medical & Dental Expenses',
		subtitle: 'Qualified out-of-pocket medical and dental costs exceeding 7.5% of AGI'
	},
	{
		id: 'hsa',
		stage: 'deductions',
		title: 'Health Savings Accounts (HSA / Form 8889)',
		subtitle: 'HDHP coverage type, personal contributions, and qualified medical distributions'
	},
	{
		id: 'f8962',
		stage: 'deductions',
		title: 'Marketplace Health Insurance (Form 1095-A / 8962)',
		subtitle: 'Premium Tax Credit (PTC) & Advance PTC reconciliation',
		groupKinds: ['us.1095a']
	},
	{
		id: 'obbba_2025',
		stage: 'deductions',
		title: '2025 Tip, Overtime, Senior & Car Loan Deductions',
		subtitle: 'Special TY2025 deductions under Schedule 1-A'
	},
	{
		id: 'retirement_contrib',
		stage: 'deductions',
		title: 'IRA Contributions & Saver’s Credit (Form 8880)',
		subtitle: 'Traditional & Roth IRA contributions, Backdoor Roth (Form 8606), Mega Backdoor Roth guide, and Form 8880'
	},

	// Other Taxes & Payments
	{
		id: 'payments_penalties',
		stage: 'other',
		title: 'Payments, Extensions & Estimated Taxes',
		subtitle: 'Extension payments, estimated tax payments, and check/money order amount'
	},
	{
		id: 'foreign_tax',
		stage: 'other',
		title: 'Foreign Tax Credit',
		subtitle: 'Income taxes paid to foreign countries on investment or foreign earnings'
	},
	{
		id: 'foreign_accounts',
		stage: 'other',
		title: 'Foreign Accounts & Trusts (Schedule B Part III)',
		subtitle: 'Foreign bank accounts, FBAR thresholds, and foreign trusts'
	},

	// State Topics
	{
		id: 'state_nonresident',
		stage: 'state',
		title: 'Nonresident & Part-Year Residency Details',
		subtitle: 'Domicile state, days in state, and state-source income allocation'
	},
	{
		id: 'state_nyc_yonkers',
		stage: 'state',
		title: 'New York City & Yonkers Local Taxes',
		subtitle: 'City residency months, living quarters, and MCTMT details'
	},
	{
		id: 'state_credits',
		stage: 'state',
		title: 'State Tax Credits',
		subtitle: 'Other-state tax credits (OSTC), Earned Income Credit, child, and dependent care credits'
	},
	{
		id: 'state_adjustments',
		stage: 'state',
		title: 'State Income & Deduction Adjustments',
		subtitle: 'State-specific income, deduction, and filing adjustments'
	},
	{
		id: 'state_itemized',
		stage: 'state',
		title: 'New York Deductions & Modifications',
		subtitle: 'Standard vs. IT-196 itemized choice, NY 529 plan, and pension exclusions'
	}
];

export const FORM_TAB_LABELS: Record<string, string> = {
	'us.f1040': 'Form 1040 (U.S. Individual Income Tax Return)',
	'us.sch1': 'Schedule 1',
	'us.sch2': 'Schedule 2',
	'us.sch3': 'Schedule 3',
	'us.scha': 'Schedule A (Itemized Deductions)',
	'us.schb': 'Schedule B (Interest & Dividends)',
	'us.schc': 'Schedule C (Business Income)',
	'us.schd': 'Schedule D (Capital Gains & Losses)',
	'us.sche': 'Schedule E (Rental Real Estate)',
	'us.k1': 'Schedule K-1 (1065 / 1120-S / 1041)',
	'us.f8889': 'Form 8889 (Health Savings Accounts)',
	'us.f8606': 'Form 8606 (Nondeductible IRAs)',
	'us.f8959': 'Form 8959 (Additional Medicare Tax)',
	'us.f8960': 'Form 8960 (Net Investment Income Tax)',
	'us.f8582': 'Form 8582 (Passive Activity Loss)',
	'us.f4562': 'Form 4562 (Depreciation & Amortization)',
	'us.f8283': 'Form 8283 (Noncash Contributions)',
	'us.f8829': 'Form 8829 (Business Use of Home)',
	'us.schh': 'Schedule H (Household Employment)',
	'us.f5695': 'Form 5695 (Residential Energy Credit)',
	'us.f4797': 'Form 4797 (Sales of Business Property)',
	'us.f8839': 'Form 8839 (Adoption Expenses)',
	'us.f461': 'Form 461 (Excess Business Losses)',
	'us.f8814': 'Form 8814 (Child Interest & Dividends)',
	'us.f8995a': 'Form 8995-A (QBI Deduction)',
	'us.f8615': 'Form 8615 (Kiddie Tax)',
	'us.f2555': 'Form 2555 (Foreign Earned Income)',
	'us.f8962': 'Form 8962 (Premium Tax Credit)',
	'us.f1116': 'Form 1116 (Foreign Tax Credit)',
	'ca.f540': 'California Form 540 (Resident Return)',
	'ca.schca': 'CA Schedule CA (540)',
	'ca.f540nr': 'California Form 540NR (Nonresident/Part-Year)',
	'ca.schcanr': 'CA Schedule CA (540NR)',
	'ca.schd': 'CA Schedule D (Capital Gains/Losses)',
	'ca.f3532': 'CA Form 3532 (Head of Household)',
	'ca.f3506': 'CA Form 3506 (Child & Dependent Care)',
	'ca.f3801': 'CA Form 3801 (Passive Loss)',
	'ca.f3885a': 'CA Form 3885A (Depreciation)',
	'ca.schp': 'CA Schedule P (540) (AMT)',
	'ny.it201': 'New York Form IT-201 (Resident Return)',
	'ny.it196': 'NY Form IT-196 (Itemized Deductions)',
	'ny.it225': 'NY Form IT-225 (Modifications)',
	'ny.it213': 'NY Form IT-213 (Child Credit)',
	'ny.it214': 'NY Form IT-214 (Property Tax Credit)',
	'ny.it215': 'NY Form IT-215 (Earned Income Credit)',
	'ny.it216': 'NY Form IT-216 (Child Care Credit)',
	'ny.it272': 'NY Form IT-272 (College Tuition Credit)',
	'ny.y203': 'NY Form Y-203 (Yonkers Nonresident)',
	'ny.it112r': 'NY Form IT-112-R (Resident Credit)',
	'ny.it201att': 'NY Form IT-201-ATT (Other Taxes/Credits)',
	'ny.it203': 'New York Form IT-203 (Nonresident/Part-Year)',
	'ny.it203b': 'NY Form IT-203-B (Income Allocation)',
	'ny.it203att': 'NY Form IT-203-ATT (Other Taxes/Credits)',
	'ny.it360_1': 'NY Form IT-360.1 (City Change of Residence)',
	'ny.it2105_9': 'NY Form IT-2105.9 (Underpayment Penalty)',
	'ny.it209': 'NY Form IT-209 (Noncustodial EIC)',
	'ny.it227': 'NY Form IT-227 (Voluntary Contributions)',
	// Wave A Tier-2 states
	'il.il1040': 'Illinois Form IL-1040 (Individual Return)',
	'il.schm': 'IL Schedule M (Additions & Subtractions)',
	'il.schile': 'IL Schedule IL-E/EITC (Exemptions & EIC)',
	'il.schnr': 'IL Schedule NR (Nonresident/Part-Year)',
	'il.schcr': 'IL Schedule CR (Other-State Tax Credit)',
	'pa40': 'Pennsylvania Form PA-40 (Income Tax Return)',
	'pa40sp': 'PA Schedule SP (Tax Forgiveness)',
	'pa40a': 'PA Schedule A (Interest Income)',
	'pa40b': 'PA Schedule B (Dividends)',
	'pa40d': 'PA Schedule D (Capital Gains/Losses)',
	'pa.schgl': 'PA Schedule G-L (Other-State Tax Credit)',
	'nj.nj1040': 'New Jersey Form NJ-1040 (Resident Return)',
	'nj.nj1040nr': 'New Jersey Form NJ-1040NR (Nonresident Return)',
	'nj.coj': 'NJ Schedule NJ-COJ (Other-State Tax Credit)',
	'nj.sch_njdop': 'NJ Schedule NJ-DOP (Property Dispositions)',
	'nm.pit1': 'New Mexico Form PIT-1 (Resident Return)',
	'nm.pitadj': 'NM Schedule PIT-ADJ (Additions/Deductions)',
	'nm.pitrc': 'NM Schedule PIT-RC (Rebates and Credits)',
	'va.f760': 'Virginia Form 760 (Resident Return)',
	'va.sch_adj': 'VA Schedule ADJ (Adjustments & Credits)',
	'va.scha': 'VA Schedule A (Itemized Deductions)',
	'va.f760py': 'Virginia Form 760PY (Part-Year Resident)',
	'va.f763': 'Virginia Form 763 (Nonresident Return)',
	'va.schosc': 'VA Schedule OSC (Other-State Tax Credit)',
	'ga.f500': 'Georgia Form 500 (Individual Return)',
	'ga.f500.sch1': 'GA Form 500 Schedule 1 (Adjustments)',
	'ga.f500.sch3': 'GA Form 500 Schedule 3 (Part-Year/Nonresident)',
	// Wave B Tier-2 states
	'oh.it1040': 'Ohio Form IT 1040 (Individual Return)',
	'oh.schadj': 'OH Schedule of Adjustments',
	'oh.schcr': 'OH Schedule of Credits',
	'oh.itnrc': 'OH Form IT NRC (Nonresident Credit)',
	'oh.itrc': 'OH Form IT RC (Resident Credit)',
	'nc.d400': 'North Carolina Form D-400 (Individual Return)',
	'nc.d400schs': 'NC Schedule S (Supplemental)',
	'nc.d400scha': 'NC Schedule A (Itemized Deductions)',
	'nc.d400schpn': 'NC Schedule PN (Part-Year/Nonresident)',
	'nc.d400tc': 'NC Form D-400TC (Tax Credits)',
	'mi.mi1040': 'Michigan Form MI-1040 (Individual Return)',
	'mi.sch1': 'MI Schedule 1 (Additions & Subtractions)',
	'mi.schnr': 'MI Schedule NR (Nonresident/Part-Year)',
	'mi.f4884': 'MI Form 4884 (Pension Schedule)',
	'mi.schedulew': 'MI Schedule W (Withholding)',
	// Wave C Tier-2 states
	'co.dr0104': 'Colorado Form DR 0104 (Individual Return)',
	'co.dr0104ad': 'CO Schedule DR 0104AD (Subtractions)',
	'co.dr0104pn': 'CO Form DR 0104PN (Part-Year/Nonresident)',
	'co.dr0104cr': 'CO Schedule DR 0104CR (Individual Credits)',
	'mn.m1': 'Minnesota Form M1 (Individual Return)',
	'mn.m1m': 'MN Schedule M1M (Additions & Subtractions)',
	'mn.m1nr': 'MN Schedule M1NR (Nonresident/Part-Year)',
	'mn.m1cr': 'MN Schedule M1CR (Other-State Tax Credit)',
	'mn.m1c': 'MN Schedule M1C (Nonrefundable Credits)',
	'mn.m1dqc': 'MN Schedule M1DQC (Dependents & Children)',
	'mn.m1cwfc': 'MN Schedule M1CWFC (Child & Working Family)',
	'mn.niit': 'MN Schedule NIIT (Net Investment Income)',
	'mn.m1w': 'MN Schedule M1W (Withholding)',
	'wi.form1': 'Wisconsin Form 1 (Resident Return)',
	'wi.form1npr': 'Wisconsin Form 1NPR (Nonresident/Part-Year)',
	'wi.schsb': 'WI Schedule SB (Subtractions)',
	'wi.sch2': 'WI Schedule 2 (Married Couple Credit)',
	'wi.schos': 'WI Schedule OS (Other-State Tax Credit)',
	'in.it40': 'Indiana Form IT-40 (Resident Return)',
	'in.it40pnr': 'Indiana Form IT-40PNR (Nonresident/Part-Year)',
	'in.sch1': 'IN Schedule 1 (Add-Backs)',
	'in.sch2': 'IN Schedule 2 (Deductions)',
	'in.sch3': 'IN Schedule 3 (Exemptions)',
	'in.sch5': 'IN Schedule 5 (Credits)',
	'in.sch6': 'IN Schedule 6 / G (Offset Credits)',
	'mo.f1040': 'Missouri Form MO-1040 (Individual Return)',
	'mo.moa': 'MO Form MO-A (Adjustments)',
	'mo.monri': 'MO Form MO-NRI (Income Percentage)',
	'mo.mocr': 'MO Form MO-CR (Other-State Tax Credit)',
	'mo.mowftc': 'MO Form MO-WFTC (Working Family Credit)',
	'az.f140': 'Arizona Form 140 (Resident Return)',
	'az.f140py': 'Arizona Form 140PY (Part-Year Resident)',
	'az.f140nr': 'Arizona Form 140NR (Nonresident Return)',
	'az.f309': 'AZ Form 309 (Other-State Tax Credit)',
	// Wave D Tier-2 states
	'al.f40': 'Alabama Form 40 (Resident/Part-Year)',
	'al.f40nr': 'Alabama Form 40NR (Nonresident Return)',
	'al.schrs': 'AL Schedule RS (Retirement Exclusion)',
	'al.schds': 'AL Schedule DS (Dependents)',
	'al.schcr': 'AL Schedule CR (Other-State Credit)',
	'al.schoc': 'AL Schedule OC (Other Credits)',
	'ct.f1040': 'Connecticut Form CT-1040 (Resident Return)',
	'ct.nrpy': 'Connecticut Form CT-1040NR/PY (NR/PY Return)',
	'ct.ctsi': 'CT Schedule CT-SI (CT-Source Income)',
	'ct.sch1': 'CT Schedule 1 (Modifications)',
	'ct.sch2': 'CT Schedule 2 (Qualifying Jurisdiction Credit)',
	'ct.sch3': 'CT Schedule 3 (Property Tax Credit)',
	'ct.tcs': 'CT Tax Calculation Schedule (TCS)',
	'ct.cteitc': 'CT Schedule CT-EITC (Earned Income Credit)',
	'ky.f740': 'Kentucky Form 740 (Resident Return)',
	'ky.f740np': 'Kentucky Form 740-NP (Nonresident/Part-Year)',
	'ky.f740npr': 'Kentucky Form 740-NP-R (Reciprocal Nonresident)',
	'ky.schm': 'KY Schedule M (Modifications)',
	'ky.schp': 'KY Schedule P (Pension Exclusion)',
	'ky.schitc': 'KY Schedule ITC (Individual Credits)',
	'ky.sch_itc': 'KY Schedule ITC Worksheet A (OSTC)',
	'la.it540': 'Louisiana Form IT-540 (Resident Return)',
	'la.sche': 'LA Schedule E (Adjustments to Income)',
	'la.it540b': 'Louisiana Form IT-540B (Nonresident/Part-Year)',
	'la.r10606': 'LA Form R-10606 / Sch C (OSTC)',
	'ok.f511': 'Oklahoma Form 511 (Resident Return)',
	'ok.f511nr': 'Oklahoma Form 511-NR (Nonresident/Part-Year)',
	'ok.f511tx': 'OK Form 511-TX (Other-State Tax Credit)',
	'ok.sch511a': 'OK Schedule 511-A (Subtractions)',
	'ok.sch511b': 'OK Schedule 511-B (Additions)',
	'ok.sch511d': 'OK Schedule 511-D (Itemized Deductions)',
	'ok.sch511f': 'OK Schedule 511-F (Child Credits)',
	'ok.f538s': 'OK Form 538-S (Sales Tax Relief)',
	'ok.f511eic': 'OK Form 511-EIC (Earned Income Credit)',
	'ut.tc40': 'Utah Form TC-40 (Individual Return)',
	'ut.tc40a': 'UT Schedule TC-40_A (Supplemental)',
	'ut.tc40b': 'UT Form TC-40_B (Non/Part-Year Schedule)',
	'ut.tc40s': 'UT Form TC-40_S (Other-State Tax Credit)',
	'ut.tc150': 'UT Schedule TC-150 (Credits & Recaptures)',
	'ut.tc40w': 'UT Schedule TC-40_W (Withholding)',
	// Wave E Tier-2 states
	'ia.ia1040': 'Iowa Form IA 1040 (Individual Return)',
	'ia.sch1': 'IA Schedule 1 (Modifications)',
	'ia.ia126': 'IA Schedule IA 126 (Nonresident/Part-Year)',
	'ia.ia130': 'IA Schedule IA 130 (Out-of-State Credit)',
	'ks.k40': 'Kansas Form K-40 (Individual Return)',
	'ks.schs': 'KS Schedule S (Modifications & Allocation)',
	'ks.ostc': 'KS K-40 Line 13 (Other-State Tax Credit)',
	'ms.f80105': 'Mississippi Form 80-105 (Resident Return)',
	'ms.f80107': 'MS Form 80-107 (Income & Withholding)',
	'ms.f80108': 'MS Form 80-108 (Adjustments & Contributions)',
	'ms.f80205': 'Mississippi Form 80-205 (NR/Part-Year)',
	'ms.f80160': 'MS Form 80-160 (Other-State Tax Credit)',
	'ne.f1040n': 'Nebraska Form 1040N (Individual Return)',
	'ne.sch1': 'NE Schedule I (Adjustments to Income)',
	'ne.sch2': 'NE Schedule II (Other-State Tax Credit)',
	'ne.sch3': 'NE Schedule III (Part-Year/Nonresident)',
	'wv.f_it140': 'West Virginia Form IT-140 (Individual Return)',
	'wv.sch_a': 'WV Schedule A (Nonresident/Part-Year)',
	'wv.sch_e': 'WV Schedule E (Other-State Tax Credit)',
	'wv.sch_m': 'WV Schedule M (Modifications)',
	'wv.ftc1': 'WV Schedule FTC-1 (Family Tax Credit)',
	// Wave F Tier-2 states
	'de.pitres': 'Delaware Form PIT-RES (Resident Return)',
	'de.pitnon': 'Delaware Form PIT-NON (NR/Part-Year Return)',
	'de.sch1': 'DE Schedule I (Other-State Tax Credit)',
	'de.pitrss': 'DE Form PIT-RSS (Earned Income Credit)',
	'hi.n11': 'Hawaii Form N-11 (Resident Return)',
	'hi.n15': 'Hawaii Form N-15 (Nonresident/Part-Year)',
	'hi.schcr': 'HI Schedule CR (Schedule of Tax Credits)',
	'pr.f482': 'Puerto Rico Form 482.0 (Individual Return)',
	'pr.sch_a': 'PR Schedule A Individual (Deductions)',
	'pr.sch_c': 'PR Schedule C Individual (Other-Jurisdiction Credit)',
	'pr.sch_ff': 'PR Schedule FF (Interest, Dividends & Misc)',
	'pr.sch_ie': 'PR Schedule IE (Excluded & Exempt Income)',
	'pr.sch_p': 'PR Schedule P (Gradual Adjustment)',
	'ri.ri1040': 'Rhode Island Form RI-1040 (Resident Return)',
	'ri.ri1040nr': 'Rhode Island Form RI-1040NR (NR/Part-Year)',
	'ri.ri1040nr_sch2': 'RI-1040NR Schedule II (Nonresident Allocation)',
	'ri.ri1040nr_sch3': 'RI-1040NR Schedule III (PY Allocation & OSTC)',
	'ri.schm': 'RI Schedule M (Modifications)',
	'ri.sche': 'RI Schedule E (Exemption Schedule)',
	'ri.schi': 'RI Schedule I (Child & Dependent Care)',
	'ri.sch2': 'RI-1040 Schedule II (Other-State Credit)',
	'ri.scheic': 'RI Schedule EIC (Earned Income Credit)',
	'ri.schw': 'RI Schedule W (Tax Withheld)',
	'vt.in111': 'Vermont Form IN-111 (Individual Return)',
	'vt.in112': 'VT Schedule IN-112 (Adjustments & Credits)',
	'vt.in113': 'VT Schedule IN-113 (Income Adjustment)',
	'vt.in117': 'VT Schedule IN-117 (Other-State/Province Credit)',
	'vt.in153': 'VT Schedule IN-153 (Capital Gains Exclusion)'
};

const STATE_FORM_IDS_DESC = Object.keys(FORM_TAB_LABELS)
	.filter((id) => !id.startsWith('us.') && !id.startsWith('ca.') && !id.startsWith('ny.'))
	.sort((a, b) => b.length - a.length);

const STATE_FORM_PREFIX_ALIASES: [string, string][] = [
	['ky.ostc.ws', 'ky.sch_itc'],
	['hi.ostc.ws', 'hi.schcr'],
	['de.pitres.l28.ws', 'de.sch1'],
	['de.pitnon.l45.ws', 'de.sch1'],
	['ri.ri1040nr.scheic', 'ri.scheic'],
	['ri.ri1040nr.sch2', 'ri.ri1040nr_sch2'],
	['ri.ri1040nr.sch3', 'ri.ri1040nr_sch3'],
	['ri.ri1040.scheic', 'ri.scheic'],
	['ri.ri1040.sche', 'ri.sche'],
	['ri.ri1040.schi', 'ri.schi'],
	['ri.ri1040.schw', 'ri.schw'],
	['ia.step3', 'ia.ia1040'],
	['pa.pa40sp', 'pa40sp'],
	['pa.pa40', 'pa40'],
	['pa.sp', 'pa40sp'],
	['ga.sch1', 'ga.f500.sch1'],
	['ga.sch3', 'ga.f500.sch3'],
	['nc.schpn', 'nc.d400schpn'],
	['nc.pn', 'nc.d400schpn']
];

const COMPUTED_FORM_LINE_SUFFIX =
	/^(?:l\d|p\d+\.|col\d|col_|part_?[a-z0-9]|sec|ws\.|summary\.|a\d+$|b\d+$|ii\.l\d+|alloc_pct$|gross_income_for_factor$|attributable_other_tax$|double_taxed_income$|eligible_tax_paid$|other_state_ratio$|ks_ratio$|max_credit$|a\.total$|b\.l\d+|exemption_count$|^[abc]$|ky_agi$|pct$|income_base$|qualifying_income$|ratio$|apportioned_tax$|limit$|allowable_credit$|tax$|credit$|total_tax$)/;

export function resolveStateFormTab(targetId: string): string | null {
	if (targetId.startsWith('us.') || targetId.startsWith('ca.') || targetId.startsWith('ny.') || targetId.startsWith('id.')) {
		return null;
	}
	if (targetId.startsWith('ky.ostc.ws.')) {
		return 'ky.sch_itc';
	}
	if (targetId.startsWith('hi.ostc.ws.')) {
		return 'hi.schcr';
	}
	if (
		/^ks\.ostc\.(?:attributable_other_tax|double_taxed_income|eligible_tax_paid|other_state_ratio|ks_ratio|max_credit)$/.test(
			targetId
		)
	) {
		return 'ks.ostc';
	}
	if (
		targetId.endsWith('_override') ||
		targetId.includes('.ostc.') ||
		targetId.includes('.nr.') ||
		targetId.includes('.py.') ||
		/\.(residency|estimated_payments|other_state_credit_claimed|local_tax_applicable|days_in_[a-z]{2}|months_in_[a-z]{2})$/.test(
			targetId
		)
	) {
		return null;
	}
	for (const [prefix, formId] of STATE_FORM_PREFIX_ALIASES) {
		if (!targetId.startsWith(`${prefix}.`)) continue;
		const suffix = targetId.slice(prefix.length + 1);
		if (COMPUTED_FORM_LINE_SUFFIX.test(suffix)) {
			return formId;
		}
	}
	for (const formId of STATE_FORM_IDS_DESC) {
		if (!targetId.startsWith(`${formId}.`)) continue;
		const suffix = targetId.slice(formId.length + 1);
		if (COMPUTED_FORM_LINE_SUFFIX.test(suffix)) {
			return formId;
		}
	}
	return null;
}

const KNOWN_STATE_TOPICS = new Set([
	'state_core',
	'state_residency',
	'state_nonresident',
	'state_nyc_yonkers',
	'state_credits',
	'state_adjustments',
	'state_itemized'
]);

const NON_STATE_FACT_PREFIXES = ['us.', 'id.dependent.'];

export function isStateFactId(fact: string): boolean {
	if (NON_STATE_FACT_PREFIXES.some((p) => fact.startsWith(p))) return false;
	return /^(?:pa40|[a-z]{2})\./.test(fact);
}

export function inferStateTopicFromFactId(factId: string): string {
	const id = factId.toLowerCase();
	if (
		id.includes('.ostc.') ||
		(id.includes('other_state_credit') && !id.endsWith('.other_state_credit_claimed')) ||
		id.includes('.credit') ||
		id.includes('.eitc') ||
		id.includes('.m1cr') ||
		id.includes('.mocr') ||
		id.includes('.itrc') ||
		id.includes('.coj') ||
		id.includes('.schcr') ||
		id.includes('.sch_itc') ||
		id.includes('.schitc') ||
		id.includes('.f511tx') ||
		id.includes('.r10606') ||
		id.includes('.tc40s') ||
		id.includes('.sch2') ||
		id.includes('.pcr') ||
		id.includes('.schosc') ||
		id.includes('.schgl') ||
		id.includes('.f309') ||
		id.includes('.sch6') ||
		id.includes('.schos') ||
		id.includes('.schoc') ||
		id.includes('.f538s') ||
		id.includes('.ia130') ||
		id.includes('.f80160') ||
		id.includes('.sch_e') ||
		id.includes('.sch_c') ||
		id.includes('.in117') ||
		id.includes('.in112')
	) {
		return 'state_credits';
	}
	if (
		id.includes('.nr.') ||
		id.includes('.py.') ||
		id.includes('.apportion') ||
		id.includes('.pn.') ||
		id.includes('nonresident') ||
		id.includes('part_year') ||
		id.includes('days_in_') ||
		id.includes('months_in_') ||
		id.includes('domicile') ||
		id.includes('.f40nr') ||
		id.includes('.f140nr') ||
		id.includes('.f140py') ||
		id.includes('.f740np') ||
		id.includes('.f760py') ||
		id.includes('.f763') ||
		id.includes('.f511nr') ||
		id.includes('.it540b') ||
		id.includes('.it40pnr') ||
		id.includes('.itnrc') ||
		id.includes('.m1nr') ||
		id.includes('.monri') ||
		id.includes('.nj1040nr') ||
		id.includes('.nrpy') ||
		id.includes('.schnr') ||
		id.includes('.sch3.') ||
		id.includes('.dr0104pn') ||
		id.includes('.d400schs') ||
		id.includes('.tc40b') ||
		id.includes('.form1npr') ||
		id.includes('.ia126') ||
		id.includes('.f80205') ||
		id.includes('.sch_a') ||
		id.includes('.pitnon') ||
		id.includes('.n15') ||
		id.includes('.ri1040nr') ||
		id.includes('.in113') ||
		id === 'pr.is_us_citizen' ||
		id.includes('.non_pr_income') ||
		id.includes('.pr_wages') ||
		id.includes('.pr_other_income') ||
		id.includes('.sch_a_part1_total')
	) {
		return 'state_nonresident';
	}
	return 'state_core';
}

export function effectiveStateTopic(q: Pick<Question, 'fact' | 'topic'>): string {
	if (q.topic && q.topic !== 'state_core' && KNOWN_STATE_TOPICS.has(q.topic)) {
		return q.topic;
	}
	return inferStateTopicFromFactId(q.fact);
}

export function effectiveQuestionTopic(
	q: Question,
	stage?: Exclude<GuidedStageId, 'personal'>
): string | undefined {
	if (stage === 'state' || isStateFactId(q.fact)) {
		return effectiveStateTopic(q);
	}
	return q.topic ?? undefined;
}

export function isQuestionAnswered(q: Question): boolean {
	if (q.value === null || q.value === undefined || q.value === '') return false;
	if (typeof q.value === 'object' && 'date' in q.value) {
		return Boolean(q.value.date);
	}
	return true;
}

export function filterComputableProgressQuestions(questions: Question[]): Question[] {
	return questions.filter(
		(q) => !q.advanced && !COMPUTED_OR_HIDDEN_INTERVIEW_FACTS.has(q.fact)
	);
}

export function detectActiveTopics(questions: Question[], groups: RepeatGroup[]): Set<string> {
	const active = new Set<string>();
	for (const q of filterComputableProgressQuestions(questions)) {
		const topic = effectiveQuestionTopic(q);
		if (topic && isQuestionAnswered(q)) {
			active.add(topic);
		}
	}
	for (const topic of GUIDED_TOPICS) {
		if (!topic.groupKinds?.length) continue;
		for (const group of groups) {
			if (topic.groupKinds.includes(group.kind) && group.count > 0) {
				active.add(topic.id);
			}
		}
	}
	return active;
}

export function topicsForStage(
	stage: Exclude<GuidedStageId, 'personal'>,
	questions: Question[],
	groups: RepeatGroup[],
	_taxYear = 2025
): TopicBucket[] {
	const activeSet = detectActiveTopics(questions, groups);
	const buckets: TopicBucket[] = [];

	for (const rawMeta of GUIDED_TOPICS) {
		if (rawMeta.stage !== stage) continue;
		const meta: TopicMeta =
			rawMeta.id === 'education'
				? {
						...rawMeta,
						subtitle:
							'College tuition (Form 8863) and K–12 teacher/educator expenses (up to $300 each)'
					}
				: rawMeta;
		const topicQuestions = questions.filter(
			(q) =>
				!q.advanced &&
				!COMPUTED_OR_HIDDEN_INTERVIEW_FACTS.has(q.fact) &&
				effectiveQuestionTopic(q, stage) === meta.id
		);
		const topicGroups = meta.groupKinds
			? groups.filter((g) => meta.groupKinds!.includes(g.kind))
			: [];
		const keepGuidedAlways =
			rawMeta.id === 'itemized_medical' && questions.some((q) => q.fact.startsWith('us.scha.'));
		if (topicQuestions.length === 0 && topicGroups.length === 0 && !keepGuidedAlways) continue;

		const doneCount = topicQuestions.filter(isQuestionAnswered).length;
		const totalCount = topicQuestions.length;
		buckets.push({
			meta,
			questions: topicQuestions,
			groups: topicGroups,
			doneCount,
			totalCount,
			hasActivity: activeSet.has(meta.id)
		});
	}

	return buckets;
}

export function buildFilingStatusCards(
	statusLines: FormLine[],
	currentStatus: string | null
): FilingStatusCard[] {
	const qualifies = new Map<string, boolean>();
	for (const line of statusLines) {
		const prefix = 'us.status.qualifies_';
		if (line.id.startsWith(prefix)) {
			qualifies.set(line.id.slice(prefix.length), line.value === 'true');
		}
	}

	const defs: {
		value: FilingStatusCard['value'];
		title: string;
		summary: string;
		priority: number;
	}[] = [
		{
			value: 'mfj',
			title: 'Married Filing Jointly',
			summary: 'Highest standard deduction ($31,500) and widest tax brackets for married couples.',
			priority: 1
		},
		{
			value: 'qss',
			title: 'Qualifying Surviving Spouse',
			summary:
				'Joint-return standard deduction & brackets if your spouse passed away in 2023 or 2024 and you have a qualifying child.',
			priority: 2
		},
		{
			value: 'hoh',
			title: 'Head of Household',
			summary:
				'Higher standard deduction ($23,625) and lower brackets if unmarried (or lived apart last 6 months) and paying over half home costs for a qualifying person.',
			priority: 3
		},
		{
			value: 'single',
			title: 'Single',
			summary: 'Standard filing status if unmarried at year-end with no qualifying dependent for HOH.',
			priority: 4
		},
		{
			value: 'mfs',
			title: 'Married Filing Separately',
			summary: 'Separate return for married filers; limits several credits and deductions.',
			priority: 5
		}
	];

	const bestQualified = defs
		.filter((d) => qualifies.get(d.value))
		.sort((a, b) => a.priority - b.priority)[0]?.value;

	return defs.map((d) => ({
		value: d.value,
		title: d.title,
		summary: d.summary,
		qualified: qualifies.get(d.value) ?? false,
		recommended: Boolean(bestQualified && bestQualified === d.value),
		selected: currentStatus === d.value
	}));
}

export function resolveFactTarget(
	targetId: string,
	isMock: boolean
): FactTarget {
	if (!isMock && isHealthCoverageFact(targetId)) {
		return {
			section: 'federal',
			stage: 'personal',
			personalStep: HEALTH_PERSONAL_STEP_INDEX
		};
	}
	const student = /^(?:us\.edu\.student|id\.edu\.student|us\.f8863)\.(\d+)\./.exec(targetId);
	if (student || targetId.startsWith('us.edu.') || targetId.startsWith('us.f8863.')) {
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'education',
			groupId: 'us.edu.student',
			instanceIndex: student ? Number(student[1]) : undefined
		};
	}

	const business = /^us\.(?:schc|f7206)\.(\d+)\./.exec(targetId);
	if (business || targetId.startsWith('us.schc.') || targetId.startsWith('us.f7206.')) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'self_employment',
			groupId: 'us.schc',
			instanceIndex: business ? Number(business[1]) : undefined
		};
	}

	const usK1 = /^us\.k1\.(\d+)\./.exec(targetId);
	if (usK1 || targetId.startsWith('us.k1.')) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'rental',
			groupId: 'us.k1',
			instanceIndex: usK1 ? Number(usK1[1]) : undefined
		};
	}

	const caRental = /^ca\.rental\.property\.(\d+)\./.exec(targetId);
	const usRental = /^(?:us\.rental\.property|us\.f4562\.sche)\.(\d+)\./.exec(targetId);
	if (
		caRental ||
		usRental ||
		targetId.startsWith('us.rental.') ||
		targetId.startsWith('us.sche.') ||
		targetId.startsWith('us.f4562.sche.')
	) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'rental',
			groupId: 'us.rental.property',
			instanceIndex: caRental ? Number(caRental[1]) : usRental ? Number(usRental[1]) : undefined
		};
	}
	if (
		targetId.startsWith('ca.') &&
		(targetId.startsWith('ca.schp.') ||
			targetId.startsWith('ca.amt.') ||
			targetId.startsWith('ca.itemized.'))
	) {
		return {
			section: isMock ? 'state_ca' : 'california',
			stage: 'state',
			topic: 'state_adjustments',
			advanced: false
		};
	}
	if (targetId.startsWith('ca.')) {
		let topic = 'state_core';
		let advanced = false;
		if (
			targetId.startsWith('ca.f540nr.') ||
			targetId.startsWith('ca.schcanr.') ||
			targetId.startsWith('ca.renters_credit.')
		) {
			topic = 'state_nonresident';
		} else if (
			targetId.startsWith('ca.ftb3514.') ||
			targetId.startsWith('ca.ftb3506.') ||
			targetId.startsWith('ca.f3506.')
		) {
			topic = 'state_credits';
		} else if (
			targetId.startsWith('ca.hsa.') ||
			targetId.startsWith('ca.charity.') ||
			targetId.startsWith('ca.rental.') ||
			targetId.startsWith('ca.ftb3801.') ||
			targetId.startsWith('ca.ftb3885a.') ||
			targetId.startsWith('ca.schd.') ||
			targetId.startsWith('ca.capital_loss.') ||
			targetId.startsWith('ca.capital_sales.')
		) {
			topic = 'state_adjustments';
			advanced =
				targetId.startsWith('ca.rental.') ||
				targetId.startsWith('ca.ftb3801.') ||
				targetId.startsWith('ca.ftb3885a.');
		}
		return {
			section: isMock ? 'state_ca' : 'california',
			stage: 'state',
			topic,
			groupId: caRental ? 'us.rental.property' : undefined,
			instanceIndex: caRental ? Number(caRental[1]) : undefined,
			advanced
		};
	}

	if (targetId.startsWith('ny.')) {
		let topic = 'state_core';
		if (targetId.startsWith('ny.it203') || targetId.startsWith('ny.it360_1') || targetId.startsWith('ny.y203')) {
			topic = 'state_nonresident';
		} else if (
			targetId.startsWith('ny.nyc.') ||
			targetId === 'ny.nyc_resident' ||
			targetId.startsWith('ny.yonkers') ||
			targetId.startsWith('ny.mctmt')
		) {
			topic = 'state_nyc_yonkers';
		} else if (
			targetId.startsWith('ny.it213.') ||
			targetId.startsWith('ny.it214.') ||
			targetId.startsWith('ny.it215.') ||
			targetId.startsWith('ny.it216.') ||
			targetId.startsWith('ny.it272.') ||
			targetId.startsWith('ny.it209.') ||
			targetId.startsWith('ny.it112r.')
		) {
			topic = 'state_credits';
		} else if (
			targetId === 'ny.deduction_choice' ||
			targetId.startsWith('ny.it196.') ||
			targetId.startsWith('ny.it225.')
		) {
			topic = 'state_itemized';
		}
		return {
			section: isMock ? 'state_ny' : 'new_york',
			stage: 'state',
			topic
		};
	}

	const stateMatch = /^(pa40|[a-z]{2})\./.exec(targetId);
	if (stateMatch && stateMatch[1] !== 'us' && !targetId.startsWith('id.dependent.')) {
		const st = stateMatch[1] === 'pa40' ? 'pa' : stateMatch[1];
		return {
			section: isMock ? `state_${st}` : st,
			stage: 'state',
			topic: inferStateTopicFromFactId(targetId)
		};
	}

	if (
		targetId.startsWith('us.person.') ||
		targetId.startsWith('id.dependent.')
	) {
		const idx = /^(?:us\.person|id\.dependent)\.(\d+)\./.exec(targetId);
		return {
			section: isMock ? 'personal' : 'federal',
			stage: 'personal',
			personalStep: 2,
			groupId: 'us.person',
			instanceIndex: idx ? Number(idx[1]) : undefined
		};
	}

	if (targetId === 'us.filing_status' || MFS_ONLY_PERSONAL_FACTS.has(targetId)) {
		return {
			section: isMock ? 'personal' : 'federal',
			stage: 'personal',
			personalStep: 3
		};
	}

	if (
		targetId.startsWith('us.spouse.') ||
		targetId.startsWith('id.spouse.') ||
		targetId === 'us.taxpayer.marital_status_dec31' ||
		DECEASED_PERSONAL_FACTS.has(targetId) ||
		targetId === 'us.taxpayer.spouse_lived_in_home_last_6_months' ||
		targetId === 'us.taxpayer.paid_over_half_home_costs'
	) {
		return {
			section: isMock ? 'personal' : 'federal',
			stage: 'personal',
			personalStep: 1
		};
	}

	if (targetId.startsWith('us.taxpayer.') || targetId.startsWith('id.')) {
		if (
			targetId === 'us.taxpayer.ssn_valid_for_eic' ||
			targetId === 'us.taxpayer.is_qualifying_child_of_another'
		) {
			return {
				section: isMock ? 'credits' : 'federal',
				stage: 'deductions',
				topic: 'family_credits'
			};
		}
		return {
			section: isMock ? 'personal' : 'federal',
			stage: 'personal',
			personalStep: 0
		};
	}

	if (targetId.startsWith('us.eic.') || targetId === 'us.main_home_in_us_over_half_year') {
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'family_credits'
		};
	}

	if (targetId.startsWith('us.dcare.')) {
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'dependent_care'
		};
	}

	if (targetId.startsWith('us.hsa.')) {
		return {
			section: isMock ? 'deductions' : 'federal',
			stage: 'deductions',
			topic: 'hsa'
		};
	}

	if (targetId.startsWith('us.f8962.') || targetId.startsWith('us.1095a.')) {
		const idx = /^us\.1095a\.(\d+)\./.exec(targetId);
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'f8962',
			groupId: idx ? 'us.1095a' : undefined,
			instanceIndex: idx ? Number(idx[1]) : undefined
		};
	}

	if (
		targetId.startsWith('us.ira.') ||
		targetId.startsWith('us.ira_contributions.') ||
		targetId.startsWith('us.f8606.') ||
		targetId.startsWith('us.f8880.')
	) {
		return {
			section: isMock ? 'deductions' : 'federal',
			stage: 'deductions',
			topic: 'retirement_contrib'
		};
	}

	if (targetId.startsWith('us.f8283.')) {
		return {
			section: isMock ? 'deductions' : 'federal',
			stage: 'deductions',
			topic: 'charity_f8283',
			advanced: targetId.startsWith('us.f8283.b.')
		};
	}

	if (targetId.startsWith('us.scha.') || targetId === 'us.1098.*.box6') {
		const topic = targetId.includes('.charity.')
			? 'itemized_charity'
			: targetId.includes('.medical.')
				? 'itemized_medical'
				: 'itemized_home';
		return {
			section: isMock ? 'deductions' : 'federal',
			stage: 'deductions',
			topic
		};
	}

	if (targetId === 'us.sch1.l3') {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'self_employment'
		};
	}

	if (targetId === 'us.sch1.l5') {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'rental'
		};
	}

	if (targetId.startsWith('us.sch1.')) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'other_income'
		};
	}

	if (targetId.startsWith('us.f6251.')) {
		return {
			section: isMock ? 'other' : 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		};
	}

	if (targetId.startsWith('us.f8960.') || targetId.startsWith('us.investment_expenses.')) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'investments',
			advanced: true
		};
	}

	if (targetId.startsWith('us.capital')) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'investments'
		};
	}

	if (targetId.startsWith('us.foreign_account.')) {
		return {
			section: isMock ? 'other' : 'federal',
			stage: 'other',
			topic: 'foreign_accounts'
		};
	}

	if (
		targetId.startsWith('us.foreign_tax.') ||
		targetId.startsWith('us.f1116.') ||
		targetId.startsWith('us.f2555.')
	) {
		return {
			section: isMock ? 'other' : 'federal',
			stage: 'other',
			topic: 'foreign_tax'
		};
	}

	if (targetId.startsWith('us.f5695.') || targetId.startsWith('us.f8839.')) {
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'other_credits'
		};
	}

	if (targetId.startsWith('us.payment.') || targetId.startsWith('us.prior.') || targetId.startsWith('us.f2210.')) {
		return {
			section: isMock ? 'other' : 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		};
	}

	if (
		targetId.startsWith('unsupported.qbi.') ||
		targetId.startsWith('unsupported.sehi.') ||
		targetId.startsWith('us.qbi.') ||
		targetId.startsWith('us.f8995.') ||
		targetId.startsWith('us.f8995a.') ||
		targetId.startsWith('us.f8829.') ||
		targetId.startsWith('us.f461.')
	) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'self_employment'
		};
	}

	if (
		targetId.startsWith('unsupported.f2210.') ||
		targetId.startsWith('us.amt.') ||
		targetId.startsWith('us.schh.')
	) {
		return {
			section: isMock ? 'other' : 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		};
	}

	if (targetId.startsWith('us.f2441.')) {
		return {
			section: isMock ? 'credits' : 'federal',
			stage: 'deductions',
			topic: 'dependent_care'
		};
	}

	if (
		targetId.startsWith('us.f4797.') ||
		targetId.startsWith('us.schd.') ||
		targetId.startsWith('us.f8814.') ||
		targetId.startsWith('us.f8615.')
	) {
		return {
			section: isMock ? 'income' : 'federal',
			stage: 'income',
			topic: 'investments'
		};
	}

	if (targetId.startsWith('us.f5329.')) {
		return targetId.includes('.hsa.')
			? {
					section: isMock ? 'deductions' : 'federal',
					stage: 'deductions',
					topic: 'hsa'
				}
			: {
					section: isMock ? 'other' : 'federal',
					stage: 'other',
					topic: 'payments_penalties'
				};
	}

	return {
		section: isMock ? 'personal' : 'federal',
		stage: 'personal',
		personalStep: 0,
		advanced: !isMock,
		isFallback: true
	};
}

// ---------------------------------------------------------------------------
// Computed Form-Line Formatting, Ordering & Plain-English Descriptions
// ---------------------------------------------------------------------------

export const COMPUTED_OR_HIDDEN_INTERVIEW_FACTS = new Set<string>([
	'us.sche.l23a',
	'us.sche.l23b',
	'us.sche.l23c',
	'us.sche.l23d',
	'us.sche.l23e',
	'us.sche.l24',
	'us.sche.l25',
	'us.sche.l26',
	'us.scha.mortgage.no_interest',
	'us.scha.mortgage.no_points'
]);

const FORM_LINE_DESCRIPTIONS: Record<string, string> = {
	// California Form 540
	'ca.f540.l1': 'Filing status — Single (Line 1)',
	'ca.f540.l1.single': 'Filing status — Single',
	'ca.f540.l2': 'Filing status — Married/RDP filing jointly (Line 2)',
	'ca.f540.l2.joint': 'Filing status — Married/RDP filing jointly',
	'ca.f540.l3': 'Filing status — Married/RDP filing separately (Line 3)',
	'ca.f540.l3.separate': 'Filing status — Married/RDP filing separately',
	'ca.f540.l4': 'Filing status — Head of household (Line 4)',
	'ca.f540.l4.hoh': 'Filing status — Head of household',
	'ca.f540.l5': 'Filing status — Qualifying surviving spouse/RDP (Line 5)',
	'ca.f540.l5.survivor': 'Filing status — Qualifying surviving spouse/RDP',
	'ca.f540.l6': 'Can you be claimed as a dependent on another return?',
	'ca.f540.l7': 'Personal exemption credit',
	'ca.f540.l7.count': 'Number of personal exemptions claimed (Line 7)',
	'ca.f540.l8': 'Blind exemption credit',
	'ca.f540.l8.count': 'Number of blind exemptions claimed (Line 8)',
	'ca.f540.l9': 'Senior (age 65 or older) exemption credit',
	'ca.f540.l9.count': 'Number of senior exemptions claimed (Line 9)',
	'ca.f540.l10': 'Dependent exemption credit',
	'ca.f540.l10.count': 'Number of dependents claimed on Form 540 (Line 10)',
	'ca.f540.l11': 'Total exemption credits (Lines 7 through 10)',
	'ca.f540.l12': 'State wages from Form(s) W-2 (Box 16)',
	'ca.f540.l13': 'Federal adjusted gross income (from Form 1040 Line 11)',
	'ca.f540.l14': 'California adjustments — subtractions (Schedule CA Part I)',
	'ca.f540.l15': 'Federal AGI minus California subtractions',
	'ca.f540.l16': 'California adjustments — additions (Schedule CA Part I)',
	'ca.f540.l17': 'California adjusted gross income (AGI)',
	'ca.f540.l18': 'California itemized or standard deduction',
	'ca.f540.l19': 'California taxable income',
	'ca.f540.l31': 'California regular tax on taxable income',
	'ca.f540.l32': 'Exemption credits claimed against regular tax',
	'ca.f540.l33': 'Tax after exemption credits',
	'ca.f540.l34': 'Tax from Schedule G-1 and Form FTB 5870A',
	'ca.f540.l35': 'Total tax before special credits',
	'ca.f540.l40': 'Nonrefundable child & dependent care expenses credit (FTB 3506)',
	'ca.f540.l43': 'Special credit — Line 43',
	'ca.f540.l44': 'Special credit — Line 44',
	'ca.f540.l45': 'Special credit — Line 45',
	'ca.f540.l46': "Nonrefundable renter's credit",
	'ca.f540.l47': 'Total nonrefundable credits',
	'ca.f540.l48': 'Tax after nonrefundable credits',
	'ca.f540.l61': 'California alternative minimum tax (Schedule P)',
	'ca.f540.l62': 'Mental Health Services / Behavioral Health Services Tax (1%)',
	'ca.f540.l63': 'Other California taxes and credit recaptures',
	'ca.f540.l64': 'Total California tax',
	'ca.f540.l71': 'California income tax withheld (Forms W-2, W-2G, and 1099)',
	'ca.f540.l72': 'California estimated tax payments and prior-year overpayment applied',
	'ca.f540.l73': 'Real estate and other withholding (Forms 592-B / 593)',
	'ca.f540.l74': 'Motion Picture and Television Production Credit (Form FTB 3541)',
	'ca.f540.l75': 'California Earned Income Tax Credit (CalEITC)',
	'ca.f540.l76': 'Young Child Tax Credit (YCTC)',
	'ca.f540.l77': 'Foster Youth Tax Credit (FYTC)',
	'ca.f540.l78': 'Total payments and refundable credits',
	'ca.f540.l91': 'California use tax (out-of-state untaxed purchases)',
	'ca.f540.l92': 'Individual Shared Responsibility Penalty (Form FTB 3853)',
	'ca.f540.l93': 'Payments balance after use tax',
	'ca.f540.l94': 'Use tax balance due',
	'ca.f540.l95': 'Payments balance after health coverage penalty',
	'ca.f540.l96': 'Individual Shared Responsibility Penalty balance due',
	'ca.f540.l97': 'Overpaid tax',
	'ca.f540.l98': 'Amount applied to next year’s estimated tax',
	'ca.f540.l99': 'Available overpayment (before voluntary contributions)',
	'ca.f540.l100': 'Tax due (before penalties and interest)',
	'ca.f540.l110': 'Total voluntary contributions',
	'ca.f540.l111': 'Amount owed (before penalties and interest)',
	'ca.f540.l112': 'Interest and late filing/payment penalties',
	'ca.f540.l113': 'Underpayment of estimated tax penalty (Form FTB 5805)',
	'ca.f540.l114': 'Total amount due (Form 540 Line 114)',
	'ca.f540.l115': 'California refund or no amount due (Form 540 Line 115)',
	'ca.f540.refund_or_owed': 'Net California refund (positive) or balance due (negative)',
	'ca.f540.is_blind': 'Taxpayer or spouse is legally blind',
	'ca.f540.is_senior': 'Taxpayer or spouse is age 65 or older',
	// Federal Form 1040 helper Clarifications
	'us.f1040.l0.filing.single': 'Filing status — Single',
	'us.f1040.l0.filing.mfj': 'Filing status — Married filing jointly',
	'us.f1040.l0.filing.mfs': 'Filing status — Married filing separately',
	'us.f1040.l0.filing.hoh': 'Filing status — Head of household',
	'us.f1040.l0.filing.qss': 'Filing status — Qualifying surviving spouse',
	'us.f1040.itemizes': 'Claiming itemized deductions (Schedule A) instead of Standard Deduction',
	'us.f1040.l11a': 'Adjusted gross income (Form 1040 Line 11a)',
	'us.f1040.l11b': 'Adjusted gross income (Form 1040 Line 11b)'
};

function looksLikeRawIdentifier(text: string, lineId: string): boolean {
	if (!text) return true;
	const trimmed = text.trim();
	if (trimmed === lineId) return true;
	if (/^[a-z]{2,4}\.[a-z0-9_.]+$/i.test(trimmed)) return true;
	if (/^[a-z0-9]+(?:_[a-z0-9]+)+$/i.test(trimmed)) return true;
	return false;
}

function humanizeSlug(raw: string): string {
	const cleaned = raw
		.replace(/^[a-z]{2}\.(?:f\d+|sch[a-z0-9]+|it\d+|il\d+)\./i, '')
		.replace(/\bline(\d+[a-z]*)/gi, 'Line $1')
		.replace(/\bschd_l(\d+[a-z]*)/gi, 'Schedule D Line $1')
		.replace(/\bscha\b/gi, 'Schedule A')
		.replace(/\bschc\b/gi, 'Schedule C')
		.replace(/\bsche\b/gi, 'Schedule E')
		.replace(/\bf(\d{3,4})\b/gi, 'Form $1')
		.replace(/[._]+/g, ' ')
		.trim();
	if (!cleaned) return raw;
	return cleaned.charAt(0).toUpperCase() + cleaned.slice(1);
}

export function resolveFormLineDescription(line: FormLine): string {
	const mapped = FORM_LINE_DESCRIPTIONS[line.id];
	if (mapped) return mapped;
	if (looksLikeRawIdentifier(line.label, line.id)) {
		return humanizeSlug(line.label || line.id);
	}
	return line.label;
}

export function isInternalFormLine(formId: string, line: FormLine): boolean {
	const id = line.id;
	if (
		formId === 'ca.f540' &&
		/^ca\.f540\.l[1-5]\.(single|joint|separate|hoh|survivor)$/.test(id)
	) {
		return true;
	}
	if (
		id.includes('.ws.') ||
		id.startsWith('ws.') ||
		id.includes('.worksheet') ||
		id.includes('_ws.') ||
		id === 'us.f1040.agi_before_passive_loss' ||
		id.startsWith('us.status.')
	) {
		return true;
	}
	if (/\.(?:qualifies_|phaseout_|computed_|threshold)/i.test(id)) {
		return true;
	}
	if (formId === 'us.f1040' && id.startsWith('us.f1040.l0.dependent.')) {
		return line.value !== 'true';
	}
	return false;
}

const INTEGER_COUNT_LINE_RE =
	/(?:\.count|_count|\.exemptions_count|\.qualifying_persons_count|\.dependents_count)$/i;

export function formatFormLineValue(line: FormLine): string {
	const raw = (line.value ?? '').trim();
	if (!raw || raw === 'absent') return '—';
	if (raw === 'true') return 'Yes';
	if (raw === 'false') return 'No';
	if (INTEGER_COUNT_LINE_RE.test(line.id) && /^-?\d+(?:\.0+)?$/.test(raw)) {
		return String(Math.trunc(Number(raw)));
	}
	if (/^-?\d+(?:\.\d{1,2})?$/.test(raw)) {
		return formatMoney(raw);
	}
	return raw;
}

interface LineSortKey {
	tier: number;
	num: number;
	sub: string;
	tail: string;
	full: string;
}

function parseFormLineSortKey(line: FormLine): LineSortKey {
	const id = line.id;
	if (isInternalFormLine('', line) && !id.startsWith('us.f1040.l0.dependent.')) {
		return { tier: 3, num: 999999, sub: '', tail: id, full: id };
	}
	const numbered = id.match(/^(.*)\.l(\d+)([a-z]*)(?:\.(.+))?$/i);
	if (numbered) {
		const num = parseInt(numbered[2], 10);
		const sub = (numbered[3] ?? '').toLowerCase();
		const tail = (numbered[4] ?? '').toLowerCase();
		if (num === 0) {
			return { tier: 1, num, sub, tail, full: id };
		}
		return { tier: 0, num, sub, tail, full: id };
	}
	if (id.endsWith('.refund_or_owed')) {
		return { tier: 2, num: 900000, sub: '', tail: 'refund_or_owed', full: id };
	}
	return { tier: 2, num: 100000, sub: '', tail: id, full: id };
}

export function sortFormLines(lines: FormLine[]): FormLine[] {
	return lines
		.map((line, idx) => ({ line, idx, key: parseFormLineSortKey(line) }))
		.sort((a, b) => {
			if (a.key.tier !== b.key.tier) return a.key.tier - b.key.tier;
			if (a.key.num !== b.key.num) return a.key.num - b.key.num;
			if (a.key.sub !== b.key.sub) return a.key.sub.localeCompare(b.key.sub);
			if (a.key.tail !== b.key.tail) return a.key.tail.localeCompare(b.key.tail);
			return a.idx - b.idx;
		})
		.map((entry) => entry.line);
}

// ---------------------------------------------------------------------------
// Interview Normalization & Label Overrides (Immutable TY2025 Crate Guard)
// ---------------------------------------------------------------------------

interface QuestionOverride {
	label?: string;
	help?: string;
	kind?: Question['kind'];
	stage?: string;
	topic?: string;
	advanced?: boolean;
	orderBias?: number;
}

const STATIC_QUESTION_OVERRIDES: Record<string, QuestionOverride> = {
	// Form 2210 / Prior-year & Payments (UX-102)
	'us.prior.no_tax_liability_2024': {
		kind: 'bool',
		label: 'Did you have $0 total federal tax liability for all of 2024?',
		help: 'Select Yes if you were a full-year U.S. citizen/resident with zero total tax on your 2024 return (Form 2210 Exception 1).',
		stage: 'other',
		topic: 'payments_penalties',
		advanced: false
	},
	'us.prior.no_tax_liability_2025': {
		kind: 'bool',
		label: 'Did you have $0 total federal tax liability for all of 2025?',
		help: 'Select Yes if you were a full-year U.S. citizen/resident with zero total tax on your 2025 return (Form 2210 Exception 1).',
		stage: 'other',
		topic: 'payments_penalties',
		advanced: false
	},
	'us.prior.return_filed_12_months': {
		kind: 'bool',
		label: 'Did your prior-year federal return cover a full 12-month tax year?',
		help: 'Required for the Form 2210 prior-year safe harbor exception.',
		stage: 'other',
		topic: 'payments_penalties',
		advanced: false
	},
	'us.prior.tax_2024': {
		label: '2024 total federal tax (Form 1040 Line 24)',
		help: 'Used to check Form 2210 prior-year safe harbor (100% or 110% of prior-year tax).'
	},
	'us.prior.agi_2024': {
		label: '2024 Adjusted Gross Income (AGI)',
		help: 'Determines whether the 110% high-AGI safe harbor threshold applies ($150,000, or $75,000 MFS).'
	},
	'us.estimated_payments_made': {
		label: 'Estimated federal tax payments made during the year (Form 1040-ES)',
		help: 'Enter total quarterly estimated payments paid directly to the IRS (and any prior-year refund applied).',
		stage: 'other',
		topic: 'payments_penalties',
		advanced: false
	},
	'us.payment_with_extension': {
		label: 'Federal tax paid with Form 4868 extension request',
		help: 'Amount already remitted to the IRS when requesting a filing extension.',
		stage: 'other',
		topic: 'payments_penalties',
		advanced: false
	},
	// Investments & Capital Loss Carryover (UX-109)
	'us.capital_loss.prior.schd_l7': {
		label: '2024 Schedule D Line 7 — Net short-term capital gain or (loss)',
		help: 'From your 2024 Schedule D Line 7. Enter losses as negative (for example, -5000).'
	},
	'us.capital_loss.prior.schd_l15': {
		label: '2024 Schedule D Line 15 — Net long-term capital gain or (loss)',
		help: 'From your 2024 Schedule D Line 15. Enter losses as negative.'
	},
	'us.capital_loss.prior.schd_l16': {
		label: '2024 Schedule D Line 16 — Combined net gain or (loss)',
		help: 'From your 2024 Schedule D Line 16. Enter losses as negative.'
	},
	'us.capital_loss.prior.schd_l21': {
		label: '2024 Schedule D Line 21 — Capital loss deducted on 2024 Form 1040',
		help: 'From your 2024 Schedule D Line 21 (usually -3000 or -1500 if MFS).'
	},
	'us.capital.k1_long': {
		label: 'Long-term capital gain or (loss) from Schedule K-1',
		help: 'Net long-term capital gain or (loss) reported on Schedule K-1 (enter losses as negative).'
	},
	'us.capital.k1_short': {
		label: 'Short-term capital gain or (loss) from Schedule K-1',
		help: 'Net short-term capital gain or (loss) reported on Schedule K-1 (enter losses as negative).'
	},
	'us.capital.other_long': {
		label: 'Other long-term capital gain or (loss) not on Form 1099-B',
		help: 'Other long-term capital gain or (loss) reported directly on Schedule D (enter losses as negative).'
	},
	'us.capital.other_short': {
		label: 'Other short-term capital gain or (loss) not on Form 1099-B',
		help: 'Other short-term capital gain or (loss) reported directly on Schedule D (enter losses as negative).'
	},
	'us.sche.l41': {
		label: 'Schedule E net rental, royalty, partnership, or estate income (Line 41)',
		help: 'Net Schedule E total carried to Schedule 1 Line 5 (positive or negative).'
	},
	// Schedule A Mortgage & Taxes (UX-109)
	'us.scha.mortgage.current_year_interest': {
		label: 'Total interest paid (Pub. 936 interest-divided-by-rate worksheet only)',
		help: 'Used only when calculating average balance via interest ÷ lowest annual rate. Form 1098 Box 1 interest for Schedule A Line 8a is pulled from Tax Documents automatically.'
	},
	'us.scha.mortgage.newer_acquisition_average': {
		label: 'Average balance — loans originated after Dec. 15, 2017 ($750,000 limit)',
		help: 'Single-loan average balance for home acquisition debt originated after Dec. 15, 2017. Do not sum Box 2 across two servicers of a transferred loan.'
	},
	'us.scha.mortgage.older_acquisition_average': {
		label: 'Average balance — loans originated Oct. 14, 1987 to Dec. 15, 2017 ($1,000,000 limit)',
		help: 'Single-loan average balance for older home acquisition debt.'
	},
	'us.scha.mortgage.grandfathered_average': {
		label: 'Average balance — grandfathered loans (on or before Oct. 13, 1987)',
		help: 'Average balance of grandfathered home mortgages.'
	},
	'us.scha.mortgage.first_balance': {
		label: 'Mortgage balance on Jan. 1',
		help: 'Beginning-of-year principal balance from your original lender’s Form 1098 Box 2.'
	},
	'us.scha.mortgage.last_balance': {
		label: 'Mortgage balance on Dec. 31',
		help: 'Year-end principal balance from your current servicer’s statement.'
	},
	'us.scha.mortgage.average_method': {
		label: 'Average balance calculation method',
		help: 'Choose First & Last balance (Jan 1 + Dec 31 ÷ 2) or Interest divided by lowest annual rate (Pub. 936 p. 15).'
	},
	'us.scha.mortgage.average_vintage': {
		label: 'Loan origination period',
		help: 'Determines which federal acquisition debt cap applies (Pub. 936 Table 1).'
	},
	'us.scha.mortgage.average_is_eligible': {
		label: 'Eligible for simplified Pub. 936 average balance method?',
		help: 'Confirm the loan stayed at or below regular amortization with no cash-out proceeds added.'
	},
	'us.scha.mortgage.interest_not_reported': {
		label: 'Home mortgage interest not reported on Form 1098 (Line 8b)',
		help: 'Deductible home mortgage interest paid to an individual or seller-financed lender.'
	},
	'us.scha.mortgage.is_eligible': {
		label: 'Did your mortgage debt fund buying, building, or substantially improving your home?',
		help: 'Only acquisition debt qualifies for the Schedule A home mortgage interest deduction.'
	},
	'us.scha.taxes.income': {
		label: 'Additional state and local income taxes paid directly (not on W-2/1099)',
		help: 'State/local income tax paid or withheld during the year (subject to the federal SALT cap).'
	},
	'us.scha.taxes.sales': {
		label: 'State and local general sales tax (optional alternative to income tax)',
		help: 'Enter if electing to deduct general sales taxes instead of state and local income taxes.'
	},
	'us.scha.taxes.real_estate': {
		label: 'State and local real estate (property) taxes paid',
		help: 'Annual state, county, or city property taxes paid on your primary or secondary home (often shown on Form 1098 Box 10 or your county tax bill). Only include taxes actually paid to the taxing authority during the year.'
	},
	'us.scha.taxes.personal_property': {
		label: 'Personal property taxes paid (such as annual vehicle license/ad valorem tax)',
		help: 'Annual ad valorem personal property taxes based on the value of a car, boat, or other vehicle (for example, the Vehicle License Fee (VLF) line on a DMV renewal). Flat registration, title, and smog fees do not qualify.'
	},
	'us.scha.taxes.foreign_income': {
		label: 'Foreign income taxes paid (if deducting instead of claiming Form 1116 credit)',
		help: 'Foreign income taxes deducted on Schedule A instead of taken as a Foreign Tax Credit.'
	},
	// Educator Expenses (UX-109: distinct labels + Yes/No before $)
	'us.taxpayer.is_eligible_educator': {
		label: 'Were you an eligible K–12 teacher or educator (900+ school hours)?',
		orderBias: -20
	},
	'us.taxpayer.educator_expenses': {
		label: 'Your qualified K–12 classroom educator expenses (up to $300)',
		orderBias: -10
	},
	'us.spouse.is_eligible_educator': {
		label: 'Was your spouse an eligible K–12 teacher or educator (900+ school hours)?',
		orderBias: 10
	},
	'us.spouse.educator_expenses': {
		label: "Spouse's qualified K–12 classroom educator expenses (up to $300)",
		orderBias: 20
	},
	// EIC / Family Credits (UX Phase 1)
	'us.eic.opt_out': {
		label: 'Skip the Earned Income Credit (EIC)?',
		help: 'Choose Yes if you are not claiming the Earned Income Credit (for example, your income is above the limit or you prefer to skip EIC). Choose No to check your eligibility.',
		orderBias: -30
	},
	'us.main_home_in_us_over_half_year': {
		label: 'Did you live in the United States for more than half of the year?',
		help: 'To claim the Earned Income Credit (EIC), your main home must have been in the United States for more than 6 months.'
	},
	'us.taxpayer.ssn_valid_for_eic': {
		label: 'Do you have a Social Security number valid for U.S. employment?',
		help: 'You (and your spouse if filing jointly) must have a valid SSN issued by the return due date to claim EIC.'
	},
	'us.taxpayer.is_qualifying_child_of_another': {
		label: 'Can someone else (such as a parent) claim YOU as a qualifying child on their tax return?',
		help: 'Most independent adults answer No. This asks whether someone else can claim YOU — not whether you have your own children.'
	},
	'us.eic.prior_disallowance': {
		label: 'Has the IRS previously disallowed or restricted you from claiming EIC?',
		help: 'Choose "No current restriction" if the IRS has never reduced or denied a prior Earned Income Credit claim.'
	},
	'us.eic.worksheet1_required': {
		label: 'Do you have investment income requiring IRS Publication 596 Worksheet 1 (rentals, royalties, or Form 4797 gains)?',
		help: 'Only answer Yes if you have non-standard investment income not reported on Forms 1099-INT, 1099-DIV, or Schedule D.'
	},
	// HSA ordering (UX-109: Taxpayer before Spouse, clear copy)
	'us.hsa.taxpayer.coverage': {
		label: 'Your High-Deductible Health Plan (HDHP) coverage type',
		orderBias: -30
	},
	'us.hsa.taxpayer.contributions': {
		label: 'Your personal HSA contributions made outside payroll (Form 8889 Line 2)',
		orderBias: -20
	},
	'us.hsa.taxpayer.qualified_medical_expenses': {
		label: 'Your qualified medical expenses paid from HSA distributions (Form 1099-SA)',
		orderBias: -10
	},
	'us.hsa.taxpayer.year_end_value': {
		label: 'Your HSA account value on December 31 (Form 5498-SA Box 5)',
		help: 'Required by IRS Form 5329 only when HSA contributions exceed your annual HDHP limit, to calculate the 6% excess contribution excise tax.'
	},
	'us.hsa.spouse.coverage': {
		label: "Spouse's High-Deductible Health Plan (HDHP) coverage type",
		orderBias: 10
	},
	'us.hsa.spouse.contributions': {
		label: "Spouse's personal HSA contributions made outside payroll",
		orderBias: 20
	},
	'us.hsa.spouse.qualified_medical_expenses': {
		label: "Spouse's qualified medical expenses paid from HSA distributions",
		orderBias: 30
	},
	'us.hsa.spouse.year_end_value': {
		label: "Spouse's HSA account value on December 31 (Form 5498-SA Box 5)",
		help: 'Required by IRS Form 5329 only when spouse HSA contributions exceed their annual HDHP limit.'
	},
	'us.hsa.taxpayer.family_allocation': {
		label: 'Your share of shared family HSA limit (Form 8889 Line 6)',
		help: 'Married spouses who both have eligible HDHP coverage during a family-coverage month share one family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the portion allocated to you (excluding age 55+ catch-up on Line 7).'
	},
	'us.hsa.spouse.family_allocation': {
		label: "Spouse's share of shared family HSA limit (Form 8889 Line 6)",
		help: 'Married spouses who both have eligible HDHP coverage during a family-coverage month share one family HSA limit ($8,550 in 2025; $8,750 in 2026). Enter the portion allocated to your spouse (excluding age 55+ catch-up on Line 7).'
	},
	'us.hsa.taxpayer.is_family_allocation_confirmed': {
		label: 'Both spouses agree to your family HSA limit share',
		help: 'Confirm that you and your spouse both agree on how to split the shared family HSA limit on Form 8889 Line 6.'
	},
	'us.hsa.spouse.is_family_allocation_confirmed': {
		label: "Both spouses agree to spouse's family HSA limit share",
		help: 'Confirm that you and your spouse both agree on how to split the shared family HSA limit on Form 8889 Line 6.'
	},
	// Foreign Tax Credit (UX-109)
	'us.foreign_tax.is_eligible_individual': {
		label: 'Are you a U.S. citizen or resident alien filing individually (not a trust/estate)?'
	},
	'us.foreign_tax.has_only_passive_foreign_income': {
		label: 'Was all of your foreign-source income passive investment income (interest/dividends)?'
	},
	'us.foreign_tax.has_all_income_on_qualified_statements': {
		label: 'Was all foreign tax reported on Forms 1099-DIV, 1099-INT, or qualified brokerage statements?'
	},
	'us.foreign_tax.has_no_line12_reductions': {
		label: 'Confirm no special foreign-tax reductions apply (no territories, boycott, or oil/gas income)?'
	},
	'us.foreign_tax.has_no_special_cases': {
		label: 'Confirm no foreign tax carrybacks, carryforwards, or Form 1116 special exceptions apply?'
	},
	'us.foreign_tax.elect_without_1116': {
		label: 'Claim the direct Foreign Tax Credit without Form 1116 (up to $300 single / $600 MFJ)?'
	},
	'us.foreign_tax.has_other_foreign_taxes': {
		label: 'Did you pay any foreign income taxes outside your 1099-DIV / 1099-INT statements?'
	},
	'us.foreign_tax.has_redetermination': {
		label: 'Did any prior-year foreign tax change or get refunded this year (redetermination)?'
	},
	// California & New York & Illinois state copy (UX-106, UX-112)
	'ca.use_tax.method': {
		label: 'California use tax — did you buy untaxed out-of-state or online items?',
		help: 'California use tax applies only to physical items bought from out-of-state, online, or overseas sellers for use in California where no California sales tax was charged. Most people owe $0 because major retailers (like Amazon, Target, and Walmart) already collect California sales tax at checkout. Choose the FTB Lookup Table if you had untaxed personal items under $1,000 each, or the Worksheet if any single untaxed item cost $1,000 or more.\nExample: If all your online orders charged California sales tax (or you had no untaxed out-of-state purchases), choose "No use tax due ($0 — most people)".'
	},
	'ca.ftb3514.opt_out': {
		label: 'Skip California Earned Income Tax Credit (CalEITC)?',
		help: 'Choose Yes if you are not claiming CalEITC (for example, your California income is above the limit). Choose No to check eligibility.',
		orderBias: -30
	},
	'ca.ftb3514.eligibility_confirmed': {
		label: 'Do you meet the basic CalEITC requirements (California resident, valid SSN/ITIN, not claimed by another)?',
		help: 'Confirms you and any qualifying children lived in California for more than half the year and meet FTB Form 3514 residency and taxpayer rules.'
	},
	'ca.ftb3514.prior_disallowance': {
		label: 'Has California FTB previously disallowed or restricted you from claiming CalEITC?',
		help: 'Choose No if the Franchise Tax Board has never reduced or denied a prior CalEITC claim.'
	},
	'ca.ftb3514.young_child_qualifies': {
		label: 'Do you have a qualifying child under age 6 for the Young Child Tax Credit (YCTC)?',
		help: 'Adds the California Young Child Tax Credit on Form 3514 if you qualify for CalEITC (or have low earned income) and have a child under age 6.'
	},
	'ca.ftb3514.qualifying_children_count': {
		label: 'How many qualifying children count for CalEITC?',
		help: 'Enter 0, 1, 2, or 3+ qualifying children meeting California Form 3514 rules.'
	},
	'ca.ftb3514.investment_income': {
		label: 'California investment income for CalEITC (interest, dividends, capital gains)',
		help: 'California caps investment income for CalEITC (FTB Form 3514).'
	},
	'ca.ftb3514.business_income_confirmed': {
		label: 'Confirm your California self-employment income records are complete for CalEITC',
		help: 'Required by FTB Form 3514 when claiming CalEITC with business or freelance income.'
	},
	'ca.ftb3506.expenses_paid': {
		label: 'Child and dependent care expenses paid (California Form 3506)',
		help: 'Qualified daycare, preschool, or care expenses paid so you could work or look for work.'
	},
	'ca.ftb3506.qualifying_persons_count': {
		label: 'Number of qualifying persons for California Child & Dependent Care Credit',
		help: 'Count qualifying children under age 13 or disabled dependents cared for during the year.'
	},
	'ny.residency': {
		label: 'New York State residency status'
	},
	'ny.school_district.name': {
		help: 'Enter your NY public school district name (e.g., New York City, Yonkers, or the district shown on your property tax bill / NYSED lookup).'
	},
	'ny.school_district.code': {
		help: '3-digit NYSED school district code (e.g., 001 for New York City, 716 for Yonkers, or check your NY property tax bill / Form IT-201 instructions).'
	},
	'ny.yonkers.full_year_resident': {
		label: 'Were you a Yonkers resident for the entire tax year?'
	},
	'ny.yonkers.living_quarters': {
		label: 'Did you maintain living quarters in Yonkers during the tax year?'
	},
	'il.retirement.govt_plan_wages': {
		stage: 'state',
		topic: 'state_adjustments'
	},
	'il.retirement.nonqualified_subtraction_excluded': {
		stage: 'state',
		topic: 'state_adjustments'
	},
	'il.schm.l22.excluded': {
		stage: 'state',
		topic: 'state_adjustments'
	},
	'il.il_refund_in_sch1_l1': {
		stage: 'state',
		topic: 'state_adjustments'
	},
	'il.other_state_refund_in_sch1_l1': {
		stage: 'state',
		topic: 'state_adjustments'
	},
	// OBBBA 2025 Schedule 1-A human-friendly labels
	'us.tips.is_eligible': {
		label: 'Are your tips from an IRS-listed customarily tipped occupation (and included in taxable income)?'
	},
	'us.tips.trade_or_business': {
		label: 'Qualified tips received in your own trade or business (non-W-2)'
	},
	'us.tips.trade_or_business_net_income': {
		label: 'Net income from that tipped trade or business (before tip deduction)'
	},
	'us.overtime.is_eligible': {
		label: 'Did your overtime pay meet FLSA time-and-a-half requirements?'
	},
	'us.overtime.w2_box1_qualified': {
		label: 'Qualified FLSA overtime half-time premium included in W-2 Box 1'
	},
	'us.overtime.1099_qualified': {
		label: 'Qualified FLSA overtime half-time premium reported on Form 1099'
	},
	// Schedule A specialized conservation / for-use charity labels
	'us.scha.charity.unsupported_category1': {
		label: 'Qualified conservation contribution (50% AGI limit, Pub. 526 Line 1)'
	},
	'us.scha.charity.unsupported_category2': {
		label: 'Qualified farmer/rancher conservation contribution (100% AGI limit, Pub. 526 Line 2)'
	},
	'us.scha.charity.unsupported_category4': {
		label: 'Capital gain property "for the use of" a charity (20% limit, Pub. 526 Line 4)'
	},
	'us.scha.charity.unsupported_category5': {
		label: 'Other property "for the use of" a charity (30% limit, Pub. 526 Line 5)'
	}
};

const BOILERPLATE_HELP_PATTERNS = [
	/\breturn input\.\s*See\b/i,
	/\bEnter this value if it applies\b/i,
	/\bUse the cited instructions to establish eligibility\b/i,
	/\bRepeat\s+\*\s+for each document or person\.?/i,
	/^See\s+/i
];

export function isBoilerplateHelpText(rawHelp: string | null | undefined): boolean {
	const trimmed = (rawHelp ?? '').trim();
	if (!trimmed) return true;
	return BOILERPLATE_HELP_PATTERNS.some((re) => re.test(trimmed));
}

export function sanitizeHelpText(rawHelp: string | null | undefined): string | undefined {
	if (!rawHelp) return undefined;
	// Strip machine-generated "Enter <slug>... Repeat * for each document or person." and citation-only boilerplate
	const cleaned = rawHelp
		.replace(/\s*Repeat\s+\*\s+for each document or person\.?/gi, '')
		.trim();
	if (!cleaned || isBoilerplateHelpText(cleaned)) return undefined;
	return cleaned;
}

function normalizeQuestionLabelAndOptions(q: Question): Question {
	const override = STATIC_QUESTION_OVERRIDES[q.fact];
	let label = override?.label ?? q.label;
	const help = override?.help ?? sanitizeHelpText(q.help);
	const kind = override?.kind ?? q.kind;
	const stage = override?.stage ?? q.stage;
	const topic = override?.topic ?? q.topic;
	const advanced = override?.advanced ?? q.advanced;

	// Fix 0-indexed "Person 0 ..." or "person N ..." leaks (UX-110)
	const personMatch = label.match(/^Person\s+(\d+)\s+(.+)$/i);
	if (personMatch) {
		const oneBased = parseInt(personMatch[1], 10) + 1;
		const rest = personMatch[2]
			.replace(/\bEIC born died without SSN confirmed\b/i, 'born and died during the year without an SSN')
			.replace(/\bmarried dependency exception confirmed\b/i, 'meets joint-return / married dependent exception for EIC')
			.replace(/\bEIC claim relinquished\b/i, 'has EIC claim relinquished to another taxpayer')
			.replace(/\bis married\b/i, 'is married as of December 31');
		label = `Person ${oneBased}: ${rest.charAt(0).toUpperCase()}${rest.slice(1)}`;
	}

	// Specific phrasing fixes for person/rental labels and developer-style Advanced Search labels
	if (q.fact.endsWith('.highest_agi') || /^highest agi$/i.test(label.trim())) {
		label = 'Is your Adjusted Gross Income (AGI) higher than the other claimant’s AGI?';
	} else if (/^F8283 input deduction$/i.test(label.trim())) {
		label = 'Form 8283 charitable deduction';
	} else if (/^Nol deduction$/i.test(label.trim())) {
		label = 'Net Operating Loss (NOL) deduction';
	} else if (/^Itemizes deductions$/i.test(label.trim())) {
		label = 'Itemize deductions (Schedule A)';
	} else if (/^Qualified Business Income deduction coop patron$/i.test(label.trim())) {
		label = 'Co-op patron QBI deduction';
	} else if (q.fact.includes('.provided_over_half_own_support')) {
		label = 'Did this person provide more than half of their own support? (Qualifying Child test)';
	} else if (q.fact.includes('.taxpayer_provided_over_half_support')) {
		label = 'Did you provide more than half of this person’s total support? (Qualifying Relative test)';
	} else if (q.fact.startsWith('ny.')) {
		label = label.replace(/\s*\(Item\s+E(?:\(\d+\))?\)/gi, '');
	} else if (q.fact.startsWith('il.') && q.kind === 'bool' && !label.trim().endsWith('?')) {
		label = `${label.trim()}?`;
	} else if (/^Schedule E question A$/i.test(label.trim())) {
		label = 'Did you make any payments in this tax year that required filing Form(s) 1099? (Schedule E Question A)';
	} else if (/^Schedule E question B$/i.test(label.trim())) {
		label = 'If yes, did you file or will you file all required Forms 1099? (Schedule E Question B)';
	} else if (q.fact.includes('qualifies_re_pro') || /IRC\s*§?\s*469\(c\)\(7\)/i.test(label)) {
		label = 'Do you qualify as a real estate professional (more than 750 hours and over half your working time in real property trades)?';
	} else {
		// Strip leaked "(foo_bar, baz_qux)" enum slug hints from labels like "California residency (...)" or "Use tax method: none, lookup_table..."
		label = label
			.replace(/\s*\([a-z0-9_]+(?:,\s*[a-z0-9_]+)+\)\s*$/i, '')
			.replace(/:\s*[a-z0-9_]+(?:,\s*[a-z0-9_]+)+\s*$/i, '');
		if (/^[a-z0-9_]+$/.test(label) && label.includes('_')) {
			label = humanizeSlug(label);
		}
	}

	// Clean any snake_case choice option labels while keeping exact machine `value`
	const choices = q.choices?.map((opt) => {
		let optLabel = opt.label;
		if (/^[a-z0-9_]+$/.test(optLabel) && optLabel.includes('_')) {
			optLabel = humanizeSlug(optLabel);
		}
		return optLabel === opt.label ? opt : { ...opt, label: optLabel };
	});

	return {
		...q,
		label,
		help,
		kind,
		stage,
		topic,
		advanced,
		choices
	};
}

export interface PersonInstancePartition {
	core: Question[];
	optional: Question[];
	age: number | null;
	tailoringNote: string | null;
}

const SPECIAL_PERSON_RULE_RE =
	/(?:multiple_support_agreement|is_qc_of_other_taxpayer|taxpayer_is_parent|other_claimant_|nights_with_|parent_can_claim|max_eligible_parent_agi|other_parent_claims|highest_agi|eic_born_died_without_ssn_confirmed|eic_claim_relinquished|married_dependency_exception_confirmed|joint_return_filed_only_for_refund|household_relationship_is_legal|taxpayer_paid_over_half_parent_home|has_competing_claim|custodial_parent_released_claim)/;

const CHILD_RELATIONSHIPS = new Set([
	'son',
	'daughter',
	'stepchild',
	'foster_child',
	'brother',
	'sister',
	'half_sibling',
	'step_sibling',
	'grandchild',
	'niece',
	'nephew'
]);

function extractYearFromFactValue(value: Question['value']): number | null {
	const raw =
		typeof value === 'object' && value !== null && 'date' in value
			? value.date
			: typeof value === 'string'
				? value
				: '';
	const match = /^(\d{4})-\d{2}-\d{2}$/.exec(raw.trim());
	return match ? Number.parseInt(match[1], 10) : null;
}

/**
 * Tailors Step 3 `us.person.<N>` questions by the person's age, relationship, and
 * residency months so parents of young children aren't confronted with adult/college/custody
 * checks upfront, while keeping every optional check one click away in a collapsible panel
 * (and auto-opening if answered or targeted via Jump to Fix).
 */
export function partitionPersonInstanceQuestions(
	questions: Question[],
	taxYear: number,
	focusFactId?: string | null
): PersonInstancePartition {
	const suffixValue = (suffix: string): Question['value'] =>
		questions.find((q) => q.fact.endsWith(`.${suffix}`))?.value ?? null;

	const dobYear = extractYearFromFactValue(suffixValue('dob'));
	const age = dobYear !== null && dobYear <= taxYear ? taxYear - dobYear : null;
	const rawRelationship = suffixValue('relationship');
	const relationship = typeof rawRelationship === 'string' ? rawRelationship : null;
	const isChildRel = relationship !== null && CHILD_RELATIONSHIPS.has(relationship);
	const rawMonths = suffixValue('months_lived_with_taxpayer');
	const months = typeof rawMonths === 'number' ? rawMonths : null;
	const rawSsnEmployment = suffixValue('ssn_valid_for_employment');
	const ssnValidForEmployment =
		typeof rawSsnEmployment === 'boolean' ? rawSsnEmployment : null;

	const core: Question[] = [];
	const optional: Question[] = [];

	for (const q of questions) {
		const field = q.fact.split('.').pop() ?? q.fact;
		const isParentHome = field === 'taxpayer_paid_over_half_parent_home';
		let isOptional =
			(isParentHome && relationship !== 'parent') ||
			(!isParentHome && SPECIAL_PERSON_RULE_RE.test(q.fact));

		if (!isOptional) {
			if (field === 'lived_with_taxpayer_more_than_half_year') {
				const ambiguous =
					months === 6 || (dobYear === taxYear && months !== null && months <= 6);
				isOptional = !ambiguous;
			} else if (field === 'residency_birth_death_exception_confirmed') {
				const relevant =
					dobYear === taxYear || (months !== null && months > 0 && months < 12);
				isOptional = !relevant;
			} else if (field === 'is_full_time_student') {
				// College student exception applies specifically to ages 19–23 under Form 1040 rules.
				isOptional = age !== null && (age < 19 || age >= 24);
			} else if (field === 'is_married' || field === 'files_joint_return') {
				isOptional = age !== null && age < 18;
			} else if (field === 'is_permanently_totally_disabled') {
				isOptional = isChildRel && age !== null && age < 19;
			} else if (field === 'provided_over_half_own_support') {
				isOptional = isChildRel && age !== null && age < 14;
			} else if (field === 'taxpayer_provided_over_half_support' || field === 'gross_income') {
				isOptional = isChildRel && age !== null && age < 19;
			} else if (field === 'ssn_valid_for_employment') {
				isOptional = age !== null && age >= 17;
			} else if (field === 'has_valid_tin') {
				isOptional = age === null || (age < 17 && ssnValidForEmployment !== false);
			} else if (field === 'ssn_valid_for_eic') {
				isOptional = age === null || age < 19;
			}
		}

		// Keep any answered or Jump-to-Fix-targeted question reachable without forcing extra clicks.
		const hasAnswer = q.value !== null && q.value !== undefined && q.value !== '';
		if (isOptional && focusFactId === q.fact) {
			optional.push(q);
		} else if (isOptional && hasAnswer) {
			optional.push(q);
		} else if (isOptional) {
			optional.push(q);
		} else {
			core.push(q);
		}
	}

	const tailoringNote =
		age !== null && age < 19 && isChildRel && optional.length > 0
			? `Age ${age} · Showing core child questions (${optional.length} adult & special-case checks tucked below)`
			: null;

	return { core, optional, age, tailoringNote };
}

export function normalizeInterviewPage(page: InterviewPage, taxYear: number): InterviewPage {
	const rawQuestions = page.questions ?? [];
	const hasCaResidencyStatus = rawQuestions.some(
		(q) => q.fact === 'ca.residency.status' && !q.advanced
	);
	const rentalGroup = (page.groups ?? []).find((g) => g.kind === 'us.rental.property');
	const hasRentalProperty = (rentalGroup?.count ?? 0) > 0;
	const ilUseTaxMethod = rawQuestions.find((q) => q.fact === 'il.use_tax.method')?.value;
	const lineA1099Required =
		rawQuestions.find((q) => q.fact === 'us.sche.line_a_1099_required')?.value === true;

	const withBias: Array<{ q: Question; idx: number; bias: number }> = [];

	for (let idx = 0; idx < rawQuestions.length; idx++) {
		const rawQ = rawQuestions[idx];
		// Hide computed/dummy interview facts
		if (COMPUTED_OR_HIDDEN_INTERVIEW_FACTS.has(rawQ.fact)) {
			continue;
		}
		// Unify California residency: hide legacy conflicting `ca.residency` when `ca.residency.status` is present
		if (rawQ.fact === 'ca.residency' && hasCaResidencyStatus) {
			continue;
		}
		// Hide TY2026-only 2025 prior-year safe harbor fact on TY2025 returns
		if (
			taxYear <= 2025 &&
			(rawQ.fact === 'us.prior.tax_2025' ||
				rawQ.fact === 'us.prior.agi_2025' ||
				rawQ.fact === 'us.prior.no_tax_liability_2025' ||
				rawQ.fact.startsWith('us.es2026.'))
		) {
			continue;
		}
		// Gate Property-A Form 4562 depreciation fields behind >= 1 rental property
		if (!hasRentalProperty && rawQ.fact.startsWith('us.f4562.sche.')) {
			continue;
		}
		// Gate IL use tax dollar amount behind selecting "Exact Use Tax (UT) Worksheet amount"
		if (
			rawQ.fact === 'il.use_tax.amount' &&
			ilUseTaxMethod !== 'worksheet' &&
			(rawQ.value === null || rawQ.value === undefined || rawQ.value === '')
		) {
			continue;
		}
		// Gate Schedule E Question B ("If 'Yes,' did you file required Forms 1099?") behind Question A === true
		if (rawQ.fact === 'us.sche.line_b_1099_filed' && !lineA1099Required) {
			continue;
		}

		const normalized = normalizeQuestionLabelAndOptions(rawQ);
		const bias = STATIC_QUESTION_OVERRIDES[rawQ.fact]?.orderBias ?? 0;
		withBias.push({ q: normalized, idx, bias });
	}

	// Reorder items that share a topic/stage when orderBias separates Yes/No gate before amount (e.g. Educator, HSA)
	withBias.sort((a, b) => {
		if (a.bias !== 0 || b.bias !== 0) {
			const stageA = a.q.stage ?? '';
			const stageB = b.q.stage ?? '';
			const topicA = a.q.topic ?? '';
			const topicB = b.q.topic ?? '';
			if (stageA === stageB && topicA === topicB && a.bias !== b.bias) {
				return a.bias - b.bias;
			}
		}
		return a.idx - b.idx;
	});

	const groups: RepeatGroup[] = (page.groups ?? []).map((g) => ({
		...g,
		instances: (g.instances ?? []).map((inst) => ({
			...inst,
			questions: (inst.questions ?? [])
				.filter((iq) => !COMPUTED_OR_HIDDEN_INTERVIEW_FACTS.has(iq.fact))
				.map(normalizeQuestionLabelAndOptions)
		}))
	}));

	return {
		...page,
		questions: withBias.map((item) => item.q),
		groups
	};
}

/**
 * Infers a sensible starting point when opening an older `.t4a` save without
 * persisted `metadata.resume`, so returning users jump past already-started steps.
 */
export function inferLegacyResumeState(page: InterviewPage): ResumeState {
	const questions = page.questions ?? [];
	const groups = page.groups ?? [];
	const activeTopics = detectActiveTopics(questions, groups);
	const topicStageById = new Map(GUIDED_TOPICS.map((t) => [t.id, t.stage] as const));

	let hasOther = false;
	let hasDeductions = false;
	let hasIncome = false;
	for (const topicId of activeTopics) {
		const stage = topicStageById.get(topicId);
		if (stage === 'other') hasOther = true;
		else if (stage === 'deductions') hasDeductions = true;
		else if (stage === 'income') hasIncome = true;
	}

	if (hasOther) {
		return { screen: 'interview', interview_section: 'federal', guided_stage: 'other' };
	}
	if (hasDeductions) {
		return { screen: 'interview', interview_section: 'federal', guided_stage: 'deductions' };
	}
	if (hasIncome) {
		return { screen: 'interview', interview_section: 'federal', guided_stage: 'income' };
	}

	const filingStatusQ = questions.find((q) => q.fact === 'us.filing_status');
	if (typeof filingStatusQ?.value === 'string' && filingStatusQ.value.trim().length > 0) {
		return {
			screen: 'interview',
			interview_section: 'federal',
			guided_stage: 'income',
			personal_step: 3
		};
	}

	if (groups.some((g) => g.kind === 'us.person' && g.count > 0)) {
		return {
			screen: 'interview',
			interview_section: 'federal',
			guided_stage: 'personal',
			personal_step: 2
		};
	}

	const lifeEvents = partitionPersonalStepQuestions(questions, 'marital_life_events', null);
	if (lifeEvents.hasDeceasedAnswers || lifeEvents.primaryQuestions.some(isQuestionAnswered)) {
		return {
			screen: 'interview',
			interview_section: 'federal',
			guided_stage: 'personal',
			personal_step: 1
		};
	}

	return {
		screen: 'interview',
		interview_section: 'federal',
		guided_stage: 'personal',
		personal_step: 0
	};
}

export interface BusinessSectionGroup {
	id: string;
	title: string;
	subtitle?: string;
	questions: Question[];
}

export interface BusinessInstancePartition {
	sections: BusinessSectionGroup[];
	optional: Question[];
}

const BUSINESS_DETAIL_SUFFIXES = new Set([
	'owner',
	'l0.business.activity',
	'business_name',
	'l0.business.code'
]);

const BUSINESS_INCOME_SUFFIXES = new Set([
	'gross_receipts',
	'returns_and_allowances',
	'other_income'
]);

const BUSINESS_COMMON_EXPENSE_SUFFIXES = new Set([
	'exp.l22',
	'exp.l18',
	'exp.l8',
	'exp.l21',
	'exp.l20a',
	'exp.l20b',
	'exp.l17',
	'exp.l15',
	'exp.l25',
	'exp.l24a',
	'meals_actual',
	'other_expenses'
]);

function businessFactSuffix(fact: string): string {
	const schcMatch = /^us\.schc\.\d+\.(.+)$/.exec(fact);
	if (schcMatch) return schcMatch[1];
	const f7206Match = /^us\.f7206\.\d+\.(.+)$/.exec(fact);
	if (f7206Match) return `f7206.${f7206Match[1]}`;
	return fact;
}

/**
 * Organizes a Schedule C business (`us.schc.<N>`) into clear guided sections
 * (Business Details & Owner, Income, Common Business Expenses) plus a collapsible panel
 * for specialized expenses, home office, self-employed health insurance, and accounting rules.
 */
export function partitionBusinessInstanceQuestions(
	questions: Question[],
	focusFactId?: string | null
): BusinessInstancePartition {
	const ordered = [...questions].sort((a, b) => {
		const orderDiff = (a.order ?? 1000) - (b.order ?? 1000);
		return orderDiff !== 0 ? orderDiff : a.fact.localeCompare(b.fact);
	});

	const details: Question[] = [];
	const income: Question[] = [];
	const commonExpenses: Question[] = [];
	const optional: Question[] = [];

	for (const q of ordered) {
		const suffix = businessFactSuffix(q.fact);
		const answered = q.value !== null && q.value !== undefined && q.value !== '';
		const focused = focusFactId === q.fact;

		if (BUSINESS_DETAIL_SUFFIXES.has(suffix)) {
			details.push(q);
		} else if (BUSINESS_INCOME_SUFFIXES.has(suffix)) {
			income.push(q);
		} else if (BUSINESS_COMMON_EXPENSE_SUFFIXES.has(suffix)) {
			commonExpenses.push(q);
		} else if (!q.advanced || answered || focused) {
			optional.push(q);
		}
	}

	const sections: BusinessSectionGroup[] = [];
	if (details.length > 0) {
		sections.push({
			id: 'business-details',
			title: 'Business Details & Owner',
			subtitle: 'Who runs this business and what kind of work it does (Schedule C Lines A–C).',
			questions: details
		});
	}
	if (income.length > 0) {
		sections.push({
			id: 'business-income',
			title: 'Business Income (Part I)',
			subtitle: 'Tuition, client payments, or sales not already reported on a 1099-NEC or 1099-K.',
			questions: income
		});
	}
	if (commonExpenses.length > 0) {
		sections.push({
			id: 'business-expenses',
			title: 'Common Business Expenses (Part II)',
			subtitle: 'Leave blank for any category that does not apply ($0).',
			questions: commonExpenses
		});
	}

	return { sections, optional };
}

const RENTAL_DETAIL_ORDER = [
	'is_foreign',
	'address.street',
	'address.city',
	'address.state',
	'address.zip',
	'property_type',
	'fair_rental_days',
	'personal_use_days',
	'qjv',
	'active_participation'
];
const RENTAL_DETAIL_SUFFIXES = new Set(RENTAL_DETAIL_ORDER);

const RENTAL_INCOME_SUFFIXES = new Set(['l3', 'l4']);

const RENTAL_EXPENSE_ORDER = [
	'l5',
	'l6',
	'l7',
	'l8',
	'l9',
	'l10',
	'l11',
	'l12',
	'l13',
	'l13a',
	'l13b',
	'l13_user',
	'l14',
	'l15',
	'l16',
	'l17',
	'l18_user',
	'l19',
	'l19_user',
	'other_expenses'
];
const RENTAL_EXPENSE_SUFFIXES = new Set(RENTAL_EXPENSE_ORDER);

const FOREIGN_DEPRECIATION_ORDER = [
	'building_basis',
	'placed_in_service_year',
	'placed_in_service_month',
	'prior_depreciation'
];
const FOREIGN_DEPRECIATION_SUFFIXES = new Set(FOREIGN_DEPRECIATION_ORDER);

function rentalFactSuffix(fact: string): string {
	const usMatch = /^us\.rental\.property\.\d+\.(.+)$/.exec(fact);
	if (usMatch) return usMatch[1];
	const caMatch = /^ca\.rental\.property\.\d+\.(.+)$/.exec(fact);
	if (caMatch) return `ca.${caMatch[1]}`;
	return fact;
}

function sortBySuffixOrder(items: Question[], order: string[]): Question[] {
	const rank = new Map(order.map((suffix, idx) => [suffix, idx]));
	return [...items].sort((a, b) => {
		const ra = rank.get(rentalFactSuffix(a.fact)) ?? order.length;
		const rb = rank.get(rentalFactSuffix(b.fact)) ?? order.length;
		return ra - rb;
	});
}

/**
 * Organizes a Schedule E rental property (`us.rental.property.<N>`) into clean sections
 * (Property Details & Use, Rental Income, Rental Expenses, plus Foreign Property Depreciation
 * when located outside the U.S.) and a collapsible panel for advanced depreciation, ADS
 * eligibility checks, prior passive losses, and state adjustments.
 */
export function partitionRentalInstanceQuestions(
	questions: Question[],
	focusFactId?: string | null
): BusinessInstancePartition {
	const details: Question[] = [];
	const income: Question[] = [];
	const expenses: Question[] = [];
	const foreignDep: Question[] = [];
	const optional: Question[] = [];

	const isForeign =
		questions.find((q) => rentalFactSuffix(q.fact) === 'is_foreign')?.value === true;

	for (const rawQ of questions) {
		const suffix = rentalFactSuffix(rawQ.fact);
		const answered = rawQ.value !== null && rawQ.value !== undefined && rawQ.value !== '';
		const focused = focusFactId === rawQ.fact;
		let q = rawQ;

		if (isForeign) {
			if (suffix === 'address.state') {
				q = { ...rawQ, label: 'Province, region, or country' };
			} else if (suffix === 'address.zip') {
				q = { ...rawQ, label: 'Postal code' };
			} else if (suffix === 'l18_user') {
				q = {
					...rawQ,
					label: 'Foreign depreciation (manual, Line 18)'
				};
			}
		}

		if (RENTAL_DETAIL_SUFFIXES.has(suffix)) {
			details.push(q);
		} else if (RENTAL_INCOME_SUFFIXES.has(suffix)) {
			income.push(q);
		} else if (RENTAL_EXPENSE_SUFFIXES.has(suffix)) {
			expenses.push(q);
		} else if (isForeign && FOREIGN_DEPRECIATION_SUFFIXES.has(suffix)) {
			foreignDep.push(q);
		} else if (!q.advanced || answered || focused) {
			optional.push(q);
		}
	}

	const sections: BusinessSectionGroup[] = [];
	if (details.length > 0) {
		sections.push({
			id: 'rental-details',
			title: 'Property Details & Use',
			subtitle: 'Location (U.S. or foreign), address, property type, rental vs. personal-use days, and participation.',
			questions: sortBySuffixOrder(details, RENTAL_DETAIL_ORDER)
		});
	}
	if (income.length > 0) {
		sections.push({
			id: 'rental-income',
			title: 'Rental Income (Lines 3–4)',
			subtitle: isForeign
				? 'Total rents and royalties received during the tax year, converted to U.S. dollars (USD).'
				: 'Total rents and royalties received for this property during the tax year.',
			questions: income
		});
	}
	if (expenses.length > 0) {
		sections.push({
			id: 'rental-expenses',
			title: 'Rental Expenses (Lines 5–19)',
			subtitle: 'Leave blank for any expense category that does not apply ($0).',
			questions: sortBySuffixOrder(expenses, RENTAL_EXPENSE_ORDER)
		});
	}
	if (foreignDep.length > 0) {
		sections.push({
			id: 'rental-foreign-depreciation',
			title: 'Foreign Property Depreciation (30-Year ADS, Line 18)',
			subtitle:
				'Foreign residential rentals use 30-year straight-line ADS depreciation (IRC § 168(g)). Use the Property Depreciation helper above, or enter building basis (excluding land) and placement date in USD below (or enter a manual amount on Line 18 above).',
			questions: sortBySuffixOrder(foreignDep, FOREIGN_DEPRECIATION_ORDER)
		});
	}

	return { sections, optional };
}
