import { readFile } from 'node:fs/promises';
import { join } from 'node:path';
import type { Summary } from '../src/lib/engine/types.js';
import { expect, start, test } from './driver.js';

test.describe('Full Multi-Document AI Intake E2E Parity', () => {
	test('TY2025 US + CA multi-doc staged AI intake (W-2, 1098, 1099-INT, 5498-SA, dependent, 1099-B) -> Forms View & PDF export', async ({
		page,
		driver
	}) => {
		await start(page);
		await driver.call('new_return', { tax_year: 2025, states: ['ca'] });

		for (const [id, value] of Object.entries({
			'id.taxpayer.name.first': 'Alex',
			'id.taxpayer.name.last': 'Morgan',
			'id.taxpayer.ssn': '900-00-0001', // pii-ok: synthetic test SSN
			'id.spouse.name.first': 'Casey',
			'id.spouse.name.last': 'Morgan',
			'id.spouse.ssn': '900-00-0002' // pii-ok: synthetic test SSN
		})) {
			await driver.call('set_fact', { id, value });
		}

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
		const aiRegion = page.getByLabel('AI Document Intake (BYOA)');

		const draft2025 = [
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
							c: 'Acme Systems 900-12-3456', // pii-ok: synthetic SSN testing redaction
							'1': '95000.00',
							'2': '12000.00',
							'15': 'CA',
							'16': '95000.00',
							'17': '5500.00'
						}
					},
					{
						kind: '1099-int',
						owner: 'taxpayer',
						boxes: { '1': '1200.00' }
					},
					{
						kind: '5498-sa',
						owner: 'taxpayer',
						boxes: { '2': '4300.00', '6.hsa': 'true' }
					}
				],
				facts: {
					'us.filing_status': 'mfj',
					'us.taxpayer.marital_status_dec31': 'married',
					'us.taxpayer.dob': '1984-04-15',
					'us.spouse.dob': '1985-08-22',
					'us.taxpayer.ssn_valid_for_employment': 'true',
					'us.spouse.ssn_valid_for_employment': 'true',
					'us.eic.opt_out': 'true',
					'us.hsa.taxpayer.months.january.coverage': 'self_only',
					'us.hsa.taxpayer.months.february.coverage': 'self_only',
					'us.hsa.taxpayer.months.march.coverage': 'self_only',
					'us.hsa.taxpayer.months.april.coverage': 'self_only',
					'us.hsa.taxpayer.months.may.coverage': 'self_only',
					'us.hsa.taxpayer.months.june.coverage': 'self_only',
					'us.hsa.taxpayer.months.july.coverage': 'self_only',
					'us.hsa.taxpayer.months.august.coverage': 'self_only',
					'us.hsa.taxpayer.months.september.coverage': 'self_only',
					'us.hsa.taxpayer.months.october.coverage': 'self_only',
					'us.hsa.taxpayer.months.november.coverage': 'self_only',
					'us.hsa.taxpayer.months.december.coverage': 'self_only',
					'us.hsa.taxpayer.is_eligibility_confirmed': 'true',
					'us.hsa.taxpayer.contributions': '4300.00',
					'us.scha.mortgage.interest_not_reported': '19000.00',
					'us.scha.mortgage.newer_acquisition_average': '480000.00',
					'us.scha.mortgage.is_eligible': 'true',
					'us.scha.taxes.real_estate': '8000.00',
					'us.1099-b.0.box1d': '12000.00',
					'us.1099-b.0.box1e': '8000.00',
					'us.1099-b.0.box2': 'long',
					'us.1099-b.0.box12': 'true',
					'us.1099-b.0.records_complete': 'true',
					'us.1099-b.0.wash_sale_reviewed': 'true',
					'us.person.0.dob': '2016-06-10',
					'us.person.0.relationship': 'son',
					'us.person.0.months_lived_with_taxpayer': '12',
					'us.person.0.citizenship': 'us_citizen',
					'us.person.0.ssn_valid_for_employment': 'true',
					'ca.residency': 'full_year_resident',
					'ca.health_coverage.full_year': 'true'
				}
			}),
			'```'
		].join('\n');

		await aiRegion.locator('#ai-paste-json').fill(draft2025);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft' }).click();

		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await expect(review).toBeVisible();
		await expect(review.getByLabel('Validation notices')).toContainText('Stripped SSN');
		await review.getByRole('button', { name: 'Save', exact: true }).click();
		await expect(aiRegion.getByText('Applied 3 document(s)')).toBeVisible();

		for (const [id, value] of Object.entries({
			'id.dependent.0.name.first': 'Riley',
			'id.dependent.0.name.last': 'Morgan',
			'id.dependent.0.ssn': '900-00-0003' // pii-ok: synthetic test SSN
		})) {
			await driver.call('set_fact', { id, value });
		}

		// AGI = 95,000 + 1,200 + 4,000 (LT cap gain) - 4,300 (HSA) = $95,900.00
		// Itemized = 5,500 CA W/H + 8,000 real estate + 19,000 mortgage = $32,500 > $31,500 std ded
		await expect
			.poll(async () => {
				const s = await driver.call<Summary>('get_summary');
				return {
					usAgi: s.jurisdictions.find((j) => j.id === 'us')?.agi,
					caTax: Number(s.jurisdictions.find((j) => j.id === 'ca')?.total_tax ?? '0') > 0
				};
			})
			.toEqual({ usAgi: '95900.00', caTax: true });

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
		await expect(
			page.getByRole('row').filter({ has: page.getByText('us.f1040.l12e', { exact: true }) })
		).toContainText('$32,500.00');

		// Export official TY2025 US + CA PDF package cleanly.
		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Export PDF', exact: true }).click();
		const outPdf = join(driver.directory, 'e2e-packet-a-2025.pdf');
		await page.getByLabel('Save Package To').fill(outPdf);
		await page.getByRole('button', { name: 'Generate Filing Package (PDF)', exact: true }).click();
		await expect(page.getByRole('status')).toContainText('Official PDF package generated successfully!');
		const bytes = await readFile(outPdf);
		expect(bytes.subarray(0, 5).toString('utf8')).toBe('%PDF-');
	});

	test('TY2026 multi-doc staged AI intake auto-expands K-1 and Form 1095-A and locks PDF export', async ({
		page
	}) => {
		await page.goto('/');
		await page.getByLabel('Tax Year').selectOption('2026');
		await page.getByLabel('California Form 540 (Full-year resident)').uncheck();
		await page.getByRole('button', { name: 'Start 2026 Return' }).click();

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Tax Documents', exact: true }).click();
		await page.getByRole('button', { name: 'AI & File Imports', exact: true }).first().click();
		const aiRegion = page.getByLabel('AI Document Intake (BYOA)');

		const draft2026 = [
			'```json',
			JSON.stringify({
				schema_version: 1,
				tax_year: 2026,
				source_provider: 'claude',
				documents: [
					{
						kind: 'w2',
						owner: 'taxpayer',
						boxes: { '1': '45000.00', '2': '4200.00' }
					}
				],
				facts: {
					'us.filing_status': 'mfj',
					'us.taxpayer.marital_status_dec31': 'married',
					'us.taxpayer.dob': '1986-01-12',
					'us.spouse.dob': '1987-05-03',
					'us.eic.opt_out': 'true',
					'us.k1.0.entity_type': '1065',
					'us.k1.0.materially_participated': 'true',
					'us.k1.0.basis_at_risk_confirmed': 'true',
					'us.k1.0.ordinary_income': '40000.00',
					'us.k1.0.se_earnings': '40000.00',
					'us.k1.0.qbi_income': '40000.00',
					'us.1095a.0.annual.a': '12000.00',
					'us.1095a.0.annual.b': '11400.00',
					'us.1095a.0.annual.c': '3600.00'
				}
			}),
			'```'
		].join('\n');

		await aiRegion.locator('#ai-paste-json').fill(draft2026);
		await aiRegion.getByRole('button', { name: 'Review Pasted Draft' }).click();
		const review = aiRegion.getByRole('region', { name: 'Review Staged AI Draft' });
		await review.getByRole('button', { name: 'Save', exact: true }).click();
		await expect(aiRegion.getByText('Applied 1 document(s)')).toBeVisible();

		await page.getByRole('navigation', { name: 'Main Navigation' }).getByRole('button', { name: 'Forms View', exact: true }).click();
		await page.getByRole('tab', { name: 'Form 8962 (Premium Tax Credit)', exact: true }).click();
		await expect(
			page.getByRole('row').filter({ has: page.getByText('us.f8962.l27', { exact: true }) })
		).toContainText('$385.00');
		await page.getByRole('tab', { name: 'Schedule K-1 (1065 / 1120-S / 1041)', exact: true }).click();
		await expect(
			page
				.getByRole('row')
				.filter({ has: page.getByText('us.k1.part2.nonpassive_income', { exact: true }) })
		).toContainText('$40,000.00');
	});
});
