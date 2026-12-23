<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import {
		allocationFactPairs,
		detectFamilySplitMode,
		parseOptionalMoneyCents,
		recommendedFamilySplit,
		type FamilySplitMode,
		type SharedHsaFamilyPool
	} from '../../engine/hsa';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';

	interface Props {
		pool: SharedHsaFamilyPool;
		taxpayerAllocRaw: unknown;
		spouseAllocRaw: unknown;
		taxpayerConfirmed: boolean;
		spouseConfirmed: boolean;
		taxpayerTotalContribCents: bigint;
		spouseTotalContribCents: bigint;
		excessCausedBySplit?: boolean;
		disabled?: boolean;
	}

	let {
		pool,
		taxpayerAllocRaw,
		spouseAllocRaw,
		taxpayerConfirmed,
		spouseConfirmed,
		taxpayerTotalContribCents,
		spouseTotalContribCents,
		excessCausedBySplit = false,
		disabled = false
	}: Props = $props();

	let customSelected = $state(false);

	const detectedMode = $derived<FamilySplitMode>(
		detectFamilySplitMode({
			taxpayerAllocRaw,
			spouseAllocRaw,
			poolCents: pool.poolCents
		})
	);

	const activeMode = $derived<FamilySplitMode>(
		customSelected || detectedMode === 'custom'
			? 'custom'
			: detectedMode === 'default_half'
				? 'half'
				: detectedMode
	);

	const hasExplicitAllocation = $derived(
		parseOptionalMoneyCents(taxpayerAllocRaw) !== null ||
			parseOptionalMoneyCents(spouseAllocRaw) !== null
	);

	const bothConfirmed = $derived(taxpayerConfirmed && spouseConfirmed);

	const currentTaxpayerCents = $derived(
		parseOptionalMoneyCents(taxpayerAllocRaw) ?? pool.halfTaxpayerCents
	);
	const currentSpouseCents = $derived(
		parseOptionalMoneyCents(spouseAllocRaw) ?? pool.halfSpouseCents
	);

	const allocationMismatch = $derived(
		hasExplicitAllocation && currentTaxpayerCents + currentSpouseCents !== pool.poolCents
	);

	const allocationNeedsConfirm = $derived(
		hasExplicitAllocation && !bothConfirmed
	);

	const hasAllocationDiagnostic = $derived(
		appState.diagnostics.some(
			(d) =>
				(d.severity === 'error' || d.severity === 'unsupported') &&
				(d.ids ?? []).some((id) => id.includes('family_allocation'))
		)
	);

	const showAttention = $derived(
		allocationMismatch || allocationNeedsConfirm || hasAllocationDiagnostic
	);

	const recommended = $derived(
		recommendedFamilySplit({
			poolCents: pool.poolCents,
			taxpayerTotalContribCents,
			spouseTotalContribCents
		})
	);

	function fmtWhole(cents: bigint): string {
		const showCents = cents % 100n !== 0n;
		return formatMoney(centsToMoney(cents), { showCents });
	}

	async function choosePreset(mode: 'all_taxpayer' | 'half' | 'all_spouse' | 'custom') {
		if (disabled) return;
		if (mode === 'custom') {
			customSelected = true;
			if (!hasExplicitAllocation) {
				await appState.setFacts(
					allocationFactPairs(recommended.taxpayerCents, recommended.spouseCents, true)
				);
			}
			return;
		}
		customSelected = false;
		if (mode === 'all_taxpayer') {
			await appState.setFacts(allocationFactPairs(pool.poolCents, 0n, true));
		} else if (mode === 'all_spouse') {
			await appState.setFacts(allocationFactPairs(0n, pool.poolCents, true));
		} else {
			await appState.setFacts(
				allocationFactPairs(pool.halfTaxpayerCents, pool.halfSpouseCents, true)
			);
		}
	}

	async function updateCustomShare(owner: 'taxpayer' | 'spouse', val: string) {
		if (disabled) return;
		let cents = moneyToCents(val);
		if (cents < 0n) cents = 0n;
		if (cents > pool.poolCents) cents = pool.poolCents;
		const other = pool.poolCents - cents;
		const tpCents = owner === 'taxpayer' ? cents : other;
		const spCents = owner === 'taxpayer' ? other : cents;
		await appState.setFacts(allocationFactPairs(tpCents, spCents, true));
	}

	async function toggleAgreement(checked: boolean) {
		if (disabled) return;
		await appState.setFacts([
			['us.hsa.taxpayer.is_family_allocation_confirmed', checked],
			['us.hsa.spouse.is_family_allocation_confirmed', checked]
		]);
	}

	const options = $derived([
		{
			id: 'all_taxpayer' as const,
			label: `All to you (${fmtWhole(pool.poolCents)} / $0)`
		},
		{
			id: 'half' as const,
			label: `Split 50/50 (${fmtWhole(pool.halfTaxpayerCents)} / ${fmtWhole(pool.halfSpouseCents)})`
		},
		{
			id: 'all_spouse' as const,
			label: `All to spouse ($0 / ${fmtWhole(pool.poolCents)})`
		},
		{
			id: 'custom' as const,
			label: 'Custom split'
		}
	]);
</script>

<section
	class="family-split-section"
	class:is-attention={excessCausedBySplit || showAttention}
	data-testid="hsa-family-split"
	aria-labelledby="hsa-family-split-heading"
