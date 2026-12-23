import { describe, expect, it } from 'vitest';
import { resolveFactTarget, topicsForStage } from './guided';
import {
	QBI_F8995A_ZERO_CONFIRMED_FACT,
	computeReturnProgress,
	describeDiagnosticGuidance,
	describeDiagnosticLocation,
	documentSectionAttentionItems,
	personalStepAttentionItems,
	resolveDiagnosticRoute,
	sanitizeDiagnosticMessage,
	stageAttentionItems,
	topicBlockingDiagnostics,
	type AttentionItem
} from './progress';
import { TaxAppState } from './state.svelte';
import type { Diagnostic, InterviewPage, Question, TaxDocument } from './types';

function q(fact: string, overrides: Partial<Question> = {}): Question {
	return { fact, kind: 'text', label: fact, value: null, required: false, ...overrides };
}

function page(section: string, questions: Question[], groups: InterviewPage['groups'] = []): InterviewPage {
	return { section, title: section, progress: { done: 0, total: 0 }, questions, groups };
}

const CA_SCHP_CITE =
	'FTB Schedule P (540) (2025) Sides 1-2, lines 1,14-26; ftb.ischp.2025, lines 21-22';

function makeFederalPage(): InterviewPage {
	return page('federal', [
		q('id.taxpayer.name.first', { value: 'Alex' }),
		q('us.taxpayer.dob', { kind: 'date', value: { date: '1990-01-01' } }),
		q('us.filing_status', { kind: 'choice', value: 'mfj' }),
		q('us.schc.0.gross_receipts', { stage: 'income', topic: 'self_employment', kind: 'money', value: '3500.00' }),
		q('us.sche.line_a_1099_required', { stage: 'income', topic: 'rental', kind: 'bool' }),
		q('us.hsa.taxpayer.year_end_value', { stage: 'deductions', topic: 'hsa', kind: 'money', advanced: true }),
		q('us.foreign_tax.elect_without_1116', { stage: 'other', topic: 'foreign_tax', kind: 'bool', value: true }),
		q('us.person.0.months_lived_with_taxpayer', { kind: 'count', value: 12 }),
		q('us.ira.taxpayer.prior_basis', { stage: 'deductions', topic: 'retirement_contrib', kind: 'money' })
	]);
}

function makeCaPage(): InterviewPage {
	return page('california', [
		q('ca.residency.status', { kind: 'choice', value: 'full_year_resident', required: true }),
		q('ca.health_coverage.full_year', { kind: 'bool', value: false }),
		q('ca.schp.l1', { stage: 'state', topic: 'state_adjustments', kind: 'money' }),
		q('ca.f540.l18', { stage: 'state', topic: 'state_adjustments', kind: 'money' }),
		q('ca.amt.depreciation', { stage: 'state', topic: 'state_adjustments', kind: 'money' })
	]);
}

function makeNyPage(): InterviewPage {
	return page('new_york', [
		q('ny.residency', { kind: 'choice', value: 'full_year_resident', required: true }),
		q('ny.it196.claim_itemized', { stage: 'state', topic: 'state_itemized', kind: 'bool' })
	]);
}

