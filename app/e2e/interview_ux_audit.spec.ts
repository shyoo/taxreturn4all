import {
	add,
	answer,
	expect,
	expectOpensSeparateSurface,
	group,
	openPersonalStep,
	openStage,
	openTopic,
	question,
	start,
	test
} from './driver.js';
import { analyzeDomProbe, collectDomProbe } from '../scripts/uxaudit_probe.mjs';

async function choose(page: import('@playwright/test').Page, id: string, name: string) {
	const root = question(page, id);
	const select = root.locator('select');
	if ((await select.count()) > 0) {
		await select.selectOption({ label: name });
		await expect(page.locator('.questions-list')).toBeEnabled();
		return;
	}
	const radio = root.getByRole('radio', { name, exact: true });
	await radio.click();
	await expect(radio).toHaveAttribute('aria-checked', 'true');
	await expect(page.locator('.questions-list')).toBeEnabled();
}

test('Personal Wizard Step 2 gates death dates, moves MFS questions to Step 4, and deduplicates CA diagnostics', async ({
	page
}) => {
	await start(page);

	// 1. Fresh US + CA return must not spam repeated CA filing-status errors (previously 196 issues)
	const auditBadge = page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: /Review & Audit/ });
	const badgeText = await auditBadge.innerText();
	const match = badgeText.match(/\d+/);
	expect(match, `unexpected Review & Audit badge text: ${badgeText}`).toBeTruthy();
	expect(Number(match![0])).toBeLessThan(15);

	// 2. Step 2 (Life Events) after choosing Married:
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Married');
	await expect(question(page, 'us.spouse.dob')).toBeVisible();

	const step2Labels = await page.locator('.questions-list .question-label').allTextContents();
	const normalized = step2Labels.map((l) => l.trim());
	// Zero date-of-death fields visible until opt-in checkbox is checked
	expect(normalized.filter((l) => /date of death/i.test(l))).toHaveLength(0);
	// Zero duplicate visible labels
	expect(new Set(normalized).size).toBe(normalized.length);
	// Zero MFS-only questions on Step 2
	expect(normalized.some((l) => /itemize/i.test(l) || /lived apart all year/i.test(l))).toBe(false);

	// Opt-in deceased checkbox reveals exactly 2 distinct death-date inputs (taxpayer + spouse)
	const toggle = page.locator('#toggle-deceased-events');
	await expect(toggle).not.toBeChecked();
	await toggle.check();
	await expect(page.getByRole('region', { name: 'Deceased taxpayer or spouse dates' })).toBeVisible();
	const revealedDeathLabels = await page
		.locator('.deceased-group .question-label')
		.allTextContents();
	expect(revealedDeathLabels.filter((l) => /date of death/i.test(l))).toHaveLength(2);
	await toggle.uncheck();
	await expect(page.getByRole('region', { name: 'Deceased taxpayer or spouse dates' })).toHaveCount(0);

	// 2b. Step 3 (Family & Dependents) & calm right-hand Audit Check while mid-interview
	await openPersonalStep(page, '3. Family & Dependents');
	const groupSection = page.locator('#group-us\\.person');
	await expect(groupSection).toContainText(/Do not add yourself or your spouse/i);
	await expect(groupSection).not.toContainText(/Pub 501/i);
	await expect(groupSection).not.toContainText(/FTB 3532/i);
	await groupSection.getByRole('button', { name: 'More details and IRS/state citations' }).click();
	await expect(groupSection.locator('.group-info-popover')).toContainText(/Pub 501/i);
	await groupSection.getByRole('button', { name: 'More details and IRS/state citations' }).click();
	await expect(groupSection.locator('.group-info-popover')).toHaveCount(0);

	const inspector = page.getByLabel('Return Inspector');
	await expect(inspector.locator('.diag-chip.upcoming')).toContainText(/\d+ remaining/);
	await expect(inspector.locator('.diag-chip.error')).toHaveCount(0);
	await expect(inspector.locator('.diag-mini-list')).toContainText('Step 4 · Filing Status');

	// 3. Step 4 (Filing Status): MFS-only questions appear ONLY for MFS, never MFJ
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Married filing jointly');
	await expect(question(page, 'us.spouse.itemizes_separate')).toHaveCount(0);
	await expect(question(page, 'us.spouse.lived_apart_all_year')).toHaveCount(0);
	await expect(
		page.getByRole('note', { name: 'California community property reminder' })
	).toHaveCount(0);

	await choose(page, 'us.filing_status', 'Married filing separately');
	await expect(question(page, 'us.spouse.itemizes_separate')).toContainText(
		'Does your spouse itemize deductions on a separate return?'
	);
	await expect(question(page, 'us.spouse.lived_apart_all_year')).toContainText(
		'Did you and your spouse live apart for the entire tax year?'
	);
	await expect(
		page.getByRole('note', { name: 'California community property reminder' })
	).toContainText(/community property/i);
});

test('UXaudit regression guards: opaque Advanced drawer, FormsView alignment & sorting, mobile Review, and TY2026 Export gate', async ({
	page
}) => {
	await start(page);

	// 1. AdvancedFieldsDrawer panel (reached from unified TopBar Search) has opaque background (alpha === 1)
	await page.getByRole('button', { name: 'Search', exact: true }).click();
	const searchDialog = page.getByRole('dialog', { name: 'Search' });
	await expect(searchDialog).toBeVisible();
	await searchDialog.getByRole('option', { name: /Search & Edit All Tax Fields/i }).click();
	const panel = page.locator('.drawer-panel');
	await expect(panel).toBeVisible();
	const bgAlpha = await panel.evaluate((el) => {
		const bg = getComputedStyle(el).backgroundColor;
		const match = bg.match(/rgba?\([^,]+,\s*[^,]+,\s*[^,]+(?:,\s*([^)]+))?\)/i);
		return match?.[1] !== undefined ? parseFloat(match[1]) : 1;
	});
	expect(bgAlpha).toBe(1);
	await page.getByRole('button', { name: /Close/i }).first().click();

	// 2. FormsView uses left column-strip beside form lines (no wrapped top wall), no col-id overlap, and orders l1a before l10
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const firstRow = page.locator('.lines-table .table-row').first();
	await expect(firstRow).toBeVisible();
	const formsGeo = await page.evaluate(() => {
		const rail = document.querySelector('.forms-rail')?.getBoundingClientRect();
		const content = document.querySelector('.forms-content')?.getBoundingClientRect();
		const card = document.querySelector('.form-card')?.getBoundingClientRect();
		return {
			railRight: rail ? Math.round(rail.right) : 0,
			contentLeft: content ? Math.round(content.left) : 0,
			cardTop: card ? Math.round(card.top) : 9999
		};
	});
	expect(formsGeo.railRight).toBeLessThanOrEqual(formsGeo.contentLeft + 2);
	expect(formsGeo.cardTop).toBeLessThan(260);
	const collision = await page.evaluate(() => {
		const rows = Array.from(document.querySelectorAll('.lines-table .table-row')).slice(0, 15);
		const bad: string[] = [];
		for (const row of rows) {
			const idEl = row.querySelector('.line-id-tag');
			const descEl = row.querySelector('.line-desc');
			if (!idEl || !descEl) continue;
			if (idEl.getBoundingClientRect().right > descEl.getBoundingClientRect().left + 1) {
				bad.push(idEl.textContent?.trim() ?? '');
			}
		}
		const allIds = Array.from(document.querySelectorAll('.lines-table .line-id-tag')).map((el) =>
			el.textContent?.trim()
		);
		return {
			bad,
			idx1a: allIds.indexOf('us.f1040.l1a'),
			idx10: allIds.indexOf('us.f1040.l10')
		};
	});
	expect(collision.bad).toEqual([]);
	expect(collision.idx1a).toBeGreaterThanOrEqual(0);
	expect(collision.idx1a).toBeLessThan(collision.idx10);

	// 3. Mobile (390x844) ReviewView has zero right-edge clipping on action buttons
	await page.setViewportSize({ width: 390, height: 844 });
	await page.evaluate(() => {
		const buttons = Array.from(document.querySelectorAll('.nav-tab'));
		const rev = buttons.find((b) => /Review & Audit/i.test(b.textContent || ''));
		if (rev instanceof HTMLElement) rev.click();
	});
	await expect(page.locator('.review-layout')).toBeVisible();
	const exportCta = page.locator('.btn-export-cta');
	await expect(exportCta).toBeEnabled();
	await expect(exportCta).toHaveClass(/is-secondary/);
	await expect(page.locator('.ready-warning-note')).toContainText(
		/Resolve \d+ blocking items? above before generating a paper filing package\./i
	);
	const mobileClip = await page.evaluate(() => {
		const vw = window.innerWidth;
		const cta = document.querySelector('.btn-export-cta');
		const jumps = Array.from(document.querySelectorAll('.btn-jump'));
		const clipped: string[] = [];
		for (const el of [cta, ...jumps].filter((x): x is Element => Boolean(x))) {
			const r = el.getBoundingClientRect();
			if (r.right > vw + 1) clipped.push(`${el.className}:${Math.round(r.right)}>${vw}`);
		}
		return clipped;
	});
	expect(mobileClip).toEqual([]);

	// 4. TY2026 Draft Gate is shown up front with Generate PDF disabled
	await page.setViewportSize({ width: 1280, height: 800 });
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
	await expect(page.locator('#tax-year-select')).toBeVisible();
	await page.locator('#tax-year-select').selectOption('2026');
	await page.getByRole('button', { name: /Start 2026 Return/i }).click();
	await expect(page.locator('.brand-year')).toContainText('TY2026');
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	await expect(page.locator('.ty2026-draft-gate')).toBeVisible();
	await expect(page.getByRole('button', { name: 'PDF Export Locked (TY2026 Preview)', exact: true })).toBeDisabled();
});

test('Close guard prompts on unsaved changes and supports Cancel, Save & close, and Close without saving', async ({
	page,
	driver
}) => {
	await page.goto('/');
	await expect.poll(() => driver.unsavedChanges).toBe(false);

	await start(page);
	await answer(page, 'us.taxpayer.dob', '1990-05-14');
	await expect.poll(() => driver.unsavedChanges).toBe(true);

	await page.evaluate(() => window.dispatchEvent(new CustomEvent('t4a:close-requested')));
	const closeDialog = page.getByRole('dialog', { name: 'Unsaved changes' });
	await expect(closeDialog).toBeVisible();

	await closeDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
	await expect(closeDialog).toHaveCount(0);
	expect(driver.closeConfirmedCount).toBe(0);

	await page.evaluate(() => window.dispatchEvent(new CustomEvent('t4a:close-requested')));
	await expect(closeDialog).toBeVisible();
	await closeDialog.getByRole('button', { name: 'Save & close', exact: true }).click();
	await expect(closeDialog).toHaveCount(0);

	const saveDialog = page.getByRole('dialog', { name: 'Save tax return' });
	await expect(saveDialog).toBeVisible();
	await saveDialog.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(saveDialog).toHaveCount(0);
	await expect.poll(() => driver.closeConfirmedCount).toBe(1);
	await expect.poll(() => driver.unsavedChanges).toBe(false);

	await choose(page, 'us.taxpayer.is_blind', 'No');
	await expect.poll(() => driver.unsavedChanges).toBe(true);

	await page.evaluate(() => window.dispatchEvent(new CustomEvent('t4a:close-requested')));
	await expect(closeDialog).toBeVisible();
	await closeDialog.getByRole('button', { name: 'Close without saving', exact: true }).click();
	await expect(closeDialog).toHaveCount(0);
	await expect.poll(() => driver.closeConfirmedCount).toBe(2);
	await expect.poll(() => driver.unsavedChanges).toBe(false);
});

test('Save writes directly to loaded file and split menu offers Save as… without Download .t4a button', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	const { join } = await import('node:path');
	const initialPath = join(driver.directory, 'primary-return.t4a');
	const copyPath = join(driver.directory, 'copy-return.t4a');
	driver.savePath = initialPath;

	await start(page);
	await answer(page, 'id.taxpayer.name.first', 'SyntheticFirst');

	// First save has no loaded file yet -> opens Save tax return dialog without Download .t4a file button
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	const saveDialog = page.getByRole('dialog', { name: 'Save tax return' });
	await expect(saveDialog).toBeVisible();
	await expect(saveDialog.getByRole('button', { name: /Download \.t4a file/i })).toHaveCount(0);

	await saveDialog.getByLabel('Lock this file with a passphrase', { exact: true }).check();
	await saveDialog.getByLabel('Passphrase', { exact: true }).fill('split-save-passphrase');
	await saveDialog.getByLabel('Confirm passphrase', { exact: true }).fill('split-save-passphrase');
	await saveDialog.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(saveDialog).toHaveCount(0);
	expect(driver.saveDialogCount).toBe(1);

	// Reopen in a fresh session from initialPath, edit, and click Save return -> direct overwrite, no file picker
	const { Driver } = await import('./driver.js');
	const fresh = new Driver(driver.directory);
	fresh.savePath = copyPath;
	const context = await browser.newContext({ baseURL });
	try {
		const reopened = await context.newPage();
		await fresh.install(reopened);
		await reopened.goto('/');
		await reopened.getByLabel('File Path', { exact: true }).fill(initialPath);
		await reopened.getByRole('button', { name: 'Open Return File', exact: true }).click();

		const unlockDialog = reopened.getByRole('dialog', { name: 'Unlock encrypted return' });
		await expect(unlockDialog).toBeVisible();
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('split-save-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open', exact: true }).click();
		await expect(unlockDialog).toHaveCount(0);

		await expect(reopened.locator('.active-file-row')).toContainText('primary-return.t4a');

		await answer(reopened, 'id.taxpayer.name.last', 'DirectSaveLast');
		await expect.poll(() => fresh.unsavedChanges).toBe(true);

		// Default Save writes directly to initialPath without opening SaveReturnDialog or plugin:dialog|save
		await reopened.getByRole('button', { name: 'Save return', exact: true }).click();
		await expect.poll(() => fresh.unsavedChanges).toBe(false);
		await expect(reopened.getByRole('dialog', { name: 'Save tax return' })).toHaveCount(0);
		expect(fresh.saveDialogCount).toBe(0);

		// Split dropdown -> Save as… opens dialog (pre-checked passphrase) and saves to copyPath
		await answer(reopened, 'id.taxpayer.name.last', 'SaveAsLast');
		await reopened.getByRole('button', { name: 'Save options', exact: true }).click();
		await expect(reopened.getByRole('menuitem', { name: /Save primary-return\.t4a/i })).toBeVisible();
		await reopened.getByRole('menuitem', { name: /Save as…/i }).click();

		const saveAsDialog = reopened.getByRole('dialog', { name: 'Save tax return' });
		await expect(saveAsDialog).toBeVisible();
		await expect(saveAsDialog.getByLabel('Lock this file with a passphrase', { exact: true })).toBeChecked();
		await saveAsDialog.getByRole('button', { name: 'Choose file and save', exact: true }).click();
		await expect(saveAsDialog).toHaveCount(0);
		expect(fresh.saveDialogCount).toBe(1);
		await expect(reopened.locator('.active-file-row')).toContainText('copy-return.t4a');

		// UnsavedChangesDialog Save & close also saves directly when copyPath is already loaded
		await answer(reopened, 'id.taxpayer.name.last', 'DirectCloseLast');
		await expect.poll(() => fresh.unsavedChanges).toBe(true);
		await reopened.evaluate(() => window.dispatchEvent(new CustomEvent('t4a:close-requested')));
		const closeDialog = reopened.getByRole('dialog', { name: 'Unsaved changes' });
		await expect(closeDialog).toBeVisible();
		await closeDialog.getByRole('button', { name: 'Save & close', exact: true }).click();
		await expect(closeDialog).toHaveCount(0);
		await expect(reopened.getByRole('dialog', { name: 'Save tax return' })).toHaveCount(0);
		await expect.poll(() => fresh.closeConfirmedCount).toBe(1);
		expect(fresh.saveDialogCount).toBe(1);
	} finally {
		await context.close();
		await fresh.close();
	}

	// Verify initialPath still opens with the same passphrase and has DirectSaveLast
	const verifyDriver = new Driver(driver.directory);
	const verifyCtx = await browser.newContext({ baseURL });
	try {
		const verifyPage = await verifyCtx.newPage();
		await verifyDriver.install(verifyPage);
		await verifyPage.goto('/');
		await verifyPage.getByLabel('File Path', { exact: true }).fill(initialPath);
		await verifyPage.getByRole('button', { name: 'Open Return File', exact: true }).click();
		const unlockDialog = verifyPage.getByRole('dialog', { name: 'Unlock encrypted return' });
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('split-save-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open', exact: true }).click();
		await expect(unlockDialog).toHaveCount(0);
		await expect(verifyPage.locator('[id="input-id.taxpayer.name.last"]')).toHaveValue('DirectSaveLast');
	} finally {
		await verifyCtx.close();
		await verifyDriver.close();
	}
});

