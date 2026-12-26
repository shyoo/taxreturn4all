#!/usr/bin/env node
/**
 * uxaudit_sweep.mjs — Automated multi-persona Playwright visual + DOM UX sweep for Tax Return 4 All.
 *
 * Backs the Svelte app with the real Rust `ui_driver` + `t4a` CLI on an ephemeral `127.0.0.1:0`
 * static server so parallel delegated workers never collide on ports.
 *
 * Outputs (under gitignored app/test-results/uxaudit/ by default):
 *   <out>/shots/<screen_id>.png
 *   <out>/shots/<screen_id>_full.png (when scrollable)
 *   <out>/manifest.json
 *   <out>/sheet.md
 */
import AxeBuilder from '@axe-core/playwright';
import { chromium } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import { join, relative, resolve } from 'node:path';
import {
	REPO_ROOT,
	UxAuditDriver,
	ensureArtifacts,
	getChromiumLaunchOptions,
	safeChromiumExecutablePath,
	startStaticServer
} from './uxaudit_driver.mjs';
import { analyzeDomProbe, collectDomProbe, summarizeAxeViolations } from './uxaudit_probe.mjs';

const VALID_SCOPES = new Set([
	'all',
	'welcome',
	'personal',
	'income',
	'deductions',
	'other',
	'state',
	'documents',
	'forms',
	'review',
	'export',
	'personas',
	'dark',
	'mobile'
]);

function parseArgs(argv) {
	let scope = 'all';
	let out = 'app/test-results/uxaudit/latest';
	let build = false;
	let headed = false;
	for (let i = 0; i < argv.length; i += 1) {
		const arg = argv[i];
		if (arg === '--scope' && argv[i + 1]) {
			scope = argv[++i].toLowerCase();
		} else if (arg === '--out' && argv[i + 1]) {
			out = argv[++i];
		} else if (arg === '--build') {
			build = true;
		} else if (arg === '--headed') {
			headed = true;
		}
	}
	if (!VALID_SCOPES.has(scope)) {
		throw new Error(`Invalid --scope "${scope}". Expected one of: ${[...VALID_SCOPES].join(', ')}`);
	}
	return {
		scope,
		outDir: resolve(REPO_ROOT, out),
		build,
		headed
	};
}

const wants = (scope, target) => scope === 'all' || scope === target;

async function settle(page, ms = 180) {
	await page.waitForLoadState('domcontentloaded').catch(() => {});
	await page.evaluate(() => document.fonts?.ready).catch(() => {});
	await page.evaluate(
		() =>
			new Promise((r) =>
				requestAnimationFrame(() => requestAnimationFrame(r))
			)
	);
	await page.waitForTimeout(ms);
	// If Interview fieldset is temporarily disabled while recomputing, wait for it to re-enable.
	const fieldset = page.locator('.questions-list');
	if ((await fieldset.count()) > 0) {
		await fieldset.waitFor({ state: 'visible', timeout: 5000 }).catch(() => {});
		await page
			.waitForFunction(() => {
				const fs = document.querySelector('.questions-list');
				return !fs || !fs.hasAttribute('disabled');
			}, { timeout: 10000 })
			.catch(() => {});
	}
	await page.waitForTimeout(120);
}

async function captureScreen(ctx, { id, group, title, persona }) {
	const { page, shotsDir, records, pageErrors, consoleErrors } = ctx;
	await settle(page);

	const errorsBeforePage = pageErrors.splice(0);
	const errorsBeforeConsole = consoleErrors.splice(0);

	const rawProbe = await page.evaluate(collectDomProbe);
	let axeSummary = null;
	try {
		const axeRes = await new AxeBuilder({ page })
			.withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
			.analyze();
		axeSummary = summarizeAxeViolations(axeRes);
	} catch (err) {
		axeSummary = {
			total: 0,
			critical: 0,
			serious: 0,
			moderate: 0,
			minor: 0,
			error: String(err?.message ?? err),
			violations: []
		};
	}
	const analyzed = analyzeDomProbe(rawProbe, {
		pageErrors: errorsBeforePage,
		consoleErrors: errorsBeforeConsole,
		axeSummary
	});

	const viewportPath = join(shotsDir, `${id}.png`);
	await page.screenshot({ path: viewportPath, fullPage: false });

	let fullScreenshotPath = null;
	if (analyzed.scrollHeight > analyzed.viewport.height + 60) {
		const fullPath = join(shotsDir, `${id}_full.png`);
		await page.screenshot({ path: fullPath, fullPage: true });
		fullScreenshotPath = relative(REPO_ROOT, fullPath).replace(/\\/g, '/');
	}

	const record = {
		id,
		group,
		title,
		persona,
		screenshotPath: relative(REPO_ROOT, viewportPath).replace(/\\/g, '/'),
		fullScreenshotPath,
		pageErrors: errorsBeforePage,
		consoleErrors: errorsBeforeConsole,
		autoFlags: analyzed.autoFlags,
		uxSignals: analyzed.uxSignals,
		axe: axeSummary,
		probe: analyzed
	};
	records.push(record);
	const axeTag =
		axeSummary && axeSummary.total > 0
			? ` axe(c=${axeSummary.critical},s=${axeSummary.serious},m=${axeSummary.moderate})`
			: ' axe(0)';
	const flagSummary = analyzed.autoFlags.length ? ` [${analyzed.autoFlags.join('; ')}]` : ' [clean]';
	console.log(`captured ${id} (${analyzed.viewport.width}x${analyzed.viewport.height})${axeTag}${flagSummary}`);
}

async function startReturnFromWelcome(page, year = 2025) {
	await page.locator('#tax-year-select').selectOption(String(year));
	await page.getByRole('button', { name: `Start ${year} Return →` }).click();
	await page.locator('.interview-sidebar').waitFor({ state: 'visible', timeout: 15000 });
	await settle(page, 250);
}

async function openTab(page, tabNameOrRegex) {
	const tab = page
		.getByRole('navigation', { name: 'Main Navigation' })
		.getByRole('button', {
			name: tabNameOrRegex,
			exact: typeof tabNameOrRegex === 'string'
		});
	await tab.click();
	await settle(page, 220);
}

async function openStage(page, stageLabel) {
	await page.locator('.interview-sidebar').getByRole('button', { name: stageLabel, exact: true }).click();
	await settle(page, 220);
}

