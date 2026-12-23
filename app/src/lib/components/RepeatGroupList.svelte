<script lang="ts">
	import type { Question, RepeatGroup } from '../engine/types';
	import {
		partitionBusinessInstanceQuestions,
		partitionPersonInstanceQuestions,
		partitionRentalInstanceQuestions
	} from '../engine/guided';
	import { appState, errorMessage } from '../engine/state.svelte';
	import { formatCitation } from '../util/citation';
	import { centsToMoney, formatMoney, moneyToCents } from '../util/money';
	import Icon from './Icon.svelte';
	import QuestionRenderer from './QuestionRenderer.svelte';
	import RepeatGroupList from './RepeatGroupList.svelte';
	import RentalDepreciationModal from './guided/RentalDepreciationModal.svelte';
	import {
		MONTH_NAMES,
		buildClearRentalDepreciationFactPatch,
		buildRentalDepreciationFactPatch,
		buildRentalDepreciationHistory,
		computeCurrentYearDepreciationCents,
		type RentalDepreciationInput
	} from './guided/rentalDepreciation';

	let { group, disabled = false }: { group: RepeatGroup; disabled?: boolean } = $props();
	let selected = $derived(Math.min(appState.selectedInstances[group.group] ?? 0, Math.max(0, group.count - 1)));
	let active = $derived(group.instances.find(instance => instance.index === selected));
	let busy = $derived(disabled || appState.interviewPending);
	let showDetails = $state(false);
	let userOpenedOptional = $state<Record<string, boolean>>({});
	let depModalOpen = $state(false);
	let depModalBusy = $state(false);
	let depModalError = $state('');
	let groupHelpParts = $derived.by(() => {
		const raw = (group.help ?? '').trim();
		const match = /\n+Example:\s*/i.exec(raw);
		if (!match) return { summary: raw, example: '' };
		return {
			summary: raw.slice(0, match.index).trim(),
			example: raw.slice(match.index + match[0].length).trim()
		};
	});
	const isPersonGroup = $derived(group.kind === 'us.person');
	const isBusinessGroup = $derived(group.kind === 'us.schc');
	const isRentalGroup = $derived(group.kind === 'us.rental.property');
	const isSectionedGroup = $derived(isBusinessGroup || isRentalGroup);

	function federalFactStr(factId: string): string {
		const q = appState.progressFederalPage?.questions.find((item) => item.fact === factId);
		return typeof q?.value === 'string' ? q.value.trim() : '';
	}

	const taxpayerFirstName = $derived(
		federalFactStr('id.taxpayer.name.first') ||
			federalFactStr('id.taxpayer.name').split(/\s+/)[0] ||
			''
	);
	const spouseFirstName = $derived(
		federalFactStr('id.spouse.name.first') ||
			federalFactStr('id.spouse.name').split(/\s+/)[0] ||
			''
	);

	function ownerDisplayLabel(ownerVal: unknown): string {
		if (ownerVal === 'spouse') return spouseFirstName ? `Spouse (${spouseFirstName})` : 'Spouse';
		if (ownerVal === 'taxpayer') return taxpayerFirstName ? `You (${taxpayerFirstName})` : 'You';
		return '';
	}

	function displayInstanceTitle(instance: RepeatGroup['instances'][number]): string {
		if (isPersonGroup) {
			return instance.title.replace(/^Household person\b/i, 'Dependent');
		}
		if (isBusinessGroup) {
			const valOf = (suffix: string) => {
				const q = instance.questions.find((item) => item.fact.endsWith(`.${suffix}`));
				if (!q) return null;
				return q.fact in appState.interviewDrafts ? appState.interviewDrafts[q.fact] : q.value;
			};
			const name =
				(typeof valOf('business_name') === 'string' && String(valOf('business_name')).trim()) ||
				(typeof valOf('l0.business.activity') === 'string' &&
					String(valOf('l0.business.activity')).trim()) ||
				'';
			const owner = ownerDisplayLabel(valOf('owner'));
			if (name && owner) return `${name} · ${owner}`;
			if (name) return name;
			if (owner) return `${instance.title} · ${owner}`;
		}
		if (isRentalGroup) {
			const streetQ = instance.questions.find((item) => item.fact.endsWith('.address.street'));
			const streetVal = streetQ
				? streetQ.fact in appState.interviewDrafts
					? appState.interviewDrafts[streetQ.fact]
					: streetQ.value
				: null;
			if (typeof streetVal === 'string' && streetVal.trim()) {
				return streetVal.trim();
			}
		}
		return instance.title;
	}

	function handleDetailsKeyDown(e: KeyboardEvent) {
		if (e.key === 'Escape' && showDetails) {
			e.preventDefault();
			showDetails = false;
		}
	}

	let activeQuestionsWithDrafts = $derived.by((): Question[] => {
		if (!active) return [];
		return active.questions.map((q) => {
			let next =
				q.fact in appState.interviewDrafts ? { ...q, value: appState.interviewDrafts[q.fact] } : q;
			if (isBusinessGroup && next.fact.endsWith('.owner') && next.choices) {
				next = {
					...next,
					choices: next.choices.map((c) => {
						if (c.value === 'taxpayer' && taxpayerFirstName) {
							return { ...c, label: `You (${taxpayerFirstName})` };
						}
						if (c.value === 'spouse' && spouseFirstName) {
							return { ...c, label: `Spouse (${spouseFirstName})` };
						}
						return c;
					})
				};
			}
			return next;
		});
	});

	let personPartition = $derived.by(() => {
		if (!isPersonGroup) {
			if (isSectionedGroup) {
				return {
					core: activeQuestionsWithDrafts,
					optional: [] as Question[],
					age: null as number | null,
					tailoringNote: null as string | null
				};
			}
			const core: Question[] = [];
			const optional: Question[] = [];
			for (const q of activeQuestionsWithDrafts) {
				if (q.advanced && q.fact !== appState.focusFactId) {
					optional.push(q);
				} else {
					core.push(q);
				}
			}
			return {
				core,
				optional,
				age: null as number | null,
				tailoringNote: null as string | null
			};
		}
		return partitionPersonInstanceQuestions(
			activeQuestionsWithDrafts,
			appState.taxYear,
			appState.focusFactId
		);
	});

	let sectionedPartition = $derived.by(() => {
		if (isBusinessGroup) {
			return partitionBusinessInstanceQuestions(activeQuestionsWithDrafts, appState.focusFactId);
		}
		if (isRentalGroup) {
			return partitionRentalInstanceQuestions(activeQuestionsWithDrafts, appState.focusFactId);
		}
		return { sections: [], optional: [] as Question[] };
	});
	let hasForeignDepSection = $derived(
		isRentalGroup &&
			sectionedPartition.sections.some((sec) => sec.id === 'rental-foreign-depreciation')
	);

	let coreQuestions = $derived(isSectionedGroup ? [] : personPartition.core);
	let specialRuleQuestions = $derived(
		isSectionedGroup ? sectionedPartition.optional : personPartition.optional
	);
	function isModalManagedRentalFact(fact: string): boolean {
		return (
			fact.endsWith('.building_basis') ||
			fact.endsWith('.placed_in_service_year') ||
			fact.endsWith('.placed_in_service_month') ||
			fact.endsWith('.prior_depreciation')
		);
	}

	let specialHasAnswer = $derived(
		specialRuleQuestions.some(
			(q) =>
				q.fact === appState.focusFactId ||
				(!(isRentalGroup && isModalManagedRentalFact(q.fact)) &&
					q.value !== null &&
					q.value !== undefined &&
					q.value !== '')
		)
	);
	let isOptionalOpen = $derived(
		Boolean(
			specialRuleQuestions.some((q) => q.fact === appState.focusFactId) ||
				(active && active.id in userOpenedOptional
					? userOpenedOptional[active.id]
					: specialHasAnswer)
		)
	);

	function activeFactValue(suffix: string): unknown {
		const q = activeQuestionsWithDrafts.find((item) => item.fact.endsWith(`.${suffix}`));
		return q?.value ?? null;
	}

	const activeRentalDepHistory = $derived(
		isRentalGroup && active
			? (appState.carryoverHistory?.rental_assets?.find(
					(entry) => entry.property_index === active.index
				) ?? null)
			: null
	);

	const activeRentalDepSummary = $derived.by(() => {
		if (!isRentalGroup || !active) return null;
		const hist = activeRentalDepHistory;
		const liveBasis = activeFactValue('building_basis');
		const liveYear = activeFactValue('placed_in_service_year');
		const liveMonth = activeFactValue('placed_in_service_month');
		const livePrior = activeFactValue('prior_depreciation');
		const liveForeign = activeFactValue('is_foreign') === true;

		const basisStr =
			typeof liveBasis === 'string' && liveBasis.trim()
				? liveBasis
				: hist?.building_basis ?? '0.00';
		const basisCents = moneyToCents(basisStr);
		const placedYear =
			typeof liveYear === 'number' && liveYear > 0
				? liveYear
				: (hist?.placed_in_service_year ?? null);
		const placedMonth =
			typeof liveMonth === 'number' && liveMonth >= 1 && liveMonth <= 12
				? liveMonth
				: (hist?.placed_in_service_month ?? null);
		const priorStr =
			typeof livePrior === 'string' && livePrior.trim()
				? livePrior
				: hist?.prior_depreciation ?? '0.00';
		const isForeign = liveForeign || Boolean(hist?.is_foreign);
		const configured = basisCents > 0n && placedYear !== null && placedMonth !== null;
		const preview = computeCurrentYearDepreciationCents({
			buildingBasisCents: basisCents,
			placedYear,
			placedMonth,
			taxYear: appState.taxYear,
			isForeign,
			priorDepreciationCents: moneyToCents(priorStr)
		});
		return {
			configured,
			basisCents,
			purchaseCents: moneyToCents(hist?.purchase_price ?? '0.00'),
			landCents: moneyToCents(hist?.land_value ?? '0.00'),
			improvementsCents: moneyToCents(hist?.capital_improvements ?? '0.00'),
			priorCents: moneyToCents(priorStr),
			placedYear,
			placedMonth,
			isForeign,
			preview
		};
	});

	const rentalDepInitial = $derived.by((): RentalDepreciationInput => {
		const hist = activeRentalDepHistory;
		const liveBasis = activeFactValue('building_basis');
		const liveYear = activeFactValue('placed_in_service_year');
		const liveMonth = activeFactValue('placed_in_service_month');
		const livePrior = activeFactValue('prior_depreciation');
		const liveForeign = activeFactValue('is_foreign') === true;

		const hasHistPurchase = Boolean(hist && moneyToCents(hist.purchase_price) > 0n);
		const fallbackBasis = typeof liveBasis === 'string' && liveBasis.trim() ? liveBasis : '';
		return {
			purchaseDate: hist?.purchase_date ?? '',
			purchasePrice: hasHistPurchase ? (hist?.purchase_price ?? '') : fallbackBasis,
			landValue: hasHistPurchase ? (hist?.land_value ?? '') : '',
			capitalImprovements: hist?.capital_improvements ?? '',
			convertedFromPersonal: Boolean(hist?.converted_from_personal),
			fmvAtConversion: hist?.fmv_at_conversion ?? '',
			landFmvAtConversion: hist?.land_fmv_at_conversion ?? '',
			placedInServiceYear:
				typeof liveYear === 'number' && liveYear > 0
					? liveYear
					: (hist?.placed_in_service_year ?? null),
			placedInServiceMonth:
				typeof liveMonth === 'number' && liveMonth >= 1 && liveMonth <= 12
					? liveMonth
					: (hist?.placed_in_service_month ?? null),
			isForeign: liveForeign || Boolean(hist?.is_foreign),
			priorDepreciation:
				typeof livePrior === 'string' && livePrior.trim()
					? livePrior
					: (hist?.prior_depreciation ?? ''),
			notes: hist?.notes ?? ''
		};
	});

	async function handleSaveRentalDepreciation(input: RentalDepreciationInput) {
		if (!active || depModalBusy) return;
		depModalBusy = true;
		depModalError = '';
		try {
			const patch = buildRentalDepreciationFactPatch(active.index, input, appState.taxYear);
			const ok = await appState.setFacts(patch);
			if (!ok) {
				depModalError = appState.error || 'Could not save depreciation settings.';
				return;
			}
			const record = buildRentalDepreciationHistory(active.index, input, appState.taxYear);
			const existing = appState.carryoverHistory;
			const others = (existing?.rental_assets ?? []).filter(
				(entry) => entry.property_index !== active.index
			);
			const nextRentalAssets = [...others, record].sort(
				(a, b) => a.property_index - b.property_index
			);
			await appState.saveCarryoverHistory({
				capital_loss: existing?.capital_loss ?? null,
				charitable: existing?.charitable ?? [],
				digital_assets_answer: existing?.digital_assets_answer ?? null,
				rental_assets: nextRentalAssets
			});
			depModalOpen = false;
		} catch (err) {
			depModalError = errorMessage(err);
		} finally {
			depModalBusy = false;
		}
	}

	async function handleClearRentalDepreciation() {
		if (!active || depModalBusy) return;
		depModalBusy = true;
		depModalError = '';
		try {
			const patch = buildClearRentalDepreciationFactPatch(active.index);
			const ok = await appState.setFacts(patch);
			if (!ok) {
				depModalError = appState.error || 'Could not clear depreciation settings.';
				return;
			}
			const existing = appState.carryoverHistory;
			if (existing) {
				const remaining = (existing.rental_assets ?? []).filter(
					(entry) => entry.property_index !== active.index
				);
				const hasOther =
					Boolean(existing.capital_loss) ||
					(existing.charitable?.length ?? 0) > 0 ||
					existing.digital_assets_answer !== null && existing.digital_assets_answer !== undefined ||
					remaining.length > 0;
				await appState.saveCarryoverHistory(
					hasOther
						? {
								capital_loss: existing.capital_loss ?? null,
								charitable: existing.charitable ?? [],
								digital_assets_answer: existing.digital_assets_answer ?? null,
								rental_assets: remaining
							}
						: null
				);
			}
			depModalOpen = false;
		} catch (err) {
			depModalError = errorMessage(err);
		} finally {
			depModalBusy = false;
		}
	}

	function blockingDocument(fact: string) {
		const match = /^us\.(1099-nec|1099-k)\.(\d+)\./.exec(fact);
		return match ? `Form ${match[1].toUpperCase()} (document ${Number(match[2]) + 1})` : fact === 'ca.ftb3532.qualifying_person' ? 'FTB 3532 qualifying person' : 'a related input';
	}

	const addButtonLabel = $derived(
		isPersonGroup
			? group.count
				? 'Add another child or dependent'
				: 'Add child or dependent'
			: `${group.count ? 'Add another' : 'Add'} ${group.label.toLowerCase()}`
	);

	function handleTabKeyDown(e: KeyboardEvent, idx: number) {
		const total = group.instances.length;
		if (total <= 1) return;
		let nextIdx: number | null = null;
		if (e.key === 'ArrowRight') nextIdx = (idx + 1) % total;
		else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + total) % total;
		else if (e.key === 'Home') nextIdx = 0;
		else if (e.key === 'End') nextIdx = total - 1;
		if (nextIdx === null) return;
		e.preventDefault();
		const nextInstance = group.instances[nextIdx];
		appState.selectedInstances[group.group] = nextInstance.index;
		queueMicrotask(() => {
			document.getElementById(`tab-${group.group}-${nextInstance.index}`)?.focus({ preventScroll: true });
		});
	}
