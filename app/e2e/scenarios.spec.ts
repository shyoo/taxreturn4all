import { execFile } from 'node:child_process';
import { access, readFile, writeFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import type { Summary, Diagnostic } from '../src/lib/engine/types.js';
import { test, expect, start, openStage, openPersonalStep, openTopic, group, question, add, answer, type Driver } from './driver.js';

test('W-2 entry reaches reviewed 1040 amounts, meter, explanations and actual PDF export', async ({ page, driver }) => {
	await start(page);
	// Same non-document facts and oracle as fixtures/synthetic/2025/federal-single-standard.toml.
	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1980-06-15' },
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.scha.taxes.income': '10000.00'
	})) await driver.call('set_fact', { id, value });
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	await expect(page.getByText('Wages, tips, other compensation', { exact: true })).toBeVisible();
	const wages = page.locator('.box-1 input');
	await wages.focus();
	await wages.fill('80000');
	await wages.blur();
	await expect.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find(j => j.id === 'us')?.total_tax).toBe('9055.00');
	await expect(page.getByRole('button', { name: /Federal Owed: \$9,055\.00 \(Form 1040\)/ })).toBeVisible();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'us.f1040.l11a': '$80,000.00', 'us.f1040.l12e': '$15,750.00',
		'us.f1040.l15': '$64,250.00', 'us.f1040.l16': '$9,055.00', 'us.f1040.l24': '$9,055.00'
	})) await expect(page.getByRole('row').filter({ has: page.getByText(id, { exact: true }) })).toContainText(amount);
	const taxRow = page.getByRole('row').filter({ has: page.getByText('us.f1040.l16', { exact: true }) });
	await taxRow.getByRole('button').click();
	await expect(page.getByText(/Form 1040 Instructions|i1040/).first()).toBeVisible();
	await page.keyboard.press('Escape');
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	const pdf = join(driver.directory, 'synthetic-package.pdf');
	await page.getByLabel('Save Package To').fill(pdf);
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
	// The default UI return includes California. Its missing coverage answer must refuse
	// filing until this synthetic case explicitly confirms full-year coverage.
	await expect(page.getByRole('alert').filter({ hasText: 'Filing export refused' }).filter({ hasText: 'ca.health_coverage.full_year' })).toBeVisible();
	await expect(access(pdf)).rejects.toThrow();
	await driver.call('set_fact', { id: 'ca.health_coverage.full_year', value: true });
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
	await expect(page.getByText('Official PDF package generated successfully!')).toBeVisible();
	expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');
	// The EIC is declined. A non-credit form boundary must still refuse the next export,
	// clear the previous success message and preserve an existing destination.
	await driver.call('set_fact', { id: 'us.schf.l34', value: '400' });
	await writeFile(pdf, 'existing destination');
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
	await expect(page.getByRole('alert').filter({ hasText: 'Filing export refused' }).filter({ hasText: 'us.schf.l34' })).toBeVisible();
	await expect(page.getByText('Official PDF package generated successfully!')).toHaveCount(0);
	expect(await readFile(pdf, 'utf8')).toBe('existing destination');
	await driver.call('set_fact', { id: 'us.schf.l34', value: null });
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
	await expect(page.getByText('Official PDF package generated successfully!')).toBeVisible();
	expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');
});