test('Step 3 child dependent tailors questions by age, supports 1-click Full year (12 months), and rejects 13 months in UI & Rust', async ({
	page,
	driver
}) => {
	await start(page);
	await openPersonalStep(page, '3. Family & Dependents');

	const personGroup = page.locator('[id="group-us.person"]');
	await personGroup.getByRole('button', { name: 'Add child or dependent', exact: true }).click();
	await expect(personGroup.getByRole('status').first()).toHaveText('1 of 4 added');

	await choose(page, 'us.person.0.relationship', 'Son');
	await choose(page, 'us.person.0.citizenship', 'U.S. citizen');
	await answer(page, 'us.person.0.dob', '2018-01-01');

	// Age 7 child shrinks core questions and tucks adult/college/newborn/support questions below
	await expect(personGroup.locator('.tailoring-note')).toContainText('Age 7');
	await expect(personGroup.locator('.entry > #q-us\\.person\\.0\\.is_full_time_student')).toHaveCount(0);
	await expect(personGroup.locator('.entry > #q-us\\.person\\.0\\.gross_income')).toHaveCount(0);
	await expect(personGroup.locator('.entry > #q-us\\.person\\.0\\.files_joint_return')).toHaveCount(0);
	await expect(personGroup.locator('.special-rules-panel #q-us\\.person\\.0\\.is_full_time_student')).toHaveCount(1);

	// 1-click Full year (12 months)
	const monthsQ = question(page, 'us.person.0.months_lived_with_taxpayer');
	const fullYearBtn = monthsQ.getByRole('radio', { name: 'Full year (12 months)', exact: true });
	await fullYearBtn.click();
	await expect(fullYearBtn).toHaveAttribute('aria-checked', 'true');

	// Switching to Part of year rejects 13 months in the UI and keeps 12 in Rust
	await monthsQ.getByRole('radio', { name: 'Part of year', exact: true }).click();
	const monthInput = monthsQ.getByRole('textbox', { name: 'Months lived with you (0 to 12)' });
	await monthInput.fill('13');
	await monthInput.blur();
	await expect(monthsQ.getByRole('alert')).toContainText('Enter a whole number from 0 to 12.');

	const interview = (await driver.call('get_interview', { section: 'federal' })) as {
		groups: Array<{ kind: string; instances: Array<{ questions: Array<{ fact: string; value: unknown }> }> }>;
	};
	const lived = interview.groups
		.find((g) => g.kind === 'us.person')
		?.instances[0]?.questions.find((q) => q.fact === 'us.person.0.months_lived_with_taxpayer')?.value;
	expect(lived).toBe(12);

	// Rust Session itself rejects out-of-range months even if UI validation is bypassed
	await expect(
		driver.call('set_fact', { id: 'us.person.0.months_lived_with_taxpayer', value: 13 })
	).rejects.toThrow(/between 0 and 12/i);
});

test('Reopening a saved return resumes where the user left off and falls back smartly for legacy saves', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	const { join } = await import('node:path');
	const step3Path = join(driver.directory, 'resume-step3.t4a');
	const topicPath = join(driver.directory, 'resume-topic.t4a');
	const docsPath = join(driver.directory, 'resume-docs.t4a');
	const legacyPath = join(driver.directory, 'resume-legacy.t4a');

	// 1. Save on Step 3 (3. Family & Dependents) with Dependent 2 active
	await start(page);
	await openPersonalStep(page, '3. Family & Dependents');
	const personGroup = page.locator('[id="group-us.person"]');
	await personGroup.getByRole('button', { name: 'Add child or dependent', exact: true }).click();
	await expect(personGroup.getByRole('status').first()).toHaveText('1 of 4 added');
	await answer(page, 'id.dependent.0.name.first', 'OlderChild');
	await personGroup.getByRole('button', { name: 'Add another child or dependent', exact: true }).click();
	await expect(personGroup.getByRole('status').first()).toHaveText('2 of 4 added');
	await answer(page, 'id.dependent.1.name.first', 'SecondChild');

	driver.savePath = step3Path;
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	// 2. Save inside Deductions & Credits -> Education Credits topic
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	driver.savePath = topicPath;
	await page.getByRole('button', { name: 'Save options', exact: true }).click();
	await page.getByRole('menuitem', { name: /Save as…/i }).click();
	await page.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	// 3. Save on Tax Documents -> Deductions & Credits sub-section
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.locator('.documents-sidebar').getByRole('button', { name: /^Deductions & Credits/ }).click();
	driver.savePath = docsPath;
	await page.getByRole('button', { name: 'Save options', exact: true }).click();
	await page.getByRole('menuitem', { name: /Save as…/i }).click();
	await page.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	// 4. Create a legacy save directly via Session without metadata.resume
	await driver.call('new_return', { tax_year: 2025, states: ['ca'] });
	await driver.call('add_group_instance', { group: 'us.person' });
	await driver.call('save_return', { path: legacyPath });

	const { Driver } = await import('./driver.js');

	const reopenFresh = async (targetPath: string, verify: (reopened: typeof page) => Promise<void>) => {
		const fresh = new Driver(driver.directory);
		const context = await browser.newContext({ baseURL });
		try {
			const reopened = await context.newPage();
			await fresh.install(reopened);
			await reopened.goto('/');
			await reopened.getByLabel('File Path', { exact: true }).fill(targetPath);
			await reopened.getByRole('button', { name: 'Open Return File', exact: true }).click();
			await expect(reopened.getByRole('dialog')).toHaveCount(0);
			await verify(reopened);
		} finally {
			await context.close();
			await fresh.close();
		}
	};

	await Promise.all([
		reopenFresh(step3Path, async (reopened) => {
			await expect(reopened.getByRole('tab', { name: '3. Family & Dependents', exact: true })).toHaveAttribute(
				'aria-selected',
				'true'
			);
			await expect(reopened.getByRole('heading', { name: 'Family, children & dependents', exact: true })).toBeVisible();
			await expect(reopened.locator('[id="input-id.dependent.1.name.first"]')).toHaveValue('SecondChild');
		}),
		reopenFresh(topicPath, async (reopened) => {
			await expect(
				reopened.getByRole('heading', { name: 'Education Credits & Students (Form 8863)', exact: true })
			).toBeVisible();
		}),
		reopenFresh(docsPath, async (reopened) => {
			await expect(reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true })).toHaveAttribute(
				'aria-current', 'page'
			);
			await expect(
				reopened.getByRole('heading', { name: 'Deductions & Credits Documents', exact: true })
			).toBeVisible();
			await expect(
				reopened.locator('.documents-sidebar').getByRole('button', { name: /^Deductions & Credits/ })
			).toHaveClass(/active/);
		}),
		reopenFresh(legacyPath, async (reopened) => {
			await expect(reopened.getByRole('tab', { name: '3. Family & Dependents', exact: true })).toHaveAttribute(
				'aria-selected',
				'true'
			);
		})
	]);
});

