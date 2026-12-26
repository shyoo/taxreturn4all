<script lang="ts">
	import Icon from './Icon.svelte';
	import { appState } from '../engine/state.svelte';
	import type { SummaryJurisdiction } from '../engine/types';
	import { formatMoney } from '../util/money';

	let pulsingById = $state<Record<string, boolean>>({});
	let prevById: Record<string, string> = {};
	let showDetails = $state(false);

	$effect(() => {
		// Watch deltaCounter to trigger smooth animation on each mutation
		if (appState.deltaCounter > 0) {
			for (const j of appState.summary.jurisdictions) {
				const prev = prevById[j.id] || '';
				const curr = j.refund_or_owed || '';
				if (prev && prev !== curr) {
					const id = j.id;
					pulsingById = { ...pulsingById, [id]: true };
					setTimeout(() => {
						pulsingById = { ...pulsingById, [id]: false };
					}, 700);
				}
				prevById[j.id] = curr;
			}
		}
	});

	function getDisplay(item: SummaryJurisdiction | undefined) {
		const val = item?.refund_or_owed || '+0.00';
		const agi = item?.agi || '0.00';
		const totalTax = item?.total_tax || '0.00';
		const isZeroAll =
			(val === '+0.00' || val === '-0.00' || val === '0.00') &&
			(agi === '0.00' || agi === '+0.00' || agi === '') &&
			(totalTax === '0.00' || totalTax === '+0.00' || totalTax === '');
		if (isZeroAll) {
			return { text: 'Enter income', formatted: 'Enter income', label: '', status: 'empty' };
		}
		const isPos = val.startsWith('+');
		const isNeg = val.startsWith('-');
		const clean = isPos || isNeg ? val.slice(1) : val;
		const formatted = formatMoney(clean, { showSign: false });
		if (isPos) {
			return { text: `+$${clean}`, formatted, label: 'Refund', status: 'refund' };
		} else if (isNeg) {
			return { text: `-$${clean}`, formatted, label: 'Owed', status: 'owed' };
		}
		return { text: '$0.00', formatted: '$0.00', label: 'Balanced', status: 'balanced' };
	}

	function getBadgeAriaLabel(
		item: SummaryJurisdiction | undefined,
		id: string,
		display: { label: string; formatted: string; status: string }
	): string {
		const code = id === 'us' ? 'Federal' : id.toUpperCase();
		const prefix =
			display.status === 'empty'
				? `${code} ${display.formatted}`
				: `${code} ${display.label}: ${display.formatted}`;
		if (id === 'us') return `${prefix} (Form 1040)`;
		if (id === 'ca') return `${prefix} (California 540)`;
		if (id === 'ny') return `${prefix} (New York IT-201)`;
		return item?.label ? `${prefix} (${item.label})` : prefix;
	}

	function getCardTitle(item: SummaryJurisdiction): string {
		if (item.id === 'ca') return 'California (Form 540)';
		if (item.id === 'ny') return 'New York (Form IT-201)';
		return item.label;
	}

	function getAgiLabel(item: SummaryJurisdiction): string {
		if (item.id === 'ca') return 'CA AGI:';
		if (item.id === 'ny') return 'NY AGI:';
		return `${item.id.toUpperCase()} AGI:`;
	}

	const usItem = $derived(appState.summary.jurisdictions.find((j) => j.id === 'us'));
	const stateItems = $derived(appState.summary.jurisdictions.filter((j) => j.id !== 'us'));
	const usDisplay = $derived(getDisplay(usItem));
</script>

