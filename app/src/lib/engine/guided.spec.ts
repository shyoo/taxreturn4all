import { describe, expect, it } from 'vitest';
import {
	buildFilingStatusCards,
	detectActiveTopics,
	FORM_TAB_LABELS,
	inferLegacyResumeState,
	isQuestionAnswered,
	normalizeInterviewPage,
	resolveFactTarget,
	resolveFormLineDescription,
	topicsForStage
} from './guided';
import { MockEngine } from './mock';
import { TaxAppState } from './state.svelte';
import type { FormLine, InterviewPage, Question, RepeatGroup } from './types';

function q(
	fact: string,
	overrides: Partial<Question> = {}
): Question {
	return {
		fact,
		kind: 'text',
		label: fact,
		value: null,
		required: false,
		...overrides
	};
}

describe('guided interview helpers', () => {
	it('treats boolean false and numeric zero as answered while null/empty are unanswered', () => {
		expect(isQuestionAnswered(q('a', { value: null }))).toBe(false);
		expect(isQuestionAnswered(q('b', { value: '' }))).toBe(false);
		expect(isQuestionAnswered(q('c', { value: { date: '' } }))).toBe(false);
		expect(isQuestionAnswered(q('d', { kind: 'bool', value: false }))).toBe(true);
		expect(isQuestionAnswered(q('e', { kind: 'count', value: 0 }))).toBe(true);
		expect(isQuestionAnswered(q('f', { kind: 'date', value: { date: '2025-04-15' } }))).toBe(true);
	});

	it('detects active topics from answered non-advanced questions and non-empty repeat groups', () => {
		const questions: Question[] = [
			q('us.hsa.taxpayer.coverage', { topic: 'hsa', advanced: false, value: 'self_only' }),
			q('us.ira.taxpayer.notes', { topic: 'retirement_contrib', advanced: true, value: 'x' }),
			q('us.scha.medical.expenses', { topic: 'itemized_medical', advanced: false, value: null })
		];
		const groups: RepeatGroup[] = [
			{
				group: 'us.edu.student',
				kind: 'us.edu.student',
				label: 'Student',
				help: '',
				citation: '',
				count: 1,
				max: 5,
				can_add: true,
				instances: []
			}
		];

		const active = detectActiveTopics(questions, groups);
		expect(active.has('hsa')).toBe(true);
		expect(active.has('education')).toBe(true);
		expect(active.has('retirement_contrib')).toBe(false);
		expect(active.has('itemized_medical')).toBe(false);

		const buckets = topicsForStage('deductions', questions, groups);
		expect(buckets.map((b) => b.meta.id)).toContain('hsa');
		expect(buckets.map((b) => b.meta.id)).toContain('education');
		expect(buckets.find((b) => b.meta.id === 'retirement_contrib')).toBeUndefined();
	});

	it('ranks filing status recommendations from us.status qualification lines', () => {
		const lines: FormLine[] = [
			{ id: 'us.status.qualifies_single', label: '', value: 'true', computed: true },
			{ id: 'us.status.qualifies_mfj', label: '', value: 'false', computed: true },
			{ id: 'us.status.qualifies_mfs', label: '', value: 'false', computed: true },
			{ id: 'us.status.qualifies_hoh', label: '', value: 'true', computed: true },
			{ id: 'us.status.qualifies_qss', label: '', value: 'false', computed: true }
		];

		const cards = buildFilingStatusCards(lines, 'hoh');
		const hoh = cards.find((c) => c.value === 'hoh')!;
		const single = cards.find((c) => c.value === 'single')!;
		expect(hoh.qualified).toBe(true);
		expect(hoh.recommended).toBe(true);
		expect(hoh.selected).toBe(true);
		expect(single.qualified).toBe(true);
		expect(single.recommended).toBe(false);
	});

	it('resolves diagnostic fact IDs to guided stage, step, and topic', () => {
		expect(resolveFactTarget('us.taxpayer.dob', false)).toMatchObject({
			section: 'federal',
			stage: 'personal',
			personalStep: 0
		});
		expect(resolveFactTarget('us.person.1.dob', false)).toMatchObject({
			section: 'federal',
			stage: 'personal',
			personalStep: 2,
			groupId: 'us.person',
			instanceIndex: 1
		});
		expect(resolveFactTarget('us.schc.0.gross_receipts', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment',
			instanceIndex: 0
		});
		expect(resolveFactTarget('ca.ftb3514.opt_out', false)).toMatchObject({
			section: 'california',
			stage: 'state',
			topic: 'state_credits'
		});
	});

	it('TaxAppState.jumpToFix opens exact guided topic and focusFactId for real engine', () => {
		const state = new TaxAppState();
		state.isMock = false;
		state.jumpToFix({
			severity: 'error',
			message: 'Confirm EIC eligibility',
			ids: ['us.eic.prior_disallowance']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('federal');
		expect(state.activeGuidedStage).toBe('deductions');
		expect(state.activeTopic).toBe('family_credits');
		expect(state.focusFactId).toBe('us.eic.prior_disallowance');
		expect(state.advancedDrawerOpen).toBe(false);
	});

	it('inferLegacyResumeState jumps past About you based on answered personal/guided sections', () => {
		const basePage = (overrides: Partial<InterviewPage> = {}): InterviewPage => ({
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 0 },
			questions: [],
			groups: [],
			...overrides
		});

		expect(inferLegacyResumeState(basePage())).toEqual({
			screen: 'interview',
			interview_section: 'federal',
			guided_stage: 'personal',
			personal_step: 0
		});

		expect(
			inferLegacyResumeState(
				basePage({
					questions: [
						q('us.taxpayer.marital_status_dec31', {
							stage: 'personal',
							topic: 'marital_life_events',
							value: 'married'
						})
					]
				})
			)
		).toMatchObject({ guided_stage: 'personal', personal_step: 1 });

		expect(
			inferLegacyResumeState(
				basePage({
					groups: [
						{
							group: 'us.person',
							kind: 'us.person',
							label: 'Household person',
							help: '',
							citation: '',
							count: 1,
							max: 4,
							can_add: true,
							instances: []
						}
					]
				})
			)
		).toMatchObject({ guided_stage: 'personal', personal_step: 2 });

		expect(
			inferLegacyResumeState(
				basePage({
					questions: [
						q('us.filing_status', {
							stage: 'personal',
							topic: 'filing_status',
							value: 'single'
						})
					]
				})
			)
		).toMatchObject({ guided_stage: 'income', personal_step: 3 });

		expect(
			inferLegacyResumeState(
				basePage({
					questions: [
						q('us.eic.opt_out', {
							stage: 'deductions',
							topic: 'family_credits',
							value: true
						})
					]
				})
			)
		).toEqual({
			screen: 'interview',
			interview_section: 'federal',
			guided_stage: 'deductions'
		});
	});

	it('TaxAppState captureResumeState and applyResumeState sanitize invalid fields and roundtrip via MockEngine', async () => {
		const state = new TaxAppState();
		state.engine = new MockEngine();
		state.isMock = false;
		state.hasReturn = true;
		state.activeScreen = 'interview';
		state.activeInterviewSection = 'california';
		state.activeGuidedStage = 'state';
		state.activePersonalStep = 2;
		state.activeTopic = 'state_credits';
		state.activeDocumentsSection = 'deductions';
		state.activeForm = 'ca.f540';
		state.selectedInstances = { 'us.person': 1 };
		state.setSectionCompleted('docs:income', true);
		state.setSectionCompleted('stage:other', true);
		state.setTopicSkipped('federal', 'education', true);
		state.setTopicSkipped('california', 'state_credits', true);

		const captured = state.captureResumeState();
		expect(captured).toEqual({
			screen: 'interview',
			interview_section: 'california',
			guided_stage: 'state',
			personal_step: 2,
			topic: 'state_credits',
			documents_section: 'deductions',
			form: 'ca.f540',
			selected_instances: { 'us.person': 1 },
			completed_sections: ['docs:income', 'stage:other'],
			skipped_topics: ['california:state_credits', 'federal:education']
		});

		await state.saveReturnToPath({ path: 'mem://resume-test.t4a' });
		const reopened = await state.openReturn({ path: 'mem://resume-test.t4a' });
		expect(reopened.resume).toEqual(captured);

		// Adding an income document clears prior completion on income documents/stage, leaving stage:other untouched.
		await state.addDocument({ kind: 'w2', data: { employer: 'Acme', wages: '50000' } });
		expect(state.isSectionCompleted('docs:income')).toBe(false);
		expect(state.isSectionCompleted('stage:other')).toBe(true);

		// Peeking into a topic marks it enabled; marking it skipped clears enabledTopics cleanly.
		state.openGuidedTopic('deductions', 'foreign_tax', 'federal');
		expect(state.enabledTopics['foreign_tax']).toBe(true);
		state.setTopicSkipped('federal', 'foreign_tax', true);
		expect(state.isTopicSkipped('federal', 'foreign_tax')).toBe(true);
		expect(state.enabledTopics['foreign_tax']).toBeUndefined();

		// Opening a skipped topic clears its skipped flag automatically.
		state.openGuidedTopic('deductions', 'foreign_tax', 'federal');
		expect(state.isTopicSkipped('federal', 'foreign_tax')).toBe(false);

		// Sanitizes out-of-range steps, invalid screen, unknown state section, unknown completed_sections, unknown skipped_topics, and mismatched topic
		state.resetGuidedState();
		state.applyResumeState(
			{
				screen: 'bogus_screen',
				interview_section: 'texas',
				guided_stage: 'state',
				personal_step: 99,
				topic: 'education',
				documents_section: 'unknown',
				form: 'us.f1040',
				selected_instances: { 'us.person': -1, 'us.schc': 2 },
				completed_sections: ['docs:deductions', 'bogus:key'],
				skipped_topics: [
					'federal:education',
					'new_york:state_credits',
					'california:state_credits',
					'federal:bogus_topic',
					'no_colon'
				]
			},
			['ny']
		);
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('new_york');
		expect(state.activeGuidedStage).toBe('state');
		// Clamped to the last Personal & Family step (5. Health Coverage).
		expect(state.activePersonalStep).toBe(4);
		expect(state.activeTopic).toBeNull();
		expect(state.activeDocumentsSection).toBe('income');
		expect(state.selectedInstances).toEqual({ 'us.schc': 2 });
		expect(state.isSectionCompleted('docs:deductions')).toBe(true);
		expect(state.completedSections).toEqual({ 'docs:deductions': true });
		expect(state.skippedTopics).toEqual({
			'federal:education': true,
			'new_york:state_credits': true
		});

		// Setting a fact inside a skipped topic clears its skipped flag, and adding a group instance clears its topic too
		state.setTopicSkipped('federal', 'foreign_tax', true);
		await state.setFact('us.foreign_tax.has_other_foreign_taxes', true);
		expect(state.isTopicSkipped('federal', 'foreign_tax')).toBe(false);
		await state.changeGroup('us.edu.student');
		expect(state.isTopicSkipped('federal', 'education')).toBe(false);

		// Also verify state stage without any states falls back to personal federal
		state.applyResumeState(
			{
				screen: 'interview',
				interview_section: 'california',
				guided_stage: 'state'
			},
			[]
		);
		expect(state.activeGuidedStage).toBe('personal');
		expect(state.activeInterviewSection).toBe('federal');
	});

	it('normalizeInterviewPage hides Schedule E Question B unless Question A is Yes', () => {
		const pageFor = (
			lineAValue: boolean | null,
			lineBValue: boolean | null = null
		): InterviewPage => ({
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 2 },
			questions: [
				q('us.sche.line_a_1099_required', { value: lineAValue }),
				q('us.sche.line_b_1099_filed', { value: lineBValue })
			],
			groups: []
		});

		expect(
			normalizeInterviewPage(pageFor(null), 2025).questions.map((item) => item.fact)
		).toEqual(['us.sche.line_a_1099_required']);
		expect(
			normalizeInterviewPage(pageFor(false, true), 2025).questions.map((item) => item.fact)
		).toEqual(['us.sche.line_a_1099_required']);
		expect(
			normalizeInterviewPage(pageFor(true), 2025).questions.map((item) => item.fact)
		).toEqual(['us.sche.line_a_1099_required', 'us.sche.line_b_1099_filed']);
	});

	it('maps CA Form 540 payout/refund lines to authoritative formulas without duplicating labels', () => {
		const line = (id: string): FormLine => ({ id, label: '', value: '0', computed: true });
		expect(resolveFormLineDescription(line('ca.f540.l93'))).toBe('Payments balance after use tax');
		expect(resolveFormLineDescription(line('ca.f540.l97'))).toBe('Overpaid tax');
		expect(resolveFormLineDescription(line('ca.f540.l98'))).toBe(
			'Amount applied to next year’s estimated tax'
		);
		expect(resolveFormLineDescription(line('ca.f540.l99'))).toBe(
			'Available overpayment (before voluntary contributions)'
		);
		expect(resolveFormLineDescription(line('ca.f540.l100'))).toBe(
			'Tax due (before penalties and interest)'
		);
		expect(resolveFormLineDescription(line('ca.f540.l110'))).toBe('Total voluntary contributions');
		expect(resolveFormLineDescription(line('ca.f540.l115'))).toContain('refund');
		expect(resolveFormLineDescription(line('ca.f540.refund_or_owed'))).toContain('positive');

		const stateBuckets = topicsForStage(
			'state',
			[q('il.retirement.govt_plan_wages', { stage: 'state', topic: 'state_adjustments' })],
			[]
		);
		expect(stateBuckets[0].meta.subtitle).not.toMatch(/HSA|MFS living-apart/i);
	});

	it('routes Schedule P/AMT and Schedule 1/Form 6251 facts away from Step 1 About You', () => {
		expect(resolveFactTarget('ca.schp.l1', false)).toMatchObject({
			section: 'california',
			stage: 'state',
			topic: 'state_adjustments'
		});
		expect(resolveFactTarget('us.sch1.l3', false)).toMatchObject({
			section: 'federal',
			stage: 'income',
			topic: 'self_employment'
		});
		expect(resolveFactTarget('us.f6251.l2i', false)).toMatchObject({
			section: 'federal',
			stage: 'other',
			topic: 'payments_penalties'
		});
	});

	it('exposes TY2025 Schedule K-1 inside rental and Form 1095-A/8962 inside deductions', () => {
		const groups: RepeatGroup[] = [
			{
				group: 'us.rental.property',
				kind: 'us.rental.property',
				label: 'Rental Property',
				help: '',
				citation: '',
				count: 0,
				max: 3,
				can_add: true,
				instances: []
			},
			{
				group: 'us.k1',
				kind: 'us.k1',
				label: 'Schedule K-1',
				help: '',
				citation: '',
				count: 0,
				max: 5,
				can_add: true,
				instances: []
			},
			{
				group: 'us.1095a',
				kind: 'us.1095a',
				label: 'Form 1095-A Policy',
				help: '',
				citation: '',
				count: 0,
				max: 5,
				can_add: true,
				instances: []
			}
		];

		const incomeBuckets = topicsForStage('income', [], groups, 2025);
		const rental = incomeBuckets.find((b) => b.meta.id === 'rental');
		expect(rental).toBeDefined();
		expect(rental!.groups.map((g) => g.kind)).toContain('us.k1');
		expect(rental!.meta.subtitle).toMatch(/K-1/i);

		const deductionBuckets = topicsForStage('deductions', [], groups, 2025);
		const f8962 = deductionBuckets.find((b) => b.meta.id === 'f8962');
		expect(f8962).toBeDefined();
		expect(f8962!.groups.map((g) => g.kind)).toContain('us.1095a');
	});

	it('provides readable tab labels for newly exposed Federal schedules and preserves enriched descriptions', () => {
		for (const id of [
			'us.scha',
			'us.schb',
			'us.schc',
			'us.schd',
			'us.f8889',
			'us.f8606',
			'us.f8959',
			'us.f8960'
		]) {
			expect(FORM_TAB_LABELS[id], `missing FORM_TAB_LABELS entry for ${id}`).toBeTruthy();
		}

		expect(
			resolveFormLineDescription({
				id: 'ca.schca.l1a.a',
				label: 'Total amount from Form(s) W-2, box 1 — Federal amount (Col A)',
				value: '0.00',
				computed: true
			})
		).toBe('Total amount from Form(s) W-2, box 1 — Federal amount (Col A)');

		expect(
			resolveFormLineDescription({
				id: 'us.scha.l5c',
				label: 'State and local personal property taxes',
				value: '0.00',
				computed: true
			})
		).toBe('State and local personal property taxes');
	});
});
