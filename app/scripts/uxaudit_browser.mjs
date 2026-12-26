#!/usr/bin/env node
/**
 * uxaudit_browser.mjs — Persistent headless Chromium CLI backed by real Rust `ui_driver`.
 *
 * Modeled on interactive playtest browser helpers: stays alive between shell invocations
 * over an ephemeral CDP port recorded in `UXAUDIT_STATE_FILE` (safe for parallel workers).
 *
 * Usage:
 *   node app/scripts/uxaudit_browser.mjs start [--headed] [--mobile] [--build]
 *   node app/scripts/uxaudit_browser.mjs start-return [--year 2025] [--states ca,ny]
 *   node app/scripts/uxaudit_browser.mjs tab <welcome|interview|documents|forms|review|export>
 *   node app/scripts/uxaudit_browser.mjs stage <personal|income|deductions|other|state>
 *   node app/scripts/uxaudit_browser.mjs step <1|2|3|4>
 *   node app/scripts/uxaudit_browser.mjs topic "<title substring>"
 *   node app/scripts/uxaudit_browser.mjs radio <factId> "<optionLabel>"
 *   node app/scripts/uxaudit_browser.mjs fill "<selector>" "<value>"
 *   node app/scripts/uxaudit_browser.mjs click "<selectorOrText>"
 *   node app/scripts/uxaudit_browser.mjs text [selector]
 *   node app/scripts/uxaudit_browser.mjs probe [--axe]
 *   node app/scripts/uxaudit_browser.mjs axe
 *   node app/scripts/uxaudit_browser.mjs shot <outPath> [--full]
 *   node app/scripts/uxaudit_browser.mjs eval "<js>"
 *   node app/scripts/uxaudit_browser.mjs goto <urlOrPath>
 *   node app/scripts/uxaudit_browser.mjs status
 *   node app/scripts/uxaudit_browser.mjs stop
 */
import AxeBuilder from '@axe-core/playwright';
import { chromium } from '@playwright/test';
import { spawn } from 'node:child_process';
import { existsSync } from 'node:fs';
import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import http from 'node:http';
import net from 'node:net';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
	REPO_ROOT,
	UxAuditDriver,
	ensureArtifacts,
	getChromiumLaunchOptions,
	getDaemonSpawnOptions,
	safeChromiumExecutablePath,
	startStaticServer
} from './uxaudit_driver.mjs';
import { analyzeDomProbe, collectDomProbe, summarizeAxeViolations } from './uxaudit_probe.mjs';

const THIS_FILE = fileURLToPath(import.meta.url);
const STATE_FILE = process.env.UXAUDIT_STATE_FILE
	? resolve(REPO_ROOT, process.env.UXAUDIT_STATE_FILE)
	: resolve(REPO_ROOT, 'app/test-results/uxaudit/browser_state.json');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const die = (msg) => {
	console.error(msg);
	process.exit(1);
};

function getFlagValue(args, name) {
	const idx = args.indexOf(name);
	return idx >= 0 && idx + 1 < args.length ? args[idx + 1] : undefined;
}

async function allocateFreePort() {
	return new Promise((resolvePort, rejectPort) => {
		const srv = net.createServer();
		srv.once('error', rejectPort);
		srv.listen(0, '127.0.0.1', () => {
			const addr = srv.address();
			const port = typeof addr === 'object' && addr ? addr.port : 0;
			srv.close(() => resolvePort(port));
		});
	});
}

