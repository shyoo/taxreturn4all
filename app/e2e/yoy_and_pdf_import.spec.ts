import { writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Summary } from '../src/lib/engine/types.js';
import { Driver, expect, start, test } from './driver.js';

function buildSyntheticW2PdfBytes(): Buffer {
	const streamBody = [
		'BT /F1 10 Tf',
		'1 0 0 1 50 750 Tm (Form W-2 Wage and Tax Statement) Tj',
		'1 0 0 1 50 720 Tm (d Employee social security number) Tj',
		'1 0 0 1 50 705 Tm (900-00-0000) Tj', // pii-ok: synthetic test SSN
		'1 0 0 1 50 675 Tm (1 Wages, tips, other compensation) Tj',
		'1 0 0 1 250 675 Tm (82,000.00) Tj',
		'1 0 0 1 50 650 Tm (2 Federal income tax withheld) Tj',
		'1 0 0 1 250 650 Tm (11,500.00) Tj',
		'ET'
	].join('\n');

	const objs = [
		'1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n',
		'2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n',
		'3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n',
		'4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n',
		`5 0 obj\n<< /Length ${Buffer.byteLength(streamBody, 'latin1')} >>\nstream\n${streamBody}\nendstream\nendobj\n`
	];

	const chunks: Buffer[] = [Buffer.from('%PDF-1.4\n', 'latin1')];
	let offset = chunks[0].length;
	const offsets: number[] = [];
	for (const obj of objs) {
		offsets.push(offset);
		const buf = Buffer.from(obj, 'latin1');
		chunks.push(buf);
		offset += buf.length;
	}
	const xrefOffset = offset;
	let xref = `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
	for (const off of offsets) {
		xref += `${String(off).padStart(10, '0')} 00000 n \n`;
	}
	xref += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xrefOffset}\n%%EOF\n`;
	chunks.push(Buffer.from(xref, 'latin1'));
	return Buffer.concat(chunks);
}

test('local W-2 PDF scan requires preview confirmation, strips SSNs, and applies edited boxes', async ({
	page,
	driver
}) => {
	await start(page);
	await driver.call('set_fact', { id: 'us.filing_status', value: 'single' });

	const pdfPath = join(driver.directory, 'w2-synthetic.pdf');
	await writeFile(pdfPath, buildSyntheticW2PdfBytes());

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
	const pdfRegion = page.getByRole('region', { name: 'Import W-2 / 1099 PDF (Local Text)' });
	await pdfRegion.getByLabel('W-2 / 1099 PDF File Path', { exact: true }).fill(pdfPath);
	await pdfRegion.getByRole('button', { name: 'Scan PDF', exact: true }).click();

	await expect(pdfRegion.getByText('W2', { exact: true })).toBeVisible();
	await expect(pdfRegion.getByText('Page 1', { exact: true })).toBeVisible();
	await expect(pdfRegion.getByText('pii_column_stripped', { exact: true })).toBeVisible();
	await expect(pdfRegion.locator('.pdf-candidate-card')).not.toContainText('900-00-0000'); // pii-ok: negative assertion against synthetic test SSN

	// Preview must not mutate session AGI prior to explicit user confirmation.
	const beforeSummary = await driver.call<Summary>('get_summary');
	expect(beforeSummary.jurisdictions.find((j) => j.id === 'us')?.agi).toBe('0.00');

	const box1Input = pdfRegion.locator('#pdf-doc-0-box-1');
	await expect(box1Input).toHaveValue('82000.00');
	await box1Input.fill('85000.00');

	await pdfRegion.getByRole('button', { name: 'Confirm & Add Documents', exact: true }).click();
	await expect(pdfRegion.getByRole('status')).toContainText(
		'Added 1 document from PDF preview to your return.'
	);

	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('85000.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await expect(
		page.getByRole('row').filter({ has: page.getByText('us.f1040.l1a', { exact: true }) })
	).toContainText('$85,000.00');
});