test('Left sidebar foldable tree jumps straight to interview steps and dedicated form ingestion integrates AI/file import', async ({
	page,
	driver
}) => {
	await start(page);

	// 1. Navigate to Forms View and confirm Guided Interview tree stays reachable to jump back to Wages & Income or Step 3
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const interviewTree = page.locator('.interview-sidebar');
	await expect(interviewTree).toBeVisible();
	await interviewTree.getByRole('button', { name: 'Wages & Income', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Wages & Income', exact: true })).toBeVisible();

	// Expand Personal & Family sub-steps and jump straight to Step 3 from Tax Documents
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await interviewTree.getByRole('button', { name: 'Expand Personal & Family steps', exact: true }).click();
	await interviewTree.getByRole('button', { name: '3. Family & Dependents', exact: true }).click();
	await expect(
		page.getByRole('heading', { name: 'Family, children & dependents', exact: true })
	).toBeVisible();

	// Fold and re-expand Guided Interview tree
	await page.getByRole('button', { name: 'Collapse Guided Interview sections', exact: true }).click();
	await expect(interviewTree).toHaveCount(0);
	await page.getByRole('button', { name: 'Expand Guided Interview sections', exact: true }).click();
	await expect(interviewTree).toBeVisible();

	// 2. Tax Documents overview removes separate "Use AI & File Imports →" link and opens a dedicated ingestion page per form
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await expect(page.getByRole('button', { name: /Use AI & File Imports/ })).toHaveCount(0);

	// Duplicate Tax Documents sub-navigation is absent; sidebar remains the single navigation source with sparkles pictogram.
	await expect(page.getByRole('navigation', { name: 'Tax Documents Sections' })).toHaveCount(0);
	const sidebarAiBtn = page
		.getByRole('navigation', { name: 'Tax Documents Categories' })
		.getByRole('button', { name: 'AI & File Imports', exact: true });
	await expect(sidebarAiBtn.locator('svg path')).toHaveAttribute('d', /M10 3l1\.6 5\.4/);

	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const editorPage = page.getByRole('region', { name: 'Document Ingestion and Editor' });
	await expect(editorPage).toBeVisible();
	await expect(page.getByRole('button', { name: '+ Add 1099-INT', exact: true })).toHaveCount(0);
	await expect(editorPage.getByRole('navigation', { name: 'Tax Documents Sections' })).toHaveCount(0);

	// Entry-mode tabs keep crisp SVG pictograms while keeping plain accessible names
	const manualTab = editorPage.getByRole('tab', { name: 'Enter boxes manually', exact: true });
	const importTab = editorPage.getByRole('tab', { name: 'Import with AI / File', exact: true });
	await expect(manualTab.locator('svg')).toHaveCount(1);
	await expect(importTab.locator('svg path')).toHaveAttribute('d', /M10 3l1\.6 5\.4/);

	// Belongs to selector shares one horizontal controls row with Enter boxes manually | Import with AI / File
	const manualFormCodeBox = await editorPage.locator('.form-code').boundingBox();
	const ownerLabelBox = await editorPage.locator('label[for="doc-owner-select"]').boundingBox();
	const ownerSelectBox = await editorPage.getByLabel('Belongs to').boundingBox();
	const manualTabBoxBeforeSwitch = await manualTab.boundingBox();
	const importTabBoxBeforeSwitch = await importTab.boundingBox();
	expect(
		manualFormCodeBox &&
			ownerLabelBox &&
			ownerSelectBox &&
			manualTabBoxBeforeSwitch &&
			importTabBoxBeforeSwitch
	).toBeTruthy();
	expect(manualFormCodeBox!.y).toBeLessThan(ownerSelectBox!.y);
	const ownerCenterY = ownerSelectBox!.y + ownerSelectBox!.height / 2;
	const manualTabCenterY = manualTabBoxBeforeSwitch!.y + manualTabBoxBeforeSwitch!.height / 2;
	const importTabCenterY = importTabBoxBeforeSwitch!.y + importTabBoxBeforeSwitch!.height / 2;
	expect(Math.abs(ownerLabelBox!.y + ownerLabelBox!.height / 2 - ownerCenterY)).toBeLessThan(8);
	expect(Math.abs(ownerCenterY - manualTabCenterY)).toBeLessThan(10);
	expect(Math.abs(manualTabCenterY - importTabCenterY)).toBeLessThan(6);
	expect(ownerSelectBox!.x + ownerSelectBox!.width).toBeLessThan(manualTabBoxBeforeSwitch!.x);

	// Integrated "Import with AI / File" tab inside the dedicated Form W-2 page
	await importTab.click();
	const aiRegion = editorPage.getByLabel('Import W-2 with AI (BYOA)');
	const pdfRegion = editorPage.getByRole('region', { name: 'Import W-2 / 1099 PDF (Local Text)' });
	await expect(aiRegion).toBeVisible();
	await expect(pdfRegion).toBeVisible();

	// Layout invariants: top-anchored back button (no generic parent h2 above it), unified heading + tabs,
	// single-line non-stretched inputs, vertical gap between AI and PDF cards, trash pictogram on Delete
	await expect(page.getByRole('heading', { name: 'Income Documents', exact: true })).toHaveCount(0);
	const backBtnBox = await editorPage.getByRole('button', { name: 'Back to Income Documents', exact: true }).boundingBox();
	const formCodeBox = await editorPage.locator('.form-code').boundingBox();
	const importTabBox = await editorPage.getByRole('tab', { name: 'Import with AI / File', exact: true }).boundingBox();
	const aiBox = await aiRegion.boundingBox();
	const pdfBox = await pdfRegion.boundingBox();
	const aiFileBox = await aiRegion.locator('#ai-doc-file-input').boundingBox();
	const aiNoteLabelBox = await aiRegion.locator('label[for="ai-prompt-note"]').boundingBox();
	const aiNoteBox = await aiRegion.locator('#ai-prompt-note').boundingBox();
	const pdfPathLabelBox = await pdfRegion.locator('label[for="tax-pdf-file-path"]').boundingBox();
	const pdfPathBox = await pdfRegion.locator('#tax-pdf-file-path').boundingBox();
	const scanPdfBtnBox = await pdfRegion.getByRole('button', { name: 'Scan PDF', exact: true }).boundingBox();
	const promptBtnBox = await aiRegion.getByRole('button', { name: 'Build Copy/Paste AI Prompt', exact: true }).boundingBox();
	const reviewBtnBox = await aiRegion.getByRole('button', { name: 'Review Pasted Draft', exact: true }).boundingBox();
	const doneBtnBox = await editorPage.getByRole('button', { name: 'Done', exact: true }).boundingBox();
	const deleteBtn = editorPage.getByRole('button', { name: 'Delete this W-2', exact: true });
	const deleteBtnBox = await deleteBtn.boundingBox();
	expect(
		backBtnBox &&
			formCodeBox &&
			importTabBox &&
			aiBox &&
			pdfBox &&
			aiFileBox &&
			aiNoteLabelBox &&
			aiNoteBox &&
			pdfPathLabelBox &&
			pdfPathBox &&
			scanPdfBtnBox &&
			promptBtnBox &&
			reviewBtnBox &&
			doneBtnBox &&
			deleteBtnBox
	).toBeTruthy();
	// Back button sits at the very top above the form title; controls bar sits below the form title
	expect(backBtnBox!.y).toBeLessThan(formCodeBox!.y);
	expect(formCodeBox!.y).toBeLessThan(importTabBox!.y);
	// No edge-to-edge stretched file/note/path inputs; single-line horizontal rows on desktop
	expect(aiFileBox!.width).toBeLessThan(aiBox!.width * 0.65);
	expect(aiNoteBox!.width).toBeLessThan(aiBox!.width * 0.65);
	expect(pdfPathBox!.width).toBeLessThan(pdfBox!.width * 0.65);
	expect(Math.abs(aiNoteLabelBox!.y - aiNoteBox!.y)).toBeLessThan(14);
	expect(Math.abs(aiNoteBox!.y - promptBtnBox!.y)).toBeLessThan(14);
	expect(Math.abs(pdfPathLabelBox!.y - pdfPathBox!.y)).toBeLessThan(14);
	expect(Math.abs(pdfPathBox!.y - scanPdfBtnBox!.y)).toBeLessThan(14);
	// Card gap, compact buttons, footer placement, and trash pictogram on Delete
	expect(pdfBox!.y - (aiBox!.y + aiBox!.height)).toBeGreaterThanOrEqual(12);
	expect(promptBtnBox!.width).toBeLessThan(aiBox!.width * 0.7);
	expect(reviewBtnBox!.width).toBeLessThan(aiBox!.width * 0.7);
	expect(doneBtnBox!.y).toBeGreaterThanOrEqual(pdfBox!.y + pdfBox!.height - 1);
	expect(deleteBtnBox!.y).toBeGreaterThanOrEqual(pdfBox!.y + pdfBox!.height - 1);
	await expect(deleteBtn.locator('svg')).toHaveCount(1);

	const draftJson = [
		'```json',
		JSON.stringify({
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [
				{
					kind: 'w2',
					owner: 'taxpayer',
					boxes: {
						c: 'Synthetic Inline AI Corp',
						'1': '82500.00',
						'2': '11000.00'
					}
				}
			],
			facts: {}
		}),
		'```'
	].join('\n');

	await aiRegion.locator('#ai-paste-json').fill(draftJson);
	await aiRegion.getByRole('button', { name: 'Review Pasted Draft', exact: true }).click();
	const reviewActions = aiRegion.locator('.review-actions');
	const discardBox = await reviewActions.getByRole('button', { name: 'Discard', exact: true }).boundingBox();
	const saveBox = await reviewActions.getByRole('button', { name: 'Save', exact: true }).boundingBox();
	const actionsBox = await reviewActions.boundingBox();
	expect(discardBox && saveBox && actionsBox).toBeTruthy();
	expect(discardBox!.x + discardBox!.width).toBeLessThanOrEqual(saveBox!.x);
	expect(actionsBox!.x + actionsBox!.width - (saveBox!.x + saveBox!.width)).toBeLessThanOrEqual(4);
	await reviewActions.getByRole('button', { name: 'Save', exact: true }).click();

	// Replaces untouched blank placeholder W-2 cleanly (1 W-2 total) and shows extracted box 1 ($82,500.00)
	await expect(editorPage.locator('.box-1 input')).toHaveValue('$82,500.00');
	const docs = (await driver.call('get_documents')) as Array<{ kind: string }>;
	expect(docs.filter((d) => d.kind === 'w2')).toHaveLength(1);

	// Flattened compact form UI: Box [a] badge + label sit on the same row and fields have no nested box borders
	const numBoxA = await editorPage.locator('.box-a .box-num').boundingBox();
	const labelBoxA = await editorPage.locator('.box-a .box-label').boundingBox();
	const box1BorderStyle = await editorPage
		.locator('.box-1')
		.evaluate((el) => getComputedStyle(el).borderTopStyle);
	expect(numBoxA && labelBoxA).toBeTruthy();
	expect(Math.abs(numBoxA!.y - labelBoxA!.y)).toBeLessThan(10);
	expect(labelBoxA!.x).toBeGreaterThan(numBoxA!.x);
	expect(box1BorderStyle).toBe('none');

	// Added documents list and "Add a Form" picker live in separate views without a redundant "Add a Form" tab
	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents \(1\)/ })).toBeVisible();
	await expect(page.getByRole('tab', { name: 'Add a Form', exact: true })).toHaveCount(0);
	await expect(page.getByRole('tab', { name: /Your Documents/ })).toHaveCount(0);
	await expect(page.getByRole('button', { name: '+ Add 1099-B', exact: true })).toHaveCount(0);

	// Clicking anywhere on the added-document row (title/summary or middle empty space) opens view/edit
	const docRow = page.locator('.added-doc-card').first();
	const rowBox = await docRow.boundingBox();
	expect(rowBox).toBeTruthy();
	await page.mouse.move(rowBox!.x + rowBox!.width * 0.45, rowBox!.y + rowBox!.height / 2);
	const middleCursor = await page.evaluate((pt) => {
		const el = document.elementFromPoint(pt.x, pt.y);
		return el ? getComputedStyle(el).cursor : '';
	}, { x: rowBox!.x + rowBox!.width * 0.45, y: rowBox!.y + rowBox!.height / 2 });
	expect(middleCursor).toBe('pointer');

	await page.mouse.click(rowBox!.x + rowBox!.width * 0.45, rowBox!.y + rowBox!.height / 2);
	await expect(editorPage).toBeVisible();
	await expect(editorPage.locator('.box-1 input')).toHaveValue('$82,500.00');
	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents \(1\)/ })).toBeVisible();

	const infoBox = await docRow.locator('.added-doc-info').boundingBox();
	expect(infoBox).toBeTruthy();
	await page.mouse.click(infoBox!.x + infoBox!.width / 2, infoBox!.y + infoBox!.height / 2);
	await expect(editorPage).toBeVisible();
	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents \(1\)/ })).toBeVisible();

	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents/ })).toHaveCount(0);
	await expect(page.getByRole('button', { name: '+ Add 1099-B', exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Back to Your Documents (1)', exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Back to Your Documents (1)', exact: true }).locator('svg')).toHaveCount(1);

	// 3. Dedicated 1099-B page integrates 1099-B CSV + AI import without a separate redirect banner,
	//    and enforces the same compact UI rules (bounded payer input, slide switch, trash pictogram)
	await page.getByRole('button', { name: '+ Add 1099-B', exact: true }).click();
	await expect(editorPage.getByRole('button', { name: /Import 1099-B CSV →/ })).toHaveCount(0);
	const card1099bBox = await editorPage.locator('.paper-w2-card').boundingBox();
	const payerBox = await editorPage.locator('.payer-box input').boundingBox();
	expect(card1099bBox && payerBox).toBeTruthy();
	expect(payerBox!.width).toBeLessThan(card1099bBox!.width * 0.65);
	await expect(editorPage.getByRole('switch', { name: /Covered security/i })).toBeVisible();
	await expect(editorPage.getByRole('button', { name: 'Delete this Document', exact: true }).locator('svg')).toHaveCount(1);
	await editorPage.getByRole('tab', { name: 'Import with AI / File', exact: true }).click();
	await expect(editorPage.getByLabel('Import 1099-B with AI (BYOA)')).toBeVisible();
	await expect(editorPage.getByRole('heading', { name: 'Import Brokerage 1099-B CSV', exact: true })).toBeVisible();

	// Clicking Delete on a row deletes cleanly without opening the document editor
	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents \(2\)/ })).toBeVisible();
	await page.locator('.added-doc-card').nth(1).getByRole('button', { name: 'Delete', exact: true }).click();
	await expect(page.getByRole('heading', { name: /Added Income Documents \(1\)/ })).toBeVisible();
	await expect(editorPage).toHaveCount(0);
});

test('Form W-2 supports Boxes 7-20, >4 Box 12 items (C/D/DD/V + item 5 W), Box b EIN states, Box 13 checkboxes, and Box 14 (VPDI)', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const editorPage = page.getByRole('region', { name: 'Document Ingestion and Editor' });
	await expect(editorPage).toBeVisible();

	// Box b Employer EIN: starts blank with warning styling, shows red error on malformed input,
	// and auto-formats a valid 9-digit EIN into XX-XXXXXXX while clearing warnings/errors.
	const einInput = editorPage.getByLabel('Employer EIN');
	await expect(einInput).toHaveValue('');
	await expect(einInput).toHaveClass(/box-input-warning/);
	await expect(einInput).not.toHaveAttribute('aria-invalid', 'true');
	await expect(editorPage.getByText(/Optional for paper Form 1040/i)).toBeVisible();

	await einInput.fill('12-34');
	await einInput.blur();
	await expect(einInput).toHaveAttribute('aria-invalid', 'true');
	await expect(einInput).toHaveClass(/box-input-error/);
	await expect(editorPage.getByRole('alert')).toContainText('9-digit EIN');

	await einInput.fill('123456789'); // pii-ok: synthetic test EIN
	await einInput.blur();
	await expect(einInput).toHaveValue('12-3456789'); // pii-ok: synthetic test EIN
	await expect(einInput).not.toHaveAttribute('aria-invalid', 'true');
	await expect(einInput).not.toHaveClass(/box-input-warning|box-input-error/);

	// Box 13 renders all three IRS Form W-2 checkboxes as standard checkboxes (not role="switch")
	await expect(editorPage.getByRole('switch')).toHaveCount(0);
	const statutoryCb = editorPage.getByRole('checkbox', { name: 'Statutory employee', exact: true });
	const retirementCb = editorPage.getByRole('checkbox', { name: 'Retirement plan', exact: true });
	const sickPayCb = editorPage.getByRole('checkbox', { name: 'Third-party sick pay', exact: true });
	await expect(statutoryCb).toBeVisible();
	await expect(retirementCb).toBeVisible();
	await expect(sickPayCb).toBeVisible();
	await retirementCb.check();
	await sickPayCb.check();

	// Enter 5 Box 12 items (12a-12d + dynamic 5th item)
	await editorPage.getByLabel('Box 12a code').selectOption('C');
	await editorPage.getByLabel('Box 12a amount').fill('320.00');
	await editorPage.getByLabel('Box 12a amount').blur();

	await editorPage.getByRole('button', { name: '+ Add Box 12 item', exact: true }).click();
	await editorPage.getByLabel('Box 12b code').selectOption('D');
	await editorPage.getByLabel('Box 12b amount').fill('23500.00');
	await editorPage.getByLabel('Box 12b amount').blur();

	await editorPage.getByRole('button', { name: '+ Add Box 12 item', exact: true }).click();
	await editorPage.getByLabel('Box 12c code').selectOption('DD');
	await editorPage.getByLabel('Box 12c amount').fill('14200.00');
	await editorPage.getByLabel('Box 12c amount').blur();

	await editorPage.getByRole('button', { name: '+ Add Box 12 item', exact: true }).click();
	await editorPage.getByLabel('Box 12d code').selectOption('V');
	await editorPage.getByLabel('Box 12d amount').fill('5000.00');
	await editorPage.getByLabel('Box 12d amount').blur();

	await editorPage.getByRole('button', { name: '+ Add Box 12 item', exact: true }).click();
	await editorPage.getByLabel('Box 12 item 5 code').selectOption('W');
	await editorPage.getByLabel('Box 12 item 5 amount').fill('4300.00');
	await editorPage.getByLabel('Box 12 item 5 amount').blur();

	// Add Box 14 VPDI item and verify persistence
	await editorPage.getByRole('button', { name: '+ Add Box 14 item', exact: true }).click();
	await editorPage.getByLabel('Box 14 item 1 description').fill('VPDI');
	await editorPage.getByLabel('Box 14 item 1 description').blur();
	await editorPage.getByLabel('Box 14 item 1 amount').fill('1450.00');
	await editorPage.getByLabel('Box 14 item 1 amount').blur();

	// Fill Box 7 tips and Local Tax boxes 18-20
	await editorPage.getByLabel('Box 7 Social security tips').fill('500.00');
	await editorPage.getByLabel('Box 7 Social security tips').blur();
	await editorPage.getByLabel('Box 18 Local wages, tips, etc.').fill('80000.00');
	await editorPage.getByLabel('Box 18 Local wages, tips, etc.').blur();
	await editorPage.getByLabel('Box 19 Local income tax').fill('2100.00');
	await editorPage.getByLabel('Box 19 Local income tax').blur();
	await editorPage.getByLabel('Box 20 Locality name').fill('NYC');
	await editorPage.getByLabel('Box 20 Locality name').blur();

	// Wait for serialized update_document queue to flush to the Rust engine
	await expect
		.poll(async () => {
			const docs = (await driver.call('get_documents')) as Array<{
				kind: string;
				data: Record<string, string>;
			}>;
			return docs.find((d) => d.kind === 'w2')?.data;
		})
		.toMatchObject({
			b: '12-3456789', // pii-ok: synthetic test EIN
			'7': '500.00',
			'12a.code': 'C',
			'12a.amount': '320.00',
			'12b.code': 'D',
			'12b.amount': '23500.00',
			'12c.code': 'DD',
			'12c.amount': '14200.00',
			'12d.code': 'V',
			'12d.amount': '5000.00',
			'12.4.code': 'W',
			'12.4.amount': '4300.00',
			'13.retirement': 'true',
			'13.sick_pay': 'true',
			'14.0.label': 'VPDI',
			'14.0.amount': '1450.00',
			'18': '80000.00',
			'19': '2100.00',
			'20': 'NYC'
		});

	// Verify Box 12 Code W feeds California Schedule CA Line 1h in the real engine
	const caSchCa = (await driver.call('get_form', { form: 'ca.schca' })) as {
		lines: Array<{ id: string; value: string | null }>;
	};
	const l1h = caSchCa.lines.find((line) => line.id === 'ca.schca.l1h.c');
	expect(l1h?.value).toBe('4300.00');

	// California VPDI in Box 14 is persisted without emitting a blocking us.w2.0.box14 diagnostic
	// or highlighting Box 14 with .box-attention
	const box14Section = editorPage.locator('[data-attention-box="box-14"]');
	const diagsWithVpdi = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
	expect(diagsWithVpdi.some((d) => d.ids.includes('us.w2.0.box14'))).toBe(false);
	await expect(box14Section).not.toHaveClass(/box-attention/);

	// Adding an unrecognized Box 14 item ("Union dues") triggers us.w2.0.box14 and highlights Box 14,
	// and removing that item clears both while keeping VPDI saved and clean
	await editorPage.getByRole('button', { name: '+ Add Box 14 item', exact: true }).click();
	await editorPage.getByLabel('Box 14 item 2 description').fill('Union dues');
	await editorPage.getByLabel('Box 14 item 2 description').blur();
	await editorPage.getByLabel('Box 14 item 2 amount').fill('300.00');
	await editorPage.getByLabel('Box 14 item 2 amount').blur();

	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.includes('us.w2.0.box14'));
		})
		.toBe(true);
	await expect(box14Section).toHaveClass(/box-attention/);

	await editorPage.getByRole('button', { name: 'Remove Box 14 item 2', exact: true }).click();
	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.includes('us.w2.0.box14'));
		})
		.toBe(false);
	await expect(box14Section).not.toHaveClass(/box-attention/);

	// Verify zero horizontal overflow on desktop and mobile (390x844)
	expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(editorPage).toBeVisible();
	expect(await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)).toBe(true);
});

