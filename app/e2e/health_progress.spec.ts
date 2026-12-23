import type { Page } from '@playwright/test';
import { answer, expect, openPersonalStep, question, start, test } from './driver.js';

type InterviewQ = { fact: string; value: unknown };

const MONTHS = [
	'january', 'february', 'march', 'april', 'may', 'june',
	'july', 'august', 'september', 'october', 'november', 'december'
];

function stepDot(page: Page, label: string) {
	return page
		.locator('.wizard-stepper')
		.getByRole('tab', { name: label, exact: true })
		.locator('.progress-dot');
}

test('sidebar progress dots, document counts, and Personal & Family Health Coverage step with HDHP ledger', async ({
	page,
	driver
}) => {
	await start(page);

	// 1. Untouched return: Personal & Family is "not started" in the left rail.
	const sidebar = page.locator('.interview-sidebar');
	const personalDot = sidebar
		.getByRole('button', { name: 'Personal & Family', exact: true })
		.locator('.progress-dot');
	await expect(personalDot).toHaveAttribute('data-progress', 'todo');
	await expect(stepDot(page, '1. About You')).toHaveAttribute('data-progress', 'todo');

	// 2. Typing an answer turns the step indicator on (in progress or complete).
	await answer(page, 'us.taxpayer.dob', '1990-04-12');
	await expect(stepDot(page, '1. About You')).toHaveAttribute('data-progress', /started|done|attention/);
	await expect(personalDot).not.toHaveAttribute('data-progress', 'todo');

	// 3. Health Coverage is the new fifth Personal & Family step.
	await openPersonalStep(page, '5. Health Coverage');
	const hdhp = page.getByRole('radiogroup', { name: /Were you covered by an HDHP/ });
	await expect(hdhp).toBeVisible();
	await hdhp.getByLabel('Self-only HDHP, all year').check();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await expect
		.poll(async () => {
			const fed = await driver.call<{ questions: InterviewQ[] }>('get_interview', { section: 'federal' });
			return MONTHS.map(
				(m) => fed.questions.find((q) => q.fact === `us.hsa.taxpayer.months.${m}.coverage`)?.value
			);
		})
		.toEqual(Array(12).fill('self_only'));
	// Eligibility confirmation appears once HDHP coverage is entered.
	await expect(question(page, 'us.hsa.taxpayer.is_eligibility_confirmed')).toBeVisible();

	// "Changed during the year" reveals a month-by-month ledger.
	await hdhp.getByLabel('Changed during the year').check();
	const december = page.locator('#hdhp-taxpayer-december');
	await expect(december).toHaveValue('self_only');
	await december.selectOption('none');
	await expect
		.poll(async () => {
			const fed = await driver.call<{ questions: InterviewQ[] }>('get_interview', { section: 'federal' });
			return fed.questions.find((q) => q.fact === 'us.hsa.taxpayer.months.december.coverage')?.value;
		})
		.toBe('none');

	// California's household coverage question is asked here instead of only in the audit.
	const caCoverage = question(page, 'ca.health_coverage.full_year');
	await expect(caCoverage).toBeVisible();
	await caCoverage.getByRole('radio', { name: 'Yes', exact: true }).click();
	await expect(page.locator('.questions-list')).toBeEnabled();
	await expect(stepDot(page, '5. Health Coverage')).toHaveAttribute('data-progress', /done|attention/);
	const caDot = sidebar
		.getByRole('button', { name: 'California', exact: true })
		.locator('.progress-dot');
	await expect(caDot).toHaveAttribute('data-progress', 'started');

	// 4. Tax Documents counts added W-2s in the left rail and stays "started" until explicitly completed.
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
	await page.getByRole('button', { name: '+ Add W-2 Form', exact: true }).click();
	const wages = page.locator('.box-1 input');
	await wages.focus();
	await wages.fill('50000');
	await wages.blur();
	const incomeNav = page
		.locator('.documents-sidebar')
		.getByRole('button', { name: /^Income/ });
	await expect(incomeNav.locator('.doc-count')).toHaveText('1');
	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'started');

	// Wages & Income under Guided Interview also shows "started", not "done".
	const wagesStageDot = sidebar
		.getByRole('button', { name: 'Wages & Income', exact: true })
		.locator('.progress-dot');
	await expect(wagesStageDot).toHaveAttribute('data-progress', 'started');

	// Closing the W-2 editor reveals the explicit "Mark completed" green checkbox.
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	const docMarkDone = page.getByRole('checkbox', { name: 'Mark completed' });
	await expect(docMarkDone).toHaveClass(/t4a-checkbox/);
	await expect(docMarkDone).toHaveClass(/is-verified/);
	await expect(page.getByRole('switch', { name: 'Mark completed' })).toHaveCount(0);
	await docMarkDone.check();
	await expect
		.poll(async () => docMarkDone.evaluate((el) => getComputedStyle(el).backgroundColor))
		.toBe('rgb(4, 120, 87)');
	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'done');

	// Adding another document clears the explicit completion back to "started".
	await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
	await page.getByRole('button', { name: '+ Add 1099-INT', exact: true }).click();
	await expect(incomeNav.locator('.doc-count')).toHaveText('2');
	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'started');
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	await expect(page.getByRole('checkbox', { name: 'Mark completed' })).not.toBeChecked();

	// 5. Guided Interview open-ended stages also require explicit completion via a green checkbox
	//    positioned above the prev/next footer (never between Prev and Next).
	await sidebar.getByRole('button', { name: 'Wages & Income', exact: true }).click();
	const stageMarkDone = page.getByRole('checkbox', { name: 'Mark completed' });
	await expect(stageMarkDone).toHaveClass(/t4a-checkbox/);
	await expect(stageMarkDone).toHaveClass(/is-verified/);
	await expect(page.getByRole('switch', { name: 'Mark completed' })).toHaveCount(0);
	const markBox = await stageMarkDone.boundingBox();
	const prevStageBox = await page
		.getByRole('button', { name: '← Back to Personal & Family', exact: true })
		.boundingBox();
	const nextStageBox = await page
		.getByRole('button', { name: 'Continue to Deductions & Credits →', exact: true })
		.boundingBox();
	expect(markBox && prevStageBox && nextStageBox).toBeTruthy();
	expect(markBox!.y + markBox!.height).toBeLessThanOrEqual(prevStageBox!.y);
	expect(markBox!.y + markBox!.height).toBeLessThanOrEqual(nextStageBox!.y);
	expect(Math.abs(markBox!.x - prevStageBox!.x)).toBeLessThan(16);
	await expect(stageMarkDone).not.toBeChecked();
	await stageMarkDone.check();
	await expect
		.poll(async () => stageMarkDone.evaluate((el) => getComputedStyle(el).backgroundColor))
		.toBe('rgb(4, 120, 87)');
	await expect(wagesStageDot).toHaveAttribute('data-progress', 'done');

	// 6. Recognized California VPDI in Box 14 stays clean ("started"), while unrecognized Box 14 labels
	//    highlight the exact document row, Box 14 editor target, TopicHub banner, and Audit Check location.
	await page.locator('.documents-sidebar').getByRole('button', { name: /^Income/ }).click();
	await page.getByRole('button', { name: 'Edit', exact: true }).first().click();
	await page.getByRole('button', { name: '+ Add Box 14 item', exact: true }).click();
	const box14Label = page.getByLabel('Box 14 item 1 description');
	await box14Label.fill('VPDI');
	await box14Label.blur();
	const box14Amt = page.getByLabel('Box 14 item 1 amount');
	await box14Amt.focus();
	await box14Amt.fill('500');
	await box14Amt.blur();

	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'started');
	await expect(page.getByRole('region', { name: 'Document items needing attention' })).toHaveCount(0);

	await box14Label.fill('Union dues');
	await box14Label.blur();

	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'attention');
	await expect(wagesStageDot).toHaveAttribute('data-progress', 'attention');

	// Editor banner and Box 14 section highlight the exact problem area.
	const editorBanner = page.getByRole('region', { name: 'Document items needing attention' });
	await expect(editorBanner).toBeVisible();
	await expect(editorBanner).toContainText('Box 14 (Other)');
	await expect(page.locator('[data-attention-box="box-14"]')).toHaveClass(/box-attention/);

	// Document list marks only the W-2 row, not the 1099-INT row.
	await page.getByRole('button', { name: 'Done', exact: true }).click();
	const docRows = page.locator('.added-doc-card');
	await expect(docRows).toHaveCount(2);
	await expect(docRows.nth(0)).toHaveClass(/has-attention/);
	await expect(docRows.nth(0).locator('.progress-dot')).toHaveAttribute('data-progress', 'attention');
	await expect(docRows.nth(0)).toContainText('Box 14 (Other)');
	await expect(docRows.nth(1)).not.toHaveClass(/has-attention/);
	await expect(docRows.nth(1).locator('.progress-dot')).toHaveCount(0);

	// Guided Interview → Wages & Income links directly to the offending document.
	await sidebar.getByRole('button', { name: 'Wages & Income', exact: true }).click();
	const stageBanner = page.getByRole('region', { name: 'Document items needing attention' });
	await expect(stageBanner).toBeVisible();
	await expect(stageBanner).toContainText('Box 14 (Other)');

	// Audit Check labels the document & box and jumps straight back to editing it.
	const inspector = page.locator('.inspector-pane');
	const w2AuditBtn = inspector.getByRole('button', { name: /Box 14 \(Other\)/ });
	await expect(w2AuditBtn).toBeVisible();
	await expect(w2AuditBtn).toContainText('Tax Documents');
	await w2AuditBtn.click();
	await expect(page.getByRole('region', { name: 'Document items needing attention' })).toBeVisible();
	await expect(page.locator('[data-attention-box="box-14"]')).toHaveClass(/box-attention/);

	// Removing Box 14 clears the attention mark on both the document row and editor.
	await page.getByRole('button', { name: 'Remove Box 14 item 1', exact: true }).click();
	await expect(incomeNav.locator('.progress-dot')).toHaveAttribute('data-progress', 'started');
	await expect(page.getByRole('region', { name: 'Document items needing attention' })).toHaveCount(0);

	// 7. Setting filing status and California residency moves California from "started" to "done".
	await sidebar.getByRole('button', { name: 'Personal & Family', exact: true }).click();
	await openPersonalStep(page, '4. Filing Status');
	const filingStatusQ = question(page, 'us.filing_status');
	const filingStatusSelect = filingStatusQ.locator('select');
	if ((await filingStatusSelect.count()) > 0) {
		await filingStatusSelect.selectOption({ label: 'Single' });
		await expect(page.locator('.questions-list')).toBeEnabled();
	} else {
		const singleRadio = filingStatusQ.getByRole('radio', { name: 'Single', exact: true });
		await singleRadio.click();
		await expect(singleRadio).toHaveAttribute('aria-checked', 'true');
		await expect(page.locator('.questions-list, .guided-topic-fieldset')).toBeEnabled();
	}
	await sidebar.getByRole('button', { name: 'California', exact: true }).click();
	const caResidency = question(page, 'ca.residency.status');
	await expect(caResidency).toBeVisible();
	await caResidency.getByRole('radio', { name: 'Full-year California resident (Form 540)' }).click();
	await expect(caDot).toHaveAttribute('data-progress', 'done');
});