test('students: keyboard add, middle removal, identity and evidence stay with the survivor', async ({ page, driver }) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	const list = group(page, 'us.edu.student');
	const button = list.getByRole('button', { name: 'Add student', exact: true });
	await button.focus();
	await page.keyboard.press('Enter');
	await expect(list.getByRole('status')).toHaveText('1 of 5 added');
	await expect(list.getByRole('heading', { name: 'Student 1', exact: true })).toBeFocused();
	await answer(page, 'us.edu.student.0.qee_paid_2025', '1000');
	await answer(page, 'id.edu.student.0.name', 'Synthetic Alpha');
	await add(page, 'us.edu.student', 2);
	await answer(page, 'us.edu.student.1.qee_paid_2025', '2000');
	await answer(page, 'id.edu.student.1.name', 'Synthetic Beta');
	await question(page, 'us.edu.student.1.eligible_person_confirmed').getByRole('radio', { name: 'No', exact: true }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await add(page, 'us.edu.student', 3);
	await answer(page, 'us.edu.student.2.qee_paid_2025', '3000');
	await answer(page, 'id.edu.student.2.name', 'Synthetic Gamma');
	await question(page, 'us.edu.student.2.eligible_person_confirmed').getByRole('radio', { name: 'Yes', exact: true }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await list.getByRole('tab', { name: 'Student 2', exact: true }).click();
	await list.getByRole('button', { name: 'Remove Student 2', exact: true }).click();
	await expect(list.getByRole('status')).toHaveText('2 of 5 added');
	await list.getByRole('tab', { name: 'Student 2', exact: true }).click();
	await expect(page.locator('[id="input-id.edu.student.1.name"]')).toHaveValue('Synthetic Gamma');
	await expect(page.locator('[id="input-us.edu.student.1.qee_paid_2025"]')).toHaveValue('$3,000.00');
	await expect(question(page, 'us.edu.student.1.eligible_person_confirmed').getByRole('radio', { name: 'Yes', exact: true })).toHaveAttribute('aria-checked', 'true');
	const diagnostics = await driver.call<Diagnostic[]>('get_diagnostics');
	expect(diagnostics.some(d => d.severity === 'error' && d.ids.some(id => id.startsWith('us.edu.')))).toBe(true);
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
	await expect(page.locator('[id="input-id.edu.student.1.name"]')).toHaveValue('Synthetic Gamma');
});

test('student limit and delayed duplicate clicks cannot create extra entries', async ({ page, driver }) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	driver.delayNextGroup = true;
	const list = group(page, 'us.edu.student');
	const button = list.getByRole('button', { name: 'Add student', exact: true });
	await button.click();
	await expect(button).toBeDisabled();
	await page.keyboard.press('Enter');
	await expect(list.getByRole('status')).toHaveText('1 of 5 added');
	for (let count = 2; count <= 5; count++) await add(page, 'us.edu.student', count);
	await expect(list.getByRole('button', { name: 'Add another student' })).toBeDisabled();
	await expect(list.getByText('Supported limit reached (5).')).toBeVisible();
	await list.getByRole('tab', { name: 'Student 3', exact: true }).click();
	await list.getByRole('button', { name: 'Remove Student 3', exact: true }).click();
	await expect(list.getByRole('status')).toHaveText('4 of 5 added');
	await add(page, 'us.edu.student', 5);
	await expect(page.locator('[id="input-us.edu.student.4.qee_paid_2025"]')).toHaveValue('');
});

test('vehicles remain owned by their business after switching and middle removal', async ({ page }) => {
	await start(page);
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
	for (let count = 1; count <= 3; count++) {
		await add(page, 'us.schc', count);
		await add(page, `us.schc.${count - 1}.vehicle`, 1);
		await answer(page, `us.schc.${count - 1}.vehicle.0.parking_tolls`, String(count * 100));
		await expect(group(page, `us.schc.${count - 1}.vehicle`).getByRole('button', { name: 'Add another vehicle' })).toBeDisabled();
	}
	const businesses = group(page, 'us.schc');
	await businesses.getByRole('tab', { name: 'Business 2', exact: true }).click();
	await businesses.getByRole('button', { name: 'Remove Business 2', exact: true }).click();
	await expect(businesses.getByRole('status').first()).toHaveText('2 of 5 added');
	await businesses.getByRole('tab', { name: 'Business 2', exact: true }).click();
	await expect(page.locator('[id="input-us.schc.1.vehicle.0.parking_tolls"]')).toHaveValue('$300.00');
	await businesses.getByRole('tab', { name: 'Business 1', exact: true }).click();
	await expect(page.locator('[id="input-us.schc.0.vehicle.0.parking_tolls"]')).toHaveValue('$100.00');
	await group(page, 'us.schc.0.vehicle').getByRole('button', { name: 'Remove Vehicle 1', exact: true }).click();
	await add(page, 'us.schc.0.vehicle', 1);
	await expect(page.locator('[id="input-us.schc.0.vehicle.0.parking_tolls"]')).toHaveValue('');
});