test('MFJ multi-1099-R: Belongs to dropdown binds forms to taxpayer vs spouse and persists through Rust engine', async ({
	page,
	driver
}) => {
	await start(page);
	await driver.call('set_fact', { id: 'us.filing_status', value: 'mfj' });
	await driver.call('set_fact', { id: 'id.taxpayer.name.first', value: 'Alex' });
	await driver.call('set_fact', { id: 'id.spouse.name.first', value: 'Jordan' });

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	// Rule 4b: adding a form opens its dedicated editor page instead of expanding under the catalog.
	await expectOpensSeparateSurface(
		page,
		page.getByRole('button', { name: '+ Add 1099-R', exact: true }),
		'Add 1099-R'
	);

	const editorPage = page.getByRole('region', { name: 'Document Ingestion and Editor' });
	await expect(editorPage).toBeVisible();
	await expect(editorPage.getByLabel('Belongs to')).toHaveValue('taxpayer');
	const mfjOwnerBox = await editorPage.getByLabel('Belongs to').boundingBox();
	const mfjManualTabBox = await editorPage
		.getByRole('tab', { name: 'Enter boxes manually', exact: true })
		.boundingBox();
	expect(mfjOwnerBox && mfjManualTabBox).toBeTruthy();
	expect(
		Math.abs(
			mfjOwnerBox!.y +
				mfjOwnerBox!.height / 2 -
				(mfjManualTabBox!.y + mfjManualTabBox!.height / 2)
		)
	).toBeLessThan(10);
	expect(mfjOwnerBox!.x + mfjOwnerBox!.width).toBeLessThan(mfjManualTabBox!.x);

	const grossInput = editorPage.locator('.box-1 input');
	await grossInput.focus();
	await grossInput.fill('15000');
	await grossInput.blur();
	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();

	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-R', exact: true }).click();
	await expect(editorPage).toBeVisible();

	await grossInput.focus();
	await grossInput.fill('9000');
	await grossInput.blur();
	await editorPage.getByLabel('Belongs to').selectOption('spouse');

	await expect
		.poll(async () => {
			const docs = (await driver.call('get_documents')) as Array<{ kind: string; owner: string }>;
			return docs.filter((d) => d.kind === '1099-r').map((d) => d.owner);
		})
		.toEqual(['taxpayer', 'spouse']);

	await editorPage.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Added Income Documents (2)', exact: true })).toBeVisible();

	const pills = page.locator('.added-doc-card .doc-owner-pill');
	await expect(pills).toHaveCount(2);
	await expect(pills.nth(0)).toHaveText('Alex');
	await expect(pills.nth(1)).toHaveText('Jordan');

	// Taxpayer and spouse lists are grouped by person and use uniform neutral pill styling
	const ownerGroups = page.locator('.owner-doc-group');
	await expect(ownerGroups).toHaveCount(2);
	await expect(ownerGroups.nth(0)).toHaveAttribute('aria-label', 'Alex (You)');
	await expect(ownerGroups.nth(1)).toHaveAttribute('aria-label', 'Jordan (Spouse)');
	const pillStyles = await pills.evaluateAll((els) =>
		els.map((el) => {
			const cs = getComputedStyle(el);
			return { bg: cs.backgroundColor, color: cs.color, border: cs.borderColor };
		})
	);
	expect(pillStyles[1]).toEqual(pillStyles[0]);

	// Reopen second 1099-R to verify owner selection persisted
	await page.locator('.added-doc-card').nth(1).getByRole('button', { name: 'Edit', exact: true }).click();
	await expect(editorPage.getByLabel('Belongs to')).toHaveValue('spouse');
});

test('Live Return Ledger shows Refund/Owed after Total Tax as plain colored text without badge', async ({
	page,
	driver
}) => {
	await start(page);
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		boxes: {
			'1': '90000.00',
			'2': '22000.00',
			'15': 'CA',
			'16': '90000.00',
			'17': '8500.00'
		}
	});
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');

	const inspector = page.getByLabel('Return Inspector');
	await expect(inspector).toBeVisible();
	await expect(inspector.locator('.ledger-pill')).toHaveCount(0);

	const cards = inspector.locator('.ledger-card');
	await expect(cards).toHaveCount(2);
	await expect(cards.nth(0)).toContainText('$90,000.00');

	for (let i = 0; i < 2; i++) {
		const card = cards.nth(i);
		const rows = card.locator('.metric-row');
		await expect(rows).toHaveCount(3);
		await expect(rows.nth(0)).toContainText('AGI');
		await expect(rows.nth(1)).toContainText('Total Tax');
		await expect(rows.nth(2)).toContainText(/Refund|Owed|Balanced/);

		const layout = await card.evaluate((el) => {
			const agi = el.querySelectorAll('.metric-row')[0] as HTMLElement;
			const tax = el.querySelectorAll('.metric-row')[1] as HTMLElement;
			const bal = el.querySelectorAll('.metric-row')[2] as HTMLElement;
			const balStyle = getComputedStyle(bal);
			const agiStyle = getComputedStyle(agi);
			const balValStyle = getComputedStyle(bal.querySelector('span:last-child')!);
			return {
				agiTop: agi.getBoundingClientRect().top,
				taxTop: tax.getBoundingClientRect().top,
				balTop: bal.getBoundingClientRect().top,
				balBg: balStyle.backgroundColor,
				balBorder: balStyle.borderTopWidth,
				balFontSize: balStyle.fontSize,
				agiFontSize: agiStyle.fontSize,
				balLabelColor: balStyle.color,
				agiLabelColor: agiStyle.color,
				balValColor: balValStyle.color
			};
		});

		expect(layout.agiTop).toBeLessThan(layout.taxTop);
		expect(layout.taxTop).toBeLessThan(layout.balTop);
		expect(layout.balBg).toBe('rgba(0, 0, 0, 0)');
		expect(layout.balBorder).toBe('0px');
		expect(layout.balFontSize).toBe(layout.agiFontSize);
		expect(layout.balLabelColor).not.toBe(layout.agiLabelColor);
		expect(layout.balValColor).toBe(layout.balLabelColor);
	}
});

test('Form 1099-DIV: zero Box 2c stays clean, positive Box 2c highlights & focuses via Go to Box 2c, and clearing resolves it', async ({
	page,
	driver
}) => {
	await start(page);
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');

	// Simulate brokerage-imported 1099-DIV with explicit $0.00 in Box 2c and Box 7 plus real Box 5.
	await driver.call('add_document', {
		kind: '1099-div',
		owner: 'taxpayer',
		boxes: {
			payer: 'Synthetic Brokerage LLC',
			'1a': '5400.00',
			'1b': '4200.00',
			'2a': '500.00',
			'2b': '0.00',
			'2c': '0.00',
			'2d': '0.00',
			'4': '0.00',
			'5': '210.00',
			'7': '0.00',
			'8': 'See detail'
		}
	});

	// Zero Box 2c and zero Box 7 must NOT emit Unsupported diagnostics on TY2025.
	const initialDiags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
	expect(initialDiags.some((d) => d.ids.some((id) => id.includes('box2c')))).toBe(false);
	expect(initialDiags.some((d) => d.ids.some((id) => id.includes('foreign_tax')))).toBe(false);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: 'Edit', exact: true }).first().click();

	const editorPage = page.getByRole('region', { name: 'Document Ingestion and Editor' });
	await expect(editorPage).toBeVisible();
	await expect(editorPage.getByLabel('Box 5 Section 199A dividends')).toHaveValue('$210.00');

	const box2cContainer = editorPage.locator('[data-attention-box="box-2c"]');
	const box2cInput = editorPage.getByLabel('Box 2c Section 1202 gain');
	await expect(box2cContainer).toBeVisible();
	await expect(box2cContainer).not.toHaveClass(/box-attention/);

	// Entering positive Section 1202 gain in Box 2c triggers Unsupported, highlights Box 2c,
	// and Go to Box 2c focuses the Box 2c input.
	await box2cInput.focus();
	await box2cInput.fill('125.00');
	await box2cInput.blur();

	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.includes('us.1099-div.0.box2c'));
		})
		.toBe(true);
	await expect(box2cContainer).toHaveClass(/box-attention/);

	await editorPage.getByRole('button', { name: 'Go to Box 2c →', exact: true }).click();
	await expect(box2cInput).toBeFocused();

	// Clearing Box 2c back to $0.00 immediately clears the diagnostic and attention highlight.
	await box2cInput.focus();
	await box2cInput.fill('0');
	await box2cInput.blur();

	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.includes('us.1099-div.0.box2c'));
		})
		.toBe(false);
	await expect(box2cContainer).not.toHaveClass(/box-attention/);

	// Entering positive Box 7 (Foreign tax paid) reveals actionable Foreign Tax Creditability
	// controls, highlights the section, and lets the user clear the warning in one click.
	const box7Input = editorPage.getByLabel('Box 7 Foreign tax paid');
	await box7Input.focus();
	await box7Input.fill('24.50');
	await box7Input.blur();

	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.includes('us.1099-div.0.foreign_tax.is_eligible'));
		})
		.toBe(true);

	const foreignTaxSection = editorPage.getByTestId('foreign-tax-creditability-section');
	await expect(foreignTaxSection).toBeVisible();
	await expect(foreignTaxSection).toHaveClass(/box-attention/);

	await editorPage.getByRole('button', { name: 'Go to Foreign Tax Creditability →', exact: true }).click();
	const eligibleCheckbox = foreignTaxSection.getByRole('checkbox', {
		name: 'Confirm statement creditability, holding period, and country eligibility'
	});
	await expect(eligibleCheckbox).toHaveClass(/t4a-checkbox/);
	await expect(eligibleCheckbox).toHaveClass(/is-verified/);
	await expect(eligibleCheckbox).toBeFocused();

	await foreignTaxSection.getByRole('button', { name: 'Confirm eligible ($0 disallowances)', exact: true }).click();
	await expect
		.poll(async () => {
			const diags = (await driver.call('get_diagnostics')) as Array<{ ids: string[] }>;
			return diags.some((d) => d.ids.some((id) => id.startsWith('us.1099-div.0.foreign_tax.')));
		})
		.toBe(false);
	await expect(foreignTaxSection).not.toHaveClass(/box-attention/);
	await expect(eligibleCheckbox).toBeChecked();
	await expect
		.poll(async () => eligibleCheckbox.evaluate((el) => getComputedStyle(el).backgroundColor))
		.toBe('rgb(4, 120, 87)');
	await expect(foreignTaxSection.getByLabel('Refundable excess foreign tax withholding')).toHaveValue('$0.00');
	await expect(foreignTaxSection.getByLabel('Related-payment foreign tax withholding')).toHaveValue('$0.00');
	await expect(foreignTaxSection.getByText('Statement confirmed')).toBeVisible();

	// Verify UI craft invariants: bounded payer input, SVG delete icon, zero horizontal overflow.
	const cardBox = await editorPage.locator('.paper-w2-card').boundingBox();
	const payerBox = await editorPage.getByLabel('Payer / Filer / Lender name').boundingBox();
	expect(cardBox && payerBox).toBeTruthy();
	expect(payerBox!.width).toBeLessThan(cardBox!.width * 0.72);
	expect(
		await editorPage.getByRole('button', { name: 'Delete this Document', exact: true }).locator('svg').count()
	).toBe(1);
	expect(
		await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)
	).toBe(true);

	await page.setViewportSize({ width: 390, height: 844 });
	await expect(box2cContainer).toBeVisible();
	await expect(foreignTaxSection).toBeVisible();
	expect(
		await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)
	).toBe(true);

	// Return-level link jumps straight to Guided Interview -> Foreign Tax Credit.
	await page.setViewportSize({ width: 1280, height: 900 });
	await foreignTaxSection.getByRole('button', { name: 'Open Foreign Tax Credit questions →', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Foreign Tax Credit', exact: true })).toBeVisible();
});

