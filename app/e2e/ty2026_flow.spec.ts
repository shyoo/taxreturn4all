import { join } from 'node:path';
import type { Explanation, Summary } from '../src/lib/engine/types.js';
import { Driver, expect, test } from './driver.js';
import type { Page } from '@playwright/test';

async function start2026(page: Page) {
	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	await expect(
		page.getByText('Additional TY2026 state modules will be added as final state forms release.')
	).toBeVisible();
	const caCheckbox = page.getByLabel('California Form 540 (Full-year resident)');
	await expect(caCheckbox).toBeChecked();
	await expect(page.getByLabel('New York Form IT-201 (Full-year resident)')).toBeVisible();
	await expect(page.getByLabel(/Georgia Form 500/)).toBeVisible();
	await expect(page.getByLabel(/Illinois Form IL-1040/)).toBeVisible();
	await expect(page.getByLabel('Washington (No state income tax)')).toBeVisible();
	await caCheckbox.uncheck();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();
	await expect(page.locator('.brand-year')).toContainText('TY2026 · Federal');
	await expect(page.getByText('Demo data · not a tax return')).toHaveCount(0);
}

test('2026 Federal return computes TY2026 $60k Single W-2 and refuses unfinished PDF export', async ({
	page,
	driver
}) => {
	await start2026(page);

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1988-05-14' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true
	})) {
		await driver.call('set_fact', { id, value });
	}

	// Enter $60,000 W-2 box 1 through the Tax Documents UI.
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const box1 = page.locator('.box-1 input');
	await box1.focus();
	await box1.fill('60000');
	await box1.blur();

	// Single 2026: $60,000 - $16,100 std ded = $43,900 taxable; 10%($12,400)+12%($31,500) = $5,020.00.
	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.total_tax)
		.toBe('5020.00');

	// Forms View displays the TY2026 standard deduction, taxable income, and regular tax.
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	for (const [lineId, formatted] of [
		['us.f1040.l12e', '$16,100.00'],
		['us.f1040.l15', '$43,900.00'],
		['us.f1040.l16', '$5,020.00']
	]) {
		const row = page.getByRole('row').filter({ has: page.getByText(lineId, { exact: true }) });
		await expect(row).toContainText(formatted);
	}

	// Paper PDF export must stay blocked until final 2026 IRS blank forms publish (both UI gate & backend refusal).
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	await expect(page.locator('.ty2026-draft-gate')).toBeVisible();
	await expect(page.getByRole('button', { name: 'PDF Export Locked (TY2026 Preview)', exact: true })).toBeDisabled();
	let exportRefusal = '';
	try {
		await driver.call('export_pdf', { path: join(driver.directory, 'blocked-2026.pdf') });
	} catch (err) {
		exportRefusal = String(err);
	}
	expect(exportRefusal).toContain('Official fillable IRS PDFs for tax year 2026 have not been published yet');
});

