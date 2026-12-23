import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import { Driver, expect, start, test } from './driver.js';

test('ExportView computes Form 1040-X diff against encrypted original .t4a and exports official PDF', async ({
	page,
	driver
}) => {
	const origPath = join(driver.directory, 'original-2025.t4a');
	const outPdfPath = join(driver.directory, 'amended-1040x.pdf');
	const passphrase = 'amend-e2e-pw';

	// Build & save an original TY2025 single return ($75k W-2 wages, $8k withheld).
	const origDriver = new Driver(driver.directory);
	try {
		await origDriver.call('new_return', { tax_year: 2025, states: [] });
		for (const [id, value] of Object.entries({
			'us.filing_status': 'single',
			'us.taxpayer.marital_status_dec31': 'never_married',
			'us.taxpayer.dob': { date: '1985-06-15' },
			'us.eic.opt_out': true,
			'id.taxpayer.name.first': 'Jordan',
			'id.taxpayer.name.last': 'Taylor',
			'id.taxpayer.ssn': '900-00-0001' // pii-ok: synthetic test SSN
		})) {
			await origDriver.call('set_fact', { id, value });
		}
		await origDriver.call('add_document', {
			kind: 'w2',
			owner: 'taxpayer',
			data: { '1': '75000.00', '2': '8000.00' }
		});
		await origDriver.call('save_return', { path: origPath, passphrase });
	} finally {
		await origDriver.close();
	}

	// Open the amended TY2025 return in the main UI session with an added $7,000 Traditional IRA contribution.
	await start(page);
	await driver.call('open_return', { path: origPath, passphrase });
	await driver.call('set_fact', { id: 'us.ira_contributions.taxpayer', value: '7000.00' });

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
	const amendRegion = page.getByRole('region', { name: 'Amend Return (Form 1040-X)' });
	await expect(amendRegion).toBeVisible();
	const amendDetails = amendRegion.locator('details.amend-details');
	if ((await amendDetails.getAttribute('open')) === null) {
		await amendDetails.locator('summary').click();
	}

	await amendRegion.getByLabel('Original Return File (.t4a Path)', { exact: true }).fill(origPath);
	await amendRegion
		.getByLabel('Original Return Passphrase (if encrypted)', { exact: true })
		.fill(passphrase);
	await amendRegion
		.getByLabel('Part II — Explanation of Changes', { exact: true })
		.fill('Added $7,000 Traditional IRA deduction omitted from original filing.');
	await amendRegion.getByLabel('Save Form 1040-X PDF To', { exact: true }).fill(outPdfPath);

	await amendRegion.getByRole('button', { name: 'Compute Form 1040-X Diff', exact: true }).click();

	await expect(amendRegion.locator('.amend-summary-strip')).toContainText('Line 22 (Refund): $1540.00');
	await expect(amendRegion.locator('.amend-table')).toContainText('Adjusted gross income');
	await expect(amendRegion.locator('.amend-table')).toContainText('75000.00');
	await expect(amendRegion.locator('.amend-table')).toContainText('-7000.00');
	await expect(amendRegion.locator('.amend-table')).toContainText('68000.00');

	await amendRegion.getByRole('button', { name: 'Export Form 1040-X PDF', exact: true }).click();
	await expect(amendRegion.getByRole('status')).toContainText('Form 1040-X PDF exported successfully!');

	const pdfBytes = await readFile(outPdfPath);
	expect(pdfBytes.subarray(0, 5).toString('latin1')).toBe('%PDF-');
});
