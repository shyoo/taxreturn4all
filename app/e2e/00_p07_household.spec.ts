import { execFile } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import type { Diagnostic } from '../src/lib/engine/types.js';
import { test, expect, start, openStage, openPersonalStep, openTopic, group, question, add, answer } from './driver.js';

async function choose(page: Page, id: string, name: string) {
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

test('P07 household: UI entry, encrypted fresh-process reopen and mapped official PDF lines', async ({ page, driver, browser, baseURL }) => {
	test.setTimeout(180_000);
	// Independent oracle: research/P07-HOUSEHOLD-2025.md. No setup facts are injected.
	await start(page);
	await answer(page, 'us.taxpayer.dob', '1991-07-30');
	await choose(page, 'us.taxpayer.ssn_valid_for_employment', 'Yes');
	await choose(page, 'us.taxpayer.can_be_claimed_as_dependent', 'No');
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await choose(page, 'us.taxpayer.paid_over_half_home_costs', 'Yes');
	await openPersonalStep(page, '3. Family & Dependents');
	for (const [index, relationship, dob, last] of [
		[0, 'Son', '2004-03-01', 'Student'], [1, 'Daughter', '2016-02-17', 'Child']
	] as const) {
		await add(page, 'us.person', index + 1);
		const prefix = `us.person.${index}.`;
		await choose(page, prefix + 'relationship', relationship);
		await choose(page, prefix + 'citizenship', 'U.S. citizen');
		await answer(page, prefix + 'dob', dob);
		await question(page, prefix + 'months_lived_with_taxpayer').getByRole('radio', { name: 'Full year (12 months)', exact: true }).click();
		await expect(page.locator('.questions-list')).toBeEnabled();
		const optionalPanel = group(page, 'us.person').locator('.special-rules-panel');
		if ((await optionalPanel.count()) > 0 && !(await optionalPanel.evaluate((el) => el.hasAttribute('open')))) {
			await optionalPanel.locator('summary').click();
		}
		await answer(page, `id.dependent.${index}.name.first`, 'Synthetic');
		await answer(page, `id.dependent.${index}.name.last`, last);
		await answer(page, `id.dependent.${index}.ssn`, '0'.repeat(9));
		await answer(page, prefix + 'gross_income', '0');
		for (const field of ['ssn_valid_for_employment', 'ssn_valid_for_eic', 'has_valid_tin', 'eic_home_in_us_confirmed', 'taxpayer_provided_over_half_support']) await choose(page, prefix + field, 'Yes');
		for (const field of ['provided_over_half_own_support', 'files_joint_return', 'is_married', 'is_permanently_totally_disabled', 'has_competing_claim', 'custodial_parent_released_claim']) await choose(page, prefix + field, 'No');
		await choose(page, prefix + 'is_full_time_student', index === 0 ? 'Yes' : 'No');
	}
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Head of household');
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.taxpayer.ssn_valid_for_eic', 'Yes');
	await choose(page, 'us.taxpayer.is_qualifying_child_of_another', 'No');
	await choose(page, 'us.eic.prior_disallowance', 'No current restriction');
	await page.locator('.interview-sidebar').getByRole('button', { name: 'California', exact: true }).click();
	await choose(page, 'ca.residency.status', 'Full-year California resident (Form 540)');
	await choose(page, 'ca.health_coverage.full_year', 'Yes');
	await choose(page, 'ca.use_tax.method', 'No use tax due ($0 — most people)');
	await choose(page, 'ca.ftb3532.marital_status', '1d Final decree of divorce, legal separation, dissolution, or termination by 12/31/2025');
	await question(page, 'ca.dependents.count').getByRole('button', { name: 'Increase count' }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await question(page, 'ca.dependents.count').getByRole('button', { name: 'Increase count' }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await openTopic(page, 'State Tax Credits');
	await choose(page, 'ca.ftb3514.opt_out', 'No');
	await choose(page, 'ca.ftb3514.eligibility_confirmed', 'Yes');
	await choose(page, 'ca.ftb3514.prior_disallowance', 'No');
	await choose(page, 'ca.ftb3514.young_child_qualifies', 'No');
	await answer(page, 'ca.ftb3514.investment_income', '85');
	for (let count = 0; count < 2; count++) {
		await question(page, 'ca.ftb3514.qualifying_children_count').getByRole('button', { name: 'Increase count' }).click();
		await expect(page.locator('.questions-list')).toBeEnabled();
	}
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	for (const [number, value] of [['1', '24500'], ['2', '300'], ['3', '24500'], ['4', '1519'], ['5', '24500'], ['6', '355.25'], ['16', '24500'], ['17', '120']]) await box(page, number, value);
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-INT', exact: true }).click();
	const interest = page.locator('.box').filter({ has: page.getByText('Interest income', { exact: true }) }).locator('input');
	await interest.focus();
	await interest.fill('85');
	await interest.blur();
	await expect(page.getByRole('button', { name: 'Federal Refund: $8,894.00 (Form 1040)', exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'CA Refund: $469.00 (California 540)', exact: true })).toBeVisible();
	expect((await driver.call<Diagnostic[]>('get_diagnostics')).filter(d => ['error', 'unsupported'].includes(d.severity))).toEqual([]);
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByLabel('Lock this file with a passphrase', { exact: true }).check();
	await page.getByLabel('Passphrase', { exact: true }).fill('synthetic-p07-passphrase');
	await page.getByLabel('Confirm passphrase', { exact: true }).fill('synthetic-p07-passphrase');
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	expect((await readFile(driver.savePath)).includes(Buffer.from('Synthetic'))).toBe(false);
	const { Driver } = await import('./driver.js');
	const fresh = new Driver(driver.directory);
	const context = await browser.newContext({ baseURL });
	try {
		const reopened = await context.newPage();
		await fresh.install(reopened);
		await reopened.goto('/');
		await reopened.getByLabel('File Path', { exact: true }).fill(driver.savePath);
		await reopened.getByRole('button', { name: 'Open Return File' }).click();
		const unlockDialog = reopened.getByRole('dialog', { name: 'Unlock encrypted return' });
		await expect(unlockDialog).toBeVisible();
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('synthetic-p07-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
		await expect(unlockDialog).toHaveCount(0);
		await expect(reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true })).toHaveAttribute('aria-current', 'page');
		await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
		await openStage(reopened, 'Personal & Family');
		await openPersonalStep(reopened, '3. Family & Dependents');
		await expect(group(reopened, 'us.person').getByRole('status')).toHaveText('2 of 4 added');
		await group(reopened, 'us.person').getByRole('tab', { name: 'Dependent 1', exact: true }).click();
		await expect(reopened.locator('[id="input-id.dependent.0.name.last"]')).toHaveValue('Student');
		await expect(question(reopened, 'us.person.0.is_full_time_student').getByRole('radio', { name: 'Yes', exact: true })).toHaveAttribute('aria-checked', 'true');
		const pdf = join(driver.directory, 'p07-household.pdf');
		await exportPackage(reopened, pdf);
		await expect(reopened.getByText('Official PDF package generated successfully!')).toBeVisible();
		const extracted = join(driver.directory, 'p07-extract.json');
		await promisify(execFile)(resolve('../target/debug/t4a' + (process.platform === 'win32' ? '.exe' : '')), ['extract', pdf, '--out', extracted]);
		const printed = JSON.parse(await readFile(extracted, 'utf8')) as { values: Record<string, string> };
		expect(printed.values).toMatchObject({
			'us.f1040.l0.dependent.0.student': 'true', 'us.f1040.l0.dependent.0.odc': 'true',
			'us.f1040.l0.dependent.1.ctc': 'true', 'us.f1040.l11b': '24585',
			'us.f1040.l16': '96', 'us.f1040.l19': '96', 'us.f1040.l27a': '6894',
			'us.f1040.l28': '1700', 'us.f1040.l34': '8894', 'ca.f540.l115': '469',
			'ca.f3532.l1d': 'true', 'ca.f3532.l2a': 'true', 'ca.f3532.l3a.yes': 'true',
			'ca.f3532.l3b.no': 'true', 'ca.f3532.l4': '0', 'ca.f3532.l5': '365'
		});
	} finally {
		await context.close();
		await fresh.close();
	}
});
