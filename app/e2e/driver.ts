import { test as base, expect, type Page } from '@playwright/test';
import { execFile, spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

const E2E_PROVIDERS = [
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

interface E2eBlankCacheEntry {
	source_id: string;
	jurisdiction: string;
	form: string;
	filename: string;
	sha256: string;
	url: string;
	cached: boolean;
	verified: boolean;
}

const E2E_STATE_BLANKS: E2eBlankCacheEntry[] = [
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

interface E2eAgentSettingsState {
	provider_id: string;
	model: string;
	api_key?: string;
	base_url?: string | null;
	mcp_enabled: boolean;
	pseudonymize_pii: boolean;
	cli_binary_override?: string | null;
	configured: boolean;
}

interface E2eValidationReport {
	valid: boolean;
	sanitized: {
		schema_version: number;
		tax_year: number;
		source_provider: string;
		documents: { kind: string; owner: string; boxes: Record<string, string>; confidence_notes: string[] }[];
		facts: Record<string, string>;
		notes: string[];
	};
	accepted_facts: Record<string, unknown>;
	warnings: unknown[];
	issues: { severity: 'error' | 'warning'; field: string; message: string }[];
}

export class UiDriverProcess {
	private child = spawn(resolve('../target/debug/examples/ui_driver' + (process.platform === 'win32' ? '.exe' : '')), [], {
		cwd: resolve('..'), stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true
	});
	private pending: { resolve: (rawLine: string) => void; reject: (error: Error) => void }[] = [];
	private tail: Promise<unknown> = Promise.resolve();
	private failure?: Error;
	private closed = false;
	private stderr = '';
	constructor() {
		this.child.stderr.on('data', chunk => { this.stderr += chunk; });
		createInterface({ input: this.child.stdout }).on('line', line => {
			const pending = this.pending.shift();
			if (!pending) return;
			pending.resolve(line);
		});
		const fail = (error: Error) => {
			this.failure = error;
			for (const pending of this.pending.splice(0)) pending.reject(error);
		};
		this.child.on('error', fail);
		this.child.stdin.on('error', (error) => {
			if (!this.closed) fail(error);
		});
		this.child.on('exit', code => {
			if (!this.closed) fail(new Error(`UI driver exited (${code}): ${this.stderr}`));
		});
	}
	public callRaw(command: string, args: Record<string, unknown> = {}): Promise<string> {
		const result = this.tail.then(() => new Promise<string>((resolve, reject) => {
			if (this.failure) return reject(this.failure);
			if (this.closed || this.child.stdin.writableEnded || this.child.stdin.destroyed) {
				return reject(new Error('UI driver closed'));
			}
			this.pending.push({ resolve, reject });
			this.child.stdin.write(JSON.stringify({ command, args }) + '\n');
		}));
		this.tail = result.catch(() => {});
		return result;
	}
	public async call<T = unknown>(command: string, args: Record<string, unknown> = {}): Promise<T> {
		const line = await this.callRaw(command, args);
		const response = JSON.parse(line);
		if (response.error) throw new Error(response.error.message);
		return response.result as T;
	}
	public async close() {
		this.closed = true;
		for (const pending of this.pending.splice(0)) {
			pending.reject(new Error('UI driver closed'));
		}
		if (!this.child.stdin.writableEnded && !this.child.stdin.destroyed) {
			this.child.stdin.end();
		}
		if (this.child.exitCode === null) {
			await new Promise<void>(resolve => {
				const timer = setTimeout(() => this.child.kill(), 3000);
				this.child.once('exit', () => { clearTimeout(timer); resolve(); });
			});
		}
	}
}

/** One real Rust Session and private synthetic output directory per test. */
export class Driver {
	private process: UiDriverProcess;
	private ownsProcess: boolean;
	private t4aBin = resolve('../target/debug/t4a' + (process.platform === 'win32' ? '.exe' : ''));
	private agentSettings: E2eAgentSettingsState = {
		provider_id: 'free:chatgpt',
		model: '',
		mcp_enabled: false,
		pseudonymize_pii: true,
		base_url: null,
		cli_binary_override: null,
		configured: false
	};
	private validateSeq = 0;
	private blankEntries: E2eBlankCacheEntry[] = E2E_STATE_BLANKS.map((e) => ({ ...e }));
	public failNextFact = false;
	public failNextInterview = false;
	public failSaveDialog = false;
	public saveDialogCount = 0;
	public delayNextGroup = false;
	public unsavedChanges = false;
	public closeConfirmedCount = 0;
	public savePath: string;
	constructor(public directory: string, sharedProcess?: UiDriverProcess) {
		this.process = sharedProcess ?? new UiDriverProcess();
		this.ownsProcess = !sharedProcess;
		this.savePath = join(directory, 'synthetic.t4a');
	}
	public call<T = unknown>(command: string, args: Record<string, unknown> = {}): Promise<T> {
		return this.process.call<T>(command, args);
	}
	public async install(page: Page) {
		await this.call('set_history_dir', { path: join(this.directory, 'history') });
		await page.exposeBinding('__uiDriver', async (_, command: string, args: Record<string, unknown> = {}) => {
			// Native file pickers and close guard IPC are tracked on the driver; encryption and disk I/O remain real.
			if (command === 'plugin:dialog|save') {
				this.saveDialogCount += 1;
				if (this.failSaveDialog) {
					throw new Error('Native save dialog unavailable on mobile');
				}
				return { ok: true, value: this.savePath };
			}
			if (command === 'plugin:dialog|open') return { ok: true, value: this.savePath };
			if (command === 'get_default_save_dir') return { ok: true, value: this.directory };
			if (command === 'set_unsaved_changes') {
				this.unsavedChanges = Boolean(args.dirty);
				return { ok: true, value: {} };
			}
			if (command === 'confirm_close_window') {
				this.closeConfirmedCount += 1;
				this.unsavedChanges = false;
				return { ok: true, value: {} };
			}
			if (command === 'set_fact' && this.failNextFact) {
				this.failNextFact = false;
				throw new Error('Synthetic answer transport failure');
			}
			if (command === 'get_interview' && this.failNextInterview) {
				this.failNextInterview = false;
				throw new Error('Synthetic interview transport failure');
			}
			if (command === 'add_group_instance' && this.delayNextGroup) {
				this.delayNextGroup = false;
				await new Promise(resolve => setTimeout(resolve, 400));
			}
			if (command === 'list_agent_providers') {
				return { ok: true, value: E2E_PROVIDERS };
			}
			if (command === 'get_agent_settings') {
				return { ok: true, value: this.publicAgentSettings() };
			}
			if (command === 'save_agent_settings') {
				return { ok: true, value: this.applyAgentSettingsUpdate((args.update ?? {}) as Record<string, unknown>) };
			}
			if (command === 'extract_document_with_agent') {
				return { ok: true, value: this.extractWithAgent(args) };
			}
			if (command === 'validate_staged_intake') {
				return { ok: true, value: await this.validateStagedWithRustCli(args.intake as Record<string, unknown>) };
			}
			if (command === 'apply_staged_intake') {
				return { ok: true, value: await this.applyStagedToSession(args.intake as Record<string, unknown>) };
			}
			if (command === 'list_state_form_blanks') {
				const jur = String(args.jurisdiction ?? '').trim().toLowerCase();
				return {
					ok: true,
					value: this.blankEntries
						.filter((entry) => entry.jurisdiction === jur)
						.map((entry) => ({ ...entry }))
				};
			}
			if (command === 'download_state_form_blank') {
				const sourceId = String(args.source_id ?? '');
				const idx = this.blankEntries.findIndex((entry) => entry.source_id === sourceId);
				if (idx < 0) {
					throw new Error(`Unknown official blank "${sourceId}"`);
				}
				const updated: E2eBlankCacheEntry = {
					...this.blankEntries[idx],
					cached: true,
					verified: true
				};
				this.blankEntries[idx] = updated;
				return { ok: true, value: { ...updated } };
			}
			return { raw: await this.process.callRaw(command, args) };
		});
		await page.addInitScript(() => {
			Object.defineProperty(window, '__TAURI_INTERNALS__', {
				value: {
					invoke: async (command: string, args: object) => {
						const envelope = await (
							window as unknown as {
								__uiDriver(
									command: string,
									args: object
								): Promise<{ raw?: string; value?: unknown }>;
							}
						).__uiDriver(command, args);
						if (typeof envelope.raw === 'string') {
							const parsed = JSON.parse(envelope.raw);
							if (parsed.error) throw new Error(parsed.error.message);
							return parsed.result;
						}
						return envelope.value;
					}
				}
			});
		});
	}

	private publicAgentSettings() {
		const hasKey = typeof this.agentSettings.api_key === 'string' && this.agentSettings.api_key.trim().length > 0;
		const ready =
			this.agentSettings.provider_id.startsWith('free:')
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
			cli_binary_override: this.agentSettings.cli_binary_override ?? null,
			configured: this.agentSettings.configured
		};
	}

	private applyAgentSettingsUpdate(update: Record<string, unknown>) {
		if (typeof update.provider_id === 'string' && update.provider_id.trim()) {
			this.agentSettings.provider_id = update.provider_id.trim();
		}
		if (typeof update.model === 'string') {
			this.agentSettings.model = update.model.trim();
		}
		if (update.clear_api_key === true) {
			delete this.agentSettings.api_key;
		} else if (typeof update.api_key === 'string' && update.api_key.trim()) {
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
		this.agentSettings.configured = true;
		return this.publicAgentSettings();
	}

	private extractWithAgent(args: Record<string, unknown>) {
		const providerId =
			typeof args.provider_id === 'string' && args.provider_id.trim()
				? args.provider_id.trim()
				: this.agentSettings.provider_id;
		const note = typeof args.prompt_note === 'string' ? args.prompt_note.trim() : '';
		const urls: Record<string, string> = {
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
					`Rules:\n` +
					`1. Return ONLY valid JSON.\n` +
					`2. NEVER include SSNs, ITINs, EINs, or taxpayer street addresses anywhere in the JSON.` +
					noteLine,
				schema_json: '{"schema_version":1,"tax_year":2025}',
				target_url: urls[providerId]
			};
		}
		throw new Error(`Provider ${providerId} requires external credentials in browser E2E mode.`);
	}

	private async validateStagedWithRustCli(intake: Record<string, unknown>): Promise<E2eValidationReport> {
		const { report } = await this.runValidateWithCli(intake);
		return report;
	}

	private async runValidateWithCli(intake: Record<string, unknown>): Promise<{
		report: E2eValidationReport;
		tempFile: string;
		snapPath: string | null;
	}> {
		this.validateSeq += 1;
		const tempFile = join(this.directory, `staged-${this.validateSeq}.json`);
		const snapPath = join(this.directory, `snapshot-${this.validateSeq}.t4a`);
		await writeFile(tempFile, JSON.stringify(intake), 'utf8');
		let hasSnap: boolean;
		try {
			await this.call('save_return', { path: snapPath, passphrase: null });
			hasSnap = true;
		} catch {
			hasSnap = false;
		}
		const cliArgs = ['intake', 'validate', tempFile, ...(hasSnap ? ['--return', snapPath] : [])];
		let stdout: string;
		try {
			const res = await execFileAsync(this.t4aBin, cliArgs, {
				cwd: resolve('..'),
				windowsHide: true
			});
			stdout = res.stdout;
		} catch (err) {
			const execErr = err as { stdout?: string; stderr?: string; message?: string };
			if (execErr.stdout && execErr.stdout.trim().startsWith('{')) {
				stdout = execErr.stdout;
			} else {
				throw new Error(execErr.stderr || execErr.message || 't4a intake validate failed', {
					cause: err
				});
			}
		}
		return {
			report: JSON.parse(stdout) as E2eValidationReport,
			tempFile,
			snapPath: hasSnap ? snapPath : null
		};
	}

	private async applyStagedToSession(intake: Record<string, unknown>) {
		const { report, tempFile, snapPath } = await this.runValidateWithCli(intake);
		if (!report.valid) {
			const first = report.issues.find(i => i.severity === 'error');
			throw new Error(first ? `${first.field}: ${first.message}` : 'Staged intake validation failed.');
		}
		if (snapPath) {
			const appliedPath = join(this.directory, `applied-${this.validateSeq}.t4a`);
			await execFileAsync(
				this.t4aBin,
				['intake', 'apply', '--return', snapPath, '--staged', tempFile, '--out', appliedPath],
				{ cwd: resolve('..'), windowsHide: true }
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
	public async close() {
		if (!this.ownsProcess) return;
		await this.process.close();
	}
}

export const test = base.extend<{ driver: Driver }, { workerProcess: UiDriverProcess }>({
	// eslint-disable-next-line no-empty-pattern -- Playwright requires object destructuring for fixture params
	workerProcess: [async ({}, use) => {
		const workerProcess = new UiDriverProcess();
		try {
			await use(workerProcess);
		} finally {
			await workerProcess.close();
		}
	}, { scope: 'worker' }],
	driver: [async ({ page, workerProcess }, use) => {
		const directory = await mkdtemp(join(tmpdir(), 't4a-ui-'));
		const driver = new Driver(directory, workerProcess);
		const errors: string[] = [];
		page.on('pageerror', error => errors.push(error.message));
		try {
			await driver.call('reset_session');
			await driver.install(page);
			await use(driver);
			expect(errors, 'Uncaught browser errors').toEqual([]);
		} finally {
			await driver.close();
			await rm(directory, { recursive: true, force: true });
		}
	}, { auto: true }]
});
export { expect };

export const group = (page: Page, id: string) => page.locator(`[id="group-${id}"]`);
export const question = (page: Page, id: string) => page.locator(`[id="q-${id}"]`);

export async function start(page: Page) {
	await page.goto('/');
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();
	await expect(question(page, 'us.taxpayer.dob')).toBeVisible();
	await expect(page.getByText('Demo data · not a tax return')).toHaveCount(0);
}

export async function openStage(page: Page, stageName: string) {
	await page.locator('.interview-sidebar').getByRole('button', { name: stageName, exact: true }).click();
}

export async function openPersonalStep(page: Page, stepLabel: string) {
	await page.getByRole('tab', { name: stepLabel, exact: true }).click();
}

export async function openTopic(page: Page, topicTitle: string) {
	const back = page.getByRole('button', { name: /^(?:← )?Back to topics$/ });
	if (await back.isVisible()) {
		if (await page.getByRole('heading', { name: topicTitle, exact: true }).isVisible()) return;
		await back.click();
	}
	await page
		.locator('.topic-card')
		.filter({ hasText: topicTitle })
		.getByRole('button', { name: /^(?:Start|Review)\s*→$/ })
		.click();
	await expect(page.getByRole('heading', { name: topicTitle, exact: true })).toBeVisible();
}

export async function openAdvancedSearch(page: Page, filter?: string) {
	await page.getByRole('button', { name: 'Search', exact: true }).click();
	const searchDialog = page.getByRole('dialog', { name: 'Search' });
	await expect(searchDialog).toBeVisible();
	if (filter !== undefined) {
		await searchDialog.getByLabel('Search tax fields, forms, and sections').fill(filter);
		const fieldOption = searchDialog.getByRole('option').filter({ hasText: filter }).first();
		await expect(fieldOption).toBeVisible();
		await fieldOption.click();
	} else {
		await searchDialog.getByRole('option', { name: /Search & Edit All Tax Fields/i }).click();
	}
	const dialog = page.getByRole('dialog', { name: 'Search all tax fields' });
	await expect(dialog).toBeVisible();
	return dialog;
}

export async function answer(page: Page, id: string, value: string) {
	const input = page.locator(`[id="input-${id}"]`);
	await input.focus();
	await input.fill(value);
	await input.blur();
	await expect(page.locator('.questions-list')).toBeEnabled();
}

export async function add(page: Page, id: string, count: number) {
	const list = group(page, id);
	const label = id === 'us.edu.student' ? 'student' : id === 'us.schc' ? 'business' : id === 'us.person' ? 'child or dependent' : id === 'us.rental.property' ? 'rental property' : 'vehicle';
	await list.getByRole('button', { name: new RegExp(`^Add (another )?${label}$`) }).click();
	await expect(list.getByRole('status').first()).toHaveText(new RegExp(`^${count} of `));
	await expect(page.locator('.questions-list')).toBeEnabled();
}

/**
 * docs/UI_GUIDELINES.md Rule 4b guard: clicking an Add / Edit record action must open a separate
 * surface — a modal dialog (`role="dialog"` + `aria-modal="true"`) or a dedicated page that replaces
 * the current view — and must NEVER expand an editor inline in the middle of the page.
 *
 * Measured, not inferred: before the click every heading/section that follows the trigger in
 * document order is tagged and its offset from the trigger recorded. If a modal opens, those
 * offsets must be unchanged (an inline editor inserted between the trigger and later content pushes
 * them down by hundreds of pixels). If no modal opens, the trigger itself must be gone (navigation).
 */
export async function expectOpensSeparateSurface(
	page: Page,
	trigger: import('@playwright/test').Locator,
	label: string,
	maxShiftPx = 4
) {
	await expect(trigger, `${label}: trigger must be visible before clicking`).toBeVisible();
	await trigger.scrollIntoViewIfNeeded();
	const before = await trigger.evaluate((el) => {
		const isScrollContainer = (n: Element) => {
			const s = getComputedStyle(n);
			return /(auto|scroll)/.test(s.overflowY) && n.scrollHeight > n.clientHeight;
		};
		let triggerScroller: Element | null = el.parentElement;
		while (triggerScroller && triggerScroller !== document.body && !isScrollContainer(triggerScroller)) {
			triggerScroller = triggerScroller.parentElement;
		}
		const triggerTop = el.getBoundingClientRect().top;
		const anchors = Array.from(
			document.querySelectorAll('h1, h2, h3, h4, section, [role="tabpanel"], [role="region"]')
		).filter(
			(node) =>
				(el.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0 &&
				!el.contains(node) &&
				!node.closest('[role="dialog"]') &&
				(node as HTMLElement).offsetParent !== null &&
				(!triggerScroller || triggerScroller === document.body || triggerScroller.contains(node))
		);
		return anchors.slice(0, 40).map((node, idx) => {
			(node as HTMLElement).dataset.t4aSurfaceAnchor = String(idx);
			return { idx, offset: node.getBoundingClientRect().top - triggerTop };
		});
	});

	await trigger.click();

	const modal = page.locator('[role="dialog"][aria-modal="true"]');
	await expect
		.poll(
			async () =>
				(await modal.first().isVisible().catch(() => false)) ||
				!(await trigger.isVisible().catch(() => false)),
			{ message: `${label}: must open a modal dialog or a dedicated page, not expand inline` }
		)
		.toBe(true);

	if (await modal.first().isVisible().catch(() => false)) {
		const shifts = await trigger.evaluate((el, snapshot) => {
			const triggerTop = el.getBoundingClientRect().top;
			const moved: string[] = [];
			for (const { idx, offset } of snapshot) {
				const node = document.querySelector(`[data-t4a-surface-anchor="${idx}"]`);
				if (!node) continue;
				const delta = node.getBoundingClientRect().top - triggerTop - offset;
				moved.push(`${node.tagName.toLowerCase()}#${idx} "${(node.textContent ?? '').trim().slice(0, 48)}": ${Math.round(delta)}px`);
			}
			return moved;
		}, before);
		const offenders = shifts.filter((line) => Math.abs(Number(line.match(/(-?\d+)px$/)?.[1] ?? 0)) > maxShiftPx);
		expect(
			offenders,
			`${label}: opening the editor pushed later page content down — an inline expansion behind the modal`
		).toEqual([]);
	}
	await page.evaluate(() => {
		for (const node of document.querySelectorAll('[data-t4a-surface-anchor]')) {
			delete (node as HTMLElement).dataset.t4aSurfaceAnchor;
		}
	});
}
