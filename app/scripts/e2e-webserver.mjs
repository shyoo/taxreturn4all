import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolveVersion } from '../../scripts/version.mjs';
import { ensureNodeModules } from './ensure-node-modules.mjs';

const appDir = resolve(fileURLToPath(new URL('..', import.meta.url)));
const repoRoot = resolve(appDir, '..');
const buildDir = join(appDir, 'build');
const stampPath = join(buildDir, '.e2e-build-stamp.json');
const indexPath = join(buildDir, 'index.html');
const viteBin = join(appDir, 'node_modules', 'vite', 'bin', 'vite.js');

function parsePort(argv) {
	const idx = argv.indexOf('--port');
	if (idx === -1 || !argv[idx + 1]) {
		throw new Error('Missing --port argument');
	}
	return argv[idx + 1];
}

function maxMtimeMs(targetPath) {
	if (!existsSync(targetPath)) return 0;
	const st = statSync(targetPath);
	if (!st.isDirectory()) return st.mtimeMs;
	let latest = st.mtimeMs;
	for (const entry of readdirSync(targetPath, { withFileTypes: true })) {
		const childPath = join(targetPath, entry.name);
		const mtime = entry.isDirectory() ? maxMtimeMs(childPath) : statSync(childPath).mtimeMs;
		if (mtime > latest) latest = mtime;
	}
	return latest;
}

function currentSourceState() {
	const tracked = [
		join(appDir, 'src'),
		join(appDir, 'static'),
		join(appDir, 'package.json'),
		join(appDir, 'package-lock.json'),
		join(appDir, 'vite.config.ts'),
		join(appDir, 'svelte.config.js'),
		join(repoRoot, 'scripts', 'version.mjs')
	];
	let maxMtime = 0;
	for (const p of tracked) {
		const mtime = maxMtimeMs(p);
		if (mtime > maxMtime) maxMtime = mtime;
	}
	return {
		maxMtime,
		// Strip +build.<sha> metadata so Rust/docs-only commits don't trigger a redundant vite build.
		appVersion: resolveVersion({ cwd: repoRoot }).split('+')[0],
		e2eBuild: true
	};
}

function needsRebuild(state) {
	if (!existsSync(indexPath) || !existsSync(stampPath)) return true;
	try {
		const prev = JSON.parse(readFileSync(stampPath, 'utf8'));
		return (
			prev.maxMtime !== state.maxMtime ||
			prev.appVersion !== state.appVersion ||
			prev.e2eBuild !== state.e2eBuild
		);
	} catch {
		return true;
	}
}

const argv = process.argv.slice(2);
const buildOnly = argv.includes('--build-only');
const syncResult = ensureNodeModules(appDir);
const state = currentSourceState();

if (syncResult.installed || needsRebuild(state)) {
	const result = spawnSync(process.execPath, [viteBin, 'build'], {
		cwd: appDir,
		stdio: 'inherit',
		windowsHide: true,
		env: { ...process.env, T4A_E2E_BUILD: '1' }
	});
	if (result.status !== 0) {
		process.exit(result.status ?? 1);
	}
	mkdirSync(buildDir, { recursive: true });
	writeFileSync(stampPath, JSON.stringify(state));
}

if (buildOnly) {
	process.exit(0);
}

const port = parsePort(argv);

const preview = spawn(
	process.execPath,
	[viteBin, 'preview', '--host', '127.0.0.1', '--port', String(port), '--strictPort'],
	{ cwd: appDir, stdio: 'inherit', windowsHide: true }
);

const forwardSignal = (signal) => {
	if (preview.exitCode === null) {
		preview.kill(signal);
	}
};

process.on('SIGINT', () => forwardSignal('SIGINT'));
process.on('SIGTERM', () => forwardSignal('SIGTERM'));

preview.on('exit', (code, signal) => {
	if (signal) process.exit(1);
	process.exit(code ?? 0);
});
