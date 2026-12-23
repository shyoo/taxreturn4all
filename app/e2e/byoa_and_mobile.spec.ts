import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Summary } from '../src/lib/engine/types.js';
import { test, expect, start, answer } from './driver.js';

test.describe('BYOA AI Document Intake & Mobile Responsive Shell', () => {
	test('AI settings modal hides status pills initially, persists encrypted key, and toggles MCP/provider status', async ({ page }) => {
		await start(page);
		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();

		const aiRegion = page.getByLabel('AI Document Intake (BYOA)');
		await expect(aiRegion).toBeVisible();
		// Status strip must not exist until the user completes AI settings.
		await expect(aiRegion.locator('.status-strip')).toHaveCount(0);

		await aiRegion.getByRole('button', { name: 'AI Settings' }).click();

		const modal = page.getByRole('dialog', { name: 'AI Intake Settings' });
		await expect(modal).toBeVisible();

		await modal.locator('#ai-provider-select').selectOption('openai');
		await expect(modal.locator('#ai-model-select')).toBeVisible();
		await modal.locator('#ai-model-select').selectOption('gpt-4.1-mini');
		await modal.locator('#ai-api-key').fill('sk-synthetic-e2e-secret-987654321');
		await modal.locator('#ai-mcp-toggle').check();
		await modal.getByRole('button', { name: 'Save AI Settings' }).click();

		await expect(modal.getByText('AI settings saved locally.')).toBeVisible();
		await expect(modal.getByText('Saved (encrypted)')).toBeVisible();
		await expect(modal.locator('#ai-api-key')).toHaveValue('');
		await expect(aiRegion.locator('.status-strip')).toContainText('OpenAI API');
		await expect(aiRegion.locator('.status-strip')).toContainText('GPT-4.1 Mini');
		await expect(aiRegion.locator('.status-strip')).toContainText('MCP Access: Enabled');

		// Close and re-open modal: saved preset persists and raw secret must not leak back into DOM.
		await modal.getByRole('button', { name: 'Close', exact: true }).click();
		await expect(modal).toHaveCount(0);
		await aiRegion.getByRole('button', { name: 'AI Settings' }).click();
		await expect(modal.locator('#ai-model-select')).toHaveValue('gpt-4.1-mini');
		await expect(modal.locator('#ai-api-key')).toHaveValue('');
		await expect(await page.content()).not.toContain('sk-synthetic-e2e-secret-987654321');

		// Switching to Antigravity CLI resets incompatible OpenAI model and supports Custom model entry.
		await modal.locator('#ai-provider-select').selectOption('cli:agy');
		await expect(modal.locator('#ai-model-select')).toHaveValue('');
		await modal.locator('#ai-model-select').selectOption('__custom__');
		await expect(modal.locator('#ai-model-input')).toBeVisible();
		await modal.locator('#ai-model-input').fill('gemini-2.5-pro-exp');
		await modal.getByRole('button', { name: 'Save AI Settings' }).click();
		await expect(aiRegion.locator('.status-strip')).toContainText('gemini-2.5-pro-exp');
	});

	test('Tax Documents uses unified sidebar sub-sections (Income, Deductions & Credits, AI & File Imports) with full form picker', async ({ page }) => {
		await start(page);
		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();

		// No second left-column sidebar inside DocumentsView
		await expect(page.locator('.docs-sidebar')).toHaveCount(0);

		// Primary sidebar shows Tax Documents sub-sections
		const sidebar = page.locator('.documents-sidebar');
		await expect(sidebar).toBeVisible();

		// Under Income, user can add W-2, 1099-B, and other income forms
		await expect(page.getByRole('button', { name: '+ Add W-2 Form', exact: true })).toBeVisible();
		await expect(page.getByRole('button', { name: '+ Add 1099-B', exact: true })).toBeVisible();
		await page.getByRole('button', { name: '+ Add 1099-B', exact: true }).click();
		await expect(page.getByText('Form 1099-B', { exact: true })).toBeVisible();

		// Under Deductions & Credits, user can add Form 1098, 1098-E, 1098-T, 1099-SA, 5498-SA
		await sidebar.getByRole('button', { name: 'Deductions & Credits', exact: true }).click();
		await expect(page.getByRole('button', { name: '+ Add Form 1098', exact: true })).toBeVisible();
		await expect(page.getByRole('button', { name: '+ Add 1098-E', exact: true })).toBeVisible();
		await expect(page.getByRole('button', { name: '+ Add 1098-T', exact: true })).toBeVisible();
		await page.getByRole('button', { name: '+ Add Form 1098', exact: true }).click();
		await expect(page.getByText('Form 1098', { exact: true })).toBeVisible();
	});

	test('AI 1099-R review sorts boxes alphanumerically, keeps inputs compact, and applies Box 7 code 2 to the 1099-R form', async ({ page }) => {
		await start(page);
		await page.setViewportSize({ width: 1480, height: 960 });

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();

		const aiRegion = page.getByLabel('AI Document Intake (BYOA)');
		const draftJson = JSON.stringify({
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [
				{
					kind: '1099-r',
					owner: 'taxpayer',
					boxes: {
						'1': '7003.27',
						'7': '2',
						'12': 'false',
						'16': '7003.27',
						'2a': '7003.27',
						'2b.taxable_not_determined': 'true',
						'2b.total_distribution': 'true',
						'7.ira_sep_simple': 'true',
						payer: 'VANGUARD FIDUCIARY TRUST COMPANY'
					}
				}
			],
			facts: {}
		});

		await aiRegion.locator('#ai-paste-json').fill(draftJson);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft' }).click();

		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await expect(review).toBeVisible();

		// Boxes must be sorted in natural alphanumeric order (1 -> 2a -> 2b... -> 7 -> 7... -> 12 -> 16 -> payer).
		const boxKeys = await review.locator('.draft-table tbody .box-key code').allTextContents();
		expect(boxKeys.map((k) => k.trim())).toEqual([
			'1',
			'2a',
			'2b.taxable_not_determined',
			'2b.total_distribution',
			'7',
			'7.ira_sep_simple',
			'12',
			'16',
			'payer'
		]);

		// Compact layout invariant: value inputs stay bounded (not stretched across card width)
		// and the box column hugs its content without a giant empty void.
		const cardBox = await review.locator('.draft-doc-card').first().boundingBox();
		const valueInputBox = await review.getByLabel('1099-r box 1', { exact: true }).boundingBox();
		const keyCellBox = await review.locator('.draft-table tbody .box-key').first().boundingBox();
		expect(cardBox).not.toBeNull();
		expect(valueInputBox).not.toBeNull();
		expect(keyCellBox).not.toBeNull();
		expect(valueInputBox!.width).toBeLessThanOrEqual(340);
		expect(valueInputBox!.width).toBeLessThan(cardBox!.width * 0.6);
		expect(keyCellBox!.width).toBeLessThan(cardBox!.width * 0.35);

		// Save and verify Form 1099-R editor displays Box 7 distribution code "2".
		await review.getByRole('button', { name: 'Save', exact: true }).click();
		await expect(aiRegion.getByText('Applied 1 document(s) and 0 fact(s) to your return.')).toBeVisible();

		await page.locator('.documents-sidebar').getByRole('button', { name: /^Income/ }).click();
		const rCard = page.locator('.added-doc-card', { hasText: 'VANGUARD FIDUCIARY TRUST COMPANY' });
		await expect(rCard).toBeVisible();
		await rCard.click();

		const codeSelect = page.locator('.box-7 select');
		await expect(codeSelect).toBeVisible();
		await expect(codeSelect).toHaveValue('2');
		await expect(
			page.getByRole('checkbox', { name: 'IRA / SEP / SIMPLE box checked' })
		).toBeChecked();
	});

	test('Form 1099-B AI import groups same-broker lines into one document and auto-skips duplicate 1099-DIV', async ({
		page,
		driver
	}) => {
		await start(page);
		await page.setViewportSize({ width: 1480, height: 960 });

		// Pre-populate a 1099-DIV so re-importing it triggers duplicate detection & auto-skip.
		await driver.call('add_document', {
			kind: '1099-div',
			owner: 'taxpayer',
			boxes: {
				payer: 'Fidelity Brokerage Services LLC',
				'1a': '420.50',
				'1b': '310.00'
			}
		});

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: '+ Add a Form', exact: true }).click();
		await page.getByRole('button', { name: '+ Add 1099-B', exact: true }).click();

		const editor = page.getByRole('region', { name: 'Document Ingestion and Editor' });
		await editor.getByRole('tab', { name: 'Import with AI / File', exact: true }).click();

		const aiRegion = editor.getByLabel('Import 1099-B with AI (BYOA)');
		const consolidatedSwitch = editor.getByRole('switch', {
			name: /Extract all nonzero forms if this is a consolidated 1099/i
		});
		await expect(consolidatedSwitch).toBeChecked();

		await aiRegion.getByRole('button', { name: 'Build Copy/Paste AI Prompt', exact: true }).click();
		const promptBox = aiRegion.getByLabel('Generated AI intake prompt');
		await expect(promptBox).toBeVisible();
		await expect(promptBox).toHaveValue(/"1099-b"/);
		await expect(promptBox).toHaveValue(/Extract EVERY form section with nonzero activity/);

		// Turning the slide switch OFF scopes the prompt strictly to Form 1099-B.
		await consolidatedSwitch.uncheck();
		await aiRegion.getByRole('button', { name: 'Build Copy/Paste AI Prompt', exact: true }).click();
		await expect(promptBox).toHaveValue(/ONLY the Form 1099-B/);

		const draftJson = JSON.stringify({
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [
				{
					kind: '1099-b',
					owner: 'taxpayer',
					boxes: {
						payer: 'Synthetic Consolidated Brokerage',
						'1a': '50 sh AAPL',
						'1d': '14250.00',
						'1e': '12000.00',
						'1g': '0.00',
						'2': 'Short-Term',
						'12': 'true'
					}
				},
				{
					kind: '1099-b',
					owner: 'taxpayer',
					boxes: {
						payer: 'Synthetic Consolidated Brokerage',
						'1a': '80 sh MSFT',
						'1d': '31000.00',
						'1e': '25000.00',
						'2': 'Long-Term',
						'12': 'true'
					}
				},
				{
					kind: '1099-div',
					owner: 'taxpayer',
					boxes: {
						payer: 'Fidelity',
						'1a': '420.50',
						'1b': '310.00'
					}
				}
			],
			facts: {}
		});

		await aiRegion.locator('#ai-paste-json').fill(draftJson);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft', exact: true }).click();

		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await expect(review).toBeVisible();
		// Two same-broker 1099-B rows coalesce into ONE card; duplicate 1099-DIV is a second card auto-skipped.
		await expect(review.locator('.draft-doc-card')).toHaveCount(2);
		await expect(review.getByTestId('ai-draft-duplicate-banner')).toBeVisible();
		await expect(review.getByTestId('ai-draft-duplicate-banner')).toContainText(/1 exact duplicate\s+form skipped automatically/i);
		await expect(review.locator('.multi-1099b-table tbody tr')).toHaveCount(2);

		await review.getByRole('button', { name: 'Save', exact: true }).click();

		// Both consolidated 1099-B lines persist inside ONE 1099-b document, and the duplicate 1099-DIV is NOT duplicated.
		await expect
			.poll(async () => {
				const docs = (await driver.call('get_documents')) as Array<{
					kind: string;
					data: Record<string, string>;
				}>;
				const bDocs = docs.filter((d) => d.kind === '1099-b');
				const divDocs = docs.filter((d) => d.kind === '1099-div');
				return {
					bCount: bDocs.length,
					divCount: divDocs.length,
					line0Proceeds: bDocs[0]?.data['lines.0.1d'],
					line0Term: bDocs[0]?.data['lines.0.2'],
					line1Proceeds: bDocs[0]?.data['lines.1.1d'],
					line1Term: bDocs[0]?.data['lines.1.2']
				};
			})
			.toEqual({
				bCount: 1,
				divCount: 1,
				line0Proceeds: '14250.00',
				line0Term: 'short',
				line1Proceeds: '31000.00',
				line1Term: 'long'
			});
	});

	test('Noncovered 1099-B AI extraction recategorizes informational 1e to correct_basis and displays it in 1099-B editor', async ({
		page,
		driver
	}) => {
		await start(page);
		await page.setViewportSize({ width: 1480, height: 960 });

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: '+ Add 1099-B', exact: true }).click();

		const editor = page.getByRole('region', { name: 'Document Ingestion and Editor' });
		await editor.getByRole('tab', { name: 'Import with AI / File', exact: true }).click();

		const aiRegion = editor.getByLabel('Import 1099-B with AI (BYOA)');
		const draftJson = JSON.stringify({
			schema_version: 1,
			tax_year: 2025,
			source_provider: 'free:chatgpt',
			documents: [
				{
					kind: '1099-b',
					owner: 'taxpayer',
					boxes: {
						payer: 'Synthetic Stock Plan Broker',
						'1d': '25000.00',
						'1e': '24500.00',
						'2': 'short',
						'5': 'true',
						'12': 'false'
					}
				}
			],
			facts: {}
		});

		await aiRegion.locator('#ai-paste-json').fill(draftJson);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft', exact: true }).click();

		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await expect(review).toBeVisible();
		await expect(review.getByLabel('Validation notices')).toContainText('correct_basis');
		await expect(review.getByLabel('1099-b box correct_basis', { exact: true })).toHaveValue(
			'24500.00'
		);
		await expect(review.getByLabel('1099-b box 1e', { exact: true })).toHaveCount(0);
		await expect(review).toContainText('Noncovered security (basis not reported to IRS)');
		await expect(review).toContainText('Basis reported to IRS (covered security)');

		await review.getByRole('button', { name: 'Save', exact: true }).click();

		// Confirm persisted document stores correct_basis (without box 1e) and editor displays it cleanly.
		await expect
			.poll(async () => {
				const docs = (await driver.call('get_documents')) as Array<{
					kind: string;
					data: Record<string, string>;
				}>;
				const bDoc = docs.find((d) => d.kind === '1099-b' && d.data['1d'] === '25000.00');
				return bDoc
					? {
							has1e: '1e' in bDoc.data,
							correctBasis: bDoc.data['correct_basis'],
							noncovered: bDoc.data['5'],
							reported: bDoc.data['12']
						}
					: null;
			})
			.toEqual({
				has1e: false,
				correctBasis: '24500.00',
				noncovered: 'true',
				reported: 'false'
			});

		await expect(page.getByText('Cost basis (not reported to IRS)')).toBeVisible();
		// Ensure fromBoxes preserved correct_basis (not wiped to $0.00) in the editor input.
		const basisInput = page
			.locator('.box', { hasText: 'Cost basis (not reported to IRS)' })
			.locator('input');
		await expect(basisInput).toHaveValue('$24,500.00');
		const coveredSwitch = page.getByRole('switch', { name: /Noncovered security \(basis not reported to IRS\)/i });
		await expect(coveredSwitch).not.toBeChecked();
		await page.getByRole('button', { name: 'Explain (1099-b-correct_basis)' }).click();
		const basisPopover = page.getByRole('region', {
			name: 'Help for Cost basis (not reported to IRS)'
		});
		await expect(basisPopover).toContainText('Example:');
		await page.keyboard.press('Escape');

		// Actionable Required Lot Verification & Wash-Sale Review renders green checkboxes (no Confirm both shortcut) and clears the 1099-B attention banner.
		const reviewSection = page.getByTestId('form-1099b-review-section');
		await expect(reviewSection).toBeVisible();
		await expect(reviewSection.getByRole('button', { name: /Confirm both/i })).toHaveCount(0);
		await expect(reviewSection.locator('.verify-action-triangle')).toHaveCount(2);
		const basisVerifyCb = reviewSection.getByRole('checkbox', {
			name: 'Basis and holding period verified',
			exact: true
		});
		const washVerifyCb = reviewSection.getByRole('checkbox', {
			name: 'Wash-sale review completed',
			exact: true
		});
		await expect(basisVerifyCb).toHaveClass(/t4a-checkbox/);
		await expect(basisVerifyCb).toHaveClass(/is-verified/);
		await expect(washVerifyCb).toHaveClass(/t4a-checkbox/);
		await expect(washVerifyCb).toHaveClass(/is-verified/);
		await expect(reviewSection.getByRole('switch')).toHaveCount(0);
		await expect(page.locator('.doc-attention-banner')).toContainText('wash-sale review');
		await basisVerifyCb.check();
		await washVerifyCb.check();
		await expect(basisVerifyCb).toBeChecked();
		await expect(washVerifyCb).toBeChecked();
		await expect(reviewSection.locator('.verify-action-triangle')).toHaveCount(0);
		await expect
			.poll(async () => basisVerifyCb.evaluate((el) => getComputedStyle(el).backgroundColor))
			.toBe('rgb(4, 120, 87)');
		await expect(reviewSection.getByText('Statement verified')).toBeVisible();
		await expect(page.locator('.doc-attention-banner')).toHaveCount(0);
	});

	test('Free web prompt -> real Rust StagedIntake validation -> SSN redaction -> approve and apply W-2', async ({ page, driver }) => {
		await start(page);

		// Baseline taxpayer info so W-2 updates computed federal summary cleanly.
		for (const [id, value] of Object.entries({
			'us.filing_status': 'single',
			'us.taxpayer.marital_status_dec31': 'never_married',
			'us.taxpayer.dob': { date: '1988-04-12' },
			'us.taxpayer.ssn_valid_for_employment': true,
			'us.eic.opt_out': true
		})) {
			await driver.call('set_fact', { id, value });
		}

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
		const aiRegion = page.getByLabel('AI Document Intake (BYOA)');

		await aiRegion.locator('#ai-prompt-note').fill('W-2 from Synthetic Acme Corp');
		await aiRegion.getByRole('button', { name: 'Build Copy/Paste AI Prompt' }).click();

		const promptBox = aiRegion.getByLabel('Generated AI intake prompt');
		await expect(promptBox).toBeVisible();
		await expect(promptBox).toHaveValue(/tax year 2025/);
		await expect(promptBox).toHaveValue(/NEVER include SSNs/);
		await expect(promptBox).toHaveValue(/W-2 from Synthetic Acme Corp/);

		const draftJson = [
			'```json',
			JSON.stringify({
				schema_version: 1,
				tax_year: 2025,
				source_provider: 'free:chatgpt',
				documents: [
					{
						kind: 'w2',
						owner: 'taxpayer',
						boxes: {
							c: 'Synthetic Acme Corp 900-00-0000', // pii-ok: synthetic SSN specifically testing Rust SSN redaction
							'1': '82500.00',
							'2': '11000.00',
							'13.retirement_plan': 'true',
							'13.statutory_employee': 'false',
							'13.third_party_sick_pay': 'false',
							'14': 'VPDI 1250.50'
						}
					}
				],
				facts: {}
			}),
			'```'
		].join('\n');

		await aiRegion.locator('#ai-paste-json').fill(draftJson);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft' }).click();

		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await expect(review).toBeVisible();
		await expect(review.getByLabel('Validation notices')).toContainText('Stripped SSN');
		await expect(review.getByLabel('w2 box c', { exact: true })).toHaveValue(
			'Synthetic Acme Corp [SSN-REDACTED]'
		);
		await expect(review.getByLabel('w2 box 1', { exact: true })).toHaveValue('82500.00');
		await expect(review.getByLabel('w2 box 13.retirement', { exact: true })).toHaveValue('true');
		await expect(review.getByLabel('w2 box 14.0.label', { exact: true })).toHaveValue('VPDI');
		await expect(review.getByLabel('w2 box 14.0.amount', { exact: true })).toHaveValue('1250.50');

		await review.getByRole('button', { name: 'Save', exact: true }).click();
		await expect(aiRegion.getByText('Applied 1 document(s) and 0 fact(s) to your return.')).toBeVisible();

		// Confirm live refund/owed meter updated from applied $82,500 W-2 & $11,000 withholding.
		await expect.poll(async () => (await driver.call<Summary>('get_summary')).jurisdictions.find((j) => j.id === 'us')?.total_tax).toBeTruthy();
		await expect(page.locator('header.top-bar')).toContainText(/(US|Federal)\s+(Refund|Owed|Balanced):\s*\$/i);
	});

	test('Mobile <= 768px shell renders MobileNavBar, 44px touch targets, Sections drawer, and zero horizontal overflow', async ({ page }) => {
		await page.setViewportSize({ width: 390, height: 844 });
		await page.goto('/');
		await page.getByRole('button', { name: 'Start 2025 Return' }).click();

		const mobileNav = page.getByRole('navigation', { name: 'Mobile Navigation' });
		await expect(mobileNav).toBeVisible();

		const tabLabels = ['Interview', 'Documents', 'Forms', 'Review', 'Export'];
		for (const label of tabLabels) {
			const btn = mobileNav.getByRole('button', { name: new RegExp(`^${label}`) });
			await expect(btn).toBeVisible();
			const box = await btn.boundingBox();
			expect(box, `Bounding box for ${label}`).not.toBeNull();
			expect(box!.height).toBeGreaterThanOrEqual(44);
			expect(box!.width).toBeGreaterThanOrEqual(44);
		}

		// No horizontal overflow on mobile viewport.
		const overflow = await page.evaluate(() => ({
			scrollWidth: document.documentElement.scrollWidth,
			innerWidth: window.innerWidth
		}));
		expect(overflow.scrollWidth).toBeLessThanOrEqual(overflow.innerWidth);

		// Navigate across tabs via MobileNavBar and verify aria-current="page".
		await mobileNav.getByRole('button', { name: /^Documents/ }).click();
		await expect(mobileNav.getByRole('button', { name: /^Documents/ })).toHaveAttribute('aria-current', 'page');
		await expect(page.getByRole('heading', { name: 'Income Documents' })).toBeVisible();
		await expect(page.getByRole('navigation', { name: 'Tax Documents Sections' })).toHaveCount(0);

		const menuBtn = page.getByRole('button', { name: 'Menu / Sections' });
		await expect(menuBtn).toBeVisible();
		const menuBox = await menuBtn.boundingBox();
		expect(menuBox!.height).toBeGreaterThanOrEqual(44);

		// Mobile Sections drawer provides the single sub-navigation for both Tax Documents and Guided Interview.
		await menuBtn.click();
		let sidebar = page.locator('aside.app-sidebar.mobile-open');
		await expect(sidebar).toBeVisible();
		await sidebar.getByRole('button', { name: 'AI & File Imports', exact: true }).click();
		await expect(page.locator('aside.app-sidebar.mobile-open')).toHaveCount(0);
		await expect(page.getByLabel('AI Document Intake (BYOA)')).toBeVisible();

		await mobileNav.getByRole('button', { name: /^Forms/ }).click();
		await expect(mobileNav.getByRole('button', { name: /^Forms/ })).toHaveAttribute('aria-current', 'page');

		// Open mobile Sections drawer from TopBar and select an interview stage inside it.
		await menuBtn.click();
		sidebar = page.locator('aside.app-sidebar.mobile-open');
		await expect(sidebar).toBeVisible();
		await sidebar.getByRole('button', { name: 'Wages & Income', exact: true }).click();
		await expect(page.locator('aside.app-sidebar.mobile-open')).toHaveCount(0);
		await expect(mobileNav.getByRole('button', { name: /^Interview/ })).toHaveAttribute('aria-current', 'page');
	});

	test('State blank cache UI in ExportView lists uncached IL blank and downloads/verifies SHA-256', async ({ page }) => {
		await page.goto('/');
		await page.getByLabel('Search state jurisdictions').fill('Illinois');
		await page.locator('#jur-il').check();
		await page.getByRole('button', { name: 'Start 2025 Return' }).click();
		await expect(page.locator('.interview-sidebar')).toBeVisible();

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
		const blanksCard = page.getByRole('region', { name: 'Official State Blank PDFs (On-Demand Cache)' });
		await expect(blanksCard).toBeVisible();

		const ilItem = blanksCard.locator('.blank-item').filter({ hasText: 'ildor.il1040.2025.pdf' });
		await expect(ilItem).toBeVisible();
		await expect(ilItem.getByText('Not downloaded')).toBeVisible();

		await ilItem.getByRole('button', { name: 'Download & Verify' }).click();
		await expect(ilItem.getByText('Verified SHA-256')).toBeVisible();
	});

	test('Bytes-based .t4a save, passphrase unlock reopen, and PDF bytes download roundtrip through real Rust session', async ({
		page,
		driver,
		browser,
		baseURL
	}) => {
		await start(page);
		await answer(page, 'us.taxpayer.dob', '1988-04-12');
		for (const [id, value] of Object.entries({
			'us.filing_status': 'single',
			'us.taxpayer.marital_status_dec31': 'never_married',
			'us.taxpayer.ssn_valid_for_employment': true,
			'us.eic.opt_out': true,
			'ca.health_coverage.full_year': true
		})) {
			await driver.call('set_fact', { id, value });
		}

		await page.getByRole('button', { name: 'Save return', exact: true }).click();
		await expect(page.getByRole('button', { name: /Download \.t4a file/i })).toHaveCount(0);
		await page.getByLabel('Lock this file with a passphrase', { exact: true }).check();
		await page.getByLabel('Passphrase', { exact: true }).fill('mobile-bytes-passphrase');
		await page.getByLabel('Confirm passphrase', { exact: true }).fill('mobile-bytes-passphrase');

		driver.failSaveDialog = true;
		const [t4aDownload] = await Promise.all([
			page.waitForEvent('download'),
			page.getByRole('button', { name: 'Choose file and save', exact: true }).click()
		]);
		const t4aPath = join(driver.directory, 'mobile-return-2025.t4a');
		await t4aDownload.saveAs(t4aPath);
		await expect(page.getByRole('dialog')).toHaveCount(0);

		const { Driver } = await import('./driver.js');
		const fresh = new Driver(driver.directory);
		const context = await browser.newContext({ baseURL, acceptDownloads: true });
		try {
			const reopened = await context.newPage();
			await fresh.install(reopened);
			await reopened.goto('/');

			await reopened.getByLabel('Choose .t4a file from device').setInputFiles(t4aPath);
			const unlockDialog = reopened.getByRole('dialog', { name: 'Unlock encrypted return' });
			await expect(unlockDialog).toBeVisible();

			await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('wrong-passphrase');
			await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
			await expect(unlockDialog.getByRole('alert')).toBeVisible();

			await unlockDialog.getByLabel('Passphrase', { exact: true }).fill('mobile-bytes-passphrase');
			await unlockDialog.getByRole('button', { name: 'Unlock and open' }).click();
			await expect(unlockDialog).toHaveCount(0);
			await expect(reopened.locator('.interview-sidebar')).toBeVisible();
			await expect(reopened.locator('[id="input-us.taxpayer.dob"]')).toHaveValue('04/12/1988');

			await reopened.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
			const [pdfDownload] = await Promise.all([
				reopened.waitForEvent('download'),
				reopened.getByRole('button', { name: 'Download / Share PDF Package', exact: true }).click()
			]);
			const pdfPath = join(driver.directory, 'mobile-package.pdf');
			await pdfDownload.saveAs(pdfPath);
			const pdfBytes = await readFile(pdfPath);
			expect(pdfBytes.subarray(0, 5).toString()).toBe('%PDF-');
		} finally {
			await context.close();
			await fresh.close();
		}
	});
});