async function runDaemon(args) {
	const headed = args.includes('--headed');
	const mobile = args.includes('--mobile');
	const build = args.includes('--build');
	const skipEnsure = args.includes('--skip-ensure');
	const viewport = mobile ? { width: 390, height: 844 } : { width: 1480, height: 960 };

	if (!skipEnsure) {
		await ensureArtifacts({ forceBuild: build });
	}
	const server = await startStaticServer();
	const driver = await UxAuditDriver.create();
	const cdpPort = await allocateFreePort();

	const browser = await chromium.launch(
		getChromiumLaunchOptions({
			headed,
			args: [`--remote-debugging-port=${cdpPort}`],
			executablePath: safeChromiumExecutablePath(chromium)
		})
	);
	const context = await browser.newContext({ viewport });
	const page = await context.newPage();

	const pageErrors = [];
	const consoleErrors = [];
	page.on('pageerror', (err) => pageErrors.push(err.message));
	page.on('console', (msg) => {
		if (msg.type() === 'error') consoleErrors.push(msg.text());
	});
	page.on('dialog', (d) => d.accept().catch(() => {}));

	await driver.install(page);
	await page.goto(server.url);
	await page.waitForLoadState('domcontentloaded').catch(() => {});

	const controlServer = http.createServer(async (req, res) => {
		if (req.url === '/status') {
			res.writeHead(200, { 'Content-Type': 'application/json' });
			res.end(
				JSON.stringify({
					ok: true,
					url: page.url(),
					pageErrors: pageErrors.length,
					consoleErrors: consoleErrors.length
				})
			);
			return;
		}
		if (req.url === '/errors') {
			res.writeHead(200, { 'Content-Type': 'application/json' });
			res.end(JSON.stringify({ pageErrors, consoleErrors }));
			return;
		}
		if (req.url === '/shutdown') {
			res.writeHead(200, { 'Content-Type': 'application/json' });
			res.end(JSON.stringify({ ok: true }));
			setImmediate(async () => {
				await browser.close().catch(() => {});
				await driver.close().catch(() => {});
				await server.close().catch(() => {});
				controlServer.close(() => process.exit(0));
			});
			return;
		}
		res.writeHead(404);
		res.end('Not found');
	});

	await new Promise((resListen) => controlServer.listen(0, '127.0.0.1', resListen));
	const ctrlAddr = controlServer.address();
	const controlUrl = `http://127.0.0.1:${typeof ctrlAddr === 'object' && ctrlAddr ? ctrlAddr.port : 0}`;

	await mkdir(dirname(STATE_FILE), { recursive: true });
	await writeFile(
		STATE_FILE,
		JSON.stringify(
			{
				pid: process.pid,
				baseUrl: server.url,
				cdpUrl: `http://127.0.0.1:${cdpPort}`,
				controlUrl,
				viewport,
				startedAt: new Date().toISOString()
			},
			null,
			2
		),
		'utf8'
	);

	process.on('unhandledRejection', () => {});
	await new Promise(() => {});
}

async function readState() {
	if (!existsSync(STATE_FILE)) {
		die(`No uxaudit browser running (${STATE_FILE} missing). Run:\n  node app/scripts/uxaudit_browser.mjs start`);
	}
	return JSON.parse(await readFile(STATE_FILE, 'utf8'));
}

async function connect() {
	const state = await readState();
	let browser;
	try {
		browser = await chromium.connectOverCDP(state.cdpUrl);
	} catch {
		die(`Could not connect to Chromium at ${state.cdpUrl}. Run "stop" then "start".`);
	}
	const context = browser.contexts()[0];
	const page = context.pages()[0] ?? (await context.newPage());
	return { browser, page, state };
}

async function settle(page, ms = 160) {
	await page.waitForLoadState('domcontentloaded').catch(() => {});
	await page.waitForTimeout(ms);
	await page
		.waitForFunction(() => {
			const fs = document.querySelector('.questions-list');
			return !fs || !fs.hasAttribute('disabled');
		}, { timeout: 8000 })
		.catch(() => {});
}

