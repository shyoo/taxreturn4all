import { execFile } from 'node:child_process';
import { existsSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { join, resolve } from 'node:path';
import { promisify } from 'node:util';
import type { Page } from '@playwright/test';
import type { Diagnostic, Summary } from '../src/lib/engine/types.js';
import { test, expect, start, openStage, openPersonalStep, openTopic, group, question, add, answer, type Driver } from './driver.js';

async function choose(page: Page, id: string, name: string) {
	const radio = question(page, id).getByRole('radio', { name, exact: true });
	await radio.click();
	await expect(radio).toHaveAttribute('aria-checked', 'true');
	await expect(page.locator('.questions-list, .guided-topic-fieldset')).toBeEnabled();
}

async function setW2Box(page: Page, driver: Driver, number: string, value: string, expected: string) {
	const input = page.locator(`.box-${number} input`);
	await input.focus();
	await input.fill(value);
	await input.blur();
	await expect
		.poll(async () => (await driver.call<{ data: Record<string, string> }[]>('get_documents'))[0]?.data[number])
		.toBe(expected);
}

async function blocking(driver: Driver) {
	const diagnostics = await driver.call<Diagnostic[]>('get_diagnostics');
	return diagnostics
		.filter((d) => d.severity === 'error' || d.severity === 'unsupported')
		.map((d) => [d.severity, d.ids]);
}

const formRow = (page: Page, id: string) =>
	page.getByRole('row').filter({ has: page.getByText(id, { exact: true }) });

test('NY Form IT-201 end-to-end flow: W-2 NY withholding, meter, FormsView, encrypted reopen, and PDF export', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	await page.goto('/');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await page.getByLabel('New York Form IT-201 (Full-year resident)').check();
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(question(page, 'us.taxpayer.dob')).toBeVisible();
	await expect(page.getByText('Demo data · not a tax return')).toHaveCount(0);
	expect((await driver.call<Summary>('get_summary')).jurisdictions.map((j) => j.id)).toEqual(['us', 'ny']);

	// Federal baseline facts
	await answer(page, 'us.taxpayer.dob', '1990-05-15');
	await choose(page, 'us.taxpayer.ssn_valid_for_employment', 'Yes');
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.eic.opt_out', 'Yes');

	// New York interview facts (zero blocking diagnostics)
	await page.getByRole('button', { name: 'New York', exact: true }).click();
	await expect(question(page, 'ny.residency')).toBeVisible();
	await choose(page, 'ny.residency', 'Full-year resident');
	await choose(page, 'ny.filing_status', 'Single');
	await answer(page, 'ny.county', 'Albany');
	await answer(page, 'ny.school_district.name', 'Albany City School District');
	await answer(page, 'ny.school_district.code', '011');
	await answer(page, 'ny.sales_use_tax', '0');
	await choose(page, 'ny.nyc.full_year_resident', 'No');
	await choose(page, 'ny.nyc.living_quarters', 'No');
	await choose(page, 'ny.yonkers.full_year_resident', 'No');
	await choose(page, 'ny.yonkers.living_quarters', 'No');

	// Synthetic identity facts for official PDF export
	for (const [id, value] of Object.entries({
		'id.taxpayer.name.first': 'Synthetic',
		'id.taxpayer.name.last': 'NewYorker',
		'id.taxpayer.ssn': '0'.repeat(9),
		'id.taxpayer.dob': '1990-05-15',
		'id.address.street': '100 State St',
		'id.address.city': 'Albany',
		'id.address.state': 'NY',
		'id.address.zip': '12207',
		'id.w2.0.employer.ein': '00-0000000', // pii-ok: synthetic test fixture
		'id.w2.0.employer.name': 'Empire Test Corp'
	})) {
		await driver.call('set_fact', { id, value });
	}

	// W-2 with NY Box 15/16/17 withholding
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	await expect(page.getByText('Wages, tips, other compensation', { exact: true })).toBeVisible();
	await setW2Box(page, driver, '1', '48250', '48250.00');
	await setW2Box(page, driver, '2', '4000', '4000.00');
	await setW2Box(page, driver, '15', 'NY', 'NY');
	await setW2Box(page, driver, '16', '48250', '48250.00');
	await setW2Box(page, driver, '17', '2100', '2100.00');

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'ny')?.total_tax)
		.toBe('2051.00');
	expect(await blocking(driver)).toEqual([]);

	// RefundMeter live NY badge & summary popover
	const nyBadge = page.getByRole('button', { name: 'NY Refund: $49.00 (New York IT-201)', exact: true });
	await expect(nyBadge).toBeVisible();
	await expect(nyBadge).toContainText('NY');
	await nyBadge.click();
	const summaryDialog = page.getByRole('dialog', { name: 'Tax Calculation Summary' });
	await expect(summaryDialog).toBeVisible();
	await expect(summaryDialog).toContainText('New York (Form IT-201)');
	await expect(summaryDialog).toContainText('$48,250.00');
	await expect(summaryDialog).toContainText('$2,051.00');
	await page.getByRole('button', { name: 'Close summary' }).click();

	// Inspect ny.it201 lines in FormsView
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'New York Form IT-201 (Resident Return)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'ny.it201.l1': '$48,250.00',
		'ny.it201.l33': '$48,250.00',
		'ny.it201.l34': '$8,000.00',
		'ny.it201.l37': '$40,250.00',
		'ny.it201.l39': '$2,051.00',
		'ny.it201.l72': '$2,100.00',
		'ny.it201.l77': '$49.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	// Encrypted save & reopen in fresh process
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByLabel('Lock this file with a passphrase', { exact: true }).check();
	await page.getByLabel('Passphrase', { exact: true }).fill('synthetic-ny-passphrase');
	await page.getByLabel('Confirm passphrase', { exact: true }).fill('synthetic-ny-passphrase');
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	const savedBytes = await readFile(driver.savePath);
	expect(savedBytes.includes(Buffer.from('NewYorker'))).toBe(false);
	expect(savedBytes.includes(Buffer.from('Albany City School District'))).toBe(false);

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
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('synthetic-ny-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
		await expect(unlockDialog).toHaveCount(0);

		await expect(reopened.getByRole('button', { name: 'NY Refund: $49.00 (New York IT-201)', exact: true })).toBeVisible();
		await expect(reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true })).toHaveAttribute('aria-current', 'page');
		await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
		await reopened.getByRole('button', { name: 'New York', exact: true }).click();
		await expect(reopened.locator('[id="input-ny.county"]')).toHaveValue('Albany');
		await expect(reopened.locator('[id="input-ny.school_district.name"]')).toHaveValue(
			'Albany City School District'
		);

		// Export PDF if cached NYS blank PDFs exist on disk (present in parent workspace)
		const hasNyCache =
			existsSync(resolve('../research/cache/nys.blank.it201.2025.pdf')) &&
			existsSync(resolve('../research/cache/nys.blank.it2.2025.pdf'));
		if (hasNyCache) {
			const pdf = join(driver.directory, 'ny-it201-package.pdf');
			await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
			await reopened.getByLabel('Save Package To').fill(pdf);
			await reopened.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
			await expect(reopened.getByText('Official PDF package generated successfully!')).toBeVisible();
			expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');

			const extracted = join(driver.directory, 'ny-it201-extract.json');
			const t4a = resolve('../target/debug/t4a' + (process.platform === 'win32' ? '.exe' : ''));
			await promisify(execFile)(t4a, ['extract', pdf, '--out', extracted]);
			const printed = JSON.parse(await readFile(extracted, 'utf8')) as {
				per_form_page_counts: Record<string, number>;
				values: Record<string, string>;
			};
			expect(printed.per_form_page_counts).toMatchObject({ f1040: 2, it201: 4, it2: 1 });
			expect(printed.values).toMatchObject({
				'ny.it201.l1': '48250',
				'ny.it201.l33': '48250',
				'ny.it201.l34': '8000',
				'ny.it201.l39': '2051',
				'ny.it201.l72': '2100',
				'ny.it201.l77': '49'
			});
		}
	} finally {
		await context.close();
		await fresh.close();
	}
});

