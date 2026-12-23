import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Summary } from '../src/lib/engine/types.js';
import {
	add,
	answer,
	expect,
	group,
	openAdvancedSearch,
	openPersonalStep,
	openStage,
	openTopic,
	question,
	start,
	test
} from './driver.js';

test('guided interview replaces raw 1,755-question dump with conversational steps, life events, state filtering, and advanced search', async ({
	page,
	driver
}) => {
	await start(page);

	// 1. Fresh Personal & Family Step 1 shows fewer than 15 clean questions (no raw us.* or * wildcards)
	const step1Questions = page.locator('.questions-list .question-card');
	const step1Count = await step1Questions.count();
	expect(step1Count).toBeGreaterThanOrEqual(8);
	expect(step1Count).toBeLessThan(15);
	const labels = await step1Questions.locator('.question-label').allTextContents();
	for (const label of labels) {
		expect(label).not.toContain('us.');
		expect(label).not.toContain('*');
	}
	await expect(question(page, 'us.taxpayer.dob')).toContainText('Your date of birth');

	// Answer About You
	await answer(page, 'us.taxpayer.dob', '1992-08-14');
	await choose(page, 'us.taxpayer.can_be_claimed_as_dependent', 'No');
	await choose(page, 'us.taxpayer.ssn_valid_for_employment', 'Yes');

	// 2. Step 2 Life Events: spouse fields appear only when Married/MFJ and hide when Unmarried
	await openPersonalStep(page, '2. Life Events');
	await expect(question(page, 'us.spouse.dob')).toHaveCount(0);
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Married');
	await expect(question(page, 'us.taxpayer.spouse_lived_in_home_last_6_months')).toBeVisible();
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await expect(question(page, 'us.taxpayer.spouse_lived_in_home_last_6_months')).toHaveCount(0);

	// 3. Step 3 Family & Dependents: add a 2025 newborn child
	await openPersonalStep(page, '3. Family & Dependents');
	await add(page, 'us.person', 1);
	await choose(page, 'us.person.0.relationship', 'Daughter');
	await answer(page, 'us.person.0.dob', '2025-04-02');
	await expect(page.locator('#q-us\\.person\\.0\\.dob')).toBeVisible();

	// 4. Step 4 Filing Status: Pub 501 recommendation cards sync with us.filing_status
	await openPersonalStep(page, '4. Filing Status');
	await expect(page.getByRole('radiogroup', { name: 'Choose your filing status' })).toBeVisible();
	await choose(page, 'us.filing_status', 'Single');

	// Clear newborn before finishing a minimal single W-2 return cleanly
	await openPersonalStep(page, '3. Family & Dependents');
	await group(page, 'us.person').getByRole('button', { name: 'Remove Dependent 1', exact: true }).click();
	await expect(group(page, 'us.person').getByRole('status')).toHaveText('0 of 4 added');

	// 5. California resident view hides Form 540NR / Schedule CA (540NR) questions
	await openStage(page, 'California');
	await expect(question(page, 'ca.residency.status')).toBeVisible();
	expect(await page.locator('[id^="q-ca.schcanr."], [id^="q-ca.f540nr."]').count()).toBe(0);
	await choose(page, 'ca.health_coverage.full_year', 'Yes');

	// 6. Opt-in Topic Hub for Federal Credits (EIC opt-out) & Form 1098 AI/PDF import
	await openStage(page, 'Deductions & Credits');
	const dedBanner = page.getByRole('region', { name: 'Standard vs Itemized Deduction Comparison' });
	await expect(dedBanner).toBeVisible();
	await openTopic(page, 'Home Mortgage & Property Taxes (Schedule A)');
	// Standard vs Itemized comparison must not appear while typing inside a topic form
	await expect(dedBanner).toHaveCount(0);
	const import1098Region = page.getByRole('region', { name: 'Home Mortgage Interest and Points' });
	await expect(import1098Region).toBeVisible();
	await import1098Region.getByRole('button', { name: 'Import / Add Form 1098', exact: true }).click();
	await expect(page.getByRole('heading', { name: 'Import 1098 with AI (BYOA)' })).toBeVisible();
	await expect(page.getByRole('region', { name: 'Import W-2 / 1099 PDF (Local Text)' })).toBeVisible();
	await page.getByRole('button', { name: 'Delete this Document', exact: true }).click();

	await openStage(page, 'Deductions & Credits');
	await expect(dedBanner).toBeVisible();
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await expect(dedBanner).toHaveCount(0);
	await choose(page, 'us.eic.opt_out', 'Yes');

	// 7. Power Tools is removed from sidebar; unified TopBar "Search" button replaces Quick Jump and searches all fields
	await expect(page.locator('.app-sidebar').getByText('Power Tools')).toHaveCount(0);
	await expect(page.locator('.app-sidebar').getByRole('button', { name: /Advanced:\s*Search all fields/i })).toHaveCount(0);
	await expect(page.locator('.app-sidebar .sidebar-footer [data-testid="app-version"]')).toBeVisible();
	await expect(page.locator('.app-sidebar .sidebar-footer [data-testid="app-version"]')).toHaveText(
		/^v\d+\.\d+\.\d+/
	);
	await expect(page.getByRole('button', { name: /Quick Jump/i })).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Search', exact: true })).toBeVisible();

	const advDialog = await openAdvancedSearch(page, 'us.schf.l34');
	await expect(advDialog.locator('#q-us\\.schf\\.l34')).toBeVisible();
	await advDialog.getByRole('button', { name: 'Close advanced search' }).click();
	await expect(advDialog).toHaveCount(0);

	// 8. Enter W-2 in Tax Documents, verify RefundMeter updates & PDF exports cleanly
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: /^Income/ }).first().click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const box1 = page.locator('.box-1 input');
	await box1.focus();
	await box1.fill('80000');
	await box1.blur();
	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.total_tax)
		.toBe('9055.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	const pdf = join(driver.directory, 'guided-single-w2.pdf');
	await page.getByLabel('Save Package To').fill(pdf);
	await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
	await expect(page.getByText('Official PDF package generated successfully!')).toBeVisible();
	expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');
});

