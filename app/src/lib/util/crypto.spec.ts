import { describe, expect, it } from 'vitest';
import { MockEngine } from '../engine/mock';
import { fileDisplayName, isPassphraseRequiredError } from './crypto';

describe('crypto error and path helpers', () => {
	it('distinguishes missing passphrase from wrong passphrase or corrupted data', () => {
		expect(
			isPassphraseRequiredError({
				code: 'crypto',
				message: 'encryption error: passphrase required to open encrypted file'
			})
		).toBe(true);
		expect(
			isPassphraseRequiredError(new Error('prior-year save file is encrypted; a passphrase is required'))
		).toBe(true);
		expect(
			isPassphraseRequiredError({
				code: 'crypto',
				message: 'encryption error: decryption failed: invalid passphrase or corrupted data'
			})
		).toBe(false);
		expect(isPassphraseRequiredError(new Error('file error at missing.t4a: No such file'))).toBe(false);
	});

	it('extracts filenames across Windows and POSIX separators', () => {
		expect(fileDisplayName('C:\\Users\\alex\\Documents\\return-2025.t4a')).toBe('return-2025.t4a');
		expect(fileDisplayName('/tmp/synthetic/prior-2024.t4a')).toBe('prior-2024.t4a');
		expect(fileDisplayName('return-2025.t4a')).toBe('return-2025.t4a');
	});

	it('MockEngine requires passphrase only when a save was encrypted', async () => {
		const engine = new MockEngine();
		await engine.saveReturn({ path: 'plain.t4a' });
		await expect(engine.openReturn({ path: 'plain.t4a' })).resolves.toMatchObject({ tax_year: 2025 });

		await engine.saveReturn({ path: 'secret.t4a', passphrase: 'synthetic-passphrase' });
		let missingErr: unknown;
		try {
			await engine.openReturn({ path: 'secret.t4a' });
		} catch (err) {
			missingErr = err;
		}
		expect(isPassphraseRequiredError(missingErr)).toBe(true);

		let wrongErr: unknown;
		try {
			await engine.openReturn({ path: 'secret.t4a', passphrase: 'wrong' });
		} catch (err) {
			wrongErr = err;
		}
		expect(isPassphraseRequiredError(wrongErr)).toBe(false);
		await expect(
			engine.openReturn({ path: 'secret.t4a', passphrase: 'synthetic-passphrase' })
		).resolves.toMatchObject({ tax_year: 2025 });
	});
});
