<script lang="ts">
	import Icon, { type IconName } from '../components/Icon.svelte';
	import UnlockReturnDialog from '../components/UnlockReturnDialog.svelte';
	import { appState, errorMessage } from '../engine/state.svelte';
	import {
		classifyDiagnostic,
		describeDiagnosticGuidance,
		describeDiagnosticLocation,
		isCaSchedulePDiagnostic,
		sanitizeDiagnosticMessage,
		type DisplayDiagnosticSeverity
	} from '../engine/progress';
	import type { Diagnostic } from '../engine/types';
	import { isPassphraseRequiredError } from '../util/crypto';
	import { formatCitation } from '../util/citation';
	import { formatYoyDelta, formatYoyValue, groupYoyLines, yoyDeltaSign } from '../util/yoy';

	let activeFilter = $state<'all' | DisplayDiagnosticSeverity>('all');

	let yoyPriorPath = $state('');
	let yoyBusy = $state(false);
	let yoyError = $state('');
	let pendingYoyUnlockPath = $state<string | null>(null);
	let yoyUnlockBusy = $state(false);
	let yoyUnlockError = $state('');

	const diagnostics = $derived(appState.diagnostics);
	const yoyComparison = $derived(appState.yoyComparison);
	const groupedYoy = $derived(yoyComparison ? groupYoyLines(yoyComparison.lines) : []);

	const classifiedDiagnostics = $derived(
		diagnostics.map((d) => ({ diag: d, kind: classifyDiagnostic(d) }))
	);

	const counts = $derived({
		all: diagnostics.length,
		upcoming: classifiedDiagnostics.filter((item) => item.kind === 'upcoming').length,
		error: classifiedDiagnostics.filter((item) => item.kind === 'error').length,
		warning: classifiedDiagnostics.filter((item) => item.kind === 'warning').length,
		info: classifiedDiagnostics.filter((item) => item.kind === 'info').length,
		unsupported: classifiedDiagnostics.filter((item) => item.kind === 'unsupported').length
	});

	const blockingCount = $derived(counts.error + counts.unsupported + counts.upcoming);
	const hasCalifornia = $derived(
		appState.summary.jurisdictions.some((j) => j.id.toLowerCase() === 'ca')
	);
	let isCaMfs = $state(false);

	$effect(() => {
		const hasCa = hasCalifornia;
		void appState.deltaCounter;
		if (!hasCa) {
			isCaMfs = false;
			return;
		}
		let cancelled = false;
		appState.engine
			.explain({ id: 'us.filing_status' })
			.then((res) => {
				if (!cancelled) {
					isCaMfs = hasCa && res?.value === 'mfs';
				}
			})
			.catch(() => {
				if (!cancelled) isCaMfs = false;
			});
		return () => {
			cancelled = true;
		};
	});

	const filteredDiagnostics = $derived(
		activeFilter === 'all'
			? classifiedDiagnostics
			: classifiedDiagnostics.filter((item) => item.kind === activeFilter)
	);

	function handleJump(d: Diagnostic) {
		appState.jumpToFix(d);
	}

	function displayDiagMessage(msg: string): string {
		return sanitizeDiagnosticMessage(msg, appState.progressDocuments);
	}

	function friendlyDiagnosticTarget(diag: Diagnostic): string {
		const ids = diag.ids ?? [];
		if (ids.length === 0) return '';
		const first = ids[0];
		if (first === 'ca.filing_status') return 'California → Filing status';
		return describeDiagnosticLocation(diag, appState.progressDocuments, appState.summary.jurisdictions);
	}

	const readySummaryText = $derived.by(() => {
		const states = appState.summary.jurisdictions
			.filter((j) => j.id !== 'us')
			.map((j) => j.label);
		if (states.length === 0) {
			return `Generate filled TY${appState.taxYear} IRS Form 1040 PDFs in attachment order for verification and record-keeping.`;
		}
		return `Generate filled TY${appState.taxYear} IRS Form 1040 and ${states.join(', ')} PDFs in attachment order for verification and record-keeping.`;
	});

	function getSeverityIcon(sev: DisplayDiagnosticSeverity): IconName {
		switch (sev) {
			case 'upcoming':
				return 'info';
			case 'error':
				return 'error';
			case 'warning':
				return 'warning';
			case 'info':
				return 'info';
			case 'unsupported':
				return 'unsupported';
		}
	}

	function getSeverityLabel(sev: DisplayDiagnosticSeverity): string {
		switch (sev) {
			case 'upcoming':
				return 'REMAINING STEP';
			case 'error':
				return 'ERROR';
			case 'warning':
				return 'WARNING';
			case 'info':
				return 'INFO';
			case 'unsupported':
				return 'UNSUPPORTED';
		}
	}

	async function browseYoyPrior() {
		if (appState.isMock) return;
		yoyError = '';
		try {
			const { open } = await import('@tauri-apps/plugin-dialog');
			const selected = await open({
				multiple: false,
				filters: [{ name: 'Tax return or PDF', extensions: ['t4a', 'pdf'] }]
			});
			if (typeof selected === 'string' && selected) {
				yoyPriorPath = selected;
			}
		} catch (err) {
			yoyError = errorMessage(err);
		}
	}

	async function handleCompareReturn() {
		const path = yoyPriorPath.trim();
		if (!path) return;
		yoyBusy = true;
		yoyError = '';
		try {
			await appState.comparePriorReturn({ path });
		} catch (err) {
			if (isPassphraseRequiredError(err)) {
				pendingYoyUnlockPath = path;
				yoyUnlockError = '';
			} else {
				yoyError = errorMessage(err);
			}
		} finally {
			yoyBusy = false;
		}
	}

	async function handleUnlockYoy(passphrase: string) {
		if (!pendingYoyUnlockPath) return;
		yoyUnlockBusy = true;
		yoyUnlockError = '';
		try {
			await appState.comparePriorReturn({
				path: pendingYoyUnlockPath,
				passphrase
			});
			pendingYoyUnlockPath = null;
		} catch (err) {
			yoyUnlockError = errorMessage(err);
		} finally {
			yoyUnlockBusy = false;
		}
	}

	function handleUnlockYoyCancel() {
		pendingYoyUnlockPath = null;
		yoyUnlockError = '';
	}
