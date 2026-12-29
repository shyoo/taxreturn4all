import { test, expect, start, openPersonalStep, question, expectOpensSeparateSurface } from './driver.js';
import { collectDomProbe, analyzeDomProbe } from '../scripts/uxaudit_probe.mjs';

async function assertZeroUxFlags(page: import('@playwright/test').Page, label: string) {
	const raw = await page.evaluate(collectDomProbe);
	const report = analyzeDomProbe(raw);
	expect(report.horizontalOverflowPx, `${label}: horizontalOverflowPx`).toBe(0);
	expect(report.mismatchedQuestionGrids, `${label}: mismatchedQuestionGrids`).toEqual([]);
	expect(report.stretchedInputs, `${label}: stretchedInputs`).toEqual([]);
	expect(report.stretchedButtons, `${label}: stretchedButtons`).toEqual([]);
	expect(report.midPageBackButtons, `${label}: midPageBackButtons`).toEqual([]);
	expect(report.misalignedQuestionRowTops, `${label}: misalignedQuestionRowTops`).toEqual([]);
	expect(report.clippedElements, `${label}: clippedElements`).toEqual([]);
	expect(report.overlappingInteractive, `${label}: overlappingInteractive`).toEqual([]);
}

async function fillMoney(loc: import('@playwright/test').Locator, raw: string) {
	await loc.focus();
	await loc.fill(raw);
	await loc.blur();
}