function assertJumpMatchesItem(
	item: AttentionItem,
	state: TaxAppState,
	expectedContext: {
		kind: 'income_stage' | 'deductions_stage' | 'other_stage' | 'state_section' | 'personal_step' | 'document_section';
		section?: string;
		stepIndex?: number;
		docCategory?: 'income' | 'deductions';
	}
) {
	if (item.documentTarget) {
		state.openDocumentTarget(
			item.documentTarget.kind,
			item.documentTarget.index,
			item.documentTarget.boxKey
		);
		expect(state.activeScreen, item.key).toBe('documents');
		if (expectedContext.docCategory) {
			expect(state.activeDocumentsSection, item.key).toBe(expectedContext.docCategory);
		}
		return;
	}

	state.jumpToFix(item.diagnostic);
	if (item.personalStep !== undefined) {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('personal');
		expect(state.activePersonalStep, item.key).toBe(item.personalStep);
		return;
	}
	if (expectedContext.kind === 'income_stage') {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('income');
		expect(state.activeInterviewSection, item.key).toBe('federal');
		if (item.topicId) expect(state.activeTopic, item.key).toBe(item.topicId);
	} else if (expectedContext.kind === 'deductions_stage') {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('deductions');
		expect(state.activeInterviewSection, item.key).toBe('federal');
		if (item.topicId) expect(state.activeTopic, item.key).toBe(item.topicId);
	} else if (expectedContext.kind === 'other_stage') {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('other');
		expect(state.activeInterviewSection, item.key).toBe('federal');
		if (item.topicId) expect(state.activeTopic, item.key).toBe(item.topicId);
	} else if (expectedContext.kind === 'state_section') {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('state');
		expect(state.activeInterviewSection, item.key).toBe(expectedContext.section);
		if (item.topicId) {
			const expectedTopic = item.topicId === 'state_core' ? null : item.topicId;
			expect(state.activeTopic, item.key).toBe(expectedTopic);
		}
	} else if (expectedContext.kind === 'personal_step') {
		expect(state.activeScreen, item.key).toBe('interview');
		expect(state.activeGuidedStage, item.key).toBe('personal');
		expect(state.activePersonalStep, item.key).toBe(expectedContext.stepIndex);
	}
}

