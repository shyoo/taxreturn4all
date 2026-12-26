/**
 * uxaudit_probe.mjs — Pure UX defect detectors, live DOM probe, and audit coverage checker.
 * Zero browser runtime dependency so Vitest unit tests can import directly.
 */

const FACT_ID_REGEX = /\b(?:us|ca|ny|[a-z]{2}|id|doc)\.[a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+\b/g;
const SNAKE_CASE_REGEX = /\b[a-z][a-z0-9]*(?:_[a-z0-9]+){1,}\b/g;
const TAX_JARGON_REGEX =
	/\b(?:MACRS|ADS|QBI|AMT|NIIT|QJV|MAGI|FPL|NAICS|HSA|HDHP|1099-[A-Z]+|8949|4562|8863|8889|1116|8962|8582|5329|8283|Schedule\s+[A-Z0-9-]+)\b/;

const BOILERPLATE_HELP_PATTERNS = [
	/\breturn input\.\s*See\b/i,
	/\bEnter this value if it applies\b/i,
	/\bUse the cited instructions to establish eligibility\b/i,
	/\bRepeat\s+\*\s+for each document or person\.?/i,
	/^See\s+/i,
	/^Source:\s*/i
];

/**
 * Returns true when an `(i)` popover help string is empty, too short to be useful,
 * citation-only, boilerplate (`"California return input. See ..."`), or just echoes the label.
 * @param {string | null | undefined} rawHelp
 * @param {string | null | undefined} [rawLabel]
 * @returns {boolean}
 */
export function isBoilerplateHelpText(rawHelp, rawLabel = '') {
	const text = typeof rawHelp === 'string' ? rawHelp.replace(/\s+/g, ' ').trim() : '';
	if (!text || text.length < 15) return true;
	if (BOILERPLATE_HELP_PATTERNS.some((re) => re.test(text))) return true;
	const labelNorm = typeof rawLabel === 'string' ? rawLabel.replace(/\s+/g, ' ').trim().toLowerCase() : '';
	if (labelNorm && text.toLowerCase() === labelNorm) return true;
	return false;
}

/**
 * Flag visible `(i)` help triggers whose underlying help copy is empty, boilerplate,
 * citation-only, or echoes the field label.
 * @param {Array<{ label?: string; helpText?: string | null }>} items
 * @returns {{ label: string; reason: string; sample: string }[]}
 */
export function detectUnhelpfulHelp(items) {
	/** @type {{ label: string; reason: string; sample: string }[]} */
	const findings = [];
	const seen = new Set();
	for (const item of items ?? []) {
		const label = typeof item?.label === 'string' ? item.label.replace(/\s+/g, ' ').trim() : '';
		const helpText =
			typeof item?.helpText === 'string' ? item.helpText.replace(/\s+/g, ' ').trim() : '';
		if (!isBoilerplateHelpText(helpText, label)) continue;
		const reason = !helpText
			? 'empty'
			: BOILERPLATE_HELP_PATTERNS.some((re) => re.test(helpText))
				? 'boilerplate'
				: helpText.length < 15
					? 'too-short'
					: 'echoes-label';
		const key = `${reason}::${label.slice(0, 60)}`;
		if (seen.has(key)) continue;
		seen.add(key);
		findings.push({
			label: (label || 'help trigger').slice(0, 80),
			reason,
			sample: helpText.slice(0, 120)
		});
	}
	return findings;
}

/**
 * Flag visible question cards whose label mentions IRS/tax jargon while lacking both
 * visible inline help text and an `(i)` / Explain help trigger.
 * @param {Array<{ label?: string; hasHelp?: boolean }>} items
 * @returns {{ label: string; term: string }[]}
 */
export function detectJargonWithoutHelp(items) {
	/** @type {{ label: string; term: string }[]} */
	const findings = [];
	const seen = new Set();
	for (const item of items ?? []) {
		const label = typeof item?.label === 'string' ? item.label.replace(/\s+/g, ' ').trim() : '';
		if (!label || item?.hasHelp) continue;
		const match = label.match(TAX_JARGON_REGEX);
		if (!match) continue;
		const term = match[0];
		const key = `${term}::${label.slice(0, 80)}`;
		if (seen.has(key)) continue;
		seen.add(key);
		findings.push({ label: label.slice(0, 120), term });
	}
	return findings;
}

/**
 * Compact summary of `@axe-core/playwright` results for contact sheets and manifests.
 * @param {{ violations?: Array<{ id?: string; impact?: string | null; help?: string; nodes?: Array<{ target?: unknown[] }> }> } | null | undefined} axeResult
 */
export function summarizeAxeViolations(axeResult) {
	const raw = Array.isArray(axeResult?.violations) ? axeResult.violations : [];
	let critical = 0;
	let serious = 0;
	let moderate = 0;
	let minor = 0;
	const violations = raw.map((v) => {
		const impact = (v.impact || 'minor').toLowerCase();
		if (impact === 'critical') critical += 1;
		else if (impact === 'serious') serious += 1;
		else if (impact === 'moderate') moderate += 1;
		else minor += 1;
		const nodes = Array.isArray(v.nodes) ? v.nodes : [];
		return {
			id: v.id || 'unknown',
			impact,
			help: (v.help || '').slice(0, 140),
			nodesCount: nodes.length,
			sampleTargets: nodes
				.slice(0, 3)
				.map((n) => (Array.isArray(n?.target) ? n.target.join(' ') : String(n?.target ?? '')))
				.filter(Boolean)
		};
	});
	return {
		total: violations.length,
		critical,
		serious,
		moderate,
		minor,
		violations
	};
}

/**
 * Scan visible copy strings (question labels, helper text, buttons, diagnostics, headings,
 * placeholders) for leaked internal fact IDs (`us.spouse.itemizes_separate`) or `snake_case` slugs.
 * @param {string[]} texts
 * @returns {{ token: string; sample: string }[]}
 */
export function detectRawFactIds(texts) {
	/** @type {{ token: string; sample: string }[]} */
	const findings = [];
	const seen = new Set();
	for (const raw of texts ?? []) {
		if (typeof raw !== 'string') continue;
		const text = raw.trim();
		if (!text) continue;
		// Strip URLs before checking dot/snake tokens
		const cleaned = text.replace(/https?:\/\/\S+/g, ' ');
		const factMatches = cleaned.match(FACT_ID_REGEX) ?? [];
		const snakeMatches = cleaned.match(SNAKE_CASE_REGEX) ?? [];
		for (const token of [...factMatches, ...snakeMatches]) {
			if (/^[a-z0-9_]+\.(pdf|t4a|json|csv)$/i.test(token)) continue;
			const key = `${token}::${text.slice(0, 80)}`;
			if (seen.has(key)) continue;
			seen.add(key);
			findings.push({ token, sample: text.slice(0, 140) });
		}
	}
	return findings;
}

/**
 * Find normalized visible question/field labels that appear more than once on the same screen.
 * @param {string[]} labels
 * @returns {{ label: string; count: number }[]}
 */
export function detectDuplicateLabels(labels) {
	/** @type {Map<string, number>} */
	const counts = new Map();
	for (const raw of labels ?? []) {
		if (typeof raw !== 'string') continue;
		const norm = raw.replace(/\s+/g, ' ').trim();
		if (!norm) continue;
		counts.set(norm, (counts.get(norm) ?? 0) + 1);
	}
	/** @type {{ label: string; count: number }[]} */
	const duplicates = [];
	for (const [label, count] of counts.entries()) {
		if (count > 1) {
			duplicates.push({ label, count });
		}
	}
	return duplicates;
}

/**
 * Find diagnostic messages repeated more than once on the same Review/Audit view.
 * @param {string[]} messages
 * @returns {{ message: string; count: number }[]}
 */
export function detectRepeatedDiagnostics(messages) {
	/** @type {Map<string, number>} */
	const counts = new Map();
	for (const raw of messages ?? []) {
		if (typeof raw !== 'string') continue;
		const norm = raw.replace(/\s+/g, ' ').trim();
		if (!norm) continue;
		counts.set(norm, (counts.get(norm) ?? 0) + 1);
	}
	/** @type {{ message: string; count: number }[]} */
	const repeated = [];
	for (const [message, count] of counts.entries()) {
		if (count > 1) {
			repeated.push({ message, count });
		}
	}
	return repeated;
}

/**
 * Function executed inside `page.evaluate(...)` to inspect layout geometry, visible text,
 * clipped/overlapping interactive elements, labels, and diagnostics.
 */
export async function collectDomProbe() {
	/** @param {Element | null} el */
	const isVisible = (el) => {
		if (!el || !(el instanceof HTMLElement)) return false;
		if (el.classList.contains('sr-only')) return false;
		const closedDetails = el.closest('details:not([open])');
		if (closedDetails && !el.closest('summary')) return false;
		const style = window.getComputedStyle(el);
		if (
			style.display === 'none' ||
			style.visibility === 'hidden' ||
			style.opacity === '0' ||
			style.clip === 'rect(0px, 0px, 0px, 0px)' ||
			style.clipPath === 'inset(50%)'
		) {
			return false;
		}
		const rect = el.getBoundingClientRect();
		return rect.width > 2 && rect.height > 2;
	};

	/** @param {Element | null} el */
	const cleanText = (el) =>
		((el instanceof HTMLElement ? el.innerText : '') || el?.textContent || '')
			.replace(/\s+/g, ' ')
			.trim();

	const vw = document.documentElement.clientWidth;
	const vh = document.documentElement.clientHeight;
	const scrollW = document.documentElement.scrollWidth;
	const scrollH = document.documentElement.scrollHeight;

	const visibleHeadings = [...document.querySelectorAll('h1, h2, h3')]
		.filter(isVisible)
		.map((h) => cleanText(h))
		.filter(Boolean)
		.slice(0, 20);

	const breadcrumbEl = document.querySelector('.breadcrumb');
	const refundEl = document.querySelector('.refund-meter, [data-testid="refund-meter"]');
	const activeTabEl = document.querySelector('.nav-tab.active, [role="tab"][aria-selected="true"]');
	const activeStageEl = document.querySelector('.sec-nav-btn.active');
	const demoPillEl = document.querySelector('.demo-pill');

	const questionLabelNodes = [...document.querySelectorAll('.question-label')].filter(isVisible);
	const questionLabels = questionLabelNodes.map(cleanText).filter(Boolean);

	const helpTexts = [
		...document.querySelectorAll('.question-help, .wizard-intro, .hub-subtitle, .hub-sub')
	]
		.filter(isVisible)
		.map(cleanText)
		.filter(Boolean);

	const diagNodes = [
		...document.querySelectorAll('.diag-message, .diag-title, .diag-card .diag-text')
	].filter(isVisible);
	const diagnostics = diagNodes.map(cleanText).filter(Boolean);

	const placeholderTexts = [...document.querySelectorAll('input, textarea')]
		.filter(isVisible)
		.map((el) => el.getAttribute('placeholder') || '')
		.filter(Boolean);

	const reviewBadgeEl = document.querySelector('.nav-tab .tab-badge');
	const reviewBadgeCount = reviewBadgeEl ? Number.parseInt(cleanText(reviewBadgeEl), 10) || 0 : 0;

	// When a modal dialog is open, inspect interactive controls inside the topmost visible dialog only.
	const openDialogs = [...document.querySelectorAll('[role="dialog"], [aria-modal="true"]')].filter(isVisible);
	const scopeRoot = openDialogs.length > 0 ? openDialogs[openDialogs.length - 1] : document;

	const interactiveSelector =
		'button, a[href], input:not([type="hidden"]), select, textarea, [role="tab"], [role="button"], [role="radio"]';
	const interactiveEls = [...scopeRoot.querySelectorAll(interactiveSelector)].filter(isVisible);

	/**
	 * Clip element's bounding rect by any scrollable/overflow-clipping ancestors so scrolled-off
	 * items in a scroll list don't falsely report overlapping buttons outside the scroll box.
	 * @param {Element} el
	 */
	const clippedRect = (el) => {
		const raw = el.getBoundingClientRect();
		let left = raw.left;
		let top = raw.top;
		let right = raw.right;
		let bottom = raw.bottom;
		let p = el.parentElement;
		while (p && p !== document.body && p !== document.documentElement) {
			const cs = window.getComputedStyle(p);
			const clipsY = ['auto', 'scroll', 'hidden', 'clip'].includes(cs.overflowY);
			const clipsX = ['auto', 'scroll', 'hidden', 'clip'].includes(cs.overflowX);
			if (clipsX || clipsY) {
				const pr = p.getBoundingClientRect();
				if (clipsX) {
					left = Math.max(left, pr.left);
					right = Math.min(right, pr.right);
				}
				if (clipsY) {
					top = Math.max(top, pr.top);
					bottom = Math.min(bottom, pr.bottom);
				}
			}
			p = p.parentElement;
		}
		return { raw, left, top, right, bottom, width: right - left, height: bottom - top };
	};

	/** @type {Array<Record<string, unknown>>} */
	const clippedElements = [];
	/** @type {Array<{ el: Element; rect: { left: number; top: number; right: number; bottom: number; width: number; height: number }; fixedChrome: boolean; label: string }>} */
	const interactiveRects = [];
	for (const el of interactiveEls) {
		const cr = clippedRect(el);
		if (cr.width <= 2 || cr.height <= 2) continue;
		const label =
			cleanText(el) ||
			el.getAttribute('aria-label') ||
			el.getAttribute('title') ||
			el.id ||
			el.tagName.toLowerCase();

		/** @param {Element} node */
		const isInHorizontalScroller = (node) => {
			let cur = node.parentElement;
			while (cur && cur !== document.body) {
				const cs = getComputedStyle(cur);
				if ((cs.overflowX === 'auto' || cs.overflowX === 'scroll') && cur.scrollWidth > cur.clientWidth + 1) {
					return true;
				}
				cur = cur.parentElement;
			}
			return false;
		};
		if ((cr.raw.right > vw + 2 || cr.raw.left < -2) && !isInHorizontalScroller(el)) {
			clippedElements.push({
				kind: 'viewport-overflow',
				label: label.slice(0, 80),
				rect: { left: Math.round(cr.raw.left), right: Math.round(cr.raw.right), vw }
			});
		}
		if (el.scrollWidth > el.clientWidth + 3 && el.tagName === 'BUTTON') {
			clippedElements.push({
				kind: 'button-text-truncated',
				label: label.slice(0, 80),
				scrollWidth: Math.round(el.scrollWidth),
				clientWidth: Math.round(el.clientWidth)
			});
		}
		const fixedChrome = Boolean(el.closest('nav.mobile-nav-bar, header.top-bar, aside.app-sidebar'));
		interactiveRects.push({ el, rect: cr, fixedChrome, label: label.slice(0, 60) });
	}

	/** @type {Array<Record<string, unknown>>} */
	const overlappingInteractive = [];
	for (let i = 0; i < interactiveRects.length; i += 1) {
		const a = interactiveRects[i];
		for (let j = i + 1; j < interactiveRects.length; j += 1) {
			const b = interactiveRects[j];
			if (a.el.contains(b.el) || b.el.contains(a.el)) continue;
			// Do not flag fixed chrome (sticky top/bottom bars) overlapping scrolled page body underneath.
			if (a.fixedChrome !== b.fixedChrome) continue;
			const ix = Math.min(a.rect.right, b.rect.right) - Math.max(a.rect.left, b.rect.left);
			const iy = Math.min(a.rect.bottom, b.rect.bottom) - Math.max(a.rect.top, b.rect.top);
			if (ix > 12 && iy > 12) {
				overlappingInteractive.push({
					a: a.label,
					b: b.label,
					overlapPx: { x: Math.round(ix), y: Math.round(iy) }
				});
			}
		}
	}

	const visibleButtons = [...document.querySelectorAll('button')]
		.filter(isVisible)
		.map((b) => ({
			label: cleanText(b) || b.getAttribute('aria-label') || '',
			disabled: b.hasAttribute('disabled')
		}))
		.filter((b) => b.label);

	/** @type {Array<Record<string, unknown>>} */
	const stretchedInputs = [];
	/** @type {Array<Record<string, unknown>>} */
	const stretchedButtons = [];
	/** @type {Array<Record<string, unknown>>} */
	const mismatchedQuestionGrids = [];
	/** @type {Array<Record<string, unknown>>} */
	const misalignedQuestionRowTops = [];
	/** @type {Array<Record<string, unknown>>} */
	const midPageBackButtons = [];

	if (vw >= 900) {
		const containerSelector =
			'.questions-list, .paper-w2-card, .repeat-list, .card, .panel, main';
		for (const input of [...scopeRoot.querySelectorAll('input')].filter(isVisible)) {
			const type = (input.getAttribute('type') || 'text').toLowerCase();
			if (['checkbox', 'radio', 'hidden', 'file', 'range', 'color', 'button', 'submit'].includes(type)) {
				continue;
			}
			if (input.hasAttribute('data-allow-full-width') || input.closest('[data-allow-full-width]')) {
				continue;
			}
			const rect = input.getBoundingClientRect();
			const host = input.closest(containerSelector);
			const containerWidth = host ? host.getBoundingClientRect().width : vw;
			if (containerWidth < 560) continue;
			const ratio = rect.width / containerWidth;
			const label =
				input.getAttribute('aria-label') ||
				input.getAttribute('placeholder') ||
				input.id ||
				'input';
			const isCompact =
				input.classList.contains('money-field') ||
				input.classList.contains('date-field') ||
				input.classList.contains('count-input') ||
				input.classList.contains('size-short') ||
				input.classList.contains('size-code') ||
				input.getAttribute('inputmode') === 'decimal' ||
				input.getAttribute('inputmode') === 'numeric';
			if (isCompact && (rect.width > 380 || ratio > 0.72)) {
				stretchedInputs.push({
					label: label.slice(0, 80),
					width: Math.round(rect.width),
					containerWidth: Math.round(containerWidth),
					ratio: Number(ratio.toFixed(2)),
					kind: 'compact-field-stretched'
				});
			} else if (!isCompact && rect.width > 540 && ratio > 0.78) {
				stretchedInputs.push({
					label: label.slice(0, 80),
					width: Math.round(rect.width),
					containerWidth: Math.round(containerWidth),
					ratio: Number(ratio.toFixed(2)),
					kind: 'text-input-stretched'
				});
			}
		}

		const fullWidthButtonOkSelector = [
			'.choice-card',
			'.doc-summary-card',
			'.topic-card',
			'.status-card',
			'.nav-tab',
			'.sec-nav-btn',
			'.stage-btn',
			'.btn-edit-doc',
			'.div-extra-summary',
			'.search-result',
			'[role="radio"]',
			'[role="option"]',
			'[role="tab"]',
			'[data-allow-full-width]'
		].join(', ');

		for (const btn of [...scopeRoot.querySelectorAll('button')].filter(isVisible)) {
			if (btn.matches(fullWidthButtonOkSelector) || btn.closest('.added-doc-card')) continue;
			const rect = btn.getBoundingClientRect();
			const host = btn.closest(containerSelector);
			const containerWidth = host ? host.getBoundingClientRect().width : vw;
			if (containerWidth < 560) continue;
			const ratio = rect.width / containerWidth;
			if (rect.width > 440 && ratio > 0.65) {
				const label = cleanText(btn) || btn.getAttribute('aria-label') || btn.id || 'button';
				stretchedButtons.push({
					label: label.slice(0, 80),
					width: Math.round(rect.width),
					containerWidth: Math.round(containerWidth),
					ratio: Number(ratio.toFixed(2))
				});
			}
		}

		const checkedParents = new Set();
		const rowCheckedParents = new Set();
		for (const card of [...scopeRoot.querySelectorAll('.question-card')].filter(isVisible)) {
			const parent = card.parentElement;
			if (!parent) continue;
			const parentStyle = window.getComputedStyle(parent);
			if (parentStyle.display !== 'grid') continue;
			if (!rowCheckedParents.has(parent)) {
				rowCheckedParents.add(parent);
				const siblings = [...parent.children]
					.filter((el) => el.classList.contains('question-card') && isVisible(el))
					.map((el) => ({ id: el.id || 'question-card', rect: el.getBoundingClientRect() }));
				for (let i = 0; i < siblings.length; i += 1) {
					const a = siblings[i];
					for (let j = i + 1; j < siblings.length; j += 1) {
						const b = siblings[j];
						const verticalOverlap =
							Math.min(a.rect.bottom, b.rect.bottom) - Math.max(a.rect.top, b.rect.top);
						const sideBySide = a.rect.right <= b.rect.left + 4 || b.rect.right <= a.rect.left + 4;
						if (verticalOverlap > 4 && sideBySide && Math.abs(a.rect.top - b.rect.top) > 8) {
							misalignedQuestionRowTops.push({
								parentClass: parent.className,
								aId: a.id,
								bId: b.id,
								topDiffPx: Math.round(Math.abs(a.rect.top - b.rect.top))
							});
						}
					}
				}
			}
			if (checkedParents.has(parent)) continue;
			const spanAttr =
				Number.parseInt(card.getAttribute('data-q-span') || '', 10) ||
				Number.parseInt(
					card instanceof HTMLElement ? card.style.getPropertyValue('--q-span') || '' : '',
					10
				);
			if (!spanAttr || spanAttr < 2) continue;
			const rawCols = parentStyle.gridTemplateColumns.trim();
			const repeatMatch = /^repeat\(\s*(\d+)\s*,/i.exec(rawCols);
			const trackCount = repeatMatch
				? Number.parseInt(repeatMatch[1], 10)
				: rawCols.split(/\s+/).filter(Boolean).length;
			if (trackCount < 12) {
				checkedParents.add(parent);
				mismatchedQuestionGrids.push({
					questionId: card.id || 'question-card',
					span: spanAttr,
					parentColumns: trackCount,
					parentClass: parent.className
				});
			}
		}

		const mainEl = scopeRoot.querySelector('main') ?? scopeRoot;
		const visibleBanners = [...mainEl.querySelectorAll('.hub-banner, .hub-header-card, .docs-header')].filter(
			isVisible
		);
		if (visibleBanners.length > 0) {
			const bannerBottom = Math.max(...visibleBanners.map((b) => b.getBoundingClientRect().bottom));
			for (const btn of [...mainEl.querySelectorAll('button')].filter(isVisible)) {
				const label = cleanText(btn);
				if (!/^Back to\b/i.test(label)) continue;
				if (btn.getBoundingClientRect().top >= bannerBottom - 4) {
					midPageBackButtons.push({
						backLabel: label.slice(0, 60),
						bannerHeading: cleanText(visibleBanners[0]).slice(0, 80)
					});
				}
			}
		}
	}

	/** @type {Array<{ outer: string; inner: string }>} */
	const nestedBorderedCards = [];
	/** @type {Array<{ container: string; count: number }>} */
	const badgeSoupContainers = [];
	/** @type {Array<{ placeholder: string; id: string }>} */
	const placeholderOnlyInputs = [];
	/** @type {Array<{ label: string; hasHelp: boolean }>} */
	const questionHelpCoverage = [];

	/** @param {Element} el */
	const hasFourSidedBorder = (el) => {
		const cs = window.getComputedStyle(el);
		const sides = [
			[cs.borderTopWidth, cs.borderTopStyle, cs.borderTopColor],
			[cs.borderRightWidth, cs.borderRightStyle, cs.borderRightColor],
			[cs.borderBottomWidth, cs.borderBottomStyle, cs.borderBottomColor],
			[cs.borderLeftWidth, cs.borderLeftStyle, cs.borderLeftColor]
		];
		return sides.every(([w, st, color]) => {
			if (st === 'none' || st === 'hidden') return false;
			if (Number.parseFloat(w) < 0.75) return false;
			return color !== 'transparent' && color !== 'rgba(0, 0, 0, 0)';
		});
	};

	const cardCandidateSelector = [
		'.card',
		'.panel',
		'.info-card',
		'.callout',
		'.summary-card',
		'.wizard-card',
		'.doc-card',
		'.paper-w2-card',
		'.added-doc-card',
		'.topic-card',
		'.doc-summary-card',
		'.review-card',
		'.choice-card',
		'.status-card',
		'.form-item',
		'.repeat-list',
		'.section-card',
		'section',
		'article'
	].join(', ');
	const cardCandidates = [...scopeRoot.querySelectorAll(cardCandidateSelector)].filter(
		(el) =>
			isVisible(el) &&
			!el.matches('input, select, textarea, button, table, thead, tbody, tr, td, th') &&
			!el.closest('[role="dialog"]') &&
			hasFourSidedBorder(el) &&
			el.getBoundingClientRect().width >= 120 &&
			el.getBoundingClientRect().height >= 40
	);
	const cardSet = new Set(cardCandidates);
	const nestedSeen = new Set();
	for (const el of cardCandidates) {
		let p = el.parentElement;
		while (p && p !== scopeRoot && p !== document.body) {
			if (cardSet.has(p)) {
				const outerLabel = (p.className || p.tagName).toString().split(/\s+/).slice(0, 2).join('.');
				const innerLabel = (el.className || el.tagName).toString().split(/\s+/).slice(0, 2).join('.');
				const key = `${outerLabel}>${innerLabel}`;
				if (!nestedSeen.has(key)) {
					nestedSeen.add(key);
					nestedBorderedCards.push({ outer: outerLabel.slice(0, 60), inner: innerLabel.slice(0, 60) });
				}
				break;
			}
			p = p.parentElement;
		}
	}

	const pillSelector = '.badge, .pill, .status-pill, .doc-count-pill, .owner-pill, .doc-owner-pill, .meta-pill, .topic-badge';
	for (const box of [...scopeRoot.querySelectorAll('section, .card, .panel, .paper-w2-card, .wizard-card, .hub-card')].filter(isVisible)) {
		if (box.closest('aside.app-sidebar, nav')) continue;
		const pills = [...box.querySelectorAll(pillSelector)].filter(isVisible);
		if (pills.length >= 5) {
			const name = (box.className || box.tagName).toString().split(/\s+/).slice(0, 2).join('.');
			badgeSoupContainers.push({ container: name.slice(0, 60), count: pills.length });
		}
	}

	const trivialPlaceholders = new Set(['', '$0.00', '0', '0.00', 'YYYY-MM-DD', 'YYYY', 'MM/DD/YYYY', 'XX-XXXXXXX']);
	for (const input of [...scopeRoot.querySelectorAll('input, textarea')].filter(isVisible)) {
		const type = (input.getAttribute('type') || 'text').toLowerCase();
		if (['checkbox', 'radio', 'hidden', 'file', 'button', 'submit'].includes(type)) continue;
		const placeholder = (input.getAttribute('placeholder') || '').trim();
		if (!placeholder || trivialPlaceholders.has(placeholder)) continue;
		const hasAria = Boolean(
			(input.getAttribute('aria-label') || '').trim() ||
				(input.getAttribute('aria-labelledby') || '').trim()
		);
		const hasExplicitLabel = Boolean(
			input.id && document.querySelector(`label[for="${CSS.escape(input.id)}"]`)
		);
		const hasWrappingLabel = Boolean(input.closest('label'));
		if (!hasAria && !hasExplicitLabel && !hasWrappingLabel) {
			placeholderOnlyInputs.push({ placeholder: placeholder.slice(0, 60), id: input.id || input.tagName.toLowerCase() });
		}
	}

	/** @type {Array<{ label: string; helpText: string }>} */
	const helpTriggerAudit = [];
	const helpButtonSelector = '.help-toggle, .info-trigger';
	for (const btn of [...scopeRoot.querySelectorAll(helpButtonSelector)].filter(isVisible)) {
		const card = btn.closest('.question-card');
		const lblEl = card?.querySelector('.question-label');
		const label =
			(lblEl ? cleanText(lblEl) : '') ||
			btn.getAttribute('title') ||
			btn.getAttribute('aria-label') ||
			btn.id ||
			'help trigger';
		const helpText = (
			btn.getAttribute('data-help-text') ||
			card?.querySelector('.help-popover .help-summary')?.textContent ||
			''
		)
			.replace(/\s+/g, ' ')
			.trim();
		helpTriggerAudit.push({ label: label.slice(0, 100), helpText });
	}

	/** @param {string | null | undefined} txt */
	const isStubHelp = (txt) => {
		const t = (txt || '').replace(/\s+/g, ' ').trim();
		return (
			!t ||
			t.length < 15 ||
			/\breturn input\.\s*See\b/i.test(t) ||
			/\bEnter this value if it applies\b/i.test(t) ||
			/\bUse the cited instructions to establish eligibility\b/i.test(t) ||
			/\bRepeat\s+\*\s+for each/i.test(t) ||
			/^See\s+/i.test(t) ||
			/^Source:\s*/i.test(t)
		);
	};

	for (const card of [...scopeRoot.querySelectorAll('.question-card')].filter(isVisible)) {
		const lblEl = card.querySelector('.question-label');
		const label = lblEl ? cleanText(lblEl) : '';
		if (!label) continue;
		const helpEl = card.querySelector('.question-help, .question-inline-hint');
		const visibleHelpText = helpEl && isVisible(helpEl) ? cleanText(helpEl) : '';
		const hasVisibleHelp = visibleHelpText.length > 0 && !isStubHelp(visibleHelpText);
		const infoBtn = card.querySelector(
			'.help-toggle, .explain-btn, .info-btn, button[aria-label*="help" i], button[aria-label*="Explain" i], button[aria-label*="info" i], button[title*="Explain" i], button[title*="More info" i]'
		);
		const btnHelpText = infoBtn ? (infoBtn.getAttribute('data-help-text') || '').trim() : '';
		const hasUsefulInfoBtn = Boolean(
			infoBtn && (!infoBtn.hasAttribute('data-help-text') || !isStubHelp(btnHelpText))
		);
		questionHelpCoverage.push({ label, hasHelp: hasVisibleHelp || hasUsefulInfoBtn });
	}

	const bodyText = (document.body?.innerText || '').replace(/\s+\n/g, '\n').trim();

	/** @type {string[]} */
	const loadedFontFamilies = [];
	/** @type {string[]} */
	const unloadedDesignFonts = [];
	const declaredSansFont = window.getComputedStyle(document.body).fontFamily || '';
	if (typeof document.fonts !== 'undefined' && document.fonts && document.fonts.size > 0) {
		try {
			await document.fonts.ready;
			if (/\bInter\b/i.test(declaredSansFont)) {
				const hasLoaded = [...document.fonts].some(
					(f) => f.status === 'loaded' && /^['"]?Inter(?:\s+Variable)?['"]?$/i.test(f.family || '')
				);
				if (!hasLoaded) {
					await document.fonts.load('400 14px "Inter Variable"').catch(() => {});
					await document.fonts.ready;
				}
			}
		} catch {
			// ignore font API errors
		}
		const loadedSet = new Set();
		for (const f of document.fonts) {
			if (f.status === 'loaded' && f.family) {
				loadedSet.add(f.family.replace(/^['"]+|['"]+$/g, ''));
			}
		}
		loadedFontFamilies.push(...loadedSet);
		if (
			/\bInter\b/i.test(declaredSansFont) &&
			!loadedFontFamilies.some((fam) => /^Inter(?:\s+Variable)?$/i.test(fam))
		) {
			unloadedDesignFonts.push('Inter Variable');
		}
	}

	/** @type {Array<{ cls: string; text: string; reason: 'monospace-currency' | 'missing-tabular-nums' }>} */
	const monospaceCurrencyNodes = [];
	const currencyNodeSelector =
		'.line-amount, .doc-card-amount, .topic-amount, .ded-val, .badge-value, .stat-val, .kpi-val, .doc-chip-sub';
	const monoStartRe =
		/^\s*["']?(?:JetBrains Mono|Consolas|Courier|Menlo|Monaco|SFMono|ui-monospace|monospace)/i;
	for (const el of [...scopeRoot.querySelectorAll(currencyNodeSelector)].filter(isVisible)) {
		const cs = window.getComputedStyle(el);
		const cls = (el.className || el.tagName).toString().split(/\s+/).filter(Boolean).slice(0, 2).join('.');
		const text = cleanText(el).slice(0, 60);
		if (monoStartRe.test(cs.fontFamily || '')) {
			monospaceCurrencyNodes.push({ cls, text, reason: 'monospace-currency' });
		} else if (
			!(cs.fontVariantNumeric || '').includes('tabular-nums') &&
			!(cs.fontFeatureSettings || '').includes('tnum')
		) {
			monospaceCurrencyNodes.push({ cls, text, reason: 'missing-tabular-nums' });
		}
	}

	/** @type {Array<{ label: string; backgroundColor: string }>} */
	const noisyRowDestructiveButtons = [];
	const rowDeleteBtns = [...scopeRoot.querySelectorAll('.btn-delete-sm')].filter(isVisible);
	if (rowDeleteBtns.length >= 2) {
		for (const btn of rowDeleteBtns) {
			const bg = window.getComputedStyle(btn).backgroundColor || '';
			const m = /rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)(?:\s*,\s*([0-9.]+))?\s*\)/i.exec(bg);
			if (!m) continue;
			const r = Number.parseInt(m[1], 10);
			const g = Number.parseInt(m[2], 10);
			const b = Number.parseInt(m[3], 10);
			const a = m[4] === undefined ? 1 : Number.parseFloat(m[4]);
			if (a > 0.05 && r > g + 25 && r > b + 25) {
				noisyRowDestructiveButtons.push({
					label: (cleanText(btn) || 'Delete').slice(0, 40),
					backgroundColor: bg
				});
			}
		}
	}

	/** @type {Array<{ text: string; fontWeight: number }>} */
	const heavyHeadingWeights = [];
	for (const h of [...scopeRoot.querySelectorAll('h1, h2')].filter(isVisible)) {
		const weight = Number.parseInt(window.getComputedStyle(h).fontWeight || '400', 10);
		if (weight >= 800) {
			heavyHeadingWeights.push({
				text: cleanText(h).slice(0, 80),
				fontWeight: weight
			});
		}
	}

	return {
		viewport: { width: vw, height: vh },
		scrollWidth: scrollW,
		clientWidth: vw,
		scrollHeight: scrollH,
		horizontalOverflowPx: Math.max(0, scrollW - vw),
		visibleHeadings,
		activeTab: activeTabEl ? cleanText(activeTabEl) : '',
		activeStage: activeStageEl ? cleanText(activeStageEl) : '',
		breadcrumb: breadcrumbEl ? cleanText(breadcrumbEl) : '',
		refundMeterText: refundEl ? cleanText(refundEl) : '',
		demoPillVisible: Boolean(demoPillEl && isVisible(demoPillEl)),
		reviewBadgeCount,
		questionLabels,
		helpTexts,
		diagnostics,
		placeholderTexts,
		radioGroupCount: document.querySelectorAll('[role="radiogroup"]').length,
		inputCount: document.querySelectorAll('input, select, textarea').length,
		buttonCount: visibleButtons.length,
		disabledButtonCount: visibleButtons.filter((b) => b.disabled).length,
		visibleButtons: visibleButtons.slice(0, 40),
		clippedElements: clippedElements.slice(0, 20),
		overlappingInteractive: overlappingInteractive.slice(0, 15),
		stretchedInputs: stretchedInputs.slice(0, 15),
		stretchedButtons: stretchedButtons.slice(0, 10),
		mismatchedQuestionGrids: mismatchedQuestionGrids.slice(0, 10),
		misalignedQuestionRowTops: misalignedQuestionRowTops.slice(0, 10),
		midPageBackButtons: midPageBackButtons.slice(0, 5),
		nestedBorderedCards: nestedBorderedCards.slice(0, 15),
		badgeSoupContainers: badgeSoupContainers.slice(0, 10),
		placeholderOnlyInputs: placeholderOnlyInputs.slice(0, 15),
		helpTriggerAudit: helpTriggerAudit.slice(0, 100),
		questionHelpCoverage: questionHelpCoverage.slice(0, 80),
		loadedFontFamilies,
		unloadedDesignFonts,
		monospaceCurrencyNodes: monospaceCurrencyNodes.slice(0, 20),
		noisyRowDestructiveButtons: noisyRowDestructiveButtons.slice(0, 10),
		heavyHeadingWeights: heavyHeadingWeights.slice(0, 10),
		visibleTextSample: bodyText.slice(0, 1800)
	};
}

/**
 * @typedef {Awaited<ReturnType<typeof collectDomProbe>>} RawDomProbe
 */

/**
 * Enrich a raw DOM probe result with pure JS detectors, deterministic auto-flags, and advisory
 * anti-AI-slop / human-UX signals (`uxSignals`).
 * @param {Partial<RawDomProbe>} rawProbe
 * @param {{ pageErrors?: string[]; consoleErrors?: string[]; axeSummary?: ReturnType<typeof summarizeAxeViolations> | null; includeAxeInAutoFlags?: boolean }} [meta]
 * @returns {Partial<RawDomProbe> & {
 *   duplicateLabels: { label: string; count: number }[];
 *   repeatedDiagnostics: { message: string; count: number }[];
 *   rawFactIdLeaks: { token: string; sample: string }[];
 *   jargonWithoutHelp: { label: string; term: string }[];
 *   unhelpfulHelp: { label: string; reason: string; sample: string }[];
 *   axeSummary: ReturnType<typeof summarizeAxeViolations> | null;
 *   uxSignals: string[];
 *   autoFlags: string[];
 * }}
 */
export function analyzeDomProbe(rawProbe, meta = {}) {
	const duplicateLabels = detectDuplicateLabels(rawProbe.questionLabels ?? []);
	const repeatedDiagnostics = detectRepeatedDiagnostics(rawProbe.diagnostics ?? []);
	const rawFactIdLeaks = detectRawFactIds([
		...(rawProbe.visibleHeadings ?? []),
		...(rawProbe.questionLabels ?? []),
		...(rawProbe.helpTexts ?? []),
		...(rawProbe.diagnostics ?? []),
		...(rawProbe.placeholderTexts ?? [])
	]);
	const jargonWithoutHelp = detectJargonWithoutHelp(rawProbe.questionHelpCoverage ?? []);
	const unhelpfulHelp = detectUnhelpfulHelp(rawProbe.helpTriggerAudit ?? []);
	const axeSummary = meta.axeSummary ?? null;

	/** @type {string[]} */
	const autoFlags = [];
	if ((meta.pageErrors?.length ?? 0) > 0) {
		autoFlags.push(`🔴 pageErrors(${meta.pageErrors?.length ?? 0})`);
	}
	if ((meta.consoleErrors?.length ?? 0) > 0) {
		autoFlags.push(`🟠 consoleErrors(${meta.consoleErrors?.length ?? 0})`);
	}
	if (rawProbe.demoPillVisible) {
		autoFlags.push('🔴 demoPillVisible on real ui_driver session');
	}
	if ((rawProbe.horizontalOverflowPx ?? 0) > 2) {
		autoFlags.push(`🟠 horizontalOverflow(${rawProbe.horizontalOverflowPx}px)`);
	}
	if ((rawProbe.clippedElements?.length ?? 0) > 0) {
		autoFlags.push(`🟡 clippedElements(${rawProbe.clippedElements?.length ?? 0})`);
	}
	if ((rawProbe.overlappingInteractive?.length ?? 0) > 0) {
		autoFlags.push(`🔴 overlappingInteractive(${rawProbe.overlappingInteractive?.length ?? 0})`);
	}
	if ((rawProbe.mismatchedQuestionGrids?.length ?? 0) > 0) {
		autoFlags.push(
			`🔴 mismatchedQuestionGrids(${rawProbe.mismatchedQuestionGrids?.length ?? 0}) — QuestionRenderer requires repeat(12, minmax(0, 1fr))`
		);
	}
	if ((rawProbe.misalignedQuestionRowTops?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 misalignedQuestionRowTops(${rawProbe.misalignedQuestionRowTops?.length ?? 0}) — use align-items: start on QuestionRenderer grids`
		);
	}
	if ((rawProbe.stretchedInputs?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 stretchedInputs(${rawProbe.stretchedInputs?.length ?? 0}: ${(rawProbe.stretchedInputs ?? [])
				.map((s) => `${s.label}@${s.width}px`)
				.slice(0, 4)
				.join(', ')}) — docs/UI_GUIDELINES.md Rule 1`
		);
	}
	if ((rawProbe.stretchedButtons?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 stretchedButtons(${rawProbe.stretchedButtons?.length ?? 0}: ${(rawProbe.stretchedButtons ?? [])
				.map((s) => `${s.label}@${s.width}px`)
				.slice(0, 3)
				.join(', ')}) — docs/UI_GUIDELINES.md Rule 1`
		);
	}
	if ((rawProbe.midPageBackButtons?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 midPageBackButtons(${rawProbe.midPageBackButtons?.length ?? 0}) — docs/UI_GUIDELINES.md Rule 4`
		);
	}
	if (duplicateLabels.length > 0) {
		autoFlags.push(
			`🟠 duplicateLabels(${duplicateLabels.map((d) => `${d.label}×${d.count}`).join(', ')})`
		);
	}
	if (repeatedDiagnostics.length > 0) {
		autoFlags.push(`🔴 repeatedDiagnostics(${repeatedDiagnostics.length})`);
	}
	if (rawFactIdLeaks.length > 0) {
		autoFlags.push(`🟠 rawFactIdLeaks(${rawFactIdLeaks.map((l) => l.token).slice(0, 5).join(', ')})`);
	}
	if (unhelpfulHelp.length > 0) {
		autoFlags.push(
			`🟠 unhelpfulHelp(${unhelpfulHelp.length}: ${unhelpfulHelp
				.map((u) => `${u.label.slice(0, 36)}[${u.reason}]`)
				.slice(0, 4)
				.join(', ')})`
		);
	}
	if ((rawProbe.unloadedDesignFonts?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 unloadedDesignFonts(${(rawProbe.unloadedDesignFonts ?? []).join(', ')}) — bundled offline fonts did not load`
		);
	}
	if ((rawProbe.monospaceCurrencyNodes?.length ?? 0) > 0) {
		autoFlags.push(
			`🟠 currencyTypography(${rawProbe.monospaceCurrencyNodes?.length ?? 0}: ${(rawProbe.monospaceCurrencyNodes ?? [])
				.map((n) => `${n.cls}[${n.reason}]`)
				.slice(0, 4)
				.join(', ')}) — use tabular sans for currency/metrics, not monospace`
		);
	}
	if (meta.includeAxeInAutoFlags && axeSummary && (axeSummary.critical > 0 || axeSummary.serious > 0)) {
		autoFlags.push(
			`🟠 axeViolations(critical=${axeSummary.critical}, serious=${axeSummary.serious})`
		);
	}

	/** @type {string[]} */
	const uxSignals = [];
	if ((rawProbe.nestedBorderedCards?.length ?? 0) > 0) {
		uxSignals.push(`nestedBorderedCards(${rawProbe.nestedBorderedCards?.length ?? 0})`);
	}
	if ((rawProbe.badgeSoupContainers?.length ?? 0) > 0) {
		uxSignals.push(`badgeSoupContainers(${rawProbe.badgeSoupContainers?.length ?? 0})`);
	}
	if ((rawProbe.placeholderOnlyInputs?.length ?? 0) > 0) {
		uxSignals.push(`placeholderOnlyInputs(${rawProbe.placeholderOnlyInputs?.length ?? 0})`);
	}
	if ((rawProbe.noisyRowDestructiveButtons?.length ?? 0) > 0) {
		uxSignals.push(`noisyRowDestructiveButtons(${rawProbe.noisyRowDestructiveButtons?.length ?? 0})`);
	}
	if ((rawProbe.heavyHeadingWeights?.length ?? 0) > 0) {
		uxSignals.push(`heavyHeadingWeights(${rawProbe.heavyHeadingWeights?.length ?? 0})`);
	}
	if (jargonWithoutHelp.length > 0) {
		uxSignals.push(
			`jargonWithoutHelp(${jargonWithoutHelp.map((j) => j.term).slice(0, 5).join(', ')})`
		);
	}
	if (axeSummary && axeSummary.total > 0) {
		uxSignals.push(
			`axe(total=${axeSummary.total}, crit=${axeSummary.critical}, ser=${axeSummary.serious}, mod=${axeSummary.moderate})`
		);
	}

	return {
		...rawProbe,
		duplicateLabels,
		repeatedDiagnostics,
		rawFactIdLeaks,
		jargonWithoutHelp,
		unhelpfulHelp,
		axeSummary,
		uxSignals,
		autoFlags
	};
}

/**
 * Verify every screen ID in manifest.screens appears in a Markdown heading or table row in
 * reportMarkdown with substantive non-placeholder text, and count severity badges.
 * @param {{ screens?: Array<{ id?: string }> }} manifest
 * @param {string} reportMarkdown
 */
export function checkAuditCoverage(manifest, reportMarkdown) {
	const screens = Array.isArray(manifest?.screens) ? manifest.screens : [];
	const text = typeof reportMarkdown === 'string' ? reportMarkdown : '';
	const lines = text.split(/\r?\n/);

	/** @type {string[]} */
	const coveredIds = [];
	/** @type {string[]} */
	const missingIds = [];
	/** @type {string[]} */
	const emptyIds = [];

	/** @type {Array<{ lineIdx: number; heading: string }>} */
	const headingMatches = [];
	for (let i = 0; i < lines.length; i += 1) {
		const m = lines[i].match(/^#{2,4}\s+(.+)$/);
		if (m) {
			headingMatches.push({ lineIdx: i, heading: m[1].trim() });
		}
	}

	for (const screen of screens) {
		const id = screen.id;
		if (!id) continue;
		const idEscaped = id.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
		const idWordRe = new RegExp(`(?:^|[^a-zA-Z0-9_])${idEscaped}(?:$|[^a-zA-Z0-9_])`);

		const hIdx = headingMatches.findIndex((h) => idWordRe.test(h.heading));
		if (hIdx >= 0) {
			const startLine = headingMatches[hIdx].lineIdx + 1;
			const endLine =
				hIdx + 1 < headingMatches.length ? headingMatches[hIdx + 1].lineIdx : lines.length;
			const body = lines.slice(startLine, endLine).join('\n').trim();
			const meaningful = body
				.replace(/[-*_`|>\s]/g, '')
				.replace(/\b(TODO|TBD|N\/A|placeholder)\b/gi, '');
			if (meaningful.length < 15) {
				emptyIds.push(id);
			} else {
				coveredIds.push(id);
			}
			continue;
		}

		const rowLine = lines.find((l) => /^\s*\|/.test(l) && idWordRe.test(l));
		if (rowLine) {
			const cells = rowLine
				.split('|')
				.map((c) => c.trim())
				.filter(Boolean);
			const otherContent = cells
				.slice(1)
				.join(' ')
				.replace(/\b(TODO|TBD|placeholder)\b/gi, '')
				.trim();
			if (otherContent.length < 10) {
				emptyIds.push(id);
			} else {
				coveredIds.push(id);
			}
			continue;
		}

		missingIds.push(id);
	}

	/** @param {string} emoji */
	const countMarker = (emoji) => (text.match(new RegExp(emoji, 'g')) ?? []).length;
	const severityCounts = {
		blocker: countMarker('🔴'),
		broken: countMarker('🟠'),
		confusing: countMarker('🟡'),
		polish: countMarker('🔵')
	};

	return {
		ok: missingIds.length === 0 && emptyIds.length === 0 && screens.length > 0,
		totalScreens: screens.length,
		coveredIds,
		missingIds,
		emptyIds,
		severityCounts
	};
}