test('documents block business removal until reassigned', async ({ page, driver }) => {
	await start(page);
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
	await add(page, 'us.schc', 1);
	await add(page, 'us.schc', 2);
	// Setup a source document through the real API; current document UI has no NEC add button.
	await driver.call('add_document', { kind: '1099-nec', data: { '1': '1000' } });
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
	const list = group(page, 'us.schc');
	await list.getByRole('tab', { name: 'Business 1', exact: true }).click();
	await expect(list.getByRole('button', { name: 'Remove Business 1', exact: true })).toBeDisabled();
	await expect(list.getByText(/Reassign or remove the inputs/)).toBeVisible();
	await question(page, 'us.1099-nec.0.schc').getByRole('button', { name: 'Increase count' }).click();
	await expect(list.getByRole('button', { name: 'Remove Business 1', exact: true })).toBeEnabled();
	await list.getByRole('tab', { name: 'Business 2', exact: true }).click();
	await expect(list.getByRole('button', { name: 'Remove Business 2', exact: true })).toBeDisabled();
	await list.getByRole('tab', { name: 'Business 1', exact: true }).click();
	await list.getByRole('button', { name: 'Remove Business 1', exact: true }).click();
	await expect(list.getByRole('status').first()).toHaveText('1 of 5 added');
	await expect(list.getByRole('button', { name: 'Remove Business 1', exact: true })).toBeDisabled();
});

test('failed answers survive navigation, block save/list changes and can be retried', async ({ page, driver }) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	await add(page, 'us.edu.student', 1);
	driver.failNextFact = true;
	await answer(page, 'us.edu.student.0.qee_paid_2025', '1234');
	await expect(page.getByText('Synthetic answer transport failure', { exact: true })).toBeVisible();
	await group(page, 'us.edu.student').getByRole('button', { name: 'Add another student' }).click();
	await expect(group(page, 'us.edu.student').getByRole('status')).toHaveText('1 of 5 added');
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
	await expect(page.locator('[id="input-us.edu.student.0.qee_paid_2025"]')).toHaveValue('$1,234.00');
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByText('Finish or retry unsaved interview answers before saving.')).toBeVisible();
	await page.getByRole('button', { name: 'Cancel', exact: true }).click();
	await page.getByRole('button', { name: 'Retry unsaved answers', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Retry unsaved answers', exact: true })).toHaveCount(0);
	await add(page, 'us.edu.student', 2);
	await group(page, 'us.edu.student').getByRole('tab', { name: 'Student 1', exact: true }).click();
	await expect(page.locator('[id="input-us.edu.student.0.qee_paid_2025"]')).toHaveValue('$1,234.00');
});

test('failed interview refresh disables stale inputs until retry succeeds', async ({ page, driver }) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	driver.failNextInterview = true;
	await group(page, 'us.edu.student').getByRole('button', { name: 'Add student', exact: true }).click();
	await expect(page.getByText(/Could not load questions:.*Synthetic interview transport failure/)).toBeVisible();
	await expect(group(page, 'us.edu.student').getByRole('button', { name: 'Add student', exact: true })).toBeDisabled();
	await page.getByRole('button', { name: 'Retry loading', exact: true }).click();
	await expect(group(page, 'us.edu.student').getByRole('status')).toHaveText('1 of 5 added');
	await expect(page.locator('[id="input-us.edu.student.0.qee_paid_2025"]')).toBeEnabled();
});

