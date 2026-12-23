import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import QuestionRenderer from './QuestionRenderer.svelte';
import type { Question } from '../engine/types';

afterEach(cleanup);

function makeMonthsQuestion(value: number | null = null): Question {
	return {
		fact: 'us.person.0.months_lived_with_taxpayer',
		kind: 'count',
		label: 'How many months did they live with you in 2025?',
		value,
		required: false,
		min: 0,
		max: 12
	};
}

describe('QuestionRenderer bounded count & full-year months shortcut', () => {
	it('offers 1-click Full year (12 months) and validates 0–12 bounds in Part of year mode', async () => {
		const onchange = vi.fn();
		const { rerender } = render(QuestionRenderer, {
			props: { question: makeMonthsQuestion(null), onchange }
		});

		const fullYearBtn = screen.getByRole('radio', { name: 'Full year (12 months)' });
		const partYearBtn = screen.getByRole('radio', { name: 'Part of year' });
		expect(fullYearBtn.getAttribute('aria-checked')).toBe('false');
		expect(partYearBtn.getAttribute('aria-checked')).toBe('false');
		expect(screen.queryByRole('textbox', { name: 'Months lived with you (0 to 12)' })).toBeNull();

		await fireEvent.click(fullYearBtn);
		expect(onchange).toHaveBeenCalledWith('us.person.0.months_lived_with_taxpayer', 12);

		await rerender({ question: makeMonthsQuestion(12), onchange });
		expect(fullYearBtn.getAttribute('aria-checked')).toBe('true');

		await fireEvent.click(partYearBtn);
		const monthInput = await screen.findByRole('textbox', {
			name: 'Months lived with you (0 to 12)'
		});

		await fireEvent.input(monthInput, { target: { value: '13' } });
		await fireEvent.change(monthInput, { target: { value: '13' } });
		expect((await screen.findByRole('alert')).textContent).toContain('Enter a whole number from 0 to 12.');
		expect(onchange).toHaveBeenCalledTimes(1);

		await fireEvent.input(monthInput, { target: { value: '-1' } });
		await fireEvent.change(monthInput, { target: { value: '-1' } });
		expect((await screen.findByRole('alert')).textContent).toContain('Enter a whole number from 0 to 12.');
		expect(onchange).toHaveBeenCalledTimes(1);

		await fireEvent.input(monthInput, { target: { value: '8' } });
		await fireEvent.change(monthInput, { target: { value: '8' } });
		expect(screen.queryByRole('alert')).toBeNull();
		expect(onchange).toHaveBeenLastCalledWith('us.person.0.months_lived_with_taxpayer', 8);

		await rerender({ question: makeMonthsQuestion(11), onchange });
		const plusBtn = screen.getByRole('button', { name: 'Increase count' });
		await fireEvent.click(plusBtn);
		expect(onchange).toHaveBeenLastCalledWith('us.person.0.months_lived_with_taxpayer', 12);
	});

	it('validates arbitrary max bounds on general count questions', async () => {
		const onchange = vi.fn();
		const daysQuestion: Question = {
			fact: 'ca.f540nr.days_in_ca',
			kind: 'count',
			label: 'Days spent in California during 2025',
			value: 0,
			required: false,
			min: 0,
			max: 366
		};
		render(QuestionRenderer, { props: { question: daysQuestion, onchange } });

		const input = screen.getByRole('textbox', {
			name: 'Days spent in California during 2025'
		});
		await fireEvent.input(input, { target: { value: '367' } });
		await fireEvent.change(input, { target: { value: '367' } });
		expect((await screen.findByRole('alert')).textContent).toContain('Enter a whole number from 0 to 366.');
		expect(onchange).not.toHaveBeenCalled();

		await fireEvent.input(input, { target: { value: '180' } });
		await fireEvent.change(input, { target: { value: '180' } });
		expect(screen.queryByRole('alert')).toBeNull();
		expect(onchange).toHaveBeenCalledWith('ca.f540nr.days_in_ca', 180);
	});
});

