<script lang="ts">
	import { onMount } from 'svelte';
	import {
		analyze1099BReporting,
		format1099BCategoryBadge,
		normalize1099BDateInput,
		type Form1099BEntryMode,
		type Form1099BLine
	} from '../util/form1099b';
	import Icon from './Icon.svelte';
	import MoneyInput from './MoneyInput.svelte';

	/**
	 * Modal editor for one Form 1099-B transaction line inside a multi-line brokerage statement.
	 *
	 * docs/UI_GUIDELINES.md Rule 4b: adding or editing a record/line opens a modal dialog rather
	 * than expanding an editor inline. Changes stay in local draft state until saved.
	 */
	interface Props {
		mode: 'add' | 'edit';
		initial: Form1099BLine;
		payerName?: string;
		lineNumber?: number;
		busy?: boolean;
		onsave: (line: Form1099BLine, addAnother: boolean) => void;
		onremove?: () => void;
		onclose: () => void;
	}

	let {
		mode,
		initial,
		payerName = '',
		lineNumber,
		busy = false,
		onsave,
		onremove,
		onclose
	}: Props = $props();

	// Mounted fresh per open; initial is intentionally snapshotted once.
	// svelte-ignore state_referenced_locally
	let draft = $state<Form1099BLine>({ ...initial });
	let firstInputEl = $state<HTMLInputElement | null>(null);

	const analysis = $derived(
		analyze1099BReporting(draft as unknown as Record<string, string | undefined>)
	);
	const isCovered = $derived(
		draft.box12_basis_reported === 'true' && draft.box5_noncovered !== 'true'
	);
	const isNoncovered = $derived(
		!isCovered && (draft.box5_noncovered === 'true' || draft.box12_basis_reported === 'false')
	);
	const categoryBadge = $derived(format1099BCategoryBadge(draft));
	const title = $derived(
		mode === 'add'
			? `Add 1099-B transaction line${lineNumber ? ` (#${lineNumber})` : ''}`
			: `Edit 1099-B transaction line${lineNumber ? ` #${lineNumber}` : ''}`
	);

	onMount(() => {
		firstInputEl?.focus();
	});

	function patch(updates: Partial<Form1099BLine>) {
		draft = { ...draft, ...updates };
	}

	function setEntryMode(nextMode: Form1099BEntryMode) {
		patch({ entry_mode: nextMode });
	}

	function handleCoveredToggle(covered: boolean) {
		if (covered) {
			patch({
				box12_basis_reported: 'true',
				box5_noncovered: 'false'
			});
		} else {
			patch({
				box12_basis_reported: 'false',
				box5_noncovered: 'true'
			});
		}
	}

	function commit(addAnother: boolean) {
		const cleaned: Form1099BLine = {
			...draft,
			box1a_description: draft.box1a_description.trim(),
			box1b_date_acquired: normalize1099BDateInput(draft.box1b_date_acquired),
			box1c_date_sold: normalize1099BDateInput(draft.box1c_date_sold),
			box2_term: draft.box2_term || 'long'
		};
		onsave(cleaned, addAnother);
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
		aria-labelledby="form-1099b-line-dialog-title"
		data-testid="form-1099b-line-dialog"
	>
		<div class="modal-header">
			<div>
				<h3 id="form-1099b-line-dialog-title" class="modal-title">{title}</h3>
				<p class="modal-sub">
					{#if payerName.trim()}
						<span>{payerName.trim()}</span>
						<span> · </span>
					{/if}
					<span class="cat-tag">{categoryBadge}</span>
				</p>
			</div>
			<button
				type="button"
				class="modal-close-btn"
				aria-label="Close transaction line editor"
				disabled={busy}
				onclick={onclose}
			>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="modal-body">
			<div class="mode-block">
				<span class="field-label">Entry mode</span>
				<div class="radio-mode-row" role="radiogroup" aria-label="1099-B line entry mode">
					<label class="mode-radio-label">
						<input
							type="radio"
							name="f1099b-line-entry-mode"
							value="individual"
							checked={draft.entry_mode === 'individual'}
							onchange={() => setEntryMode('individual')}
						/>
						<span>Individual transaction (recommended — prints on Form 8949)</span>
					</label>
					<label class="mode-radio-label">
						<input
							type="radio"
							name="f1099b-line-entry-mode"
							value="summary"
							checked={draft.entry_mode === 'summary'}
							onchange={() => setEntryMode('summary')}
						/>
						<span>Category summary (totals only)</span>
					</label>
				</div>
			</div>

			<div class="line-grid-12">
				{#if draft.entry_mode === 'individual'}
					<label class="field-cell span-6">
						<span class="field-label">Box 1a · Description of property</span>
						<input
							bind:this={firstInputEl}
							type="text"
							class="line-input size-md"
							aria-label="Box 1a Description of property"
							placeholder="e.g. 100 sh AAPL"
							value={draft.box1a_description}
							oninput={(e) =>
								patch({ box1a_description: (e.currentTarget as HTMLInputElement).value })}
						/>
					</label>

					<label class="field-cell span-3">
						<span class="field-label">Box 1b · Date acquired</span>
						<input
							type="text"
							class="line-input size-date"
							aria-label="Box 1b Date acquired"
							placeholder="YYYY-MM-DD or Various"
							value={draft.box1b_date_acquired}
							onchange={(e) =>
								patch({
									box1b_date_acquired: normalize1099BDateInput(
										(e.currentTarget as HTMLInputElement).value
									)
								})}
						/>
					</label>

					<label class="field-cell span-3">
						<span class="field-label">Box 1c · Date sold</span>
						<input
							type="text"
							class="line-input size-date"
							aria-label="Box 1c Date sold or disposed"
							placeholder="YYYY-MM-DD"
							value={draft.box1c_date_sold}
							onchange={(e) =>
								patch({
									box1c_date_sold: normalize1099BDateInput(
										(e.currentTarget as HTMLInputElement).value
									)
								})}
						/>
					</label>
				{/if}

				<div class="field-cell span-4">
					<span class="field-label">Box 1d · Proceeds</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Box 1d Proceeds"
							value={draft.box1d_proceeds}
							onchange={(val) => patch({ box1d_proceeds: val })}
						/>
					</div>
				</div>

				{#if !isNoncovered || Boolean(draft.box1e_basis)}
					<div class="field-cell span-4">
						<span class="field-label">Box 1e · Cost or other basis</span>
						<div class="money-bound">
							<MoneyInput
								ariaLabel="Box 1e Cost or other basis"
								value={draft.box1e_basis}
								onchange={(val) => patch({ box1e_basis: val })}
							/>
						</div>
					</div>
				{/if}

				{#if isNoncovered || Boolean(draft.correct_basis)}
					<div class="field-cell span-4">
						<span class="field-label">Cost basis (not reported to IRS)</span>
						<div class="money-bound">
							<MoneyInput
								ariaLabel="Cost basis not reported to IRS"
								value={draft.correct_basis}
								onchange={(val) => patch({ correct_basis: val })}
							/>
						</div>
						<span class="field-hint">
							Use broker supplemental statement basis. Verify RSU/ESPP matches W-2 income.
						</span>
					</div>
				{/if}

				<div class="field-cell span-4">
					<span class="field-label">Box 1g · Wash sale loss disallowed</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Box 1g Wash sale loss disallowed"
							value={draft.box1g_wash_sale}
							onchange={(val) => patch({ box1g_wash_sale: val })}
						/>
					</div>
				</div>

				<label class="field-cell span-6">
					<span class="field-label">Box 2 · Holding period</span>
					<select
						class="line-input size-md"
						aria-label="Box 2 Holding period"
						value={draft.box2_term || 'long'}
						onchange={(e) => patch({ box2_term: (e.currentTarget as HTMLSelectElement).value })}
					>
						<option value="short">Short-term (held 1 year or less)</option>
						<option value="long">Long-term (held more than 1 year)</option>
					</select>
				</label>

				<div class="field-cell span-4">
					<span class="field-label">Box 4 · Federal tax withheld</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Box 4 Federal income tax withheld"
							value={draft.box4_withholding}
							onchange={(val) => patch({ box4_withholding: val })}
						/>
					</div>
				</div>
			</div>

			<div class="switch-block">
				<span class="field-label">Boxes 5 / 12 · Did your broker report cost basis to the IRS?</span>
				<label class="switch-row">
					<input
						type="checkbox"
						role="switch"
						class="t4a-switch"
						checked={isCovered}
						onchange={(e) => handleCoveredToggle((e.currentTarget as HTMLInputElement).checked)}
					/>
					<span>
						{#if isCovered}
							Yes — Covered security (basis reported to IRS)
						{:else}
							No — Noncovered security (basis not reported to IRS)
						{/if}
					</span>
				</label>
			</div>

			{#if analysis.requiresAttachmentWarning}
				<div
					class="exception2-callout"
					role="status"
					data-testid="form-1099b-line-exception2-warning"
				>
					<span class="exception2-icon" aria-hidden="true">
						<Icon name="warning" size={16} />
					</span>
					<div class="exception2-copy">
						<strong>IRS Form 8949 Exception 2 — Attachment Required</strong>
						<p>
							Because this non-direct sale is
							{draft.entry_mode === 'summary'
								? 'in category summary mode'
								: analysis.hasVariousDate
									? 'using “Various” for a date'
									: 'missing Box 1a, 1b, or 1c'}, Form 8949 will print
							<em>“See Attached Statement”</em> with Code <strong>M</strong>, and you must attach
							your broker’s original Form 1099-B transaction detail statement when mailing your
							paper return.
						</p>
					</div>
				</div>
			{/if}
		</div>

		<div class="modal-footer">
			<div>
				{#if mode === 'edit' && onremove}
					<button
						type="button"
						class="btn-danger-ghost"
						disabled={busy}
						onclick={onremove}
					>
						<Icon name="trash" size={13} />
						<span>Remove line</span>
					</button>
				{/if}
			</div>
			<div class="footer-actions">
				<button type="button" class="btn btn-secondary" disabled={busy} onclick={onclose}>
					Cancel
				</button>
				{#if mode === 'add'}
					<button
						type="button"
						class="btn btn-secondary"
						data-testid="form-1099b-line-save-another"
						disabled={busy}
						onclick={() => commit(true)}
					>
						<Icon name="plus" size={13} />
						<span>Save &amp; add another</span>
					</button>
				{/if}
				<button
					type="button"
					class="btn btn-primary"
					data-testid="form-1099b-line-save"
					disabled={busy}
					onclick={() => commit(false)}
				>
					<Icon name="save" size={13} />
					<span>Save line</span>
				</button>
			</div>
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 80;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
		background: color-mix(in srgb, var(--bg-canvas) 30%, rgba(15, 23, 42, 0.56));
	}

	.modal-dialog {
		width: min(44rem, 100%);
		max-height: min(90vh, 48rem);
		display: flex;
		flex-direction: column;
		overflow: hidden;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-lg);
		background: var(--bg-surface);
		box-shadow: var(--shadow-lg);
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
	}

	.modal-title {
		margin: 0;
		font-size: var(--text-md);
		font-weight: 700;
		color: var(--text-primary);
	}

	.modal-sub {
		margin: 2px 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.cat-tag {
		font-weight: 600;
		color: var(--text-primary);
	}

	.modal-close-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 30px;
		height: 30px;
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text-secondary);
		cursor: pointer;
	}

	.modal-close-btn:hover {
		background: var(--bg-surface-sunken);
		color: var(--text-primary);
	}

	.modal-body {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		padding: var(--space-3-5, var(--space-4)) var(--space-4);
		overflow-y: auto;
	}

	.mode-block,
	.switch-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.radio-mode-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3);
	}

	.mode-radio-label,
	.switch-row {
		display: inline-flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.line-grid-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
	}

	.field-cell {
		display: flex;
		flex-direction: column;
		gap: 4px;
		min-width: 0;
	}

	.span-3 {
		grid-column: span 3;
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

	.line-input {
		width: 100%;
		min-height: 32px;
		padding: var(--space-1) var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.line-input.size-date {
		max-width: 11.5rem;
	}

	.line-input.size-md {
		max-width: 22rem;
	}

	.money-bound {
		width: 100%;
		max-width: 12.5rem;
	}

	.exception2-callout {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-2-5);
		border: 1px solid var(--warning-border);
		border-left: 3px solid var(--warning);
		border-radius: var(--radius-sm);
		background: var(--warning-bg);
		color: var(--text-primary);
		font-size: var(--text-xs);
		line-height: 1.4;
	}

	.exception2-icon {
		color: var(--warning);
		flex-shrink: 0;
		margin-top: 1px;
	}

	.exception2-copy > strong {
		display: block;
		margin-bottom: 2px;
	}

	.exception2-copy p {
		margin: 0;
		color: var(--text-secondary);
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
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.footer-actions .btn {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
		padding: var(--space-1-5) var(--space-3);
		border-radius: var(--radius-sm);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.footer-actions .btn-secondary {
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
	}

	.footer-actions .btn-secondary:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
		border-color: var(--border-strong, var(--border-default));
	}

	.footer-actions .btn-primary {
		border: 1px solid var(--primary);
		background: var(--primary);
		color: #ffffff;
	}

	.footer-actions .btn-primary:hover:not(:disabled) {
		filter: brightness(0.95);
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
		.line-grid-12 {
			grid-template-columns: 1fr;
		}
		.span-3,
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