async function cmdStart(args) {
	if (existsSync(STATE_FILE)) {
		const existing = JSON.parse(await readFile(STATE_FILE, 'utf8'));
		try {
			const r = await fetch(`${existing.controlUrl}/status`);
			if (r.ok) {
				console.log(`uxaudit browser already running (pid ${existing.pid}, base ${existing.baseUrl})`);
				return;
			}
		} catch {
			await rm(STATE_FILE, { force: true }).catch(() => {});
		}
	}

	await ensureArtifacts({ forceBuild: args.includes('--build') });

	const daemonArgs = args.filter((a) => a !== '--build');
	const childArgs = [THIS_FILE, '--daemon', '--skip-ensure', ...daemonArgs];
	const child = spawn(process.execPath, childArgs, getDaemonSpawnOptions(REPO_ROOT));
	child.unref();

	const deadline = Date.now() + 25_000;
	while (Date.now() < deadline) {
		if (existsSync(STATE_FILE)) {
			try {
				const st = JSON.parse(await readFile(STATE_FILE, 'utf8'));
				const res = await fetch(`${st.controlUrl}/status`);
				if (res.ok) {
					console.log(`uxaudit browser started: ${st.baseUrl} (cdp ${st.cdpUrl}, viewport ${st.viewport.width}x${st.viewport.height})`);
					return;
				}
			} catch {
				// wait for readiness
			}
		}
		await sleep(250);
	}
	die('Timed out waiting for uxaudit browser daemon to start.');
}

async function cmdStop() {
	if (!existsSync(STATE_FILE)) {
		console.log('No uxaudit browser state file found; already stopped.');
		return;
	}
	const state = JSON.parse(await readFile(STATE_FILE, 'utf8'));
	try {
		await fetch(`${state.controlUrl}/shutdown`);
		await sleep(400);
	} catch {
		// daemon may have exited already
	}
	await rm(STATE_FILE, { force: true }).catch(() => {});
	console.log('uxaudit browser stopped.');
}

