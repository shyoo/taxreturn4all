<script lang="ts">
	import { onMount } from 'svelte';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import { computePointsDeduction, type MortgagePointsInput } from './mortgageHelper';
	import { formatDateForDisplay, normalizeDateToIso } from './rentalDepreciation';

	/**
	 * Modal editor for one mortgage or refinance points schedule (`us.scha.mortgage.points.<n>.*`).
	 *
	 * docs/UI_GUIDELINES.md Rule 4b: edits a local draft in a centered dialog so nothing expands
	 * inline mid-page. Calculates exact BigInt-cent deductible points per IRS Pub. 936 pp. 8–9 and
	 * stores the schedule in `.t4a` carryover history for automatic next-year roll-forward.
	 */
	interface Props {
		mode: 'add' | 'edit';
		taxYear: number;
		initial: MortgagePointsInput;
		busy?: boolean;
		error?: string;
		onsave: (input: MortgagePointsInput) => void;
		onremove?: () => void;
		onclose: () => void;
	}

	let { mode, taxYear, initial, busy = false, error = '', onsave, onremove, onclose }: Props =
		$props();

	// Mounted fresh per open so `initial` is captured once into the local draft.
	// svelte-ignore state_referenced_locally
	let draft = $state<MortgagePointsInput>({
		...initial,
		pointsDate: initial.pointsDate ? formatDateForDisplay(initial.pointsDate) : ''
	});
	// svelte-ignore state_referenced_locally
	let termText = $state(String(initial.termMonths || 360));
	// svelte-ignore state_referenced_locally
	let paymentsText = $state(String(initial.paymentsThisYear ?? 12));
	let firstInputEl = $state<HTMLInputElement | null>(null);

	const effectiveTerm = $derived.by(() => {
		const n = Number.parseInt(termText.trim(), 10);
		return Number.isFinite(n) && n >= 0 ? n : 0;
	});
	const effectivePayments = $derived.by(() => {
		const n = Number.parseInt(paymentsText.trim(), 10);
		return Number.isFinite(n) && n >= 0 ? n : 0;
	});

	const liveDraft = $derived<MortgagePointsInput>({
		...draft,
		termMonths: effectiveTerm,
		paymentsThisYear: effectivePayments
	});

	const preview = $derived(computePointsDeduction(liveDraft));
	const paidCents = $derived(moneyToCents(draft.pointsPaid));

	const termError = $derived.by(() => {
		if (draft.hasEnded) return '';
		if (effectiveTerm <= 0 || effectiveTerm > 600) {
			return 'Enter loan term in months (e.g. 360 for 30 yr, 180 for 15 yr).';
		}
		return '';
	});

	const paymentsError = $derived.by(() => {
		if (draft.hasEnded) return '';
		if (effectivePayments < 0 || effectivePayments > 12) {
			return 'Enter monthly payments made during the tax year (0–12).';
		}
		if (effectiveTerm > 0 && effectivePayments > effectiveTerm) {
			return 'Cannot exceed total loan term.';
		}
		return '';
	});

	const canSave = $derived(
		paidCents > 0n &&
			draft.isEligible &&
			!termError &&
			!paymentsError &&
			!(draft.hasEnded && draft.isSameLenderRefinance)
	);

	onMount(() => {
		firstInputEl?.focus();
	});

	function handleKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape' && !busy) {
			e.preventDefault();
			e.stopPropagation();
			onclose();
		}
	}

	function setLoanType(next: 'refinance' | 'purchase') {
		draft.loanType = next;
		if (next === 'refinance') {
			draft.isReported = false;
			if (moneyToCents(draft.eligibleImmediateShare) > 0n) {
				draft.eligibleImmediateShare = '0.00';
			}
		} else {
			draft.isReported = true;
			if (paidCents > 0n && moneyToCents(draft.eligibleImmediateShare) === 0n) {
				draft.eligibleImmediateShare = centsToMoney(paidCents);
			}
		}
	}

	function handleSave() {
		if (!canSave || busy) return;
		onsave({
			...liveDraft,
			pointsDate: normalizeDateToIso(draft.pointsDate),
			label: draft.label.trim() || (draft.loanType === 'refinance' ? 'Mortgage Refinance Points' : 'Home Purchase Points')
		});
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
		aria-labelledby="mortgage-points-dialog-title"
		data-testid="mortgage-points-dialog"
	>
		<div class="modal-header">
			<div>
				<h3 id="mortgage-points-dialog-title" class="modal-title">
					{mode === 'add' ? 'Add mortgage or refinance points' : 'Edit mortgage or refinance points'}
				</h3>
				<p class="modal-sub">
					Deductible in {taxYear}:
					<strong class="preview-val tabular-nums">
						{formatMoney(centsToMoney(preview.deductibleThisYearCents))}
					</strong>
					<span>→ Schedule A, Line {preview.targetLine}</span>
					{#if preview.remainingAfterYearCents > 0n}
						<span class="muted">
							· {formatMoney(centsToMoney(preview.remainingAfterYearCents))} carries to future years
						</span>
					{/if}
				</p>
			</div>
			<button
				type="button"
				class="modal-close-btn"
				aria-label="Close points editor"
				disabled={busy}
				onclick={onclose}
			>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="modal-body">
			<div class="loan-type-row" role="radiogroup" aria-label="Loan type">
				<button
					type="button"
					class="choice-pill"
					class:is-active={draft.loanType === 'refinance'}
					aria-pressed={draft.loanType === 'refinance'}
					onclick={() => setLoanType('refinance')}
				>
					Refinance points (spread over loan term)
				</button>
				<button
					type="button"
					class="choice-pill"
					class:is-active={draft.loanType === 'purchase'}
					aria-pressed={draft.loanType === 'purchase'}
					onclick={() => setLoanType('purchase')}
				>
					Home purchase points (Form 1098 Box 6)
				</button>
			</div>

			<div class="points-grid-12">
				<label class="field-cell span-6">
					<span class="field-label">Description</span>
					<input
						bind:this={firstInputEl}
						type="text"
						class="points-input size-md"
						placeholder="e.g. 2020 Refinance"
						bind:value={draft.label}
					/>
				</label>

				<label class="field-cell span-6">
					<span class="field-label">Loan closing date (optional)</span>
					<input
						type="text"
						class="points-input size-short"
						placeholder="MM/DD/YYYY"
						bind:value={draft.pointsDate}
					/>
				</label>

				<div class="field-cell span-5">
					<span class="field-label">Total discount points paid</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Total discount points paid"
							placeholder="$0.00"
							value={draft.pointsPaid}
							onchange={(val) => {
								draft.pointsPaid = val;
								if (draft.loanType === 'purchase') {
									draft.eligibleImmediateShare = val;
								}
							}}
						/>
					</div>
					<span class="field-hint">From Closing Disclosure ("Loan Costs → Points") or Form 1098 Box 6.</span>
				</div>

				<div class="field-cell span-7">
					<span class="field-label">Reported on {taxYear} Form 1098 Box 6?</span>
					<label class="switch-row">
						<input
							type="checkbox"
							role="switch"
							class="t4a-switch"
							bind:checked={draft.isReported}
						/>
						<span>
							{draft.isReported
								? 'Yes — printed in Form 1098 Box 6 (Schedule A, Line 8a)'
								: 'No — refinance or prior-year points (Schedule A, Line 8c)'}
						</span>
					</label>
				</div>

				{#if !draft.hasEnded}
					<div class="field-cell span-6" class:t4a-field-attention={Boolean(termError)}>
						<span class="field-label">Loan term (months)</span>
						<div class="term-input-row">
							<input
								type="number"
								min="1"
								max="600"
								class="points-input size-xs tabular-nums"
								aria-label="Loan term in months"
								bind:value={termText}
							/>
							<div class="preset-group">
								<button type="button" class="preset-chip" class:is-active={termText === '360'} onclick={() => (termText = '360')}>30 yr</button>
								<button type="button" class="preset-chip" class:is-active={termText === '240'} onclick={() => (termText = '240')}>20 yr</button>
								<button type="button" class="preset-chip" class:is-active={termText === '180'} onclick={() => (termText = '180')}>15 yr</button>
							</div>
						</div>
						{#if termError}
							<span class="field-error">{termError}</span>
						{/if}
					</div>

					<div class="field-cell span-6" class:t4a-field-attention={Boolean(paymentsError)}>
						<span class="field-label">Monthly payments made in {taxYear}</span>
						<div class="term-input-row">
							<input
								type="number"
								min="0"
								max="12"
								class="points-input size-xs tabular-nums"
								aria-label="Monthly payments made in tax year"
								bind:value={paymentsText}
							/>
							<button type="button" class="preset-chip" class:is-active={paymentsText === '12'} onclick={() => (paymentsText = '12')}>
								Full year (12)
							</button>
						</div>
						{#if paymentsError}
							<span class="field-error">{paymentsError}</span>
						{/if}
					</div>
				{/if}

				<div class="field-cell span-6">
					<span class="field-label">Previously deducted in prior years</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Previously deducted in prior years"
							placeholder="$0.00"
							value={draft.previouslyDeducted}
							onchange={(val) => (draft.previouslyDeducted = val)}
						/>
					</div>
					<span class="field-hint">Auto-filled when rolling forward your prior-year .t4a file.</span>
				</div>

				<div class="field-cell span-6">
					<span class="field-label">Immediate first-year share (optional)</span>
					<div class="money-bound">
						<MoneyInput
							ariaLabel="Immediate first-year share"
							placeholder="$0.00"
							value={draft.eligibleImmediateShare}
							onchange={(val) => (draft.eligibleImmediateShare = val)}
						/>
					</div>
					<span class="field-hint">
						Leave $0 for a standard refinance. Only enter if buying your main home or funding home improvements in {taxYear}.
					</span>
				</div>
			</div>

			<div class="divider-section">
				<label class="switch-row">
					<input
						type="checkbox"
						role="switch"
						class="t4a-switch"
						bind:checked={draft.hasEnded}
					/>
					<span><strong>Did this loan end or get paid off in {taxYear}?</strong></span>
				</label>
				<p class="field-hint">
					A mortgage transfer to a new servicer does <strong>not</strong> end your loan — keep amortizing your points normally.
				</p>

				{#if draft.hasEnded}
					<label class="switch-row indent-row">
						<input
							type="checkbox"
							role="switch"
							class="t4a-switch"
							bind:checked={draft.isSameLenderRefinance}
						/>
						<span>Refinanced with the <strong>same lender</strong>?</span>
					</label>
					{#if draft.isSameLenderRefinance}
						<p class="callout-warn" role="alert">
							Under IRS Pub. 936 p. 9, remaining unamortized points on a same-lender refinance cannot be deducted all at once — add a schedule for the new loan spreading the remaining balance over the new term.
						</p>
					{/if}
				{/if}
			</div>

			<div class="divider-section">
				<label class="verify-row">
					<input
						type="checkbox"
						class="t4a-checkbox is-verified"
						bind:checked={draft.isEligible}
					/>
					<span>
						<strong>Substantiated discount points</strong> — These were true prepaid interest points (not appraisal, title, or origination fees), and I keep my Closing Disclosure or Form 1098.
					</span>
				</label>

				<label class="field-cell notes-cell">
					<span class="field-label">Notes (optional, saved for next year)</span>
					<input
						type="text"
						class="points-input size-md"
						placeholder="e.g. Original Closing Disclosure stored in home folder"
						bind:value={draft.notes}
					/>
				</label>
			</div>

			{#if preview.warning && !draft.isSameLenderRefinance}
				<p class="callout-warn" role="note">{preview.warning}</p>
			{/if}
			{#if error}
				<p class="callout-error" role="alert">{error}</p>
			{/if}
		</div>

		<div class="modal-footer">
			<div class="footer-left">
				{#if mode === 'edit' && onremove}
					<button type="button" class="btn btn-danger-ghost btn-sm" disabled={busy} onclick={onremove}>
						<Icon name="trash" size={14} />
						<span>Remove</span>
					</button>
				{/if}
			</div>
			<div class="footer-right">
				<button type="button" class="btn btn-secondary btn-sm" disabled={busy} onclick={onclose}>
					Cancel
				</button>
				<button
					type="button"
					class="btn btn-primary btn-sm"
					disabled={!canSave || busy}
					onclick={handleSave}
				>
					<Icon name="save" size={14} />
					<span>{busy ? 'Saving…' : 'Save points'}</span>
				</button>
			</div>
		</div>
	</div>
</div>

<style>
	.modal-backdrop {
		position: fixed;
		inset: 0;
		z-index: 1000;
		display: flex;
		align-items: center;
		justify-content: center;
		padding: var(--space-4);
		background: rgba(15, 23, 42, 0.45);
	}

	.modal-dialog {
		display: flex;
		flex-direction: column;
		width: min(720px, 100%);
		max-height: min(88vh, 840px);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-lg);
		box-shadow: var(--shadow-lg);
		overflow: hidden;
	}

	.modal-header {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-3-5) var(--space-4);
		border-bottom: 1px solid var(--border-subtle);
	}

	.modal-title {
		margin: 0;
		font-size: var(--text-base);
		font-weight: 600;
		color: var(--text-primary);
	}

	.modal-sub {
		margin: var(--space-1) 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		display: flex;
		flex-wrap: wrap;
		gap: 0.35rem;
		align-items: baseline;
	}

	.preview-val {
		color: var(--refund);
		font-size: var(--text-sm);
	}

	.muted {
		color: var(--text-muted);
	}

	.modal-close-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 2rem;
		height: 2rem;
		border: none;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--text-muted);
		cursor: pointer;
	}

	.modal-close-btn:hover {
		background: var(--bg-hover);
		color: var(--text-primary);
	}

	.modal-body {
		padding: var(--space-3-5) var(--space-4);
		overflow-y: auto;
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
	}

	.loan-type-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.choice-pill {
		padding: 0.4rem 0.75rem;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 500;
		cursor: pointer;
	}

	.choice-pill.is-active {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
	}

	.points-grid-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-3);
		align-items: start;
	}

	.field-cell {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		grid-column: span 12;
	}

	.span-5 {
		grid-column: span 5;
	}
	.span-6 {
		grid-column: span 6;
	}
	.span-7 {
		grid-column: span 7;
	}

	.field-label {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.field-hint {
		margin: 0;
		font-size: 11.5px;
		line-height: 1.4;
		color: var(--text-muted);
	}

	.field-error {
		font-size: 11.5px;
		color: var(--error);
	}

	.points-input {
		height: 2.15rem;
		padding: 0 var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
	}

	.points-input.size-xs {
		width: 5.5rem;
		max-width: 5.5rem;
	}
	.points-input.size-short {
		max-width: 11rem;
	}
	.points-input.size-md {
		max-width: 22rem;
	}

	.money-bound {
		max-width: 13rem;
	}

	.term-input-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.preset-group {
		display: flex;
		gap: 0.3rem;
	}

	.preset-chip {
		padding: 0.25rem 0.5rem;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: 11.5px;
		cursor: pointer;
	}

	.preset-chip.is-active {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
	}

	.switch-row {
		display: flex;
		align-items: center;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-primary);
		cursor: pointer;
	}

	.indent-row {
		margin-top: var(--space-1);
	}

	.verify-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-primary);
		cursor: pointer;
	}

	.divider-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}

	.notes-cell {
		margin-top: var(--space-1);
	}

	.callout-warn {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-sm);
		background: var(--warning-bg);
		border: 1px solid var(--warning-border);
		color: var(--warning);
		font-size: var(--text-xs);
	}

	.callout-error {
		margin: 0;
		padding: var(--space-2) var(--space-2-5);
		border-radius: var(--radius-sm);
		background: var(--error-bg);
		border: 1px solid var(--error-border);
		color: var(--error);
		font-size: var(--text-xs);
	}

	.modal-footer {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-2);
		padding: var(--space-3) var(--space-4);
		border-top: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
	}

	.footer-left,
	.footer-right {
		display: flex;
		align-items: center;
		gap: var(--space-2);
	}

	@media (max-width: 640px) {
		.span-5,
		.span-6,
		.span-7 {
			grid-column: span 12;
		}
		.points-input.size-md {
			max-width: 100%;
		}
	}
</style>