test('encrypted save survives a fresh browser and Rust process, including empty entries', async ({ page, driver, browser, baseURL }) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	await add(page, 'us.edu.student', 1);
	await answer(page, 'us.edu.student.0.qee_paid_2025', '1234');
	await answer(page, 'id.edu.student.0.name', 'Synthetic Saved Student');
	await add(page, 'us.edu.student', 2);
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Self-Employment & Freelance (Schedule C)');
	await add(page, 'us.schc', 1);
	await add(page, 'us.schc.0.vehicle', 1);
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByLabel('Lock this file with a passphrase', { exact: true }).check();
	await page.getByLabel('Passphrase', { exact: true }).fill('synthetic-test-passphrase');
	await page.getByLabel('Confirm passphrase', { exact: true }).fill('synthetic-test-passphrase');
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	const bytes = await readFile(driver.savePath);
	expect(bytes.includes(Buffer.from('Synthetic Saved Student'))).toBe(false);
	const { Driver } = await import('./driver.js');
	const fresh = new Driver(driver.directory);
	const context = await browser.newContext({ baseURL });
	try {
		const reopened = await context.newPage();
		await fresh.install(reopened);
		await reopened.goto('/');
		// Welcome screen should not ask for a passphrase before a file is opened
		await expect(reopened.getByLabel(/passphrase/i)).toHaveCount(0);
		await reopened.getByLabel('File Path', { exact: true }).fill(driver.savePath);
		await reopened.getByRole('button', { name: 'Open Return File' }).click();

		const unlockDialog = reopened.getByRole('dialog', { name: 'Unlock encrypted return' });
		await expect(unlockDialog).toBeVisible();
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('wrong-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
		await expect(unlockDialog.getByRole('alert')).toBeVisible();
		await expect(reopened.getByRole('button', { name: 'Start 2025 Return' })).toBeVisible();
		await unlockDialog.getByRole('button', { name: 'Cancel', exact: true }).click();
		await expect(unlockDialog).toHaveCount(0);

		// Also verify clicking Open Return File with an empty File Path opens the picker and prompts for passphrase
		await reopened.getByLabel('File Path', { exact: true }).fill('');
		await reopened.getByRole('button', { name: 'Open Return File' }).click();
		await expect(unlockDialog).toBeVisible();
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('synthetic-test-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
		await expect(unlockDialog).toHaveCount(0);
		await openStage(reopened, 'Deductions & Credits');
		await openTopic(reopened, 'Education Credits & Students (Form 8863)');
		await expect(group(reopened, 'us.edu.student').getByRole('status')).toHaveText('2 of 5 added');
		await group(reopened, 'us.edu.student').getByRole('tab', { name: 'Student 1', exact: true }).click();
		await expect(reopened.locator('[id="input-id.edu.student.0.name"]')).toHaveValue('Synthetic Saved Student');
		await openStage(reopened, 'Wages & Income');
		await openTopic(reopened, 'Self-Employment & Freelance (Schedule C)');
		await expect(group(reopened, 'us.schc.0.vehicle').getByRole('status')).toHaveText('1 of 1 added');
	} finally {
		await context.close();
		await fresh.close();
	}
});

test('passwordless encrypted save prevents plaintext reads and reopens without passphrase prompt', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	await start(page);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Education Credits & Students (Form 8863)');
	await add(page, 'us.edu.student', 1);
	await answer(page, 'us.edu.student.0.qee_paid_2025', '1500');
	await answer(page, 'id.edu.student.0.name', 'Synthetic Passwordless Student');

	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await expect(page.getByLabel('Lock this file with a passphrase', { exact: true })).not.toBeChecked();
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);

	const bytes = await readFile(driver.savePath);
	expect(bytes.subarray(0, 10).toString()).toBe('T4A_ENC_02');
	expect(bytes.includes(Buffer.from('Synthetic Passwordless Student'))).toBe(false);

	const { Driver } = await import('./driver.js');
	const fresh = new Driver(driver.directory);
	const context = await browser.newContext({ baseURL });
	try {
		const reopened = await context.newPage();
		await fresh.install(reopened);
		await reopened.goto('/');
		await reopened.getByLabel('File Path', { exact: true }).fill(driver.savePath);
		await reopened.getByRole('button', { name: 'Open Return File' }).click();
		await expect(reopened.getByRole('dialog', { name: 'Unlock encrypted return' })).toHaveCount(0);
		await expect(reopened.locator('.interview-sidebar')).toBeVisible();
		await openStage(reopened, 'Deductions & Credits');
		await openTopic(reopened, 'Education Credits & Students (Form 8863)');
		await expect(reopened.locator('[id="input-id.edu.student.0.name"]')).toHaveValue('Synthetic Passwordless Student');
	} finally {
		await context.close();
		await fresh.close();
	}
});