test('encrypted 2025 .t4a prior-year carryover imports cleanly into a 2026 return', async ({
	page,
	driver
}) => {
	const priorPath = join(driver.directory, 'prior-2025.t4a');
	const passphrase = 'synthetic-2026-carryover-pw';

	const priorDriver = new Driver(driver.directory);
	try {
		await priorDriver.call('new_return', { tax_year: 2025, states: [] });
		for (const [id, value] of Object.entries({
			'us.filing_status': 'single',
			'us.taxpayer.marital_status_dec31': 'never_married',
			'us.taxpayer.dob': { date: '1985-05-05' },
			'us.taxpayer.ssn_valid_for_employment': true,
			'us.eic.opt_out': true,
			'us.w2.0.box1': '100000',
			'us.1099-b.0.box1d': '8000',
			'us.1099-b.0.box1e': '20000',
			'us.1099-b.0.box2': 'long',
			'us.1099-b.0.box12': true,
			'us.1099-b.0.records_complete': true,
			'us.1099-b.0.wash_sale_reviewed': true
		})) {
			await priorDriver.call('set_fact', { id, value });
		}
		await priorDriver.call('save_return', { path: priorPath, passphrase });
	} finally {
		await priorDriver.close();
	}

	await start2026(page);
	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1985-05-05' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.w2.0.box1': '50000'
	})) {
		await driver.call('set_fact', { id, value });
	}

	const beforeTotalTax = Number(
		(await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')
			?.total_tax ?? '0'
	);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
	const priorRegion = page.getByRole('region', {
		name: 'Import Prior-Year Carryovers (.t4a / .pdf)'
	});
	await priorRegion
		.getByLabel('Prior-Year .t4a or .pdf File Path', { exact: true })
		.fill(priorPath);
	await priorRegion.getByRole('button', { name: 'Import Prior Return', exact: true }).click();

	const unlockDialog = page.getByRole('dialog', { name: 'Unlock prior-year return' });
	await expect(unlockDialog).toBeVisible();
	await unlockDialog.getByLabel('Passphrase', { exact: true }).fill(passphrase);
	await unlockDialog.getByRole('button', { name: 'Unlock and import', exact: true }).click();
	await expect(unlockDialog).toHaveCount(0);

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('47000.00');

	const afterTotalTax = Number(
		(await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')
			?.total_tax ?? '0'
	);
	expect(afterTotalTax).toBeLessThan(beforeTotalTax);

	const schdL14 = await driver.call<Explanation>('explain', { id: 'us.schd.l14' });
	expect(schdL14.value).toBe('-9000.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const row = page
		.getByRole('row')
		.filter({ has: page.getByText('us.f1040.l7a', { exact: true }) });
	await expect(row).toContainText('-$3,000.00');
});

test('2026 US + CA + NY return computes federal and both pilot state summaries', async ({
	page,
	driver
}) => {
	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	await expect(page.getByLabel('California Form 540 (Full-year resident)')).toBeChecked();
	await page.getByLabel('New York Form IT-201 (Full-year resident)').check();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();
	await expect(page.locator('.brand-year')).toContainText('TY2026 · US, CA & NY');

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1990-06-15' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'ca.residency': 'full_year_resident',
		'ca.health_coverage.full_year': true,
		'ny.residency': 'full_year_resident',
		'ny.deduction_choice': 'standard',
		'ny.sales_use_tax': '0',
		'ny.nyc.full_year_resident': false,
		'ny.yonkers.full_year_resident': false
	})) {
		await driver.call('set_fact', { id, value });
	}

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const box1 = page.locator('.box-1 input');
	await box1.focus();
	await box1.fill('62000');
	await box1.blur();

	await expect
		.poll(async () => {
			const s = await driver.call<Summary>('get_summary');
			return {
				us: s.jurisdictions.find((j) => j.id === 'us')?.total_tax,
				ca: s.jurisdictions.find((j) => j.id === 'ca')?.total_tax,
				ny: s.jurisdictions.find((j) => j.id === 'ny')?.total_tax
			};
		})
		.toEqual({ us: '5260.00', ca: '1693.00', ny: '2751.00' });

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'California Form 540 (Resident Return)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ca.f540.l64', { exact: true }) })
	).toContainText('$1,693.00');

	await page.getByRole('tab', { name: 'New York Form IT-201 (Resident Return)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ny.it201.l61', { exact: true }) })
	).toContainText('$2,751.00');
});

test('2026 Federal Phase 7 Form 2555 and USD FBAR screening compute cleanly and explain citations', async ({
	page,
	driver
}) => {
	await start2026(page);
	await driver.call('add_group_instance', { group: 'us.foreign_account' });

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1986-08-20' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.w2.0.box1': '160000',
		'us.f2555.qualifies_test': true,
		'us.f2555.qualifying_days': 365,
		'us.f2555.l19': '160000',
		'us.f2555.claiming_housing': true,
		'us.f2555.l28': '30000',
		'us.f2555.l34': '160000',
		'us.foreign.has_accounts': true,
		'us.foreign.taxpayer.is_us_person': true,
		'us.f8938.has_other_assets': false,
		'us.f8938.lives_abroad': false,
		'us.foreign_account.0.owner': 'taxpayer',
		'us.foreign_account.0.interest': 'financial_interest',
		'us.foreign_account.0.account_type': 'bank',
		'us.foreign_account.0.country': 'United Kingdom',
		'us.foreign_account.0.country_code': 'GB',
		'us.foreign_account.0.currency': 'USD',
		'us.foreign_account.0.max_value': '15000'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.total_tax)
		.toBe('543.00');

	const fbarReq = await driver.call<Explanation>('explain', { id: 'us.fbar.taxpayer.required' });
	expect(fbarReq.value).toBe('true');
	const schb7a = await driver.call<Explanation>('explain', { id: 'us.schb.l7a.fbar' });
	expect(schb7a.value).toBe('true');
	const schb7b = await driver.call<Explanation>('explain', { id: 'us.schb.l7b' });
	expect(schb7b.value).toBe('United Kingdom');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'Form 2555 (Foreign Earned Income)', exact: true }).click();
	const feieRow = page.getByRole('row').filter({ has: page.getByText('us.f2555.l45', { exact: true }) });
	await expect(feieRow).toContainText('$141,636.00');
	await feieRow.getByRole('button').click();
	await expect(page.getByText(/f2555/i).first()).toBeVisible();
});