<div class="meter-wrapper">
	<button
		type="button"
		class="meter-badge fed"
		class:pulse={!!pulsingById.us}
		class:is-refund={usDisplay.status === 'refund'}
		class:is-owed={usDisplay.status === 'owed'}
		class:is-empty={usDisplay.status === 'empty'}
		aria-label={getBadgeAriaLabel(usItem, 'us', usDisplay)}
		onclick={() => (showDetails = !showDetails)}
	>
		<span class="badge-flag">Federal</span>
		{#if usDisplay.label}
			<span class="badge-label">{usDisplay.label}:</span>
		{/if}
		<span class="badge-value">{usDisplay.formatted}</span>
	</button>

	{#each stateItems as item (item.id)}
		{@const display = getDisplay(item)}
		<button
			type="button"
			class={`meter-badge ${item.id}`}
			class:pulse={!!pulsingById[item.id]}
			class:is-refund={display.status === 'refund'}
			class:is-owed={display.status === 'owed'}
			class:is-empty={display.status === 'empty'}
			aria-label={getBadgeAriaLabel(item, item.id, display)}
			onclick={() => (showDetails = !showDetails)}
		>
			<span class="badge-flag">{item.id.toUpperCase()}</span>
			{#if display.label}
				<span class="badge-label">{display.label}:</span>
			{/if}
			<span class="badge-value">{display.formatted}</span>
		</button>
	{/each}

	{#if showDetails}
		<div class="popover-backdrop" onclick={() => (showDetails = false)} aria-hidden="true"></div>
		<div class="meter-popover" role="dialog" aria-label="Tax Calculation Summary">
			<div class="popover-header">
				<h3 class="popover-title">Tax Return Live Summary</h3>
				<button type="button" class="close-btn" onclick={() => (showDetails = false)} aria-label="Close summary">
					<Icon name="close" />
				</button>
			</div>

			<div class="popover-grid">
				<div class="jur-card">
					<div class="jur-title">Federal (Form 1040)</div>
					<div class="jur-stat">
						<span class="stat-name">Result:</span>
						<span class="stat-val bold" class:refund-text={usDisplay.status === 'refund'} class:owed-text={usDisplay.status === 'owed'}>
							{usDisplay.label} {usDisplay.formatted}
						</span>
					</div>
					<div class="jur-stat">
						<span class="stat-name">Total Tax:</span>
						<span class="stat-val">{formatMoney(usItem?.total_tax)}</span>
					</div>
					<div class="jur-stat">
						<span class="stat-name">AGI:</span>
						<span class="stat-val">{formatMoney(usItem?.agi)}</span>
					</div>
				</div>

				{#each stateItems as item (item.id)}
					{@const display = getDisplay(item)}
					<div class="jur-card">
						<div class="jur-title">{getCardTitle(item)}</div>
						<div class="jur-stat">
							<span class="stat-name">Result:</span>
							<span class="stat-val bold" class:refund-text={display.status === 'refund'} class:owed-text={display.status === 'owed'}>
								{display.label} {display.formatted}
							</span>
						</div>
						<div class="jur-stat">
							<span class="stat-name">Total Tax:</span>
							<span class="stat-val">{formatMoney(item.total_tax)}</span>
						</div>
						<div class="jur-stat">
							<span class="stat-name">{getAgiLabel(item)}</span>
							<span class="stat-val">{formatMoney(item.agi)}</span>
						</div>
					</div>
				{/each}
			</div>
		</div>
	{/if}
</div>

<style>
	.meter-wrapper {
		position: relative;
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.meter-badge {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: var(--space-1) var(--space-3);
		border-radius: var(--radius-full);
		font-size: var(--text-xs);
		font-weight: 500;
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		cursor: pointer;
		transition: transform 0.2s ease, box-shadow 0.2s ease, background-color 0.2s ease;
		user-select: none;
	}

	.meter-badge:hover {
		transform: translateY(-1px);
		box-shadow: var(--shadow-sm);
	}

	.meter-badge.is-empty {
		background: var(--bg-surface-sunken);
		border-color: var(--border-default);
		color: var(--text-secondary);
	}

	.meter-badge.is-empty .badge-value {
		font-weight: 500;
		color: var(--text-muted);
	}

	.meter-badge.is-refund {
		background-color: var(--refund-bg);
		border-color: var(--refund-border);
		color: var(--refund);
	}

	.meter-badge.is-owed {
		background-color: var(--owed-bg);
		border-color: var(--owed-border);
		color: var(--owed);
	}

	.badge-flag {
		font-weight: 700;
		font-size: var(--text-2xs);
		letter-spacing: 0.02em;
		padding: 1px 6px;
		background: rgba(0, 0, 0, 0.06);
		border-radius: var(--radius-sm);
	}

	.badge-label {
		color: var(--text-secondary);
	}

	.badge-value {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-weight: var(--weight-num);
	}

	.meter-badge.pulse {
		animation: deltaPulse 0.65s ease-out;
	}

	@keyframes deltaPulse {
		0% {
			transform: scale(1);
		}
		40% {
			transform: scale(1.08);
			box-shadow: 0 0 0 4px var(--primary-subtle);
		}
		100% {
			transform: scale(1);
		}
	}

	.popover-backdrop {
		position: fixed;
		top: 0;
		left: 0;
		right: 0;
		bottom: 0;
		z-index: 40;
	}

	.meter-popover {
		position: absolute;
		top: calc(100% + var(--space-2));
		right: 0;
		width: 320px;
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-lg);
		padding: var(--space-4);
		z-index: 50;
	}

	.popover-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		margin-bottom: var(--space-3);
	}

	.popover-title {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
	}

	.close-btn {
		background: transparent;
		border: none;
		color: var(--text-muted);
		cursor: pointer;
		padding: var(--space-1);
		font-size: var(--text-sm);
		border-radius: var(--radius-sm);
	}

	.close-btn:hover {
		color: var(--text-primary);
		background: var(--bg-surface-sunken);
	}

	.popover-grid {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		max-height: 70vh;
		overflow-y: auto;
	}

	.jur-card {
		padding: var(--space-3);
		border-radius: var(--radius-md);
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-subtle);
	}

	.jur-title {
		font-size: var(--text-xs);
		font-weight: 600;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
		margin-bottom: var(--space-2);
	}

	.jur-stat {
		display: flex;
		justify-content: space-between;
		font-size: var(--text-sm);
		margin-bottom: var(--space-1);
	}

	.stat-name {
		color: var(--text-secondary);
	}

	.stat-val {
		font-family: var(--font-sans);
		font-variant-numeric: tabular-nums;
		font-feature-settings: "tnum" 1, "cv02" 1, "cv03" 1, "cv04" 1, "cv11" 1;
		font-weight: 500;
	}

	.stat-val.bold {
		font-weight: 700;
	}

	.refund-text {
		color: var(--refund);
	}

	.owed-text {
		color: var(--owed);
	}
</style>