</script>

<svelte:window onkeydown={handleDetailsKeyDown} />

<section id={`group-${group.group}`} tabindex="-1" class="repeat-list" aria-label={`${group.label} list`} aria-busy={busy}>
	<div class="group-header-row">
		<div class="group-title-cluster">
			<h2>{isPersonGroup ? 'Children & Dependents' : `${group.label} list`}</h2>
			{#if group.help || group.citation}
				<button
					type="button"
					class="group-info-btn"
					aria-label="More details and IRS/state citations"
					aria-expanded={showDetails}
					title="Details & legal citations"
					onclick={() => (showDetails = !showDetails)}
				>
					<Icon name="info" size={14} />
				</button>
			{/if}
		</div>
		<span role="status" class="group-count-badge" title={`Up to ${group.max} entries supported`}>{group.count} of {group.max} added</span>
	</div>

	{#if isPersonGroup}
		<p class="count-limit-note">
			Up to {group.max} dependents print directly on Form 1040 — leave at 0 if you have none.
		</p>
	{/if}

	{#if showDetails && (group.help || group.citation)}
		<div class="group-info-popover" role="region" aria-label="Details and citations">
			{#if groupHelpParts.summary}
				<p>{groupHelpParts.summary}</p>
			{/if}
			{#if groupHelpParts.example}
				<p class="group-help-example"><strong>Example:</strong> {groupHelpParts.example}</p>
			{/if}
			{#if group.citation}
				<small class="group-citation">{formatCitation(group.citation)}</small>
			{/if}
		</div>
	{/if}

	{#if isPersonGroup}
		<div class="group-guide-note" role="note" aria-label="Who to include in Children & Dependents">
			<p>
				<strong>Who to add:</strong> Children, stepchildren, foster children, parents, or other relatives/dependents you may claim on your return (or who qualify you for Head of Household or dependent credits).
			</p>
			<p>
				<strong>Do not add yourself or your spouse</strong> — you already entered yourself in <em>1. About You</em> and your spouse in <em>2. Life Events</em>. <em>(Example: living with your spouse and 1 child? Add only your 1 child here.)</em>
			</p>
		</div>
	{:else if isBusinessGroup}
		<div class="group-guide-note" role="note" aria-label="Schedule C business guide">
			<p>
				<strong>Add each sole proprietorship or side business</strong> (such as private music instruction, tutoring, freelancing, or consulting). On a joint return, set <strong>Business owner</strong> to the spouse who runs the business so Schedule C and self-employment tax (Schedule SE) are assigned accurately.
			</p>
		</div>
	{/if}

	{#if group.count > 0}
		<div class="group-tabbar">
			<div class="group-tablist" role="tablist" aria-label={`${group.label} tabs`}>
				{#each group.instances as instance, idx (instance.id)}
					{@const tabTitle = displayInstanceTitle(instance)}
					<button
						type="button"
						role="tab"
						id={`tab-${group.group}-${instance.index}`}
						class="group-tab"
						class:active={selected === instance.index}
						disabled={busy}
						aria-selected={selected === instance.index}
						aria-controls={`entry-${group.group}`}
						tabindex={selected === instance.index ? 0 : -1}
						onclick={() => (appState.selectedInstances[group.group] = instance.index)}
						onkeydown={(e) => handleTabKeyDown(e, idx)}
					>
						{tabTitle}
					</button>
				{/each}
			</div>
			<button
				type="button"
				class="btn-add-tab"
				disabled={busy || !group.can_add}
				aria-label={addButtonLabel}
				title={group.can_add ? addButtonLabel : `Supported limit reached (${group.max}).`}
				onclick={() => appState.changeGroup(group.group)}
			>
				<Icon name="plus" size={14} />
			</button>
			{#if !group.can_add}
				<span class="limit-reached-note">Supported limit reached ({group.max}).</span>
			{/if}
		</div>
	{:else}
		<div class="empty-group-bar">
			<p class="empty-group-copy">
				{isPersonGroup ? 'No children or dependents added yet.' : `No ${group.label.toLowerCase()} added.`}
			</p>
			<button
				type="button"
				class="btn-add-first"
				disabled={busy || !group.can_add}
				onclick={() => appState.changeGroup(group.group)}
			>
				<Icon name="plus" size={14} />
				<span>{addButtonLabel}</span>
			</button>
		</div>
	{/if}

	<div
		class="entry"
		id={`entry-${group.group}`}
		role={active ? 'tabpanel' : undefined}
		aria-labelledby={active ? `tab-${group.group}-${active.index}` : undefined}
	>
		{#if active}
			{@const activeTitle = displayInstanceTitle(active)}
			{#key active.id}
				<div class="entry-header">
					<h3 tabindex="-1">{activeTitle}</h3>
					<button
						type="button"
						class="btn-remove-entry"
						disabled={busy || !active.removable}
						aria-label={`Remove ${isRentalGroup ? active.title : activeTitle}`}
						aria-describedby={!active.removable ? `blocked-${active.id}` : undefined}
						onclick={() => appState.changeGroup(group.group, active.index)}
					>
						<Icon name="trash" size={13} />
						<span>Remove</span>
					</button>
				</div>
				{#if !active.removable}
					<p class="entry-blocked-note" id={`blocked-${active.id}`} role="note">
						Reassign or remove the inputs selecting this entry first: {active.blocked_by.map(blockingDocument).join(', ')}.
					</p>
				{/if}
				{#if personPartition.tailoringNote}
					<p class="tailoring-note" role="note">{personPartition.tailoringNote}</p>
				{/if}
				{#snippet rentalDepStrip()}
					{#if isRentalGroup && activeRentalDepSummary}
						<div class="rental-dep-strip" data-testid="rental-depreciation-summary">
							<div class="rental-dep-head">
								<h4>Property Depreciation (Line 18)</h4>
								<button
									type="button"
									class="btn-dep-modal"
									aria-haspopup="dialog"
									disabled={busy}
									onclick={() => {
										depModalError = '';
										depModalOpen = true;
									}}
								>
									<Icon name={activeRentalDepSummary.configured ? 'edit' : 'calculator'} size={14} />
									<span>
										{activeRentalDepSummary.configured ? 'Edit depreciation…' : 'Set up depreciation…'}
									</span>
								</button>
							</div>
							{#if activeRentalDepSummary.configured}
								{@const shortMethodLabel = activeRentalDepSummary.preview.methodLabel.replace(/\s*\([^)]*\)\s*$/, '')}
								<div class="rental-dep-copy">
									<span class="dep-item">
										<strong>Basis {formatMoney(centsToMoney(activeRentalDepSummary.basisCents))}</strong>
										{#if activeRentalDepSummary.purchaseCents > 0n}
											<span class="dep-sub">
												({formatMoney(centsToMoney(activeRentalDepSummary.purchaseCents))} − {formatMoney(centsToMoney(activeRentalDepSummary.landCents))}{#if activeRentalDepSummary.improvementsCents > 0n} + {formatMoney(centsToMoney(activeRentalDepSummary.improvementsCents))}{/if})
											</span>
										{/if}
									</span>
									<span class="dep-item">{MONTH_NAMES[(activeRentalDepSummary.placedMonth ?? 1) - 1]} {activeRentalDepSummary.placedYear}</span>
									<span class="dep-item" title={activeRentalDepSummary.preview.methodLabel}>{shortMethodLabel}</span>
									<span class="dep-item"><strong class="dep-ded-val">Est. {appState.taxYear}: {formatMoney(centsToMoney(activeRentalDepSummary.preview.deductionCents))}</strong></span>
									{#if activeRentalDepSummary.priorCents > 0n}
										<span class="dep-item">Prior: {formatMoney(centsToMoney(activeRentalDepSummary.priorCents))}</span>
									{/if}
								</div>
							{:else}
								<p class="rental-dep-copy">
									Calculate Line 18 automatically from your purchase price, land value, and rental start date — saved in your .t4a file for next year.
								</p>
							{/if}
						</div>
					{/if}
				{/snippet}
				{#if isSectionedGroup}
					{#each sectionedPartition.sections as sec (sec.id)}
						{#if sec.id === 'rental-foreign-depreciation' && isRentalGroup && activeRentalDepSummary}
							{@render rentalDepStrip()}
						{/if}
						<div class="business-section" data-section={sec.id}>
							<div class="business-section-head">
								<h4>{sec.title}</h4>
								{#if sec.subtitle}
									<p class="business-section-sub">{sec.subtitle}</p>
								{/if}
							</div>
							<div class="business-section-grid">
								{#each sec.questions as question (question.fact)}<QuestionRenderer {question} />{/each}
							</div>
						</div>
					{/each}
				{:else}
					{#each coreQuestions as question (question.fact)}<QuestionRenderer {question} />{/each}
				{/if}
				{#if isRentalGroup && activeRentalDepSummary && !hasForeignDepSection}
					{@render rentalDepStrip()}
				{/if}
				{#if specialRuleQuestions.length > 0}
					<details
						class="special-rules-panel"
						open={isOptionalOpen}
						ontoggle={(e) => {
							if (active) {
								const nextOpen = (e.currentTarget as HTMLDetailsElement).open;
								if (nextOpen !== isOptionalOpen) {
									userOpenedOptional = {
										...userOpenedOptional,
										[active.id]: nextOpen
									};
								}
							}
						}}
					>
						<summary class="special-rules-summary">
							{#if isBusinessGroup}
								Additional expenses, home office, health insurance &amp; accounting — {specialRuleQuestions.length} optional
							{:else if isRentalGroup}
								Depreciation basis, foreign ADS eligibility, passive loss carryforward &amp; state adjustments — {specialRuleQuestions.length} optional
							{:else if isPersonGroup}
								Additional &amp; special dependent questions (age 18+, support, disability, EIC, Forms 8332 / 2120) — {specialRuleQuestions.length} optional
							{:else if group.kind === 'us.1095a'}
								Monthly Part III breakdown (January–December, if coverage changed mid-year) — {specialRuleQuestions.length} optional
							{:else if group.kind === 'us.k1'}
								Specialty K-1 boxes &amp; overrides (PTP, K-2/K-3, §179, §1231, AMT, NIIT) — {specialRuleQuestions.length} optional
							{:else}
								Additional &amp; optional fields — {specialRuleQuestions.length} optional
							{/if}
						</summary>
						<div class="special-rules-grid">
							{#each specialRuleQuestions as question (question.fact)}<QuestionRenderer {question} />{/each}
						</div>
					</details>
				{/if}
				{#each active.groups as nested (nested.group)}<RepeatGroupList group={nested} {disabled} />{/each}
			{/key}
		{/if}
	</div>
</section>

{#if depModalOpen && isRentalGroup && active}
	<RentalDepreciationModal
		propertyLabel={displayInstanceTitle(active)}
		taxYear={appState.taxYear}
		hasExisting={Boolean(activeRentalDepSummary?.configured || activeRentalDepHistory)}
		initial={rentalDepInitial}
		busy={depModalBusy}
		error={depModalError}
		onsave={handleSaveRentalDepreciation}
		onclear={handleClearRentalDepreciation}
		onclose={() => {
			if (!depModalBusy) depModalOpen = false;
		}}
	/>
{/if}

<style>
	.repeat-list {
		grid-column: 1 / -1;
		padding: 0;
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}
	:global(.repeat-list .repeat-list) {
		margin-top: var(--space-2);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}
	.repeat-list h2 {
		font-size: var(--text-base);
		margin: 0;
	}
	.entry-header {
		grid-column: 1 / -1;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
		padding-top: var(--space-0-5);
	}
	.repeat-list h3 {
		font-size: var(--text-sm);
		font-weight: 700;
		margin: 0;
		color: var(--text-primary);
	}
	.entry-blocked-note {
		grid-column: 1 / -1;
		color: var(--owed);
		font-size: var(--text-xs);
		font-weight: 500;
		margin: 0;
	}
	p, small {
		color: var(--text-secondary);
		margin: 0;
		font-size: var(--text-xs);
	}
	.group-header-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		flex-wrap: wrap;
	}
	.group-title-cluster {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1-5);
	}
	.group-tabbar {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-1-5);
		border-bottom: 1px solid var(--border-subtle);
	}
	.group-tablist {
		display: inline-flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-1);
	}
	.group-tab {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		min-height: 30px;
		padding: var(--space-1-5) var(--space-2-5);
		margin-bottom: -1px;
		border: none;
		border-bottom: 2px solid transparent;
		border-radius: var(--radius-sm) var(--radius-sm) 0 0;
		background: transparent;
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: color 0.14s ease, border-color 0.14s ease, background-color 0.14s ease;
	}
	.group-tab:hover:not(:disabled) {
		color: var(--text-primary);
		background: var(--bg-hover);
	}
	.group-tab.active {
		color: var(--primary);
		border-bottom-color: var(--primary);
		background: transparent;
	}
	.btn-add-tab {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 26px;
		height: 26px;
		min-height: 26px;
		padding: 0;
		margin-bottom: 4px;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--primary);
		cursor: pointer;
		flex-shrink: 0;
		transition: border-color 0.14s ease, background-color 0.14s ease;
	}
	.btn-add-tab:hover:not(:disabled) {
		border-color: var(--primary);
		background: var(--primary-subtle);
	}
	.limit-reached-note {
		font-size: var(--text-2xs, 11px);
		color: var(--text-muted);
		margin-bottom: 4px;
	}
	.empty-group-bar {
		display: flex;
		align-items: center;
		gap: var(--space-3);
		flex-wrap: wrap;
	}
	.empty-group-copy {
		color: var(--text-secondary);
		font-size: var(--text-xs);
		margin: 0;
	}
	.btn-add-first {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		align-self: flex-start;
		min-height: 30px;
		padding: var(--space-1) var(--space-3);
		border: 1px solid var(--primary);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: background-color 0.14s ease;
	}
	.btn-add-first:hover:not(:disabled) {
		background: var(--primary-subtle);
	}
	.btn-remove-entry {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		min-height: 26px;
		padding: var(--space-1) var(--space-2-5);
		border: 1px solid var(--error-border);
		border-radius: var(--radius-md);
		background: transparent;
		color: var(--error);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		transition: background-color 0.14s ease;
	}
	.btn-remove-entry:hover:not(:disabled) {
		background: var(--error-bg);
	}
	button:disabled { opacity: 0.45; cursor: not-allowed; }
	button:focus-visible { outline: 2px solid var(--primary); outline-offset: 2px; }
	.entry {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}
	.special-rules-panel {
		grid-column: 1 / -1;
		border: none;
		border-top: 1px solid var(--border-subtle);
		background: transparent;
		padding: var(--space-2-5) 0 0;
	}
	.special-rules-summary {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-secondary);
		cursor: pointer;
		user-select: none;
	}
	.special-rules-summary:hover {
		color: var(--text-primary);
	}
	.special-rules-grid {
		margin-top: var(--space-3);
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}
	.group-info-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 24px;
		height: 24px;
		min-height: 24px;
		padding: 0;
		border-radius: var(--radius-full);
		border: 1px solid var(--border-subtle);
		background: var(--bg-surface-sunken);
		color: var(--text-muted);
		cursor: pointer;
	}
	.group-info-btn:hover {
		color: var(--primary);
		border-color: var(--primary);
	}
	.group-info-popover {
		background: var(--bg-surface-sunken);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		padding: var(--space-2-5) var(--space-3);
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}
	.group-help-example {
		margin: 0;
		padding-top: var(--space-1);
		border-top: 1px solid var(--border-subtle);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		line-height: 1.45;
	}
	.group-help-example strong {
		color: var(--text-primary);
	}
	.group-citation {
		font-family: var(--font-mono);
		font-size: var(--text-2xs, 11px);
		color: var(--text-muted);
	}
	.group-guide-note {
		border-left: 2px solid var(--primary);
		padding: 2px 0 2px var(--space-2-5);
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
	}
	.group-guide-note p {
		color: var(--text-secondary);
		line-height: 1.45;
	}
	.group-guide-note strong {
		color: var(--text-primary);
	}
	.group-count-badge {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-muted);
		white-space: nowrap;
	}
	.count-limit-note {
		color: var(--text-secondary);
		margin-top: calc(var(--space-1-5) * -1);
	}
	.tailoring-note {
		grid-column: 1 / -1;
		margin: 0;
		padding: 2px 0 2px var(--space-2-5);
		border-left: 2px solid var(--border-strong);
		color: var(--text-secondary);
		font-size: var(--text-xs);
		font-weight: 500;
	}
	.business-section {
		grid-column: 1 / -1;
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2-5);
	}
	.business-section + .business-section,
	.rental-dep-strip + .business-section {
		border-top: 1px solid var(--border-subtle);
	}
	.business-section-head {
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.business-section-head h4 {
		margin: 0;
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}
	.business-section-sub {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-muted);
	}
	.business-section-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		column-gap: var(--space-3-5);
		row-gap: var(--space-2-5);
		align-items: start;
	}
	.rental-dep-strip {
		grid-column: 1 / -1;
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}
	.rental-dep-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}
	.rental-dep-head h4 {
		margin: 0;
		font-size: 11px;
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.05em;
		color: var(--text-muted);
	}
	.rental-dep-copy {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		column-gap: var(--space-1-5);
		row-gap: 2px;
		margin: 0;
		font-size: 11.5px;
		color: var(--text-secondary);
		line-height: 1.45;
		font-variant-numeric: tabular-nums;
	}
	.dep-item {
		display: inline-flex;
		align-items: baseline;
		gap: 4px;
		white-space: nowrap;
	}
	.dep-item + .dep-item::before {
		content: '·';
		color: var(--text-muted);
		margin-right: var(--space-1);
	}
	.dep-sub {
		color: var(--text-muted);
	}
	.rental-dep-copy strong {
		color: var(--text-primary);
	}
	.rental-dep-copy .dep-ded-val {
		color: var(--primary);
	}
	.btn-dep-modal {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		padding: 5px 12px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-default);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}
	.btn-dep-modal:hover:not(:disabled) {
		border-color: var(--primary);
		color: var(--primary);
		background: var(--primary-soft);
	}
	.btn-dep-modal:disabled {
		opacity: 0.55;
		cursor: not-allowed;
	}
	@media (max-width: 720px) {
		.entry,
		.business-section-grid,
		.special-rules-grid {
			grid-template-columns: 1fr;
		}
	}
</style>