test('2026 CA Phase 3 (540NR) and NY Phase 3 (IT-203, Y-203, MCTMT) switch summaries and form tabs', async ({
	page,
	driver
}) => {
	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	await expect(page.getByLabel('California Form 540 (Full-year resident)')).toBeChecked();
	await page.getByLabel('New York Form IT-201 (Full-year resident)').check();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1989-04-12' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.w2.0.box1': '100000',
		'us.w2.0.box15': 'NY',
		'us.w2.0.box16': '60000',
		'us.w2.0.box17': '3000',
		'ca.residency': 'part_year_resident',
		'ca.health_coverage.full_year': true,
		'ca.f540nr.days_in_ca': 150,
		'ca.schcanr.l1a.ca_source': '40000',
		'ny.residency': 'nonresident',
		'ny.it203b.required': true,
		'ny.it203b.sch_a.1.l1a': 365,
		'ny.it203b.sch_a.1.l1b': 104,
		'ny.it203b.sch_a.1.l1c': 10,
		'ny.it203b.sch_a.1.l1e': 11,
		'ny.it203b.sch_a.1.l1i': 96,
		'ny.it203b.sch_a.1.l1o': '100000',
		'ny.y203.wages': '15000',
		'ny.it203.l52b_override': '200000'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => {
			const s = await driver.call<Summary>('get_summary');
			return {
				caAgi: s.jurisdictions.find((j) => j.id === 'ca')?.agi,
				nyAgi: s.jurisdictions.find((j) => j.id === 'ny')?.agi
			};
		})
		.toEqual({ caAgi: '40000.00', nyAgi: '60000.00' });

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'California Form 540NR (Nonresident/Part-Year)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ca.f540nr.l32', { exact: true }) })
	).toContainText('$40,000.00');

	await page.getByRole('tab', { name: 'New York Form IT-203 (Nonresident/Part-Year)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ny.it203.l52f', { exact: true }) })
	).toContainText('$1,200.00');
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ny.it203.l53', { exact: true }) })
	).toContainText('$65.00');

	await page.getByRole('tab', { name: 'NY Form Y-203 (Yonkers Nonresident)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('ny.y203.l6', { exact: true }) })
	).toContainText('$65.00');
});

