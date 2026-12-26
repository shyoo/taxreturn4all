export const APP_VERSION: string =
	typeof __APP_VERSION__ === 'string' && __APP_VERSION__.trim()
		? __APP_VERSION__.trim()
		: '0.1.1';

export interface DisplayVersion {
	short: string;
	full: string;
	hasBuildMeta: boolean;
}

export function isDevVersion(version: string): boolean {
	const trimmed = version.trim();
	const plus = trimmed.indexOf('+');
	return plus !== -1 && trimmed.slice(plus + 1).trim().length > 0;
}

export function formatDisplayVersion(version: string): DisplayVersion {
	const trimmed = version.trim().replace(/^v/, '') || '0.1.1';
	const plus = trimmed.indexOf('+');
	if (plus === -1) {
		return { short: trimmed, full: trimmed, hasBuildMeta: false };
	}
	return {
		short: trimmed.slice(0, plus),
		full: trimmed,
		hasBuildMeta: isDevVersion(trimmed)
	};
}
