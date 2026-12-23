export const W2_BOX12_FIXED_SLOTS = ['a', 'b', 'c', 'd'] as const;
export type W2Box12FixedSlot = (typeof W2_BOX12_FIXED_SLOTS)[number];

export interface W2Box12Row {
	index: number;
	slotLabel: string;
	code: string;
	amount: string;
}

export type EmployerEinStatus = 'blank' | 'valid' | 'invalid';

export function isBlankOrZeroMoney(val: string | undefined): boolean {
	if (!val) return true;
	const trimmed = val.trim();
	return trimmed === '' || trimmed === '0' || trimmed === '0.0' || trimmed === '0.00';
}

export function box12KeysForIndex(index: number): { codeKey: string; amountKey: string } {
	if (index >= 0 && index < W2_BOX12_FIXED_SLOTS.length) {
		const slot = W2_BOX12_FIXED_SLOTS[index];
		return { codeKey: `box12${slot}_code`, amountKey: `box12${slot}_amount` };
	}
	return { codeKey: `12.${index}.code`, amountKey: `12.${index}.amount` };
}

function parseBox12EntryKey(key: string): { index: number; part: 'code' | 'amount' } | null {
	const fixedMatch = /^box12([a-d])_(code|amount)$/.exec(key);
	if (fixedMatch) {
		return {
			index: fixedMatch[1].charCodeAt(0) - 'a'.charCodeAt(0),
			part: fixedMatch[2] as 'code' | 'amount'
		};
	}
	const letterMatch = /^12([a-z])\.(code|amount)$/.exec(key);
	if (letterMatch) {
		return {
			index: letterMatch[1].charCodeAt(0) - 'a'.charCodeAt(0),
			part: letterMatch[2] as 'code' | 'amount'
		};
	}
	const indexedMatch = /^12\.(\d+)\.(code|amount)$/.exec(key);
	if (indexedMatch) {
		return {
			index: Number(indexedMatch[1]),
			part: indexedMatch[2] as 'code' | 'amount'
		};
	}
	return null;
}

export function isBox12DataKey(key: string): boolean {
	return parseBox12EntryKey(key) !== null;
}

export function box12SlotLabel(index: number): string {
	return index >= 0 && index < W2_BOX12_FIXED_SLOTS.length
		? `12${W2_BOX12_FIXED_SLOTS[index]}`
		: '12';
}

export function extractBox12Entries(data: Record<string, string>): W2Box12Row[] {
	const byIndex = new Map<number, { code: string; amount: string }>();
	for (const [key, value] of Object.entries(data)) {
		const parsed = parseBox12EntryKey(key);
		if (!parsed) continue;
		const entry = byIndex.get(parsed.index) ?? { code: '', amount: '' };
		entry[parsed.part] = value;
		byIndex.set(parsed.index, entry);
	}
	return [...byIndex.entries()]
		.sort(([a], [b]) => a - b)
		.filter(([, entry]) => entry.code.trim() !== '' || !isBlankOrZeroMoney(entry.amount))
		.map(([index, entry]) => ({
			index,
			slotLabel: box12SlotLabel(index),
			code: entry.code,
			amount: entry.amount
		}));
}

export function removeBox12AndCompact(
	data: Record<string, string>,
	removeIndex: number
): Record<string, string> {
	const remaining = extractBox12Entries(data).filter((row) => row.index !== removeIndex);
	const next: Record<string, string> = {};
	for (const [key, value] of Object.entries(data)) {
		if (!isBox12DataKey(key)) {
			next[key] = value;
		}
	}
	remaining.forEach((row, newIdx) => {
		const keys = box12KeysForIndex(newIdx);
		if (row.code.trim() !== '') {
			next[keys.codeKey] = row.code;
		}
		if (row.amount.trim() !== '') {
			next[keys.amountKey] = row.amount;
		}
	});
	return next;
}

export function validateEmployerEin(raw: string | undefined): EmployerEinStatus {
	if (!raw || raw.trim() === '') return 'blank';
	const trimmed = raw.trim();
	if (!/^[\d\s-]+$/.test(trimmed)) return 'invalid';
	const digits = trimmed.replace(/\D/g, '');
	return digits.length === 9 ? 'valid' : 'invalid';
}

export function formatEmployerEin(raw: string): string {
	const trimmed = raw.trim();
	if (trimmed === '') return '';
	if (validateEmployerEin(trimmed) !== 'valid') return trimmed;
	const digits = trimmed.replace(/\D/g, '');
	return `${digits.slice(0, 2)}-${digits.slice(2)}`;
}
