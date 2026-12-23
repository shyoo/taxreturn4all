import type { Question } from './types';

export type GridSpan = 2 | 3 | 4 | 5 | 6 | 8 | 12;
export type TextInputSize = 'short' | 'code' | 'medium' | 'long';

/**
 * Classifies single-line text questions by expected data length so inputs stay
 * proportionally bounded (docs/UI_GUIDELINES.md Rule 1) and never stretch edge-to-edge.
 */
export function getTextInputSize(question: Question): TextInputSize {
	const fact = question.fact;
	if (
		fact.endsWith('.state') ||
		fact === 'id.address.state' ||
		fact.endsWith('.zip') ||
		fact === 'id.address.zip' ||
		fact.endsWith('.middle_initial')
	) {
		return 'short';
	}
	if (
		fact === 'ca.use_tax.local_rate' ||
		fact.endsWith('.business.code') ||
		fact.endsWith('.naics') ||
		fact.endsWith('.ssn') ||
		fact.endsWith('.tin') ||
		fact.endsWith('.ein') ||
		fact.endsWith('.date_acquired') ||
		fact.endsWith('.account_number') ||
		/\.code$/.test(fact)
	) {
		return 'code';
	}
	if (fact.endsWith('.street') || fact === 'id.address.street' || fact.endsWith('.address')) {
		return 'long';
	}
	return 'medium';
}

const NO_EXPLAIN_PREFIXES = ['id.taxpayer.', 'id.spouse.', 'id.address.', 'id.person.', 'id.edu.student.'];

const NO_EXPLAIN_SUFFIXES = [
	'.name',
	'.name.first',
	'.name.last',
	'.first_name',
	'.last_name',
	'.middle_initial',
	'.ssn',
	'.tin',
	'.ein',
	'.street',
	'.city',
	'.state',
	'.zip',
	'.phone',
	'.email'
];

/**
 * Basic identity and contact fields (first/last name, SSN, street, city, state, ZIP)
 * do not need an inline "Explain" trigger. Rule-driven facts (e.g. DOB age rules,
 * blindness, dependency, credits, deductions, income) still expose Explain via a pictogram.
 */
export function needsExplainButton(question: Question): boolean {
	if (!question.help?.trim()) return false;
	if (question.kind === 'text') {
		if (NO_EXPLAIN_PREFIXES.some((prefix) => question.fact.startsWith(prefix))) {
			return false;
		}
		if (NO_EXPLAIN_SUFFIXES.some((suffix) => question.fact.endsWith(suffix))) {
			return false;
		}
	}
	return true;
}

/**
 * Horizontal pill layout for concise single-select choices rather than full-width stacked cards.
 */
export function isCompactChoiceList(question: Question): boolean {
	if (question.kind !== 'choice') return false;
	const choices = question.choices ?? [];
	if (choices.length === 0 || choices.length > 4) return false;
	const maxLen = question.fact.includes('residency') ? 44 : 28;
	return choices.every((c) => c.label.length <= maxLen);
}

/**
 * Maps each question to a 12-column grid span so related inputs (e.g. first + last + SSN,
 * street + city + state + ZIP, or pairs of money/boolean questions) share rows cleanly.
 */
export function getQuestionGridSpan(question: Question): GridSpan {
	const fact = question.fact;

	if (question.kind === 'document') {
		return 12;
	}

	if (question.kind === 'text') {
		if (fact === 'ca.use_tax.local_rate') return 4;
		if (fact.endsWith('.state') || fact === 'id.address.state') return 2;
		if (fact.endsWith('.zip') || fact === 'id.address.zip') return 2;
		if (fact.endsWith('.city') || fact === 'id.address.city') return 3;
		if (fact.endsWith('.business.code') || fact.endsWith('.naics')) return 3;
		if (fact.endsWith('.street') || fact === 'id.address.street') return 5;
		if (fact.endsWith('.business.activity')) return 5;
		if (fact.endsWith('.business_name')) return 4;
		if (
			fact.includes('.name.first') ||
			fact.includes('.name.last') ||
			fact.endsWith('.first_name') ||
			fact.endsWith('.last_name') ||
			fact.endsWith('.ssn') ||
			fact.endsWith('.tin') ||
			fact.endsWith('.ein')
		) {
			return 4;
		}
		if (question.label.length <= 36) return 4;
		if (question.label.length <= 68) return 6;
		return 12;
	}

	if (question.kind === 'date') {
		return 6;
	}

	if (question.kind === 'count') {
		return 6;
	}

	if (question.kind === 'money') {
		return question.label.length <= 64 ? 4 : 6;
	}

	if (question.kind === 'bool') {
		if (/^us\.rental\.property\.\d+\.is_foreign$/.test(fact)) return 12;
		if (question.label.length <= 92) return 6;
		return 12;
	}

	if (question.kind === 'choice') {
		if (fact.endsWith('.owner') && fact.startsWith('us.schc.')) {
			return 12;
		}
		if (isCompactChoiceList(question) && (question.choices?.length ?? 0) <= 3 && question.label.length <= 52) {
			return 6;
		}
		return 12;
	}

	return 12;
}
