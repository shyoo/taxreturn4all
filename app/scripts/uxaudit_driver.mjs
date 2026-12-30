/**
 * uxaudit_driver.mjs — Shared real Rust `ui_driver` + static `app/build` HTTP server bridge.
 *
 * Uses OS-assigned ephemeral HTTP port (`127.0.0.1:0`) so multiple parallel audit workers
 * never collide on ports, and replicates `app/e2e/driver.ts` over plain Node ESM.
 */
import { execFile, spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { dirname, extname, join, normalize, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

const HERE = dirname(fileURLToPath(import.meta.url));
export const APP_DIR = resolve(HERE, '..');
export const REPO_ROOT = resolve(APP_DIR, '..');
export const BUILD_DIR = join(APP_DIR, 'build');

const EXT_SUFFIX = process.platform === 'win32' ? '.exe' : '';
const UI_DRIVER_BIN = join(REPO_ROOT, 'target', 'debug', 'examples', `ui_driver${EXT_SUFFIX}`);
const T4A_CLI_BIN = join(REPO_ROOT, 'target', 'debug', `t4a${EXT_SUFFIX}`);

/**
 * Enforce `windowsHide: true` on child processes so console-subsystem binaries never pop up
 * a Windows Terminal window when spawned from a detached/background process.
 */
export function getHiddenSpawnOptions(extra = {}) {
	return { ...extra, windowsHide: true };
}

/**
 * Spawn options for the persistent detached `uxaudit_browser.mjs --daemon` process.
 */
export function getDaemonSpawnOptions(cwd = REPO_ROOT) {
	return getHiddenSpawnOptions({
		cwd,
		detached: true,
		stdio: 'ignore'
	});
}

/**
 * Safely query Playwright's full GUI Chromium executable path (returns `null` if unavailable).
 * @param {{ executablePath: () => string }} chromiumLike
 * @returns {string | null}
 */
export function safeChromiumExecutablePath(chromiumLike) {
	try {
		return chromiumLike.executablePath() || null;
	} catch {
		return null;
	}
}

/**
 * Build `chromium.launch(...)` options. On Windows headless runs, prefer `channel: 'chromium'`
 * (full GUI-subsystem `chrome.exe`) over default `chrome-headless-shell.exe` (a CUI console
 * binary that can allocate a visible Windows Terminal window inside Playwright's launcher).
 * @param {{ headed?: boolean; args?: string[]; platform?: NodeJS.Platform | string; executablePath?: string | null; hasExecutable?: (p: string) => boolean }} [cfg]
 * @returns {{ headless: boolean; args?: string[]; channel?: string }}
 */
export function getChromiumLaunchOptions({
	headed = false,
	args = [],
	platform = process.platform,
	executablePath = null,
	hasExecutable = existsSync
} = {}) {
	/** @type {{ headless: boolean; args?: string[]; channel?: string }} */
	const options = { headless: !headed };
	if (args.length > 0) {
		options.args = [...args];
	}
	if (platform === 'win32' && !headed && executablePath && hasExecutable(executablePath)) {
		options.channel = 'chromium';
	}
	return options;
}

/** @type {Record<string, string>} */
const MIME_TYPES = {
	'.html': 'text/html; charset=utf-8',
	'.js': 'application/javascript; charset=utf-8',
	'.mjs': 'application/javascript; charset=utf-8',
	'.css': 'text/css; charset=utf-8',
	'.json': 'application/json; charset=utf-8',
	'.svg': 'image/svg+xml',
	'.png': 'image/png',
	'.jpg': 'image/jpeg',
	'.jpeg': 'image/jpeg',
	'.woff': 'font/woff',
	'.woff2': 'font/woff2',
	'.ico': 'image/x-icon'
};

const AUDIT_PROVIDERS = [
	{ id: 'free:chatgpt', display_name: 'ChatGPT Web (Free Copy/Paste)', kind: 'free_web_prompt', default_model: '', requires_api_key: false, supports_base_url: false },
	{ id: 'free:claude', display_name: 'Claude Web (Free Copy/Paste)', kind: 'free_web_prompt', default_model: '', requires_api_key: false, supports_base_url: false },
	{ id: 'free:gemini', display_name: 'Gemini Web (Free Copy/Paste)', kind: 'free_web_prompt', default_model: '', requires_api_key: false, supports_base_url: false },
	{ id: 'openai', display_name: 'OpenAI API', kind: 'http_api', default_model: 'gpt-4.1', requires_api_key: true, supports_base_url: false },
	{ id: 'anthropic', display_name: 'Anthropic API', kind: 'http_api', default_model: 'claude-sonnet-4-5', requires_api_key: true, supports_base_url: false },
	{ id: 'gemini', display_name: 'Google Gemini API', kind: 'http_api', default_model: 'gemini-2.5-flash', requires_api_key: true, supports_base_url: false },
	{ id: 'openai_compatible', display_name: 'OpenAI-Compatible Server', kind: 'http_api', default_model: '', requires_api_key: false, supports_base_url: true },
	{ id: 'cli:claude', display_name: 'Claude Code CLI', kind: 'cli_subscription', default_model: '', requires_api_key: false, supports_base_url: false },
	{ id: 'cli:codex', display_name: 'OpenAI Codex CLI', kind: 'cli_subscription', default_model: '', requires_api_key: false, supports_base_url: false },
	{ id: 'cli:agy', display_name: 'Antigravity CLI (agy)', kind: 'cli_subscription', default_model: '', requires_api_key: false, supports_base_url: false }
];

const AUDIT_STATE_BLANKS = [
	{
		source_id: 'ftb.f540nr.2025',
		jurisdiction: 'ca',
		form: 'f540nr',
		filename: 'ftb.f540nr.2025.pdf',
		sha256: '00c5c7491e5a1dec521e8ae70b29b47558f1a81325674956319b468631c93c0b',
		url: 'https://www.ftb.ca.gov/forms/2025/2025-540nr.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'ftb.schcanr.2025',
		jurisdiction: 'ca',
		form: 'schcanr',
		filename: 'ftb.schcanr.2025.pdf',
		sha256: 'b9a0db9f466b80907a9082bc2cae6fde78f60ba065f1d2a782889fa1198b1bad',
		url: 'https://www.ftb.ca.gov/forms/2025/2025-540nr-ca.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'ildor.il1040.2025',
		jurisdiction: 'il',
		form: 'il1040',
		filename: 'ildor.il1040.2025.pdf',
		sha256: '7af662f99b31f6aa0d00df5ae93c2a50c4c15e01a0c1dcf5f722fc0bde0799cd',
		url: 'https://tax.illinois.gov/content/dam/soi/en/web/tax/forms/incometax/documents/currentyear/individual/il-1040.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'nys.blank.it201.2025',
		jurisdiction: 'ny',
		form: 'it201',
		filename: 'nys.blank.it201.2025.pdf',
		sha256: 'cfe63039ffa4374f5fff67b7d2b37c5bdb802211fac55c69386e8f15c20d3e08',
		url: 'https://www.tax.ny.gov/pdf/2025/inc/it201_2025_fill_in.pdf',
		cached: false,
		verified: false
	},
	{
		source_id: 'nys.blank.it203.2025',
		jurisdiction: 'ny',
		form: 'it203',
		filename: 'nys.blank.it203.2025.pdf',
		sha256: 'a3ded3e726ef2565aa1d63c31527b37b7729723a58b255ca3e3fc5518e77bda9',
		url: 'https://www.tax.ny.gov/pdf/2025/inc/it203_2025_fill_in.pdf',
		cached: false,
		verified: false
	}
];

/**
 * @param {string} dir
 * @returns {Promise<number>}
 */
async function newestSrcMtimeMs(dir) {
	const { readdir } = await import('node:fs/promises');
	let maxMtime = 0;
	const entries = await readdir(dir, { withFileTypes: true });
	for (const entry of entries) {
		const full = join(dir, entry.name);
		if (entry.isDirectory()) {
			const childMtime = await newestSrcMtimeMs(full);
			if (childMtime > maxMtime) maxMtime = childMtime;
		} else {
			const info = await stat(full);
			if (info.mtimeMs > maxMtime) maxMtime = info.mtimeMs;
		}
	}
	return maxMtime;
}

/**
 * Ensure `app/build/index.html` and Rust `ui_driver` + `t4a` binaries exist and are fresh.
 */
export async function ensureArtifacts({ forceBuild = false } = {}) {
	const indexPath = join(BUILD_DIR, 'index.html');
	let staleBuild = forceBuild || !existsSync(indexPath);
	if (!staleBuild) {
		try {
			const [buildStat, srcMtime] = await Promise.all([
				stat(indexPath),
				newestSrcMtimeMs(join(APP_DIR, 'src'))
			]);
			if (srcMtime > buildStat.mtimeMs) {
				staleBuild = true;
			}
		} catch {
			staleBuild = true;
		}
	}
	if (staleBuild) {
		const viteBin = join(APP_DIR, 'node_modules', 'vite', 'bin', 'vite.js');
		if (existsSync(viteBin)) {
			await execFileAsync(process.execPath, [viteBin, 'build'], getHiddenSpawnOptions({ cwd: APP_DIR }));
		} else {
			const npmCmd = process.platform === 'win32' ? 'npm.cmd' : 'npm';
			await execFileAsync(
				npmCmd,
				['run', 'build'],
				getHiddenSpawnOptions({ cwd: APP_DIR, shell: process.platform === 'win32' })
			);
		}
	}
	if (!existsSync(UI_DRIVER_BIN) || !existsSync(T4A_CLI_BIN)) {
		await execFileAsync(
			'cargo',
			['build', '--profile', 'test', '--manifest-path', join(REPO_ROOT, 'Cargo.toml'), '-p', 't4a-session', '--example', 'ui_driver', '-p', 't4a-cli', '--bin', 't4a'],
			getHiddenSpawnOptions({ cwd: REPO_ROOT })
		);
	}
}

/**
 * Serve `app/build` on `127.0.0.1:0` (ephemeral port). Returns `{ url, close }`.
 */
export async function startStaticServer() {
	const server = http.createServer(async (req, res) => {
		try {
			const reqPath = decodeURIComponent((req.url || '/').split('?')[0]);
			const cleanPath = reqPath === '/' ? 'index.html' : reqPath.replace(/^\/+/, '');
			let filePath = normalize(join(BUILD_DIR, cleanPath));
			if (!filePath.startsWith(BUILD_DIR)) {
				res.writeHead(403);
				res.end('Forbidden');
				return;
			}
			let info;
			try {
				info = await stat(filePath);
				if (info.isDirectory()) {
					filePath = join(filePath, 'index.html');
					info = await stat(filePath);
				}
			} catch {
				// SPA fallback
				filePath = join(BUILD_DIR, 'index.html');
			}
			const data = await readFile(filePath);
			const mime = MIME_TYPES[extname(filePath).toLowerCase()] || 'application/octet-stream';
			res.writeHead(200, { 'Content-Type': mime });
			res.end(data);
		} catch (err) {
			res.writeHead(500);
			res.end(String(err));
		}
	});

	await /** @type {Promise<void>} */ (
		new Promise((resolveListen, rejectListen) => {
			server.once('error', rejectListen);
			server.listen(0, '127.0.0.1', () => resolveListen());
		})
	);
	const addr = server.address();
	const port = typeof addr === 'object' && addr ? addr.port : 0;
	return {
		url: `http://127.0.0.1:${port}`,
		close: () =>
			/** @type {Promise<void>} */ (
				new Promise((resClose) => {
					server.close(() => resClose());
				})
			)
	};
}

/**
 * Real Rust `ui_driver` + `t4a` CLI bridge matching `app/e2e/driver.ts`.
 */
export class UxAuditDriver {
	/**
	 * @param {string} directory
	 */
	constructor(directory) {
		this.directory = directory;
		this.savePath = join(directory, 'synthetic.t4a');
		this.child = spawn(
			UI_DRIVER_BIN,
			[],
			getHiddenSpawnOptions({
				cwd: REPO_ROOT,
				stdio: ['pipe', 'pipe', 'pipe']
			})
		);
		/** @type {{ provider_id: string; model: string; mcp_enabled: boolean; pseudonymize_pii: boolean; base_url: string | null; cli_binary_override: string | null; api_key?: string }} */
		this.agentSettings = {
			provider_id: 'free:chatgpt',
			model: '',
			mcp_enabled: false,
			pseudonymize_pii: true,
			base_url: null,
			cli_binary_override: null
		};
		this.validateSeq = 0;
		this.blankEntries = AUDIT_STATE_BLANKS.map((e) => ({ ...e }));
		/** @type {{ resolve: (value: any) => void; reject: (reason?: any) => void }[]} */
		this.pending = [];
		/** @type {Promise<any>} */
		this.tail = Promise.resolve();
		/** @type {Error | null} */
		this.failure = null;
		this.stderr = '';

		this.child.stderr.on('data', (chunk) => {
			this.stderr += chunk;
		});
		createInterface({ input: this.child.stdout }).on('line', (line) => {
			const next = this.pending.shift();
			if (!next) return;
			try {
				const response = JSON.parse(line);
				if (response.error) next.reject(new Error(response.error.message));
				else next.resolve(response.result);
			} catch (err) {
				next.reject(err);
			}
		});
		/** @param {Error} err */
		const fail = (err) => {
			this.failure = err;
			for (const next of this.pending.splice(0)) next.reject(err);
		};
		this.child.on('error', fail);
		this.child.on('exit', (code) => fail(new Error(`ui_driver exited (${code}): ${this.stderr}`)));
	}

	static async create() {
		const directory = await mkdtemp(join(tmpdir(), 't4a-uxaudit-'));
		return new UxAuditDriver(directory);
	}

	/**
	 * @param {string} command
	 * @param {Record<string, any>} [args]
	 * @returns {Promise<any>}
	 */
	call(command, args = {}) {
		const result = this.tail.then(
			() =>
				new Promise((resolveCmd, rejectCmd) => {
					if (this.failure) return rejectCmd(this.failure);
					this.pending.push({ resolve: resolveCmd, reject: rejectCmd });
					this.child.stdin.write(JSON.stringify({ command, args }) + '\n');
				})
		);
		this.tail = result.catch(() => {});
		return result;
	}

	/**
	 * @param {import('@playwright/test').Page} page
	 */
	async install(page) {
		await page.exposeBinding(
			'__uiDriver',
			/**
			 * @param {unknown} _
			 * @param {string} command
			 * @param {Record<string, any>} [args]
			 */
			async (_, command, args = {}) => {
			if (command === 'plugin:dialog|save' || command === 'plugin:dialog|open') {
				return this.savePath;
			}
			if (command === 'set_unsaved_changes' || command === 'confirm_close_window') {
				return {};
			}
			if (command === 'list_agent_providers') {
				return AUDIT_PROVIDERS;
			}
			if (command === 'get_agent_settings') {
				return this.publicAgentSettings();
			}
			if (command === 'save_agent_settings') {
				return this.applyAgentSettingsUpdate(args.update || {});
			}
			if (command === 'extract_document_with_agent') {
				return this.extractWithAgent(args);
			}
			if (command === 'validate_staged_intake') {
				const { report } = await this.runValidateWithCli(args.intake || {});
				return report;
			}
			if (command === 'apply_staged_intake') {
				return this.applyStagedToSession(args.intake || {});
			}
			if (command === 'list_state_form_blanks') {
				const jur = String(args.jurisdiction || '').trim().toLowerCase();
				return this.blankEntries.filter((e) => e.jurisdiction === jur).map((e) => ({ ...e }));
			}
			if (command === 'download_state_form_blank') {
				const sourceId = String(args.source_id || '');
				const idx = this.blankEntries.findIndex((e) => e.source_id === sourceId);
				if (idx < 0) throw new Error(`Unknown official blank "${sourceId}"`);
				const updated = { ...this.blankEntries[idx], cached: true, verified: true };
				this.blankEntries[idx] = updated;
				return { ...updated };
			}
			return this.call(command, args);
			}
		);

		await page.addInitScript(() => {
			Object.defineProperty(window, '__TAURI_INTERNALS__', {
				value: {
					/**
					 * @param {string} command
					 * @param {Record<string, any>} [args]
					 */
					invoke: (command, args) =>
						/** @type {Window & { __uiDriver: (command: string, args?: Record<string, any>) => Promise<unknown> }} */ (
							/** @type {unknown} */ (window)
						).__uiDriver(command, args)
				}
			});
		});
	}

	publicAgentSettings() {
		const hasKey = typeof this.agentSettings.api_key === 'string' && this.agentSettings.api_key.trim().length > 0;
		const ready = this.agentSettings.provider_id.startsWith('free:')
			? true
			: this.agentSettings.provider_id === 'openai_compatible'
				? Boolean(this.agentSettings.base_url && this.agentSettings.base_url.trim())
				: ['openai', 'anthropic', 'gemini'].includes(this.agentSettings.provider_id)
					? hasKey
					: true;
		return {
			provider_id: this.agentSettings.provider_id,
			model: this.agentSettings.model,
			has_api_key: hasKey,
			ready,
			base_url: this.agentSettings.base_url ?? null,
			mcp_enabled: this.agentSettings.mcp_enabled,
			pseudonymize_pii: this.agentSettings.pseudonymize_pii,
			cli_binary_override: this.agentSettings.cli_binary_override ?? null
		};
	}

	/** @param {Record<string, any>} update */
	applyAgentSettingsUpdate(update) {
		if (typeof update.provider_id === 'string' && update.provider_id.trim()) {
			this.agentSettings.provider_id = update.provider_id.trim();
		}
		if (typeof update.model === 'string') {
			this.agentSettings.model = update.model.trim();
		}
		if (update.clear_api_key === true) delete this.agentSettings.api_key;
		else if (typeof update.api_key === 'string' && update.api_key.trim()) {
			this.agentSettings.api_key = update.api_key.trim();
		}
		if (typeof update.base_url === 'string') {
			this.agentSettings.base_url = update.base_url.trim() || null;
		}
		if (typeof update.mcp_enabled === 'boolean') {
			this.agentSettings.mcp_enabled = update.mcp_enabled;
		}
		if (typeof update.pseudonymize_pii === 'boolean') {
			this.agentSettings.pseudonymize_pii = update.pseudonymize_pii;
		}
		if (update.clear_cli_binary_override === true) {
			this.agentSettings.cli_binary_override = null;
		} else if (typeof update.cli_binary_override === 'string' && update.cli_binary_override.trim()) {
			this.agentSettings.cli_binary_override = update.cli_binary_override.trim();
		}
		return this.publicAgentSettings();
	}

	/** @param {Record<string, any>} args */
	extractWithAgent(args) {
		const providerId =
			typeof args.provider_id === 'string' && args.provider_id.trim()
				? args.provider_id.trim()
				: this.agentSettings.provider_id;
		const note = typeof args.prompt_note === 'string' ? args.prompt_note.trim() : '';
		/** @type {Record<string, string>} */
		const urls = {
			'free:chatgpt': 'https://chatgpt.com/',
			'free:claude': 'https://claude.ai/',
			'free:gemini': 'https://gemini.google.com/'
		};
		if (providerId in urls) {
			const noteLine = note ? `\nUser note: ${note}\n` : '\n';
			return {
				outcome: 'prompt_for_user',
				prompt:
					`You are extracting tax form fields into a strict JSON draft for Tax Return 4 All (tax year 2025).\n` +
					`Rules:\n1. Return ONLY valid JSON.\n2. NEVER include SSNs, ITINs, EINs, or street addresses.` +
					noteLine,
				schema_json: '{"schema_version":1,"tax_year":2025}',
				target_url: urls[providerId]
			};
		}
		throw new Error(`Provider ${providerId} requires external credentials in browser audit mode.`);
	}

	/** @param {Record<string, any>} intake */
	async runValidateWithCli(intake) {
		this.validateSeq += 1;
		const tempFile = join(this.directory, `staged-${this.validateSeq}.json`);
		const snapPath = join(this.directory, `snapshot-${this.validateSeq}.t4a`);
		await writeFile(tempFile, JSON.stringify(intake), 'utf8');
		let hasSnap;
		try {
			await this.call('save_return', { path: snapPath, passphrase: null });
			hasSnap = true;
		} catch {
			hasSnap = false;
		}
		const cliArgs = ['intake', 'validate', tempFile, ...(hasSnap ? ['--return', snapPath] : [])];
		let stdout;
		try {
			const res = await execFileAsync(T4A_CLI_BIN, cliArgs, getHiddenSpawnOptions({ cwd: REPO_ROOT }));
			stdout = res.stdout;
		} catch (err) {
			const execErr = /** @type {{ stdout?: string; stderr?: string; message?: string }} */ (err);
			if (execErr.stdout && execErr.stdout.trim().startsWith('{')) {
				stdout = execErr.stdout;
			} else {
				throw new Error(execErr.stderr || execErr.message || 't4a intake validate failed', {
					cause: err
				});
			}
		}
		return {
			report: JSON.parse(stdout),
			tempFile,
			snapPath: hasSnap ? snapPath : null
		};
	}

	/** @param {Record<string, any>} intake */
	async applyStagedToSession(intake) {
		const { report, tempFile, snapPath } = await this.runValidateWithCli(intake);
		if (!report.valid) {
			const first = report.issues.find((/** @type {{ severity?: string; field?: string; message?: string }} */ i) => i.severity === 'error');
			throw new Error(first ? `${first.field}: ${first.message}` : 'Staged intake validation failed.');
		}
		if (snapPath) {
			const appliedPath = join(this.directory, `applied-${this.validateSeq}.t4a`);
			await execFileAsync(
				T4A_CLI_BIN,
				['intake', 'apply', '--return', snapPath, '--staged', tempFile, '--out', appliedPath],
				getHiddenSpawnOptions({ cwd: REPO_ROOT })
			);
			await this.call('open_return', { path: appliedPath, passphrase: null });
			const summary = await this.call('get_summary');
			return {
				documents_added: report.sanitized.documents.length,
				facts_applied: Object.keys(report.accepted_facts).length,
				warnings: report.warnings,
				summary
			};
		}
		for (const doc of report.sanitized.documents) {
			await this.call('add_document', {
				kind: doc.kind,
				owner: doc.owner || 'taxpayer',
				data: doc.boxes
			});
		}
		let factsApplied = 0;
		for (const [id, value] of Object.entries(report.accepted_facts)) {
			await this.call('set_fact', { id, value });
			factsApplied += 1;
		}
		const summary = await this.call('get_summary');
		return {
			documents_added: report.sanitized.documents.length,
			facts_applied: factsApplied,
			warnings: report.warnings,
			summary
		};
	}

	async close() {
		try {
			this.child.stdin.end();
		} catch {
			// ignore
		}
		if (this.child.exitCode === null) {
			await /** @type {Promise<void>} */ (
				new Promise((resExit) => {
					const timer = setTimeout(() => {
						try {
							this.child.kill();
						} catch {
							// ignore
						}
					}, 3000);
					this.child.once('exit', () => {
						clearTimeout(timer);
						resExit();
					});
				})
			);
		}
		await rm(this.directory, { recursive: true, force: true }).catch(() => {});
	}
}
