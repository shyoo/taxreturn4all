import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

/**
 * Returns declared dependency / devDependency package names whose package.json
 * is missing from `<appDir>/node_modules`.
 * @param {string} appDir
 * @returns {string[]}
 */
export function findMissingPackages(appDir) {
	const pkgPath = join(appDir, 'package.json');
	const pkg = JSON.parse(readFileSync(pkgPath, 'utf8'));
	const declared = new Set([
		...Object.keys(pkg.dependencies ?? {}),
		...Object.keys(pkg.devDependencies ?? {})
	]);
	const missing = [];
	for (const name of declared) {
		const manifest = join(appDir, 'node_modules', ...name.split('/'), 'package.json');
		if (!existsSync(manifest)) {
			missing.push(name);
		}
	}
	return missing.sort();
}

/**
 * Ensures every package declared in `<appDir>/package.json` is installed in
 * `<appDir>/node_modules`. Runs `npm ci --no-audit --no-fund` only when one or
 * more packages are missing so warm checkouts pay negligible overhead.
 * @param {string} appDir
 * @returns {{ installed: boolean; missing: string[] }}
 */
export function ensureNodeModules(appDir) {
	const missing = findMissingPackages(appDir);
	if (missing.length === 0) {
		return { installed: false, missing: [] };
	}

	const sample = missing.slice(0, 5).join(', ');
	const extra = missing.length > 5 ? `, +${missing.length - 5} more` : '';
	console.log(
		`ensure-node-modules: missing ${missing.length} package(s) (${sample}${extra}) — running npm ci...`
	);

	const isWin = process.platform === 'win32';
	const npmCmd = isWin ? 'npm.cmd' : 'npm';
	const result = spawnSync(npmCmd, ['ci', '--no-audit', '--no-fund'], {
		cwd: appDir,
		stdio: 'inherit',
		shell: isWin,
		windowsHide: true
	});
	if (result.error) {
		throw new Error(`ensure-node-modules: failed to run ${npmCmd} ci: ${result.error.message}`);
	}
	if (result.status !== 0) {
		throw new Error(`ensure-node-modules: ${npmCmd} ci exited with code ${result.status}`);
	}

	const stillMissing = findMissingPackages(appDir);
	if (stillMissing.length > 0) {
		throw new Error(
			`ensure-node-modules: packages still missing after npm ci: ${stillMissing.join(', ')}`
		);
	}
	return { installed: true, missing };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	const defaultAppDir = resolve(fileURLToPath(new URL('..', import.meta.url)));
	ensureNodeModules(defaultAppDir);
}