async function main() {
	const [, , verb, ...args] = process.argv;
	if (!verb) {
		die('Missing verb. Try: start, start-return, tab, stage, step, topic, radio, fill, click, text, probe, shot, eval, status, stop');
	}
	if (verb === '--daemon') {
		await runDaemon(args);
		return;
	}
	if (verb === 'start') {
		await cmdStart(args);
		return;
	}
	if (verb === 'stop') {
		await cmdStop();
		return;
	}
	if (verb === 'status') {
		const state = await readState();
		const res = await fetch(`${state.controlUrl}/status`);
		const body = await res.json();
		console.log(JSON.stringify({ ...state, ...body }, null, 2));
		return;
	}

	const { browser, page, state } = await connect();
	try {
		if (verb === 'goto') {
			const target = args[0] || '/';
			const url = target.startsWith('http') ? target : `${state.baseUrl}${target.startsWith('/') ? target : '/' + target}`;
			await page.goto(url);
			await settle(page, 220);
			console.log(`Navigated to ${page.url()}`);
		} else if (verb === 'start-return') {
			const year = getFlagValue(args, '--year') || '2025';
			const statesRaw = getFlagValue(args, '--states');
			await page.goto(state.baseUrl);
			await settle(page, 220);
			await page.locator('#tax-year-select').selectOption(year);
			if (statesRaw !== undefined) {
				const wanted = new Set(
					statesRaw
						.split(',')
						.map((s) => s.trim().toLowerCase())
						.filter(Boolean)
				);
				// Clear CA if not requested
				const removeCa = page.getByRole('button', { name: 'Remove California' });
				if (!wanted.has('ca') && (await removeCa.isVisible().catch(() => false))) {
					await removeCa.click();
				}
				for (const code of wanted) {
					await page.locator('#jur-search').fill(code);
					const cb = page.locator(`#jur-${code}`);
					if ((await cb.count()) > 0 && !(await cb.isChecked())) {
						await cb.check();
					}
				}
				await page.locator('#jur-search').fill('');
			}
			await page.getByRole('button', { name: `Start ${year} Return →` }).click();
			await settle(page, 300);
			console.log(`Started TY${year} return`);
		} else if (verb === 'tab') {
			const target = (args[0] || '').toLowerCase();
			const map = {
				welcome: 'Start / Open',
				interview: 'Guided Interview',
				documents: 'Tax Documents',
				forms: 'Forms View',
				review: /Review & Audit/,
				export: 'Export PDF'
			};
			const label = map[target] ?? args.join(' ');
			await page
				.getByRole('navigation', { name: 'Main Navigation' })
				.getByRole('button', { name: label, exact: typeof label === 'string' })
				.click();
			await settle(page, 220);
			console.log(`Opened tab ${target}`);
		} else if (verb === 'stage') {
			const target = (args[0] || '').toLowerCase();
			const map = {
				personal: 'Personal & Family',
				income: 'Wages & Income',
				deductions: 'Deductions & Credits',
				other: 'Other Taxes',
				ca: 'California',
				california: 'California',
				ny: 'New York',
				new_york: 'New York'
			};
			const label = map[target] ?? args.join(' ');
			await page.locator('.interview-sidebar').getByRole('button', { name: label, exact: true }).click();
			await settle(page, 220);
			console.log(`Opened stage ${label}`);
		} else if (verb === 'step') {
			const num = args[0];
			const stepMap = {
				'1': '1. About You',
				'2': '2. Life Events',
				'3': '3. Family & Dependents',
				'4': '4. Filing Status'
			};
			const label = stepMap[num] ?? args.join(' ');
			await page.getByRole('tab', { name: label, exact: true }).click();
			await settle(page, 220);
			console.log(`Opened step ${label}`);
		} else if (verb === 'topic') {
			const title = args.join(' ');
			const card = page.locator('.topic-card').filter({ hasText: title }).first();
			await card.getByRole('button').first().click();
			await settle(page, 220);
			console.log(`Opened topic matching "${title}"`);
		} else if (verb === 'radio') {
			const [factId, ...labelParts] = args;
			const label = labelParts.join(' ');
			await page.locator(`[id="q-${factId}"]`).getByRole('radio', { name: label, exact: true }).click();
			await settle(page, 220);
			console.log(`Selected "${label}" on ${factId}`);
		} else if (verb === 'fill') {
			const [selector, ...valParts] = args;
			const loc = page.locator(selector).first();
			await loc.fill(valParts.join(' '));
			await loc.blur().catch(() => {});
			await settle(page, 200);
			console.log(`Filled ${selector}`);
		} else if (verb === 'click') {
			const target = args.join(' ');
			if (/^[#.\[]/.test(target)) {
				await page.locator(target).first().click();
			} else {
				await page.getByRole('button', { name: target }).first().click();
			}
			await settle(page, 220);
			console.log(`Clicked ${target}`);
		} else if (verb === 'text') {
			const sel = args[0] || 'body';
			const txt = await page.locator(sel).first().innerText();
			console.log(txt);
		} else if (verb === 'probe') {
			const withAxe = args.includes('--axe');
			await page.evaluate(() => document.fonts?.ready).catch(() => {});
			const errRes = await fetch(`${state.controlUrl}/errors`).then((r) => r.json()).catch(() => ({ pageErrors: [], consoleErrors: [] }));
			const raw = await page.evaluate(collectDomProbe);
			const axeSummary = withAxe
				? summarizeAxeViolations(
						await new AxeBuilder({ page })
							.withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
							.analyze()
					)
				: null;
			const analyzed = analyzeDomProbe(raw, { ...errRes, axeSummary });
			console.log(JSON.stringify(analyzed, null, 2));
		} else if (verb === 'axe') {
			const res = await new AxeBuilder({ page })
				.withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
				.analyze();
			console.log(JSON.stringify(summarizeAxeViolations(res), null, 2));
		} else if (verb === 'shot') {
			const full = args.includes('--full');
			const outArg = args.find((a) => !a.startsWith('--'));
			if (!outArg) die('Usage: shot <outPath> [--full]');
			const outPath = resolve(REPO_ROOT, outArg);
			await mkdir(dirname(outPath), { recursive: true });
			await page.screenshot({ path: outPath, fullPage: full });
			console.log(`Saved screenshot to ${outPath}`);
		} else if (verb === 'eval') {
			const code = args.join(' ');
			const result = await page.evaluate((src) => eval(src), code);
			console.log(JSON.stringify(result, null, 2));
		} else {
			die(`Unknown verb "${verb}"`);
		}
	} finally {
		await browser.close().catch(() => {});
	}
}

main().catch((err) => {
	console.error(err.message || err);
	process.exit(1);
});
