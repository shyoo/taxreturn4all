// @vitest-environment jsdom
import { cleanup, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { MockEngine } from '../engine/mock';
import { QBI_F8995A_ZERO_CONFIRMED_FACT } from '../engine/progress';
import { appState } from '../engine/state.svelte';
import type { InterviewPage } from '../engine/types';
import PersonalWizard from './PersonalWizard.svelte';
import TopicHub from './TopicHub.svelte';

describe('TopicHub & PersonalWizard actionable attention banners (Rule 5b)', () => {
	beforeEach(() => {
		appState.engine = new MockEngine();
		appState.isMock = false;
		appState.taxYear = 2025;
		appState.activeTopic = null;
		appState.activePersonalStep = 0;
		appState.walkthroughMode = 'pick';
		appState.enabledTopics = {};
		appState.skippedTopics = {};
		appState.diagnostics = [];
		appState.progressDocuments = [];
		appState.progressStatePages = {};
		appState.interviewDrafts = {};
		appState.focusFactId = null;
	});

	afterEach(() => {
		cleanup();
	});

	it('surfaces advanced HSA excess errors in the banner, flags the card, and hides Not needed even when previously skipped', () => {
		const page: InterviewPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 2 },
			groups: [],
			questions: [
				{
					fact: 'us.hsa.taxpayer.contributions',
					kind: 'money',
					label: 'Direct HSA contributions',
					value: null,
					required: false,
					stage: 'deductions',
					topic: 'hsa'
				},
				{
					fact: 'us.hsa.taxpayer.year_end_value',
					kind: 'money',
					label: 'Dec 31 HSA account value',
					value: null,
					required: false,
					advanced: true,
					stage: 'deductions',
					topic: 'hsa'
				},
				{
					fact: 'us.edu.student.0.qualified_expenses',
					kind: 'money',
					label: 'Qualified education expenses',
					value: null,
					required: false,
					stage: 'deductions',
					topic: 'education'
				}
			]
		};
		appState.progressFederalPage = page;
		appState.skippedTopics = { 'federal:hsa': true };
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'Year-end account value required for excess contribution excise',
				ids: ['us.hsa.taxpayer.year_end_value']
			}
		];

		render(TopicHub, {
			stage: 'deductions',
			page,
			loading: false,
			fieldsetDisabled: false,
			headerTitle: 'Deductions & Credits'
		});

		const banner = screen.getByTestId('section-attention-banner');
		expect(banner.textContent).toContain('Health Savings Accounts (HSA / Form 8889)');
		expect(banner.textContent).toContain('Form 5498-SA Box 5');
		expect(screen.getByRole('button', { name: 'Fix issue →' })).toBeTruthy();

		const hsaCard = screen
			.getByRole('heading', { name: 'Health Savings Accounts (HSA / Form 8889)' })
			.closest('.topic-card') as HTMLElement;
		expect(hsaCard.classList.contains('has-attention')).toBe(true);
		expect(hsaCard.classList.contains('skipped-topic')).toBe(false);
		expect(hsaCard.textContent).toContain('Needs attention');
		expect(hsaCard.textContent).toContain('Review →');
		expect(hsaCard.textContent).not.toContain('Not needed');

		const eduCard = screen
			.getByRole('heading', { name: 'Education Credits & Students (Form 8863)' })
			.closest('.topic-card') as HTMLElement;
		expect(eduCard.textContent).toContain('Not needed');
		const skipBtn = eduCard.querySelector('.btn-topic-skip') as HTMLButtonElement;
		expect(skipBtn).toBeTruthy();
		expect(skipBtn.classList.contains('btn-secondary')).toBe(true);
		expect(skipBtn.classList.contains('btn-ghost')).toBe(false);
	});

	it('shows Go to Step 5 → on PersonalWizard Step 1 when Step 5 Health Coverage needs attention', () => {
		const page: InterviewPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 1, total: 3 },
			groups: [],
			questions: [
				{
					fact: 'id.taxpayer.name.first',
					kind: 'text',
					label: 'First name',
					value: 'Alex',
					required: false,
					stage: 'personal',
					topic: 'about_you'
				},
				{
					fact: 'us.hsa.taxpayer.is_eligibility_confirmed',
					kind: 'bool',
					label: 'Confirm HSA eligibility',
					value: null,
					required: false,
					advanced: true,
					stage: 'personal',
					topic: 'health'
				}
			]
		};
		appState.progressFederalPage = page;
		appState.activePersonalStep = 0;
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'us.hsa.taxpayer.is_eligibility_confirmed requires a form or situation not yet implemented',
				ids: ['us.hsa.taxpayer.is_eligibility_confirmed']
			}
		];

		render(PersonalWizard, {
			page,
			loading: false,
			fieldsetDisabled: false,
			onCompleteStage: () => {}
		});

		const banner = screen.getByTestId('section-attention-banner');
		expect(banner.textContent).toContain('Step 5 · Health Coverage');
		expect(banner.textContent).toContain('Confirm HSA HDHP eligibility');
		expect(screen.getByRole('button', { name: 'Go to Step 5 →' })).toBeTruthy();
	});

	it('renders scope-limit guidance and Open Review & Audit → (never Fix issue →) on open topic detail banner', () => {
		const page: InterviewPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 1 },
			groups: [
				{
					group: 'us.schc',
					kind: 'us.schc',
					label: 'Businesses',
					help: '',
					citation: '',
					can_add: true,
					count: 1,
					max: 5,
					instances: [
						{
							index: 0,
							id: 'us.schc.0',
							title: 'Tutoring',
							groups: [],
							removable: true,
							blocked_by: [],
							questions: [
								{
									fact: 'us.schc.0.l0.business.activity',
									kind: 'text',
									label: 'Type of business',
									value: 'Tutoring',
									required: false,
									stage: 'income',
									topic: 'self_employment'
								}
							]
						}
					]
				}
			],
			questions: []
		};
		appState.progressFederalPage = page;
		appState.activeTopic = 'self_employment';
		appState.activeScreen = 'interview';
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'unsupported.qbi.form_8995a requires a form not yet implemented',
				ids: ['unsupported.qbi.form_8995a']
			}
		];

		render(TopicHub, {
			stage: 'income',
			page,
			loading: false,
			fieldsetDisabled: false
		});

		const banner = screen.getByTestId('topic-attention-banner');
		expect(banner.textContent).toContain('What to do:');
		expect(banner.textContent).not.toContain('Fix issue →');
		const reviewBtn = screen.getByRole('button', { name: 'Open Review & Audit →' });
		reviewBtn.click();
		expect(appState.activeScreen).toBe('review');
	});

	it('renders Form 8995-A $0 confirmation above Schedule C business list with Go to field ↓', () => {
		const page: InterviewPage = {
			section: 'federal',
			title: 'Federal',
			progress: { done: 0, total: 2 },
			groups: [
				{
					group: 'us.schc',
					kind: 'us.schc',
					label: 'Businesses',
					help: '',
					citation: '',
					can_add: true,
					count: 1,
					max: 5,
					instances: [
						{
							index: 0,
							id: 'us.schc.0',
							title: 'Tutoring',
							groups: [],
							removable: true,
							blocked_by: [],
							questions: [
								{
									fact: 'us.schc.0.l0.business.activity',
									kind: 'text',
									label: 'Type of business',
									value: 'Piano Private Tutoring',
									required: false,
									stage: 'income',
									topic: 'self_employment'
								}
							]
						}
					]
				}
			],
			questions: [
				{
					fact: QBI_F8995A_ZERO_CONFIRMED_FACT,
					kind: 'bool',
					label: 'Confirm $0 QBI deduction (Form 8995-A) — no W-2 employees or depreciable business property (UBIA)',
					value: null,
					required: false,
					stage: 'income',
					topic: 'self_employment',
					help: 'Answer Yes if no W-2 employees or UBIA.\nExample: Solo tutoring has $0 QBI deduction.'
				}
			]
		};
		appState.progressFederalPage = page;
		appState.activeTopic = 'self_employment';
		appState.diagnostics = [
			{
				severity: 'unsupported',
				message: 'Confirm $0 QBI deduction in Self-Employment & Freelance (Schedule C)',
				ids: [QBI_F8995A_ZERO_CONFIRMED_FACT, 'unsupported.qbi.form_8995a']
			}
		];

		const { container } = render(TopicHub, {
			stage: 'income',
			page,
			loading: false,
			fieldsetDisabled: false
		});

		const banner = screen.getByTestId('topic-attention-banner');
		expect(banner.textContent).toContain('Answer Yes below');
		expect(screen.getByRole('button', { name: 'Go to field ↓' })).toBeTruthy();

		const qbiEl = container.querySelector('.qbi-confirm-section');
		const listEl = container.querySelector('.repeat-group-card, [id^="group-"]');
		expect(qbiEl).toBeTruthy();
		expect(listEl).toBeTruthy();
		expect(qbiEl!.compareDocumentPosition(listEl!) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
	});
});