test('CA Form 540NR nonresident flow: Schedule CA (540NR), Form 540NR, and PDF export', async ({
	page,
	driver
}) => {
	await start(page);
	expect((await driver.call<Summary>('get_summary')).jurisdictions.map((j) => j.id)).toEqual(['us', 'ca']);

	// Federal baseline facts
	await answer(page, 'us.taxpayer.dob', '1988-03-15');
	await choose(page, 'us.taxpayer.ssn_valid_for_employment', 'Yes');
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.eic.opt_out', 'Yes');

	// California nonresident facts via California interview section
	await page.locator('.interview-sidebar').getByRole('button', { name: 'California', exact: true }).click();
	await expect(question(page, 'ca.residency.status')).toBeVisible();
	await choose(page, 'ca.residency.status', 'Full-year nonresident (Form 540NR)');
	await choose(page, 'ca.health_coverage.full_year', 'Yes');
	await openTopic(page, 'Nonresident & Part-Year Residency Details');
	await answer(page, 'ca.f540nr.domicile_state', 'NV');
	await choose(page, 'ca.f540nr.owned_ca_real_property', 'No');
	await openTopic(page, 'State Tax Credits');
	await choose(page, 'ca.ftb3514.opt_out', 'Yes');

	for (const [id, value] of Object.entries({
		'ca.f540nr.days_in_ca': 120,
		'ca.f540nr.nonresident_full_year_state': 'NV',
		'ca.interest.resident_amount': '0.00',
		'ca.dividends.resident_amount': '0.00',
		'id.taxpayer.name.first': 'Synthetic',
		'id.taxpayer.name.last': 'Commuter',
		'id.taxpayer.ssn': '0'.repeat(9),
		'id.taxpayer.dob': '1988-03-15',
		'id.address.street': '450 Sierra St',
		'id.address.city': 'Reno',
		'id.address.state': 'NV',
		'id.address.zip': '89501',
		'id.w2.0.employer.ein': '00-0000000', // pii-ok: synthetic test fixture
		'id.w2.0.employer.name': 'Sierra Test Corp'
	})) {
		await driver.call('set_fact', { id, value });
	}

	// W-2 with $90,000 federal wages and $60,000 CA-sourced wages / $3,000 CA withholding
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	await expect(page.getByText('Wages, tips, other compensation', { exact: true })).toBeVisible();
	await setW2Box(page, driver, '1', '90000', '90000.00');
	await setW2Box(page, driver, '2', '10500', '10500.00');
	await setW2Box(page, driver, '15', 'CA', 'CA');
	await setW2Box(page, driver, '16', '60000', '60000.00');
	await setW2Box(page, driver, '17', '3000', '3000.00');

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'ca')?.total_tax)
		.toBe('2753.00');
	expect(await blocking(driver)).toEqual([]);
	await expect(page.getByRole('button', { name: 'CA Refund: $247.00 (California 540)', exact: true })).toBeVisible();

	// Verify Form 540NR and Schedule CA (540NR) in FormsView
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'California Form 540NR (Nonresident/Part-Year)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'ca.f540nr.l13': '$90,000.00',
		'ca.f540nr.l32': '$60,000.00',
		'ca.f540nr.l35': '$56,196.00',
		'ca.f540nr.l74': '$2,753.00',
		'ca.f540nr.l81': '$3,000.00',
		'ca.f540nr.l101': '$247.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	await page.getByRole('tab', { name: 'CA Schedule CA (540NR)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'ca.schcanr.l1a.a': '$90,000.00',
		'ca.schcanr.l1a.e': '$60,000.00',
		'ca.schcanr.l4': '$3,804.00',
		'ca.schcanr.l5': '$56,196.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	// Export PDF if cached FTB 540NR / Schedule CA (540NR) blanks exist on disk
	const has540nrCache =
		existsSync(resolve('../research/cache/ftb.f540nr.2025.pdf')) &&
		existsSync(resolve('../research/cache/ftb.schcanr.2025.pdf'));
	if (has540nrCache) {
		const pdf = join(driver.directory, 'ca-540nr-package.pdf');
		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
		await page.getByLabel('Save Package To').fill(pdf);
		await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
		await expect(page.getByText('Official PDF package generated successfully!')).toBeVisible();
		expect((await readFile(pdf)).subarray(0, 5).toString()).toBe('%PDF-');

		const extracted = join(driver.directory, 'ca-540nr-extract.json');
		const t4a = resolve('../target/debug/t4a' + (process.platform === 'win32' ? '.exe' : ''));
		await promisify(execFile)(t4a, ['extract', pdf, '--out', extracted]);
		const printed = JSON.parse(await readFile(extracted, 'utf8')) as {
			per_form_page_counts: Record<string, number>;
			values: Record<string, string>;
		};
		expect(printed.per_form_page_counts.f540nr).toBeGreaterThan(0);
		expect(printed.per_form_page_counts.schcanr).toBeGreaterThan(0);
		expect(printed.per_form_page_counts.f540).toBeUndefined();
		expect(printed.values).toMatchObject({
			'ca.f540nr.l13': '90000',
			'ca.f540nr.l32': '60000',
			'ca.f540nr.l35': '56196',
			'ca.f540nr.l74': '2753',
			'ca.f540nr.l81': '3000',
			'ca.schcanr.l5': '56196'
		});
	}
});

