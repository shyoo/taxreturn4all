import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Diagnostic, Explanation, Summary } from '../src/lib/engine/types.js';
import { Driver, expect, start, test } from './driver.js';

test('1099-B CSV import surfaces missing basis and wash-sale warnings without inventing $0 basis', async ({
	page,
	driver
}) => {
	await start(page);
	await driver.call('set_fact', { id: 'us.filing_status', value: 'single' });

	const csvPath = join(driver.directory, 'brokerage-1099b.csv');
	await writeFile(
		csvPath,
		[
			'Description,Date Acquired,Date Sold,Proceeds,Cost Basis,Term,Covered',
			'SYNTHETIC TECH ETF,2025-02-10,2025-08-20,$8000.00,$5000.00,Short,Yes',
			'SYNTHETIC MISSING BASIS CORP,2024-03-01,2025-09-15,$2500.00,,Long,No'
		].join('\n'),
		'utf8'
	);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
	const csvRegion = page.getByRole('region', { name: 'Import Brokerage 1099-B CSV' });
	await csvRegion.getByLabel('1099-B CSV File Path', { exact: true }).fill(csvPath);
	await csvRegion.getByRole('button', { name: 'Import 1099-B CSV', exact: true }).click();

	await expect(csvRegion.getByRole('status')).toContainText('Imported lots');
	await expect(csvRegion.getByRole('status')).toContainText('2');
	await expect(csvRegion.getByText('missing_basis', { exact: true })).toBeVisible();
	await expect(csvRegion.getByText('wash_sale_review_required', { exact: true })).toHaveCount(2);

	// Both lots require review/complete records in live engine diagnostics; missing basis is never $0.
	const unreviewedDiags = await driver.call<Diagnostic[]>('get_diagnostics');
	expect(
		unreviewedDiags.some((d) => d.severity === 'unsupported' && d.ids.includes('us.1099-b.0'))
	).toBe(true);
	expect(
		unreviewedDiags.some((d) => d.severity === 'unsupported' && d.ids.includes('us.1099-b.1'))
	).toBe(true);
	await expect(driver.call('explain', { id: 'us.1099-b.1.box1e' })).rejects.toThrow();

	// Confirm wash-sale review and re-import: complete lot updates AGI/Form 1040 Line 7 ($3,000.00),
	// while missing-basis lot remains excluded without inventing $0 basis.
	const washSaleCheckbox = csvRegion.getByRole('checkbox', {
		name: 'Cross-account / spouse / IRA wash-sale review completed',
		exact: true
	});
	await expect(washSaleCheckbox).toHaveClass(/t4a-checkbox/);
	await expect(washSaleCheckbox).toHaveClass(/is-verified/);
	await washSaleCheckbox.check();
	await expect
		.poll(async () => washSaleCheckbox.evaluate((el) => getComputedStyle(el).backgroundColor))
		.toBe('rgb(4, 120, 87)');
	await csvRegion.getByRole('button', { name: 'Import 1099-B CSV', exact: true }).click();

	await expect(csvRegion.getByText('missing_basis', { exact: true })).toBeVisible();
	await expect(csvRegion.getByText('wash_sale_review_required', { exact: true })).toHaveCount(0);

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('3000.00');

	const reviewedDiags = await driver.call<Diagnostic[]>('get_diagnostics');
	expect(
		reviewedDiags.some((d) => d.severity === 'unsupported' && d.ids.includes('us.1099-b.0'))
	).toBe(false);
	expect(
		reviewedDiags.some((d) => d.severity === 'unsupported' && d.ids.includes('us.1099-b.1'))
	).toBe(true);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const row = page
		.getByRole('row')
		.filter({ has: page.getByText('us.f1040.l7a', { exact: true }) });
	await expect(row).toContainText('$3,000.00');
});

test('encrypted prior-year .t4a import applies capital loss carryover to RefundMeter and Form 1040 Line 7', async ({
	page,
	driver
}) => {
	const priorPath = join(driver.directory, 'prior-2025.t4a');
	const passphrase = 'synthetic-prior-carryover-pw';

	// Build an encrypted prior return with a $12,000 long-term capital loss on $100,000 wages
	// (-$3,000 allowed, $9,000 long-term carryover).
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

	// Start a fresh federal-only return with $50,000 W-2 wages.
	await page.goto('/');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(page.getByText('Demo data · not a tax return')).toHaveCount(0);

	await driver.call('set_fact', { id: 'us.filing_status', value: 'single' });
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const wages = page.locator('.box-1 input');
	await wages.focus();
	await wages.fill('50000');
	await wages.blur();
	await expect(page.getByRole('button', { name: /Federal Owed: .*\(Form 1040\)/ })).toBeVisible();
	const beforeTotalTax = Number(
		(await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')
			?.total_tax ?? '0'
	);

	await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
	const priorRegion = page.getByRole('region', {
		name: 'Import Prior-Year Carryovers (.t4a / .pdf)'
	});
	await expect(priorRegion.getByLabel(/passphrase/i)).toHaveCount(0);
	await priorRegion
		.getByLabel('Prior-Year .t4a or .pdf File Path', { exact: true })
		.fill(priorPath);
	await priorRegion.getByRole('button', { name: 'Import Prior Return', exact: true }).click();

	const unlockDialog = page.getByRole('dialog', { name: 'Unlock prior-year return' });
	await expect(unlockDialog).toBeVisible();
	await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('wrong-pw');
	await unlockDialog.getByRole('button', { name: 'Unlock and import', exact: true }).click();
	await expect(unlockDialog.getByRole('alert')).toBeVisible();

	await unlockDialog.getByLabel('Passphrase', { exact: true }).fill(passphrase);
	await unlockDialog.getByRole('button', { name: 'Unlock and import', exact: true }).click();
	await expect(unlockDialog).toHaveCount(0);

	const status = priorRegion.getByRole('status');
	await expect(status).toContainText('2025');
	await expect(status).toContainText('$0.00 / $9,000.00');

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('47000.00');

	const afterSummary = (await driver.call<Summary>('get_summary')).jurisdictions.find(
		(j) => j.id === 'us'
	);
	const afterTotalTax = Number(afterSummary?.total_tax ?? '0');
	expect(afterTotalTax).toBeLessThan(beforeTotalTax);
	await expect(
		page.getByRole('button', {
			name: new RegExp(`Federal Owed: \\$${afterTotalTax.toLocaleString('en-US', { minimumFractionDigits: 2 })} \\(Form 1040\\)`)
		})
	).toBeVisible();

	const schdL14 = await driver.call<Explanation>('explain', { id: 'us.schd.l14' });
	expect(schdL14.value).toBe('-9000.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	const row = page
		.getByRole('row')
		.filter({ has: page.getByText('us.f1040.l7a', { exact: true }) });
	await expect(row).toContainText('-$3,000.00');
});