test('EIC boundary on a shared line: Schedule E income entered in the interview refuses export', async ({ page, driver }) => {
	// i1040gi (2025) p.40 Step 2 q.4: Schedule E income sends the filer to Pub 596 Worksheet 1,
	// which is unsupported. The EIC rule reports it on Schedule 1 line 5, a line it shares.
	await enterPilot(page, driver);
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.taxpayer.ssn_valid_for_eic', 'Yes');
	await choose(page, 'us.main_home_in_us_over_half_year', 'Yes');
	const blocking = async () => (await driver.call<Diagnostic[]>('get_diagnostics')).filter(d => d.severity === 'error' || d.severity === 'unsupported').map(d => [d.severity, d.ids]);
	expect(await blocking()).toEqual([]);
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
	await page.locator('details.advanced-f4562-panel', { hasText: 'Manual Schedule E Line 41 override' }).locator('summary').click();
	await answer(page, 'us.sche.l41', '400');
	// The EIC rule's Worksheet 1 boundary, plus Schedule 1's own unimplemented-Schedule E boundary.
	expect(await blocking()).toEqual([['unsupported', ['us.sch1.l5']], ['unsupported', ['us.sche.l41']]]);
	await expectRefused(page, join(driver.directory, 'eic-schedule-e.pdf'), 'us.sch1.l5');
	// A zero amount is no Schedule E income, so the EIC boundary goes. The money control cannot
	// clear an answer (blank saves 0.00), so Schedule 1's supplied-value boundary stays; clearing
	// and re-exporting is covered by crates/t4a-session/tests/eic_shared_boundaries.rs.
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
	await answer(page, 'us.sche.l41', '0');
	expect(await blocking()).toEqual([['unsupported', ['us.sche.l41']]]);
	// The remaining non-credit boundary refuses export too, even with the EIC resolved.
	await expectRefused(page, join(driver.directory, 'zero-schedule-e.pdf'), 'us.sche.l41');
});

/** Enters the Direct File EIC pilot's inputs through the UI, up to its eligibility answers. */
async function enterPilot(page: Page, driver: Driver) {
	// The pilot has no California oracle: start a federal-only return.
	await page.goto('/');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(question(page, 'us.taxpayer.dob')).toBeVisible();
	await expect(page.getByText('Demo data · not a tax return')).toHaveCount(0);
	expect((await driver.call<Summary>('get_summary')).jurisdictions.map(j => j.id)).toEqual(['us']);
	await answer(page, 'us.taxpayer.dob', '1985-01-23');
	await choose(page, 'us.taxpayer.can_be_claimed_as_dependent', 'No');
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.taxpayer.is_qualifying_child_of_another', 'No');
	await choose(page, 'us.eic.prior_disallowance', 'No current restriction');
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	await expect(page.getByText('Wages, tips, other compensation', { exact: true })).toBeVisible();
	await box(page, '1', '7300');
	await box(page, '2', '300');
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-G', exact: true }).click();
	await expect(page.getByText('Unemployment compensation', { exact: true })).toBeVisible();
	await box(page, '1', '8502');
	await box(page, '4', '920');
	await expect.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find(j => j.id === 'us')?.agi).toBe('15802.00');
}

/** Clicks a labelled radio in one interview question and waits for the engine round trip. */
async function choose(page: Page, id: string, name: string) {
	const radio = question(page, id).getByRole('radio', { name, exact: true });
	await radio.click();
	await expect(radio).toHaveAttribute('aria-checked', 'true');
	await expect(page.locator('.questions-list, .guided-topic-fieldset')).toBeEnabled();
}

async function box(page: Page, number: string, value: string) {
	const input = page.locator(`.box-${number} input`);
	await input.focus();
	await input.fill(value);
	await input.blur();
}

async function exportPackage(page: Page, path: string) {
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	await page.getByLabel('Save Package To').fill(path);
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
}

async function expectRefused(page: Page, path: string, mentions = '') {
	await exportPackage(page, path);
	await expect(page.getByRole('alert').filter({ hasText: 'Filing export refused' }).filter({ hasText: mentions })).toBeVisible();
	await expect(page.getByText('Official PDF package generated successfully!')).toHaveCount(0);
	await expect(access(path)).rejects.toThrow();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
}