async function openPersonalStep(page, stepLabel) {
	await page.getByRole('tab', { name: stepLabel, exact: true }).click();
	await settle(page, 220);
}

async function chooseRadio(page, factId, label) {
	const q = page.locator(`[id="q-${factId}"]`);
	await q.waitFor({ state: 'visible', timeout: 10000 });
	const radio = q.getByRole('radio', { name: label, exact: true });
	await radio.click();
	await settle(page, 250);
}

async function openTopic(page, topicTitle) {
	const back = page.getByRole('button', { name: /Back to topics/i });
	if (await back.isVisible().catch(() => false)) {
		if (await page.getByRole('heading', { name: topicTitle, exact: true }).isVisible().catch(() => false)) {
			return;
		}
		await back.click();
		await settle(page, 180);
	}
	const card = page.locator('.topic-card').filter({ hasText: topicTitle }).first();
	await card.waitFor({ state: 'visible', timeout: 10000 });
	await card.getByRole('button').first().click();
	await page.getByRole('heading', { name: topicTitle, exact: true }).waitFor({ state: 'visible', timeout: 10000 });
	await settle(page, 220);
}

async function seedPopulatedMfjPersona(driver) {
	await driver.call('new_return', { tax_year: 2025, states: ['ca'] });
	const facts = {
		'id.taxpayer.name.first': 'Jordan',
		'id.taxpayer.name.last': 'Taylor',
		'id.taxpayer.ssn': '900-00-0001', // pii-ok: synthetic test SSN
		'id.taxpayer.street': '100 Main St',
		'id.taxpayer.city': 'Sacramento',
		'id.taxpayer.state': 'CA',
		'id.taxpayer.zip': '95814',
		'us.taxpayer.dob': { date: '1986-04-12' },
		'us.taxpayer.marital_status_dec31': 'married',
		'us.spouse.dob': { date: '1988-09-20' },
		'id.spouse.name.first': 'Casey',
		'id.spouse.name.last': 'Taylor',
		'id.spouse.ssn': '900-00-0002', // pii-ok: synthetic test SSN
		'us.filing_status': 'mfj',
		'ca.filing_status': 'mfj',
		'us.eic.opt_out': true
	};
	for (const [id, value] of Object.entries(facts)) {
		await driver.call('set_fact', { id, value });
	}
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: {
			c: 'Summit Civic Systems',
			b: '00-0000001', // pii-ok: synthetic test EIN
			'1': '92000.00',
			'2': '11400.00',
			'15': 'CA',
			'16': '92000.00',
			'17': '4100.00'
		}
	});
	await driver.call('add_document', {
		kind: '1099-int',
		owner: 'taxpayer',
		data: {
			payer_name: 'Golden State Credit Union',
			'1': '1250.00'
		}
	});
}

async function loadDriverReturn(driver, page, serverUrl) {
	await driver.call('save_return', { path: driver.savePath, passphrase: null });
	await page.goto(serverUrl);
	await settle(page, 220);
	await page.locator('#file-path-input').fill(driver.savePath);
	await page.getByRole('button', { name: 'Open Return File', exact: true }).click();
	await page.locator('.interview-sidebar').waitFor({ state: 'visible', timeout: 15000 });
	await settle(page, 250);
}

async function openDocumentsSection(page, sectionLabel) {
	await openTab(page, 'Tax Documents');
	const sidebar = page.locator('.documents-sidebar');
	const btn = sidebar.getByRole('button', { name: sectionLabel, exact: true });
	if (await btn.isVisible().catch(() => false)) {
		await btn.click();
		await settle(page, 200);
	}
}

async function openDocEditorByText(page, textSubstring) {
	const row = page.locator('.added-doc-card').filter({ hasText: textSubstring }).first();
	await row.waitFor({ state: 'visible', timeout: 10000 });
	await row.getByRole('button', { name: 'Edit', exact: true }).click();
	await settle(page, 250);
}