describe('canonical diagnostic routing & cross-jurisdiction isolation', () => {
	it('keeps every CA Schedule P / AMT diagnostic out of Federal Income/Personal and routes strictly to California', () => {
		const federal = makeFederalPage();
		const ca = makeCaPage();
		const incomeBuckets = topicsForStage('income', federal.questions, federal.groups, 2025);
		const dedBuckets = topicsForStage('deductions', federal.questions, federal.groups, 2025);
		const otherBuckets = topicsForStage('other', federal.questions, federal.groups, 2025);
		const caBuckets = topicsForStage('state', ca.questions, ca.groups, 2025);

		const schPCases: Diagnostic[] = [
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.sch1.l3'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.sch1.l5'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.sch1.l6'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.sch1.l8a'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.f6251.l2i'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.scha.l9'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Review Schedule P exemption limitation for taxpayer under age 24',
				ids: ['us.taxpayer.dob'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Private-activity bond California AMT treatment requires issuer-specific review',
				ids: ['us.1099-int.*.box9'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P itemized deduction adjustments and credit limitations require review',
				ids: ['ca.f540.l18'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'unsupported',
				message: 'Schedule P preferences, business exclusions, NOLs, prior credits and specialized adjustments are unsupported',
				ids: ['ca.amt.*'],
				citation: CA_SCHP_CITE
			}
		];

		for (const d of schPCases) {
			expect(describeDiagnosticLocation(d, [], []), d.ids.join(',')).toBe(
				'California Return · Adjustments & AMT'
			);
			const route = resolveDiagnosticRoute(d, { isMock: false });
			expect(route, d.ids.join(',')).toMatchObject({
				kind: 'topic',
				section: 'california',
				stage: 'state',
				topic: 'state_adjustments'
			});

			const state = new TaxAppState();
			state.isMock = false;
			state.jumpToFix(d);
			expect(state.activeScreen, d.ids.join(',')).toBe('interview');
			expect(state.activeGuidedStage, d.ids.join(',')).toBe('state');
			expect(state.activeInterviewSection, d.ids.join(',')).toBe('california');
			expect(state.activeTopic, d.ids.join(',')).toBe('state_adjustments');

			// Must NEVER leak onto Federal stages or Personal Steps 1–5
			expect(
				stageAttentionItems({ stage: 'income', page: federal, buckets: incomeBuckets, diagnostics: [d] }),
				`income leak for ${d.ids.join(',')}`
			).toEqual([]);
			expect(
				stageAttentionItems({ stage: 'deductions', page: federal, buckets: dedBuckets, diagnostics: [d] }),
				`deductions leak for ${d.ids.join(',')}`
			).toEqual([]);
			expect(
				stageAttentionItems({ stage: 'other', page: federal, buckets: otherBuckets, diagnostics: [d] }),
				`other leak for ${d.ids.join(',')}`
			).toEqual([]);
			for (let stepIdx = 0; stepIdx < 5; stepIdx++) {
				expect(
					personalStepAttentionItems({ stepIndex: stepIdx, federal, statePages: { california: ca }, diagnostics: [d] }),
					`step ${stepIdx} leak for ${d.ids.join(',')}`
				).toEqual([]);
			}

			// Must appear strictly on California state_adjustments
			const caItems = stageAttentionItems({
				stage: 'state',
				page: ca,
				buckets: caBuckets,
				diagnostics: [d]
			});
			expect(caItems, `CA items for ${d.ids.join(',')}`).toHaveLength(1);
			expect(caItems[0].topicId).toBe('state_adjustments');
		}
	});

	it('routes state-cited US IDs and mixed state+US IDs to the owning state while preserving intentional Federal exceptions', () => {
		const federal = makeFederalPage();
		const ca = makeCaPage();
		const ny = makeNyPage();

		const stateCitedCases: Array<{ d: Diagnostic; section: string; topic: string }> = [
			{
				d: {
					severity: 'unsupported',
					message: 'California real estate professional election requires separate FTB 3801 review',
					ids: ['us.rental.real_estate_professional'],
					citation: 'ftb.f3801.2025; R&TC §§ 17551, 17561'
				},
				section: 'california',
				topic: 'state_adjustments'
			},
			{
				d: {
					severity: 'unsupported',
					message: 'California gambling loss adjustment requires Schedule CA review',
					ids: ['us.scha.gambling_losses'],
					citation: 'FTB 540 Booklet (2025) pp.58-68, Schedule CA (540) instructions'
				},
				section: 'california',
				topic: 'state_adjustments'
			},
			{
				d: {
					severity: 'unsupported',
					message: 'Different federal/California filing statuses require a pro forma return',
					ids: ['ca.filing_status', 'us.filing_status'],
					citation: 'FTB 540 Booklet (2025) pp.11-13, Filing Status'
				},
				section: 'california',
				topic: 'state_core'
			},
			{
				d: {
					severity: 'unsupported',
					message: 'New York gambling loss modification requires separate review',
					ids: ['us.scha.gambling_losses'],
					citation: 'NYS DTF IT-196 Instructions (2025)'
				},
				section: 'new_york',
				topic: 'state_itemized'
			}
		];

		for (const { d, section, topic } of stateCitedCases) {
			const route = resolveDiagnosticRoute(d, { isMock: false });
			expect(route, d.message).toMatchObject({ kind: 'topic', stage: 'state', section, topic });
			const incomeBuckets = topicsForStage('income', federal.questions, federal.groups, 2025);
			expect(
				stageAttentionItems({ stage: 'income', page: federal, buckets: incomeBuckets, diagnostics: [d] })
			).toEqual([]);
			const statePage = section === 'california' ? ca : ny;
			const stateBuckets = topicsForStage('state', statePage.questions, statePage.groups, 2025);
			expect(
				stageAttentionItems({ stage: 'state', page: statePage, buckets: stateBuckets, diagnostics: [d] })
			).toHaveLength(1);
		}

		// Mixed MS + US fact routes to MS state return, not Federal Forms View
		expect(
			resolveDiagnosticRoute(
				{ severity: 'unsupported', message: 'Non-MS municipal bond interest', ids: ['us.f1040.l2b', 'ms.muni_interest_non_ms'] },
				{ isMock: false }
			)
		).toMatchObject({ kind: 'topic', stage: 'state', section: 'ms' });

		// Concrete document box IDs emitted by state rules still route directly to the document editor
		expect(
			resolveDiagnosticRoute(
				{
					severity: 'unsupported',
					message: 'W-2 box 16 requires a box 15 state or explicit normalized California wages',
					ids: ['us.w2.0.box16'],
					citation: 'FTB 540 Booklet (2025) p.12'
				},
				{
					docs: [{ id: 'w2_0', kind: 'w2', owner: 'taxpayer', title: 'W-2: Acme', data: {} }],
					isMock: false
				}
			)
		).toMatchObject({ kind: 'document', docKind: 'w2', index: 0, boxKey: 'box-16' });

		// Preserved intentional Federal exceptions
		const healthDiag: Diagnostic = {
			severity: 'unsupported',
			message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
			ids: ['ca.health_coverage.full_year'],
			citation: 'FTB 3853 (2025)'
		};
		expect(resolveDiagnosticRoute(healthDiag, { isMock: false })).toMatchObject({
			kind: 'personal',
			stage: 'personal',
			personalStep: 4
		});
		const caBuckets = topicsForStage('state', ca.questions, ca.groups, 2025);
		const caHealthItems = stageAttentionItems({
			stage: 'state',
			page: ca,
			buckets: caBuckets,
			diagnostics: [healthDiag]
		});
		expect(caHealthItems).toHaveLength(1);
		expect(caHealthItems[0]).toMatchObject({
			location: 'Step 5 · Health Coverage',
			actionLabel: 'Go to Step 5 →',
			topicId: null,
			personalStep: 4
		});
		for (const bucket of caBuckets) {
			expect(
				topicBlockingDiagnostics({
					bucket,
					allPageQuestions: ca.questions,
					diagnostics: [healthDiag],
					section: 'california',
					stage: 'state'
				}),
				`CA topic ${bucket.meta.id} must not claim Step 5 health coverage`
			).toEqual([]);
		}

		const caRentalDiag: Diagnostic = {
			severity: 'error',
			message: 'Check CA rental depreciation override',
			ids: ['ca.rental.property.0.ca_depreciation_override'],
			citation: 'ftb.f3885a.2025'
		};
		expect(resolveDiagnosticRoute(caRentalDiag, { isMock: false })).toMatchObject({
			kind: 'topic',
			section: 'federal',
			stage: 'income',
			topic: 'rental',
			instanceIndex: 0
		});
	});

	it('routes unsupported.* and federal Schedule C / E / 2210 / 2441 diagnostics to exact topics with plain-English text', () => {
		expect(resolveFactTarget('unsupported.qbi.form_8995a', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('unsupported.qbi.suspended_losses', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('unsupported.sehi.ptc_interaction', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('unsupported.f2210.annualized', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		});
		expect(resolveFactTarget('us.amt.foreign_tax_credit', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		});
		expect(resolveFactTarget('us.f2441.prior_year_expenses_paid_2025', false)).toMatchObject({
			section: 'federal',
			stage: 'deductions',
			topic: 'dependent_care'
		});
		expect(resolveFactTarget('us.f8995.l14', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('us.completely_unknown_fact', false)).toMatchObject({
			stage: 'personal',
			personalStep: 0,
			isFallback: true
		});

		// us.sche interview inputs stay in Guided Interview; computed us.sche.l26 goes to Forms View
		expect(
			resolveDiagnosticRoute({ severity: 'error', message: 'Check 1099', ids: ['us.sche.line_a_1099_required'] })
		).toMatchObject({ kind: 'topic', stage: 'income', topic: 'rental' });
		expect(
			resolveDiagnosticRoute({ severity: 'error', message: 'Check rep status', ids: ['us.sche.real_estate_professional'] })
		).toMatchObject({ kind: 'topic', stage: 'income', topic: 'rental' });
		expect(
			resolveDiagnosticRoute({ severity: 'error', message: 'Check line 26', ids: ['us.sche.l26'] })
		).toMatchObject({ kind: 'forms', formId: 'us.sche', explainId: 'us.sche.l26' });
		expect(resolveFactTarget('us.k1.0.ordinary_income', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'rental',
			groupId: 'us.k1',
			instanceIndex: 0
		});
		expect(
			resolveDiagnosticRoute({
				severity: 'unsupported',
				message: 'Check K-1 basis',
				ids: ['us.k1.0.ordinary_income']
			})
		).toMatchObject({
			kind: 'topic',
			section: 'federal',
			stage: 'income',
			topic: 'rental',
			groupId: 'us.k1',
			instanceIndex: 0
		});
		expect(resolveFactTarget('us.1095a.0.annual.a', false)).toMatchObject({
			section: 'federal',
			stage: 'deductions',
			topic: 'f8962',
			groupId: 'us.1095a',
			instanceIndex: 0
		});
		expect(
			resolveDiagnosticRoute({
				severity: 'unsupported',
				message: 'Check dependent MAGI',
				ids: ['us.f8962.l2b']
			})
		).toMatchObject({
			kind: 'topic',
			section: 'federal',
			stage: 'deductions',
			topic: 'f8962'
		});
		expect(resolveFactTarget('us.f4797.sale.0.gross_sales_price', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'investments'
		});
		expect(resolveFactTarget('us.f8829.0.business_sqft', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('us.f461.l6_farm', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('us.schh.taxpayer.employees.0.cash_wages', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		});
		expect(resolveFactTarget('us.f5695.solar_electric', false)).toMatchObject({
			section: 'federal',
			stage: 'deductions',
			topic: 'other_credits'
		});
		expect(resolveFactTarget('us.f8839.child.0.qualified_expenses', false)).toMatchObject({
			section: 'federal',
			stage: 'deductions',
			topic: 'other_credits'
		});
		expect(resolveFactTarget('us.f8814.child.0.l1a', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'investments'
		});
		expect(resolveFactTarget('us.f8615.parent_taxable_income', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'investments'
		});
		expect(resolveFactTarget('us.f2555.l19', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'foreign_tax'
		});

		// Plain-English sanitization removes raw unsupported.* tokens
		const qbiMsg = sanitizeDiagnosticMessage(
			'unsupported.qbi.form_8995a requires a form or situation not implemented in the TY2025 federal core'
		);
		expect(qbiMsg).toContain('Form 8995-A');
		expect(qbiMsg).not.toContain('unsupported.qbi.form_8995a');
		expect(
			describeDiagnosticLocation({
				severity: 'unsupported',
				message: 'unsupported.qbi.form_8995a requires a form or situation not implemented',
				ids: ['unsupported.qbi.form_8995a']
			})
		).toBe('Guided Interview · Self-Employment & Freelance (Schedule C)');
	});

	it('satisfies the attention-to-jump consistency invariant across a full multi-diagnostic household', () => {
		const federal = makeFederalPage();
		const ca = makeCaPage();
		const ny = makeNyPage();
		const docs: TaxDocument[] = [
			{ id: 'w2_0', kind: 'w2', owner: 'taxpayer', title: 'W-2: Acme', data: {} },
			{
				id: 'b_0',
				kind: '1099-b',
				owner: 'taxpayer',
				title: '1099-B: Broker',
				data: { box1d_proceeds: '1000.00', box5_noncovered: 'true' }
			},
			{
				id: 'r_0',
				kind: '1099-r',
				owner: 'taxpayer',
				title: '1099-R: Fidelity',
				data: { is_conversion: 'true', box7_ira_sep_simple: 'true' }
			},
			{
				id: 'cap_0',
				kind: 'capital-sale',
				owner: 'taxpayer',
				title: '0.1 ETH',
				data: { description: '0.1 ETH', proceeds: '500.00' }
			}
		];
		const diagnostics: Diagnostic[] = [
			{ severity: 'unsupported', message: 'Unrecognized Box 14', ids: ['us.w2.0.box14'] },
			{
				severity: 'error',
				message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
				ids: ['us.capital.l1']
			},
			{ severity: 'error', message: 'Prior IRA basis required', ids: ['us.ira.taxpayer.prior_basis'] },
			{
				severity: 'unsupported',
				message: 'unsupported.qbi.form_8995a requires a form or situation not implemented',
				ids: ['unsupported.qbi.form_8995a']
			},
			{
				severity: 'unsupported',
				message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
				ids: ['us.sch1.l3'],
				citation: CA_SCHP_CITE
			},
			{
				severity: 'error',
				message: 'Year-end account value required for excess contribution excise',
				ids: ['us.hsa.taxpayer.year_end_value']
			},
			{
				severity: 'unsupported',
				message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
				ids: ['ca.health_coverage.full_year']
			},
			{
				severity: 'unsupported',
				message: 'The no-Form-1116 election requires affirmative eligibility',
				ids: ['us.foreign_tax.elect_without_1116']
			},
			{ severity: 'error', message: 'Check taxpayer date of birth', ids: ['us.taxpayer.dob'] },
			{ severity: 'error', message: 'Check dependent months', ids: ['us.person.0.months_lived_with_taxpayer'] },
			{
				severity: 'unsupported',
				message: 'New York itemized deduction review',
				ids: ['ny.it196.claim_itemized'],
				citation: 'NYS DTF IT-196'
			}
		];

		const progress = computeReturnProgress({
			federal,
			statePages: { california: ca, new_york: ny },
			diagnostics,
			documentKinds: docs.map((d) => d.kind),
			documents: docs,
			taxYear: 2025
		});
		expect(progress.stages.income).toBe('attention');
		expect(progress.stages.deductions).toBe('attention');
		expect(progress.stages.other).toBe('attention');
		expect(progress.states.california).toBe('attention');
		expect(progress.states.new_york).toBe('attention');

		const state = new TaxAppState();
		state.isMock = false;
		state.progressDocuments = docs;

		// Check income stage items — Self-Employment must have QBI 8995-A ONLY (NO Schedule P!)
		const incomeBuckets = topicsForStage('income', federal.questions, federal.groups, 2025);
		const seBucket = incomeBuckets.find((b) => b.meta.id === 'self_employment')!;
		const seDiags = topicBlockingDiagnostics({
			bucket: seBucket,
			allPageQuestions: federal.questions,
			diagnostics,
			docs,
			section: 'federal',
			stage: 'income'
		});
		expect(seDiags.map((d) => d.ids[0])).toEqual(['unsupported.qbi.form_8995a']);

		const incomeItems = stageAttentionItems({
			stage: 'income',
			page: federal,
			buckets: incomeBuckets,
			diagnostics,
			docs,
			docCount: 3
		});
		expect(incomeItems.some((i) => /Schedule P/i.test(i.message))).toBe(false);
		for (const item of incomeItems) {
			assertJumpMatchesItem(item, state, { kind: 'income_stage', docCategory: 'income' });
		}

		const dedBuckets = topicsForStage('deductions', federal.questions, federal.groups, 2025);
		for (const item of stageAttentionItems({
			stage: 'deductions',
			page: federal,
			buckets: dedBuckets,
			diagnostics,
			docs
		})) {
			assertJumpMatchesItem(item, state, { kind: 'deductions_stage' });
		}

		const otherBuckets = topicsForStage('other', federal.questions, federal.groups, 2025);
		for (const item of stageAttentionItems({
			stage: 'other',
			page: federal,
			buckets: otherBuckets,
			diagnostics,
			docs
		})) {
			assertJumpMatchesItem(item, state, { kind: 'other_stage' });
		}

		const caBuckets = topicsForStage('state', ca.questions, ca.groups, 2025);
		for (const item of stageAttentionItems({
			stage: 'state',
			page: ca,
			buckets: caBuckets,
			diagnostics,
			docs
		})) {
			assertJumpMatchesItem(item, state, { kind: 'state_section', section: 'california' });
		}

		const nyBuckets = topicsForStage('state', ny.questions, ny.groups, 2025);
		for (const item of stageAttentionItems({
			stage: 'state',
			page: ny,
			buckets: nyBuckets,
			diagnostics,
			docs
		})) {
			assertJumpMatchesItem(item, state, { kind: 'state_section', section: 'new_york' });
		}

		for (let stepIndex = 0; stepIndex < 5; stepIndex++) {
			for (const item of personalStepAttentionItems({
				stepIndex,
				federal,
				statePages: { california: ca, new_york: ny },
				diagnostics,
				docs
			})) {
				assertJumpMatchesItem(item, state, { kind: 'personal_step', stepIndex });
			}
		}

		for (const docItem of documentSectionAttentionItems('income', docs, diagnostics)) {
			assertJumpMatchesItem(docItem, state, { kind: 'document_section', docCategory: 'income' });
		}
	});

	it('routes us.qbi.f8995a_zero_deduction_confirmed to self_employment and provides actionable vs scope-limit guidance', () => {
		expect(resolveFactTarget(QBI_F8995A_ZERO_CONFIRMED_FACT, false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});

		const actionable = describeDiagnosticGuidance({
			severity: 'unsupported',
			message: 'Confirm $0 QBI deduction',
			ids: [QBI_F8995A_ZERO_CONFIRMED_FACT, 'unsupported.qbi.form_8995a']
		});
		expect(actionable?.isScopeLimit).toBe(false);
		expect(actionable?.whatToDo).toContain('Answer Yes below');

		const phaseIn = describeDiagnosticGuidance({
			severity: 'unsupported',
			message: 'unsupported.qbi.form_8995a requires Form 8995-A',
			ids: ['unsupported.qbi.form_8995a']
		});
		expect(phaseIn?.isScopeLimit).toBe(true);
		expect(phaseIn?.whatToDo).toContain('What to do:');
		expect(phaseIn?.whatToDo).toContain('TY2026');

		const schP = describeDiagnosticGuidance({
			severity: 'unsupported',
			message: 'Schedule P business exclusions require a separate worksheet',
			ids: ['us.sch1.l3'],
			citation: CA_SCHP_CITE
		});
		expect(schP?.isScopeLimit).toBe(true);
		expect(schP?.whatToDo).toContain('Schedule P (540)');

		const f2210 = describeDiagnosticGuidance({
			severity: 'unsupported',
			message: 'Annualized income installment method',
			ids: ['unsupported.f2210.annualized']
		});
		expect(f2210?.isScopeLimit).toBe(true);
		expect(f2210?.whatToDo).toContain('Prior-year safe harbor');

		const generic = describeDiagnosticGuidance(
			{
				severity: 'unsupported',
				message: 'Some unautomated form',
				ids: ['us.some_future_rule']
			},
			{ hasActionableQuestion: false }
		);
		expect(generic?.isScopeLimit).toBe(true);
		expect(generic?.whatToDo).toContain('What to do:');
	});

	it('routes us.f1116.* facts into the Foreign Tax Credit guided topic', () => {
		expect(resolveFactTarget('us.f1116.passive.gross_foreign_income', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'foreign_tax'
		});
		expect(resolveFactTarget('us.f1116.general.tax_paid', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'foreign_tax'
		});
	});

	it('routes ca.capital_loss.*, ca.schd.*, and ca.capital_sales.* into CA state_adjustments', () => {
		const diag: Diagnostic = {
			severity: 'unsupported',
			ids: ['ca.capital_loss.same_as_federal'],
			citation: 'ftb.schd.2025, Side 4, Line 6; ftb.ischd.2025, Line 6 & Carryover Worksheet',
			message:
				'Confirm whether incoming 2024 -> 2025 California capital loss carryover equals federal carryover or supply California prior-year carryover inputs'
		};

		for (const id of [
			'ca.capital_loss.same_as_federal',
			'ca.capital_loss.prior.direct_carryover',
			'ca.schd.filed',
			'ca.capital_sales.0.proceeds'
		]) {
			expect(resolveFactTarget(id, false), id).toMatchObject({
				section: 'california',
				stage: 'state',
				topic: 'state_adjustments',
				advanced: false
			});
		}

		const route = resolveDiagnosticRoute(diag, { isMock: false });
		expect(route).toEqual({
			kind: 'topic',
			section: 'california',
			stage: 'state',
			topic: 'state_adjustments',
			focusFactId: 'ca.capital_loss.same_as_federal',
			advanced: false
		});

		const ca = {
			...makeCaPage(),
			questions: [
				...makeCaPage().questions,
				q('ca.capital_loss.same_as_federal', {
					stage: 'state',
					topic: 'state_adjustments',
					kind: 'bool',
					order: 315,
					label: 'Does your prior-year California capital loss carryover match your federal carryover?'
				})
			]
		};
		const caBuckets = topicsForStage('state', ca.questions, ca.groups, 2025);
		expect(describeDiagnosticLocation(diag, [], [])).toBe('California Return');

		const items = stageAttentionItems({
			stage: 'state',
			page: ca,
			buckets: caBuckets,
			diagnostics: [diag]
		});
		expect(items).toHaveLength(1);
		expect(items[0].topicId).toBe('state_adjustments');

		const state = new TaxAppState();
		state.isMock = false;
		state.jumpToFix(diag);
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('california');
		expect(state.activeGuidedStage).toBe('state');
		expect(state.activeTopic).toBe('state_adjustments');
		expect(state.advancedDrawerOpen).toBe(false);
		expect(state.focusFactId).toBe('ca.capital_loss.same_as_federal');
	});
});
