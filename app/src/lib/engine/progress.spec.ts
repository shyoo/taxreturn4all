import { describe, expect, it } from 'vitest';
import {
	HEALTH_PERSONAL_STEP_INDEX,
	HSA_MONTHS,
	PERSONAL_STEPS,
	hsaMonthCoverageFact,
	isHealthCoverageFact,
	resolveFactTarget,
	summarizeHdhpMonths,
	topicsForStage
} from './guided';
import {
	buildDocumentIndexMap,
	canSkipTopic,
	capitalSaleMissingFields,
	computeReturnProgress,
	countDocuments,
	describeDiagnosticLocation,
	diagnosticsForDocument,
	documentBoxKeyFromField,
	documentSectionAttentionItems,
	findCapitalDocsMissingBasis,
	parseDocumentFactId,
	personalStageAttentionItems,
	personalStepAttentionItems,
	resolveDocumentForDiagnosticIndex,
	sanitizeDiagnosticMessage,
	stageAttentionItems,
	stageDocumentIssues,
	stateInterviewSectionId,
	topicBlockingDiagnostics,
	type AttentionItem,
	type ProgressInput
} from './progress';
import type { Diagnostic, InterviewPage, Question, TaxDocument } from './types';

function q(fact: string, overrides: Partial<Question> = {}): Question {
	return { fact, kind: 'text', label: fact, value: null, required: false, ...overrides };
}

function page(section: string, questions: Question[]): InterviewPage {
	return { section, title: section, progress: { done: 0, total: 0 }, questions, groups: [] };
}

function hsaMonths(owner: 'taxpayer' | 'spouse', value: string | null): Question[] {
	return HSA_MONTHS.map((m) => q(hsaMonthCoverageFact(owner, m), { kind: 'choice', value, advanced: true }));
}

function federal(extra: Question[] = []): InterviewPage {
	return page('federal', [
		q('id.taxpayer.name.first', { stage: 'personal', topic: 'about_you' }),
		q('us.taxpayer.dob', { stage: 'personal', topic: 'about_you', kind: 'date', required: true }),
		q('us.taxpayer.marital_status_dec31', { stage: 'personal', topic: 'marital_life_events', kind: 'choice' }),
		q('us.filing_status', { stage: 'personal', topic: 'filing_status', kind: 'choice', required: true }),
		...hsaMonths('taxpayer', null),
		...hsaMonths('spouse', null),
		...extra
	]);
}

function withValues(p: InterviewPage, values: Record<string, Question['value']>): InterviewPage {
	return {
		...p,
		questions: p.questions.map((x) => (x.fact in values ? { ...x, value: values[x.fact] } : x))
	};
}

const base = { statePages: {}, diagnostics: [] as Diagnostic[], documentKinds: [] as string[], taxYear: 2025 };

