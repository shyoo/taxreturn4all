import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const LIB_DIR = resolve(import.meta.dirname, '..');

function collectSvelteFiles(dir: string): string[] {
	const results: string[] = [];
	for (const entry of readdirSync(dir)) {
		const full = join(dir, entry);
		const st = statSync(full);
		if (st.isDirectory()) {
			results.push(...collectSvelteFiles(full));
		} else if (entry.endsWith('.svelte')) {
			results.push(full);
		}
	}
	return results;
}

/**
 * Extracts CSS classes defined with `repeat(auto-fit|auto-fill, ...)` inside a Svelte `<style>` block.
 */
function autoFitGridClasses(source: string): string[] {
	const styleMatch = /<style[^>]*>([\s\S]*?)<\/style>/i.exec(source);
	if (!styleMatch) return [];
	const css = styleMatch[1];
	const classes: string[] = [];
	const ruleRe = /([^{}]+)\{([^{}]+)\}/g;
	let m: RegExpExecArray | null;
	while ((m = ruleRe.exec(css)) !== null) {
		if (!/grid-template-columns\s*:\s*repeat\(\s*auto-(?:fit|fill)\b/i.test(m[2])) continue;
		const selectorMatches = m[1].matchAll(/\.([a-zA-Z0-9_-]+)/g);
		for (const sm of selectorMatches) {
			classes.push(sm[1]);
		}
	}
	return classes;
}

/**
 * Yields every `<button …>…</button>` with its raw attribute text and inner markup. Attribute
 * scanning tracks `{…}` depth so arrow functions (`onclick={() => …}`) do not end the tag early.
 */
function buttonsIn(source: string): { attrs: string; inner: string; line: number }[] {
	const out: { attrs: string; inner: string; line: number }[] = [];
	let from = 0;
	for (;;) {
		const start = source.indexOf('<button', from);
		if (start < 0) break;
		let i = start + '<button'.length;
		let depth = 0;
		for (; i < source.length; i++) {
			const ch = source[i];
			if (ch === '{') depth++;
			else if (ch === '}') depth--;
			else if (ch === '>' && depth === 0) break;
		}
		const close = source.indexOf('</button>', i);
		if (close < 0) break;
		out.push({
			attrs: source.slice(start + '<button'.length, i),
			inner: source.slice(i + 1, close),
			line: source.slice(0, start).split('\n').length
		});
		from = close + '</button>'.length;
	}
	return out;
}

describe('docs/UI_GUIDELINES.md static structural guardrails', () => {
	const svelteFiles = collectSvelteFiles(LIB_DIR);

	it('Add record actions in guided topics and hubs open a modal or dedicated page, never an inline editor (Rule 4b)', () => {
		// Multi-section guided pages (components/guided/*, TopicHub, IncomeHub) are where an inline
		// editor lands "in the middle of the page". RepeatGroupList (a dedicated step's main content)
		// is the one sanctioned tab-panel pattern and lives outside this scope.
		const scoped = svelteFiles.filter(
			(f) => /[\\/]guided[\\/]/.test(f) || /[\\/](TopicHub|IncomeHub)\.svelte$/.test(f)
		);
		expect(scoped.length, 'guided topic components must exist for this guard to mean anything').toBeGreaterThan(3);
		const violations: string[] = [];
		for (const file of scoped) {
			const src = readFileSync(file, 'utf8');
			const rel = relative(LIB_DIR, file);
			if (/class="[^"]*\btab-add-btn\b/.test(src)) {
				violations.push(
					`${rel}: a [+] add button inside a record tablist expands each new record inline; list saved records and open the editor in a modal`
				);
			}
			for (const { attrs, inner, line } of buttonsIn(src)) {
				const text = `${inner.replace(/<[^>]+>/g, ' ')} ${/aria-label=(?:"([^"]*)"|\{`([^`]*)`\})/.exec(attrs)?.slice(1).join(' ') ?? ''}`;
				if (!/(^|[\s'"`{>])\+?\s*Add\b/.test(text)) continue;
				const opensDialog = /aria-haspopup="dialog"/.test(attrs);
				const navigates = /onclick=\{[\s\S]*appState\.open[A-Z]\w*\(/.test(attrs);
				if (!opensDialog && !navigates) {
					violations.push(
						`${rel}:${line}: "${text.replace(/\s+/g, ' ').trim().slice(0, 60)}" must open a modal (aria-haspopup="dialog") or navigate to a dedicated page (appState.open…), not expand an editor inline`
					);
				}
			}
		}
		expect(
			violations,
			`UI Guidelines Rule 4b violation — no inline expansion for adding/editing records:\n${violations.join('\n')}`
		).toEqual([]);
	});

	it('forbids wrapping 12-column QuestionRenderer inside repeat(auto-fit/auto-fill) grids (Rule 1)', () => {
		const violations: string[] = [];

		for (const file of svelteFiles) {
			const src = readFileSync(file, 'utf8');
			if (!src.includes('<QuestionRenderer')) continue;
			const autoClasses = autoFitGridClasses(src);
			for (const cls of autoClasses) {
				// Find opening elements using this class and check if <QuestionRenderer appears before its close
				const openRe = new RegExp(
					`class="[^"]*\\b${cls}\\b[^"]*"[^>]*>[\\s\\S]{0,400}<QuestionRenderer`,
					'm'
				);
				if (openRe.test(src)) {
					violations.push(
						`${relative(LIB_DIR, file)}: .${cls} uses repeat(auto-fit/auto-fill) around <QuestionRenderer>. ` +
							`QuestionRenderer uses 12-column grid-column: span var(--q-span, 12); use grid-template-columns: repeat(12, minmax(0, 1fr)) instead.`
					);
				}
			}
		}

		expect(
			violations,
			`UI Guidelines Rule 1 violation — mismatched QuestionRenderer grid causes 100% stretched inputs:\n${violations.join('\n')}`
		).toEqual([]);
	});

	it('keeps bounded max-width rules on QuestionRenderer text and money inputs (Rule 1)', () => {
		const src = readFileSync(join(LIB_DIR, 'components', 'QuestionRenderer.svelte'), 'utf8');
		expect(src, 'QuestionRenderer .text-field must set a desktop max-width bound').toMatch(
			/\.text-field\s*\{[^}]*max-width\s*:/s
		);
		expect(src, 'QuestionRenderer money inputs must set a desktop max-width bound').toMatch(
			/\.money-input-container\)\s*\{[^}]*max-width\s*:/s
		);
		expect(src, 'QuestionRenderer short code text inputs must set a narrow max-width bound').toMatch(
			/\.text-field\.size-code\s*\{[^}]*max-width\s*:/s
		);
	});

	it('enforces flat underline tabs, compact [+] add button, and in-panel Remove in RepeatGroupList (Rules 1, 3, 6)', () => {
		const src = readFileSync(join(LIB_DIR, 'components', 'RepeatGroupList.svelte'), 'utf8');
		expect(src, 'RepeatGroupList must use ARIA role="tablist" for instance tabs').toContain(
			'role="tablist"'
		);
		expect(src, 'RepeatGroupList must use ARIA role="tab" on instance tab buttons').toContain(
			'role="tab"'
		);
		expect(src, 'RepeatGroupList add button must include Icon name="plus"').toContain(
			'<Icon name="plus"'
		);
		expect(src, 'RepeatGroupList remove button must include Icon name="trash"').toContain(
			'<Icon name="trash"'
		);

		// Remove button must NOT live inside .group-tablist
		const tablistMatch = /class="group-tablist"[\s\S]*?<\/div>/.exec(src);
		expect(tablistMatch).toBeTruthy();
		expect(
			tablistMatch?.[0],
			'Do not nest Remove buttons inside RepeatGroupList tabs (docs/UI_GUIDELINES.md Rule 3)'
		).not.toContain('btn-remove-entry');

		// .repeat-list flex-column must not contain a bare unclassed full-width Add button
		expect(src).not.toMatch(/<\/ul>\s*<button\s+type="button"\s+disabled=/);
	});

	it('hides parent hub overview banners when a topic detail form is open so Back stays top-anchored (Rule 4)', () => {
		const incomeSrc = readFileSync(join(LIB_DIR, 'components', 'IncomeHub.svelte'), 'utf8');
		const bannerIdx = incomeSrc.indexOf('class="hub-banner"');
		const guardIdx = incomeSrc.indexOf('{#if !appState.activeTopic}');
		expect(guardIdx, 'IncomeHub must gate .hub-banner behind !appState.activeTopic').toBeGreaterThan(-1);
		expect(
			guardIdx < bannerIdx,
			'IncomeHub .hub-banner must be hidden inside {#if !appState.activeTopic} so ← Back to topics stays at the top (docs/UI_GUIDELINES.md Rule 4)'
		).toBe(true);

		const topicSrc = readFileSync(join(LIB_DIR, 'components', 'TopicHub.svelte'), 'utf8');
		expect(
			topicSrc,
			'TopicHub must hide headerTitle banner when selectedBucket is open'
		).toContain('{#if headerTitle && !selectedBucket}');
	});

	it('top-aligns 12-column QuestionRenderer grids so below-control captions/errors never push sibling fields down', () => {
		const gridFiles = [
			'components/RepeatGroupList.svelte',
			'components/TopicHub.svelte',
			'components/PersonalWizard.svelte',
			'components/HealthCoverageStep.svelte',
			'views/InterviewView.svelte'
		];
		const violations: string[] = [];

		for (const rel of gridFiles) {
			const src = readFileSync(join(LIB_DIR, rel), 'utf8');
			const styleMatch = /<style[^>]*>([\s\S]*?)<\/style>/i.exec(src);
			if (!styleMatch) continue;
			const ruleRe = /([^{}]+)\{([^{}]+)\}/g;
			let m: RegExpExecArray | null;
			while ((m = ruleRe.exec(styleMatch[1])) !== null) {
				if (
					/grid-template-columns\s*:\s*repeat\(\s*12\s*,/i.test(m[2]) &&
					/align-items\s*:\s*(?:flex-)?end\b/i.test(m[2])
				) {
					violations.push(`${rel}: ${m[1].trim()} uses align-items: end on a 12-column QuestionRenderer grid`);
				}
			}
		}

		expect(
			violations,
			`Use align-items: start on 12-column QuestionRenderer grids so captions/errors on one field do not push sibling fields down:\n${violations.join('\n')}`
		).toEqual([]);

		const qrSrc = readFileSync(join(LIB_DIR, 'components', 'QuestionRenderer.svelte'), 'utf8');
		expect(qrSrc, '.question-card must not use justify-content: space-between').toMatch(
			/\.question-card\s*\{[^}]*justify-content\s*:\s*flex-start/s
		);
	});

	it('styles entered document and topic badges in green rather than action blue', () => {
		const incomeSrc = readFileSync(join(LIB_DIR, 'components', 'IncomeHub.svelte'), 'utf8');
		expect(incomeSrc).toMatch(/\.doc-count-pill\s*\{[^}]*background:\s*var\(--refund-bg\)[^}]*color:\s*var\(--refund\)/s);
		expect(incomeSrc).toMatch(/\.doc-summary-card\.has-docs\s*\{[^}]*border-color:\s*var\(--refund\)/s);

		const topicSrc = readFileSync(join(LIB_DIR, 'components', 'TopicHub.svelte'), 'utf8');
		expect(topicSrc).toMatch(/\.topic-badge\s*\{[^}]*background:\s*var\(--refund-bg\)[^}]*color:\s*var\(--refund\)/s);
		expect(topicSrc).toMatch(/\.topic-card\.active-topic\s*\{[^}]*border-color:\s*var\(--refund\)/s);
	});

	it('wires AttentionBanner and shared progress.ts attribution across every primary hub/view (Rule 5b)', () => {
		const viewFiles = [
			'components/TopicHub.svelte',
			'components/IncomeHub.svelte',
			'components/PersonalWizard.svelte',
			'views/DocumentsView.svelte'
		];
		for (const rel of viewFiles) {
			const src = readFileSync(join(LIB_DIR, rel), 'utf8');
			expect(src, `${rel} must render <AttentionBanner>`).toContain('<AttentionBanner');
		}

		const topicSrc = readFileSync(join(LIB_DIR, 'components', 'TopicHub.svelte'), 'utf8');
		expect(topicSrc, 'TopicHub must use topicBlockingDiagnostics from progress.ts').toContain(
			'topicBlockingDiagnostics'
		);
		expect(topicSrc, 'TopicHub must use stageAttentionItems from progress.ts').toContain(
			'stageAttentionItems'
		);
		expect(topicSrc, 'TopicHub must guard Not needed using canSkipTopic from progress.ts').toContain(
			'canSkipTopic'
		);

		const bannerSrc = readFileSync(join(LIB_DIR, 'components', 'AttentionBanner.svelte'), 'utf8');
		expect(
			bannerSrc,
			'AttentionBanner .btn-attention-action must define Civic Ledger secondary button styles (not rely on scoped .btn classes)'
		).toMatch(
			/\.btn-attention-action\s*\{[^}]*border-radius:\s*var\(--radius-md\)[^}]*border:\s*1px solid var\(--border-default\)[^}]*background:\s*var\(--bg-surface\)[^}]*font-size:\s*var\(--text-xs\)[^}]*font-weight:\s*600/s
		);
	});

	it('uses red --error tokens (not amber --owed) for needs-fix and attention UI (Rule 5b)', () => {
		const attentionFiles: Array<{ rel: string; selectors: string[] }> = [
			{
				rel: 'components/ProgressDot.svelte',
				selectors: [".progress-dot\\[data-progress='attention'\\]"]
			},
			{
				rel: 'components/AttentionBanner.svelte',
				selectors: ['\\.stage-attention-banner']
			},
			{
				rel: 'components/QuestionRenderer.svelte',
				selectors: ['\\.question-card\\.has-attention', '\\.question-attention']
			},
			{
				rel: 'components/TopicHub.svelte',
				selectors: ['\\.topic-card\\.has-attention', '\\.topic-attention', '\\.topic-badge-attention']
			},
			{
				rel: 'views/DocumentsView.svelte',
				selectors: [
					'\\.added-doc-card\\.has-attention',
					'\\.doc-attention-line',
					'\\.doc-attention-banner',
					'\\.doc-attention-title',
					':global\\(\\.paper-w2-card \\.box-attention\\)'
				]
			},
			{
				rel: 'components/guided/CapitalSaleDialog.svelte',
				selectors: ['\\.dialog-attention-banner', '\\.dialog-error', '\\.attestation-block\\.is-attention']
			},
			{
				rel: 'components/guided/InvestmentsTopic.svelte',
				selectors: ['\\.sale-row\\.has-attention', '\\.sale-row-warn', '\\.callout-error']
			},
			{
				rel: 'components/guided/ScheduleATopic.svelte',
				selectors: [
					'\\.substep\\.has-attention',
					'\\.transfer-callout\\.is-attention',
					'\\.compact-row\\.has-attention'
				]
			},
			{
				rel: 'components/guided/ForeignTaxTopic.svelte',
				selectors: ['\\.status-warn']
			},
			{
				rel: 'components/guided/YesNoGate.svelte',
				selectors: ['\\.yesno-gate\\.is-invalid \\.gate-question']
			}
		];

		const violations: string[] = [];
		for (const { rel, selectors } of attentionFiles) {
			const src = readFileSync(join(LIB_DIR, rel), 'utf8');
			for (const sel of selectors) {
				const re = new RegExp(`${sel}\\s*\\{([^}]*)\\}`, 's');
				const m = re.exec(src);
				if (!m) {
					violations.push(`${rel}: missing rule matching ${sel}`);
					continue;
				}
				if (/var\(--owed/.test(m[1])) {
					violations.push(`${rel}: ${sel} must use var(--error*), not var(--owed*)`);
				}
				if (!/var\(--error/.test(m[1])) {
					violations.push(`${rel}: ${sel} must reference var(--error*) for red needs-fix highlighting`);
				}
			}
		}

		const moneySrc = readFileSync(join(LIB_DIR, 'components', 'MoneyInput.svelte'), 'utf8');
		expect(moneySrc, 'MoneyInput must expose invalid prop with aria-invalid').toContain('aria-invalid=');
		expect(moneySrc, 'MoneyInput must style .input-wrapper.invalid with var(--error)').toMatch(
			/\.input-wrapper\.invalid\s*\{[^}]*var\(--error\)/s
		);

		expect(
			violations,
			`Red needs-fix highlighting consistency violations:\n${violations.join('\n')}`
		).toEqual([]);
	});

	it('contains no third-party tax-software trademark references in app/src/ or README.md', () => {
		const trademarkPattern =
			/\b(?:turbotax|intuit|h&r\s*block|hrblock|taxact|freetaxusa|proconnect|lacerte)\b/i;
		const collectAll = (dir: string): string[] => {
			const out: string[] = [];
			for (const entry of readdirSync(dir)) {
				const full = join(dir, entry);
				if (statSync(full).isDirectory()) out.push(...collectAll(full));
				else if (/\.(?:svelte|ts|js|mjs|css|html)$/i.test(entry)) out.push(full);
			}
			return out;
		};
		const targets = [
			...collectAll(resolve(LIB_DIR, '..')).filter((file) => !file.endsWith('ui_guidelines.spec.ts')),
			resolve(LIB_DIR, '..', '..', '..', 'README.md')
		];
		const hits: string[] = [];
		for (const file of targets) {
			const lines = readFileSync(file, 'utf8').split(/\r?\n/);
			for (let i = 0; i < lines.length; i += 1) {
				const match = trademarkPattern.exec(lines[i]);
				if (match) {
					hits.push(`${file}:${i + 1}: matched "${match[0]}"`);
				}
			}
		}
		expect(hits, `Unexpected third-party tax-software trademarks:\n${hits.join('\n')}`).toEqual([]);
	});

	it('bundles offline variable fonts, keeps DESIGN.md tokens synced with tokens.css, and enforces calm button/row tiers', () => {
		const layoutSrc = readFileSync(resolve(LIB_DIR, '..', 'routes', '+layout.svelte'), 'utf8');
		expect(layoutSrc).toContain("import '@fontsource-variable/inter';");
		expect(layoutSrc).toContain("import '@fontsource-variable/jetbrains-mono';");

		const tokensSrc = readFileSync(join(LIB_DIR, 'styles', 'tokens.css'), 'utf8');
		expect(tokensSrc).toContain('"Inter Variable"');
		expect(tokensSrc).toContain('"JetBrains Mono Variable"');

		const designMd = readFileSync(resolve(LIB_DIR, '..', '..', '..', 'docs', 'DESIGN.md'), 'utf8');
		for (const token of ['--primary', '--text-muted', '--refund', '--owed', '--error']) {
			const tokenMatch = new RegExp(`${token}:\\s*(#[0-9a-f]{6})`, 'i').exec(tokensSrc);
			expect(tokenMatch, `Expected ${token} in tokens.css`).toBeTruthy();
			const hex = tokenMatch![1].toLowerCase();
			expect(
				designMd.toLowerCase().includes(hex),
				`docs/DESIGN.md drifted from tokens.css for ${token} (expected ${hex})`
			).toBe(true);
		}

		const docsSrc = readFileSync(join(LIB_DIR, 'views', 'DocumentsView.svelte'), 'utf8');
		expect(docsSrc).toMatch(/\.btn-delete-sm\s*\{[^}]*background:\s*transparent;/s);
		expect(docsSrc).toMatch(/\.btn-delete-sm:hover[^{]*\{[^}]*background:\s*var\(--error-bg\)/s);

		const topicSrc = readFileSync(join(LIB_DIR, 'components', 'TopicHub.svelte'), 'utf8');
		expect(topicSrc).toMatch(/\.btn-topic-skip-detail\s*\{[^}]*background:\s*transparent;/s);

		const exportSrc = readFileSync(join(LIB_DIR, 'views', 'ExportView.svelte'), 'utf8');
		expect(exportSrc).toMatch(
			/\.form-item\s*\{[^}]*background:\s*transparent;[^}]*border:\s*none;[^}]*border-bottom:\s*1px solid var\(--border-subtle\);/s
		);
	});

	it('hides InspectorPane and TopBar inspector toggle synchronously below 1280px via CSS media query', () => {
		const inspectorSrc = readFileSync(join(LIB_DIR, 'components', 'InspectorPane.svelte'), 'utf8');
		expect(inspectorSrc).toMatch(
			/@media\s*\(max-width:\s*1279px\)\s*\{[^}]*\.inspector-pane\s*\{[^}]*display:\s*none;/s
		);

		const topBarSrc = readFileSync(join(LIB_DIR, 'components', 'TopBar.svelte'), 'utf8');
		expect(topBarSrc).toMatch(
			/@media\s*\(max-width:\s*1279px\)\s*\{[^}]*\.inspector-toggle\s*\{[^}]*display:\s*none;/s
		);
	});
});