>
	<div class="split-head">
		<h4 id="hsa-family-split-heading" class="split-heading">
			Shared Family HSA Limit (Form 8889 Line 6)
		</h4>
		<p class="split-copy">
			Because both you and your spouse have eligible HDHP coverage during {pool.sharedFamilyMonths === 12
				? 'all 12 months'
				: `${pool.sharedFamilyMonths} shared family months`}, the IRS treats you as sharing one
			<strong class="tabular-nums">{formatMoney(centsToMoney(pool.poolCents))}</strong> family limit
			(age 55+ $1,000 catch-up stays separate for each spouse on Line 7). By default, Form 8889 splits
			this pool 50/50 unless you both choose a different division.
		</p>
	</div>

	{#if excessCausedBySplit}
		<div class="split-alert" role="alert">
			<Icon name="warning" size={16} />
			<div class="split-alert-copy">
				<strong>Your combined contributions are within the {formatMoney(centsToMoney(pool.poolCents))} family limit.</strong>
				<span>
					The excess shown is only from the default 50/50 split ({fmtWhole(pool.halfTaxpayerCents)} each).
					{#if recommended.preset === 'all_taxpayer'}
						Choose <strong>All to you</strong> below to allocate the full limit to your HSA and clear it.
					{:else if recommended.preset === 'all_spouse'}
						Choose <strong>All to spouse</strong> below to allocate the full limit to your spouse's HSA and clear it.
					{:else}
						Choose <strong>Custom split</strong> below to match each spouse's contributions and clear it.
					{/if}
				</span>
			</div>
		</div>
	{/if}

	<div class="choice-row" role="radiogroup" aria-labelledby="hsa-family-split-heading">
		{#each options as opt (opt.id)}
			<label class="choice-pill" class:selected={activeMode === opt.id}>
				<input
					type="radio"
					name="hsa-family-split"
					value={opt.id}
					checked={activeMode === opt.id}
					{disabled}
					onchange={() => choosePreset(opt.id)}
				/>
				<span>{opt.label}</span>
			</label>
		{/each}
	</div>

	{#if activeMode === 'custom'}
		<div class="custom-split-row">
			<div class="custom-split-field">
				<MoneyInput
					id="hsa-family-split-taxpayer"
					label="Your share"
					value={centsToMoney(currentTaxpayerCents)}
					invalid={allocationMismatch}
					{disabled}
					onchange={(v) => updateCustomShare('taxpayer', v)}
				/>
			</div>
			<div class="custom-split-field">
				<MoneyInput
					id="hsa-family-split-spouse"
					label="Spouse's share"
					value={centsToMoney(currentSpouseCents)}
					invalid={allocationMismatch}
					{disabled}
					onchange={(v) => updateCustomShare('spouse', v)}
				/>
			</div>
		</div>
	{/if}

	{#if hasExplicitAllocation || activeMode === 'custom'}
		<label
			class="split-attestation"
			class:t4a-field-attention={showAttention}
		>
			<input
				type="checkbox"
				class="t4a-checkbox is-verified"
				checked={bothConfirmed}
				{disabled}
				onchange={(e) => toggleAgreement((e.currentTarget as HTMLInputElement).checked)}
			/>
			<span>Both spouses agree to this Form 8889 Line 6 family limit split</span>
		</label>
	{/if}

	{#if allocationMismatch}
		<p class="t4a-field-error" role="alert">
			Your share and your spouse's share must add up to {formatMoney(centsToMoney(pool.poolCents))}.
		</p>
	{:else if allocationNeedsConfirm}
		<p class="t4a-field-error" role="alert">
			Confirm that both spouses agree to this split to apply it on Form 8889 Line 6.
		</p>
	{/if}
</section>

<style>
	.family-split-section {
		border-top: 1px solid var(--border-subtle);
		padding: var(--space-2-5) 0 0 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
	}

	.family-split-section.is-attention {
		border-left: 3px solid var(--error);
		padding-left: var(--space-3);
	}

	.split-head {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.split-heading {
		margin: 0;
		font-size: var(--text-2xs);
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: var(--text-muted);
	}

	.split-copy {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.split-copy strong {
		color: var(--text-primary);
	}

	.split-alert {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		border-left: 3px solid var(--error);
		background: var(--error-bg);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		color: var(--text-primary);
		line-height: 1.45;
	}

	.split-alert :global(svg) {
		color: var(--error);
		margin-top: 2px;
		flex-shrink: 0;
	}

	.split-alert-copy {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}

	.split-alert-copy span {
		color: var(--text-secondary);
	}

	.split-alert-copy span strong {
		color: var(--text-primary);
	}

	.choice-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.choice-pill {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		min-height: 32px;
		padding: var(--space-1) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		transition: border-color 0.15s ease, background 0.15s ease;
	}

	.choice-pill:hover {
		border-color: var(--border-strong);
	}

	.choice-pill.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.choice-pill input {
		accent-color: var(--primary);
		margin: 0;
	}

	.choice-pill:focus-within {
		outline: 2px solid var(--focus-ring);
		outline-offset: 1px;
	}

	.custom-split-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3);
		align-items: start;
	}

	.custom-split-field {
		width: 100%;
		max-width: 12rem;
	}

	.split-attestation {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		align-self: flex-start;
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.t4a-field-error {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--error);
	}
</style>