test('Schedule E us.rental.property repeat group, Form 4562, Form 8283, and encrypted save/reopen', async ({
	page,
	driver,
	browser,
	baseURL
}) => {
	await page.goto('/');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(question(page, 'us.taxpayer.dob')).toBeVisible();

	// Federal baseline facts
	await answer(page, 'us.taxpayer.dob', '1985-04-12');
	await choose(page, 'us.taxpayer.ssn_valid_for_employment', 'Yes');
	await openPersonalStep(page, '2. Life Events');
	await choose(page, 'us.taxpayer.marital_status_dec31', 'Unmarried or legally separated');
	await openPersonalStep(page, '4. Filing Status');
	await choose(page, 'us.filing_status', 'Single');
	await openStage(page, 'Deductions & Credits');
	await openTopic(page, 'Earned Income & Family Credits (EIC / Child Tax)');
	await choose(page, 'us.eic.opt_out', 'Yes');

	// Add 2 rental properties via repeat group UI controls inside Rental topic
	await openStage(page, 'Wages & Income');
	await openTopic(page, 'Rental Properties & Royalties (Schedule E)');
	await expect(group(page, 'us.rental.property')).toBeVisible();
	await add(page, 'us.rental.property', 1);
	await answer(page, 'us.rental.property.0.address.street', '100 First Rental Rd');
	await answer(page, 'us.rental.property.0.l3', '18000');
	await answer(page, 'us.rental.property.0.l14', '1500');

	await add(page, 'us.rental.property', 2);
	await answer(page, 'us.rental.property.1.address.street', '200 Second Rental Ave');
	await choose(page, 'us.rental.property.1.active_participation', 'Yes');
	await answer(page, 'us.rental.property.1.l3', '30000');
	await answer(page, 'us.rental.property.1.l14', '2500');
	await driver.call('set_fact', { id: 'us.rental.property.1.property_type', value: 1 });
	await driver.call('set_fact', { id: 'us.rental.property.1.fair_rental_days', value: 365 });
	await driver.call('set_fact', { id: 'us.rental.property.1.personal_use_days', value: 0 });

	// Remove instance 0 and verify survivor renumbering to index 0
	const rentalList = group(page, 'us.rental.property');
	await rentalList.getByRole('tab', { name: '100 First Rental Rd', exact: true }).click();
	await rentalList.getByRole('button', { name: 'Remove Rental property 1', exact: true }).click();
	await expect(rentalList.getByRole('status')).toHaveText('1 of 3 added');
	await expect(page.locator('[id="input-us.rental.property.0.address.street"]')).toHaveValue('200 Second Rental Ave');
	await expect(page.locator('[id="input-us.rental.property.0.l3"]')).toHaveValue('$30,000.00');
	await expect(page.locator('[id="input-us.rental.property.0.l14"]')).toHaveValue('$2,500.00');

	// Schedule E Question B ("If 'Yes,' did you file required Forms 1099?") is conditional on Question A === Yes
	await expect(question(page, 'us.sche.line_a_1099_required')).toBeVisible();
	await expect(question(page, 'us.sche.line_b_1099_filed')).toHaveCount(0);
	await choose(page, 'us.sche.line_a_1099_required', 'No');
	await expect(question(page, 'us.sche.line_b_1099_filed')).toHaveCount(0);
	await choose(page, 'us.sche.line_a_1099_required', 'Yes');
	await expect(question(page, 'us.sche.line_b_1099_filed')).toBeVisible();
	await choose(page, 'us.sche.line_a_1099_required', 'No');
	await expect(question(page, 'us.sche.line_b_1099_filed')).toHaveCount(0);

	// Form 4562 (Schedule E Property A 27.5-yr GDS + prior-year MACRS) and Form 8283 Section A Row 0
	await page
		.locator('summary', { hasText: 'Advanced Form 4562 depreciation & amortization overrides' })
		.click();
	await answer(page, 'us.f4562.sche.0.gds.l19i.basis', '275000');
	await answer(page, 'us.f4562.sche.0.l17.prior_year_macrs', '5000');
	for (const [id, value] of Object.entries({
		'us.f4562.sche.0.gds.l19i.placed_in_service_month': 8,
		'us.scha.taxes.income': '15000.00',
		'us.scha.taxes.real_estate': '8000.00',
		'us.f8283.a.l1.0.donee': 'Harbor Community Thrift',
		'us.f8283.a.l1.0.is_vehicle': false,
		'us.f8283.a.l1.0.description': 'Living room furniture set',
		'us.f8283.a.l1.0.date_contributed': { date: '2025-05-14' },
		'us.f8283.a.l1.0.date_acquired': '2021-06',
		'us.f8283.a.l1.0.acquisition_manner': 'purchase',
		'us.f8283.a.l1.0.basis': '2000.00',
		'us.f8283.a.l1.0.fmv': '1600.00',
		'us.f8283.a.l1.0.fmv_method': 'thrift_shop_value',
		'us.f8283.a.l1.0.category': 'ordinary_first',
		'us.f8283.a.l1.0.is_clothing_or_household': true,
		'us.f8283.a.l1.0.is_good_used_condition': true,
		'us.f8283.a.l1.0.acknowledgment': true
	})) {
		await driver.call('set_fact', { id, value });
	}
	expect(await blocking(driver)).toEqual([]);

	// Verify Schedule E, Form 4562, and Form 8283 tabs in FormsView
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();

	await page.getByRole('tab', { name: 'Schedule E (Rental Real Estate)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'us.sche.l23a': '$30,000.00',
		'us.sche.l23d': '$8,751.00',
		'us.sche.l26': '$18,749.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	await page.getByRole('tab', { name: 'Form 4562 (Depreciation & Amortization)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'us.f4562.l17': '$5,000.00',
		'us.f4562.l19i.g': '$3,751.00',
		'us.f4562.l22': '$8,751.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	await page.getByRole('tab', { name: 'Form 8283 (Noncash Contributions)', exact: true }).click();
	for (const [id, amount] of Object.entries({
		'us.f8283.a.l1.0.col_g': '$2,000.00',
		'us.f8283.a.l1.0.col_h': '$1,600.00',
		'us.f8283.a.l1_total_claimed': '$1,600.00'
	})) {
		await expect(formRow(page, id)).toContainText(amount);
	}

	// Verify encrypted save/reopen preserves rental group instance and answers
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	await page.getByLabel('Lock this file with a passphrase', { exact: true }).check();
	await page.getByLabel('Passphrase', { exact: true }).fill('synthetic-rental-passphrase');
	await page.getByLabel('Confirm passphrase', { exact: true }).fill('synthetic-rental-passphrase');
	await page.getByRole('button', { name: 'Choose file and save' }).click();
	await expect(page.getByRole('dialog')).toHaveCount(0);
	expect((await readFile(driver.savePath)).includes(Buffer.from('200 Second Rental Ave'))).toBe(false);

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
		await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('synthetic-rental-passphrase');
		await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
		await expect(unlockDialog).toHaveCount(0);

		await expect(reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true })).toHaveAttribute('aria-current', 'page');
		await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Guided Interview', exact: true }).click();
		await openStage(reopened, 'Wages & Income');
		await openTopic(reopened, 'Rental Properties & Royalties (Schedule E)');
		await expect(group(reopened, 'us.rental.property').getByRole('status')).toHaveText('1 of 3 added');
		await expect(reopened.locator('[id="input-us.rental.property.0.address.street"]')).toHaveValue(
			'200 Second Rental Ave'
		);
		await expect(reopened.locator('[id="input-us.rental.property.0.l3"]')).toHaveValue('$30,000.00');
		await expect(reopened.locator('[id="input-us.rental.property.0.l14"]')).toHaveValue('$2,500.00');

		await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
		await reopened.getByRole('tab', { name: 'Schedule E (Rental Real Estate)', exact: true }).click();
		await expect(formRow(reopened, 'us.sche.l26')).toContainText('$18,749.00');
	} finally {
		await context.close();
		await fresh.close();
	}
});