test('encrypted prior-year .t4a YoY comparison unlocks and renders TY2025 vs TY2026 table in ReviewView', async ({
	page,
	driver
}) => {
	const priorPath = join(driver.directory, 'prior-2025-yoy.t4a');
	const passphrase = 'synthetic-yoy-pw';

	const priorDriver = new Driver(driver.directory);
	try {
		await priorDriver.call('new_return', { tax_year: 2025, states: [] });
		for (const [id, value] of Object.entries({
			'us.filing_status': 'single',
			'us.taxpayer.marital_status_dec31': 'never_married',
			'us.taxpayer.dob': { date: '1988-05-14' },
			'us.taxpayer.ssn_valid_for_employment': true,
			'us.eic.opt_out': true,
			'us.w2.0.box1': '70000.00',
			'us.w2.0.box2': '9000.00'
		})) {
			await priorDriver.call('set_fact', { id, value });
		}
		await priorDriver.call('save_return', { path: priorPath, passphrase });
	} finally {
		await priorDriver.close();
	}

	await page.goto('/');
	await page.getByLabel('Tax Year').selectOption('2026');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await page.getByRole('button', { name: 'Start 2026 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();

	for (const [id, value] of Object.entries({
		'us.filing_status': 'single',
		'us.taxpayer.marital_status_dec31': 'never_married',
		'us.taxpayer.dob': { date: '1988-05-14' },
		'us.taxpayer.is_blind': false,
		'us.taxpayer.can_be_claimed_as_dependent': false,
		'us.taxpayer.ssn_valid_for_employment': true,
		'us.eic.opt_out': true
	})) {
		await driver.call('set_fact', { id, value });
	}

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const wages = page.locator('.box-1 input');
	await wages.focus();
	await wages.fill('85000');
	await wages.blur();
	await expect
		.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.agi)
		.toBe('85000.00');

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: /Review & Audit/ }).click();
	const yoyRegion = page.getByRole('region', { name: 'Year-over-Year Return Comparison' });
	await yoyRegion.getByLabel('Prior-Year .t4a File Path', { exact: true }).fill(priorPath);
	await yoyRegion.getByRole('button', { name: 'Compare Return', exact: true }).click();

	const unlockDialog = page.getByRole('dialog', { name: 'Unlock prior-year return' });
	await expect(unlockDialog).toBeVisible();
	await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('wrong-pw');
	await unlockDialog.getByRole('button', { name: 'Unlock and compare', exact: true }).click();
	await expect(unlockDialog.getByRole('alert')).toBeVisible();

	await unlockDialog.getByLabel('Passphrase', { exact: true }).fill(passphrase);
	await unlockDialog.getByRole('button', { name: 'Unlock and compare', exact: true }).click();
	await expect(unlockDialog).toHaveCount(0);

	await expect(yoyRegion.getByText('TY2025 → TY2026', { exact: true })).toBeVisible();
	await expect(yoyRegion.getByRole('columnheader', { name: 'TY2025', exact: true })).toBeVisible();
	await expect(yoyRegion.getByRole('columnheader', { name: 'TY2026', exact: true })).toBeVisible();
	await expect(yoyRegion.getByRole('columnheader', { name: 'Change', exact: true })).toBeVisible();

	const wagesRow = yoyRegion
		.getByRole('row')
		.filter({ has: page.getByText('us.f1040.l1a', { exact: true }) });
	await expect(wagesRow).toContainText('$70,000.00');
	await expect(wagesRow).toContainText('$85,000.00');
	await expect(wagesRow).toContainText('+$15,000.00');

	const agiRow = yoyRegion
		.getByRole('row')
		.filter({ has: page.getByText('us.f1040.l11b', { exact: true }) });
	await expect(agiRow).toContainText('$70,000.00');
	await expect(agiRow).toContainText('$85,000.00');
	await expect(agiRow).toContainText('+$15,000.00');
});
