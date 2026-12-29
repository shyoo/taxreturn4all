<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import {
		classifyDiagnostic,
		describeDiagnosticLocation,
		formatDocumentFieldLabel,
		parseDocumentFactId,
		resolveDocumentForDiagnosticIndex,
		sanitizeDiagnosticMessage
	} from '../engine/progress';
	import type { Diagnostic, Explanation, SummaryJurisdiction } from '../engine/types';
	import { formatCitation } from '../util/citation';
	import { formatMoney } from '../util/money';

	let explanation: Explanation | null = $state(null);
	let loading = $state(false);

	$effect(() => {
		const lineId = appState.explainLineId;
		if (lineId && appState.inspectorDocked) {
			loading = true;
			appState.engine
				.explain({ id: lineId })
				.then((exp) => {
					explanation = exp;
				})
				.catch((err) => {
					console.error('Failed to load explanation', err);
				})
				.finally(() => {
					loading = false;
				});
		} else if (!lineId) {
			explanation = null;
		}
	});

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape' && appState.explainLineId && appState.inspectorDocked) {
			appState.closeExplain();
		}
	}

	function parseBalance(j: SummaryJurisdiction) {
		const raw = j.refund_or_owed || '+0.00';
		const isPos = raw.startsWith('+');
		const isNeg = raw.startsWith('-');
		const clean = isPos || isNeg ? raw.slice(1) : raw;
		const isZeroMoney = (s: string | undefined) => !s || /^[+-]?0+(?:\.0+)?$/.test(s.trim());
		if (isZeroMoney(j.agi) && isZeroMoney(j.total_tax) && isZeroMoney(clean)) {
			return { formatted: 'Enter income', label: 'Status', status: 'empty' as const };
		}
		const formatted = formatMoney(clean, { showSign: false });
		if (isPos) return { formatted, label: 'Refund', status: 'refund' as const };
		if (isNeg) return { formatted, label: 'Owed', status: 'owed' as const };
		return { formatted: '$0.00', label: 'Balanced', status: 'balanced' as const };
	}

	function friendlyInputLabel(input: { id: string; label: string }): string {
		if (input.label && input.label !== input.id && !/^[a-z]{2}\.[a-z0-9_.]+$/i.test(input.label)) {
			return input.label;
		}
		const parsed = parseDocumentFactId(input.id);
		if (parsed) {
			const doc = resolveDocumentForDiagnosticIndex(appState.progressDocuments, parsed.kind, parsed.index);
			const fieldLabel = formatDocumentFieldLabel(parsed.kind, parsed.field);
			const formLabel = parsed.kind === 'w2' ? 'W-2' : parsed.kind.toUpperCase();
			const title = doc?.title || `${formLabel} #${parsed.index + 1}`;
			return fieldLabel ? `${fieldLabel} · ${title}` : title;
		}
		return input.label || input.id;
	}

	function getJurisdictionName(item: SummaryJurisdiction): string {
		if (item.id === 'us') return 'Federal · Form 1040';
		if (item.id === 'ca') return 'California · Form 540';
		if (item.id === 'ny') return 'New York · Form IT-201';
		const primaryForms: Record<string, string> = {
			al: 'Form 40', az: 'Form 140', co: 'Form DR 0104', ct: 'Form CT-1040',
			de: 'Form PIT-RES', ga: 'Form 500', hi: 'Form N-11', ia: 'Form IA 1040',
			il: 'Form IL-1040', in: 'Form IT-40', ks: 'Form K-40', ky: 'Form 740',
			la: 'Form IT-540', mi: 'Form MI-1040', mn: 'Form M1', mo: 'Form MO-1040',
			ms: 'Form 80-105', nc: 'Form D-400', ne: 'Form 1040N', nj: 'Form NJ-1040',
			oh: 'Form IT 1040', ok: 'Form 511', pa: 'Form PA-40', pr: 'Form 482.0',
			ri: 'Form RI-1040', ut: 'Form TC-40', va: 'Form 760', vt: 'Form IN-111',
			wi: 'Form 1', wv: 'Form IT-140'
		};
		const formName = primaryForms[item.id.toLowerCase()];
		return formName ? `${item.label} · ${formName}` : item.label;
	}

	function diagnosticLocationLabel(d: Diagnostic): string {
		return describeDiagnosticLocation(d, appState.progressDocuments, appState.summary.jurisdictions);
	}

	function friendlyInspectorMessage(d: Diagnostic): string {
		if (/Confirm full-year household health coverage or complete unsupported FTB 3853/i.test(d.message)) {
			return 'Confirm full-year California health coverage';
		}
		return sanitizeDiagnosticMessage(d.message, appState.progressDocuments);
	}

	const diagnosticSummary = $derived.by(() => {
		const diags = appState.diagnostics;
		let upcoming = 0;
		let errors = 0;
		let warnings = 0;
		let unsupported = 0;
		for (const d of diags) {
			const kind = classifyDiagnostic(d);
			if (kind === 'upcoming') {
				upcoming += 1;
			} else if (kind === 'error') {
				errors += 1;
			} else if (kind === 'unsupported') {
				unsupported += 1;
			} else if (kind === 'warning') {
				warnings += 1;
			}
		}
		return { upcoming, errors, warnings, unsupported };
	});

	const topDiagnostics = $derived(appState.diagnostics.slice(0, 4));
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if appState.inspectorDocked}
	<aside class="inspector-pane" aria-label="Return Inspector">
		{#if appState.explainLineId}
			<!-- Inline Formula & Citation Trace Mode -->
			<div class="inspector-header">
				<div class="inspector-title-group">
					{#if appState.explainHistory.length > 0}
						<button
							type="button"
							class="mini-btn"
							onclick={() => appState.explainBack()}
							aria-label="Go back to previous line"
						>
							← Back
						</button>
					{/if}
					<span class="inspector-kicker">
						<Icon name="trace" size={13} /> Why this number?
					</span>
				</div>
				<button
					type="button"
					class="mini-icon-btn"
					onclick={() => appState.closeExplain()}
					aria-label="Close formula inspector"
				>
					<Icon name="close" size={15} />
				</button>
			</div>

			<div class="inspector-body">
				{#if loading}
					<div class="loading-box">
						<div class="spinner"></div>
						<p>Tracing calculation from tax rules…</p>
					</div>
				{:else if explanation}
					<div class="trace-hero">
						<div class="trace-label">{explanation.label || appState.explainLineId}</div>
						<div class="trace-amount tabular-nums">{formatMoney(explanation.value)}</div>
						<div class="trace-id">{explanation.id}</div>
					</div>

					<div class="inspector-section">
						<h3 class="section-heading">
							<Icon name="calculator" size={14} /> Formula
						</h3>
						<div class="formula-code">{explanation.formula}</div>
					</div>

					{#if explanation.inputs.length > 0}
						<div class="inspector-section">
							<h3 class="section-heading">Inputs ({explanation.inputs.length})</h3>
							<div class="inputs-list">
								{#each explanation.inputs as input (input.id)}
									<button
										type="button"
										class="input-row"
										onclick={() => appState.openExplain(input.id)}
									>
										<div class="input-meta">
											<span class="input-label">{friendlyInputLabel(input)}</span>
											<span class="input-id">{input.id}</span>
										</div>
										<span class="input-val tabular-nums">{formatMoney(input.value)}</span>
									</button>
								{/each}
							</div>
						</div>
					{/if}

					{#if explanation.citations.length > 0}
						<div class="inspector-section">
							<h3 class="section-heading">Primary-Source Citations</h3>
							<ul class="citations-list">
								{#each explanation.citations as cite, idx (idx)}
									<li class="citation-item">
										<span class="cite-source">{formatCitation(cite.text)}</span>
									</li>
								{/each}
							</ul>
						</div>
					{/if}
				{:else}
					<p class="empty-note">No calculation trace available for this line.</p>
				{/if}
			</div>
		{:else}
			<!-- Live Return Ledger & Audit Snapshot -->
			<div class="inspector-header">
				<span class="inspector-kicker">
					<Icon name="calculator" size={13} /> Live Return Ledger
				</span>
			</div>

			<div class="inspector-body">
				<div class="ledger-cards">
					{#each appState.summary.jurisdictions as j (j.id)}
						{@const bal = parseBalance(j)}
						<div class="ledger-card">
							<span class="ledger-jur">{getJurisdictionName(j)}</span>
							<div class="ledger-metrics tabular-nums">
								{#if j.agi !== undefined}
									<div class="metric-row">
										<span>AGI</span>
										<span>{formatMoney(j.agi)}</span>
									</div>
								{/if}
								{#if j.total_tax !== undefined}
									<div class="metric-row">
										<span>Total Tax</span>
										<span>{formatMoney(j.total_tax)}</span>
									</div>
								{/if}
								<div
									class="metric-row metric-balance"
									class:is-refund={bal.status === 'refund'}
									class:is-owed={bal.status === 'owed'}
								>
									<span>{bal.label}</span>
									<span>{bal.formatted}</span>
								</div>
							</div>
						</div>
					{/each}
				</div>

				<!-- Audit Snapshot -->
				<div class="inspector-section">
					<div class="section-heading-row">
						<h3 class="section-heading">
							<Icon name="review" size={14} /> Audit Check
						</h3>
						<button
							type="button"
							class="text-link-btn"
							onclick={() => (appState.activeScreen = 'review')}
						>
							View all ({appState.diagnostics.length})
						</button>
					</div>

					{#if appState.diagnostics.length === 0}
						<div class="audit-clean">
							<Icon name="check" size={15} />
							<span>No blocking issues detected.</span>
						</div>
					{:else}
						{#if diagnosticSummary.upcoming > 0}
							<p class="audit-helper">
								Updates automatically as you finish upcoming steps. Click any item to jump to it.
							</p>
						{/if}
						<div class="diag-chips tabular-nums">
							{#if diagnosticSummary.upcoming > 0}
								<span class="diag-chip upcoming">
									{diagnosticSummary.upcoming} remaining
								</span>
							{/if}
							{#if diagnosticSummary.errors > 0}
								<span class="diag-chip error">{diagnosticSummary.errors} {diagnosticSummary.errors === 1 ? 'error' : 'errors'}</span>
							{/if}
							{#if diagnosticSummary.unsupported > 0}
								<span class="diag-chip unsupported">
									{diagnosticSummary.unsupported} unsupported
								</span>
							{/if}
							{#if diagnosticSummary.warnings > 0}
								<span class="diag-chip warning">{diagnosticSummary.warnings} {diagnosticSummary.warnings === 1 ? 'warning' : 'warnings'}</span>
							{/if}
						</div>

						<div class="diag-mini-list">
							{#each topDiagnostics as d, idx (idx)}
								{@const kind = classifyDiagnostic(d)}
								<button
									type="button"
									class="diag-mini-item"
									onclick={() => appState.jumpToFix(d)}
								>
									<span class={`sev-dot ${kind}`} aria-hidden="true"></span>
									<div class="diag-text-col">
										<span class="diag-msg">{friendlyInspectorMessage(d)}</span>
										<span class="diag-loc">{diagnosticLocationLabel(d)}</span>
									</div>
								</button>
							{/each}
						</div>
					{/if}
				</div>

				<div class="inspector-hint">
					<Icon name="info" size={14} />
					<span>
						Click <strong>Why?</strong> on any line in Forms View to inspect its exact formula and IRS/FTB citation here.
					</span>
				</div>
			</div>
		{/if}
	</aside>
{/if}

<style>
	.inspector-pane {
		width: var(--inspector-width);
		flex-shrink: 0;
		background: var(--bg-surface);
		border-left: 1px solid var(--border-subtle);
		display: flex;
		flex-direction: column;
		height: calc(100vh - var(--topbar-height));
		position: sticky;
		top: var(--topbar-height);
		overflow: hidden;
	}

	.inspector-header {
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		flex-shrink: 0;
	}

	.inspector-title-group {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.inspector-kicker {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--text-secondary);
	}

	.mini-btn {
		min-height: 28px;
		min-width: auto;
		padding: 2px 8px;
		font-size: var(--text-xs);
		font-weight: 600;
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		color: var(--text-primary);
		cursor: pointer;
	}

	.mini-icon-btn {
		width: 28px;
		height: 28px;
		min-width: 28px;
		min-height: 28px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		background: transparent;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		color: var(--text-muted);
		cursor: pointer;
	}

	.mini-icon-btn:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.inspector-body {
		flex: 1;
		overflow-y: auto;
		padding: var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.ledger-cards {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.ledger-card {
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.ledger-jur {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.ledger-metrics {
		display: flex;
		flex-direction: column;
		gap: 4px;
		border-top: 1px solid var(--border-subtle);
		padding-top: var(--space-1-5);
	}

	.metric-row {
		display: flex;
		justify-content: space-between;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.metric-row span:last-child {
		font-weight: 600;
		color: var(--text-primary);
	}

	.metric-row.metric-balance.is-refund,
	.metric-row.metric-balance.is-refund span:last-child {
		color: var(--refund);
	}

	.metric-row.metric-balance.is-owed,
	.metric-row.metric-balance.is-owed span:last-child {
		color: var(--owed);
	}

	.metric-row.metric-balance span:last-child {
		font-weight: 700;
	}

	.inspector-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.section-heading-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
	}

	.section-heading {
		margin: 0;
		display: inline-flex;
		align-items: center;
		gap: 6px;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.text-link-btn {
		background: transparent;
		border: none;
		min-height: 24px;
		min-width: auto;
		padding: 0;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--primary);
		cursor: pointer;
	}

	.text-link-btn:hover {
		text-decoration: underline;
	}

	.audit-clean {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		background: var(--refund-bg);
		border: 1px solid var(--refund-border);
		color: var(--refund);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.diag-chips {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.diag-chip {
		font-size: var(--text-2xs);
		font-weight: 700;
		padding: 2px 8px;
		border-radius: var(--radius-full);
	}

	.diag-chip.error {
		background: var(--error-bg);
		color: var(--error);
		border: 1px solid var(--error-border);
	}

	.diag-chip.warning {
		background: var(--warning-bg);
		color: var(--warning);
		border: 1px solid var(--warning-border);
	}

	.diag-chip.unsupported {
		background: var(--unsupported-bg);
		color: var(--unsupported);
		border: 1px solid var(--unsupported-border);
	}

	.diag-chip.upcoming {
		background: var(--info-bg);
		color: var(--info);
		border: 1px solid var(--info-border);
	}

	.audit-helper {
		margin: 0;
		font-size: var(--text-2xs);
		color: var(--text-muted);
		line-height: 1.4;
	}

	.diag-mini-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.diag-mini-item {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		min-height: auto;
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		border-radius: var(--radius-md);
		text-align: left;
		cursor: pointer;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		transition: all 0.14s ease;
	}

	.diag-mini-item:hover {
		border-color: var(--primary);
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.sev-dot {
		width: 7px;
		height: 7px;
		border-radius: 50%;
		margin-top: 5px;
		flex-shrink: 0;
	}

	.sev-dot.error { background: var(--error); }
	.sev-dot.warning { background: var(--warning); }
	.sev-dot.unsupported { background: var(--unsupported); }
	.sev-dot.info { background: var(--info); }
	.sev-dot.upcoming { background: var(--info); }

	.diag-text-col {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.diag-loc {
		font-size: 11px;
		font-weight: 600;
		color: var(--text-muted);
	}

	.diag-msg {
		display: -webkit-box;
		-webkit-line-clamp: 2;
		line-clamp: 2;
		-webkit-box-orient: vertical;
		overflow: hidden;
		line-height: 1.4;
	}

	.inspector-hint {
		margin-top: auto;
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-3);
		border-radius: var(--radius-md);
		background: var(--info-bg);
		border: 1px solid var(--info-border);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	/* Inline Trace Styles */
	.trace-hero {
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		padding: var(--space-3-5, 14px);
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.trace-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
	}

	.trace-amount {
		font-size: var(--text-2xl);
		font-weight: var(--weight-display);
		color: var(--text-primary);
		letter-spacing: var(--tracking-tight);
	}

	.trace-id {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--primary);
		background: var(--primary-subtle);
		align-self: flex-start;
		padding: 2px 7px;
		border-radius: var(--radius-sm);
		margin-top: 2px;
	}

	.formula-code {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2-5);
		color: var(--text-primary);
		word-break: break-word;
		line-height: 1.5;
	}

	.inputs-list {
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.input-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		min-height: auto;
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		cursor: pointer;
		text-align: left;
		transition: all 0.14s ease;
	}

	.input-row:hover {
		border-color: var(--primary);
		background: var(--bg-surface);
	}

	.input-meta {
		display: flex;
		flex-direction: column;
		min-width: 0;
	}

	.input-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	.input-id {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.input-val {
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--primary);
		flex-shrink: 0;
	}

	.citations-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: 6px;
	}

	.citation-item {
		display: flex;
		flex-direction: column;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		border-left: 3px solid var(--primary);
		font-size: var(--text-xs);
	}

	.cite-source {
		font-family: var(--font-mono);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.45;
	}

	.loading-box {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-6);
		color: var(--text-muted);
		font-size: var(--text-xs);
	}

	.spinner {
		width: 22px;
		height: 22px;
		border: 2px solid var(--border-default);
		border-top-color: var(--primary);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
	}

	@keyframes spin {
		to { transform: rotate(360deg); }
	}

	.empty-note {
		font-size: var(--text-xs);
		color: var(--text-muted);
		margin: 0;
	}

	@media (max-width: 1279px) {
		.inspector-pane {
			display: none;
		}
	}
</style>