test('Form 1098 transferred mortgage and refinance points modal compute cleanly with zero Box 1 error', async ({
	page
}) => {
	await page.setViewportSize({ width: 1480, height: 960 });
	await start(page);

	// Select Single filing status via Step 4 UI
	await openPersonalStep(page, '4. Filing Status');
	await question(page, 'us.filing_status').getByRole('radio', { name: 'Single', exact: true }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();

	// Navigate to Tax Documents -> Deductions & Credits and add two transferred Form 1098s
	await page.getByRole('button', { name: 'Tax Documents', exact: true }).click();
	const docCats = page.getByRole('navigation', { name: 'Tax Documents Categories' });
	await docCats.getByRole('button', { name: /Deductions & Credits/i }).click();
	await page.getByRole('button', { name: /Add Form 1098/i }).click();

	const box1 = page.locator('[data-attention-box="box-1"] input');
	const box2 = page.locator('[data-attention-box="box-2"] input');
	await page.getByLabel('Payer / Filer / Lender name').fill('Harbor Mortgage Servicing');
	await fillMoney(box1, '7500.00');
	await expect(box1).toHaveValue('$7,500.00');
	await fillMoney(box2, '628000.00');
	await expect(box2).toHaveValue('$628,000.00');
	await page.getByLabel('Mortgage origination date (Box 3)').fill('2020-07-01');

	// Stale TY2025 Box 1 unsupported diagnostic must NOT appear
	await expect(page.locator('body')).not.toContainText(
		'Form 1098 (Box 1) requires a form or situation not implemented'
	);

	// Go back and add second Form 1098 (new servicer after mid-year transfer)
	await page.getByRole('button', { name: /Back/i }).first().click();
	await page.getByRole('button', { name: /Add a Form/i }).first().click();
	await page.getByRole('button', { name: /Add Form 1098/i }).click();
	await page.getByLabel('Payer / Filer / Lender name').fill('Summit Home Lending');
	await fillMoney(box1, '10200.00');
	await expect(box1).toHaveValue('$10,200.00');
	await fillMoney(box2, '621000.00');
	await expect(box2).toHaveValue('$621,000.00');
	await page.getByLabel('Mortgage origination date (Box 3)').fill('2020-07-01');
	await page.getByLabel('Mortgage acquisition date (Box 11)').fill('2025-06-01');

	await expect(page.locator('body')).toContainText('Transferred mortgage note:');
	await expect(page.locator('body')).not.toContainText(
		'Form 1098 (Box 1) requires a form or situation not implemented'
	);

	// Geometry probe: Form 1098 manual editor (desktop & mobile)
	await assertZeroUxFlags(page, 'Form 1098 desktop');
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('.inspector-pane')).toBeHidden();
	await assertZeroUxFlags(page, 'Form 1098 mobile');
	await page.setViewportSize({ width: 1480, height: 960 });

	// Jump straight to Schedule A Home Mortgage & Property Taxes
	await page
		.getByRole('button', { name: /Review mortgage balance & refinance points in Schedule A/i })
		.click();

	const transferCallout = page.getByTestId('mortgage-transfer-callout');
	await expect(transferCallout).toBeVisible();
	await expect(transferCallout).toContainText('$17,700.00');
	await expect(transferCallout).toContainText('do NOT add both Box 2');

	// Needs-fix diagnostics highlight Sections 1A & 1B directly in red before fixing
	await expect(page.getByTestId('mortgage-eligibility-error')).toBeVisible();
	await expect(page.getByTestId('mortgage-avg-balance-error')).toBeVisible();
	const avgBalanceInput = page.getByLabel('Single-loan average mortgage balance');
	await expect(avgBalanceInput).toHaveAttribute('aria-invalid', 'true');

	// Clicking Go to field ↓ in the top attention banner focuses the average balance input directly
	const banner = page.getByTestId('topic-attention-banner');
	await expect(banner).toBeVisible();
	await expect(banner).not.toContainText('not automated in this tax year');
	const avgFixRow = banner.locator('.stage-attention-row', {
		hasText: /average mortgage balance/i
	});
	await avgFixRow.getByRole('button', { name: /Go to field/i }).click();
	await expect(avgBalanceInput).toBeFocused();

	// Confirm eligibility & apply single-loan Box 2 balance ($628,000.00) -> clears red errors
	await page.getByRole('checkbox', { name: /Qualified home acquisition debt/i }).check();
	await page.getByRole('button', { name: 'Use $628,000.00' }).click();
	await expect(page.locator('.mortgage-calc-summary')).toContainText('$17,700.00');
	await expect(page.getByTestId('mortgage-eligibility-error')).toHaveCount(0);
	await expect(page.getByTestId('mortgage-avg-balance-error')).toHaveCount(0);
	await expect(avgBalanceInput).not.toHaveAttribute('aria-invalid', 'true');

	// Section 1C is question-based: hidden until user chooses Yes
	await expect(page.getByRole('button', { name: /Add mortgage or refinance points/i })).toHaveCount(0);
	await page.getByRole('radio', { name: 'Yes — I paid mortgage or refinance points' }).click();

	// Rule 4b: Adding mortgage/refinance points MUST open a separate modal dialog
	const addPointsBtn = page.getByRole('button', { name: /Add mortgage or refinance points/i });
	await expectOpensSeparateSurface(page, addPointsBtn, 'Add mortgage or refinance points');

	const dialog = page.getByTestId('mortgage-points-dialog');
	await expect(dialog).toBeVisible();
	await dialog.getByPlaceholder('e.g. 2020 Refinance').fill('2020 Refinance');
	await dialog.getByLabel('Total discount points paid').fill('3600.00');
	await dialog.getByLabel('Total discount points paid').blur();
	await expect(dialog).toContainText('$120.00');
	await expect(dialog).toContainText('Line 8c');

	// Geometry probe: MortgagePointsModal (desktop & mobile)
	await assertZeroUxFlags(page, 'MortgagePointsModal desktop');
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('.inspector-pane')).toBeHidden();
	await assertZeroUxFlags(page, 'MortgagePointsModal mobile');
	await page.setViewportSize({ width: 1480, height: 960 });

	await dialog.getByRole('button', { name: /Save points/i }).click();
	await expect(dialog).toHaveCount(0);

	// Saved points row appears cleanly and updates Schedule A Line 8c to $120.00
	await expect(page.getByTestId('mortgage-points-list')).toContainText('2020 Refinance');
	await expect(page.getByTestId('mortgage-points-list')).toContainText('$120.00');
	await expect(page.locator('.mortgage-calc-summary')).toContainText('$120.00');

	// Geometry probe: ScheduleATopic (desktop & mobile)
	await assertZeroUxFlags(page, 'ScheduleATopic desktop');
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('.inspector-pane')).toBeHidden();
	await assertZeroUxFlags(page, 'ScheduleATopic mobile');
	await page.setViewportSize({ width: 1480, height: 960 });

	// Review & Audit shows zero mortgage/1098 unsupported diagnostics
	await page.getByRole('button', { name: /Review & Audit/i }).click();
	await expect(page.locator('body')).not.toContainText('Form 1098 (Box 1)');
	await expect(page.locator('body')).not.toContainText('Enter your average mortgage balance');
});
