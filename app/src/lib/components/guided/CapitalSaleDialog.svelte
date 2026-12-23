<script lang="ts">
	import { onMount } from 'svelte';
	import { capitalSaleMissingFields } from '../../engine/progress';
	import { centsToMoney, formatMoney } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import ProgressDot from '../ProgressDot.svelte';
	import { computeCapitalSaleNetCents, inferHoldingTermFromDates } from './guidedMoney';
	import { formatDateForDisplay, normalizeDateToIso } from './rentalDepreciation';

	/**
	 * Modal editor for one crypto / non-1099-B capital sale (Form 8949 lot).
	 *
	 * docs/UI_GUIDELINES.md Rule 4b: adding or editing a record never expands an editor
	 * inline in the middle of a guided page — it opens in this dialog. The dialog edits a
	 * local draft; nothing reaches the engine until `Save sale`, and `Cancel` discards it.
	 */
	interface Props {
		mode: 'add' | 'edit';
		initial: Record<string, string>;
		highlightIssues?: boolean;
		focusField?: 'proceeds' | 'basis' | 'verification' | null;
		busy?: boolean;
		error?: string;
		onsave: (data: Record<string, string>) => void;
		onremove?: () => void;
		onclose: () => void;
	}

	let {
		mode,
		initial,
		highlightIssues = mode === 'edit',
		focusField = null,
		busy = false,
		error = '',
		onsave,
		onremove,
		onclose
	}: Props = $props();

	// The dialog is mounted fresh for every open, so `initial` is only read once.
	// svelte-ignore state_referenced_locally
	let draft = $state<Record<string, string>>({
		...initial,
		date_acquired: initial.date_acquired ? formatDateForDisplay(initial.date_acquired) : '',
		date_sold: initial.date_sold ? formatDateForDisplay(initial.date_sold) : ''
	});
	// svelte-ignore state_referenced_locally
	let showFieldIssues = $state(highlightIssues);
	let firstInputEl = $state<HTMLInputElement | null>(null);
	let recordsCheckboxEl = $state<HTMLInputElement | null>(null);
	let washCheckboxEl = $state<HTMLInputElement | null>(null);

	const isDigital = $derived(draft.digital_asset === 'true');
	const netCents = $derived(computeCapitalSaleNetCents(draft));
	const recordsOk = $derived(draft.records_complete === 'true');
	const washOk = $derived(draft.wash_sale_reviewed === 'true');
	const fieldIssues = $derived(capitalSaleMissingFields(draft));
	const proceedsAttention = $derived(showFieldIssues && fieldIssues.missingProceeds);
	const basisAttention = $derived(showFieldIssues && fieldIssues.missingBasis);
	const recordsAttention = $derived(showFieldIssues && fieldIssues.missingRecords);
	const washAttention = $derived(showFieldIssues && fieldIssues.missingWash);
	const verificationAttention = $derived(recordsAttention || washAttention);
	const anyAttention = $derived(
		proceedsAttention || basisAttention || verificationAttention
	);
	const fixSummaryParts = $derived.by(() => {
		const parts: string[] = [];
		if (proceedsAttention) parts.push('Proceeds');
		if (basisAttention) parts.push('Cost basis (a blank basis is never treated as $0)');
		if (verificationAttention) parts.push('record verification checkboxes');
		return parts;
	});
	const formBox = $derived(
		isDigital ? (draft.term === 'long' ? 'L' : 'I') : draft.term === 'long' ? 'F' : 'C'
	);
	const title = $derived(
		`${mode === 'add' ? 'Add' : 'Edit'} ${isDigital ? 'crypto sale' : 'non-1099-B sale'}`
	);

	onMount(() => {
		if (focusField === 'proceeds' || (!focusField && proceedsAttention)) {
			document.getElementById('capital-sale-proceeds')?.focus();
			return;
		}
		if (focusField === 'basis' || (!focusField && basisAttention)) {
			document.getElementById('capital-sale-basis')?.focus();
			return;
		}
		if (focusField === 'verification') {
			if (!recordsOk) {
				recordsCheckboxEl?.focus();
				return;
			}
			if (!washOk) {
				washCheckboxEl?.focus();
				return;
			}
		}
		firstInputEl?.focus();
	});

	function patch(updates: Record<string, string>) {
		const next = { ...draft, ...updates };
		if ('date_acquired' in updates || 'date_sold' in updates) {
			const inferred = inferHoldingTermFromDates(
				normalizeDateToIso(next.date_acquired ?? ''),
				normalizeDateToIso(next.date_sold ?? '')
			);
			if (inferred) next.term = inferred;
		}
		draft = next;
	}

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape' && !busy) {
			e.preventDefault();
			e.stopPropagation();
			onclose();
		}
	}
