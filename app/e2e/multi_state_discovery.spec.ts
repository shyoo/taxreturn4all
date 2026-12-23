import type { Page } from '@playwright/test';
import type { Summary } from '../src/lib/engine/types.js';
import { test, expect, question, type Driver } from './driver.js';

async function setW2Box(page: Page, driver: Driver, number: string, value: string, expected: string) {
	const input = page.locator(`.box-${number} input`);
	await input.focus();
	await input.fill(value);
	await input.blur();
	await expect
		.poll(async () => (await driver.call<{ data: Record<string, string> }[]>('get_documents'))[0]?.data[number])
		.toBe(expected);
}

test('jurisdiction search, multi-state CA + NY selection, live refund meter, dynamic interview and form tabs', async ({
	page,
	driver
}) => {
	await page.goto('/');

	const fedCheckbox = page.locator('#jur-us');
	const caCheckbox = page.getByLabel('California Form 540 (Full-year resident)');
	const nyCheckbox = page.getByLabel('New York Form IT-201 (Full-year resident)');

	await expect(fedCheckbox).toBeChecked();
	await expect(fedCheckbox).toBeDisabled();
	await expect(caCheckbox).toBeChecked();
	await expect(nyCheckbox).not.toBeChecked();

	// Filter jurisdictions by code/name while keeping selected states accessible as chips
	const search = page.getByPlaceholder(/Search states or territories/i);
	await search.fill('ny');
	await expect(nyCheckbox).toBeVisible();
	await expect(caCheckbox).toHaveCount(0);
	await expect(page.getByRole('button', { name: 'Remove California' })).toBeVisible();

	await nyCheckbox.check();
	await expect(page.getByRole('button', { name: 'Remove New York' })).toBeVisible();

	// Unmatched search shows empty state without losing selection
	await search.fill('NoMatchState');
	await expect(page.getByText('No jurisdictions match "NoMatchState".')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Remove California' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Remove New York' })).toBeVisible();

	await page.getByRole('button', { name: 'Clear jurisdiction search' }).click();
	await expect(caCheckbox).toBeChecked();
	await expect(nyCheckbox).toBeChecked();

	// Start multi-state return
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();
	await expect(page.locator('.interview-sidebar')).toBeVisible();
	expect((await driver.call<Summary>('get_summary')).jurisdictions.map((j) => j.id)).toEqual(['us', 'ca', 'ny']);

	// Dynamic interview tabs for Federal guided stages, California, and New York
	const sidebar = page.locator('.interview-sidebar');
	await expect(sidebar.getByRole('button', { name: 'Personal & Family', exact: true })).toBeVisible();
	await expect(sidebar.getByRole('button', { name: 'Wages & Income', exact: true })).toBeVisible();
	await expect(sidebar.getByRole('button', { name: 'Deductions & Credits', exact: true })).toBeVisible();
	await expect(sidebar.getByRole('button', { name: 'California', exact: true })).toBeVisible();
	await expect(sidebar.getByRole('button', { name: 'New York', exact: true })).toBeVisible();

	await sidebar.getByRole('button', { name: 'California', exact: true }).click();
	await expect(question(page, 'ca.residency.status')).toBeVisible();

	await sidebar.getByRole('button', { name: 'New York', exact: true }).click();
	await expect(question(page, 'ny.residency')).toBeVisible();

	// Add a W-2 and verify live RefundMeter badges & summary popover update for all 3 jurisdictions
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	await expect(page.getByText('Wages, tips, other compensation', { exact: true })).toBeVisible();
	await setW2Box(page, driver, '1', '65000', '65000.00');
	await setW2Box(page, driver, '2', '6000', '6000.00');
	await setW2Box(page, driver, '15', 'NY', 'NY');
	await setW2Box(page, driver, '16', '65000', '65000.00');
	await setW2Box(page, driver, '17', '3000', '3000.00');

	await expect
		.poll(async () => {
			const sum = await driver.call<Summary>('get_summary');
			return sum.jurisdictions.find((j) => j.id === 'us')?.total_tax !== '0.00' &&
				sum.jurisdictions.find((j) => j.id === 'ny')?.total_tax !== '0.00';
		})
		.toBe(true);

	const fedBadge = page.getByRole('button', { name: /^Federal (Refund|Owed): \$[1-9].*\(Form 1040\)$/ });
	const caBadge = page.getByRole('button', { name: /^CA .*\(California 540\)$/ });
	const nyBadge = page.getByRole('button', { name: /^NY (Refund|Owed): \$[1-9].*\(New York IT-201\)$/ });
	await expect(fedBadge).toBeVisible();
	await expect(caBadge).toBeVisible();
	await expect(nyBadge).toBeVisible();

	await fedBadge.click();
	const summaryDialog = page.getByRole('dialog', { name: 'Tax Calculation Summary' });
	await expect(summaryDialog).toBeVisible();
	await expect(summaryDialog).toContainText('Federal (Form 1040)');
	await expect(summaryDialog).toContainText('California (Form 540)');
	await expect(summaryDialog).toContainText('New York (Form IT-201)');
	await page.getByRole('button', { name: 'Close summary' }).click();

	// Dynamic FormsView tabs include Federal, CA, and NY forms
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await expect(page.getByRole('tab', { name: 'Form 1040 (U.S. Individual Income Tax Return)', exact: true })).toBeVisible();
	await expect(page.getByRole('tab', { name: 'California Form 540 (Resident Return)', exact: true })).toBeVisible();
	await expect(page.getByRole('tab', { name: 'New York Form IT-201 (Resident Return)', exact: true })).toBeVisible();

	await page.getByRole('tab', { name: 'California Form 540 (Resident Return)', exact: true }).click();
	await expect(page.getByRole('row').filter({ has: page.getByText('ca.f540.l13', { exact: true }) })).toBeVisible();

	await page.getByRole('tab', { name: 'New York Form IT-201 (Resident Return)', exact: true }).click();
	await expect(page.getByRole('row').filter({ has: page.getByText('ny.it201.l1', { exact: true }) })).toContainText('$65,000.00');
});

test('federal-only return omits state interview tabs, meter badges, and state form tabs', async ({ page, driver }) => {
	await page.goto('/');
	await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
	await expect(page.getByRole('button', { name: 'Remove California' })).toHaveCount(0);
	await page.getByRole('button', { name: 'Start 2025 Return' }).click();

	expect((await driver.call<Summary>('get_summary')).jurisdictions.map((j) => j.id)).toEqual(['us']);

	const sidebar = page.locator('.interview-sidebar');
	await expect(sidebar.getByRole('button', { name: 'Personal & Family', exact: true })).toBeVisible();
	await expect(sidebar.getByRole('button', { name: 'California', exact: true })).toHaveCount(0);
	await expect(sidebar.getByRole('button', { name: 'New York', exact: true })).toHaveCount(0);

	await expect(page.getByRole('button', { name: /^Federal .*\(Form 1040\)$/ })).toBeVisible();
	await expect(page.getByRole('button', { name: /^CA .*\(California 540\)$/ })).toHaveCount(0);
	await expect(page.getByRole('button', { name: /^NY .*\(New York IT-201\)$/ })).toHaveCount(0);

	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
	await expect(page.getByRole('tab', { name: 'Form 1040 (U.S. Individual Income Tax Return)', exact: true })).toBeVisible();
	await expect(page.getByRole('tab', { name: 'California Form 540 (Resident Return)', exact: true })).toHaveCount(0);
	await expect(page.getByRole('tab', { name: 'New York Form IT-201 (Resident Return)', exact: true })).toHaveCount(0);
});
