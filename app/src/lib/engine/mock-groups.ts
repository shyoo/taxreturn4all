import type { FactValue, Question, QuestionKind, RepeatGroup } from './types';
import { moneyToCents } from '../util/money';

// Representative interview data for browser preview. Desktop questions, conditions,
// evidence and diagnostics always come from the Rust registry; no tax is computed here.
export class MockGroups {
	counts: Record<string, number> = {};
	constructor(private facts: Map<string, FactValue>) {}

	private definition(group: string) {
		if (group === 'us.edu.student') return { label: 'Student', max: 5, citation: 'i8863 (2025) p.6, Specific Instructions', help: "Removing a student deletes their expenses, evidence, identity and schools." };
		if (group === 'us.schc') return { label: 'Business', max: 5, citation: 'i1040sc (2025) p.3, Line A', help: 'Add each sole-proprietor business. Reassign selecting documents before removal.' };
		if (group === 'us.rental.property') return { label: 'Rental property', max: 3, citation: 'i1040se (2025) pp.3-4, Part I Lines 1a-22; FTB 3801 / FTB 3885A (2025)', help: 'Add each residential rental property reported on Schedule E Part I. Removing a property deletes its federal and California rental answers.' };
		const vehicle = /^us\.schc\.(\d+)\.vehicle$/.exec(group);
		if (vehicle && Number(vehicle[1]) < (this.counts['us.schc'] ?? 0)) return { label: 'Vehicle', max: 1, citation: 'i1040sc (2025) p.7, Line 9', help: 'Only one vehicle per business is supported; additional vehicle statements are unsupported.' };
		throw new Error(`Unknown or inactive group: ${group}`);
	}

	validateFact(id: string) {
		const rental = /^(us\.rental\.property|ca\.rental\.property|ca\.ftb3885a)\.(\d+)\./.exec(id);
		if (rental) {
			const index = Number(rental[2]);
			const { max } = this.definition('us.rental.property');
			if (index < max) {
				this.counts['us.rental.property'] = Math.max(this.counts['us.rental.property'] ?? 0, index + 1);
			}
			return;
		}
		const match = /^(us\.schc\.(\d+)\.vehicle|us\.edu\.student|id\.edu\.student|us\.schc|us\.f7206)\.(\d+)\./.exec(id);
		if (!match) return;
		const group = match[1].replace('id.edu', 'us.edu').replace('us.f7206', 'us.schc');
		this.definition(group);
		if (Number(match[3]) >= (this.counts[group] ?? 0)) throw new Error(`Add ${group} before entering this answer`);
	}

	add(group: string) {
		const { max } = this.definition(group);
		const index = this.counts[group] ?? 0;
		if (index >= max) throw new Error(`Supported limit reached (${max})`);
		this.counts[group] = index + 1;
		return index;
	}

	remove(group: string, index: number) {
		this.definition(group);
		const count = this.counts[group] ?? 0;
		if (!Number.isInteger(index) || index < 0 || index >= count) throw new Error('Entry does not exist');
		if (this.blockedBy(group, index).length) throw new Error('Reassign or remove selecting documents first');
		const prefixes = group === 'us.edu.student' ? ['us.edu.student', 'id.edu.student']
			: group === 'us.schc' ? ['us.schc', 'us.f7206']
			: group === 'us.rental.property' ? ['us.rental.property', 'ca.rental.property', 'ca.ftb3885a']
			: [group];
		const remap = (id: string): string | null => {
			for (const prefix of prefixes) {
				if (!id.startsWith(`${prefix}.`)) continue;
				const rest = id.slice(prefix.length + 1);
				const dot = rest.indexOf('.');
				if (dot < 0) continue;
				const n = Number(rest.slice(0, dot));
				if (n === index) return null;
				if (n > index) return `${prefix}.${n - 1}${rest.slice(dot)}`;
			}
			return id;
		};
		const values = [...this.facts];
		this.facts.clear();
		for (const [id, value] of values) {
			const next = remap(id);
			if (next) this.facts.set(next, group === 'us.schc' && /^us\.1099-(nec|k)\.\d+\.schc$/.test(id) && typeof value === 'number' && value > index ? value - 1 : value);
		}
		const counts: Record<string, number> = {};
		for (const [id, value] of Object.entries(this.counts)) {
			const next = remap(id);
			if (next) counts[next] = value;
		}
		this.counts = { ...counts, [group]: count - 1 };
	}

