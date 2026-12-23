import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appState } from '../../engine/state.svelte';
import type { Question } from '../../engine/types';
import RetirementContribTopic from './RetirementContribTopic.svelte';

function q(fact: string, overrides: Partial<Question> = {}): Question {
	return {
		fact,
		kind: 'money',
		label: fact,
		value: null,
		required: false,
		stage: 'deductions',
		topic: 'retirement_contrib',
		...overrides
	};
}

function makeMfjIraQuestions(): Question[] {
	return [
		q('us.ira.spouse.year_end_value', { label: "Spouse's Dec 31 Traditional IRA balance" }),
		q('us.ira.spouse.prior_basis', { label: "Spouse's prior-year Traditional IRA basis" }),
		q('us.ira.spouse.roth_contributions', { label: "Spouse's direct Roth IRA contributions" }),
		q('us.ira.spouse.roth_distributions', { label: "Spouse's nonqualified Roth IRA withdrawals" }),
		q('us.ira.spouse.contributions_in_2026', { label: "Spouse's 2026 contributions" }),
		q('us.ira_contributions.spouse', { label: "Spouse's Traditional IRA contributions" }),
		q('us.ira.taxpayer.year_end_value', { label: 'Your Dec 31 Traditional IRA balance' }),
		q('us.ira.taxpayer.prior_basis', { label: 'Your prior-year Traditional IRA basis' }),
		q('us.ira.taxpayer.roth_contributions', { label: 'Your direct Roth IRA contributions' }),
		q('us.ira.taxpayer.roth_distributions', { label: 'Your nonqualified Roth IRA withdrawals' }),
		q('us.ira.taxpayer.contributions_in_2026', { label: 'Your 2026 contributions' }),
		q('us.ira_contributions.taxpayer', { label: 'Your Traditional IRA contributions' })
	];
}

describe('RetirementContribTopic', () => {
	afterEach(() => {
		cleanup();
		vi.restoreAllMocks();
	});

	beforeEach(() => {
		appState.taxYear = 2025;
		appState.focusFactId = null;
		appState.progressDocuments = [];
		appState.progressFederalPage = null;
		vi.spyOn(appState.engine, 'explain').mockResolvedValue({
			id: 'mock',
			label: 'Mock',
			value: '0.00',
			formula: '',
			inputs: [],
			citations: []
		});
	});

	it('separates Taxpayer and Spouse into independent sections without mixed tabs, and keeps Form 8606 basis collapsed', async () => {
		const allQuestions = [
			q('us.filing_status', { kind: 'choice', value: 'mfj' }),
			q('id.taxpayer.name.first', { kind: 'text', value: 'Alex' }),
			q('id.spouse.name.first', { kind: 'text', value: 'Jordan' }),
			...makeMfjIraQuestions()
		];

		render(RetirementContribTopic, {
			questions: makeMfjIraQuestions(),
			allQuestions
		});

		// No confusing mixed tab bar — separate named sections for each person.
		expect(screen.queryAllByRole('tab')).toHaveLength(0);
		const tpSection = screen.getByTestId('ira-owner-section-taxpayer');
		const spSection = screen.getByTestId('ira-owner-section-spouse');
		expect(tpSection.textContent).toContain('1. Alex (You) — Direct IRA Contributions');
		expect(spSection.textContent).toContain('2. Jordan (Spouse) — Direct IRA Contributions');

		// Expanding taxpayer reveals only taxpayer's 2 direct contribution fields (not spouse's).
		await fireEvent.click(
			screen.getByRole('radio', { name: /Yes — enter Alex’s IRA contributions/i })
		);
		expect(tpSection.textContent).toContain('Your Traditional IRA contributions');
		expect(tpSection.textContent).toContain('Your direct Roth IRA contributions');
		expect(spSection.textContent).not.toContain("Spouse's Traditional IRA contributions");

		// Form 8606 basis/year-end, Jan-Apr timing, and Part III withdrawals are all collapsed by default.
		const details = tpSection.querySelectorAll('details.ira-optional-panel');
		expect(details.length).toBe(3);
		for (const el of details) {
			expect(el.hasAttribute('open')).toBe(false);
		}
		expect(details[0].textContent).toContain('usually entered on Form 1099-R');

		// Expanding spouse reveals only spouse's direct contribution fields.
		await fireEvent.click(
			screen.getByRole('radio', { name: /Yes — enter Jordan’s IRA contributions/i })
		);
		expect(spSection.textContent).toContain("Spouse's Traditional IRA contributions");
		expect(spSection.textContent).toContain("Spouse's direct Roth IRA contributions");

		// Step-by-step guide expands cleanly with concrete $7,000 example and Mega Backdoor Roth note.
		const guideBtn = screen.getByRole('button', {
			name: /Backdoor Roth IRA & Mega Backdoor Roth — Step-by-Step Guide/i
		});
		expect(guideBtn.getAttribute('aria-expanded')).toBe('false');
		await fireEvent.click(guideBtn);
		expect(guideBtn.getAttribute('aria-expanded')).toBe('true');
		expect(screen.getByText(/Example: \$7,000 contribution → Roth conversion/i)).toBeTruthy();
		expect(screen.getByText(/Mega Backdoor Roth \(Workplace 401\(k\)/i)).toBeTruthy();
	});

	it('lists linked Form 1099-R statements with direct Open 1099-R navigation and hides spouse section for single filers', async () => {
		const singleQuestions = makeMfjIraQuestions().filter((x) => !x.fact.includes('spouse'));
		appState.progressDocuments = [
			{
				id: 'r1',
				kind: '1099-r',
				owner: 'taxpayer',
				title: '1099-R: Fidelity',
				data: {
					box1_gross: '7000.00',
					box2a_taxable: '7000.00',
					box7_code: '2',
					box7_ira_sep_simple: 'true',
					is_conversion: 'true'
				}
			}
		];
		const openTargetSpy = vi.spyOn(appState, 'openDocumentTarget').mockImplementation(() => {});

		render(RetirementContribTopic, {
			questions: singleQuestions,
			allQuestions: [
				q('us.filing_status', { kind: 'choice', value: 'single' }),
				...singleQuestions
			]
		});

		expect(screen.queryByTestId('ira-owner-section-spouse')).toBeNull();
		expect(screen.getByText('Roth conversion')).toBeTruthy();
		expect(screen.getByText(/\$7,000\.00/)).toBeTruthy();

		// Linked 1099-R row jumps straight to Form 1099-R Form 8606 section.
		await fireEvent.click(screen.getByRole('button', { name: 'Open 1099-R →' }));
		expect(openTargetSpy).toHaveBeenCalledWith('1099-r', 0, 'f8606');
	});
});