</script>

<svelte:window onkeydown={handleKeyDown} />

<div
	class="modal-backdrop"
	role="presentation"
	onclick={(e) => {
		if (e.target === e.currentTarget && !busy) onclose();
	}}
>
	<div
		class="modal-dialog"
		role="dialog"
		aria-modal="true"
		aria-labelledby="capital-sale-dialog-title"
		data-testid="capital-sale-dialog"
	>
		<div class="modal-header">
			<div>
				<h3 id="capital-sale-dialog-title" class="modal-title">{title}</h3>
				<p class="modal-sub">
					Computed gain / (loss):
					<strong class="sale-net-val tabular-nums" class:val-gain={netCents > 0n} class:val-loss={netCents < 0n}>
						{formatMoney(centsToMoney(netCents))}
					</strong>
					<span>→ IRS Form 8949 ({draft.term === 'long' ? 'Long-term' : 'Short-term'}, Box {formBox})</span>
				</p>
			</div>
			<button type="button" class="modal-close-btn" aria-label="Close sale editor" disabled={busy} onclick={onclose}>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="modal-body">
			{#if anyAttention}
				<div
					class="dialog-attention-banner"
					role="alert"
					data-testid="capital-sale-fix-banner"
				>
					<ProgressDot status="attention" />
					<span>
						<strong>Needs fix:</strong> Enter {fixSummaryParts.join(', ')}.
					</span>
				</div>
			{/if}

			<div class="sale-grid-12">
				<label class="field-cell span-6">
					<span class="field-label">Asset description</span>
					<input
						bind:this={firstInputEl}
						type="text"
						class="sale-input size-md"
						placeholder="e.g. 0.15 ETH, Bitcoin, SOL"
						value={draft.description ?? ''}
						oninput={(e) => patch({ description: (e.currentTarget as HTMLInputElement).value })}
					/>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Exchange or wallet (optional)</span>
					<input
						type="text"
						class="sale-input size-md"
						placeholder="e.g. Coinbase, Kraken, self-custody"
						value={draft.exchange ?? ''}
						oninput={(e) => patch({ exchange: (e.currentTarget as HTMLInputElement).value })}
					/>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Asset type</span>
					<select
						class="sale-input size-md"
						value={isDigital ? 'crypto' : 'other'}
						onchange={(e) => {
							const crypto = (e.currentTarget as HTMLSelectElement).value === 'crypto';
							patch({ asset_class: crypto ? 'crypto' : 'other', digital_asset: crypto ? 'true' : 'false' });
						}}
					>
						<option value="crypto">Crypto / Digital asset</option>
						<option value="other">Other non-1099-B asset</option>
					</select>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Holding period</span>
					<select
						class="sale-input size-md"
						value={draft.term || 'short'}
						onchange={(e) => patch({ term: (e.currentTarget as HTMLSelectElement).value })}
					>
						<option value="short">Short-term (held 1 year or less)</option>
						<option value="long">Long-term (held more than 1 year)</option>
					</select>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Date acquired (optional)</span>
					<input
						type="text"
						class="sale-input size-date"
						placeholder="MM/DD/YYYY or Various"
						value={draft.date_acquired ?? ''}
						onchange={(e) => patch({ date_acquired: (e.currentTarget as HTMLInputElement).value })}
					/>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Date sold (optional)</span>
					<input
						type="text"
						class="sale-input size-date"
						placeholder="MM/DD/YYYY"
						value={draft.date_sold ?? ''}
						onchange={(e) => patch({ date_sold: (e.currentTarget as HTMLInputElement).value })}
					/>
				</label>

				<div class="field-cell span-4" class:t4a-field-attention={proceedsAttention}>
					<span class="field-label">Proceeds (sale amount)</span>
					<div class="money-bound">
						<MoneyInput
							id="capital-sale-proceeds"
							ariaLabel="Crypto or capital sale proceeds"
							placeholder="$0.00"
							value={draft.proceeds ?? ''}
							invalid={proceedsAttention}
							ariaDescribedby={proceedsAttention ? 'capital-sale-proceeds-error' : ''}
							onchange={(val) => patch({ proceeds: val })}
						/>
					</div>
					{#if proceedsAttention}
						<span id="capital-sale-proceeds-error" class="t4a-field-error" role="alert">
							Required — enter total proceeds received.
						</span>
					{:else}
						<span class="field-hint">Total USD value received when sold or swapped.</span>
					{/if}
				</div>

				<div class="field-cell span-4" class:t4a-field-attention={basisAttention}>
					<span class="field-label">Cost basis (what you paid)</span>
					<div class="money-bound">
						<MoneyInput
							id="capital-sale-basis"
							ariaLabel="Crypto or capital sale cost basis"
							placeholder="$0.00"
							value={draft.basis ?? ''}
							invalid={basisAttention}
							ariaDescribedby={basisAttention ? 'capital-sale-basis-error' : ''}
							onchange={(val) => patch({ basis: val })}
						/>
					</div>
					{#if basisAttention}
						<span id="capital-sale-basis-error" class="t4a-field-error" role="alert">
							Required — enter what you paid (blank is never treated as $0).
						</span>
					{:else}
						<span class="field-hint">Purchase price plus acquisition fees (required by IRS).</span>
					{/if}
				</div>

				<div class="field-cell span-4">
					<span class="field-label">Selling / network fees (optional)</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Selling or network gas fees"
							placeholder="$0.00"
							value={draft.selling_expenses ?? ''}
							onchange={(val) => patch({ selling_expenses: val })}
						/>
					</div>
					<span class="field-hint">Only if not already subtracted from proceeds (Form 8949 code E).</span>
				</div>
			</div>

			<div class="attestation-block" class:is-attention={verificationAttention}>
				<div class="attestation-head">
					<span class="attestation-title">
						<Icon name={recordsOk && washOk ? 'check' : 'handPointer'} size={14} />
						<span>Required record verification (for IRS Form 8949)</span>
					</span>
				</div>
				<label class="attest-row" class:t4a-field-attention={recordsAttention}>
					<input
						bind:this={recordsCheckboxEl}
						type="checkbox"
						class="t4a-checkbox is-verified"
						checked={recordsOk}
						onchange={(e) => patch({ records_complete: (e.currentTarget as HTMLInputElement).checked ? 'true' : 'false' })}
					/>
					<span>
						<strong>Basis &amp; holding period verified</strong> — I have exchange statements or purchase records supporting the proceeds, cost basis, and holding period above.
					</span>
				</label>
				<label class="attest-row" class:t4a-field-attention={washAttention}>
					<input
						bind:this={washCheckboxEl}
						type="checkbox"
						class="t4a-checkbox is-verified"
						checked={washOk}
						onchange={(e) => patch({ wash_sale_reviewed: (e.currentTarget as HTMLInputElement).checked ? 'true' : 'false' })}
					/>
					<span>
						<strong>Wash-sale &amp; record review completed</strong> — Checked that no disallowed wash-sale loss applies to this sale (always check if reporting a gain).
					</span>
				</label>
			</div>

			{#if error}
				<p class="dialog-error" role="alert">{error}</p>
			{/if}
		</div>

		<div class="modal-footer">
			<div>
				{#if mode === 'edit' && onremove}
					<button type="button" class="btn-danger-ghost" disabled={busy} onclick={onremove}>
						<Icon name="trash" size={14} />
						<span>Remove sale</span>
					</button>
				{/if}
			</div>
			<div class="footer-actions">
				<button type="button" class="btn btn-secondary btn-sm" disabled={busy} onclick={onclose}>Cancel</button>
				<button
					type="button"
					class="btn btn-primary btn-sm"
					disabled={busy}
					onclick={() =>
						onsave({
							...draft,
							date_acquired: normalizeDateToIso(draft.date_acquired ?? ''),
							date_sold: normalizeDateToIso(draft.date_sold ?? '')
						})}
				>
					<Icon name="save" size={14} />
					<span>Save sale</span>
				</button>
			</div>
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 300;
		background: rgba(15, 23, 42, 0.48);
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
	}

	.modal-dialog {
		width: min(760px, 100%);
		max-height: min(90vh, 760px);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-lg);
		display: flex;
		flex-direction: column;
		overflow: hidden;
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3-5) var(--space-4) var(--space-3);
		border-bottom: 1px solid var(--border-subtle);
	}

	.modal-title {
		margin: 0 0 2px 0;
		font-size: var(--text-base);
		font-weight: 700;
		color: var(--text-primary);
	}

	.modal-sub {
		margin: 0;
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.sale-net-val {
		font-family: var(--font-mono);
		font-size: var(--text-sm);
		color: var(--text-primary);
	}

	.sale-net-val.val-gain {
		color: var(--primary);
	}

	.sale-net-val.val-loss {
		color: var(--refund);
	}

	.modal-close-btn {
		flex-shrink: 0;
		width: 28px;
		height: 28px;
		border-radius: var(--radius-md);
		border: 1px solid transparent;
		background: transparent;
		color: var(--text-secondary);
		display: inline-flex;
		align-items: center;
		justify-content: center;
		cursor: pointer;
	}

	.modal-close-btn:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
	}

	.modal-body {
		flex: 1 1 auto;
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
	}

	.sale-grid-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.field-cell {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.span-4 {
		grid-column: span 4;
	}
	.span-6 {
		grid-column: span 6;
	}

	.field-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.field-hint {
		font-size: var(--text-2xs);
		color: var(--text-muted);
		line-height: 1.35;
	}

	.sale-input {
		width: 100%;
		min-height: 32px;
		padding: var(--space-1) var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.sale-input.size-date {
		max-width: 12.5rem;
	}

	.sale-input.size-md {
		max-width: 22rem;
	}

	.money-bound {
		width: 100%;
		max-width: 13.5rem;
	}

	.dialog-attention-banner {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		border: 1px solid var(--error-border);
		border-left: 3px solid var(--error);
		border-radius: var(--radius-sm);
		background: var(--error-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.4;
	}

	.dialog-attention-banner strong {
		color: var(--error);
	}

	.attestation-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.attestation-block.is-attention {
		border-top-color: transparent;
		border-left: 3px solid var(--error);
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-sm);
		background: var(--error-bg);
	}

	.attestation-block.is-attention .attestation-title {
		color: var(--error);
	}

	.attestation-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.attestation-title {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 700;
		color: var(--text-primary);
	}

	.attest-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
		cursor: pointer;
	}

	.attest-row strong {
		color: var(--text-primary);
	}

	.dialog-error {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-left: 2px solid var(--error);
		border-radius: var(--radius-sm);
		background: var(--error-bg);
		color: var(--error);
		font-size: var(--text-xs);
	}

	.modal-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2-5) var(--space-4);
		border-top: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
	}

	.footer-actions {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	.footer-actions .btn {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}

	.btn-danger-ghost {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		border: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--owed);
		border-radius: var(--radius-sm);
		padding: var(--space-1) var(--space-2);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.btn-danger-ghost:hover:not(:disabled) {
		background: var(--owed-bg);
		border-color: var(--owed-border);
	}

	@media (max-width: 640px) {
		.sale-grid-12 {
			grid-template-columns: 1fr;
		}
		.span-4,
		.span-6 {
			grid-column: span 1;
		}
		.modal-footer {
			flex-direction: column-reverse;
			align-items: stretch;
		}
		.footer-actions {
			justify-content: flex-end;
		}
	}
</style>