function buildContactSheetMarkdown(manifest) {
	const totalAxeCrit = manifest.screens.reduce((acc, s) => acc + (s.axe?.critical ?? 0), 0);
	const totalAxeSer = manifest.screens.reduce((acc, s) => acc + (s.axe?.serious ?? 0), 0);
	const screensWithSignals = manifest.screens.filter((s) => (s.uxSignals?.length ?? 0) > 0).length;
	const lines = [
		`# Tax Return 4 All UX Audit Contact Sheet (${manifest.generatedAt})`,
		'',
		`- **Scope:** \`${manifest.scope}\``,
		`- **Screens Captured:** ${manifest.screens.length}`,
		`- **Screens with Auto-Flags:** ${manifest.screens.filter((s) => s.autoFlags.length > 0).length}`,
		`- **Screens with UX / AI-Slop Signals:** ${screensWithSignals}`,
		`- **WCAG Axe Totals (across screens):** critical=${totalAxeCrit}, serious=${totalAxeSer}`,
		'',
		'## Summary Index',
		'',
		'| # | Screen ID | Viewport | Active Tab / Section | Badges / Errors | Axe WCAG | Auto-Flags | Screenshot |',
		'| --- | --- | --- | --- | --- | --- | --- | --- |'
	];

	manifest.screens.forEach((s, idx) => {
		const p = s.probe;
		const flags = s.autoFlags.length ? s.autoFlags.join('<br>') : 'clean';
		const axeTxt =
			s.axe && s.axe.total > 0
				? `c:${s.axe.critical} s:${s.axe.serious} m:${s.axe.moderate}`
				: '0';
		const shot = s.fullScreenshotPath
			? `\`${s.screenshotPath}\`<br>(full: \`${s.fullScreenshotPath}\`)`
			: `\`${s.screenshotPath}\``;
		lines.push(
			`| ${idx + 1} | \`${s.id}\` | ${p.viewport.width}×${p.viewport.height} | ${p.breadcrumb || p.activeTab} | badge:${p.reviewBadgeCount} err:${s.pageErrors.length + s.consoleErrors.length} | ${axeTxt} | ${flags} | ${shot} |`
		);
	});

	lines.push('', '## Detailed Screen Snapshots & DOM Probes', '');

	for (const s of manifest.screens) {
		const p = s.probe;
		lines.push(`### ${s.id} — ${s.title}`);
		lines.push(`- **Group:** ${s.group} | **Persona:** ${s.persona}`);
		lines.push(`- **Screenshot:** \`${s.screenshotPath}\`${s.fullScreenshotPath ? ` (full-page: \`${s.fullScreenshotPath}\`)` : ''}`);
		lines.push(`- **Breadcrumb:** ${p.breadcrumb || '(none)'} | **Refund Meter:** ${p.refundMeterText || '(none)'}`);
		lines.push(`- **Metrics:** overflow=${p.horizontalOverflowPx}px, scrollH=${p.scrollHeight}px, inputs=${p.inputCount}, buttons=${p.buttonCount} (disabled=${p.disabledButtonCount}), clipped=${p.clippedElements.length}, overlapping=${p.overlappingInteractive.length}, dupLabels=${p.duplicateLabels.length}, rawLeaks=${p.rawFactIdLeaks.length}, reviewBadge=${p.reviewBadgeCount}`);
		lines.push(`- **Auto-Flags:** ${s.autoFlags.length ? s.autoFlags.join('; ') : 'None'}`);
		if (s.uxSignals?.length) {
			lines.push(`- **UX / AI-Slop Signals:** ${s.uxSignals.join('; ')}`);
		}
		if (s.axe?.violations?.length) {
			const topAxe = s.axe.violations
				.slice(0, 6)
				.map((v) => `\`${v.id}\` (${v.impact}, ${v.nodesCount} nodes: ${v.help})`)
				.join('; ');
			lines.push(`- **Axe WCAG Violations (${s.axe.total}):** ${topAxe}`);
		}
		if (p.nestedBorderedCards?.length) {
			lines.push(`- **Nested Bordered Cards:** ${p.nestedBorderedCards.map((c) => `${c.outer} > ${c.inner}`).slice(0, 5).join(', ')}`);
		}
		if (p.unloadedDesignFonts?.length) {
			lines.push(`- **Unloaded Design Fonts:** ${p.unloadedDesignFonts.join(', ')}`);
		}
		if (p.monospaceCurrencyNodes?.length) {
			lines.push(`- **Currency Typography Issues:** ${p.monospaceCurrencyNodes.map((n) => `${n.cls}[${n.reason}]`).slice(0, 5).join(', ')}`);
		}
		if (p.noisyRowDestructiveButtons?.length) {
			lines.push(`- **Noisy Row Destructive Buttons:** ${p.noisyRowDestructiveButtons.map((b) => `${b.label}(${b.backgroundColor})`).slice(0, 5).join(', ')}`);
		}
		if (p.heavyHeadingWeights?.length) {
			lines.push(`- **Heavy Heading Weights (>=800):** ${p.heavyHeadingWeights.map((h) => `"${h.text}"(${h.fontWeight})`).slice(0, 5).join(', ')}`);
		}
		if (p.jargonWithoutHelp?.length) {
			lines.push(`- **Jargon Without Help:** ${p.jargonWithoutHelp.map((j) => `\`${j.term}\` in "${j.label}"`).slice(0, 5).join('; ')}`);
		}
		if (p.placeholderOnlyInputs?.length) {
			lines.push(`- **Placeholder-Only Inputs:** ${p.placeholderOnlyInputs.map((i) => `"${i.placeholder}" (#${i.id})`).slice(0, 5).join(', ')}`);
		}
		if (p.visibleHeadings.length) {
			lines.push(`- **Headings:** ${p.visibleHeadings.join(' · ')}`);
		}
		if (p.questionLabels.length) {
			lines.push(`- **Visible Question Labels (${p.questionLabels.length}):** ${p.questionLabels.slice(0, 14).join(' | ')}${p.questionLabels.length > 14 ? ' | ...' : ''}`);
		}
		if (p.duplicateLabels.length) {
			lines.push(`- **Duplicate Labels:** ${p.duplicateLabels.map((d) => `"${d.label}"×${d.count}`).join(', ')}`);
		}
		if (p.rawFactIdLeaks.length) {
			lines.push(`- **Raw Fact/Snake Leaks:** ${p.rawFactIdLeaks.map((l) => `\`${l.token}\` in "${l.sample}"`).join('; ')}`);
		}
		if (p.clippedElements.length) {
			lines.push(`- **Clipped Elements:** ${JSON.stringify(p.clippedElements)}`);
		}
		if (p.overlappingInteractive.length) {
			lines.push(`- **Overlapping Interactive:** ${JSON.stringify(p.overlappingInteractive)}`);
		}
		if (p.diagnostics.length) {
			lines.push(`- **Diagnostics (${p.diagnostics.length}):** ${p.diagnostics.slice(0, 6).join(' | ')}`);
		}
		lines.push('');
	}

	return lines.join('\n');
}

async function main() {
	const { scope, outDir, build, headed } = parseArgs(process.argv.slice(2));
	const shotsDir = join(outDir, 'shots');
	await mkdir(shotsDir, { recursive: true });

	await ensureArtifacts({ forceBuild: build });
	const server = await startStaticServer();
	const driver = await UxAuditDriver.create();
	const browser = await chromium.launch(
		getChromiumLaunchOptions({
			headed,
			executablePath: safeChromiumExecutablePath(chromium)
		})
	);

	const pageErrors = [];
	const consoleErrors = [];
	const records = [];

	try {
		const context = await browser.newContext({ viewport: { width: 1480, height: 960 } });
		const page = await context.newPage();
		page.on('pageerror', (err) => pageErrors.push(err.message));
		page.on('console', (msg) => {
			if (msg.type() === 'error') consoleErrors.push(msg.text());
		});
		await driver.install(page);

		const ctx = { page, shotsDir, records, pageErrors, consoleErrors };

		// 1. Welcome views
		if (wants(scope, 'welcome')) {
			await page.goto(server.url);
			await settle(page, 300);
			await captureScreen(ctx, {
				id: '01_welcome_ty2025',
				group: 'welcome',
				title: 'Welcome Screen (TY2025 Primary + US & CA)',
				persona: 'Fresh launch'
			});

			await page.locator('#tax-year-select').selectOption('2026');
			await settle(page, 300);
			await captureScreen(ctx, {
				id: '02_welcome_ty2026',
				group: 'welcome',
				title: 'Welcome Screen (TY2026 Early Preview + Jurisdictions)',
				persona: 'Fresh launch TY2026 selected'
			});
			await page.locator('#tax-year-select').selectOption('2025');
			await settle(page, 200);
		}

		// 2. Personal Wizard (Steps 1-4 across Single, Married, Deceased toggle, Family, MFJ, MFS)
		if (wants(scope, 'personal') || wants(scope, 'review')) {
			await page.goto(server.url);
			await settle(page, 250);
			await startReturnFromWelcome(page, 2025);

			if (wants(scope, 'review')) {
				await openTab(page, /Review & Audit/);
				await captureScreen(ctx, {
					id: '29_review_blank',
					group: 'review',
					title: 'Review & Audit on Fresh Blank US+CA Return',
					persona: 'Blank TY2025 US+CA'
				});
				if (wants(scope, 'personal')) {
					await openTab(page, 'Guided Interview');
				}
			}

			if (wants(scope, 'personal')) {
				await openStage(page, 'Personal & Family');
				await openPersonalStep(page, '1. About You');
				await captureScreen(ctx, {
					id: '03_personal_step1_about_you',
					group: 'personal',
					title: 'Personal Wizard Step 1: About You',
					persona: 'Blank TY2025 US+CA'
				});

				await openPersonalStep(page, '2. Life Events');
				await chooseRadio(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
				await captureScreen(ctx, {
					id: '04_personal_step2_single',
					group: 'personal',
					title: 'Personal Wizard Step 2: Life Events (Unmarried or Legally Separated)',
					persona: 'Unmarried TY2025 US+CA'
				});

				await chooseRadio(page, 'us.taxpayer.marital_status_dec31', 'Married');
				await captureScreen(ctx, {
					id: '05_personal_step2_married',
					group: 'personal',
					title: 'Personal Wizard Step 2: Life Events (Married, Death Toggle Unchecked)',
					persona: 'Married TY2025 US+CA'
				});

				const deceasedToggle = page.locator('#toggle-deceased-events');
				if ((await deceasedToggle.count()) > 0) {
					await deceasedToggle.check();
					await settle(page, 180);
				}
				await captureScreen(ctx, {
					id: '06_personal_step2_married_deceased',
					group: 'personal',
					title: 'Personal Wizard Step 2: Life Events (Deceased Opt-in Checked)',
					persona: 'Married + Deceased Opt-in'
				});
				if ((await deceasedToggle.count()) > 0) {
					await deceasedToggle.uncheck();
					await settle(page, 180);
				}

				await openPersonalStep(page, '3. Family & Dependents');
				const addPersonBtn = page.getByRole('button', { name: /Add (child or dependent|household person)/i });
				if ((await addPersonBtn.count()) > 0) {
					await addPersonBtn.click();
					await settle(page, 250);
				}
				await captureScreen(ctx, {
					id: '07_personal_step3_family',
					group: 'personal',
					title: 'Personal Wizard Step 3: Family & Dependents (1 Person Added)',
					persona: 'Married + 1 Dependent'
				});

				await openPersonalStep(page, '4. Filing Status');
				await chooseRadio(page, 'us.filing_status', 'Married filing jointly');
				await captureScreen(ctx, {
					id: '08_personal_step4_mfj',
					group: 'personal',
					title: 'Personal Wizard Step 4: Filing Status (MFJ Selected)',
					persona: 'Married Filing Jointly'
				});

				await chooseRadio(page, 'us.filing_status', 'Married filing separately');
				await captureScreen(ctx, {
					id: '09_personal_step4_mfs',
					group: 'personal',
					title: 'Personal Wizard Step 4: Filing Status (MFS Selected)',
					persona: 'Married Filing Separately'
				});
			}
		}

		// 3. Seed realistic populated MFJ persona for Income / Deductions / Other / Forms / Review / Documents / Export
		const needsPopulated = ['income', 'deductions', 'other', 'documents', 'forms', 'review', 'export'].some((s) =>
			wants(scope, s)
		);
		if (needsPopulated) {
			await seedPopulatedMfjPersona(driver);
			await driver.call('save_return', { path: driver.savePath, passphrase: null });
			await page.goto(server.url);
			await settle(page, 250);
			await page.locator('#file-path-input').fill(driver.savePath);
			await page.getByRole('button', { name: 'Open Return File', exact: true }).click();
			await page.locator('.interview-sidebar').waitFor({ state: 'visible', timeout: 15000 });
			await settle(page, 250);
		}

		if (wants(scope, 'income')) {
			await openStage(page, 'Wages & Income');
			await captureScreen(ctx, {
				id: '10_income_hub',
				group: 'income',
				title: 'Wages & Income Hub (With W-2 & 1099-INT Entered)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
			await captureScreen(ctx, {
				id: '11_income_topic_business',
				group: 'income',
				title: 'Wages & Income: Self-Employment & Freelance (Schedule C)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
			await captureScreen(ctx, {
				id: '12_income_topic_rental_k1',
				group: 'income',
				title: 'Wages & Income: Rental Properties & Schedule K-1',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Stocks, Crypto & Investment Details');
			await captureScreen(ctx, {
				id: '13_income_topic_investments',
				group: 'income',
				title: 'Wages & Income: Stocks, Crypto & Investment Details',
				persona: 'MFJ W-2 + 1099-INT'
			});
		}

		if (wants(scope, 'deductions')) {
			await openStage(page, 'Deductions & Credits');
			await captureScreen(ctx, {
				id: '14_deductions_hub',
				group: 'deductions',
				title: 'Deductions & Credits Hub (Pick What Applies)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Home Mortgage & Property Taxes (Schedule A)');
			await captureScreen(ctx, {
				id: '15_deductions_topic_home',
				group: 'deductions',
				title: 'Deductions: Home Mortgage & Property Taxes (Schedule A)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Education Credits & Students (Form 8863)');
			await captureScreen(ctx, {
				id: '16_deductions_topic_education',
				group: 'deductions',
				title: 'Deductions: Education Credits & Students (Form 8863)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Health Savings Accounts (HSA / Form 8889)');
			await captureScreen(ctx, {
				id: '17_deductions_topic_hsa',
				group: 'deductions',
				title: 'Deductions: Health Savings Accounts (HSA / Form 8889)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
			await captureScreen(ctx, {
				id: '14b_deductions_topic_family_credits',
				group: 'deductions',
				title: 'Deductions: Earned Income & Family Credits (EIC / Child Tax)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Child & Dependent Care (Form 2441)');
			await captureScreen(ctx, {
				id: '14c_deductions_topic_dependent_care',
				group: 'deductions',
				title: 'Deductions: Child & Dependent Care (Form 2441)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Charitable Donations');
			await captureScreen(ctx, {
				id: '14d_deductions_topic_charity',
				group: 'deductions',
				title: 'Deductions: Charitable Donations',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'IRA Contributions & Saver’s Credit (Form 8880)');
			await captureScreen(ctx, {
				id: '14e_deductions_topic_retirement_contrib',
				group: 'deductions',
				title: 'Deductions: IRA Contributions & Saver’s Credit (Form 8880)',
				persona: 'MFJ W-2 + 1099-INT'
			});
		}

		if (wants(scope, 'other')) {
			await openStage(page, 'Other Taxes');
			await captureScreen(ctx, {
				id: '18_other_hub',
				group: 'other',
				title: 'Other Taxes & Payments Hub',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Payments, Extensions & Estimated Taxes');
			await captureScreen(ctx, {
				id: '19_other_topic_payments',
				group: 'other',
				title: 'Other Taxes: Payments, Extensions & Estimated Taxes',
				persona: 'MFJ W-2 + 1099-INT'
			});

			await openTopic(page, 'Foreign Tax Credit');
			await captureScreen(ctx, {
				id: '20_other_topic_foreign_tax',
				group: 'other',
				title: 'Other Taxes: Foreign Tax Credit',
				persona: 'MFJ W-2 + 1099-INT'
			});

			// Unified Search dialog (Ctrl+K)
			await page.getByRole('button', { name: 'Search', exact: true }).click();
			await settle(page, 180);
			await captureScreen(ctx, {
				id: '22_command_palette',
				group: 'other',
				title: 'Search Dialog (Ctrl+K)',
				persona: 'MFJ W-2 + 1099-INT'
			});
			const searchModal = page.getByRole('dialog', { name: 'Search' });
			await searchModal.getByRole('option', { name: /Search & Edit All Tax Fields/i }).click();
			const advDialog = page.getByRole('dialog', { name: 'Search all tax fields' });
			await advDialog.waitFor({ state: 'visible', timeout: 10000 });
			await advDialog.getByLabel('Filter tax fields').fill('deduction');
			await settle(page, 180);
			await captureScreen(ctx, {
				id: '21_advanced_search_dialog',
				group: 'other',
				title: 'Search & Edit All Fields Drawer ("deduction")',
				persona: 'MFJ W-2 + 1099-INT'
			});
			await page.keyboard.press('Escape');
			await settle(page, 150);
		}

		if (wants(scope, 'documents')) {
			await openTab(page, 'Tax Documents');
			await captureScreen(ctx, {
				id: '23_documents_populated',
				group: 'documents',
				title: 'Tax Documents Screen (W-2 Selected + AI Intake Panel)',
				persona: 'MFJ W-2 + 1099-INT'
			});
			// Also capture AI Intake / Free Copy-Paste prompt view if button present
			const freePromptBtn = page.getByRole('button', { name: /Generate Copy-Paste Prompt|Prepare AI Prompt/i }).first();
			if (await freePromptBtn.isVisible().catch(() => false)) {
				await freePromptBtn.click();
				await settle(page, 220);
				await captureScreen(ctx, {
					id: '24_documents_ai_prompt',
					group: 'documents',
					title: 'Tax Documents: AI Assistant Extraction Panel Expanded',
					persona: 'MFJ W-2 + 1099-INT'
				});
			}
		}

		if (wants(scope, 'forms')) {
			await openTab(page, 'Forms View');
			await captureScreen(ctx, {
				id: '25_forms_f1040',
				group: 'forms',
				title: 'Forms View: Federal Form 1040',
				persona: 'MFJ W-2 + 1099-INT'
			});

			const whyBtn = page.locator('.btn-why').first();
			if ((await whyBtn.count()) > 0) {
				await whyBtn.click();
				await settle(page, 220);
				await captureScreen(ctx, {
					id: '26_forms_explain_drawer',
					group: 'forms',
					title: 'Forms View: Why? Explain Drawer / Inspector Open',
					persona: 'MFJ W-2 + 1099-INT'
				});
				const closeExplain = page.getByRole('button', { name: /Close explain/i });
				if (await closeExplain.isVisible().catch(() => false)) {
					await closeExplain.click();
					await settle(page, 150);
				}
			}

			const caTab = page.getByRole('tab', { name: /California Form 540/i }).first();
			if (await caTab.isVisible().catch(() => false)) {
				await caTab.click();
				await settle(page, 220);
				await captureScreen(ctx, {
					id: '27_forms_ca540',
					group: 'forms',
					title: 'Forms View: California Form 540',
					persona: 'MFJ W-2 + 1099-INT'
				});
			}
		}

		if (wants(scope, 'review')) {
			await openTab(page, /Review & Audit/);
			await captureScreen(ctx, {
				id: '28_review_populated',
				group: 'review',
				title: 'Review & Audit Diagnostics (Populated MFJ US+CA Return)',
				persona: 'MFJ W-2 + 1099-INT'
			});
		}

		if (wants(scope, 'export')) {
			await openTab(page, 'Export PDF');
			await captureScreen(ctx, {
				id: '30_export_ty2025_and_1040x',
				group: 'export',
				title: 'Export Official PDF & Form 1040-X Amended Return (TY2025)',
				persona: 'MFJ W-2 + 1099-INT'
			});

			// Fresh TY2026 gated export screen
			await page.goto(server.url);
			await settle(page, 200);
			await startReturnFromWelcome(page, 2026);
			await openTab(page, 'Export PDF');
			await captureScreen(ctx, {
				id: '31_export_ty2026_gated',
				group: 'export',
				title: 'Export Official PDF Screen on TY2026 Early Preview (Draft Gate)',
				persona: 'Fresh TY2026 Return'
			});
		}

		// State interviews (CA, NY, IL Tier-2)
		if (wants(scope, 'state')) {
			// California
			await page.goto(server.url);
			await settle(page, 200);
			await startReturnFromWelcome(page, 2025);
			await openStage(page, 'California');
			await captureScreen(ctx, {
				id: '32_state_california',
				group: 'state',
				title: 'State Interview: California (Form 540 / Residency)',
				persona: 'Fresh TY2025 US+CA'
			});

			await openTopic(page, 'State Tax Credits');
			await captureScreen(ctx, {
				id: '32b_state_ca_credits',
				group: 'state',
				title: 'State Interview: California State Tax Credits (CalEITC / FTB 3506)',
				persona: 'Fresh TY2025 US+CA'
			});

			// New York
			await page.goto(server.url);
			await settle(page, 200);
			const caChip = page.getByRole('button', { name: 'Remove California' });
			if (await caChip.isVisible().catch(() => false)) await caChip.click();
			await page.locator('#jur-search').fill('New York');
			await page.locator('#jur-ny').check();
			await page.getByRole('button', { name: 'Start 2025 Return →' }).click();
			await page.locator('.interview-sidebar').waitFor({ state: 'visible', timeout: 15000 });
			await openStage(page, 'New York');
			await captureScreen(ctx, {
				id: '33_state_new_york',
				group: 'state',
				title: 'State Interview: New York (IT-201 / NYC & Yonkers)',
				persona: 'Fresh TY2025 US+NY'
			});

			// Tier-2 state sample: Illinois
			await page.goto(server.url);
			await settle(page, 200);
			const caChip2 = page.getByRole('button', { name: 'Remove California' });
			if (await caChip2.isVisible().catch(() => false)) await caChip2.click();
			await page.locator('#jur-search').fill('Illinois');
			await page.locator('#jur-il').check();
			await page.getByRole('button', { name: 'Start 2025 Return →' }).click();
			await page.locator('.interview-sidebar').waitFor({ state: 'visible', timeout: 15000 });
			await openStage(page, 'Illinois');
			await captureScreen(ctx, {
				id: '34_state_tier2_il',
				group: 'state',
				title: 'State Interview: Illinois (Tier-2 State Sample)',
				persona: 'Fresh TY2025 US+IL'
			});
		}

		// Five realistic novice-taxpayer persona journeys
		if (wants(scope, 'personas')) {
			// Persona 1: First-time single W-2 filer (Health Coverage step + W-2 editor with blank EIN)
			await driver.call('new_return', { tax_year: 2025, states: ['ca'] });
			for (const [id, value] of Object.entries({
				'id.taxpayer.name.first': 'Alex',
				'id.taxpayer.name.last': 'Rivera',
				'id.taxpayer.ssn': '900-00-0001', // pii-ok: synthetic test SSN
				'us.taxpayer.dob': { date: '1997-06-15' },
				'us.taxpayer.marital_status_dec31': 'single',
				'us.filing_status': 'single',
				'ca.filing_status': 'single'
			})) {
				await driver.call('set_fact', { id, value });
			}
			await driver.call('add_document', {
				kind: 'w2',
				owner: 'taxpayer',
				data: {
					c: 'Cascade Coffee Roasters',
					'1': '54200.00',
					'2': '5100.00',
					'12.0.code': 'DD',
					'12.0.amount': '6400.00',
					'14.0.label': 'CA SDI',
					'14.0.amount': '596.20',
					'15': 'CA',
					'16': '54200.00',
					'17': '2180.00'
				}
			});
			await loadDriverReturn(driver, page, server.url);
			await openStage(page, 'Personal & Family');
			await openPersonalStep(page, '5. Health Coverage');
			await captureScreen(ctx, {
				id: 'p1_single_health_step',
				group: 'personas',
				title: 'Persona 1 (Single W-2): Personal Step 5 Health Coverage & HDHP',
				persona: 'P1: First-Time Single W-2 Filer'
			});
			await openDocumentsSection(page, 'Income');
			await openDocEditorByText(page, 'Cascade Coffee Roasters');
			await captureScreen(ctx, {
				id: 'p1_single_w2_editor',
				group: 'personas',
				title: 'Persona 1 (Single W-2): W-2 Manual Editor (Box 12/14 + Blank EIN Warning)',
				persona: 'P1: First-Time Single W-2 Filer'
			});

			// Persona 2: Married MFJ family with young child + 1099-DIV foreign tax
			await seedPopulatedMfjPersona(driver);
			await driver.call('add_group_instance', { group: 'us.person' });
			for (const [id, value] of Object.entries({
				'us.person.0.first_name': 'Sam',
				'us.person.0.last_name': 'Taylor',
				'us.person.0.dob': { date: '2018-03-10' },
				'us.person.0.relationship': 'daughter',
				'us.person.0.months_lived_with_taxpayer': 12
			})) {
				await driver.call('set_fact', { id, value }).catch(() => {});
			}
			await driver.call('add_document', {
				kind: '1099-div',
				owner: 'joint',
				data: {
					payer_name: 'Pacific Index Brokerage',
					'1a': '2450.00',
					'1b': '1800.00',
					'2a': '420.00',
					'7': '48.00'
				}
			});
			await loadDriverReturn(driver, page, server.url);
			await openStage(page, 'Personal & Family');
			await openPersonalStep(page, '3. Family & Dependents');
			await captureScreen(ctx, {
				id: 'p2_family_child_dep',
				group: 'personas',
				title: 'Persona 2 (Family MFJ): Step 3 Child Dependent (Age-Tailored + Full-Year)',
				persona: 'P2: Married Family w/ Child & Mortgage'
			});
			await openDocumentsSection(page, 'Income');
			await openDocEditorByText(page, 'Pacific Index Brokerage');
			await captureScreen(ctx, {
				id: 'p2_family_1099div',
				group: 'personas',
				title: 'Persona 2 (Family MFJ): 1099-DIV Editor (Foreign Tax Creditability)',
				persona: 'P2: Married Family w/ Child & Mortgage'
			});

			// Persona 3: RSU & crypto investor (noncovered 1099-B + CapitalSaleDialog modal)
			await driver.call('add_document', {
				kind: '1099-b',
				owner: 'taxpayer',
				data: {
					payer_name: 'Harbor Stock Plan',
					'1a': '100 sh ACME Corp',
					'1b': '2024-02-01',
					'1c': '2025-05-15',
					'1d': '18500.00',
					'5': 'true',
					'12': 'false',
					'term': 'long',
					'correct_basis': '16200.00'
				}
			});
			await loadDriverReturn(driver, page, server.url);
			await openDocumentsSection(page, 'Income');
			await openDocEditorByText(page, 'Harbor Stock Plan');
			await captureScreen(ctx, {
				id: 'p3_investor_1099b',
				group: 'personas',
				title: 'Persona 3 (Investor): Noncovered 1099-B RSU Editor & Verification Checkboxes',
				persona: 'P3: RSU & Crypto Investor'
			});
			await openTab(page, 'Guided Interview');
			await openStage(page, 'Wages & Income');
			await openTopic(page, 'Stocks, Crypto & Investment Details');
			const cryptoYes = page.getByRole('radio', { name: /Yes — I sold, swapped, or earned crypto/i }).first();
			if (await cryptoYes.isVisible().catch(() => false)) {
				await cryptoYes.click();
				await settle(page, 220);
			}
			const addCryptoBtn = page.getByRole('button', { name: /Add crypto sale/i }).first();
			if (await addCryptoBtn.isVisible().catch(() => false)) {
				await addCryptoBtn.click();
				await settle(page, 220);
			}
			await captureScreen(ctx, {
				id: 'p3_investor_crypto_modal',
				group: 'personas',
				title: 'Persona 3 (Investor): Investments Wizard w/ Add Crypto Sale Modal Open',
				persona: 'P3: RSU & Crypto Investor'
			});
			await page.keyboard.press('Escape').catch(() => {});
			await settle(page, 150);

			// Persona 4: Landlord & side-business freelancer (Schedule C NAICS modal + Rental depreciation modal + (i) popover)
			await driver.call('add_group_instance', { group: 'us.schc' });
			await driver.call('set_fact', { id: 'us.schc.0.l0.business.activity', value: 'Web design' }).catch(() => {});
			await driver.call('add_group_instance', { group: 'us.rental.property' });
			await driver.call('set_fact', { id: 'us.rental.property.0.address.street', value: '123 Oak St' }).catch(() => {});
			await loadDriverReturn(driver, page, server.url);
			await openStage(page, 'Wages & Income');
			await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
			const findCodeBtn = page.getByRole('button', { name: 'Find code', exact: true }).first();
			if (await findCodeBtn.isVisible().catch(() => false)) {
				await findCodeBtn.click();
				await settle(page, 220);
			}
			await captureScreen(ctx, {
				id: 'p4_landlord_schc_naics',
				group: 'personas',
				title: 'Persona 4 (Landlord/Biz): Schedule C w/ NAICS Finder Modal Open',
				persona: 'P4: Landlord & Side-Business Freelancer'
			});
			await page.keyboard.press('Escape').catch(() => {});
			await settle(page, 150);

			await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
			const setupDepBtn = page.getByRole('button', { name: /Set up depreciation|Edit depreciation/i }).first();
			if (await setupDepBtn.isVisible().catch(() => false)) {
				await setupDepBtn.scrollIntoViewIfNeeded();
				await setupDepBtn.click();
				await settle(page, 220);
			}
			await captureScreen(ctx, {
				id: 'p4_landlord_rental_dep_modal',
				group: 'personas',
				title: 'Persona 4 (Landlord/Biz): Schedule E w/ Rental Depreciation Modal Open',
				persona: 'P4: Landlord & Side-Business Freelancer'
			});
			await page.keyboard.press('Escape').catch(() => {});
			await settle(page, 150);

			const infoBtn = page.locator('.help-toggle, .explain-btn, .info-btn, button[aria-label*="Explain" i], button[aria-label*="More info" i]').first();
			if (await infoBtn.isVisible().catch(() => false)) {
				await infoBtn.scrollIntoViewIfNeeded();
				await infoBtn.click();
				await settle(page, 200);
			}
			await captureScreen(ctx, {
				id: 'p4_landlord_help_popover',
				group: 'personas',
				title: 'Persona 4 (Landlord/Biz): Schedule E Plain-English (i) Help Popover Open',
				persona: 'P4: Landlord & Side-Business Freelancer'
			});
			await page.keyboard.press('Escape').catch(() => {});
			await settle(page, 150);

			// Persona 5: Retiree with Form 1099-R Code G direct rollover & MFJ Belongs To
			await driver.call('add_document', {
				kind: '1099-r',
				owner: 'spouse',
				data: {
					payer_name: 'Sierra Retirement Trust',
					'1': '45000.00',
					'2a': '0.00',
					'7': 'G',
					'7.ira_sep_simple': 'false',
					'15': 'CA'
				}
			});
			await loadDriverReturn(driver, page, server.url);
			await openDocumentsSection(page, 'Income');
			await openDocEditorByText(page, 'Sierra Retirement Trust');
			await captureScreen(ctx, {
				id: 'p5_retiree_1099r_rollover',
				group: 'personas',
				title: 'Persona 5 (Retiree): 1099-R Code G Rollover, Belongs To & Box 15 State',
				persona: 'P5: Retiree w/ Direct Rollover'
			});

			// Persona 6: High-Income Complex CA Tech/Investor (MFJ $420k W-2 + HSA W + noncovered 1099-B + 1099-DIV + Sch C)
			await driver.call('reset_session');
			await driver.call('new_return', { tax_year: 2025, states: ['ca'] });
			const p6Facts = {
				'id.taxpayer.name.first': 'Morgan',
				'id.taxpayer.name.last': 'Park',
				'us.taxpayer.dob': { date: '1986-04-12' },
				'us.taxpayer.marital_status_dec31': 'married',
				'id.spouse.name.first': 'Taylor',
				'id.spouse.name.last': 'Park',
				'us.spouse.dob': { date: '1987-09-20' },
				'us.filing_status': 'mfj',
				'ca.residency.status': 'full_year_resident',
				'ca.filing_status': 'mfj',
				'ca.health_coverage.full_year': true
			};
			for (const [id, value] of Object.entries(p6Facts)) {
				await driver.call('set_fact', { id, value });
			}
			await driver.call('add_group_instance', { group: 'us.schc' }).catch(() => {});
			await driver.call('set_fact', { id: 'us.schc.0.l0.business.activity', value: 'Advisory consulting' }).catch(() => {});
			await driver.call('set_fact', { id: 'us.schc.0.l1', value: '15000.00' }).catch(() => {});
			await driver.call('add_document', {
				kind: 'w2',
				owner: 'taxpayer',
				data: {
					c: 'Apex Cloud Systems',
					b: '00-0000009', // pii-ok: synthetic test EIN
					'1': '420000.00',
					'2': '88000.00',
					'3': '176100.00',
					'4': '10918.20',
					'5': '420000.00',
					'6': '7090.00',
					'12a.code': 'W',
					'12a.amount': '4300.00',
					'15': 'CA',
					'16': '420000.00',
					'17': '36000.00'
				}
			});
			await driver.call('add_document', {
				kind: '1099-b',
				owner: 'taxpayer',
				data: {
					payer_name: 'Meridian Equity Plan',
					'1d': '48000.00',
					'2': 'long',
					'5': 'true',
					'12': 'false'
				}
			});
			await driver.call('add_document', {
				kind: '1099-div',
				owner: 'joint',
				data: {
					payer_name: 'Harbor Index Fund',
					'1a': '9200.00',
					'1b': '7400.00',
					'7': '240.00'
				}
			});
			await loadDriverReturn(driver, page, server.url);
			await openStage(page, 'Deductions & Credits');
			await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
			await captureScreen(ctx, {
				id: 'p6_high_income_eic',
				group: 'personas',
				title: 'Persona 6 (High-Income CA): EIC Auto-Screened Out',
				persona: 'P6: High-Income CA Tech/Investor'
			});

			await openTopic(page, 'Health Savings Accounts (HSA / Form 8889)');
			await captureScreen(ctx, {
				id: 'p6_high_income_hsa',
				group: 'personas',
				title: 'Persona 6 (High-Income CA): Guided HSA w/ Missing HDHP Warning & Excess FMV',
				persona: 'P6: High-Income CA Tech/Investor'
			});

			await openStage(page, 'California');
			await openTopic(page, 'State Tax Credits');
			await captureScreen(ctx, {
				id: 'p6_high_income_ca_credits',
				group: 'personas',
				title: 'Persona 6 (High-Income CA): CalEITC Auto-Screened Out',
				persona: 'P6: High-Income CA Tech/Investor'
			});

			await openTab(page, /Review & Audit/);
			await captureScreen(ctx, {
				id: 'p6_high_income_review',
				group: 'personas',
				title: 'Persona 6 (High-Income CA): Audit Check Routing (Sch P, HSA, 1099-B)',
				persona: 'P6: High-Income CA Tech/Investor'
			});
		}

		// Dark mode visual + WCAG contrast spot checks
		if (wants(scope, 'dark')) {
			await seedPopulatedMfjPersona(driver);
			await loadDriverReturn(driver, page, server.url);
			await page.locator('button[aria-label="Toggle theme"]').click();
			await settle(page, 220);

			await openStage(page, 'Wages & Income');
			await captureScreen(ctx, {
				id: 'd1_dark_income_hub',
				group: 'dark',
				title: 'Dark Mode: Wages & Income Hub',
				persona: 'Dark Mode MFJ W-2 + 1099-INT'
			});

			await openDocumentsSection(page, 'Income');
			await openDocEditorByText(page, 'Summit Civic Systems');
			await captureScreen(ctx, {
				id: 'd2_dark_documents_w2',
				group: 'dark',
				title: 'Dark Mode: W-2 Manual Editor',
				persona: 'Dark Mode MFJ W-2 + 1099-INT'
			});

			await openTab(page, /Review & Audit/);
			await captureScreen(ctx, {
				id: 'd3_dark_review',
				group: 'dark',
				title: 'Dark Mode: Review & Audit',
				persona: 'Dark Mode MFJ W-2 + 1099-INT'
			});

			// Restore light mode cleanly
			await page.locator('button[aria-label="Toggle theme"]').click();
			await settle(page, 150);
		}

		// Mobile viewport (390x844)
		if (wants(scope, 'mobile')) {
			const mobCtx = await browser.newContext({ viewport: { width: 390, height: 844 } });
			const mobPage = await mobCtx.newPage();
			mobPage.on('pageerror', (err) => pageErrors.push(err.message));
			mobPage.on('console', (msg) => {
				if (msg.type() === 'error') consoleErrors.push(msg.text());
			});
			const mobDriver = await UxAuditDriver.create();
			try {
				await mobDriver.install(mobPage);
				const mobCaptureCtx = {
					page: mobPage,
					shotsDir,
					records,
					pageErrors,
					consoleErrors
				};

				await mobPage.goto(server.url);
				await settle(mobPage, 250);
				await captureScreen(mobCaptureCtx, {
					id: '35_mobile_welcome',
					group: 'mobile',
					title: 'Mobile (390×844): Welcome Screen',
					persona: 'Mobile Fresh Launch'
				});

				await mobPage.getByRole('button', { name: 'Start 2025 Return →' }).click();
				await mobPage.getByRole('tab', { name: '2. Life Events', exact: true }).waitFor({ state: 'visible', timeout: 15000 });
				await mobPage.getByRole('tab', { name: '2. Life Events', exact: true }).click();
				await chooseRadio(mobPage, 'us.taxpayer.marital_status_dec31', 'Married');
				await captureScreen(mobCaptureCtx, {
					id: '36_mobile_personal_step2',
					group: 'mobile',
					title: 'Mobile (390×844): Personal Wizard Step 2 (Married)',
					persona: 'Mobile Married TY2025 US+CA'
				});

				// Open mobile menu drawer -> Wages & Income
				await mobPage.getByRole('button', { name: /Sections/i }).first().click();
				await settle(mobPage, 200);
				await mobPage.locator('.interview-sidebar').getByRole('button', { name: 'Wages & Income', exact: true }).click();
				await settle(mobPage, 220);
				await captureScreen(mobCaptureCtx, {
					id: '37_mobile_income_hub',
					group: 'mobile',
					title: 'Mobile (390×844): Wages & Income Hub',
					persona: 'Mobile MFJ/Married TY2025'
				});

				await mobPage.getByRole('button', { name: /Review/i }).last().click();
				await settle(mobPage, 220);
				await captureScreen(mobCaptureCtx, {
					id: '38_mobile_review',
					group: 'mobile',
					title: 'Mobile (390×844): Review & Audit',
					persona: 'Mobile Fresh TY2025 US+CA'
				});
			} finally {
				await mobDriver.close();
				await mobCtx.close();
			}
		}

		const manifest = {
			generatedAt: new Date().toISOString(),
			scope,
			outDir: relative(REPO_ROOT, outDir).replace(/\\/g, '/'),
			screens: records
		};

		await writeFile(join(outDir, 'manifest.json'), JSON.stringify(manifest, null, 2), 'utf8');
		await writeFile(join(outDir, 'sheet.md'), buildContactSheetMarkdown(manifest), 'utf8');

		console.log(`\nUX sweep complete: ${records.length} screens written to ${relative(REPO_ROOT, outDir)}`);
	} finally {
		await browser.close().catch(() => {});
		await driver.close();
		await server.close();
	}
}

main().catch((err) => {
	console.error(err);
	process.exit(1);
});