test('2026 Multi-state Tier-2 (IL + KY) guided interview topics, Form 740/Schedule ITC, and Why? drawer', async ({
	page,
	driver
}) => {
	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	const caCheckbox = page.getByLabel('California Form 540 (Full-year resident)');
	await expect(caCheckbox).toBeChecked();
	await caCheckbox.uncheck();
	await page.getByLabel(/Illinois Form IL-1040/).check();
	await page.getByLabel(/Kentucky Form 740/).check();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1989-04-12' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.w2.0.box1': '60000',
		'us.w2.0.box15': 'KY',
		'us.w2.0.box16': '60000',
		'us.w2.0.box17': '2000',
		'us.w2.1.box1': '40000',
		'us.w2.1.box15': 'NY',
		'us.w2.1.box16': '40000',
		'us.w2.1.box17': '3000',
		'ky.residency': 'full_year_resident',
		'ky.other_state_credit_claimed': true,
		'ky.ostc.other_state': 'NY',
		'ky.ostc.qualifying_income': '40000',
		'ky.ostc.tax_paid': '3000',
		'il.residency': 'nonresident'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => {
			const s = await driver.call<Summary>('get_summary');
			return {
				ilTax: s.jurisdictions.find((j) => j.id === 'il')?.total_tax,
				kyTax: s.jurisdictions.find((j) => j.id === 'ky')?.total_tax
			};
		})
		.toEqual({ ilTax: '0.00', kyTax: '1982.00' });

	// Guided Interview surfaces Tier-1 core state questions and Tier-2 state topic cards for non-CA/NY states.
	const stateNav = page.getByRole('navigation', { name: 'State Interview Sections' });
	await stateNav.getByRole('button', { name: /Kentucky/i }).click();
	await expect(page.getByText('Kentucky residency status')).toBeVisible();
	const creditsCard = page
		.getByRole('listitem')
		.filter({ has: page.getByRole('heading', { name: 'State Tax Credits', exact: true }) });
	await expect(creditsCard).toBeVisible();
	await creditsCard.getByRole('button', { name: /Review/i }).click();
	await expect(page.getByText(/two-letter.*state|other state/i).first()).toBeVisible();

	await stateNav.getByRole('button', { name: /Illinois/i }).click();
	await expect(page.getByText('Illinois residency status')).toBeVisible();
	await expect(
		page.getByRole('listitem').filter({
			has: page.getByRole('heading', {
				name: 'Nonresident & Part-Year Residency Details',
				exact: true
			})
		})
	).toBeVisible();

	// Forms View surfaces formatted Tier-2 tab labels and legal citations via Why?.
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'IL Schedule NR (Nonresident/Part-Year)', exact: true }).click();
	await expect(page.getByRole('tab', { name: 'IL Schedule NR (Nonresident/Part-Year)', exact: true })).toHaveAttribute('aria-selected', 'true');

	await page.getByRole('tab', { name: 'KY Schedule ITC Worksheet A (OSTC)', exact: true }).click();
	const showInternalBtn = page.getByRole('button', { name: /Show internal worksheets/i });
	if (await showInternalBtn.isVisible().catch(() => false)) {
		await showInternalBtn.click();
	}
	const wsSavingsRow = page
		.getByRole('row')
		.filter({ has: page.getByText('ky.ostc.ws.l10', { exact: true }) });
	await expect(wsSavingsRow).toContainText('$1,400.00');
	await wsSavingsRow.getByRole('button', { name: /Why/i }).click();
	await expect(page.getByText(/ky-dor\.f740-instructions\.2025/i).first()).toBeVisible();
});

test('2026 Wave E+F Multi-state Tier-2 (IA + VT) guided interview, IA 130 / IN-113 Forms View, and Why? drawer', async ({
	page,
	driver
}) => {
	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	const caCheckbox = page.getByLabel('California Form 540 (Full-year resident)');
	await expect(caCheckbox).toBeChecked();
	await caCheckbox.uncheck();
	await page.getByLabel(/Iowa Form IA 1040/).check();
	await page.getByLabel(/Vermont Form IN-111/).check();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1988-06-15' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.w2.0.box1': '60000',
		'us.w2.0.box15': 'IA',
		'us.w2.0.box16': '60000',
		'us.w2.0.box17': '1800',
		'us.w2.1.box1': '40000',
		'us.w2.1.box15': 'VT',
		'us.w2.1.box16': '40000',
		'us.w2.1.box17': '1500',
		'ia.residency': 'full_year_resident',
		'ia.local_tax_applicable': false,
		'ia.other_state_credit_claimed': true,
		'ia.ostc.other_state': 'VT',
		'ia.ostc.qualifying_income': '40000',
		'ia.ostc.tax_paid': '2500',
		'vt.residency': 'nonresident',
		'vt.other_state_credit_claimed': false
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => {
			const s = await driver.call<Summary>('get_summary');
			return {
				iaTax: s.jurisdictions.find((j) => j.id === 'ia')?.total_tax,
				vtTax: s.jurisdictions.find((j) => j.id === 'vt')?.total_tax
			};
		})
		.toEqual({ iaTax: '1889.00', vtTax: '1630.00' });

	const stateNav = page.getByRole('navigation', { name: 'State Interview Sections' });
	await stateNav.getByRole('button', { name: /Iowa/i }).click();
	await expect(page.getByText('Iowa residency status')).toBeVisible();
	await expect(
		page.getByRole('listitem').filter({
			has: page.getByRole('heading', { name: 'State Tax Credits', exact: true })
		})
	).toBeVisible();

	await stateNav.getByRole('button', { name: /Vermont/i }).click();
	await expect(page.getByText('Vermont residency status')).toBeVisible();
	await expect(
		page.getByRole('listitem').filter({
			has: page.getByRole('heading', {
				name: 'Nonresident & Part-Year Residency Details',
				exact: true
			})
		})
	).toBeVisible();

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'IA Schedule IA 130 (Out-of-State Credit)', exact: true }).click();
	const iaCreditRow = page
		.getByRole('row')
		.filter({ has: page.getByText('ia.ia130.l23', { exact: true }) });
	await expect(iaCreditRow).toContainText('$1,259.00');
	await iaCreditRow.getByRole('button', { name: /Why/i }).click();
	await expect(page.getByText(/ia-dor\.ia130\.2025/i).first()).toBeVisible();

	await page.getByRole('tab', { name: 'VT Schedule IN-113 (Income Adjustment)', exact: true }).click();
	const vtIncomeRow = page
		.getByRole('row')
		.filter({ has: page.getByText('vt.in113.l28', { exact: true }) });
	await expect(vtIncomeRow).toContainText('$40,000.00');
	await vtIncomeRow.getByRole('button', { name: /Why/i }).click();
	await expect(page.getByText(/vt-tax\.in113\.2025/i).first()).toBeVisible();
});