test('Direct File EIC pilot: AGI above earned income via UI, refusals, forms and printed 1040', async ({ page, driver }) => {
	// Oracle: fixtures/synthetic/2025/eic-single-agi-exceeds-earned-income.toml, derived from IRS
	// 2025 sources in research/PUBLIC-EIC-PILOT-IMPLEMENTATION.md, never from engine output.
	await enterPilot(page, driver);

	// Missing evidence (i1040gi 2025 p.40 SSN, p.42 main home) and Form 8862 (p.43) block filing.
	const pdf = join(driver.directory, 'eic-pilot.pdf');
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await expectRefused(page, pdf);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.taxpayer.ssn_valid_for_eic', 'Yes');
	await expectRefused(page, pdf);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.main_home_in_us_over_half_year', 'Yes');
	await choose(page, 'us.eic.prior_disallowance', 'Form 8862 required');
	const blocking = (diagnostics: Diagnostic[]) => diagnostics.filter(d => d.severity === 'error' || d.severity === 'unsupported').map(d => [d.severity, d.ids]);
	expect(blocking(await driver.call<Diagnostic[]>('get_diagnostics'))).toEqual([['unsupported', ['us.eic.prior_disallowance']]]);
	await expectRefused(page, pdf);
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.eic.prior_disallowance', 'No current restriction');
	expect(blocking(await driver.call<Diagnostic[]>('get_diagnostics'))).toEqual([]);

	await expect(page.getByRole('button', { name: 'Federal Refund: $1,465.00 (Form 1040)' })).toBeVisible();
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const showInternalBtn = page.getByRole('button', { name: /Show internal worksheets/i });
	if (await showInternalBtn.isVisible().catch(() => false)) {
		await showInternalBtn.click();
	}
	const row = (id: string) => page.getByRole('row').filter({ has: page.getByText(id, { exact: true }) });
	for (const [id, amount] of Object.entries({
		'us.f1040.l1z': '$7,300.00', 'us.f1040.l8': '$8,502.00', 'us.f1040.l11b': '$15,802.00',
		'us.f1040.l12e': '$15,750.00', 'us.f1040.l15': '$52.00', 'us.f1040.l16': '$6.00', 'us.f1040.l24': '$6.00',
		'us.f1040.l25d': '$1,220.00', 'us.f1040.ws.eic_a.l2': '$560.00', 'us.f1040.ws.eic_a.l5': '$251.00',
		'us.f1040.l27a': '$251.00', 'us.f1040.l33': '$1,471.00', 'us.f1040.l34': '$1,465.00'
	})) await expect(row(id)).toContainText(amount);
	await page.getByRole('tab', { name: 'Schedule 1', exact: true }).click();
	await expect(row('us.sch1.l7')).toContainText('$8,502.00');

	await exportPackage(page, pdf);
	await expect(page.getByText('Official PDF package generated successfully!')).toBeVisible();
	await expect(page.getByRole('alert').filter({ hasText: 'Export failed' })).toHaveCount(0);
	// Read the flattened official pages back by field rectangle with the project's extractor.
	const extracted = join(driver.directory, 'eic-pilot-extract.json');
	const t4a = resolve('../target/debug/t4a' + (process.platform === 'win32' ? '.exe' : ''));
	await promisify(execFile)(t4a, ['extract', pdf, '--out', extracted]);
	const printed = JSON.parse(await readFile(extracted, 'utf8')) as {
		pages_total: number; per_form_page_counts: Record<string, number>; values: Record<string, string>;
	};
	// Cover + 1040 + Schedule 1; Schedule EIC is attached only with a qualifying child (f1040sei p.1).
	expect(printed.pages_total).toBe(5);
	expect(printed.per_form_page_counts).toEqual({ f1040: 2, sch1: 2 });
	expect(printed.values).toMatchObject({
		'us.f1040.l0.filing.single': 'true', 'us.f1040.l1a': '7300', 'us.f1040.l1z': '7300',
		'us.f1040.l8': '8502', 'us.f1040.l9': '15802', 'us.f1040.l11a': '15802', 'us.f1040.l11b': '15802',
		'us.f1040.l12e': '15750', 'us.f1040.l15': '52', 'us.f1040.l16': '6', 'us.f1040.l24': '6',
		'us.f1040.l25a': '300', 'us.f1040.l25b': '920', 'us.f1040.l25d': '1220', 'us.f1040.l27a': '251',
		'us.f1040.l32': '251', 'us.f1040.l33': '1471', 'us.f1040.l34': '1465', 'us.f1040.l35a': '1465',
		'us.sch1.l7': '8502', 'us.sch1.l10': '8502'
	});
});


test('plaintext saved return opens immediately without asking for a passphrase', async ({ page, driver }) => {
	const plainPath = join(driver.directory, 'plain.t4a');
	await driver.call('new_return', { tax_year: 2025, states: [] });
	await driver.call('set_fact', { id: 'us.filing_status', value: 'single' });
	await driver.call('save_return', { path: plainPath });
	await driver.call('new_return', { tax_year: 2025, states: [] });

	await page.goto('/');
	await expect(page.getByLabel(/passphrase/i)).toHaveCount(0);
	await page.getByLabel('File Path', { exact: true }).fill(plainPath);
	await page.getByRole('button', { name: 'Open Return File' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	await expect(page.locator('.interview-sidebar')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Wages & Income', exact: true })).toBeVisible();
});
