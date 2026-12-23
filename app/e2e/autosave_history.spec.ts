import { test, expect, start, answer } from './driver.js';
import { join } from 'node:path';

test('Auto-save and version history retention, manual/auto snapshots, and restoration', async ({
	page,
	driver
}) => {
	const returnPath = join(driver.directory, 'autosave-e2e.t4a');
	driver.savePath = returnPath;

	await start(page);
	await answer(page, 'id.taxpayer.name.first', 'FirstAutoDraft');

	// Open Version history from Save options dropdown
	await page.getByRole('button', { name: 'Save options', exact: true }).click();
	await page.getByRole('menuitem', { name: /Version history…/i }).click();

	const historyDialog = page.getByRole('dialog', { name: /Auto-Save & Version History/i });
	await expect(historyDialog).toBeVisible();

	// Configure retention (14 days, max 2 snapshots) and save a snapshot now
	const keepInput = historyDialog.getByLabel('Keep', { exact: true });
	const maxInput = historyDialog.getByLabel('Max', { exact: true });
	await keepInput.fill('14');
	await maxInput.fill('2');
	await historyDialog.getByRole('button', { name: 'Apply retention', exact: true }).click();
	await expect(historyDialog.getByRole('status')).toContainText('Auto-save preferences saved.');

	await historyDialog.getByRole('button', { name: 'Save snapshot now', exact: true }).click();
	await expect(historyDialog.locator('.snapshot-row')).toHaveCount(1);
	await expect(historyDialog.locator('.snapshot-row').first()).toContainText('Auto-save');
	await expect(historyDialog.locator('.snapshot-row').first()).toContainText('Unsaved draft');

	await historyDialog.getByRole('button', { name: 'Close', exact: true }).click();
	await expect(historyDialog).toHaveCount(0);

	// Perform a manual Save -> records Manual save snapshot in history
	await page.getByRole('button', { name: 'Save return', exact: true }).click();
	const saveDialog = page.getByRole('dialog', { name: 'Save tax return' });
	await expect(saveDialog).toBeVisible();
	await saveDialog.getByRole('button', { name: 'Choose file and save', exact: true }).click();
	await expect(saveDialog).toHaveCount(0);
	await expect.poll(() => driver.unsavedChanges).toBe(false);

	// Edit again and record a 3rd snapshot -> max=2 retention prunes the oldest draft!
	await answer(page, 'id.taxpayer.name.first', 'ThirdEditValue');
	await page.getByRole('button', { name: 'Save options', exact: true }).click();
	await page.getByRole('menuitem', { name: /Version history…/i }).click();
	await expect(historyDialog).toBeVisible();
	await historyDialog.getByRole('button', { name: 'Save snapshot now', exact: true }).click();

	await expect(historyDialog.locator('.snapshot-row')).toHaveCount(2);
	await expect(historyDialog.locator('.snapshot-row').nth(0)).toContainText('Auto-save');
	await expect(historyDialog.locator('.snapshot-row').nth(1)).toContainText('Manual save');
	await expect(historyDialog.locator('.snapshot-row').nth(1)).toContainText('autosave-e2e.t4a');

	// Check mobile viewport responsiveness inside HistoryModal
	await page.setViewportSize({ width: 390, height: 844 });
	const overflowMobile = await page.evaluate(
		() => document.documentElement.scrollWidth > document.documentElement.clientWidth
	);
	expect(overflowMobile).toBe(false);
	await page.setViewportSize({ width: 1280, height: 800 });

	// Restore the earlier Manual save snapshot ("FirstAutoDraft") and verify state rolls back cleanly!
	await historyDialog.locator('.snapshot-row').nth(1).getByRole('button', { name: 'Restore', exact: true }).click();
	await expect(historyDialog).toHaveCount(0);

	await expect(
		page.locator('[id="q-id.taxpayer.name.first"] input')
	).toHaveValue('FirstAutoDraft');
	await expect(page.locator('.active-file-row')).toContainText('autosave-e2e.t4a');

	// Return to Welcome and confirm WelcomeView displays saved versions count
	await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Start / Open', exact: true }).click();
	await expect(page.locator('.welcome-history-meta')).toContainText('2 auto-saved drafts on this device');
});