	private blockedBy(group: string, index: number) {
		return group !== 'us.schc' ? [] : [...this.facts.keys()].filter(id => {
			if (!/^us\.1099-(nec\.\d+\.box1|k\.\d+\.box1a)$/.test(id)) return false;
			return (this.facts.get(id.replace(/box1a?$/, 'schc')) ?? 0) === index;
		});
	}

	view(group: string): RepeatGroup {
		const def = this.definition(group);
		const count = this.counts[group] ?? 0;
		return {
			...def, group, kind: group.endsWith('.vehicle') ? 'us.schc.vehicle' : group,
			count, can_add: count < def.max,
			instances: Array.from({ length: count }, (_, index) => {
				const id = `${group}.${index}`;
				const questions: Question[] = [];
				const q = (fact: string, kind: QuestionKind, label: string) => questions.push({ fact, kind, label, value: this.facts.get(fact) ?? null, required: true, citation: group === 'us.edu.student' ? 'i8863 (2025) pp.1-4,8; Form 8863 (2025) lines 20-26' : def.citation });
				if (group === 'us.edu.student') {
					q(`${id}.qee_paid_2025`, 'money', 'Qualified education expenses paid');
					if (moneyToCents(String(this.facts.get(`${id}.qee_paid_2025`) ?? '0')) > 0n) {
						q(`${id}.tax_free_assistance_2025`, 'money', 'Tax-free educational assistance');
						for (const [field, label] of [['eligible_person_confirmed', 'Student eligibility confirmed'], ['tin_by_due_date_confirmed', 'Student TIN issued on time'], ['institution_eligible_confirmed', 'Eligible educational institution'], ['form_1098t_requirement_confirmed', '1098-T evidence confirmed']]) q(`${id}.${field}`, 'bool', label);
						q(`id.edu.student.${index}.name`, 'text', 'Student name');
						q(`id.edu.student.${index}.ssn`, 'text', 'Student taxpayer identification number');
						q(`id.edu.student.${index}.institution.0.name`, 'text', 'Institution name');
					}
				} else if (group === 'us.schc') {
					q(`${id}.gross_receipts`, 'money', 'Gross receipts');
					q(`${id}.exp.l8`, 'money', 'Advertising expenses');
				} else if (group === 'us.rental.property') {
					q(`${id}.is_foreign`, 'bool', 'Where is this rental property located?');
					q(`${id}.address.street`, 'text', 'Street address');
					q(`${id}.fair_rental_days`, 'count', 'Fair rental days');
					q(`${id}.personal_use_days`, 'count', 'Personal use days');
					q(`${id}.l3`, 'money', 'Rents received (Line 3)');
					q(`${id}.l18_user`, 'money', 'Domestic depreciation deduction (27.5-yr GDS, Line 18)');
					q(`ca.rental.property.${index}.ca_depreciation_override`, 'money', 'California depreciation deduction override');
				} else {
					q(`${id}.miles_business`, 'count', 'Business miles');
					q(`${id}.parking_tolls`, 'money', 'Parking and tolls');
					q(`${id}.used_actual_first_year`, 'bool', 'Used actual expenses in first year');
				}
				const blocked_by = this.blockedBy(group, index);
				return { index, id, title: `${def.label} ${index + 1}`, questions, groups: group === 'us.schc' ? [this.view(`${id}.vehicle`)] : [], removable: !blocked_by.length, blocked_by };
			})
		};
	}
}