</script>

<div class="review-layout">
	<!-- Header -->
	<div class="review-header">
		<div class="title-group">
			<h1 class="review-title">Return Review & Audit Diagnostics</h1>
			<p class="review-subtitle">
				Verification checks for missing facts, statutory limits, and unsupported scope boundaries.
			</p>
		</div>

		<!-- Audit KPI Summary Strip -->
		<div class="kpi-strip tabular-nums" aria-label="Diagnostics Summary">
			{#if counts.upcoming > 0}
				<div class="kpi-card has-items">
					<span class="kpi-label">Remaining Steps</span>
					<span class="kpi-val is-info">{counts.upcoming}</span>
				</div>
			{/if}
			<div class="kpi-card" class:has-items={counts.error > 0}>
				<span class="kpi-label">Blocking Errors</span>
				<span class="kpi-val is-error">{counts.error}</span>
			</div>
			<div class="kpi-card" class:has-items={counts.unsupported > 0}>
				<span class="kpi-label">Unsupported Scope</span>
				<span class="kpi-val is-unsupported">{counts.unsupported}</span>
			</div>
			<div class="kpi-card" class:has-items={counts.warning > 0}>
				<span class="kpi-label">Warnings</span>
				<span class="kpi-val is-warning">{counts.warning}</span>
			</div>
			{#if counts.info > 0}
				<div class="kpi-card has-items">
					<span class="kpi-label">Info Notes</span>
					<span class="kpi-val is-info">{counts.info}</span>
				</div>
			{/if}
			<div class="kpi-card">
				<span class="kpi-label">Total Items</span>
				<span class="kpi-val">{counts.all}</span>
			</div>
		</div>

		<!-- Filter Tabs -->
		<div class="filter-tabs" role="tablist" aria-label="Filter diagnostics">
			<button
				type="button"
				role="tab"
				aria-selected={activeFilter === 'all'}
				class="filter-btn"
				class:active={activeFilter === 'all'}
				onclick={() => (activeFilter = 'all')}
			>
				All ({counts.all})
			</button>
			{#if counts.upcoming > 0}
				<button
					type="button"
					role="tab"
					aria-selected={activeFilter === 'upcoming'}
					class="filter-btn info-pill"
					class:active={activeFilter === 'upcoming'}
					onclick={() => (activeFilter = 'upcoming')}
				>
					Remaining ({counts.upcoming})
				</button>
			{/if}
			{#if counts.error > 0}
				<button
					type="button"
					role="tab"
					aria-selected={activeFilter === 'error'}
					class="filter-btn error-pill"
					class:active={activeFilter === 'error'}
					onclick={() => (activeFilter = 'error')}
				>
					Errors ({counts.error})
				</button>
			{/if}
			{#if counts.warning > 0}
				<button
					type="button"
					role="tab"
					aria-selected={activeFilter === 'warning'}
					class="filter-btn warning-pill"
					class:active={activeFilter === 'warning'}
					onclick={() => (activeFilter = 'warning')}
				>
					Warnings ({counts.warning})
				</button>
			{/if}
			{#if counts.info > 0}
				<button
					type="button"
					role="tab"
					aria-selected={activeFilter === 'info'}
					class="filter-btn info-pill"
					class:active={activeFilter === 'info'}
					onclick={() => (activeFilter = 'info')}
				>
					Info ({counts.info})
				</button>
			{/if}
			{#if counts.unsupported > 0}
				<button
					type="button"
					role="tab"
					aria-selected={activeFilter === 'unsupported'}
					class="filter-btn unsupported-pill"
					class:active={activeFilter === 'unsupported'}
					onclick={() => (activeFilter = 'unsupported')}
				>
					Unsupported ({counts.unsupported})
				</button>
			{/if}
		</div>
	</div>

	<!-- Diagnostics List -->
	<div class="diagnostics-list">
		{#if filteredDiagnostics.length === 0}
			<div class="empty-card">
				<span class="empty-icon" aria-hidden="true"><Icon name="check" /></span>
				<h3 class="empty-title">No issues found</h3>
				<p class="empty-desc">
					No missing inputs, statutory limit conflicts, or unsupported scope issues detected in this category.
				</p>
			</div>
		{:else}
			{#each filteredDiagnostics as item, idx (item.diag.message + idx)}
				{@const diag = item.diag}
				{@const kind = item.kind}
				{@const hasActionable =
					diag.severity !== 'unsupported' ||
					Boolean(
						diag.ids?.[0] &&
							!diag.ids[0].startsWith('unsupported.') &&
							!isCaSchedulePDiagnostic(diag)
					)}
				{@const guidance = describeDiagnosticGuidance(diag, {
					taxYear: appState.taxYear,
					hasActionableQuestion: hasActionable
				})}
				<div
					class="diag-card"
					class:is-upcoming={kind === 'upcoming'}
					class:is-error={kind === 'error'}
					class:is-warning={kind === 'warning'}
					class:is-info={kind === 'info'}
					class:is-unsupported={kind === 'unsupported'}
				>
					<div class="diag-main">
						<div class="diag-badge-row">
							<span class={`severity-badge is-${kind}`}>
								<span aria-hidden="true"><Icon name={getSeverityIcon(kind)} size={14} /></span>
								{getSeverityLabel(kind)}
							</span>
						</div>
						<p class="diag-message">{displayDiagMessage(diag.message)}</p>
						{#if guidance?.whatToDo}
							<p class="diag-guidance">{guidance.whatToDo}</p>
						{/if}
						{#if diag.citation || (diag.ids && diag.ids.length > 0)}
							<div class="diag-meta-row">
								{#if diag.ids && diag.ids.length > 0}
									<span class="diag-location">{friendlyDiagnosticTarget(diag)}</span>
								{/if}
								{#if diag.citation}
									<span class="diag-citation">{formatCitation(diag.citation)}</span>
								{/if}
								{#if diag.ids && diag.ids.length > 0}
									<details class="diag-ids-details">
										<summary>Technical IDs</summary>
										<div class="diag-ids">
											{#each diag.ids as id (id)}
												<code class="id-tag">{id}</code>
											{/each}
										</div>
									</details>
								{/if}
							</div>
						{/if}
					</div>

					{#if kind !== 'info'}
						<div class="diag-action">
							<button
								type="button"
								class="btn-jump"
								onclick={() => handleJump(diag)}
							>
								{guidance?.isScopeLimit ? 'Review Topic →' : 'Jump to Fix →'}
							</button>
						</div>
					{:else if diag.ids && diag.ids.length > 0 && diag.ids[0].startsWith('us.f8960.l')}
						<div class="diag-action">
							<button
								type="button"
								class="btn-jump btn-jump-subtle"
								onclick={() => handleJump(diag)}
							>
								View Formula →
							</button>
						</div>
					{/if}
				</div>
			{/each}
		{/if}
	</div>

	{#if isCaMfs}
		<div class="ca-mfs-info-card" role="note" aria-label="California community property reminder">
			<strong>California Community Property Reminder (Married Filing Separately)</strong>
			<p>
				Because California is a community property state, Married Filing Separately generally requires splitting community income and tax withholding 50/50 (IRS Pub. 555 / FTB Pub. 1031 / Form 8958) unless you lived apart all year and meet the separation exception.
			</p>
		</div>
	{/if}

	<!-- Year-over-Year Return Comparison -->
	<section class="yoy-section" aria-label="Year-over-Year Return Comparison">
		<div class="yoy-header">
			<div>
				<h2 class="yoy-title">Year-over-Year Return Comparison</h2>
				<p class="yoy-subtitle">
					Compare current return lines side-by-side against a prior-year saved <code class="id-tag">.t4a</code> return or Form 1040 <code class="id-tag">.pdf</code>.
				</p>
			</div>
			{#if yoyComparison}
				<span class="yoy-badge tabular-nums">
					TY{yoyComparison.prior_tax_year} → TY{yoyComparison.current_tax_year}
				</span>
			{/if}
		</div>

		<div class="yoy-controls">
			<div class="yoy-field">
				<label for="yoy-prior-path" class="yoy-label">Prior-Year Return (.t4a or .pdf Path)</label>
				<div class="yoy-path-row">
					<input
						id="yoy-prior-path"
						aria-label="Prior-Year .t4a File Path"
						type="text"
						class="yoy-input"
						placeholder="return-2024.t4a or return-2024.pdf"
						bind:value={yoyPriorPath}
						disabled={yoyBusy}
					/>
					<button
						type="button"
						class="btn-yoy-browse"
						onclick={browseYoyPrior}
						disabled={yoyBusy || appState.isMock}
						aria-label="Browse for prior-year .t4a or .pdf file"
					>
						Browse...
					</button>
					<button
						type="button"
						class="btn-yoy-compare"
						onclick={handleCompareReturn}
						title={!yoyPriorPath.trim() ? 'Enter or browse for a prior-year return file first' : undefined}
						disabled={yoyBusy || !yoyPriorPath.trim()}
					>
						{yoyBusy ? 'Comparing...' : 'Compare Return'}
					</button>
				</div>
			</div>
		</div>

		{#if yoyError}
			<p class="yoy-error" role="alert">{yoyError}</p>
		{/if}

		{#if yoyComparison}
			<div class="yoy-table-wrap">
				<table class="yoy-table tabular-nums">
					<thead>
						<tr>
							<th scope="col">Line</th>
							<th scope="col" class="num-col">TY{yoyComparison.prior_tax_year}</th>
							<th scope="col" class="num-col">TY{yoyComparison.current_tax_year}</th>
							<th scope="col" class="num-col">Change</th>
						</tr>
					</thead>
					<tbody>
						{#each groupedYoy as group (group.category)}
							<tr class="yoy-category-row">
								<th scope="colgroup" colspan="4">{group.label}</th>
							</tr>
							{#each group.lines as line (line.id)}
								{@const sign = yoyDeltaSign(line.delta)}
								<tr>
									<td class="yoy-line-cell">
										<span class="yoy-line-label">{line.label}</span>
										<code class="id-tag">{line.id}</code>
									</td>
									<td class="num-col">{formatYoyValue(line.prior_value)}</td>
									<td class="num-col">{formatYoyValue(line.current_value)}</td>
									<td
										class="num-col yoy-delta-cell"
										class:is-positive={sign === 'positive'}
										class:is-negative={sign === 'negative'}
										class:is-zero={sign === 'zero'}
										class:is-missing={sign === 'missing'}
									>
										{formatYoyDelta(line.delta)}
									</td>
								</tr>
							{/each}
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</section>

	<!-- Ready to Export Callout -->
	<div class="ready-card">
		<div class="ready-info">
			<h3 class="ready-title">Export filled official tax forms (PDF)?</h3>
			<p class="ready-desc">
				{readySummaryText}
			</p>
			{#if blockingCount > 0}
				<p class="ready-warning-note" role="status">
					Resolve {blockingCount} blocking {blockingCount === 1 ? 'item' : 'items'} above before generating filled PDF forms{#if counts.info > 0} (info notes do not block export){/if}.
				</p>
			{/if}
		</div>
		<button
			type="button"
			class="btn-export-cta"
			class:is-secondary={blockingCount > 0}
			onclick={() => (appState.activeScreen = 'export')}
		>
			{blockingCount > 0 ? 'Preview Export Forms →' : 'Proceed to Export PDF →'}
		</button>
	</div>
</div>

{#if pendingYoyUnlockPath}
	<UnlockReturnDialog
		filePath={pendingYoyUnlockPath}
		title="Unlock prior-year return"
		submitLabel="Unlock and compare"
		busy={yoyUnlockBusy}
		error={yoyUnlockError}
		onUnlock={handleUnlockYoy}
		onCancel={handleUnlockYoyCancel}
	/>
{/if}

<style>
	.review-layout {
		width: 100%;
		max-width: 1020px;
		margin: 0 auto;
		padding: var(--space-4) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
		box-sizing: border-box;
		min-width: 0;
	}

	.review-header {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		min-width: 0;
	}

	.review-title {
		margin: 0;
		font-size: var(--text-xl);
		font-weight: var(--weight-heading);
		letter-spacing: var(--tracking-tight);
		color: var(--text-primary);
	}

	.review-subtitle {
		margin: 2px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.kpi-strip {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(140px, 1fr));
		gap: var(--space-2-5);
	}

	@media (max-width: 720px) {
		.kpi-strip {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	.kpi-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-2) var(--space-3);
		display: flex;
		flex-direction: column;
		gap: 1px;
		box-shadow: var(--shadow-xs);
	}

	.kpi-label {
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.kpi-val {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-size: var(--text-xl);
		font-weight: var(--weight-display);
		letter-spacing: var(--tracking-tight);
		color: var(--text-primary);
	}

	.kpi-val.is-error { color: var(--error); }
	.kpi-val.is-warning { color: var(--warning); }
	.kpi-val.is-info { color: var(--info); }
	.kpi-val.is-unsupported { color: var(--unsupported); }

	.filter-tabs {
		display: flex;
		gap: var(--space-2);
		overflow-x: auto;
		padding-bottom: var(--space-1);
	}

	.filter-btn {
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-full);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: all 0.15s ease;
		white-space: nowrap;
	}

	.filter-btn:hover {
		border-color: var(--primary);
		color: var(--text-primary);
	}

	.filter-btn.active {
		background: var(--primary);
		color: var(--primary-contrast);
		border-color: var(--primary);
	}

	.diagnostics-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.diag-card {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-left-width: 3px;
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		box-shadow: var(--shadow-xs);
	}

	.diag-card.is-upcoming {
		border-left-color: var(--info);
	}

	.diag-card.is-error {
		border-left-color: var(--error);
		background: var(--error-bg);
	}

	.diag-card.is-warning {
		border-left-color: var(--warning);
	}

	.diag-card.is-info {
		border-left-color: var(--info);
	}

	.diag-card.is-unsupported {
		border-left-color: var(--unsupported);
	}

	.diag-main {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		min-width: 0;
		flex: 1 1 auto;
	}

	.diag-badge-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.severity-badge {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		padding: 2px 6px;
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		flex-shrink: 0;
	}

	.severity-badge.is-upcoming,
	.severity-badge.is-info {
		background: var(--info-bg);
		color: var(--info);
	}

	.severity-badge.is-error {
		background: var(--error-bg);
		color: var(--error);
	}

	.severity-badge.is-warning {
		background: var(--warning-bg);
		color: var(--warning);
	}

	.severity-badge.is-unsupported {
		background: var(--unsupported-bg);
		color: var(--unsupported);
	}

	.diag-citation {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
		overflow-wrap: anywhere;
	}

	.diag-message {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-primary);
		line-height: 1.4;
		overflow-wrap: anywhere;
	}

	.diag-guidance {
		margin: var(--space-1) 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		overflow-wrap: anywhere;
	}

	.diag-meta-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.diag-location {
		font-weight: 500;
	}

	.diag-ids-details {
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.diag-ids-details summary {
		cursor: pointer;
		user-select: none;
	}

	.diag-ids {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1);
		font-size: var(--text-2xs);
		color: var(--text-muted);
		margin-top: var(--space-1);
	}

	.id-tag {
		font-family: var(--font-mono);
		background: var(--bg-surface-sunken);
		padding: 1px 4px;
		border-radius: var(--radius-sm);
		border: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		overflow-wrap: anywhere;
	}

	@media (max-width: 720px) {
		.review-layout {
			padding: var(--space-3);
		}
		.diag-card {
			flex-direction: column;
			align-items: stretch;
			gap: var(--space-2-5);
		}
		.diag-action {
			display: flex;
		}
		.btn-jump {
			width: 100%;
			text-align: center;
			white-space: normal;
		}
		.ready-card {
			flex-direction: column;
			align-items: stretch;
			padding: var(--space-4);
			gap: var(--space-3);
		}
		.ready-info {
			min-width: 0;
		}
		.btn-export-cta {
			width: 100%;
			text-align: center;
			white-space: normal;
		}
		.yoy-input {
			min-width: 0;
			width: 100%;
		}
		.btn-yoy-compare {
			width: 100%;
		}
	}

	.btn-jump {
		padding: var(--space-2) var(--space-4);
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition: all 0.15s ease;
	}

	.btn-jump:hover {
		background: var(--primary-subtle);
		border-color: var(--primary);
	}

	.empty-card {
		padding: var(--space-10);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-xl);
		text-align: center;
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: var(--space-2);
	}

	.empty-icon {
		font-size: var(--text-2xl);
		color: var(--refund);
		background: var(--refund-bg);
		width: 48px;
		height: 48px;
		border-radius: 50%;
		display: flex;
		align-items: center;
		justify-content: center;
		margin-bottom: var(--space-2);
	}

	.empty-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.empty-desc {
		margin: 0;
		font-size: var(--text-sm);
		color: var(--text-secondary);
		max-width: 400px;
	}

	.ready-card {
		padding: var(--space-6);
		background: var(--bg-surface);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-xl);
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-6);
		box-shadow: var(--shadow-sm);
	}

	.ready-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.ready-desc {
		margin: var(--space-1) 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.btn-export-cta {
		padding: var(--space-3) var(--space-5);
		border-radius: var(--radius-md);
		border: none;
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-sm);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
		transition: background-color 0.15s ease;
	}

	.btn-export-cta:hover {
		background: var(--primary-hover);
	}

	.btn-export-cta.is-secondary {
		background: var(--bg-surface);
		color: var(--text-primary);
		border: 1px solid var(--border-default);
	}

	.btn-export-cta.is-secondary:hover {
		background: var(--bg-surface-sunken);
		border-color: var(--primary);
	}

	.ready-warning-note {
		margin: var(--space-1-5) 0 0 0;
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--warning);
	}

	.ca-mfs-info-card {
		background: var(--primary-subtle);
		border: 1px solid var(--border-subtle);
		border-left: 3px solid var(--primary);
		border-radius: var(--radius-md);
		padding: var(--space-3-5) var(--space-4);
		font-size: var(--text-xs);
		line-height: 1.5;
	}

	.ca-mfs-info-card strong {
		display: block;
		margin-bottom: var(--space-1);
		color: var(--primary);
	}

	.ca-mfs-info-card p {
		margin: 0;
		color: var(--text-secondary);
	}

	.yoy-section {
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-xl);
		padding: var(--space-4) var(--space-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		box-shadow: var(--shadow-xs);
	}

	.yoy-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}

	.yoy-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.yoy-subtitle {
		margin: 2px 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.yoy-badge {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		font-weight: 700;
		padding: 3px var(--space-2-5);
		border-radius: var(--radius-full);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.yoy-controls {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.yoy-field {
		display: flex;
		flex-direction: row;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.yoy-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		white-space: nowrap;
	}

	.yoy-path-row {
		display: flex;
		flex-wrap: wrap;
		flex: 1 1 260px;
		gap: var(--space-2);
		align-items: center;
	}

	.yoy-input {
		flex: 1 1 200px;
		max-width: 24rem;
		min-width: 0;
		padding: var(--space-1-5) var(--space-2-5);
		min-height: 32px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-family: var(--font-mono);
		font-size: var(--text-xs);
	}

	.yoy-input:focus {
		border-color: var(--primary);
		outline: none;
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.btn-yoy-browse {
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-yoy-browse:hover:not(:disabled) {
		border-color: var(--primary);
		color: var(--primary);
	}

	.btn-yoy-browse:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	.btn-yoy-compare {
		padding: var(--space-2) var(--space-4);
		border: none;
		border-radius: var(--radius-md);
		background: var(--primary);
		color: var(--primary-contrast);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-yoy-compare:hover:not(:disabled) {
		background: var(--primary-hover);
	}

	.btn-jump-subtle {
		color: var(--text-secondary);
	}

	.btn-yoy-compare:disabled {
		background: var(--bg-surface-sunken);
		color: var(--text-muted);
		border: 1px solid var(--border-default);
		opacity: 1;
		cursor: not-allowed;
	}

	.yoy-error {
		margin: 0;
		padding: var(--space-2) var(--space-3);
		border: 1px solid var(--error-border);
		background: var(--error-bg);
		color: var(--error);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
	}

	.yoy-table-wrap {
		overflow-x: auto;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
	}

	.yoy-table {
		width: 100%;
		border-collapse: collapse;
		font-size: var(--text-xs);
	}

	.yoy-table thead th {
		text-align: left;
		padding: var(--space-2) var(--space-3);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-weight: 700;
		border-bottom: 1px solid var(--border-subtle);
	}

	.yoy-table td {
		padding: var(--space-2) var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
		color: var(--text-primary);
	}

	.yoy-table th.num-col,
	.yoy-table td.num-col {
		text-align: right;
		font-family: var(--font-mono);
		white-space: nowrap;
	}

	.yoy-category-row th {
		text-align: left;
		padding: var(--space-1-5) var(--space-3);
		background: var(--bg-surface-sunken);
		color: var(--text-muted);
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		border-bottom: 1px solid var(--border-subtle);
	}

	.yoy-line-cell {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
	}

	.yoy-line-label {
		font-weight: 500;
	}

	.yoy-delta-cell {
		font-weight: 700;
	}

	.yoy-delta-cell.is-positive {
		color: var(--refund);
	}

	.yoy-delta-cell.is-negative {
		color: var(--owed);
	}

	.yoy-delta-cell.is-zero,
	.yoy-delta-cell.is-missing {
		color: var(--text-muted);
		font-weight: 500;
	}
</style>