test('UI Guidelines guardrail: Schedule C, Rental Property, and Dependents enforce flat tabs, compact [+] add, bounded inputs, and zero uxaudit auto-flags', async ({
	page
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	async function assertCleanUiGuidelines(screenLabel: string) {
		const rawProbe = await page.evaluate(collectDomProbe);
		const analyzed = analyzeDomProbe(rawProbe, { pageErrors: [], consoleErrors: [] });
		expect(analyzed.mismatchedQuestionGrids, `${screenLabel}: mismatchedQuestionGrids`).toEqual([]);
		expect(analyzed.stretchedInputs, `${screenLabel}: stretchedInputs`).toEqual([]);
		expect(analyzed.stretchedButtons, `${screenLabel}: stretchedButtons`).toEqual([]);
		expect(analyzed.midPageBackButtons, `${screenLabel}: midPageBackButtons`).toEqual([]);
		expect(analyzed.horizontalOverflowPx, `${screenLabel}: horizontalOverflowPx`).toBe(0);
		expect(analyzed.autoFlags, `${screenLabel}: autoFlags`).toEqual([]);
	}

	// 1. Schedule C (Self-Employment & Freelance)
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Self-Employment & Freelance (Schedule C)');

	// Parent "Wages & Income" banner is hidden so ← Back to topics stays top-anchored (Rule 4)
	await expect(page.locator('.income-hub .hub-banner')).toHaveCount(0);

	const bizGroup = group(page, 'us.schc');
	await add(page, 'us.schc', 1);

	// Flat underline tabs with no Remove inside tablist, plus compact [+] add button on the tab row
	const tablist = bizGroup.getByRole('tablist', { name: 'Business tabs' });
	await expect(tablist).toBeVisible();
	await expect(tablist.locator('.btn-remove-entry')).toHaveCount(0);
	const tab1 = tablist.getByRole('tab', { name: 'Business 1', exact: true });
	const addTabBtn = bizGroup.getByRole('button', { name: 'Add another business', exact: true });
	const tab1Box = await tab1.boundingBox();
	const addBtnBox = await addTabBtn.boundingBox();
	expect(tab1Box && addBtnBox).toBeTruthy();
	expect(addBtnBox!.width, '[+] button must stay compact, never stretched full-width').toBeLessThan(60);
	expect(Math.abs(tab1Box!.y - addBtnBox!.y), '[+] button should share the tab bar row').toBeLessThan(12);

	// Inputs pack into multi-column 12-column rows and stay bounded (Rule 1)
	const activityBox = await page.locator('[id="input-us.schc.0.l0.business.activity"]').boundingBox();
	const naicsBox = await page.locator('[id="input-us.schc.0.l0.business.code"]').boundingBox();
	const receiptsBox = await page.locator('[id="input-us.schc.0.gross_receipts"]').boundingBox();
	const returnsBox = await page.locator('[id="input-us.schc.0.returns_and_allowances"]').boundingBox();
	const otherIncBox = await page.locator('[id="input-us.schc.0.other_income"]').boundingBox();
	expect(activityBox && naicsBox && receiptsBox && returnsBox && otherIncBox).toBeTruthy();
	expect(naicsBox!.width, '6-digit NAICS input must be compact').toBeLessThan(240);
	expect(Math.abs(activityBox!.y - naicsBox!.y), 'Activity and NAICS should share one row').toBeLessThan(28);
	expect(receiptsBox!.width, 'Line 1 money input must stay bounded').toBeLessThan(300);
	expect(Math.abs(receiptsBox!.y - returnsBox!.y), 'Part I income inputs should sit on one 3-col row').toBeLessThan(28);
	expect(Math.abs(receiptsBox!.y - otherIncBox!.y), 'Part I income inputs should sit on one 3-col row').toBeLessThan(28);

	await assertCleanUiGuidelines('Schedule C (1 business)');

	// Principal Business Code (NAICS) finder modal suggests 611000 for "Piano Private Tutoring" and fills Line B
	const activityInput = page.locator('[id="input-us.schc.0.l0.business.activity"]');
	await activityInput.fill('Piano Private Tutoring');
	await activityInput.blur();
	await page.getByRole('button', { name: 'Find code', exact: true }).click();
	const codeModal = page.getByRole('dialog', { name: 'Find Principal Business Code (NAICS)' });
	await expect(codeModal).toBeVisible();
	await expect(codeModal.getByText('Suggested for “Piano Private Tutoring”')).toBeVisible();
	const searchInput = codeModal.getByRole('searchbox', { name: /Search business activity/i });
	await searchInput.fill('software');
	await expect(codeModal.getByRole('option', { name: /541510/ })).toBeVisible();
	await searchInput.fill('');
	await codeModal.getByRole('option', { name: /611000/ }).first().click();
	await expect(codeModal).toHaveCount(0);
	await expect(page.locator('[id="input-us.schc.0.l0.business.code"]')).toHaveValue('611000');
	await expect(page.getByText(/Educational services \(including schools/i)).toBeVisible();

	// Selecting a NAICS code adds the description caption below Line B; sibling fields on that row
	// (Line A activity, Line C name) must stay top-aligned instead of dropping to the bottom.
	const actCardBox = await page.locator('[id="q-us.schc.0.l0.business.activity"]').boundingBox();
	const nameCardBox = await page.locator('[id="q-us.schc.0.business_name"]').boundingBox();
	const codeCardBox = await page.locator('[id="q-us.schc.0.l0.business.code"]').boundingBox();
	expect(actCardBox && nameCardBox && codeCardBox).toBeTruthy();
	expect(Math.abs(actCardBox!.y - codeCardBox!.y), 'NAICS caption must not push Line A card downward').toBeLessThanOrEqual(2);
	expect(Math.abs(nameCardBox!.y - codeCardBox!.y), 'NAICS caption must not push Line C card downward').toBeLessThanOrEqual(2);
	await assertCleanUiGuidelines('Schedule C (1 business + NAICS 611000)');

	// Adding a second business keeps tabs clean and still passes all UI guidelines
	await add(page, 'us.schc', 2);
	await expect(tablist.getByRole('tab', { name: 'Business 2', exact: true })).toHaveAttribute('aria-selected', 'true');
	await assertCleanUiGuidelines('Schedule C (2 businesses)');

	// Mobile responsiveness check (390x844)
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('[id="input-us.schc.1.gross_receipts"]')).toBeVisible();
	expect(
		await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)
	).toBe(true);
	await page.setViewportSize({ width: 1480, height: 960 });

	// Bottom "Done" button exits the open topic back to the Wages & Income hub
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.locator('.income-hub .hub-banner')).toBeVisible();

	// Entered topic cards and "Entered" badges render green (--refund), distinct from blue user action buttons
	const schcTopicCard = page.locator('.topic-card.active-topic', { hasText: 'Self-Employment & Freelance' });
	const enteredTopicBadge = schcTopicCard.locator('.topic-badge');
	await expect(enteredTopicBadge).toHaveText('Entered');
	await expect
		.poll(async () =>
			enteredTopicBadge.evaluate((el) => {
				const cs = getComputedStyle(el);
				return { color: cs.color, bg: cs.backgroundColor };
			})
		)
		.toEqual({ color: 'rgb(4, 120, 87)', bg: 'rgb(236, 253, 245)' });
	await expect
		.poll(async () => schcTopicCard.evaluate((el) => getComputedStyle(el).borderTopColor))
		.toBe('rgb(4, 120, 87)');

	// 2. Schedule E (Rental Properties) — sibling sectioned RepeatGroupList
	await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
	await expect(page.locator('.income-hub .hub-banner')).toHaveCount(0);
	await add(page, 'us.rental.property', 1);
	await expect(page.getByRole('radio', { name: 'In the U.S.', exact: true })).toBeVisible();
	await expect(
		page.getByRole('radio', { name: 'Foreign country (outside the U.S.)', exact: true })
	).toBeVisible();
	await page.getByRole('radio', { name: 'Full year (365 days)', exact: true }).click();
	await page.getByRole('radio', { name: 'None (0 days)', exact: true }).click();
	const rentalLabels = await group(page, 'us.rental.property').locator('.question-label').allInnerTexts();
	expect(rentalLabels.some((lbl) => /^Rental\s+property\b/i.test(lbl.trim()))).toBe(false);
	await expect(group(page, 'us.rental.property').getByLabel('Rents received (Line 3)')).toBeVisible();
	await expect(group(page, 'us.rental.property').getByLabel('Repairs (Line 14)')).toBeVisible();
	await assertCleanUiGuidelines('Schedule E Rental Property (U.S.)');

	// Verify rich (i) popover with Example on a rental expense
	const repairsCard = page.locator('[id="q-us.rental.property.0.l14"]');
	await repairsCard.getByRole('button', { name: 'Explain' }).click();
	const helpRegion = page.getByRole('region', { name: 'Help text' });
	await expect(helpRegion).toBeVisible();
	await expect(helpRegion).toContainText('Example:');
	await page.keyboard.press('Escape');

	// Switch to foreign rental and verify Foreign Property Depreciation section + clean layout
	await page.getByRole('radio', { name: 'Foreign country (outside the U.S.)', exact: true }).click();
	const foreignDepSection = page.locator('[data-section="rental-foreign-depreciation"]');
	await expect(
		page.getByRole('heading', { name: 'Foreign Property Depreciation (30-Year ADS, Line 18)' })
	).toBeVisible();
	const foreignDepStrip = page.getByTestId('rental-depreciation-summary');
	await expect(foreignDepStrip).toHaveCount(1);
	await expect(foreignDepStrip).toBeVisible();
	const depStripBox = await foreignDepStrip.boundingBox();
	const foreignDepBox = await foreignDepSection.boundingBox();
	expect(depStripBox && foreignDepBox && depStripBox.y < foreignDepBox.y).toBe(true);
	await assertCleanUiGuidelines('Schedule E Rental Property (Foreign)');

	// 3. Personal Step 3 (Children & Dependents) — sibling RepeatGroupList
	await openStage(page, 'Personal & Family');
	await openPersonalStep(page, '3. Family & Dependents');
	await add(page, 'us.person', 1);
	await assertCleanUiGuidelines('Step 3 Children & Dependents');
});

test('Guided Investments wizard handles crypto sale ($435.13), multi-year capital loss carryover ledger, and Tier 1/2 guided topics with zero uxaudit auto-flags', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	// Set filing status and wages so Schedule D carryover & medical 7.5% floor compute realistically
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: { c: 'Synthetic Corp', b: '00-0000001', '1': '95000.00', '2': '15000.00' } // pii-ok: synthetic test EIN
	});

	async function assertCleanUiGuidelines(screenLabel: string) {
		const rawProbe = await page.evaluate(collectDomProbe);
		const analyzed = analyzeDomProbe(rawProbe, { pageErrors: [], consoleErrors: [] });
		expect(analyzed.mismatchedQuestionGrids, `${screenLabel}: mismatchedQuestionGrids`).toEqual([]);
		expect(analyzed.stretchedInputs, `${screenLabel}: stretchedInputs`).toEqual([]);
		expect(analyzed.stretchedButtons, `${screenLabel}: stretchedButtons`).toEqual([]);
		expect(analyzed.midPageBackButtons, `${screenLabel}: midPageBackButtons`).toEqual([]);
		expect(analyzed.horizontalOverflowPx, `${screenLabel}: horizontalOverflowPx`).toBe(0);
		expect(analyzed.autoFlags, `${screenLabel}: autoFlags`).toEqual([]);
	}

	// 1. Stocks, Crypto & Investment Details (Phase 1)
	await openStage(page, 'Wages & Income');
	const w2SummaryCard = page.locator('.doc-summary-card.has-docs', { hasText: 'W-2 Wages' });
	const w2CountPill = w2SummaryCard.locator('.doc-count-pill');
	await expect(w2CountPill).toHaveText('1 entered');
	await expect
		.poll(async () =>
			w2CountPill.evaluate((el) => {
				const cs = getComputedStyle(el);
				return { color: cs.color, bg: cs.backgroundColor };
			})
		)
		.toEqual({ color: 'rgb(4, 120, 87)', bg: 'rgb(236, 253, 245)' });
	await expect
		.poll(async () => w2SummaryCard.evaluate((el) => getComputedStyle(el).borderTopColor))
		.toBe('rgb(4, 120, 87)');
	await openTopic(page, 'Stocks, Crypto & Investment Details');
	const invRoot = page.getByTestId('investments-guided-topic');
	await expect(invRoot).toBeVisible();

	// Add crypto sale ($1,435.13 proceeds - $1,000.00 basis = $435.13 gain -> Form 8949 Box I).
	// docs/UI_GUIDELINES.md Rule 4b: Add must open a modal, never expand an editor mid-page.
	await invRoot.getByRole('radio', { name: /Yes — I sold, swapped, or earned crypto/i }).check();
	await expectOpensSeparateSurface(
		page,
		invRoot.getByRole('button', { name: 'Add crypto sale', exact: true }),
		'Add crypto sale'
	);
	await expect(invRoot.getByTestId('capital-sale-row')).toHaveCount(0);
	const saleDialog = page.getByRole('dialog', { name: 'Add crypto sale' });
	await expect(saleDialog).toBeVisible();
	await saleDialog.getByPlaceholder('e.g. 0.15 ETH, Bitcoin, SOL').fill('0.5 ETH');
	await saleDialog.getByLabel('Crypto or capital sale proceeds').fill('1435.13');
	await saleDialog.getByLabel('Crypto or capital sale proceeds').press('Tab');
	await saleDialog.getByLabel('Crypto or capital sale cost basis').fill('1000.00');
	await saleDialog.getByLabel('Crypto or capital sale cost basis').press('Tab');
	await saleDialog.getByRole('checkbox', { name: /Basis & holding period verified/i }).check();
	await saleDialog.getByRole('checkbox', { name: /Wash-sale & record review completed/i }).check();
	await expect(saleDialog).toContainText('$435.13');
	await expect(saleDialog).toContainText('IRS Form 8949 (Short-term, Box I)');
	await saleDialog.getByRole('button', { name: 'Save sale', exact: true }).click();
	await expect(saleDialog).toHaveCount(0);

	const saleRow = invRoot.getByTestId('capital-sale-row');
	await expect(saleRow).toHaveCount(1);
	await expect(saleRow).toContainText('0.5 ETH');
	await expect(saleRow).toContainText('$435.13');
	await expect(saleRow).toContainText('Form 8949 Part I, Box I');
	await expect
		.poll(async () => {
			const docs = (await driver.call('get_documents')) as Array<{ kind: string }>;
			return docs.filter((d) => d.kind === 'capital-sale').length;
		})
		.toBe(1);

	// Edit re-opens the same modal; Cancel discards the draft without touching the saved sale.
	await expectOpensSeparateSurface(
		page,
		saleRow.getByRole('button', { name: 'Edit 0.5 ETH', exact: true }),
		'Edit crypto sale'
	);
	const editDialog = page.getByRole('dialog', { name: 'Edit crypto sale' });
	await editDialog.getByPlaceholder('e.g. 0.15 ETH, Bitcoin, SOL').fill('discarded edit');
	await editDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
	await expect(editDialog).toHaveCount(0);
	await expect(saleRow).toContainText('0.5 ETH');

	// Enter multi-year capital loss carryover ($12,000 LT loss in 2024, $3,000 realized in 2024)
	await invRoot.getByRole('radio', { name: /Yes — I have a capital loss carryover/i }).check();
	const originPanel = invRoot.getByTestId('carryover-origin-panel');
	await expect(originPanel).toBeVisible();
	await originPanel.getByLabel('Original long-term loss amount').fill('12000');
	await originPanel.getByLabel('Original long-term loss amount').press('Tab');
	await originPanel.getByLabel('Total capital loss already realized in prior years').fill('3000');
	await originPanel.getByLabel('Total capital loss already realized in prior years').press('Tab');
	await originPanel.getByPlaceholder('e.g. 2024 stock loss from prior return').fill('2024 prior-return stock loss');
	await originPanel.getByRole('button', { name: 'Apply Carryover & Save Timeline', exact: true }).click();

	const timeline = invRoot.getByTestId('carryover-timeline');
	await expect(timeline).toBeVisible();
	await expect(timeline).toContainText('Originated TY2024');
	await expect(timeline).toContainText('$9,000.00');
	await expect(timeline).toContainText('$5,565.00');
	await assertCleanUiGuidelines('Guided Investments (crypto + carryover ledger)');

	// Mobile check (390x844) on Investments wizard
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(timeline).toBeVisible();
	expect(
		await page.evaluate(() => document.documentElement.scrollWidth <= document.documentElement.clientWidth)
	).toBe(true);
	await page.setViewportSize({ width: 1480, height: 960 });

	// 2. Other Income & Retirement Details (Tier 2)
	await openTopic(page, 'Other Income & Prior-Year Refunds');
	await expect(page.getByTestId('other-income-guided-topic')).toBeVisible();
	await assertCleanUiGuidelines('Guided Other Income');

	// 3. Deductions & Credits (Tier 1 & Tier 2 guided wizards)
	await openStage(page, 'Deductions & Credits');

	await openTopic(page, 'Charitable Donations');
	const charityRoot = page.getByTestId('charity-guided-topic');
	await expect(charityRoot).toBeVisible();
	await charityRoot.getByRole('radio', { name: /Yes — I made cash\/card donations/i }).check();
	await charityRoot.getByLabel('Total cash, check, and card charitable donations').fill('500');
	await charityRoot.getByLabel('Total cash, check, and card charitable donations').press('Tab');
	await charityRoot.getByRole('checkbox', { name: /Qualified 501\(c\)\(3\) charity/i }).check();
	await charityRoot.getByRole('checkbox', { name: /Written acknowledgment \(\$250\+\)/i }).check();
	await expect(charityRoot).toContainText('$500.00');
	await assertCleanUiGuidelines('Guided Charitable Donations');

	await page.getByRole('button', { name: 'Done', exact: true }).click();
	const charityCard = page
		.locator('.topic-card')
		.filter({ has: page.getByRole('heading', { name: 'Charitable Donations', exact: true }) });
	await expect(charityCard).toContainText('Entered');
	await expect(charityCard.locator('.topic-meta')).not.toContainText('0 of');
	await expect(charityCard.locator('.topic-meta')).toContainText('3 of 10 answered');
	await expect(charityCard.getByTestId('topic-amount-itemized_charity')).toContainText('$500.00');

	await openTopic(page, 'Large Noncash Donations (Form 8283)');
	const f8283Root = page.getByTestId('charity-f8283-guided-topic');
	await expect(f8283Root).toBeVisible();
	await f8283Root.getByRole('radio', { name: /Yes — over \$500 in noncash property/i }).check();
	await assertCleanUiGuidelines('Guided Form 8283');

	await openTopic(page, 'Child & Dependent Care (Form 2441)');
	const dcareRoot = page.getByTestId('dependent-care-guided-topic');
	await expect(dcareRoot).toBeVisible();
	await dcareRoot.getByRole('radio', { name: /Yes — I paid for care/i }).check();
	await assertCleanUiGuidelines('Guided Dependent Care');

	await openTopic(page, '2025 Tip, Overtime, Senior & Car Loan Deductions');
	const obbbaRoot = page.getByTestId('obbba-guided-topic');
	await expect(obbbaRoot).toBeVisible();
	await obbbaRoot.getByRole('radio', { name: /Yes — I earned FLSA overtime/i }).check();
	await assertCleanUiGuidelines('Guided OBBBA 2025');

	await openTopic(page, 'IRA Contributions & Saver’s Credit (Form 8880)');
	const retRoot = page.getByTestId('retirement-contrib-guided-topic');
	await expect(retRoot).toBeVisible();
	await retRoot.getByRole('radio', { name: /Yes — enter .* IRA contributions/i }).first().check();
	await assertCleanUiGuidelines('Guided IRA & Saver Credit');

	await openTopic(page, 'Home Mortgage & Property Taxes (Schedule A)');
	await expect(page.getByTestId('schedule-a-home-guided-topic')).toBeVisible();
	await assertCleanUiGuidelines('Guided Schedule A Home & SALT');

	await openTopic(page, 'Medical & Dental Expenses');
	const medRoot = page.getByTestId('schedule-a-medical-guided-topic');
	await expect(medRoot).toBeVisible();
	await medRoot.getByRole('radio', { name: /Yes — enter my medical/i }).check();
	await medRoot.getByLabel('Total unreimbursed medical and dental expenses paid').fill('9000');
	await medRoot.getByLabel('Total unreimbursed medical and dental expenses paid').press('Tab');
	await medRoot.getByRole('checkbox', { name: /Qualified & unreimbursed/i }).check();
	await expect(medRoot).toContainText('$2,100.00');
	await assertCleanUiGuidelines('Guided Schedule A Medical');

	await page.getByRole('button', { name: 'Done', exact: true }).click();
	const medCard = page
		.locator('.topic-card')
		.filter({ has: page.getByRole('heading', { name: 'Medical & Dental Expenses', exact: true }) });
	await expect(medCard).toContainText('Entered');
	await expect(medCard.locator('.topic-meta')).toContainText('2 of 2 answered');
	await expect(medCard.getByTestId('topic-amount-itemized_medical')).toContainText('$2,100.00');

	await openStage(page, 'Wages & Income');
	await expect(page.getByTestId('doc-amount-w2')).toContainText('$');
	await expect(page.getByTestId('topic-amount-investments')).toContainText('$');

	// 4. Other Taxes & Payments (Tier 1 Foreign Tax Credit)
	await openStage(page, 'Other Taxes');
	await openTopic(page, 'Foreign Tax Credit');
	const ftcRoot = page.getByTestId('foreign-tax-guided-topic');
	await expect(ftcRoot).toBeVisible();
	await ftcRoot.getByRole('radio', { name: /Yes — claim direct credit without Form 1116/i }).check();
	await assertCleanUiGuidelines('Guided Foreign Tax Credit');
});

