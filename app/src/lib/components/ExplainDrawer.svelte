<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import type { Explanation } from '../engine/types';
	import { formatCitation } from '../util/citation';
	import { formatMoney } from '../util/money';

	let explanation: Explanation | null = $state(null);
	let loading = $state(false);

	$effect(() => {
		const lineId = appState.explainLineId;
		if (lineId && !appState.inspectorDocked) {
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

	function handleDrillDown(inputId: string) {
		appState.openExplain(inputId);
	}

	function handleBack() {
		appState.explainBack();
	}

	function handleClose() {
		appState.closeExplain();
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape') {
			handleClose();
		}
	}
</script>

<svelte:window onkeydown={handleKeyDown} />

{#if appState.explainLineId && !appState.inspectorDocked}
	<div class="drawer-backdrop" onclick={handleClose} aria-hidden="true"></div>
	<div
		class="explain-drawer"
		role="dialog"
		aria-labelledby="explain-title"
		aria-modal="true"
	>
		<div class="drawer-header">
			<div class="header-left">
				{#if appState.explainHistory.length > 0}
					<button type="button" class="icon-btn back-btn" onclick={handleBack} aria-label="Go back to previous line">
						← Back
					</button>
				{/if}
				<div class="title-wrap">
					<span class="badge-why">Why this number?</span>
					<h2 id="explain-title" class="drawer-title">
						{explanation?.label || appState.explainLineId}
					</h2>
				</div>
			</div>
			<button type="button" class="icon-btn close-btn" onclick={handleClose} aria-label="Close explain drawer">
				<Icon name="close" />
			</button>
		</div>

		<div class="drawer-body">
			{#if loading}
				<div class="loading-state">
					<div class="spinner"></div>
					<p>Tracing calculation from tax rules...</p>
				</div>
			{:else if explanation}
				<!-- Computed Value Card -->
				<div class="value-card">
					<span class="value-label">Computed Value</span>
					<div class="value-amount">{formatMoney(explanation.value)}</div>
					<div class="line-tag">{explanation.id}</div>
				</div>

				<!-- Formula Breakdown -->
				<div class="section-card">
					<h3 class="section-title">
						<span class="section-icon"><Icon name="calculator" /></span> Calculation Formula
					</h3>
					<div class="formula-box">
						{explanation.formula}
					</div>
				</div>

				<!-- Clickable Inputs (Drill-Down) -->
				{#if explanation.inputs && explanation.inputs.length > 0}
					<div class="section-card">
						<h3 class="section-title">
							<span class="section-icon"><Icon name="search" /></span> Contributing Inputs
						</h3>
						<p class="section-hint">Click any input below to trace how it was computed:</p>
						<div class="inputs-list">
							{#each explanation.inputs as inp (inp.id)}
								<button
									type="button"
									class="input-row-btn"
									onclick={() => handleDrillDown(inp.id)}
									aria-label={`Drill into ${inp.label}: ${formatMoney(inp.value)}`}
								>
									<div class="input-info">
										<span class="input-id">{inp.id}</span>
										<span class="input-label">{inp.label}</span>
									</div>
									<div class="input-val-wrap">
										<span class="input-val">{formatMoney(inp.value)}</span>
										<span class="drill-arrow">→</span>
									</div>
								</button>
							{/each}
						</div>
					</div>
				{/if}

				<!-- Official Citations -->
				<div class="section-card citations-card">
					<h3 class="section-title">
						<span class="section-icon"><Icon name="document" /></span> Grounding Citations
					</h3>
					<p class="section-hint">Primary tax authorities grounding this calculation:</p>
					<ul class="citation-list">
						{#each explanation.citations as cit, idx (cit.text + idx)}
							<li class="citation-item">
								<span class="cite-bullet">•</span>
								<div class="cite-content">
									{#if cit.url}
										<a href={cit.url} target="_blank" rel="external noopener noreferrer" class="cite-link">
											{formatCitation(cit.text)} ↗
										</a>
									{:else}
										<span class="cite-text">{formatCitation(cit.text)}</span>
									{/if}
								</div>
							</li>
						{/each}
					</ul>
				</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	.drawer-backdrop {
		position: fixed;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		background: rgba(0, 0, 0, 0.45);
		backdrop-filter: blur(2px);
		z-index: 100;
	}

	.explain-drawer {
		position: fixed;
		top: 0;
		right: 0;
		bottom: 0;
		width: 480px;
		max-width: 90vw;
		background: var(--bg-surface-elevated);
		border-left: 1px solid var(--border-default);
		box-shadow: var(--shadow-xl);
		z-index: 101;
		display: flex;
		flex-direction: column;
		animation: slideInRight 0.25s cubic-bezier(0.16, 1, 0.3, 1);
	}

	@keyframes slideInRight {
		from {
			transform: translateX(100%);
		}
		to {
			transform: translateX(0);
		}
	}

	.drawer-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		padding: var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
		background: var(--bg-surface);
	}

	.header-left {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.badge-why {
		display: inline-block;
		font-size: var(--text-2xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.06em;
		color: var(--primary);
		background: var(--primary-subtle);
		padding: 2px 8px;
		border-radius: var(--radius-full);
		width: fit-content;
	}

	.drawer-title {
		margin: var(--space-1) 0 0 0;
		font-size: var(--text-base);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.3;
	}

	.icon-btn {
		background: transparent;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		color: var(--text-secondary);
		cursor: pointer;
		font-size: var(--text-sm);
		padding: var(--space-1) var(--space-2);
		transition: all 0.15s ease;
	}

	.icon-btn:hover {
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
		border-color: var(--border-default);
	}

	.back-btn {
		width: fit-content;
		font-weight: 500;
	}

	.close-btn {
		padding: var(--space-1-5) var(--space-2);
	}

	.drawer-body {
		flex: 1;
		overflow-y: auto;
		padding: var(--space-4);
		display: flex;
		flex-direction: column;
		gap: var(--space-4);
	}

	.loading-state {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		padding: var(--space-8);
		color: var(--text-muted);
	}

	.spinner {
		width: 32px;
		height: 32px;
		border: 3px solid var(--border-subtle);
		border-top-color: var(--primary);
		border-radius: 50%;
		animation: spin 0.8s linear infinite;
		margin-bottom: var(--space-3);
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	.value-card {
		padding: var(--space-4);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}

	.value-label {
		font-size: var(--text-xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.value-amount {
		font-family: var(--font-mono);
		font-size: var(--text-2xl);
		font-weight: 700;
		color: var(--text-primary);
	}

	.line-tag {
		font-family: var(--font-mono);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.section-card {
		padding: var(--space-4);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
	}

	.section-title {
		margin: 0 0 var(--space-2) 0;
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
	}

	.section-hint {
		margin: 0 0 var(--space-3) 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.formula-box {
		padding: var(--space-3);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		font-family: var(--font-mono);
		font-size: var(--text-sm);
		color: var(--text-primary);
		line-height: 1.5;
	}

	.inputs-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.input-row-btn {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: var(--space-2) var(--space-3);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		cursor: pointer;
		text-align: left;
		transition: all 0.15s ease;
		width: 100%;
	}

	.input-row-btn:hover {
		border-color: var(--primary);
		background: var(--primary-subtle);
	}

	.input-info {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.input-id {
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
	}

	.input-label {
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-primary);
	}

	.input-val-wrap {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.input-val {
		font-family: var(--font-mono);
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
	}

	.drill-arrow {
		color: var(--primary);
		font-size: var(--text-sm);
	}

	.citation-list {
		list-style: none;
		margin: 0;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.citation-item {
		display: flex;
		gap: var(--space-2);
		font-size: var(--text-xs);
		line-height: 1.4;
	}

	.cite-bullet {
		color: var(--primary);
	}

	.cite-link {
		color: var(--primary);
		text-decoration: none;
		font-weight: 500;
	}

	.cite-link:hover {
		text-decoration: underline;
	}

	.cite-text {
		color: var(--text-secondary);
	}
</style>
