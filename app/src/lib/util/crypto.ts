import { errorMessage } from '../engine/state.svelte';

/** Returns true when opening or importing a `.t4a` file failed solely because a passphrase is required. */
export function isPassphraseRequiredError(error: unknown): boolean {
	const msg = errorMessage(error);
	return /passphrase\s+(?:is\s+)?required/i.test(msg);
}

/** Returns the terminal filename from a Windows or POSIX file path. */
export function fileDisplayName(path: string): string {
	const trimmed = path.trim().replace(/[\\/]+$/, '');
	if (!trimmed) return path;
	const sepIndex = Math.max(trimmed.lastIndexOf('/'), trimmed.lastIndexOf('\\'));
	return sepIndex >= 0 ? trimmed.slice(sepIndex + 1) : trimmed;
}

/** Joins an optional default save directory with a filename, preserving Windows vs POSIX separators. */
export function joinDefaultSavePath(dir: string | null | undefined, filename: string): string {
	const trimmed = (dir ?? '').trim().replace(/[\\/]+$/, '');
	if (!trimmed) return filename;
	const sep = trimmed.includes('\\') || /^[a-zA-Z]:$/.test(trimmed) ? '\\' : '/';
	return `${trimmed}${sep}${filename}`;
}