test('single Tab moves directly between inputs and dates support manual typing without calendar picker', async ({
	page,
	driver
}) => {
	await start(page);

	const firstName = page.locator('[id="input-id.taxpayer.name.first"]');
	const lastName = page.locator('[id="input-id.taxpayer.name.last"]');
	const ssn = page.locator('[id="input-id.taxpayer.ssn"]');
	const street = page.locator('[id="input-id.address.street"]');
	const dob = page.locator('[id="input-us.taxpayer.dob"]');
	const isBlindYes = page.locator('[id="input-us.taxpayer.is_blind-yes"]');
	const dependentYes = page.locator('[id="input-us.taxpayer.can_be_claimed_as_dependent-yes"]');

	// Date input is a plain manual text box rather than a native calendar picker
	await expect(dob).toHaveAttribute('type', 'text');

	// Single Tab moves cleanly from input to input even while saving edits across setFact refreshes
	await firstName.focus();
	await page.keyboard.type('Alex');
	await page.keyboard.press('Tab');
	await expect(lastName).toBeFocused();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await expect(lastName).toBeFocused();

	await page.keyboard.type('Taylor');
	await page.keyboard.press('Tab');
	await expect(ssn).toBeFocused();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await expect(ssn).toBeFocused();

	await page.keyboard.press('Tab');
	await expect(street).toBeFocused();

	// Reject invalid calendar date cleanly without sending corrupt data to engine
	await dob.focus();
	await dob.fill('02/30/2025');
	await page.keyboard.press('Tab');
	await expect(question(page, 'us.taxpayer.dob').getByRole('alert')).toBeVisible();
	// Tab stops at the keyboard-accessible (i) Explain button for is_blind before its radio group
	await expect(question(page, 'us.taxpayer.is_blind').getByRole('button', { name: 'Explain', exact: true })).toBeFocused();
	await page.keyboard.press('Tab');
	await expect(isBlindYes).toBeFocused();

	// Accept manual MM/DD/YYYY entry, store canonical ISO date, clear error, and preserve roving tabindex in radio groups
	const isBlindExplain = question(page, 'us.taxpayer.is_blind').getByRole('button', {
		name: 'Explain',
		exact: true
	});
	await dob.focus();
	await dob.fill('08/14/1992');
	await page.keyboard.press('Tab');
	await expect(isBlindExplain).toBeFocused();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await page.keyboard.press('Tab');
	await expect(isBlindYes).toBeFocused();
	await expect(dob).toHaveValue('08/14/1992');
	await expect(question(page, 'us.taxpayer.dob').getByRole('alert')).toHaveCount(0);

	const interview = await driver.call<{ questions: { fact: string; value: unknown }[] }>('get_interview', {
		section: 'federal'
	});
	expect(interview.questions.find((q) => q.fact === 'us.taxpayer.dob')?.value).toEqual({
		date: '1992-08-14'
	});

	// Roving tabindex skips the 'No' radio button; next Tab lands on the next question's keyboard-accessible Explain button
	await page.keyboard.press('Tab');
	await expect(question(page, 'us.taxpayer.can_be_claimed_as_dependent').getByRole('button', { name: 'Explain', exact: true })).toBeFocused();
	await page.keyboard.press('Tab');
	await expect(dependentYes).toBeFocused();

	// Clicking Explain still toggles help and citation panels when needed
	await question(page, 'us.taxpayer.dob').getByRole('button', { name: 'Explain', exact: true }).click();
	await expect(question(page, 'us.taxpayer.dob').getByRole('region', { name: 'Help text' })).toBeVisible();
});