describe('QuestionRenderer rental property controls & rich Example popovers', () => {
	it('renders U.S. vs foreign location radios for is_foreign', async () => {
		const onchange = vi.fn();
		const q: Question = {
			fact: 'us.rental.property.0.is_foreign',
			kind: 'bool',
			label: 'Where is this rental property located?',
			value: null,
			required: false
		};
		const { rerender } = render(QuestionRenderer, { props: { question: q, onchange } });

		const usBtn = screen.getByRole('radio', { name: 'In the U.S.' });
		const foreignBtn = screen.getByRole('radio', { name: 'Foreign country (outside the U.S.)' });
		expect(usBtn.getAttribute('aria-checked')).toBe('false');
		expect(foreignBtn.getAttribute('aria-checked')).toBe('false');

		await fireEvent.click(usBtn);
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.is_foreign', false);

		await fireEvent.click(foreignBtn);
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.is_foreign', true);

		await rerender({ question: { ...q, value: true }, onchange });
		expect(foreignBtn.getAttribute('aria-checked')).toBe('true');
		expect(usBtn.getAttribute('aria-checked')).toBe('false');
	});

	it('renders Full year (365 days) / Part of year without +/- steppers for fair_rental_days', async () => {
		const onchange = vi.fn();
		const q: Question = {
			fact: 'us.rental.property.0.fair_rental_days',
			kind: 'count',
			label: 'Fair rental days',
			value: null,
			required: false,
			min: 0,
			max: 366
		};
		const { rerender } = render(QuestionRenderer, { props: { question: q, onchange } });

		expect(screen.queryByRole('button', { name: 'Increase count' })).toBeNull();
		expect(screen.queryByRole('button', { name: 'Decrease count' })).toBeNull();

		const fullYearBtn = screen.getByRole('radio', { name: 'Full year (365 days)' });
		const partYearBtn = screen.getByRole('radio', { name: 'Part of year' });

		await fireEvent.click(fullYearBtn);
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.fair_rental_days', 365);

		await rerender({ question: { ...q, value: 365 }, onchange });
		expect(fullYearBtn.getAttribute('aria-checked')).toBe('true');

		await fireEvent.click(partYearBtn);
		const daysInput = await screen.findByRole('textbox', { name: 'Fair rental days (0 to 365)' });
		expect(screen.queryByRole('button', { name: 'Increase count' })).toBeNull();

		await fireEvent.input(daysInput, { target: { value: '366' } });
		await fireEvent.change(daysInput, { target: { value: '366' } });
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Enter a whole number from 0 to 365.'
		);
		expect(onchange).toHaveBeenCalledTimes(1);

		await fireEvent.input(daysInput, { target: { value: '180' } });
		await fireEvent.change(daysInput, { target: { value: '180' } });
		expect(screen.queryByRole('alert')).toBeNull();
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.fair_rental_days', 180);
	});

	it('renders None (0 days) / Some personal days without +/- steppers for personal_use_days', async () => {
		const onchange = vi.fn();
		const q: Question = {
			fact: 'us.rental.property.0.personal_use_days',
			kind: 'count',
			label: 'Personal use days',
			value: null,
			required: false,
			min: 0,
			max: 366
		};
		render(QuestionRenderer, { props: { question: q, onchange } });

		expect(screen.queryByRole('button', { name: 'Increase count' })).toBeNull();
		expect(screen.queryByRole('button', { name: 'Decrease count' })).toBeNull();

		const noneBtn = screen.getByRole('radio', { name: 'None (0 days)' });
		const customBtn = screen.getByRole('radio', { name: 'Some personal days' });

		await fireEvent.click(noneBtn);
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.personal_use_days', 0);

		await fireEvent.click(customBtn);
		const daysInput = await screen.findByRole('textbox', { name: 'Personal use days (0 to 365)' });
		await fireEvent.input(daysInput, { target: { value: '14' } });
		await fireEvent.change(daysInput, { target: { value: '14' } });
		expect(onchange).toHaveBeenLastCalledWith('us.rental.property.0.personal_use_days', 14);
	});

	it('renders direct 4-digit year input and month select for placed_in_service fields', async () => {
		const onchangeYear = vi.fn();
		render(QuestionRenderer, {
			props: {
				question: {
					fact: 'us.rental.property.0.placed_in_service_year',
					kind: 'count',
					label: 'Placed in service year',
					value: null,
					required: false
				},
				onchange: onchangeYear
			}
		});
		expect(screen.queryByRole('button', { name: 'Increase count' })).toBeNull();
		const yearInput = screen.getByRole('textbox', {
			name: 'Placed in service year'
		});
		await fireEvent.input(yearInput, { target: { value: '1800' } });
		await fireEvent.change(yearInput, { target: { value: '1800' } });
		expect((await screen.findByRole('alert')).textContent).toContain(
			'Enter a whole number from 1900 to 2025.'
		);
		expect(onchangeYear).not.toHaveBeenCalled();

		await fireEvent.input(yearInput, { target: { value: '2020' } });
		await fireEvent.change(yearInput, { target: { value: '2020' } });
		expect(onchangeYear).toHaveBeenLastCalledWith('us.rental.property.0.placed_in_service_year', 2020);

		cleanup();
		const onchangeMonth = vi.fn();
		render(QuestionRenderer, {
			props: {
				question: {
					fact: 'us.rental.property.0.placed_in_service_month',
					kind: 'count',
					label: 'Placed in service month (1-12)',
					value: null,
					required: false
				},
				onchange: onchangeMonth
			}
		});
		const monthSelect = screen.getByRole('combobox', {
			name: 'Placed in service month (1-12)'
		});
		await fireEvent.change(monthSelect, { target: { value: '5' } });
		expect(onchangeMonth).toHaveBeenLastCalledWith(
			'us.rental.property.0.placed_in_service_month',
			5
		);
	});

	it('formats plain-English help and Example block inside the (i) popover', async () => {
		render(QuestionRenderer, {
			props: {
				question: {
					fact: 'us.rental.property.0.l14',
					kind: 'money',
					label: 'Repairs (Line 14)',
					help: 'Routine fixes that keep the property working.\nExample: Fixing a leaky faucet ($220).',
					citation: 'irs.f1040se.2025',
					value: null,
					required: false
				}
			}
		});
		await fireEvent.click(screen.getByRole('button', { name: 'Explain' }));
		const region = await screen.findByRole('region', { name: 'Help text' });
		expect(region.querySelector('.help-summary')?.textContent).toBe(
			'Routine fixes that keep the property working.'
		);
		expect(region.querySelector('.help-example')?.textContent).toBe(
			'Example: Fixing a leaky faucet ($220).'
		);
	});
});