describe('return progress', () => {
	it('adds a fifth Personal & Family Health Coverage step and routes health facts to it', () => {
		expect(PERSONAL_STEPS).toHaveLength(5);
		expect(PERSONAL_STEPS[HEALTH_PERSONAL_STEP_INDEX]).toMatchObject({ id: 'health', label: '5. Health Coverage' });
		for (const fact of [
			'ca.health_coverage.full_year',
			'dc.has_full_year_health_coverage',
			'us.hsa.taxpayer.months.march.coverage',
			'us.hsa.spouse.is_eligibility_confirmed'
		]) {
			expect(isHealthCoverageFact(fact)).toBe(true);
			expect(resolveFactTarget(fact, false)).toMatchObject({
				section: 'federal',
				stage: 'personal',
				personalStep: HEALTH_PERSONAL_STEP_INDEX
			});
		}
		expect(isHealthCoverageFact('us.hsa.taxpayer.contributions')).toBe(false);
		expect(isHealthCoverageFact('ca.residency.status')).toBe(false);
		// Mock mode keeps its flat section routing.
		expect(resolveFactTarget('ca.health_coverage.full_year', true).section).toBe('state_ca');
	});

	it('summarizes twelve monthly HDHP answers', () => {
		expect(summarizeHdhpMonths(Array(12).fill(null))).toBeNull();
		expect(summarizeHdhpMonths(Array(12).fill('family'))).toBe('family');
		expect(summarizeHdhpMonths([...Array(11).fill('self_only'), 'none'])).toBe('mixed');
		expect(summarizeHdhpMonths(['self_only', ...Array(11).fill(null)])).toBe('mixed');
	});

	it('marks untouched sections todo, typed sections done, and missing required answers started', () => {
		const empty = computeReturnProgress({ ...base, federal: federal() });
		expect(empty.personalSteps).toEqual(['todo', 'todo', 'todo', 'todo', 'todo']);
		expect(empty.stages.personal).toBe('todo');

		const typed = computeReturnProgress({
			...base,
			federal: withValues(federal(), { 'id.taxpayer.name.first': 'Alex' })
		});
		// Name entered but required DOB missing → in progress.
		expect(typed.personalSteps[0]).toBe('started');

		const complete = computeReturnProgress({
			...base,
			federal: withValues(federal(), {
				'id.taxpayer.name.first': 'Alex',
				'us.taxpayer.dob': { date: '1990-01-01' },
				'us.taxpayer.marital_status_dec31': 'unmarried',
				'us.filing_status': 'single'
			})
		});
		expect(complete.personalSteps.slice(0, 4)).toEqual(['done', 'done', 'done', 'done']);
		expect(complete.personalSteps[HEALTH_PERSONAL_STEP_INDEX]).toBe('todo');
		expect(complete.stages.personal).toBe('started');
	});

	it('flags attention when an error diagnostic points at an answered section', () => {
		const p = withValues(federal(), { 'id.taxpayer.name.first': 'Alex', 'us.taxpayer.dob': { date: '1990-01-01' } });
		const result = computeReturnProgress({
			...base,
			federal: p,
			diagnostics: [{ severity: 'error', message: 'bad dob', ids: ['us.taxpayer.dob'] }]
		});
		expect(result.personalSteps[0]).toBe('attention');
		expect(result.stages.personal).toBe('attention');
		const warningOnly = computeReturnProgress({
			...base,
			federal: p,
			diagnostics: [{ severity: 'warning', message: 'fyi', ids: ['us.taxpayer.dob'] }]
		});
		expect(warningOnly.personalSteps[0]).toBe('done');
	});

	it('tracks the health step across HDHP months (taxpayer only unless married) and state coverage', () => {
		const statePages = {
			california: page('california', [q('ca.health_coverage.full_year', { kind: 'bool', stage: 'state' })])
		};
		const single = withValues(federal(), { 'us.filing_status': 'single' });
		expect(
			computeReturnProgress({ ...base, federal: single, statePages }).personalSteps[HEALTH_PERSONAL_STEP_INDEX]
		).toBe('todo');

		const hdhpOnly = {
			...single,
			questions: single.questions.map((x) =>
				x.fact.startsWith('us.hsa.taxpayer.months.') ? { ...x, value: 'self_only' } : x
			)
		};
		expect(
			computeReturnProgress({ ...base, federal: hdhpOnly, statePages }).personalSteps[HEALTH_PERSONAL_STEP_INDEX]
		).toBe('started');

		const caAnswered = {
			california: page('california', [q('ca.health_coverage.full_year', { kind: 'bool', value: true })])
		};
		expect(
			computeReturnProgress({ ...base, federal: hdhpOnly, statePages: caAnswered }).personalSteps[
				HEALTH_PERSONAL_STEP_INDEX
			]
		).toBe('done');

		// Married filers also need the spouse's ledger.
		const married = { ...hdhpOnly, questions: hdhpOnly.questions.map((x) => (x.fact === 'us.filing_status' ? { ...x, value: 'mfj' } : x)) };
		expect(
			computeReturnProgress({ ...base, federal: married, statePages: caAnswered }).personalSteps[
				HEALTH_PERSONAL_STEP_INDEX
			]
		).toBe('started');

		const blocked = computeReturnProgress({
			...base,
			federal: hdhpOnly,
			statePages: caAnswered,
			diagnostics: [{ severity: 'unsupported', message: 'confirm', ids: ['us.hsa.taxpayer.is_eligibility_confirmed'] }]
		});
		expect(blocked.personalSteps[HEALTH_PERSONAL_STEP_INDEX]).toBe('attention');
	});

	it('counts income vs deduction documents and marks open-ended sections started until explicitly completed', () => {
		expect(countDocuments(['w2', '1099-int', '1098', '5498-SA'])).toEqual({ income: 2, deductions: 2 });
		const inProgress = computeReturnProgress({ ...base, federal: federal(), documentKinds: ['w2'] });
		expect(inProgress.documents).toEqual({ income: 1, deductions: 0 });
		expect(inProgress.documentStatuses).toEqual({ income: 'started', deductions: 'todo' });
		expect(inProgress.stages.income).toBe('started');
		expect(inProgress.stages.deductions).toBe('todo');
		expect(inProgress.stages.other).toBe('todo');

		const completed = computeReturnProgress({
			...base,
			federal: federal(),
			documentKinds: ['w2'],
			completedSections: {
				'docs:income': true,
				'docs:deductions': true,
				'stage:income': true,
				'stage:other': true
			}
		});
		expect(completed.documentStatuses).toEqual({ income: 'done', deductions: 'done' });
		expect(completed.stages.income).toBe('done');
		expect(completed.stages.deductions).toBe('todo');
		expect(completed.stages.other).toBe('done');

		const docBlocked = computeReturnProgress({
			...base,
			federal: federal(),
			documentKinds: ['w2'],
			completedSections: { 'docs:income': true, 'stage:income': true },
			diagnostics: [{ severity: 'error', message: 'Check W-2 Box 14', ids: ['us.w2.0.box14'] }]
		});
		expect(docBlocked.documentStatuses.income).toBe('attention');
		expect(docBlocked.stages.income).toBe('attention');
	});

	it('reports state section progress keyed by interview section id', () => {
		expect(stateInterviewSectionId('CA')).toBe('california');
		expect(stateInterviewSectionId('il')).toBe('il');
		const result = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				california: page('california', [
					q('ca.residency.status', { kind: 'choice', value: 'full_year_resident', required: true }),
					q('ca.health_coverage.full_year', { kind: 'bool' })
				])
			}
		});
		expect(result.states.california).toBe('done');
	});

	it('keeps states in progress until residency and unanswered upcoming required diagnostics are satisfied', () => {
		const caQuestions = (overrides: Record<string, Question['value']>) => [
			q('ca.residency.status', {
				kind: 'choice',
				value: overrides['ca.residency.status'] ?? null
			}),
			q('ca.filing_status', {
				kind: 'choice',
				value: overrides['ca.filing_status'] ?? null
			}),
			q('ca.health_coverage.full_year', {
				kind: 'bool',
				value: overrides['ca.health_coverage.full_year'] ?? null
			})
		];

		// Answering only health coverage (e.g. from Step 5) leaves CA in progress even without required: true
		const healthOnly = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				california: page('california', caQuestions({ 'ca.health_coverage.full_year': true }))
			},
			diagnostics: [
				{
					severity: 'error',
					message: 'Select a valid California filing status',
					ids: ['ca.filing_status']
				}
			]
		});
		expect(healthOnly.states.california).toBe('started');

		// Answering residency while health coverage is still blank with its upcoming diagnostic stays in progress
		const residencyOnly = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				california: page('california', caQuestions({ 'ca.residency.status': 'resident' }))
			},
			diagnostics: [
				{
					severity: 'unsupported',
					message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
					ids: ['ca.health_coverage.full_year']
				}
			]
		});
		expect(residencyOnly.states.california).toBe('started');

		// Explicitly answering health coverage = false with the FTB 3853 diagnostic flags attention
		const healthFalse = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				california: page(
					'california',
					caQuestions({
						'ca.residency.status': 'resident',
						'ca.health_coverage.full_year': false
					})
				)
			},
			diagnostics: [
				{
					severity: 'unsupported',
					message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
					ids: ['ca.health_coverage.full_year']
				}
			]
		});
		expect(healthFalse.states.california).toBe('attention');

		// Answering residency + health coverage with no blocking diagnostics marks done
		const caDone = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				california: page(
					'california',
					caQuestions({
						'ca.residency.status': 'resident',
						'ca.health_coverage.full_year': true
					})
				)
			}
		});
		expect(caDone.states.california).toBe('done');

		// Non-CA states also remain in progress until residency is answered
		const nonCaPartial = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				dc: page('dc', [
					q('dc.residency', { kind: 'choice', value: null }),
					q('dc.has_full_year_health_coverage', { kind: 'bool', value: true })
				]),
				new_york: page('new_york', [
					q('ny.residency', { kind: 'choice', value: null }),
					q('ny.county', { kind: 'text', value: 'New York' })
				])
			}
		});
		expect(nonCaPartial.states.dc).toBe('started');
		expect(nonCaPartial.states.new_york).toBe('started');

		const nonCaDone = computeReturnProgress({
			...base,
			federal: federal(),
			statePages: {
				dc: page('dc', [
					q('dc.residency', { kind: 'choice', value: 'full_year_resident' }),
					q('dc.has_full_year_health_coverage', { kind: 'bool', value: true })
				]),
				new_york: page('new_york', [
					q('ny.residency', { kind: 'choice', value: 'full_year_resident' }),
					q('ny.county', { kind: 'text', value: 'New York' })
				])
			}
		});
		expect(nonCaDone.states.dc).toBe('done');
		expect(nonCaDone.states.new_york).toBe('done');
	});

	it('maps document and interview diagnostic IDs to exact documents, fields, and location labels', () => {
		expect(parseDocumentFactId('us.w2.1.box14')).toEqual({ kind: 'w2', index: 1, field: 'box14' });
		expect(parseDocumentFactId('id.w2.0.employer.ein')).toEqual({
			kind: 'w2',
			index: 0,
			field: 'employer.ein'
		});
		expect(documentBoxKeyFromField('w2', 'box14.0.amount')).toBe('box-14');
		expect(documentBoxKeyFromField('w2', 'box14a.amount')).toBe('box-14');
		expect(documentBoxKeyFromField('w2', 'box14b_treasury_tipped_occupation_code')).toBeNull();
		expect(documentBoxKeyFromField('1099-r', 'box7')).toBe('box-7');

		const docs: TaxDocument[] = [
			{ id: 'doc_1', kind: 'w2', owner: 'taxpayer', title: 'W-2: Clean Co', data: {} },
			{ id: 'doc_2', kind: 'w2', owner: 'taxpayer', title: 'W-2: Box14 Co', data: {} }
		];
		const box14Diag: Diagnostic = {
			severity: 'unsupported',
			message: 'us.w2.1.box14 requires a form or situation not implemented in the TY2025 federal core',
			ids: ['us.w2.1.box14']
		};
		expect(diagnosticsForDocument(docs[0], docs, [box14Diag])).toEqual([]);
		expect(diagnosticsForDocument(docs[1], docs, [box14Diag])).toEqual([
			{
				diagnostic: box14Diag,
				field: 'box14',
				fieldLabel: 'Box 14 (Other)',
				boxKey: 'box-14'
			}
		]);
		expect(stageDocumentIssues('income', docs, [box14Diag])).toHaveLength(1);
		expect(describeDiagnosticLocation(box14Diag, docs, [])).toBe(
			'Tax Documents · W-2: Box14 Co · Box 14 (Other)'
		);

		const divDocs: TaxDocument[] = [
			{ id: 'div_1', kind: '1099-div', owner: 'taxpayer', title: '1099-DIV: Brokerage', data: {} },
			{ id: 'int_1', kind: '1099-int', owner: 'taxpayer', title: '1099-INT: Bank', data: {} }
		];
		const divForeignTaxDiag: Diagnostic = {
			severity: 'unsupported',
			message:
				'Confirm statement creditability, holding period, country eligibility, and all disallowances; enter refundable excess and related-payment withholding explicitly',
			ids: [
				'us.1099-div.0.foreign_tax.is_eligible',
				'us.1099-div.0.foreign_tax.refundable_excess',
				'us.1099-div.0.foreign_tax.related_payment_tax'
			]
		};
		expect(diagnosticsForDocument(divDocs[0], divDocs, [divForeignTaxDiag])).toEqual([
			{
				diagnostic: divForeignTaxDiag,
				field: 'foreign_tax.is_eligible',
				fieldLabel: 'Foreign Tax Creditability',
				boxKey: 'foreign-tax'
			}
		]);
		expect(describeDiagnosticLocation(divForeignTaxDiag, divDocs, [])).toBe(
			'Tax Documents · 1099-DIV: Brokerage · Foreign Tax Creditability'
		);
		expect(documentBoxKeyFromField('1099-int', 'foreign_tax.refundable_excess')).toBe('foreign-tax');
	});

	it('routes CA Schedule P diagnostics to California and humanizes HSA excess and 1099-B missing-basis messages', () => {
		const schPDiag: Diagnostic = {
			severity: 'unsupported',
			message:
				'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
			ids: ['us.sch1.l3'],
			citation: 'ftb.f540.2025'
		};
		expect(describeDiagnosticLocation(schPDiag, [], [])).toBe(
			'California Return · Adjustments & AMT'
		);

		expect(
			sanitizeDiagnosticMessage('Year-end account value required for excess contribution excise')
		).toContain('Form 5498-SA Box 5');
		expect(
			sanitizeDiagnosticMessage(
				'us.hsa.taxpayer.is_eligibility_confirmed requires a form or situation not yet implemented'
			)
		).toBe(
			'Confirm HSA HDHP eligibility in Step 5 · Health Coverage (no disqualifying non-HDHP coverage or Medicare)'
		);

		const bDocs: TaxDocument[] = [
			{
				id: 'b_1',
				kind: '1099-b',
				owner: 'taxpayer',
				title: '1099-B: Fidelity RSU',
				data: { box1d_proceeds: '5000.00', box5_noncovered: 'true' }
			}
		];
		const basisDiag: Diagnostic = {
			severity: 'error',
			message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
			ids: ['us.capital.l1']
		};
		expect(sanitizeDiagnosticMessage(basisDiag.message, bDocs)).toContain('1099-B: Fidelity RSU');
		expect(describeDiagnosticLocation(basisDiag, bDocs, [])).toBe(
			'Tax Documents · 1099-B: Fidelity RSU · Cost basis'
		);
	});

	it('treats skipped topics as started activity without prematurely marking stages done', () => {
		const fed = federal([
			q('us.edu.student.0.qualified_expenses', { stage: 'deductions', topic: 'education', kind: 'money' })
		]);
		const caPage = page('california', [
			q('ca.residency.status', { kind: 'choice', required: true }),
			q('ca.credits.renter', { stage: 'state', topic: 'state_credits', kind: 'bool' })
		]);

		const untouched = computeReturnProgress({
			...base,
			federal: fed,
			statePages: { california: caPage }
		});
		expect(untouched.stages.deductions).toBe('todo');
		expect(untouched.states.california).toBe('todo');

		const skipped = computeReturnProgress({
			...base,
			federal: fed,
			statePages: { california: caPage },
			skippedTopics: {
				'federal:education': true,
				'california:state_credits': true
			}
		});
		expect(skipped.stages.deductions).toBe('started');
		expect(skipped.states.california).toBe('started');

		const completed = computeReturnProgress({
			...base,
			federal: fed,
			statePages: { california: caPage },
			skippedTopics: { 'federal:education': true },
			completedSections: { 'stage:deductions': true }
		});
		expect(completed.stages.deductions).toBe('done');
		expect(completed.states.california).toBe('todo');
	});

	it('enforces the general actionable-attention invariant across all sidebar nodes and topics', () => {
		const RAW_FACT_RE = /\bus\.(?:hsa|ira|w2|1099-[a-z]+|1098|scha|schc|f\d+)\.[a-z0-9_.]+\b/i;

		function assertItemsActionable(items: AttentionItem[], context: string) {
			expect(items.length, `${context} must explain why it shows attention`).toBeGreaterThan(0);
			for (const item of items) {
				expect(item.message.trim().length, `${context} message non-empty`).toBeGreaterThan(0);
				expect(
					RAW_FACT_RE.test(item.message),
					`${context} message leaked raw fact id: ${item.message}`
				).toBe(false);
				expect(item.location.trim().length, `${context} location non-empty`).toBeGreaterThan(0);
				expect(item.actionLabel.trim().length, `${context} actionLabel non-empty`).toBeGreaterThan(0);
			}
		}

		function assertAttentionActionabilityInvariant(input: ProgressInput, label: string) {
			const result = computeReturnProgress(input);
			const docs = input.documents ?? [];
			const fed = input.federal;

			for (const cat of ['income', 'deductions'] as const) {
				if (result.documentStatuses[cat] === 'attention') {
					assertItemsActionable(
						documentSectionAttentionItems(cat, docs, input.diagnostics),
						`${label} docs:${cat}`
					);
				}
			}

			if (fed) {
				if (result.stages.personal === 'attention') {
					assertItemsActionable(
						personalStageAttentionItems({
							federal: fed,
							statePages: input.statePages,
							diagnostics: input.diagnostics,
							docs
						}),
						`${label} stage:personal`
					);
				}
				for (const step of PERSONAL_STEPS) {
					if (result.personalSteps[step.index] === 'attention') {
						assertItemsActionable(
							personalStepAttentionItems({
								stepIndex: step.index,
								federal: fed,
								statePages: input.statePages,
								diagnostics: input.diagnostics,
								docs
							}),
							`${label} personalStep:${step.index}`
						);
					}
				}
				for (const stage of ['income', 'deductions', 'other'] as const) {
					const buckets = topicsForStage(stage, fed.questions, fed.groups, input.taxYear);
					if (result.stages[stage] === 'attention') {
						assertItemsActionable(
							stageAttentionItems({
								stage,
								page: fed,
								buckets,
								diagnostics: input.diagnostics,
								docs,
								docCount:
									stage === 'income'
										? result.documents.income
										: stage === 'deductions'
											? result.documents.deductions
											: 0
							}),
							`${label} stage:${stage}`
						);
					}
					for (const bucket of buckets) {
						const issues = topicBlockingDiagnostics({
							bucket,
							allPageQuestions: fed.questions,
							diagnostics: input.diagnostics,
							docs,
							section: 'federal',
							stage
						});
						if (issues.length > 0) {
							expect(
								canSkipTopic(bucket.hasActivity, issues),
								`${label} topic:${bucket.meta.id} with blocking issue must never be skippable`
							).toBe(false);
						}
					}
				}
			}

			for (const [section, statePage] of Object.entries(input.statePages)) {
				const stateBuckets = topicsForStage('state', statePage.questions, statePage.groups, input.taxYear);
				if (result.states[section] === 'attention') {
					assertItemsActionable(
						stageAttentionItems({
							stage: 'state',
							page: statePage,
							buckets: stateBuckets,
							diagnostics: input.diagnostics,
							docs
						}),
						`${label} state:${section}`
					);
				}
				for (const bucket of stateBuckets) {
					const issues = topicBlockingDiagnostics({
						bucket,
						allPageQuestions: statePage.questions,
						diagnostics: input.diagnostics,
						docs,
						section,
						stage: 'state'
					});
					if (issues.length > 0) {
						expect(
							canSkipTopic(bucket.hasActivity, issues),
							`${label} state:${section} topic:${bucket.meta.id} with blocking issue must never be skippable`
						).toBe(false);
					}
				}
			}

			return result;
		}

		// 1. Blank return with only upcoming required diagnostics stays clean (never attention)
		const blankRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: federal(),
				statePages: {
					california: page('california', [
						q('ca.residency.status', { kind: 'choice' }),
						q('ca.filing_status', { kind: 'choice' }),
						q('ca.health_coverage.full_year', { kind: 'bool' })
					])
				},
				diagnostics: [
					{ severity: 'error', message: 'Select a valid filing status', ids: ['us.filing_status'] },
					{ severity: 'error', message: 'Select a valid California filing status', ids: ['ca.filing_status'] }
				]
			},
			'blank-upcoming'
		);
		expect(blankRes.stages.personal).toBe('todo');
		expect(blankRes.states.california).toBe('todo');

		// 2. Advanced-only HSA excess diagnostic (us.hsa.taxpayer.year_end_value) on an untouched / skipped topic
		const hsaFed = federal([
			q('us.hsa.taxpayer.contributions', { stage: 'deductions', topic: 'hsa', kind: 'money' }),
			q('us.hsa.taxpayer.year_end_value', {
				stage: 'deductions',
				topic: 'hsa',
				kind: 'money',
				advanced: true
			}),
			q('us.edu.student.0.qualified_expenses', {
				stage: 'deductions',
				topic: 'education',
				kind: 'money'
			})
		]);
		const hsaRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: hsaFed,
				skippedTopics: { 'federal:hsa': true },
				diagnostics: [
					{
						severity: 'unsupported',
						message: 'Year-end account value required for excess contribution excise',
						ids: ['us.hsa.taxpayer.year_end_value']
					}
				]
			},
			'hsa-advanced-error'
		);
		expect(hsaRes.stages.deductions).toBe('attention');
		const hsaBucket = topicsForStage('deductions', hsaFed.questions, hsaFed.groups, 2025).find(
			(b) => b.meta.id === 'hsa'
		)!;
		const hsaDiags = topicBlockingDiagnostics({
			bucket: hsaBucket,
			allPageQuestions: hsaFed.questions,
			diagnostics: [
				{
					severity: 'unsupported',
					message: 'Year-end account value required for excess contribution excise',
					ids: ['us.hsa.taxpayer.year_end_value']
				}
			],
			section: 'federal',
			stage: 'deductions'
		});
		expect(hsaDiags).toHaveLength(1);
		expect(canSkipTopic(false, hsaDiags)).toBe(false);

		// 3. Foreign Tax Credit diagnostic on `other` stage (even when untouched)
		const ftcFed = federal([
			q('us.foreign_tax.election', { stage: 'other', topic: 'foreign_tax', kind: 'bool' })
		]);
		const ftcRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: ftcFed,
				diagnostics: [
					{
						severity: 'unsupported',
						message: 'The no-Form-1116 election requires an affirmative answer to every eligibility question',
						ids: ['us.foreign_tax.election']
					}
				]
			},
			'ftc-other'
		);
		expect(ftcRes.stages.other).toBe('attention');

		// 4. Capital-sale missing basis ("0.1 ETH") and 1099-B missing basis
		const cryptoDoc: TaxDocument = {
			id: 'cap_1',
			kind: 'capital-sale',
			owner: 'taxpayer',
			title: '0.1 ETH',
			data: { description: '0.1 ETH', proceeds: '500.00' }
		};
		const invFed = federal([
			q('us.capital.l1', { stage: 'income', topic: 'investments', kind: 'money' })
		]);
		const cryptoRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: invFed,
				documentKinds: ['capital-sale'],
				documents: [cryptoDoc],
				diagnostics: [
					{
						severity: 'unsupported',
						message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
						ids: ['us.capital.l1']
					}
				]
			},
			'crypto-missing-basis'
		);
		expect(cryptoRes.stages.income).toBe('attention');
		const invItems = stageAttentionItems({
			stage: 'income',
			page: invFed,
			buckets: topicsForStage('income', invFed.questions, invFed.groups, 2025),
			diagnostics: [
				{
					severity: 'unsupported',
					message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
					ids: ['us.capital.l1']
				}
			],
			docs: [cryptoDoc],
			docCount: 1
		});
		expect(invItems[0].message).toContain('0.1 ETH');

		const bDoc: TaxDocument = {
			id: 'b_1',
			kind: '1099-b',
			owner: 'taxpayer',
			title: '1099-B: Fidelity RSU',
			data: { box1d_proceeds: '5000.00', box5_noncovered: 'true' }
		};
		const bRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: invFed,
				documentKinds: ['1099-b'],
				documents: [bDoc],
				diagnostics: [
					{
						severity: 'error',
						message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
						ids: ['us.capital.l1']
					}
				]
			},
			'1099b-missing-basis'
		);
		expect(bRes.documentStatuses.income).toBe('attention');
		expect(bRes.stages.income).toBe('attention');
		expect(diagnosticsForDocument(bDoc, [bDoc], [
			{
				severity: 'error',
				message: 'Missing proceeds or substantiated basis; absent basis is never zero basis',
				ids: ['us.capital.l1']
			}
		])).toHaveLength(1);

		// Multiple capital sales missing basis are all surfaced by findCapitalDocsMissingBasis.
		const cryptoDoc2: TaxDocument = {
			id: 'cap_2',
			kind: 'capital-sale',
			owner: 'taxpayer',
			title: '0.5 SOL',
			data: { description: '0.5 SOL', basis: '100.00' }
		};
		const multiMatches = findCapitalDocsMissingBasis([cryptoDoc, cryptoDoc2]);
		expect(multiMatches).toHaveLength(2);
		expect(multiMatches[0].missingBasis).toBe(true);
		expect(multiMatches[0].missingProceeds).toBe(false);
		expect(multiMatches[1].missingProceeds).toBe(true);
		expect(multiMatches[1].missingBasis).toBe(false);
		expect(capitalSaleMissingFields(cryptoDoc.data).reasons).toEqual([
			'Missing cost basis (required)',
			'Records not yet verified'
		]);
		expect(
			capitalSaleMissingFields({
				proceeds: '500.00',
				basis: '300.00',
				records_complete: 'true',
				wash_sale_reviewed: 'true'
			}).reasons
		).toEqual([]);

		// 5. CA Schedule P diagnostic & CA health coverage = false
		const caPage = page('california', [
			q('ca.residency.status', { kind: 'choice', value: 'full_year_resident' }),
			q('ca.health_coverage.full_year', { kind: 'bool', value: false }),
			q('ca.schp.l1', { stage: 'state', topic: 'state_adjustments', kind: 'money' })
		]);
		const caRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: federal(),
				statePages: { california: caPage },
				diagnostics: [
					{
						severity: 'unsupported',
						message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
						ids: ['us.sch1.l3'],
						citation: 'ftb.f540.2025'
					},
					{
						severity: 'unsupported',
						message: 'Confirm full-year household health coverage or complete unsupported FTB 3853',
						ids: ['ca.health_coverage.full_year']
					}
				]
			},
			'ca-schp-and-health'
		);
		expect(caRes.states.california).toBe('attention');
		expect(caRes.personalSteps[HEALTH_PERSONAL_STEP_INDEX]).toBe('attention');
		expect(caRes.stages.income).not.toBe('attention');
		const seBucket = topicsForStage('income', [], [], 2025).find((b) => b.meta.id === 'self_employment');
		if (seBucket) {
			expect(
				topicBlockingDiagnostics({
					bucket: seBucket,
					allPageQuestions: [],
					diagnostics: [
						{
							severity: 'unsupported',
							message: 'Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet',
							ids: ['us.sch1.l3'],
							citation: 'FTB Schedule P (540) (2025) Sides 1-2, lines 1,14-26; ftb.ischp.2025, lines 21-22'
						}
					],
					section: 'federal',
					stage: 'income'
				})
			).toEqual([]);
		}

		// 6. Personal Step 1, Step 3, and Step 5 errors + unbucketed advanced fallback
		const personalRes = assertAttentionActionabilityInvariant(
			{
				...base,
				federal: withValues(
					federal([
						q('us.rare.override', { stage: 'deductions', kind: 'money', advanced: true })
					]),
					{
						'id.taxpayer.name.first': 'Alex',
						'us.taxpayer.dob': { date: '1990-01-01' }
					}
				),
				diagnostics: [
					{ severity: 'error', message: 'Check taxpayer date of birth', ids: ['us.taxpayer.dob'] },
					{ severity: 'error', message: 'Check dependent months', ids: ['us.person.0.months_lived_with_taxpayer'] },
					{ severity: 'unsupported', message: 'us.hsa.taxpayer.is_eligibility_confirmed requires a form', ids: ['us.hsa.taxpayer.is_eligibility_confirmed'] },
					{ severity: 'unsupported', message: 'Unsupported rare deduction override', ids: ['us.rare.override'] }
				]
			},
			'personal-steps-and-unbucketed-fallback'
		);
		expect(personalRes.personalSteps[0]).toBe('attention');
		expect(personalRes.personalSteps[2]).toBe('attention');
		expect(personalRes.personalSteps[HEALTH_PERSONAL_STEP_INDEX]).toBe('attention');
		expect(personalRes.stages.personal).toBe('attention');
		expect(personalRes.stages.deductions).toBe('attention');
	});

	it('maps multi-line 1099-B lot indices and flags missing basis on any lot line', () => {
		const multiDoc: TaxDocument = {
			id: 'b-multi',
			kind: '1099-b',
			title: 'Synthetic Multi Broker',
			data: {
				'lines.0.1d': '1000.00',
				'lines.0.1e': '800.00',
				'lines.0.12': 'true',
				'lines.1.1d': '2000.00',
				'lines.1.5': 'true',
				'lines.1.12': 'false'
			}
		};
		const secondDoc: TaxDocument = {
			id: 'b-second',
			kind: '1099-b',
			title: 'Second Broker',
			data: {
				box1d_proceeds: '500.00',
				box1e_basis: '400.00',
				box12_basis_reported: 'true'
			}
		};

		const idxMap = buildDocumentIndexMap([multiDoc, secondDoc]);
		expect(idxMap.get('b-multi')).toEqual({ kind: '1099-b', index: 0 });
		expect(idxMap.get('b-second')).toEqual({ kind: '1099-b', index: 2 });
		expect(resolveDocumentForDiagnosticIndex([multiDoc, secondDoc], '1099-b', 1)?.id).toBe('b-multi');
		expect(resolveDocumentForDiagnosticIndex([multiDoc, secondDoc], '1099-b', 2)?.id).toBe('b-second');

		const missing = findCapitalDocsMissingBasis([multiDoc, secondDoc]);
		expect(missing).toHaveLength(1);
		expect(missing[0].doc.id).toBe('b-multi');
		expect(missing[0].missingBasis).toBe(true);
	});
});
