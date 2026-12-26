import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import {
	getChromiumLaunchOptions,
	getDaemonSpawnOptions,
	getHiddenSpawnOptions,
	safeChromiumExecutablePath
} from '../../../scripts/uxaudit_driver.mjs';
import {
	analyzeDomProbe,
	checkAuditCoverage,
	detectDuplicateLabels,
	detectJargonWithoutHelp,
	detectRawFactIds,
	detectRepeatedDiagnostics,
	detectUnhelpfulHelp,
	isBoilerplateHelpText,
	summarizeAxeViolations
} from '../../../scripts/uxaudit_probe.mjs';

describe('uxaudit probe detectors', () => {
	it('flags leaked dot-separated fact IDs and snake_case tokens while ignoring normal copy', () => {
		const leaks = detectRawFactIds([
			'Did you live apart? (us.spouse.lived_apart_all_year)',
			'marital_status_dec31 missing on Schedule 1-A',
			'Form 1040-X and W-2 wages updated cleanly',
			'See https://www.irs.gov/forms/form_1040 for instructions'
		]);
		const tokens = leaks.map((l) => l.token);
		expect(tokens).toContain('us.spouse.lived_apart_all_year');
		expect(tokens).toContain('marital_status_dec31');
		expect(tokens).not.toContain('Form 1040-X');
		expect(tokens).not.toContain('form_1040');
	});

	it('detects duplicate visible question labels on a single screen', () => {
		const dups = detectDuplicateLabels([
			"Spouse's date of death",
			'Date of birth',
			"Spouse's date of death"
		]);
		expect(dups).toEqual([{ label: "Spouse's date of death", count: 2 }]);
	});

	it('detects repeated diagnostic messages', () => {
		const repeated = detectRepeatedDiagnostics([
			'California filing status missing',
			'Federal filing status missing',
			'California filing status missing'
		]);
		expect(repeated).toEqual([{ message: 'California filing status missing', count: 2 }]);
	});

	it('emits autoFlags when DOM probe has overflow, duplicate labels, or raw leaks', () => {
		const analyzed = analyzeDomProbe(
			{
				viewport: { width: 390, height: 844 },
				horizontalOverflowPx: 24,
				demoPillVisible: false,
				visibleHeadings: ['Life Events'],
				questionLabels: ['Date of death', 'Date of death', 'us.taxpayer.ssn'],
				helpTexts: [],
				diagnostics: [],
				placeholderTexts: [],
				clippedElements: [],
				overlappingInteractive: []
			},
			{ pageErrors: [], consoleErrors: [] }
		);
		expect(analyzed.autoFlags.some((f) => f.includes('horizontalOverflow(24px)'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('duplicateLabels'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('rawFactIdLeaks'))).toBe(true);
	});

	it('emits UI Guidelines warnings when stretched inputs/buttons, mismatched grids, or mid-page Back buttons occur', () => {
		const analyzed = analyzeDomProbe(
			{
				viewport: { width: 1480, height: 960 },
				horizontalOverflowPx: 0,
				demoPillVisible: false,
				visibleHeadings: ['Business list'],
				questionLabels: [],
				helpTexts: [],
				diagnostics: [],
				placeholderTexts: [],
				clippedElements: [],
				overlappingInteractive: [],
				stretchedInputs: [
					{
						label: 'Principal business code (Line B, 6-digit NAICS)',
						width: 740,
						containerWidth: 760,
						ratio: 0.97,
						kind: 'compact-field-stretched'
					}
				],
				stretchedButtons: [
					{
						label: 'Add another business',
						width: 740,
						containerWidth: 760,
						ratio: 0.97
					}
				],
				mismatchedQuestionGrids: [
					{
						questionId: 'q-us.schc.0.gross_receipts',
						span: 4,
						parentColumns: 3,
						parentClass: 'business-section-grid'
					}
				],
				misalignedQuestionRowTops: [
					{
						parentClass: 'business-section-grid',
						aId: 'q-us.schc.0.l0.business.activity',
						bId: 'q-us.schc.0.l0.business.code',
						topDiffPx: 38
					}
				],
				midPageBackButtons: [
					{
						backLabel: 'Back to topics',
						bannerHeading: 'Wages & Income'
					}
				]
			},
			{ pageErrors: [], consoleErrors: [] }
		);
		expect(analyzed.autoFlags.some((f) => f.includes('mismatchedQuestionGrids(1)'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('misalignedQuestionRowTops(1)'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('stretchedInputs(1'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('stretchedButtons(1'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('midPageBackButtons(1)'))).toBe(true);
	});

	it('detects IRS/tax jargon without help and emits advisory uxSignals without polluting autoFlags', () => {
		const jargon = detectJargonWithoutHelp([
			{ label: 'Did you elect ADS eligibility?', hasHelp: false },
			{ label: 'Form 8863 tuition paid', hasHelp: true },
			{ label: 'Street address', hasHelp: false }
		]);
		expect(jargon).toEqual([{ label: 'Did you elect ADS eligibility?', term: 'ADS' }]);

		const axeSummary = summarizeAxeViolations({
			violations: [
				{
					id: 'color-contrast',
					impact: 'serious',
					help: 'Elements must meet minimum color contrast ratio thresholds',
					nodes: [{ target: ['.muted-note'] }]
				},
				{
					id: 'label',
					impact: 'critical',
					help: 'Form elements must have labels',
					nodes: [{ target: ['#anon'] }]
				}
			]
		});
		expect(axeSummary.total).toBe(2);
		expect(axeSummary.critical).toBe(1);
		expect(axeSummary.serious).toBe(1);

		const analyzed = analyzeDomProbe(
			{
				viewport: { width: 1480, height: 960 },
				horizontalOverflowPx: 0,
				demoPillVisible: false,
				visibleHeadings: [],
				questionLabels: [],
				helpTexts: [],
				diagnostics: [],
				placeholderTexts: [],
				clippedElements: [],
				overlappingInteractive: [],
				nestedBorderedCards: [{ outer: 'card', inner: 'panel' }],
				badgeSoupContainers: [{ container: 'section', count: 6 }],
				placeholderOnlyInputs: [{ placeholder: 'Enter note', id: 'note' }],
				questionHelpCoverage: [{ label: 'Did you elect ADS eligibility?', hasHelp: false }]
			},
			{ pageErrors: [], consoleErrors: [], axeSummary }
		);
		expect(analyzed.autoFlags).toEqual([]);
		expect(analyzed.uxSignals).toEqual([
			'nestedBorderedCards(1)',
			'badgeSoupContainers(1)',
			'placeholderOnlyInputs(1)',
			'jargonWithoutHelp(ADS)',
			'axe(total=2, crit=1, ser=1, mod=0)'
		]);
	});

	it('detects unloaded design fonts, monospace/non-tabular currency, noisy row deletes, and >=800 headings', () => {
		const analyzed = analyzeDomProbe(
			{
				viewport: { width: 1480, height: 960 },
				horizontalOverflowPx: 0,
				demoPillVisible: false,
				visibleHeadings: ['Computed Form Lines'],
				questionLabels: [],
				helpTexts: [],
				diagnostics: [],
				placeholderTexts: [],
				clippedElements: [],
				overlappingInteractive: [],
				loadedFontFamilies: ['Segoe UI'],
				unloadedDesignFonts: ['Inter Variable'],
				monospaceCurrencyNodes: [
					{ cls: 'line-amount', text: '$1,234.00', reason: 'monospace-currency' },
					{ cls: 'kpi-val', text: '12', reason: 'missing-tabular-nums' }
				],
				noisyRowDestructiveButtons: [{ label: 'Delete', backgroundColor: 'rgb(254, 242, 242)' }],
				heavyHeadingWeights: [{ text: 'Computed Form Lines', fontWeight: 800 }]
			},
			{ pageErrors: [], consoleErrors: [] }
		);
		expect(analyzed.autoFlags.some((f) => f.includes('unloadedDesignFonts(Inter Variable)'))).toBe(true);
		expect(analyzed.autoFlags.some((f) => f.includes('currencyTypography(2:'))).toBe(true);
		expect(analyzed.uxSignals).toContain('noisyRowDestructiveButtons(1)');
		expect(analyzed.uxSignals).toContain('heavyHeadingWeights(1)');
	});
});

describe('independent uxaudit skill mirror parity', () => {
	it('keeps .claude/skills/uxaudit and .agents/skills/uxaudit identical', () => {
		const repoRoot = resolve(process.cwd(), '..');
		for (const rel of [
			'SKILL.md',
			'references/anti_ai_slop_and_craft.md',
			'references/human_ux_and_forms.md'
		]) {
			const claude = readFileSync(resolve(repoRoot, '.claude/skills/uxaudit', rel), 'utf8');
			const agents = readFileSync(resolve(repoRoot, '.agents/skills/uxaudit', rel), 'utf8');
			expect(agents, `${rel} should match across .claude and .agents`).toBe(claude);
		}
	});
});

describe('uxaudit coverage checker', () => {
	const manifest = {
		screens: [
			{ id: '01_welcome_ty2025' },
			{ id: '02_welcome_ty2026' },
			{ id: '03_personal_step1_about_you' }
		]
	};

	it('passes when every manifest screen has a non-empty graded section and counts severities', () => {
		const report = [
			'### 01_welcome_ty2025',
			'Pass: Clean hierarchy, clear Start 2025 Return CTA. 🔵 Minor microcopy note.',
			'',
			'### 02_welcome_ty2026',
			'Warn: 🟡 Year preview banner could clarify PDF export gating earlier.',
			'',
			'### 03_personal_step1_about_you',
			'Pass: Clean fields and readable helper copy.'
		].join('\n');

		const res = checkAuditCoverage(manifest, report);
		expect(res.ok).toBe(true);
		expect(res.coveredIds).toHaveLength(3);
		expect(res.missingIds).toEqual([]);
		expect(res.emptyIds).toEqual([]);
		expect(res.severityCounts).toEqual({
			blocker: 0,
			broken: 0,
			confusing: 1,
			polish: 1
		});
	});

	it('fails when any manifest screen is omitted or placeholder-only', () => {
		const report = [
			'### 01_welcome_ty2025',
			'Pass: Inspected screenshot; clear cards and no horizontal overflow.',
			'',
			'### 02_welcome_ty2026',
			'TODO'
		].join('\n');

		const res = checkAuditCoverage(manifest, report);
		expect(res.ok).toBe(false);
		expect(res.missingIds).toEqual(['03_personal_step1_about_you']);
		expect(res.emptyIds).toEqual(['02_welcome_ty2026']);
	});
});

describe('uxaudit Windows background process hiding', () => {
	it('enforces windowsHide: true on child process spawn options', () => {
		expect(getHiddenSpawnOptions({ cwd: '/tmp' })).toEqual({ cwd: '/tmp', windowsHide: true });
		expect(getHiddenSpawnOptions({ cwd: '/tmp', windowsHide: false })).toEqual({
			cwd: '/tmp',
			windowsHide: true
		});
		expect(getDaemonSpawnOptions('/repo')).toEqual({
			cwd: '/repo',
			detached: true,
			stdio: 'ignore',
			windowsHide: true
		});
	});

	it('uses GUI chromium channel on Windows headless runs when available', () => {
		expect(
			getChromiumLaunchOptions({
				headed: false,
				args: ['--remote-debugging-port=9222'],
				platform: 'win32',
				executablePath: 'C:\\chrome.exe',
				hasExecutable: () => true
			})
		).toEqual({
			headless: true,
			args: ['--remote-debugging-port=9222'],
			channel: 'chromium'
		});

		const missingExe = getChromiumLaunchOptions({
			headed: false,
			platform: 'win32',
			executablePath: 'C:\\missing.exe',
			hasExecutable: () => false
		});
		expect(missingExe).toEqual({ headless: true });
		expect('channel' in missingExe).toBe(false);

		const headedWin = getChromiumLaunchOptions({
			headed: true,
			platform: 'win32',
			executablePath: 'C:\\chrome.exe',
			hasExecutable: () => true
		});
		expect(headedWin).toEqual({ headless: false });
		expect('channel' in headedWin).toBe(false);

		const linuxHeadless = getChromiumLaunchOptions({
			headed: false,
			platform: 'linux',
			executablePath: '/usr/bin/chrome',
			hasExecutable: () => true
		});
		expect(linuxHeadless).toEqual({ headless: true });
		expect('channel' in linuxHeadless).toBe(false);
	});

	it('safely returns null if executablePath lookup throws', () => {
		expect(safeChromiumExecutablePath({ executablePath: () => 'C:\\chrome.exe' })).toBe(
			'C:\\chrome.exe'
		);
		expect(
			safeChromiumExecutablePath({
				executablePath: () => {
					throw new Error('not installed');
				}
			})
		).toBeNull();
	});

	it('guards uxaudit scripts against unhidden spawns or raw chromium.launch calls', () => {
		const scriptsDir = resolve(process.cwd(), 'scripts');
		const browserSrc = readFileSync(resolve(scriptsDir, 'uxaudit_browser.mjs'), 'utf8');
		const sweepSrc = readFileSync(resolve(scriptsDir, 'uxaudit_sweep.mjs'), 'utf8');
		const driverSrc = readFileSync(resolve(scriptsDir, 'uxaudit_driver.mjs'), 'utf8');

		expect(browserSrc).toContain('getDaemonSpawnOptions(');
		expect(browserSrc).toContain('getChromiumLaunchOptions(');
		expect(browserSrc).not.toContain('chromium.launch({');

		expect(sweepSrc).toContain('getChromiumLaunchOptions(');
		expect(sweepSrc).not.toContain('chromium.launch({');

		const spawnCalls = driverSrc.match(/\b(?:spawn|execFileAsync)\([\s\S]*?\);/g) ?? [];
		expect(spawnCalls.length).toBeGreaterThanOrEqual(5);
		for (const call of spawnCalls) {
			expect(
				call.includes('getHiddenSpawnOptions(') || call.includes('windowsHide: true'),
				`Expected hidden spawn options in:\n${call}`
			).toBe(true);
		}
	});

	it('flags boilerplate, empty, citation-only, and label-echoing (i) help popovers as unhelpfulHelp autoFlags', () => {
		expect(isBoilerplateHelpText('California return input. See FTB 540 Booklet (2025).')).toBe(true);
		expect(isBoilerplateHelpText('New York return input. See Form IT-201 (2025).')).toBe(true);
		expect(isBoilerplateHelpText('Enter this value if it applies to your 2025 return. See Pub 17.')).toBe(true);
		expect(isBoilerplateHelpText('Enter scha. Use the cited instructions to establish eligibility; amounts are dollars.')).toBe(true);
		expect(isBoilerplateHelpText('See IRS Pub. 526.')).toBe(true);
		expect(isBoilerplateHelpText('Source: FTB 540 Booklet')).toBe(true);
		expect(isBoilerplateHelpText('')).toBe(true);
		expect(isBoilerplateHelpText('Too short')).toBe(true);
		expect(isBoilerplateHelpText('California use tax', 'California use tax')).toBe(true);
		expect(
			isBoilerplateHelpText(
				'California use tax applies only to physical items bought out-of-state without California sales tax.',
				'California use tax'
			)
		).toBe(false);

		const found = detectUnhelpfulHelp([
			{
				label: 'Number of qualifying California dependents',
				helpText: 'California return input. See FTB 540 Booklet (2025) pp.12-21, Form 540 lines 6-115.'
			},
			{
				label: 'California use tax',
				helpText: 'California use tax'
			},
			{
				label: 'Empty trigger',
				helpText: ''
			},
			{
				label: 'Valid field',
				helpText: 'Enter the total wages printed in Box 1 of your W-2 form.'
			}
		]);
		expect(found.map((f) => `${f.label}:${f.reason}`)).toEqual([
			'Number of qualifying California dependents:boilerplate',
			'California use tax:echoes-label',
			'Empty trigger:empty'
		]);

		const analyzed = analyzeDomProbe(
			{
				viewport: { width: 1480, height: 960 },
				horizontalOverflowPx: 0,
				demoPillVisible: false,
				visibleHeadings: ['California State Return'],
				questionLabels: ['Number of qualifying California dependents'],
				helpTriggerAudit: [
					{
						label: 'Number of qualifying California dependents',
						helpText: 'California return input. See FTB 540 Booklet (2025) pp.12-21.'
					}
				],
				questionHelpCoverage: [
					{
						label: 'Number of qualifying California dependents',
						hasHelp: false
					}
				]
			},
			{ pageErrors: [], consoleErrors: [] }
		);
		expect(analyzed.unhelpfulHelp.length).toBe(1);
		expect(analyzed.autoFlags.some((f) => f.includes('unhelpfulHelp(1'))).toBe(true);
	});
});