test('Rental depreciation modal calculates basis/Year-1 GDS ($3,751), collapses raw Form 4562 overrides, and rolls forward into TY2026 ($10,000)', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	// Minimal baseline so TY2025 Schedule E & Form 4562 compute cleanly
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');

	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
	await add(page, 'us.rental.property', 1);
	await answer(page, 'us.rental.property.0.address.street', '123 Oak St');
	await answer(page, 'us.rental.property.0.l3', '15000');

	// Raw Form 4562 overrides must stay collapsed by default (not dumped mid-page)
	const overridesPanel = page.locator('details.advanced-f4562-panel', { hasText: 'Advanced Form 4562' });
	await expect(overridesPanel).toHaveCount(1);
	await expect(overridesPanel).not.toHaveAttribute('open', '');

	// Rule 4b: clicking Set up depreciation… opens a centered modal with zero mid-page expansion
	const summaryStrip = page.getByTestId('rental-depreciation-summary');
	await expect(summaryStrip).toBeVisible();
	await expectOpensSeparateSurface(
		page,
		summaryStrip.getByRole('button', { name: 'Set up depreciation…', exact: true }),
		'Set up rental depreciation'
	);

	const dialog = page.getByRole('dialog', { name: 'Set up depreciation — 123 Oak St' });
	await expect(dialog).toBeVisible();
	await dialog.getByPlaceholder('MM/DD/YYYY').fill('08/01/2025');
	const priceInput = dialog.getByLabel('Total purchase price (house and land)');
	await priceInput.focus();
	await priceInput.fill('400000');
	await priceInput.blur();
	const landInput = dialog.getByLabel('Land value at purchase');
	await landInput.focus();
	await landInput.fill('125000');
	await landInput.blur();
	await dialog.getByRole('button', { name: 'Use for rental start', exact: true }).click();
	await dialog.getByPlaceholder('e.g. Purchase price & land from closing statement').fill('Closing disclosure');

	await expect(dialog).toContainText('$275,000.00');
	await expect(dialog).toContainText('$3,751.00');

	// Check uxaudit_probe with modal open (0 auto-flags)
	const modalProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(modalProbe.autoFlags, 'RentalDepreciationModal autoFlags').toEqual([]);

	await dialog.getByRole('button', { name: 'Save depreciation', exact: true }).click();
	await expect(dialog).toHaveCount(0);

	// Summary strip shows computed basis & Year 1 deduction
	await expect(summaryStrip).toContainText('$275,000.00');
	await expect(summaryStrip).toContainText('$400,000.00');
	await expect(summaryStrip).toContainText('$125,000.00');
	await expect(summaryStrip).toContainText('August 2025');
	await expect(summaryStrip).toContainText('$3,751.00');

	// Modal-managed Year-1 Form 4562 and rental depreciation facts must NOT auto-open raw panels
	await expect(overridesPanel).not.toHaveAttribute('open', '');
	await expect(page.locator('details.special-rules-panel')).not.toHaveAttribute('open', '');

	// Real Rust engine computes Schedule E Line 18 = $3,751 and requires Form 4562 in Year 1
	await expect
		.poll(async () => {
			const exp = (await driver.call('explain', { id: 'us.rental.property.0.l18' })) as { value: string };
			return exp.value;
		})
		.toBe('3751.00');

	const savedProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(savedProbe.autoFlags, 'Rental page saved autoFlags').toEqual([]);

	// Save TY2025 return to disk, start a fresh TY2026 return, and import the TY2025 .t4a
	await driver.call('save_return', { path: driver.savePath, passphrase: null });
	await driver.call('new_return', { tax_year: 2026, states: [] });
	await driver.call('set_fact', { id: 'us.filing_status', value: 'single' });
	const imported = (await driver.call('import_prior_return', {
		path: driver.savePath,
		passphrase: null
	})) as {
		carryover_history?: {
			rental_assets?: Array<{
				purchase_date?: string | null;
				purchase_price: string;
				land_value: string;
				building_basis: string;
				prior_depreciation: string;
			}>;
		};
	};
	expect(imported.carryover_history?.rental_assets?.[0]).toMatchObject({
		purchase_date: '2025-08-01',
		purchase_price: '400000.00',
		land_value: '125000.00',
		building_basis: '275000.00',
		prior_depreciation: '3751.00'
	});
	const y2Dep = (await driver.call('explain', { id: 'us.rental.property.0.l18' })) as { value: string };
	expect(y2Dep.value).toBe('10000.00');
	const f4562Req = (await driver.call('explain', { id: 'us.f4562.required' })) as { value: string };
	expect(f4562Req.value).toBe('false');
});

test('TopicHub allows marking irrelevant topics Not needed, collapsing in walkthrough, persisting on save/reopen, and undoing cleanly', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	const { join } = await import('node:path');
	await start(page);
	await openStage(page, 'Deductions & Credits');

	const eduTitle = 'Education Credits & Students (Form 8863)';
	const careTitle = 'Child & Dependent Care (Form 2441)';
	const eduCard = page.locator('.topic-card').filter({ hasText: eduTitle });
	const careCard = page.locator('.topic-card').filter({ hasText: careTitle });

	// 1. Verify "Not needed" renders as an explicit bordered button (not a borderless transparent label)
	await expect(eduCard).toBeVisible();
	await expect(eduCard).not.toHaveClass(/skipped-topic/);
	const eduSkipBtn = eduCard.getByRole('button', { name: `Mark ${eduTitle} as not needed` });
	const eduSkipStyles = await eduSkipBtn.evaluate((el) => {
		const cs = getComputedStyle(el);
		return {
			borderTopStyle: cs.borderTopStyle,
			borderTopWidth: parseFloat(cs.borderTopWidth),
			borderTopColor: cs.borderTopColor,
			backgroundColor: cs.backgroundColor
		};
	});
	expect(eduSkipStyles.borderTopStyle).toBe('solid');
	expect(eduSkipStyles.borderTopWidth).toBeGreaterThanOrEqual(1);
	expect(eduSkipStyles.borderTopColor).not.toBe('rgba(0, 0, 0, 0)');
	expect(eduSkipStyles.backgroundColor).not.toBe('rgba(0, 0, 0, 0)');

	// Mark Education as "Not needed" directly from the topic card
	await eduSkipBtn.click();
	await expect(eduCard).toHaveClass(/skipped-topic/);
	await expect(eduCard.locator('.topic-badge-skipped')).toHaveText('Not needed');
	await expect(eduCard).toContainText('Marked as not needed');
	await expect(eduCard.getByRole('button', { name: `Undo not needed for ${eduTitle}` })).toBeVisible();

	// Sidebar Deductions & Credits stage moves to "In progress" (not "Completed")
	const deductionsNav = page.locator('.interview-sidebar').getByRole('button', { name: 'Deductions & Credits', exact: true });
	await expect(deductionsNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'started');

	// 2. Walkthrough mode collapses skipped topic while keeping other topics expanded
	await page.getByRole('button', { name: 'Walk me through everything', exact: true }).click();
	const eduSection = page.locator('.walkthrough-section').filter({ hasText: eduTitle });
	await expect(eduSection).toHaveClass(/is-skipped/);
	await expect(eduSection).toContainText('Marked as not needed');
	await expect(eduSection.getByRole('button', { name: `Undo not needed for ${eduTitle}` })).toBeVisible();
	await page.getByRole('button', { name: 'I’ll choose what applies', exact: true }).click();

	// 3. Undo restores the card to its default unskipped state
	await eduCard.getByRole('button', { name: `Undo not needed for ${eduTitle}` }).click();
	await expect(eduCard).not.toHaveClass(/skipped-topic/);
	await expect(eduCard.locator('.topic-badge-skipped')).toHaveCount(0);
	await expect(eduCard.getByRole('button', { name: `Mark ${eduTitle} as not needed` })).toBeVisible();

	// 4. Mark Education on the card and Child & Dependent Care from inside its topic detail footer
	await eduCard.getByRole('button', { name: `Mark ${eduTitle} as not needed` }).click();
	await openTopic(page, careTitle);
	await page.locator('.topic-detail-footer').getByRole('button', { name: 'Not needed', exact: true }).click();
	await expect(page.locator('.topics-grid')).toBeVisible();
	await expect(eduCard).toHaveClass(/skipped-topic/);
	await expect(careCard).toHaveClass(/skipped-topic/);

	// Probe geometry/layout on Deductions & Credits with skipped cards
	const probe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(probe.autoFlags, 'Deductions & Credits with skipped cards autoFlags').toEqual([]);

	// 5. Save and reopen in a fresh browser context -> skipped topics persist
	const savePath = join(driver.directory, 'skipped-topics-resume.t4a');
	driver.savePath = savePath;
	await page.getByRole('button', { name: 'Save options', exact: true }).click();
	await page.getByRole('menuitem', { name: /Save as…/i }).click();
	await page.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	const { Driver } = await import('./driver.js');
	const fresh = new Driver(driver.directory);
	const context = await browser.newContext({ baseURL });
	try {
		const reopened = await context.newPage();
		await fresh.install(reopened);
		await reopened.goto('/');
		await reopened.getByLabel('File Path', { exact: true }).fill(savePath);
		await reopened.getByRole('button', { name: 'Open Return File', exact: true }).click();
		await expect(reopened.getByRole('dialog')).toHaveCount(0);

		const reopenedEdu = reopened.locator('.topic-card').filter({ hasText: eduTitle });
		const reopenedCare = reopened.locator('.topic-card').filter({ hasText: careTitle });
		await expect(reopenedEdu).toHaveClass(/skipped-topic/);
		await expect(reopenedCare).toHaveClass(/skipped-topic/);

		// 6. Clicking Start → on a skipped topic opens it and clears its skipped state
		await reopenedEdu.getByRole('button', { name: /^Start\s*→$/ }).click();
		await expect(reopened.getByRole('heading', { name: eduTitle, exact: true })).toBeVisible();
		await reopened.getByRole('button', { name: /^(?:← )?Back to topics$/ }).click();
		await expect(reopenedEdu).not.toHaveClass(/skipped-topic/);
		await expect(reopenedCare).toHaveClass(/skipped-topic/);
	} finally {
		await context.close();
		await fresh.close();
	}
});

test('Schedule A highlights vehicle license fee by default and conditionally highlights home property tax when Form 1098 is entered', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');

	// Without Form 1098: vehicle tax highlighted, home property tax not highlighted
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Home Mortgage & Property Taxes (Schedule A)');
	const schaRoot = page.getByTestId('schedule-a-home-guided-topic');
	await expect(schaRoot).toBeVisible();
	await expect(schaRoot.getByTestId('vehicle-tax-highlight')).toBeVisible();
	await expect(schaRoot.getByTestId('home-property-tax-highlight')).toHaveCount(0);

	await schaRoot.getByRole('radio', { name: /Yes — I paid a vehicle license fee/i }).check();
	const vlfInput = schaRoot.locator('#q-us\\.scha\\.taxes\\.personal_property input');
	await expect(vlfInput).toBeVisible();
	await vlfInput.focus();
	await vlfInput.fill('350');
	await vlfInput.blur();
	await expect(schaRoot.getByTestId('vehicle-tax-highlight')).toHaveCount(0);

	const no1098Probe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(no1098Probe.autoFlags, 'Schedule A without 1098 autoFlags').toEqual([]);
	expect(no1098Probe.nestedBorderedCards, 'Schedule A without 1098 nestedBorderedCards').toEqual([]);

	// Add a Form 1098 and reload topic: home property tax highlight appears conditionally
	await driver.call('add_document', {
		kind: '1098',
		owner: 'taxpayer',
		boxes: {
			payer: 'CHASE BANK, N.A.',
			'1': '11490.00'
		}
	});
	await page.getByRole('button', { name: /^(?:← )?Back to topics$/ }).click();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Home Mortgage & Property Taxes (Schedule A)');
	await expect(schaRoot).toBeVisible();
	await expect(schaRoot.getByTestId('home-property-tax-highlight')).toBeVisible();

	const with1098Probe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(with1098Probe.autoFlags, 'Schedule A with 1098 autoFlags').toEqual([]);
	expect(with1098Probe.nestedBorderedCards, 'Schedule A with 1098 nestedBorderedCards').toEqual([]);

	await schaRoot.getByRole('radio', { name: /Yes — I paid home property taxes/i }).check();
	const reInput = schaRoot.locator('#q-us\\.scha\\.taxes\\.real_estate input');
	await expect(reInput).toBeVisible();
	await reInput.focus();
	await reInput.fill('8500');
	await reInput.blur();
	await expect(schaRoot.getByTestId('home-property-tax-highlight')).toHaveCount(0);
	await expect(schaRoot).toContainText('$8,850.00');
});

