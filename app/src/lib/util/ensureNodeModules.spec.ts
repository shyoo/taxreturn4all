import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { findMissingPackages } from '../../../scripts/ensure-node-modules.mjs';

describe('ensure-node-modules', () => {
	it('reports zero missing packages in the live app directory', () => {
		const appDir = resolve(process.cwd());
		expect(findMissingPackages(appDir)).toEqual([]);
	});

	it('detects missing unscoped and scoped packages and clears once installed', () => {
		const tempDir = mkdtempSync(join(tmpdir(), 't4a-ensure-nm-'));
		try {
			writeFileSync(
				join(tempDir, 'package.json'),
				JSON.stringify({
					dependencies: { 'fake-pkg': '1.0.0' },
					devDependencies: { '@fontsource-variable/inter': '6.0.0' }
				})
			);
			expect(findMissingPackages(tempDir)).toEqual(['@fontsource-variable/inter', 'fake-pkg']);

			mkdirSync(join(tempDir, 'node_modules', 'fake-pkg'), { recursive: true });
			writeFileSync(join(tempDir, 'node_modules', 'fake-pkg', 'package.json'), '{}');
			expect(findMissingPackages(tempDir)).toEqual(['@fontsource-variable/inter']);

			mkdirSync(join(tempDir, 'node_modules', '@fontsource-variable', 'inter'), {
				recursive: true
			});
			writeFileSync(
				join(tempDir, 'node_modules', '@fontsource-variable', 'inter', 'package.json'),
				'{}'
			);
			expect(findMissingPackages(tempDir)).toEqual([]);
		} finally {
			rmSync(tempDir, { recursive: true, force: true });
		}
	});
});
