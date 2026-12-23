import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { appState } from '../../engine/state.svelte';
import type { Question } from '../../engine/types';
import CaStateAdjustmentsTopic from './CaStateAdjustmentsTopic.svelte';

function makeQuestion(overrides: Partial<Question> & Pick<Question, 'fact' | 'label'>): Question {
	return {
		kind: 'money',
		help: 'Plain-English help.\nExample: Enter $100.00.',
		citation: 'ftb.schd.2025',
		required: false,
		advanced: false,
		choices: [],
		value: null,
		stage: 'state',
		topic: 'state_adjustments',
		order: 310,
		...overrides
	};
}

describe('CaStateAdjustmentsTopic', () => {
	const baseQuestions: Question[] = [
		makeQuestion({
			fact: 'ca.capital_loss.same_as_federal',
			kind: 'bool',
			label: 'Does your prior-year California capital loss carryover match your federal carryover?',
			order: 315
		}),
		makeQuestion({
			fact: 'ca.hsa.interest',
			label: 'Interest earned inside HSA',
			order: 310
		}),
		makeQuestion({
			fact: 'ca.hsa.dividends',
			label: 'Taxable dividends earned inside HSA',
			order: 310
		}),
		makeQuestion({
			fact: 'ca.hsa.capital_gain',
			label: 'Realized net capital gain or (loss) from HSA investment sales',
			order: 310
		})
	];

	afterEach(() => {
		cleanup();
	});

	beforeEach(() => {
		appState.taxYear = 2025;
		appState.deltaCounter = 0;
		appState.interviewDrafts = {};
		appState.focusFactId = null;
		appState.diagnostics = [];
		appState.engine = {
			...appState.engine,
			explain: vi.fn(async ({ id }: { id: string }) => {
				if (id === 'us.schd.ws.carryover.l13') {
					return { id, label: id, value: '8000.00', formula: '', citations: [], inputs: [] };
				}
				return { id, label: id, value: '0.00', formula: '', citations: [], inputs: [] };
			})
		};
		appState.setFacts = vi.fn(async (entries: [string, unknown][]) => {
			const next = { ...appState.interviewDrafts };
			for (const [k, v] of entries) {
				next[k] = v as never;
			}
			appState.interviewDrafts = next;
			return true;
		}) as unknown as typeof appState.setFacts;
	});

	it('shows live federal carryover context, source-first guide, and red attention state', async () => {
		appState.diagnostics = [
			{
				severity: 'unsupported',
				ids: ['ca.capital_loss.same_as_federal'],
				message:
					'Confirm whether incoming 2024 -> 2025 California capital loss carryover equals federal carryover'
			}
		];

		const { container } = render(CaStateAdjustmentsTopic, {
			questions: baseQuestions,
			allQuestions: baseQuestions
		});

		await waitFor(() => {
			expect(screen.getByText('$8,000.00')).toBeTruthy();
		});
		expect(screen.getByText(/Where to check before answering/i)).toBeTruthy();
		expect(screen.getByText(/2024 California return/i)).toBeTruthy();
		expect(container.querySelector('.caploss-gate-wrap.t4a-field-attention')).toBeTruthy();
		expect(screen.getByRole('alert')).toBeTruthy();
		expect(screen.getByText(/W-2 Box 12 Code W/i)).toBeTruthy();

		const yesRadio = screen.getByRole('radio', { name: /Yes — same as Federal/i });
		await fireEvent.click(yesRadio);
		expect(appState.setFacts).toHaveBeenCalledWith(
			expect.arrayContaining([
				['ca.capital_loss.same_as_federal', true],
				['ca.capital_loss.prior.direct_carryover', null]
			])
		);
	});

	it('shows 2-mode tabs with exact 2024 CA return lines and direct worksheet guidance on No', async () => {
		const questionsWithNo: Question[] = baseQuestions.map((q) =>
			q.fact === 'ca.capital_loss.same_as_federal' ? { ...q, value: false } : q
		);

		render(CaStateAdjustmentsTopic, {
			questions: questionsWithNo,
			allQuestions: questionsWithNo
		});

		await waitFor(() => {
			expect(screen.getByRole('tab', { name: /Copy from 2024 California return/i })).toBeTruthy();
		});
		expect(screen.getByLabelText(/2024 California Form 540, Side 2, Line 17/i)).toBeTruthy();
		expect(screen.getByLabelText(/2024 California Form 540, Side 2, Line 18/i)).toBeTruthy();
		expect(screen.getByLabelText(/2024 CA Schedule D \(540\), Side 2, Line 8/i)).toBeTruthy();
		expect(screen.getByLabelText(/2024 CA Schedule D \(540\), Side 2, Line 11/i)).toBeTruthy();

		await fireEvent.click(
			screen.getByRole('tab', { name: /I already have my 2024 Carryover Worksheet total/i })
		);
		expect(screen.getAllByText(/Line 8/i).length).toBeGreaterThanOrEqual(1);
		expect(screen.getAllByText(/\$8,000\.00/).length).toBeGreaterThanOrEqual(1);
		expect(screen.getByText(/not -\$3,000/i)).toBeTruthy();
		expect(
			screen.getByLabelText(/2024 California Carryover Worksheet total \(Line 8\)/i)
		).toBeTruthy();
	});

	it('uses Side 4 for prior-year Schedule D (540) on TY2026 returns', async () => {
		appState.taxYear = 2026;
		const questionsWithNo: Question[] = baseQuestions.map((q) =>
			q.fact === 'ca.capital_loss.same_as_federal' ? { ...q, value: false } : q
		);

		render(CaStateAdjustmentsTopic, {
			questions: questionsWithNo,
			allQuestions: questionsWithNo
		});

		await waitFor(() => {
			expect(screen.getByRole('tab', { name: /Copy from 2025 California return/i })).toBeTruthy();
		});
		expect(screen.getByLabelText(/2025 California Form 540, Side 2, Line 17/i)).toBeTruthy();
		expect(screen.getByLabelText(/2025 California Form 540, Side 2, Line 18/i)).toBeTruthy();
		expect(screen.getByLabelText(/2025 CA Schedule D \(540\), Side 4, Line 8/i)).toBeTruthy();
		expect(screen.getByLabelText(/2025 CA Schedule D \(540\), Side 4, Line 11/i)).toBeTruthy();
	});

	it('gates HSA realized capital gain/loss behind Yes/No and clears when No is chosen', async () => {
		render(CaStateAdjustmentsTopic, {
			questions: baseQuestions,
			allQuestions: baseQuestions
		});

		expect(
			screen.getByText(/Did you sell or exchange any investments inside your HSA in 2025\?/i)
		).toBeTruthy();
		expect(
			screen.queryByLabelText(/Realized net capital gain or \(loss\) from HSA investment sales/i, {
				selector: 'input'
			})
		).toBeNull();

		await fireEvent.click(
			screen.getByRole('radio', { name: /Yes — I sold investments and realized a gain or loss/i })
		);
		expect(
			screen.getByLabelText(/Realized net capital gain or \(loss\) from HSA investment sales/i, {
				selector: 'input'
			})
		).toBeTruthy();
		expect(screen.getByText(/not unrealized market growth/i)).toBeTruthy();

		await fireEvent.click(
			screen.getByRole('radio', { name: /No — I only held investments or kept cash/i })
		);
		expect(
			screen.queryByLabelText(/Realized net capital gain or \(loss\) from HSA investment sales/i, {
				selector: 'input'
			})
		).toBeNull();
		expect(appState.setFacts).toHaveBeenCalledWith([['ca.hsa.capital_gain', null]]);
	});

	it('auto-expands HSA realized gain/loss input when a nonzero value already exists', async () => {
		const questionsWithGain: Question[] = baseQuestions.map((q) =>
			q.fact === 'ca.hsa.capital_gain' ? { ...q, value: '250.00' } : q
		);

		render(CaStateAdjustmentsTopic, {
			questions: questionsWithGain,
			allQuestions: questionsWithGain
		});

		await waitFor(() => {
			expect(
				screen.getByLabelText(/Realized net capital gain or \(loss\) from HSA investment sales/i, {
					selector: 'input'
				})
			).toBeTruthy();
		});
	});
});