test('MFJ Backdoor Roth IRA completes Form 8606 per person directly on Form 1099-R and passes uxaudit_probe', async ({
	page,
	driver
}) => {
	await start(page);
	await driver.call('set_fact', { id: 'us.filing_status', value: 'mfj' });
	await driver.call('set_fact', { id: 'us.taxpayer.dob', value: { date: '1990-01-01' } });
	await driver.call('set_fact', { id: 'us.spouse.dob', value: { date: '1990-02-02' } });
	await driver.call('set_fact', { id: 'id.taxpayer.name.first', value: 'Alex' });
	await driver.call('set_fact', { id: 'id.spouse.name.first', value: 'Jordan' });
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: { '1': '160000.00', '13.retirement': 'true' }
	});
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'spouse',
		data: { '1': '160000.00', '13.retirement': 'true' }
	});

	// Reload so frontend reflects driver-seeded MFJ names and W-2s cleanly
	await page.getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-R', exact: true }).click();
	const box1 = page.locator('.box-1 input');
	await box1.focus();
	await box1.fill('7000');
	await box1.blur();
	const box2a = page.locator('.box-2a input');
	await box2a.focus();
	await box2a.fill('7000');
	await box2a.blur();
	await page.getByLabel('Box 7 Distribution code').selectOption('2');
	// "Converted to a Roth IRA (Form 8606)" is immediately visible and auto-checks IRA / SEP / SIMPLE.
	const convCb = page.getByRole('checkbox', { name: 'Converted to a Roth IRA (Form 8606)' });
	await expect(convCb).toBeVisible();
	await convCb.check();
	await expect(page.getByRole('checkbox', { name: 'IRA / SEP / SIMPLE box checked' })).toBeChecked();

	await expect
		.poll(async () => {
			const docs = await driver.call<Array<{ kind: string; owner: string; data: Record<string, string> }>>('get_documents');
			return docs.find((d) => d.kind === '1099-r' && d.owner === 'taxpayer')?.data;
		})
		.toMatchObject({
			'1': '7000.00',
			'2a': '7000.00',
			'7': '2',
			'7.ira_sep_simple': 'true',
			is_conversion: 'true'
		});

	// Fill taxpayer's Form 8606 Backdoor Roth fields directly on Form 1099-R.
	const tpF8606 = page.getByTestId('form-1099r-f8606-section');
	await expect(tpF8606).toBeVisible();
	await expect(tpF8606).toContainText('Alex (You)');
	const tpContrib = tpF8606.locator('#f8606-doc-contrib');
	await tpContrib.focus();
	await tpContrib.fill('7000');
	await tpContrib.blur();
	await expect(tpF8606.getByRole('button', { name: 'Set $0' })).toHaveCount(2);
	await tpF8606.getByRole('button', { name: 'Set $0' }).first().click();
	await expect(tpF8606.getByRole('button', { name: '✓ $0' })).toHaveCount(1);
	await tpF8606.getByRole('button', { name: 'Set $0' }).first().click();
	await expect(tpF8606.getByTestId('f8606-doc-status')).toContainText('Converted $7,000.00');
	await expect(tpF8606.getByTestId('f8606-doc-status')).toContainText('Taxable $0.00');

	const form1099rProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(form1099rProbe.autoFlags, 'Form 1099-R editor autoFlags').toEqual([]);

	// Add spouse's Form 1099-R and complete spouse's Form 8606 directly on that 1099-R.
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-R', exact: true }).click();
	await page.getByLabel('Belongs to').selectOption('spouse');
	const spBox1 = page.locator('.box-1 input');
	await spBox1.focus();
	await spBox1.fill('7000');
	await spBox1.blur();
	const spBox2a = page.locator('.box-2a input');
	await spBox2a.focus();
	await spBox2a.fill('7000');
	await spBox2a.blur();
	await page.getByLabel('Box 7 Distribution code').selectOption('2');
	await page.getByRole('checkbox', { name: 'Converted to a Roth IRA (Form 8606)' }).check();

	const spF8606 = page.getByTestId('form-1099r-f8606-section');
	await expect(spF8606).toBeVisible();
	await expect(spF8606).toContainText('Jordan (Spouse)');
	await expect(spF8606).not.toContainText('Alex (You)');
	const spContrib = spF8606.locator('#f8606-doc-contrib');
	await spContrib.focus();
	await spContrib.fill('7000');
	await spContrib.blur();
	await spF8606.getByRole('button', { name: 'Set $0' }).first().click();
	await expect(spF8606.getByRole('button', { name: '✓ $0' })).toHaveCount(1);
	await spF8606.getByRole('button', { name: 'Set $0' }).first().click();
	await expect(spF8606.getByTestId('f8606-doc-status')).toContainText('Converted $7,000.00');
	await expect(spF8606.getByTestId('f8606-doc-status')).toContainText('Taxable $0.00');

	// Verify Deductions & Credits → IRA Contributions shows combined summary, linked 1099-Rs, and separate per-person sections (no mixed tabs).
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'IRA Contributions & Saver’s Credit (Form 8880)');
	const retRoot = page.getByTestId('retirement-contrib-guided-topic');
	await expect(retRoot).toBeVisible();
	await expect(retRoot.getByRole('tab')).toHaveCount(0);
	await expect(retRoot).toContainText('$14,000.00');
	await expect(retRoot).toContainText('Taxable: $0.00');
	await expect(retRoot.getByRole('button', { name: 'Open 1099-R →' })).toHaveCount(2);
	await expect(retRoot.getByTestId('ira-owner-section-taxpayer')).toContainText('Alex (You)');
	await expect(retRoot.getByTestId('ira-owner-section-spouse')).toContainText('Jordan (Spouse)');

	// Expand guide and probe geometry/layout
	await retRoot.getByText('Backdoor Roth IRA & Mega Backdoor Roth — Step-by-Step Guide').click();
	await expect(retRoot).toContainText('Mega Backdoor Roth (Workplace 401(k)');
	const retProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(retProbe.autoFlags, 'RetirementContribTopic autoFlags').toEqual([]);
});

test('Deductions & Credits surfaces actionable HSA excess warning, hides Not needed, and jumps straight to Form 8889 field', async ({
	page
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await page
		.getByRole('navigation', { name: 'Main Navigation' })
		.getByRole('button', { name: 'Tax Documents', exact: true })
		.click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const w2Wages = page.locator('.box-1 input');
	await w2Wages.focus();
	await w2Wages.fill('150000');
	await w2Wages.blur();
	await page.getByLabel('Box 12a code').selectOption('W');
	const w2CodeW = page.getByLabel('Box 12a amount');
	await w2CodeW.focus();
	await w2CodeW.fill('4000');
	await w2CodeW.blur();

	const dedNav = page
		.locator('.interview-sidebar')
		.getByRole('button', { name: 'Deductions & Credits', exact: true });
	await expect(dedNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'attention');
	await dedNav.click();

	const banner = page.getByTestId('section-attention-banner');
	await expect(banner).toBeVisible();
	await expect(banner).toContainText('Health Savings Accounts (HSA / Form 8889)');
	await expect(banner).toContainText('Form 5498-SA Box 5');
	const fixBtn = banner.getByRole('button', { name: 'Fix issue →', exact: true }).first();
	await expect(fixBtn).toBeVisible();
	const siblingOpenBtn = page.locator('.topic-card .btn-topic-open').first();
	const [fixStyle, openStyle] = await Promise.all([
		fixBtn.evaluate((el) => {
			const cs = getComputedStyle(el);
			return {
				borderRadius: cs.borderRadius,
				fontWeight: cs.fontWeight,
				borderTopStyle: cs.borderTopStyle,
				borderTopWidth: cs.borderTopWidth,
				backgroundColor: cs.backgroundColor
			};
		}),
		siblingOpenBtn.evaluate((el) => ({
			backgroundColor: getComputedStyle(el).backgroundColor
		}))
	]);
	expect(fixStyle).toEqual({
		borderRadius: '7px',
		fontWeight: '600',
		borderTopStyle: 'solid',
		borderTopWidth: '1px',
		backgroundColor: openStyle.backgroundColor
	});

	const hsaCard = page
		.locator('.topic-card')
		.filter({ hasText: 'Health Savings Accounts (HSA / Form 8889)' });
	await expect(hsaCard).toHaveClass(/has-attention/);
	await expect(hsaCard).toContainText('Needs attention');
	await expect(hsaCard.getByRole('button', { name: /Not needed/i })).toHaveCount(0);

	const hubProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(hubProbe.autoFlags, 'Deductions & Credits attention banner autoFlags').toEqual([]);

	await fixBtn.click();
	await expect(page.getByTestId('hsa-guided-topic')).toBeVisible();
	await expect(page.locator('[id="q-us.hsa.taxpayer.year_end_value"]')).toBeVisible();
});

test('Self-Employment Fix issue stays in Federal Wages & Income while CA Schedule P stays in California Return', async ({
	page,
	driver
}) => {
	await start(page);
	for (const [id, value] of Object.entries({
		'us.taxpayer.marital_status_dec31': 'married',
		'us.taxpayer.dob': { date: '1988-04-15' },
		'us.spouse.dob': { date: '1989-07-20' },
		'ca.residency.status': 'full_year_resident',
		'ca.health_coverage.full_year': true
	})) {
		await driver.call('set_fact', { id, value });
	}
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: {
			b: '00-0000001', // pii-ok: synthetic test EIN
			c: 'Synthetic Tech Corp',
			'1': '480000.00',
			'2': '110000.00',
			'15': 'CA',
			'16': '480000.00',
			'17': '40000.00'
		}
	});
	await driver.call('add_group_instance', { group: 'us.schc' });
	for (const [id, value] of Object.entries({
		'us.schc.0.owner': 'taxpayer',
		'us.schc.0.l0.business.activity': 'Consulting',
		'us.schc.0.gross_receipts': '3500.00'
	})) {
		await driver.call('set_fact', { id, value });
	}

	// With real TY2025 Form 8995-A and CA Schedule P (540) implemented, the standard high-income
	// consulting case has ZERO blocking banners on either Wages & Income or California.
	await page.getByRole('tab', { name: /4\.\s*Filing Status/i }).click();
	await page.locator('[id="q-us.filing_status"]').getByRole('radio', { name: /Married filing jointly/i }).click();
	await page.locator('.interview-sidebar').getByRole('button', { name: 'Wages & Income', exact: true }).click();
	await expect(page.getByTestId('section-attention-banner')).toBeHidden();
	const caNav = page
		.locator('.interview-sidebar')
		.getByRole('button', { name: 'California', exact: true });
	await expect(caNav.locator('.progress-dot')).not.toHaveAttribute('data-progress', 'attention');

	// Trigger preserved Unsupported guards (Schedule B aggregation + CA Schedule P prior credit)
	// and verify Federal Form 8995-A stays in Wages & Income while CA Schedule P stays in California.
	await driver.call('set_fact', { id: 'us.f8995a.uses_aggregation', value: true });
	await driver.call('set_fact', { id: 'ca.amt.prior_credit', value: true });
	// Re-save filing status via the UI so TaxAppState pulls live diagnostics from Rust.
	await page.locator('.interview-sidebar').getByRole('button', { name: 'Personal & Family', exact: true }).click();
	await page.getByRole('tab', { name: /4\.\s*Filing Status/i }).click();
	await page.locator('[id="q-us.filing_status"]').getByRole('radio', { name: /^Single$/i }).click();
	await page.locator('[id="q-us.filing_status"]').getByRole('radio', { name: /Married filing jointly/i }).click();
	await page.locator('.interview-sidebar').getByRole('button', { name: 'Wages & Income', exact: true }).click();

	const incomeBanner = page.getByTestId('section-attention-banner');
	await expect(incomeBanner).toBeVisible();
	await expect(incomeBanner).not.toContainText(/Schedule P/i);
	await expect(incomeBanner).toContainText('Form 8995-A');

	const seCard = page
		.locator('.topic-card')
		.filter({ hasText: 'Self-Employment & Freelance (Schedule C)' });
	await expect(seCard).toHaveClass(/has-attention/);
	await expect(seCard).not.toContainText(/Schedule P/i);

	// Audit Check must NOT label Form 8995-A as Step 1 · About You
	const auditPane = page.locator('aside.inspector-pane, .inspector-pane').first();
	await expect(auditPane).not.toContainText(/us\.f8995a\.uses_aggregation[\s\S]{0,80}Step 1/i);

	const fixSeBtn = incomeBanner
		.locator('.stage-attention-row')
		.filter({ hasText: 'Self-Employment' })
		.getByRole('button', { name: 'Fix issue →', exact: true });
	await fixSeBtn.click();
	await expect(page.locator('.detail-title')).toContainText('Self-Employment & Freelance');
	await expect(page.locator('.topbar-breadcrumb, header').first()).toContainText('Wages & Income');
	await expect(page.locator('.topbar-breadcrumb, header').first()).not.toContainText('California');

	// Now navigate to California Return — Schedule P belongs strictly there and stays in California
	await expect(caNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'attention');
	await caNav.click();

	const caBanner = page.getByTestId('section-attention-banner');
	await expect(caBanner).toBeVisible();
	await expect(caBanner).toContainText(/Schedule P/i);
	await caBanner
		.locator('.stage-attention-row')
		.filter({ hasText: /Schedule P/i })
		.getByRole('button', { name: 'Fix issue →', exact: true })
		.click();
	await expect(page.locator('.topbar-breadcrumb, header').first()).toContainText('California');
});