test('2026 Federal Schedule K-1 (Form 1065) computes pass-through income, Schedule E flow, and Why? drawer', async ({
	page,
	driver
}) => {
	await start2026(page);
	await driver.call('add_group_instance', { group: 'us.k1' });

	for (const [id, value] of Object.entries({
		'us.filing_status': 'mfj',
		'us.taxpayer.marital_status_dec31': 'married',
		'us.taxpayer.dob': { date: '1984-03-15' },
		'us.spouse.dob': { date: '1985-07-22' },
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.spouse.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.k1.0.entity_type': '1065',
		'us.k1.0.entity_name': 'Oak Ridge Partners LP',
		'us.k1.0.owner': 'taxpayer',
		'us.k1.0.materially_participated': true,
		'us.k1.0.basis_at_risk_confirmed': true,
		'us.k1.0.ordinary_income': '80000',
		'us.k1.0.guaranteed_payments': '20000',
		'us.k1.0.se_earnings': '100000',
		'us.k1.0.qbi_income': '80000',
		'us.k1.0.interest': '1000'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('93935.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'Schedule E (Rental Real Estate)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.sche.l32', { exact: true }) })
	).toContainText('$100,000.00');
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.sche.l41', { exact: true }) })
	).toContainText('$100,000.00');

	await page.getByRole('tab', { name: 'Schedule K-1 (1065 / 1120-S / 1041)', exact: true }).click();
	const k1Part2Row = page
		.getByRole('row')
		.filter({ has: page.getByText('us.k1.part2.nonpassive_income', { exact: true }) });
	await expect(k1Part2Row).toContainText('$100,000.00');
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.k1.se_earnings.taxpayer', { exact: true }) })
	).toContainText('$100,000.00');
	await k1Part2Row.getByRole('button', { name: /Why/i }).click();
	await expect(page.getByText(/irs\.dft\.i1065sk1\.2026/i).first()).toBeVisible();
});

test('2026 Federal Form 8962 / 1095-A computes net PTC and uncapped >400% FPL repayment in Forms View', async ({
	page,
	driver
}) => {
	await start2026(page);

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1990-05-10' },
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true,
		'us.w2.0.box1': '39125',
		'us.1095a.0.annual.a': '6600',
		'us.1095a.0.annual.b': '7200',
		'us.1095a.0.annual.c': '3000'
	})) {
		await driver.call('set_fact', { id, value });
	}

	await expect
		.poll(async () => (await driver.call<Explanation>('explain', { id: 'us.f8962.l26' })).value)
		.toBe('898.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await page.getByRole('tab', { name: 'Form 8962 (Premium Tax Credit)', exact: true }).click();
	const netPtcRow = page
		.getByRole('row')
		.filter({ has: page.getByText('us.f8962.l26', { exact: true }) });
	await expect(netPtcRow).toContainText('$898.00');
	await netPtcRow.getByRole('button', { name: /Why/i }).click();
	await expect(page.getByText(/IRS Rev\. Proc\. 25-25 \(2025\)/i).first()).toBeVisible();

	// Exceeding 400% FPL cliff ($62,601+ for family size 1) flips to uncapped excess APTC repayment on Line 27.
	await driver.call('set_fact', { id: 'us.w2.0.box1', value: '75000' });
	await expect
		.poll(async () => (await driver.call<Explanation>('explain', { id: 'us.f8962.l27' })).value)
		.toBe('3000.00');
	await page.getByRole('tab', { name: 'Schedule 2', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.sch2.l1a', { exact: true }) })
	).toContainText('$3,000.00');
	await page.getByRole('tab', { name: 'Form 8962 (Premium Tax Credit)', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.f8962.l27', { exact: true }) })
	).toContainText('$3,000.00');
});
