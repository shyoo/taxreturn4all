<script lang="ts">
	import { onMount } from 'svelte';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import {
		MONTH_NAMES,
		computeCurrentYearDepreciationCents,
		computeRentalBuildingBasis,
		estimatePriorDepreciationCents,
		formatDateForDisplay,
		normalizeDateToIso,
		parseYearMonth,
		type RentalDepreciationInput
	} from './rentalDepreciation';

	/**
	 * Guided modal wizard for Schedule E rental property depreciation (Line 18).
	 *
	 * docs/UI_GUIDELINES.md Rule 4b: edits a local draft inside a centered dialog so nothing
	 * expands inline mid-page. Calculates depreciable building basis from purchase price minus
	 * non-depreciable land (plus capital improvements, capped at FMV if converted from personal use)
	 * and saves full purchase history in `.t4a` for next-year roll-forward.
	 */
	interface Props {
		propertyLabel: string;
		taxYear: number;
		hasExisting: boolean;
		initial: RentalDepreciationInput;
		busy?: boolean;
		error?: string;
		onsave: (input: RentalDepreciationInput) => void;
		onclear?: () => void;
		onclose: () => void;
	}

	let {
		propertyLabel,
		taxYear,
		hasExisting,
		initial,
		busy = false,
		error = '',
		onsave,
		onclear,
		onclose
	}: Props = $props();

	// Mounted fresh per open so `initial` is captured once into the local draft.
	// svelte-ignore state_referenced_locally
	let draft = $state<RentalDepreciationInput>({
		...initial,
		purchaseDate: formatDateForDisplay(initial.purchaseDate)
	});
	// svelte-ignore state_referenced_locally
	let yearText = $state(
		initial.placedInServiceYear !== null ? String(initial.placedInServiceYear) : ''
	);
	let estimatedNote = $state('');
	let firstInputEl = $state<HTMLInputElement | null>(null);

	const parsedPurchaseDate = $derived(parseYearMonth(draft.purchaseDate));
	const basis = $derived(computeRentalBuildingBasis(draft));
	const placedYearParsed = $derived.by(() => {
		const trimmed = yearText.trim();
		if (!trimmed) return null;
		if (!/^\d{4}$/.test(trimmed)) return NaN;
		return Number(trimmed);
	});
	const minPlacedYear = $derived(draft.isForeign ? 1987 : 1998);
	const validPlacedYear = $derived(
		placedYearParsed !== null &&
			!Number.isNaN(placedYearParsed) &&
			placedYearParsed >= minPlacedYear &&
			placedYearParsed <= taxYear
	);
	const effectivePlacedYear = $derived(validPlacedYear ? placedYearParsed : null);
	const showPriorSection = $derived(effectivePlacedYear !== null && effectivePlacedYear < taxYear);
	const priorCents = $derived(showPriorSection ? moneyToCents(draft.priorDepreciation) : 0n);

	const preview = $derived(
		computeCurrentYearDepreciationCents({
			buildingBasisCents: basis.buildingBasisCents,
			placedYear: effectivePlacedYear,
			placedMonth: draft.placedInServiceMonth,
			taxYear,
			isForeign: draft.isForeign,
			priorDepreciationCents: priorCents
		})
	);

	const yearError = $derived.by(() => {
		const trimmed = yearText.trim();
		if (!trimmed) return '';
		if (Number.isNaN(placedYearParsed)) return 'Enter a 4-digit year (e.g. 2021).';
		if (placedYearParsed !== null && placedYearParsed > taxYear) {
			return `Cannot be after ${taxYear}.`;
		}
		if (placedYearParsed !== null && placedYearParsed < minPlacedYear) {
			return `Automatic calculation supports properties placed in service in ${minPlacedYear} or later.`;
		}
		return '';
	});

	const canSave = $derived(
		basis.buildingBasisCents > 0n &&
			!basis.landExceedsCost &&
			!basis.landExceedsFmv &&
			!yearError &&
			effectivePlacedYear !== null &&
			draft.placedInServiceMonth !== null &&
			draft.placedInServiceMonth >= 1 &&
			draft.placedInServiceMonth <= 12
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

	function usePurchaseDateForStart() {
		if (!parsedPurchaseDate) return;
		yearText = String(parsedPurchaseDate.year);
		draft.placedInServiceYear = parsedPurchaseDate.year;
		draft.placedInServiceMonth = parsedPurchaseDate.month;
		estimatedNote = '';
	}

	function handleEstimatePrior() {
		if (effectivePlacedYear === null || effectivePlacedYear >= taxYear || draft.placedInServiceMonth === null) {
			return;
		}
		const est = estimatePriorDepreciationCents({
			buildingBasisCents: basis.buildingBasisCents,
			placedYear: effectivePlacedYear,
			placedMonth: draft.placedInServiceMonth,
			taxYear,
			isForeign: draft.isForeign
		});
		draft.priorDepreciation = centsToMoney(est);
		const adsLabel = effectivePlacedYear < 2018 ? '40-year ADS' : '30-year ADS';
		estimatedNote = `Estimated using straight-line ${draft.isForeign ? adsLabel : '27.5-year GDS'} — double-check against prior-year returns.`;
	}

	function handleSave() {
		if (!canSave || busy || effectivePlacedYear === null) return;
		onsave({
			...draft,
			purchaseDate: normalizeDateToIso(draft.purchaseDate),
			placedInServiceYear: effectivePlacedYear,
			priorDepreciation: showPriorSection ? draft.priorDepreciation : '0.00'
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
		aria-labelledby="rental-dep-dialog-title"
		data-testid="rental-depreciation-dialog"
	>
		<div class="modal-header">
			<div class="header-text">
				<h3 id="rental-dep-dialog-title" class="modal-title">
					Set up depreciation — {propertyLabel}
				</h3>
				<p class="modal-sub">
					<span>Building basis:</span>
					<strong class="tabular-nums">{formatMoney(centsToMoney(basis.buildingBasisCents))}</strong>
					<span>·</span>
					<span>Est. {taxYear} deduction:</span>
					<strong class="tabular-nums val-primary">{formatMoney(centsToMoney(preview.deductionCents))}</strong>
					<span class="sub-muted">({preview.methodLabel})</span>
				</p>
			</div>
			<button
				type="button"
				class="modal-close-btn"
				aria-label="Close depreciation setup"
				disabled={busy}
				onclick={onclose}
			>
				<Icon name="close" size={16} />
			</button>
		</div>

		<div class="modal-body">
			<!-- Section 1: Purchase & Cost Basis -->
			<section class="dep-section">
				<h4 class="dep-section-kicker">1. Purchase &amp; Cost Basis (IRS Pub 527)</h4>
				<p class="dep-section-sub">
					Only the building is depreciable — land cannot be depreciated. Check your closing
					disclosure or county tax assessment for the land value at purchase.
				</p>

				<div class="dep-grid-12">
					<label class="field-cell span-6">
						<span class="field-label">Date purchased (optional)</span>
						<div class="date-action-row">
							<input
								bind:this={firstInputEl}
								type="text"
								class="dep-input size-date"
								placeholder="MM/DD/YYYY"
								value={draft.purchaseDate}
								oninput={(e) => {
									draft.purchaseDate = (e.currentTarget as HTMLInputElement).value;
								}}
							/>
							{#if parsedPurchaseDate && (parsedPurchaseDate.year !== effectivePlacedYear || parsedPurchaseDate.month !== draft.placedInServiceMonth)}
								<button
									type="button"
									class="inline-link-btn"
									onclick={usePurchaseDateForStart}
								>
									Use for rental start
								</button>
							{/if}
						</div>
					</label>

					<div class="field-cell span-6">
						<span class="field-label">Total purchase price (house + land)</span>
						<div class="money-bound">
							<MoneyInput
								ariaLabel="Total purchase price (house and land)"
								placeholder="$0.00"
								value={draft.purchasePrice}
								onchange={(val) => {
									draft.purchasePrice = val;
									estimatedNote = '';
								}}
							/>
						</div>
						<span class="field-hint">Contract price (plus eligible closing costs).</span>
					</div>

					<div class="field-cell span-6" class:t4a-field-attention={basis.landExceedsCost}>
						<span class="field-label">Land value at purchase (non-depreciable)</span>
						<div class="money-bound">
							<MoneyInput
								ariaLabel="Land value at purchase"
								placeholder="$0.00"
								value={draft.landValue}
								invalid={basis.landExceedsCost}
								onchange={(val) => {
									draft.landValue = val;
									estimatedNote = '';
								}}
							/>
						</div>
						{#if basis.landExceedsCost}
							<span class="field-error" role="alert">
								Land value cannot exceed the total purchase price.
							</span>
						{:else}
							<span class="field-hint">Value of the lot only — subtracted from purchase price.</span>
						{/if}
					</div>

					<div class="field-cell span-6">
						<span class="field-label">Capital improvements before rental (optional)</span>
						<div class="money-bound">
							<MoneyInput
								ariaLabel="Capital improvements"
								placeholder="$0.00"
								value={draft.capitalImprovements}
								onchange={(val) => {
									draft.capitalImprovements = val;
									estimatedNote = '';
								}}
							/>
						</div>
						<span class="field-hint">Major upgrades like a new roof or kitchen remodel.</span>
					</div>
				</div>

				<label class="checkbox-row">
					<input
						type="checkbox"
						class="t4a-checkbox"
						checked={draft.convertedFromPersonal}
						onchange={(e) => {
							draft.convertedFromPersonal = (e.currentTarget as HTMLInputElement).checked;
							estimatedNote = '';
						}}
					/>
					<span>
						<strong>Converted from a personal home?</strong> IRS rules use the lower of your adjusted
						cost basis or fair market value on the date you started renting it (Pub 527, p. 16).
					</span>
				</label>

				{#if draft.convertedFromPersonal}
					<div class="dep-grid-12 conversion-fields">
						<div class="field-cell span-6">
							<span class="field-label">Fair market value when converted</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Fair market value when converted"
									placeholder="$0.00"
									value={draft.fmvAtConversion}
									onchange={(val) => {
										draft.fmvAtConversion = val;
										estimatedNote = '';
									}}
								/>
							</div>
						</div>
						<div class="field-cell span-6" class:t4a-field-attention={basis.landExceedsFmv}>
							<span class="field-label">Land FMV when converted</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Land fair market value when converted"
									placeholder="$0.00"
									value={draft.landFmvAtConversion}
									invalid={basis.landExceedsFmv}
									onchange={(val) => {
										draft.landFmvAtConversion = val;
										estimatedNote = '';
									}}
								/>
							</div>
							{#if basis.landExceedsFmv}
								<span class="field-error" role="alert">
									Land FMV cannot exceed total fair market value.
								</span>
							{/if}
						</div>
					</div>
				{/if}

				<p class="basis-readout">
					<span>Depreciable building basis:</span>
					<strong class="tabular-nums">{formatMoney(centsToMoney(basis.buildingBasisCents))}</strong>
					{#if basis.limitedByFmv}
						<span class="readout-note">(limited by lower FMV at conversion)</span>
					{:else if basis.purchasePriceCents > 0n}
						<span class="readout-note">
							({formatMoney(centsToMoney(basis.purchasePriceCents))} − {formatMoney(centsToMoney(basis.landValueCents))}{#if basis.improvementsCents > 0n} + {formatMoney(centsToMoney(basis.improvementsCents))}{/if})
						</span>
					{/if}
				</p>
			</section>

			<!-- Section 2: Placed in Service & Location -->
			<section class="dep-section">
				<h4 class="dep-section-kicker">2. When It Became a Rental &amp; Location</h4>

				<div class="dep-grid-12">
					<div class="field-cell span-12">
						<span class="field-label">Property location</span>
						<div class="radio-row" role="radiogroup" aria-label="Property location for depreciation">
							<label class="radio-pill" class:selected={!draft.isForeign}>
								<input
									type="radio"
									name="rental-dep-location"
									checked={!draft.isForeign}
									onchange={() => {
										draft.isForeign = false;
										estimatedNote = '';
									}}
								/>
								<span>In the U.S. (27.5-yr GDS)</span>
							</label>
							<label class="radio-pill" class:selected={draft.isForeign}>
								<input
									type="radio"
									name="rental-dep-location"
									checked={draft.isForeign}
									onchange={() => {
										draft.isForeign = true;
										estimatedNote = '';
									}}
								/>
								<span>Outside the U.S. (30/40-yr ADS)</span>
							</label>
						</div>
					</div>

					<label class="field-cell span-6">
						<span class="field-label">Month placed in service</span>
						<select
							class="dep-input size-select"
							aria-label="Month placed in service"
							value={draft.placedInServiceMonth ?? ''}
							onchange={(e) => {
								const raw = (e.currentTarget as HTMLSelectElement).value;
								draft.placedInServiceMonth = raw ? Number(raw) : null;
								estimatedNote = '';
							}}
						>
							<option value="">Select month…</option>
							{#each MONTH_NAMES as name, idx (name)}
								<option value={idx + 1}>{name}</option>
							{/each}
						</select>
					</label>

					<label class="field-cell span-6" class:t4a-field-attention={Boolean(yearError)}>
						<span class="field-label">Year placed in service</span>
						<input
							type="text"
							inputmode="numeric"
							maxlength="4"
							class="dep-input size-year"
							aria-label="Year placed in service"
							placeholder={String(taxYear)}
							bind:value={yearText}
							oninput={() => {
								estimatedNote = '';
							}}
						/>
						{#if yearError}
							<span class="field-error" role="alert">{yearError}</span>
						{/if}
					</label>
				</div>

				<p class="formula-note">{preview.formulaNote}</p>
			</section>

			<!-- Section 3: Prior Depreciation & Notes -->
			<section class="dep-section">
				<h4 class="dep-section-kicker">3. Prior Depreciation &amp; Notes</h4>

				<div class="dep-grid-12">
					{#if showPriorSection}
						<div class="field-cell span-6">
							<span class="field-label">Prior depreciation taken before {taxYear}</span>
							<div class="prior-row">
								<div class="money-bound">
									<MoneyInput
										ariaLabel={`Prior depreciation taken before ${taxYear}`}
										placeholder="$0.00"
										value={draft.priorDepreciation}
										onchange={(val) => {
											draft.priorDepreciation = val;
											estimatedNote = '';
										}}
									/>
								</div>
								{#if basis.buildingBasisCents > 0n && draft.placedInServiceMonth !== null}
									<button
										type="button"
										class="btn btn-secondary btn-sm"
										onclick={handleEstimatePrior}
									>
										Estimate
									</button>
								{/if}
							</div>
							{#if estimatedNote}
								<span class="field-hint">{estimatedNote}</span>
							{:else}
								<span class="field-hint">
									Total accumulated depreciation through Dec 31, {taxYear - 1}.
								</span>
							{/if}
						</div>
					{/if}

					<label class="field-cell" class:span-6={showPriorSection} class:span-12={!showPriorSection}>
						<span class="field-label">Notes (optional)</span>
						<input
							type="text"
							class="dep-input size-notes"
							placeholder="e.g. Purchase price & land from closing statement"
							value={draft.notes}
							oninput={(e) => {
								draft.notes = (e.currentTarget as HTMLInputElement).value;
							}}
						/>
						<span class="field-hint">
							Saved in your .t4a file and carried forward automatically next year.
						</span>
					</label>
				</div>
			</section>

			{#if error}
				<p class="dialog-error" role="alert">{error}</p>
			{/if}
		</div>

		<div class="modal-footer">
			<div>
				{#if hasExisting && onclear}
					<button type="button" class="btn-danger-ghost" disabled={busy} onclick={onclear}>
						<Icon name="trash" size={14} />
						<span>Clear depreciation</span>
					</button>
				{/if}
			</div>
			<div class="footer-actions">
				<button type="button" class="btn btn-secondary btn-sm" disabled={busy} onclick={onclose}>
					Cancel
				</button>
				<button
					type="button"
					class="btn btn-primary btn-sm"
					disabled={busy || !canSave}
					onclick={handleSave}
				>
					<Icon name="save" size={14} />
					<span>Save depreciation</span>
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
		width: min(740px, 100%);
		max-height: min(90vh, 780px);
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

	.header-text {
		min-width: 0;
	}

	.modal-title {
		margin: 0 0 3px 0;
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

	.val-primary {
		color: var(--primary);
	}

	.sub-muted {
		color: var(--text-muted);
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

	.dep-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.dep-section:first-child {
		padding-top: 0;
		border-top: none;
	}

	.dep-section-kicker {
		margin: 0;
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}

	.dep-section-sub {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.dep-grid-12 {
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

	.span-6 {
		grid-column: span 6;
	}

	.span-12 {
		grid-column: span 12;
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

	.field-error {
		font-size: var(--text-2xs);
		font-weight: 600;
		color: var(--error);
	}

	.dep-input {
		width: 100%;
		min-height: 32px;
		padding: var(--space-1) var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-family: inherit;
	}

	.dep-input.size-date {
		max-width: 11rem;
	}

	.dep-input.size-year {
		max-width: 7.5rem;
	}

	.dep-input.size-select {
		max-width: 13.5rem;
	}

	.dep-input.size-notes {
		max-width: 26rem;
	}

	.money-bound {
		width: 100%;
		max-width: 13.5rem;
	}

	.date-action-row,
	.prior-row {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.inline-link-btn {
		border: none;
		background: transparent;
		padding: 0;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.inline-link-btn:hover {
		text-decoration: underline;
	}

	.checkbox-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
		cursor: pointer;
	}

	.checkbox-row strong {
		color: var(--text-primary);
	}

	.conversion-fields {
		padding-left: var(--space-4);
	}

	.basis-readout {
		margin: 0;
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		color: var(--text-primary);
	}

	.readout-note {
		color: var(--text-muted);
	}

	.radio-row {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.radio-pill {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
		padding: 6px 12px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
		cursor: pointer;
		background: var(--bg-surface);
	}

	.radio-pill.selected {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--primary);
	}

	.formula-note {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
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
		.dep-grid-12 {
			grid-template-columns: 1fr;
		}
		.span-6,
		.span-12 {
			grid-column: span 1;
		}
		.conversion-fields {
			padding-left: 0;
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