test('California use tax and (i) help popovers show plain English explanations and conditional worksheet fields', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	await page.locator('.interview-sidebar').getByRole('button', { name: 'California', exact: true }).click();
	await choose(page, 'ca.residency.status', 'Full-year California resident (Form 540)');

	// Plain-English inline guidance & choices on California Use Tax
	const useTaxQ = question(page, 'ca.use_tax.method');
	await expect(useTaxQ).toContainText('did you buy untaxed out-of-state or online items?');
	await expect(useTaxQ).toContainText('Most people choose No ($0)');
	await expect(useTaxQ.getByRole('radio', { name: 'No use tax due ($0 — most people)', exact: true })).toBeVisible();
	await expect(useTaxQ.getByRole('radio', { name: 'Yes — estimate with FTB table (items under $1,000)', exact: true })).toBeVisible();
	await expect(useTaxQ.getByRole('radio', { name: 'Yes — calculate exact amount (items $1,000+ or worksheet)', exact: true })).toBeVisible();

	// (i) popovers must explain in plain English — never "California return input. See ..."
	await question(page, 'ca.dependents.count').locator('.help-toggle').click();
	const depPopover = page.locator('[id="help-ca.dependents.count"]');
	await expect(depPopover).toBeVisible();
	await expect(depPopover).toContainText('Form 540 Line 10');
	await expect(depPopover).not.toContainText('California return input');
	await page.keyboard.press('Escape');

	await useTaxQ.locator('.help-toggle').click();
	const useTaxPopover = page.locator('[id="help-ca.use_tax.method"]');
	await expect(useTaxPopover).toBeVisible();
	await expect(useTaxPopover).toContainText('Amazon');
	await expect(useTaxPopover).not.toContainText('California return input');
	await page.keyboard.press('Escape');

	const defaultProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(defaultProbe.unhelpfulHelp, 'CA default unhelpfulHelp').toEqual([]);
	expect(defaultProbe.autoFlags, 'CA default autoFlags').toEqual([]);

	// Selecting Lookup table shows calm estimate confirmation
	await choose(page, 'ca.use_tax.method', 'Yes — estimate with FTB table (items under $1,000)');
	await expect(useTaxQ).toContainText('FTB 540 AGI lookup table (Form 540 Line 91)');

	// Selecting Worksheet reveals the 4 conditional follow-up fields and computes Form 540 Line 91
	await choose(page, 'ca.use_tax.method', 'Yes — calculate exact amount (items $1,000+ or worksheet)');
	await expect(question(page, 'ca.use_tax.local_rate')).toBeVisible();
	await expect(question(page, 'ca.use_tax.purchases_1000_or_more')).toBeVisible();
	await expect(question(page, 'ca.use_tax.other_state_tax_paid')).toBeVisible();
	await expect(question(page, 'ca.use_tax.purchases_under_1000')).toBeVisible();

	await answer(page, 'ca.use_tax.local_rate', '8.75');
	await answer(page, 'ca.use_tax.purchases_1000_or_more', '1000');

	await expect
		.poll(async () => {
			const ex = await driver.call<{ value: string }>('explain', { id: 'ca.f540.l91' });
			return ex.value;
		})
		.toBe('88.00');

	const wsProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(wsProbe.unhelpfulHelp, 'CA worksheet unhelpfulHelp').toEqual([]);
	expect(wsProbe.autoFlags, 'CA worksheet autoFlags').toEqual([]);
});

test('TY2025 Schedule C Form 8995-A shows $0 confirmation above ceiling and clears blocker on Yes', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	for (const [id, value] of Object.entries({
		'us.taxpayer.marital_status_dec31': 'married',
		'us.taxpayer.dob': { date: '1988-04-15' },
		'us.spouse.dob': { date: '1989-07-20' }
	})) {
		await driver.call('set_fact', { id, value });
	}
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: {
			b: '00-0000001', // pii-ok: synthetic test EIN
			c: 'Synthetic Tech Corp',
			'1': '625923.00',
			'2': '140000.00'
		}
	});
	await driver.call('add_group_instance', { group: 'us.schc' });
	for (const [id, value] of Object.entries({
		'us.schc.0.owner': 'spouse',
		'us.schc.0.l0.business.activity': 'Piano Private Tutoring',
		'us.schc.0.gross_receipts': '2100.22'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await page.getByRole('tab', { name: /4\.\s*Filing Status/i }).click();
	await page
		.locator('[id="q-us.filing_status"]')
		.getByRole('radio', { name: /Married filing jointly/i })
		.click();
	await page
		.locator('.interview-sidebar')
		.getByRole('button', { name: 'Wages & Income', exact: true })
		.click();
	await page
		.locator('.topic-card')
		.filter({ hasText: 'Self-Employment & Freelance (Schedule C)' })
		.getByRole('button', { name: /Review|Start|Open/i })
		.click();

	// 1. Above ceiling ($625,923 MFJ): real TY2025 Form 8995-A computes $0 cleanly with NO blocker
	const detailBanner = page.getByTestId('topic-attention-banner');
	await expect(detailBanner).toBeHidden();
	await expect(question(page, 'us.qbi.f8995a_zero_deduction_confirmed')).toBeHidden();

	const aboveProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(aboveProbe.unhelpfulHelp, 'above-ceiling QBI unhelpfulHelp').toEqual([]);
	expect(aboveProbe.autoFlags, 'above-ceiling QBI autoFlags').toEqual([]);

	await expect
		.poll(async () => {
			const ex = await driver.call<{ value: string }>('explain', { id: 'us.f1040.l13a' });
			return ex.value;
		})
		.toBe('0.00');

	// Adding Form 1099-DIV Box 5 REIT dividends ($1,000) yields $200 QBI deduction cleanly
	await driver.call('add_document', {
		kind: '1099-div',
		owner: 'taxpayer',
		data: {
			'1a': '1000.00',
			'5': '1000.00'
		}
	});
	await expect
		.poll(async () => {
			const ex = await driver.call<{ value: string }>('explain', { id: 'us.f1040.l13a' });
			return ex.value;
		})
		.toBe('200.00');
	await expect(detailBanner).toBeHidden();

	const incomeNav = page
		.locator('.interview-sidebar')
		.getByRole('button', { name: 'Wages & Income', exact: true });
	await expect(incomeNav.locator('.progress-dot')).not.toHaveAttribute('data-progress', 'attention');
});

test('TY2025 Schedule C Form 8995-A phase-in range computes cleanly with zero autoFlags', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	for (const [id, value] of Object.entries({
		'us.taxpayer.marital_status_dec31': 'married',
		'us.taxpayer.dob': { date: '1988-04-15' },
		'us.spouse.dob': { date: '1989-07-20' }
	})) {
		await driver.call('set_fact', { id, value });
	}
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: {
			b: '00-0000001', // pii-ok: synthetic test EIN
			c: 'Synthetic Tech Corp',
			'1': '440000.00',
			'2': '95000.00'
		}
	});
	await driver.call('add_group_instance', { group: 'us.schc' });
	for (const [id, value] of Object.entries({
		'us.schc.0.owner': 'spouse',
		'us.schc.0.l0.business.activity': 'Piano Private Tutoring',
		'us.schc.0.gross_receipts': '3500.00'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await page.getByRole('tab', { name: /4\.\s*Filing Status/i }).click();
	await page
		.locator('[id="q-us.filing_status"]')
		.getByRole('radio', { name: /Married filing jointly/i })
		.click();
	await page
		.locator('.interview-sidebar')
		.getByRole('button', { name: 'Wages & Income', exact: true })
		.click();
	await page
		.locator('.topic-card')
		.filter({ hasText: 'Self-Employment & Freelance (Schedule C)' })
		.getByRole('button', { name: /Review|Start|Open/i })
		.click();

	const detailBanner = page.getByTestId('topic-attention-banner');
	await expect(question(page, 'us.qbi.f8995a_zero_deduction_confirmed')).toBeHidden();
	await expect(detailBanner).toBeHidden();

	const phaseProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(phaseProbe.autoFlags, 'phase-in QBI autoFlags').toEqual([]);
	await expect
		.poll(async () => {
			const ex = await driver.call<{ value: string }>('explain', { id: 'us.f1040.l13a' });
			return Number(ex.value);
		})
		.toBeGreaterThan(0);
});

test('Form 5498-SA Box 6 and Form 1099-SA Box 5 Account type selectors render cleanly with zero autoFlags', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	await driver.call('add_document', {
		kind: '5498-sa',
		owner: 'taxpayer',
		data: { '2': '4300.00', '5': '12500.00', '6.hsa': 'true' }
	});
	await driver.call('add_document', {
		kind: '1099-sa',
		owner: 'taxpayer',
		data: { '1': '500.00', '5.hsa': 'true' }
	});
	await page.getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.locator('.documents-sidebar').getByRole('button', { name: /Deductions & Credits/i }).click();
	const row5498 = page.locator('.added-doc-card').filter({ hasText: '5498-SA' }).first();
	await expect(row5498).toBeVisible();
	await row5498.getByRole('button', { name: 'Edit' }).click();
	await expect(page.getByLabel(/Box 6 Account type/i)).toHaveValue('hsa');
	const docProbe5498 = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(docProbe5498.autoFlags, '5498-SA editor autoFlags').toEqual([]);
	await page.getByRole('button', { name: /Back to/i }).click();

	const row1099sa = page.locator('.added-doc-card').filter({ hasText: '1099-SA' }).first();
	await expect(row1099sa).toBeVisible();
	await row1099sa.getByRole('button', { name: 'Edit' }).click();
	await expect(page.getByLabel(/Box 5 Account type/i)).toHaveValue('hsa');
	const docProbe1099sa = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(docProbe1099sa.autoFlags, '1099-SA editor autoFlags').toEqual([]);
});

test('MFJ Family HDHP HSA shows shared family limit split and clears spurious $4,275 excess in one click', async ({
	page,
	driver
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);
	for (const [id, value] of Object.entries({
		'us.filing_status': 'mfj',
		'us.taxpayer.marital_status_dec31': 'married',
		'us.taxpayer.dob': { date: '1986-04-12' },
		'us.spouse.dob': { date: '1987-08-22' },
		'ca.residency.status': 'full_year_resident',
		'ca.health_coverage.full_year': true,
		'us.hsa.taxpayer.is_eligibility_confirmed': true,
		'us.hsa.spouse.is_eligibility_confirmed': true,
		'us.hsa.taxpayer.year_end_value': '63082.59'
	})) {
		await driver.call('set_fact', { id, value });
	}
	for (const owner of ['taxpayer', 'spouse']) {
		for (const month of [
			'january',
			'february',
			'march',
			'april',
			'may',
			'june',
			'july',
			'august',
			'september',
			'october',
			'november',
			'december'
		]) {
			await driver.call('set_fact', {
				id: `us.hsa.${owner}.months.${month}.coverage`,
				value: 'family'
			});
		}
	}
	await driver.call('add_document', {
		kind: 'w2',
		owner: 'taxpayer',
		data: {
			b: '00-0000001', // pii-ok: synthetic test EIN
			c: 'Synthetic Employer',
			'1': '200000.00',
			'2': '40000.00',
			'12a.code': 'W',
			'12a.amount': '8550.00'
		}
	});

	// Sync filing status and both spouses' Family HDHP coverage through the real UI.
	await page.getByRole('tab', { name: /4\.\s*Filing Status/i }).click();
	await page.locator('[id="q-us.filing_status"]').getByRole('radio', { name: /Married filing jointly/i }).click();
	await page.getByRole('tab', { name: /5\.\s*Health Coverage/i }).click();
	await page.locator('#hdhp-taxpayer-family').check();
	await page.locator('#hdhp-spouse-family').check();
	const step5Split = page.getByTestId('hsa-family-split');
	await expect(step5Split).toBeVisible();
	const step5Probe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(step5Probe.autoFlags, 'Step 5 HSA family split autoFlags').toEqual([]);

	const agiBefore = Number(
		(await driver.call<{ value: string }>('explain', { id: 'us.f1040.l11b' })).value
	);

	// Navigate to Deductions & Credits -> HSA (Form 8889).
	await page.getByRole('button', { name: /Deductions & Credits/i }).first().click();
	await page
		.locator('.topic-card')
		.filter({ hasText: 'Health Savings Accounts (HSA / Form 8889)' })
		.getByRole('button', { name: /Review|Start|Open/i })
		.click();

	const hsaTopic = page.getByTestId('hsa-guided-topic');
	await expect(hsaTopic).toBeVisible();
	await expect(hsaTopic).toContainText('$4,275.00');
	await expect(hsaTopic).toContainText('50% of $8,550.00 shared family limit');
	await expect(hsaTopic).toContainText('Form 5329 excise tax: $257.00');
	await expect(hsaTopic).toContainText('Adjust family limit split below');
	await expect(hsaTopic.getByTestId('hsa-family-split')).toBeVisible();
	await expect(hsaTopic.getByText('Excess Contribution Check (Form 5329)')).toBeVisible();

	const beforeProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(beforeProbe.autoFlags, 'HSA topic before split autoFlags').toEqual([]);

	// One-click allocate full $8,550 family pool to taxpayer.
	await hsaTopic.getByLabel('All to you ($8,550 / $0)').click();

	await expect
		.poll(async () => (await driver.call<{ value: string }>('explain', { id: 'us.f8889.taxpayer.excess_contributions' })).value)
		.toBe('0.00');
	await expect(hsaTopic).toContainText('Within IRS limit');
	await expect(hsaTopic).toContainText('100% of $8,550.00 shared family limit');
	await expect(hsaTopic).not.toContainText('Form 5329 excise tax:');
	await expect(hsaTopic.getByText('Excess Contribution Check (Form 5329)')).toHaveCount(0);

	const agiAfter = Number(
		(await driver.call<{ value: string }>('explain', { id: 'us.f1040.l11b' })).value
	);
	expect(agiBefore - agiAfter).toBe(4275);

	const afterProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(afterProbe.autoFlags, 'HSA topic after split autoFlags').toEqual([]);
});

test('Consolidated Brokerage 1099 opens dedicated page, imports 4 forms in one pass, and passes uxaudit_probe', async ({
	page
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	// Navigate to Tax Documents -> Income catalog.
	await page.getByRole('button', { name: /Tax Documents/i }).first().click();
	const catalogBtn = page.getByRole('button', { name: '+ Import Consolidated 1099' });
	await expect(catalogBtn).toBeVisible();

	const catalogProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(catalogProbe.autoFlags, 'Income catalog with Consolidated 1099 card autoFlags').toEqual([]);

	// Rule 4b: clicking + Import Consolidated 1099 opens a dedicated page (separate surface).
	await expectOpensSeparateSurface(page, catalogBtn, 'page');
	await expect(page.getByRole('heading', { name: 'Income Documents' })).toHaveCount(0);
	await expect(
		page.getByRole('region', { name: 'Consolidated Brokerage 1099 Import' })
	).toBeVisible();
	await expect(page.getByRole('button', { name: 'Back to Income Documents' })).toBeVisible();

	const importPageProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(importPageProbe.autoFlags, 'Consolidated 1099 import page autoFlags').toEqual([]);

	// Paste a synthetic 4-form consolidated brokerage draft (1099-INT, 1099-DIV, 1099-B, 1099-MISC).
	await page.getByLabel(/Paste AI Tax Summary JSON Directly/i).fill(
		JSON.stringify({
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [
				{ kind: '1099-int', owner: 'taxpayer', boxes: { payer: 'Synthetic Broker', '1': '125.00' } },
				{
					kind: '1099-div',
					owner: 'taxpayer',
					boxes: { payer: 'Synthetic Broker', '1a': '340.00', '1b': '220.00', '2c': '0.00' }
				},
				{
					kind: '1099-b',
					owner: 'taxpayer',
					boxes: {
						payer: 'Synthetic Broker',
						'1d': '1500.00',
						'1e': '1200.00',
						'2': 'long',
						'12': 'true'
					}
				},
				{ kind: '1099-misc', owner: 'taxpayer', boxes: { payer: 'Synthetic Broker', '8': '18.40' } }
			],
			facts: {}
		})
	);
	await page.getByRole('button', { name: 'Review Pasted Draft' }).click();
	await expect(
		page.getByText(/Extracted 4 forms \(1099-INT, 1099-DIV, 1099-B, 1099-MISC\)/i)
	).toBeVisible();

	const reviewProbe = analyzeDomProbe(await page.evaluate(collectDomProbe), {
		pageErrors: [],
		consoleErrors: []
	});
	expect(reviewProbe.autoFlags, 'Multi-form AI draft review autoFlags').toEqual([]);

	await page.getByRole('button', { name: 'Save', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Added Income Documents (4)' })).toBeVisible();
	await expect(
		page.getByText(/Imported 4 documents \(1099-INT, 1099-DIV, 1099-B, 1099-MISC\)/i)
	).toBeVisible();
});