test('dense multi-column layout groups identity/address fields, uses Explain pictogram only on rule fields, and fits without vertical scroll', async ({
	page
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	const firstBox = await question(page, 'id.taxpayer.name.first').boundingBox();
	const lastBox = await question(page, 'id.taxpayer.name.last').boundingBox();
	const ssnBox = await question(page, 'id.taxpayer.ssn').boundingBox();
	expect(firstBox && lastBox && ssnBox).toBeTruthy();
	expect(Math.abs(lastBox!.y - firstBox!.y)).toBeLessThan(12);
	expect(Math.abs(ssnBox!.y - firstBox!.y)).toBeLessThan(12);
	expect(lastBox!.x).toBeGreaterThan(firstBox!.x);
	expect(ssnBox!.x).toBeGreaterThan(lastBox!.x);

	const streetBox = await question(page, 'id.address.street').boundingBox();
	const cityBox = await question(page, 'id.address.city').boundingBox();
	const stateBox = await question(page, 'id.address.state').boundingBox();
	const zipBox = await question(page, 'id.address.zip').boundingBox();
	expect(streetBox && cityBox && stateBox && zipBox).toBeTruthy();
	expect(Math.abs(cityBox!.y - streetBox!.y)).toBeLessThan(12);
	expect(Math.abs(stateBox!.y - streetBox!.y)).toBeLessThan(12);
	expect(Math.abs(zipBox!.y - streetBox!.y)).toBeLessThan(12);
	expect(streetBox!.y).toBeGreaterThan(firstBox!.y + 20);

	// Basic identity inputs omit Explain; rule-bearing facts use a compact SVG pictogram
	await expect(question(page, 'id.taxpayer.name.first').getByRole('button', { name: 'Explain' })).toHaveCount(0);
	await expect(question(page, 'id.taxpayer.name.last').getByRole('button', { name: 'Explain' })).toHaveCount(0);
	await expect(question(page, 'id.address.street').getByRole('button', { name: 'Explain' })).toHaveCount(0);

	const dobExplain = question(page, 'us.taxpayer.dob').getByRole('button', { name: 'Explain', exact: true });
	await expect(dobExplain).toBeVisible();
	await expect(dobExplain.locator('svg')).toBeVisible();
	expect((await dobExplain.textContent())?.trim()).toBe('');

	// Opening (i) displays a floating popover without shifting the question card, input, or page layout
	const dobInput = question(page, 'us.taxpayer.dob').locator('input');
	const blindQuestion = question(page, 'us.taxpayer.is_blind');
	const dobInputBefore = await dobInput.boundingBox();
	const blindBefore = await blindQuestion.boundingBox();
	expect(dobInputBefore && blindBefore).toBeTruthy();

	await dobExplain.click();
	const dobHelp = question(page, 'us.taxpayer.dob').getByRole('region', { name: 'Help text' });
	await expect(dobHelp).toBeVisible();
	expect(await dobHelp.evaluate((el) => getComputedStyle(el).position)).toBe('fixed');

	const dobInputAfter = await dobInput.boundingBox();
	const blindAfter = await blindQuestion.boundingBox();
	const helpBox = await dobHelp.boundingBox();
	expect(dobInputAfter && blindAfter && helpBox).toBeTruthy();
	expect(Math.abs(dobInputAfter!.y - dobInputBefore!.y)).toBeLessThan(1);
	expect(Math.abs(blindAfter!.y - blindBefore!.y)).toBeLessThan(1);
	expect(helpBox!.x).toBeGreaterThanOrEqual(0);
	expect(helpBox!.y).toBeGreaterThanOrEqual(0);
	expect(helpBox!.x + helpBox!.width).toBeLessThanOrEqual(1480);
	expect(helpBox!.y + helpBox!.height).toBeLessThanOrEqual(960);

	// Opening another (i) button dismisses the first popover; Escape closes the active popover
	await blindQuestion.getByRole('button', { name: 'Explain', exact: true }).click();
	await expect(dobHelp).toHaveCount(0);
	const blindHelp = blindQuestion.getByRole('region', { name: 'Help text' });
	await expect(blindHelp).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(blindHelp).toHaveCount(0);

	// Step 1 About You fits cleanly in the default 1480x960 desktop viewport without vertical scroll
	const fitsWithoutVerticalScroll = await page.evaluate(
		() => document.documentElement.scrollHeight <= window.innerHeight
	);
	expect(fitsWithoutVerticalScroll).toBe(true);
});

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
	await expect(page.locator('.questions-list, .guided-topic-fieldset')).toBeEnabled();
}
