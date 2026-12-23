<script lang="ts">
	import type { Question, FactValue } from '../engine/types';
	import { appState } from '../engine/state.svelte';
	import { isQuestionAnswered } from '../engine/guided';
	import {
		getQuestionGridSpan,
		getTextInputSize,
		isCompactChoiceList,
		needsExplainButton
	} from '../engine/layout';
	import { isUpcomingRequiredDiagnostic, sanitizeDiagnosticMessage } from '../engine/progress';
	import { lookupBusinessCode } from '../util/businessCodes';
	import { formatCitation } from '../util/citation';
	import { computePopoverPosition, type PopoverPosition } from '../util/popover';
	import BusinessCodeModal from './BusinessCodeModal.svelte';
	import DateInput from './DateInput.svelte';
	import Icon from './Icon.svelte';
	import MoneyInput from './MoneyInput.svelte';
	import ProgressDot from './ProgressDot.svelte';

	interface Props {
		question: Question;
		onchange?: (factId: string, value: FactValue | null) => void;
	}

	let { question, onchange }: Props = $props();

	const showExplain = $derived(needsExplainButton(question));
	const compactChoices = $derived(isCompactChoiceList(question));
	const gridSpan = $derived(getQuestionGridSpan(question));
	const textInputSize = $derived(question.kind === 'text' ? getTextInputSize(question) : 'medium');

	let currentValue = $derived(
		question.fact in appState.interviewDrafts
			? appState.interviewDrafts[question.fact]
			: question.value
	);
	const isBusinessCodeQuestion = $derived(
		question.kind === 'text' && /^us\.schc\.(\d+)\.l0\.business\.code$/.test(question.fact)
	);
	let showCodeFinder = $state(false);
	const matchedBusinessCode = $derived(
		isBusinessCodeQuestion && typeof currentValue === 'string'
			? lookupBusinessCode(currentValue)
			: null
	);
	const siblingBusinessActivity = $derived.by((): string => {
		if (!isBusinessCodeQuestion) return '';
		const match = /^us\.schc\.(\d+)\.l0\.business\.code$/.exec(question.fact);
		if (!match) return '';
		const activityFact = `us.schc.${match[1]}.l0.business.activity`;
		if (activityFact in appState.interviewDrafts) {
			const draft = appState.interviewDrafts[activityFact];
			if (typeof draft === 'string' && draft.trim()) return draft.trim();
		}
		const schcGroup = appState.progressFederalPage?.groups?.find((g) => g.kind === 'us.schc');
		const inst = schcGroup?.instances?.find((i) => i.index === Number(match[1]));
		const actQ = inst?.questions?.find((q) => q.fact === activityFact);
		return typeof actQ?.value === 'string' ? actQ.value.trim() : '';
	});
	const MONTHS_LIST = [
		{ value: 1, label: '1 — January' },
		{ value: 2, label: '2 — February' },
		{ value: 3, label: '3 — March' },
		{ value: 4, label: '4 — April' },
		{ value: 5, label: '5 — May' },
		{ value: 6, label: '6 — June' },
		{ value: 7, label: '7 — July' },
		{ value: 8, label: '8 — August' },
		{ value: 9, label: '9 — September' },
		{ value: 10, label: '10 — October' },
		{ value: 11, label: '11 — November' },
		{ value: 12, label: '12 — December' }
	];
	const isRentalForeignQuestion = $derived(
		question.kind === 'bool' && /^us\.rental\.property\.\d+\.is_foreign$/.test(question.fact)
	);
	const isFairRentalDaysQuestion = $derived(
		question.kind === 'count' && /^us\.rental\.property\.\d+\.fair_rental_days$/.test(question.fact)
	);
	const isPersonalUseDaysQuestion = $derived(
		question.kind === 'count' && /^us\.rental\.property\.\d+\.personal_use_days$/.test(question.fact)
	);
	const isPlacedInServiceYearQuestion = $derived(
		question.kind === 'count' &&
			/^us\.rental\.property\.\d+\.placed_in_service_year$/.test(question.fact)
	);
	const isPlacedInServiceMonthQuestion = $derived(
		question.kind === 'count' && question.fact.endsWith('.placed_in_service_month')
	);
	const fullYearDays = $derived(
		appState.taxYear % 4 === 0 && (appState.taxYear % 100 !== 0 || appState.taxYear % 400 === 0)
			? 366
			: 365
	);
	const isMonthsLivedQuestion = $derived(
		question.kind === 'count' && question.fact.endsWith('.months_lived_with_taxpayer')
	);
	const countMin = $derived(
		isPlacedInServiceYearQuestion
			? 1900
			: isPlacedInServiceMonthQuestion
				? 1
				: (question.min ?? 0)
	);
	const countMax = $derived(
		isFairRentalDaysQuestion || isPersonalUseDaysQuestion
			? fullYearDays
			: isPlacedInServiceYearQuestion
				? appState.taxYear
				: isPlacedInServiceMonthQuestion
					? 12
					: (question.max ?? (isMonthsLivedQuestion ? 12 : null))
	);
	let partYearOpen = $state(false);
	let countDraft = $state('0');
	let countError = $state('');
	let lastSyncedValue: FactValue | null | undefined = undefined;
	const showPartYearStepper = $derived(
		isMonthsLivedQuestion &&
			(partYearOpen || (typeof currentValue === 'number' && currentValue >= 0 && currentValue < 12))
	);
	const showPartYearDaysInput = $derived(
		isFairRentalDaysQuestion &&
			(partYearOpen ||
				(typeof currentValue === 'number' && currentValue >= 0 && currentValue < fullYearDays))
	);
	const showCustomPersonalDaysInput = $derived(
		isPersonalUseDaysQuestion &&
			(partYearOpen || (typeof currentValue === 'number' && currentValue > 0))
	);
	const helpParts = $derived.by(() => {
		const raw = (question.help ?? '').trim();
		const match = /\n+Example:\s*/i.exec(raw);
		if (!match) return { summary: raw, example: '' };
		return {
			summary: raw.slice(0, match.index).trim(),
			example: raw.slice(match.index + match[0].length).trim()
		};
	});
	let showHelp = $state(false);
	let triggerEl = $state<HTMLButtonElement | null>(null);
	let popoverEl = $state<HTMLDivElement | null>(null);
	let controlEl = $state<HTMLFieldSetElement | null>(null);
	let popoverPos = $state<PopoverPosition>({ top: 0, left: 0, placement: 'bottom' });

	function helpAnchorRect() {
		const base = triggerEl!.getBoundingClientRect();
		let right = base.right;
		if (controlEl && (question.kind === 'bool' || question.kind === 'choice')) {
			for (const el of controlEl.querySelectorAll('button, label, select, input')) {
				const r = el.getBoundingClientRect();
				if (r.width > 0 && r.height > 0 && r.right > right) {
					right = r.right;
				}
			}
		}
		return { top: base.top, left: base.left, right, bottom: base.bottom };
	}

	function updatePopoverPosition() {
		if (!triggerEl || !popoverEl) return;
		popoverPos = computePopoverPosition(
			helpAnchorRect(),
			{ width: popoverEl.offsetWidth, height: popoverEl.offsetHeight },
			{ width: window.innerWidth, height: window.innerHeight }
		);
	}

	function toggleHelp() {
		if (!showHelp && triggerEl) {
			popoverPos = computePopoverPosition(
				helpAnchorRect(),
				{ width: Math.min(360, Math.max(0, window.innerWidth - 24)), height: 140 },
				{ width: window.innerWidth, height: window.innerHeight }
			);
		}
		showHelp = !showHelp;
	}

	$effect(() => {
		if (!showHelp) return;
		updatePopoverPosition();

		const handlePointerDown = (e: PointerEvent) => {
			const target = e.target;
			if (!(target instanceof Node)) return;
			if (popoverEl?.contains(target) || triggerEl?.contains(target)) return;
			showHelp = false;
		};

		const handleKeyDown = (e: KeyboardEvent) => {
			if (e.key === 'Escape') {
				e.preventDefault();
				e.stopPropagation();
				showHelp = false;
				triggerEl?.focus({ preventScroll: true });
			}
		};

		window.addEventListener('resize', updatePopoverPosition);
		window.addEventListener('scroll', updatePopoverPosition, true);
		document.addEventListener('pointerdown', handlePointerDown, true);
		window.addEventListener('keydown', handleKeyDown, true);

		return () => {
			window.removeEventListener('resize', updatePopoverPosition);
			window.removeEventListener('scroll', updatePopoverPosition, true);
			document.removeEventListener('pointerdown', handlePointerDown, true);
			window.removeEventListener('keydown', handleKeyDown, true);
		};
	});

	$effect(() => {
		if (question.kind !== 'count') return;
		if (currentValue === lastSyncedValue) return;
		lastSyncedValue = currentValue;
		if (isPlacedInServiceYearQuestion) {
			countDraft = typeof currentValue === 'number' ? String(currentValue) : '';
		} else {
			const num = typeof currentValue === 'number' ? currentValue : countMin;
			countDraft = String(num);
		}
		countError = '';
		if (isMonthsLivedQuestion) {
			if (currentValue === 12) {
				partYearOpen = false;
			} else if (typeof currentValue === 'number' && currentValue >= 0 && currentValue < 12) {
				partYearOpen = true;
			}
		} else if (isFairRentalDaysQuestion) {
			if (currentValue === fullYearDays) {
				partYearOpen = false;
			} else if (
				typeof currentValue === 'number' &&
				currentValue >= 0 &&
				currentValue < fullYearDays
			) {
				partYearOpen = true;
			}
		} else if (isPersonalUseDaysQuestion) {
			if (currentValue === 0) {
				partYearOpen = false;
			} else if (typeof currentValue === 'number' && currentValue > 0) {
				partYearOpen = true;
			}
		}
	});

	const US_STATES: ReadonlyArray<{ code: string; name: string }> = [
		{ code: 'AL', name: 'Alabama' }, { code: 'AK', name: 'Alaska' }, { code: 'AZ', name: 'Arizona' },
		{ code: 'AR', name: 'Arkansas' }, { code: 'CA', name: 'California' }, { code: 'CO', name: 'Colorado' },
		{ code: 'CT', name: 'Connecticut' }, { code: 'DE', name: 'Delaware' }, { code: 'DC', name: 'District of Columbia' },
		{ code: 'FL', name: 'Florida' }, { code: 'GA', name: 'Georgia' }, { code: 'HI', name: 'Hawaii' },
		{ code: 'ID', name: 'Idaho' }, { code: 'IL', name: 'Illinois' }, { code: 'IN', name: 'Indiana' },
		{ code: 'IA', name: 'Iowa' }, { code: 'KS', name: 'Kansas' }, { code: 'KY', name: 'Kentucky' },
		{ code: 'LA', name: 'Louisiana' }, { code: 'ME', name: 'Maine' }, { code: 'MD', name: 'Maryland' },
		{ code: 'MA', name: 'Massachusetts' }, { code: 'MI', name: 'Michigan' }, { code: 'MN', name: 'Minnesota' },
		{ code: 'MS', name: 'Mississippi' }, { code: 'MO', name: 'Missouri' }, { code: 'MT', name: 'Montana' },
		{ code: 'NE', name: 'Nebraska' }, { code: 'NV', name: 'Nevada' }, { code: 'NH', name: 'New Hampshire' },
		{ code: 'NJ', name: 'New Jersey' }, { code: 'NM', name: 'New Mexico' }, { code: 'NY', name: 'New York' },
		{ code: 'NC', name: 'North Carolina' }, { code: 'ND', name: 'North Dakota' }, { code: 'OH', name: 'Ohio' },
		{ code: 'OK', name: 'Oklahoma' }, { code: 'OR', name: 'Oregon' }, { code: 'PA', name: 'Pennsylvania' },
		{ code: 'RI', name: 'Rhode Island' }, { code: 'SC', name: 'South Carolina' }, { code: 'SD', name: 'South Dakota' },
		{ code: 'TN', name: 'Tennessee' }, { code: 'TX', name: 'Texas' }, { code: 'UT', name: 'Utah' },
		{ code: 'VT', name: 'Vermont' }, { code: 'VA', name: 'Virginia' }, { code: 'WA', name: 'Washington' },
		{ code: 'WV', name: 'West Virginia' }, { code: 'WI', name: 'Wisconsin' }, { code: 'WY', name: 'Wyoming' },
		{ code: 'PR', name: 'Puerto Rico' }, { code: 'VI', name: 'U.S. Virgin Islands' }, { code: 'GU', name: 'Guam' },
		{ code: 'AS', name: 'American Samoa' }, { code: 'MP', name: 'Northern Mariana Islands' }
	];
	const isStateCodeQuestion = $derived(
		question.kind === 'text' &&
			(question.fact === 'id.address.state' || question.fact.endsWith('.state'))
	);
	const useChoiceSelect = $derived(
		question.kind === 'choice' &&
			((question.choices?.length ?? 0) > 6 ||
				((question.choices?.length ?? 0) >= 4 &&
					(question.fact.includes('citizenship') || question.fact.includes('relationship'))) ||
				((question.choices?.length ?? 0) >= 5 &&
					(question.choices ?? []).some((c) => c.label.length > 28)))
	);
	const selectValue = $derived(
		typeof currentValue === 'string' &&
			(question.choices ?? []).some((c) => c.value === currentValue)
			? currentValue
			: ''
	);
	const labelParts = $derived.by(() => {
		const trimmed = question.label.trimEnd();
		const lastSpace = trimmed.lastIndexOf(' ');
		if (lastSpace <= 0) return { lead: '', tail: trimmed };
		return { lead: trimmed.slice(0, lastSpace + 1), tail: trimmed.slice(lastSpace + 1) };
	});
	const usesDirectInputId = $derived(
		question.kind === 'money' ||
			question.kind === 'text' ||
			question.kind === 'date' ||
			useChoiceSelect ||
			(question.kind === 'count' &&
				((!isMonthsLivedQuestion &&
					!isFairRentalDaysQuestion &&
					!isPersonalUseDaysQuestion) ||
					showPartYearStepper ||
					showPartYearDaysInput ||
					showCustomPersonalDaysInput))
	);

	const dateIsoValue = $derived.by(() => {
		if (typeof currentValue === 'object' && currentValue !== null && 'date' in currentValue) {
			return currentValue.date;
		}
		return typeof currentValue === 'string' ? currentValue : '';
	});

	const activeChoiceIndex = $derived.by(() => {
		const choices = question.choices || [];
		const idx = choices.findIndex((c) => c.value === currentValue);
		return idx >= 0 ? idx : 0;
	});

	function updateValue(val: FactValue | null) {
		if (onchange) {
			onchange(question.fact, val);
		} else {
			appState.setFact(question.fact, val);
		}
	}

	function countRangeMessage(): string {
		if (countMax !== null) {
			return `Enter a whole number from ${countMin} to ${countMax}.`;
		}
		return `Enter a whole number of at least ${countMin}.`;
	}

	function handleCountChange(delta: number) {
		const current = typeof currentValue === 'number' ? currentValue : countMin;
		let next = Math.max(countMin, current + delta);
		if (countMax !== null) {
			next = Math.min(countMax, next);
		}
		countError = '';
		countDraft = String(next);
		if (isMonthsLivedQuestion && next === 12) {
			partYearOpen = false;
		}
		if (next !== current || typeof currentValue !== 'number') {
			updateValue(next);
		}
	}

	function commitCountDraft(raw: string) {
		const trimmed = raw.trim();
		if (isPlacedInServiceYearQuestion && trimmed === '') {
			countError = '';
			countDraft = '';
			if (currentValue !== null && currentValue !== undefined) {
				updateValue(null);
			}
			return;
		}
		if (!/^-?\d+$/.test(trimmed)) {
			countError = countRangeMessage();
			return;
		}
		const parsed = Number.parseInt(trimmed, 10);
		if (
			!Number.isSafeInteger(parsed) ||
			parsed < countMin ||
			(countMax !== null && parsed > countMax)
		) {
			countError = countRangeMessage();
			return;
		}
		countError = '';
		countDraft = String(parsed);
		if (isMonthsLivedQuestion && parsed === 12) {
			partYearOpen = false;
		} else if (isFairRentalDaysQuestion && parsed === fullYearDays) {
			partYearOpen = false;
		} else if (isPersonalUseDaysQuestion && parsed === 0) {
			partYearOpen = false;
		}
		if (currentValue !== parsed) {
			updateValue(parsed);
		}
	}

	function selectFullYearMonths() {
		partYearOpen = false;
		countError = '';
		countDraft = '12';
		updateValue(12);
	}

	function selectPartYearMonths() {
		partYearOpen = true;
		countError = '';
		if (typeof currentValue === 'number' && currentValue >= 0 && currentValue < 12) {
			countDraft = String(currentValue);
		} else {
			countDraft = '';
		}
		queueMicrotask(() => {
			document.getElementById(`input-${question.fact}`)?.focus({ preventScroll: true });
		});
	}

	function selectFullYearDays() {
		partYearOpen = false;
		countError = '';
		countDraft = String(fullYearDays);
		updateValue(fullYearDays);
	}

	function selectPartYearDays() {
		partYearOpen = true;
		countError = '';
		if (typeof currentValue === 'number' && currentValue >= 0 && currentValue < fullYearDays) {
			countDraft = String(currentValue);
		} else {
			countDraft = '';
		}
		queueMicrotask(() => {
			document.getElementById(`input-${question.fact}`)?.focus({ preventScroll: true });
		});
	}

	function selectNoPersonalDays() {
		partYearOpen = false;
		countError = '';
		countDraft = '0';
		updateValue(0);
	}

	function selectSomePersonalDays() {
		partYearOpen = true;
		countError = '';
		if (typeof currentValue === 'number' && currentValue > 0) {
			countDraft = String(currentValue);
		} else {
			countDraft = '';
		}
		queueMicrotask(() => {
			document.getElementById(`input-${question.fact}`)?.focus({ preventScroll: true });
		});
	}

	function handleCountKeyDown(e: KeyboardEvent) {
		if (e.key === 'Enter') {
			e.preventDefault();
			commitCountDraft(countDraft);
		} else if (e.key === 'ArrowUp') {
			e.preventDefault();
			handleCountChange(1);
		} else if (e.key === 'ArrowDown') {
			e.preventDefault();
			handleCountChange(-1);
		}
	}

	function handleBoolKeyDown(e: KeyboardEvent) {
		if (
			e.key !== 'ArrowRight' &&
			e.key !== 'ArrowDown' &&
			e.key !== 'ArrowLeft' &&
			e.key !== 'ArrowUp'
		) {
			return;
		}
		e.preventDefault();
		const nextVal = currentValue === true ? false : true;
		const nextId = `input-${question.fact}-${nextVal ? 'yes' : 'no'}`;
		document.getElementById(nextId)?.focus({ preventScroll: true });
		updateValue(nextVal);
	}

	function handleChoiceKeyDown(e: KeyboardEvent, idx: number) {
		const choices = question.choices || [];
		if (choices.length === 0) return;
		let nextIdx: number | null = null;
		if (e.key === 'ArrowDown' || e.key === 'ArrowRight') {
			nextIdx = (idx + 1) % choices.length;
		} else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft') {
			nextIdx = (idx - 1 + choices.length) % choices.length;
		}
		if (nextIdx === null) return;
		e.preventDefault();
		const nextId = `input-${question.fact}-choice-${nextIdx}`;
		document.getElementById(nextId)?.focus({ preventScroll: true });
		updateValue(choices[nextIdx].value);
	}
	const questionIssues = $derived.by(() => {
		const answered = isQuestionAnswered({ ...question, value: currentValue });
		const isFocused = appState.focusFactId === question.fact;
		return appState.diagnostics.filter((d) => {
			if (d.severity !== 'error' && d.severity !== 'unsupported') return false;
			if (!d.ids?.includes(question.fact)) return false;
			if (answered || isFocused) return true;
			return question.stage !== 'personal' && !isUpcomingRequiredDiagnostic(d);
		});
	});
</script>

<div
	class="question-card"
	class:has-attention={questionIssues.length > 0}
	id={`q-${question.fact}`}
	data-question-kind={question.kind}
	data-q-span={gridSpan}
	style={`--q-span: ${gridSpan}`}
>
	<div class="question-header">
		{#if usesDirectInputId}
			<label for={`input-${question.fact}`} class="question-label">
				{labelParts.lead}<span class="label-tail-nowrap">{labelParts.tail}{#if question.required}<span class="required-mark" aria-hidden="true">*</span>{/if}{#if showExplain}&nbsp;<button
							bind:this={triggerEl}
							id={`help-btn-${question.fact}`}
							type="button"
							class="help-toggle"
							class:active={showHelp}
							aria-expanded={showHelp}
							aria-controls={showHelp ? `help-${question.fact}` : undefined}
							aria-label={showHelp ? 'Hide info' : 'Explain'}
							data-help-text={helpParts.summary}
							onclick={(e) => { e.preventDefault(); toggleHelp(); }}
							title={showHelp ? 'Hide explanation and citation' : 'Explain rule & legal citation'}
						>
							<Icon name={showHelp ? 'close' : 'info'} size={14} />
						</button>{/if}</span>
			</label>
		{:else}
			<span id={`label-${question.fact}`} class="question-label">
				{labelParts.lead}<span class="label-tail-nowrap">{labelParts.tail}{#if question.required}<span class="required-mark" aria-hidden="true">*</span>{/if}{#if showExplain}&nbsp;<button
							bind:this={triggerEl}
							id={`help-btn-${question.fact}`}
							type="button"
							class="help-toggle"
							class:active={showHelp}
							aria-expanded={showHelp}
							aria-controls={showHelp ? `help-${question.fact}` : undefined}
							aria-label={showHelp ? 'Hide info' : 'Explain'}
							data-help-text={helpParts.summary}
							onclick={toggleHelp}
							title={showHelp ? 'Hide explanation and citation' : 'Explain rule & legal citation'}
						>
							<Icon name={showHelp ? 'close' : 'info'} size={14} />
						</button>{/if}</span>
			</span>
		{/if}
	</div>

	{#if question.fact === 'ca.use_tax.method'}
		<p class="question-inline-hint">
			Most people choose No ($0) — major online stores like Amazon already collect California sales tax.
		</p>
	{/if}

	{#if showHelp && (question.help || question.citation)}
		<div
			bind:this={popoverEl}
			id={`help-${question.fact}`}
			class="help-popover"
			role="region"
			aria-label="Help text"
			data-placement={popoverPos.placement}
			style={`top: ${popoverPos.top}px; left: ${popoverPos.left}px;`}
		>
			{#if helpParts.summary}
				<p class="help-summary">{helpParts.summary}</p>
			{/if}
			{#if helpParts.example}
				<p class="help-example"><strong>Example:</strong> {helpParts.example}</p>
			{/if}
			{#if question.citation}
				<span class="citation-badge" title="Primary legal citation">
					Source: {formatCitation(question.citation)}
				</span>
			{/if}
		</div>
	{/if}

	<fieldset bind:this={controlEl} class="question-control" disabled={appState.interviewPending}>
		{#if question.kind === 'money'}
			<MoneyInput
				id={`input-${question.fact}`}
				value={typeof currentValue === 'string' ? currentValue : ''}
				ariaLabel={question.label}
				placeholder="$0.00"
				invalid={questionIssues.length > 0}
				onchange={(val) => updateValue(val)}
			/>
		{:else if question.kind === 'bool'}
			<div class="bool-group" role="radiogroup" aria-label={question.label}>
				{#if isRentalForeignQuestion}
					<button
						id={`input-${question.fact}-no`}
						type="button"
						role="radio"
						aria-checked={currentValue === false}
						tabindex={currentValue === true ? -1 : 0}
						class="choice-btn"
						class:selected={currentValue === false}
						onclick={() => updateValue(false)}
						onkeydown={handleBoolKeyDown}
					>
						<span class="radio-indicator" aria-hidden="true"></span>
						In the U.S.
					</button>
					<button
						id={`input-${question.fact}-yes`}
						type="button"
						role="radio"
						aria-checked={currentValue === true}
						tabindex={currentValue === true ? 0 : -1}
						class="choice-btn"
						class:selected={currentValue === true}
						onclick={() => updateValue(true)}
						onkeydown={handleBoolKeyDown}
					>
						<span class="radio-indicator" aria-hidden="true"></span>
						Foreign country (outside the U.S.)
					</button>
				{:else}
					<button
						id={`input-${question.fact}-yes`}
						type="button"
						role="radio"
						aria-checked={currentValue === true}
						tabindex={currentValue === false ? -1 : 0}
						class="choice-btn"
						class:selected={currentValue === true}
						onclick={() => updateValue(true)}
						onkeydown={handleBoolKeyDown}
					>
						<span class="radio-indicator" aria-hidden="true"></span>
						Yes
					</button>
					<button
						id={`input-${question.fact}-no`}
						type="button"
						role="radio"
						aria-checked={currentValue === false}
						tabindex={currentValue === false ? 0 : -1}
						class="choice-btn"
						class:selected={currentValue === false}
						onclick={() => updateValue(false)}
						onkeydown={handleBoolKeyDown}
					>
						<span class="radio-indicator" aria-hidden="true"></span>
						No
					</button>
				{/if}
			</div>
		{:else if question.kind === 'choice' && useChoiceSelect}
			<select
				id={`input-${question.fact}`}
				class="choice-select"
				aria-label={question.label}
				value={selectValue}
				onchange={(e) => {
					const raw = (e.target as HTMLSelectElement).value;
					updateValue(raw || null);
				}}
			>
				<option value="">Select…</option>
				{#each question.choices || [] as choice (choice.value)}
					<option value={choice.value}>{choice.label}</option>
				{/each}
			</select>
		{:else if question.kind === 'choice'}
			<div
				class="choice-list"
				class:compact-choices={compactChoices}
				class:grid-choices={!compactChoices && (question.choices?.length ?? 0) > 6}
				role="radiogroup"
				aria-label={question.label}
			>
				{#each question.choices || [] as choice, idx (choice.value)}
					<button
						id={`input-${question.fact}-choice-${idx}`}
						type="button"
						role="radio"
						aria-checked={currentValue === choice.value}
						tabindex={idx === activeChoiceIndex ? 0 : -1}
						class="choice-card"
						class:compact-choice={compactChoices}
						class:selected={currentValue === choice.value}
						onclick={() => updateValue(choice.value)}
						onkeydown={(e) => handleChoiceKeyDown(e, idx)}
					>
						<span class="radio-indicator" aria-hidden="true"></span>
						<span class="choice-text">{choice.label}</span>
					</button>
				{/each}
			</div>
			{#if question.fact === 'ca.use_tax.method' && currentValue === 'lookup_table'}
				<p class="question-inline-hint" role="note">
					Automatically estimates use tax on untaxed items under $1,000 using the FTB 540 AGI lookup table (Form 540 Line 91).
				</p>
			{/if}
		{:else if question.kind === 'text' && isBusinessCodeQuestion}
			<div class="business-code-wrap">
				<div class="business-code-row">
					<input
						id={`input-${question.fact}`}
						type="text"
						inputmode="numeric"
						maxlength={6}
						placeholder="e.g. 611000"
						class="text-field size-code business-code-input"
						value={typeof currentValue === 'string' ? currentValue : ''}
						onchange={(e) => updateValue((e.target as HTMLInputElement).value)}
					/>
					<button
						type="button"
						class="btn-code-finder"
						onclick={() => (showCodeFinder = true)}
					>
						<Icon name="search" size={13} />
						<span>Find code</span>
					</button>
				</div>
				{#if matchedBusinessCode}
					<p class="code-match-caption">{matchedBusinessCode.description}</p>
				{/if}
			</div>
			{#if showCodeFinder}
				<BusinessCodeModal
					currentCode={typeof currentValue === 'string' ? currentValue : ''}
					activityText={siblingBusinessActivity}
					onselect={(code) => updateValue(code)}
					onclose={() => (showCodeFinder = false)}
				/>
			{/if}
		{:else if question.kind === 'text' && isStateCodeQuestion}
			<input
				id={`input-${question.fact}`}
				type="text"
				list="t4a-us-states"
				maxlength={2}
				autocapitalize="characters"
				placeholder="e.g. CA"
				class={`text-field size-${textInputSize} state-code-input`}
				value={typeof currentValue === 'string' ? currentValue : ''}
				onchange={(e) => updateValue((e.target as HTMLInputElement).value.trim().toUpperCase())}
			/>
			<datalist id="t4a-us-states">
				{#each US_STATES as st (st.code)}
					<option value={st.code}>{st.name}</option>
				{/each}
			</datalist>
		{:else if question.kind === 'text'}
			<input
				id={`input-${question.fact}`}
				type="text"
				inputmode={question.fact === 'ca.use_tax.local_rate' ? 'decimal' : undefined}
				placeholder={question.fact === 'ca.use_tax.local_rate' ? 'e.g. 8.75' : undefined}
				class={`text-field size-${textInputSize}`}
				value={typeof currentValue === 'string' ? currentValue : ''}
				onchange={(e) => updateValue((e.target as HTMLInputElement).value)}
			/>
		{:else if question.kind === 'date'}
			<DateInput
				id={`input-${question.fact}`}
				value={dateIsoValue}
				ariaLabel={question.label}
				required={question.required}
				invalid={questionIssues.length > 0}
				onchange={(iso) => updateValue(iso ? { date: iso } : null)}
			/>
		{:else if question.kind === 'count'}
			{#snippet countStepper()}
				<div class="count-field-wrap">
					<div class="count-stepper" class:has-error={Boolean(countError)}>
						<button
							type="button"
							tabindex="-1"
							class="stepper-btn"
							disabled={(typeof currentValue === 'number' ? currentValue : countMin) <= countMin}
							onclick={() => handleCountChange(-1)}
							aria-label="Decrease count"
						>
							−
						</button>
						<input
							id={`input-${question.fact}`}
							type="text"
							inputmode="numeric"
							class="count-input"
							aria-label={isMonthsLivedQuestion ? 'Months lived with you (0 to 12)' : question.label}
							aria-invalid={countError ? 'true' : undefined}
							value={countDraft}
							oninput={(e) => {
								countDraft = (e.target as HTMLInputElement).value;
								if (countError) countError = '';
							}}
							onchange={(e) => commitCountDraft((e.target as HTMLInputElement).value)}
							onkeydown={handleCountKeyDown}
						/>
						<button
							type="button"
							class="stepper-btn"
							disabled={countMax !== null && (typeof currentValue === 'number' ? currentValue : countMin) >= countMax}
							onclick={() => handleCountChange(1)}
							aria-label="Increase count"
						>
							+
						</button>
					</div>
					{#if countMax !== null}
						<span class="count-range-hint">{countMin}–{countMax}{isMonthsLivedQuestion ? ' months' : ''}</span>
					{/if}
				</div>
				{#if countError}
					<p class="count-error" role="alert">{countError}</p>
				{/if}
			{/snippet}

			{#if isMonthsLivedQuestion}
				<div class="months-lived-wrap">
					<div class="bool-group" role="radiogroup" aria-label={question.label}>
						<button
							id={`input-${question.fact}-full-year`}
							type="button"
							role="radio"
							aria-checked={currentValue === 12 && !partYearOpen}
							class="choice-btn"
							class:selected={currentValue === 12 && !partYearOpen}
							onclick={selectFullYearMonths}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							Full year (12 months)
						</button>
						<button
							id={`input-${question.fact}-part-year`}
							type="button"
							role="radio"
							aria-checked={showPartYearStepper}
							class="choice-btn"
							class:selected={showPartYearStepper}
							onclick={selectPartYearMonths}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							Part of year
						</button>
					</div>
					{#if showPartYearStepper}
						{@render countStepper()}
					{/if}
				</div>
			{:else if isFairRentalDaysQuestion}
				<div class="months-lived-wrap">
					<div class="bool-group" role="radiogroup" aria-label={question.label}>
						<button
							id={`input-${question.fact}-full-year`}
							type="button"
							role="radio"
							aria-checked={currentValue === fullYearDays && !partYearOpen}
							class="choice-btn"
							class:selected={currentValue === fullYearDays && !partYearOpen}
							onclick={selectFullYearDays}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							Full year ({fullYearDays} days)
						</button>
						<button
							id={`input-${question.fact}-part-year`}
							type="button"
							role="radio"
							aria-checked={showPartYearDaysInput}
							class="choice-btn"
							class:selected={showPartYearDaysInput}
							onclick={selectPartYearDays}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							Part of year
						</button>
					</div>
					{#if showPartYearDaysInput}
						<div class="direct-count-wrap">
							<input
								id={`input-${question.fact}`}
								type="text"
								inputmode="numeric"
								maxlength={3}
								placeholder="e.g. 180"
								class="text-field size-short direct-count-input"
								class:has-error={Boolean(countError)}
								aria-label={`Fair rental days (0 to ${fullYearDays})`}
								aria-invalid={countError ? 'true' : undefined}
								value={countDraft}
								oninput={(e) => {
									countDraft = (e.target as HTMLInputElement).value;
									if (countError) countError = '';
								}}
								onchange={(e) => commitCountDraft((e.target as HTMLInputElement).value)}
								onkeydown={handleCountKeyDown}
							/>
							<span class="count-range-hint">days (0–{fullYearDays})</span>
						</div>
						{#if countError}
							<p class="count-error" role="alert">{countError}</p>
						{/if}
					{/if}
				</div>
			{:else if isPersonalUseDaysQuestion}
				<div class="months-lived-wrap">
					<div class="bool-group" role="radiogroup" aria-label={question.label}>
						<button
							id={`input-${question.fact}-none`}
							type="button"
							role="radio"
							aria-checked={currentValue === 0 && !partYearOpen}
							class="choice-btn"
							class:selected={currentValue === 0 && !partYearOpen}
							onclick={selectNoPersonalDays}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							None (0 days)
						</button>
						<button
							id={`input-${question.fact}-custom`}
							type="button"
							role="radio"
							aria-checked={showCustomPersonalDaysInput}
							class="choice-btn"
							class:selected={showCustomPersonalDaysInput}
							onclick={selectSomePersonalDays}
						>
							<span class="radio-indicator" aria-hidden="true"></span>
							Some personal days
						</button>
					</div>
					{#if showCustomPersonalDaysInput}
						<div class="direct-count-wrap">
							<input
								id={`input-${question.fact}`}
								type="text"
								inputmode="numeric"
								maxlength={3}
								placeholder="e.g. 14"
								class="text-field size-short direct-count-input"
								class:has-error={Boolean(countError)}
								aria-label={`Personal use days (0 to ${fullYearDays})`}
								aria-invalid={countError ? 'true' : undefined}
								value={countDraft}
								oninput={(e) => {
									countDraft = (e.target as HTMLInputElement).value;
									if (countError) countError = '';
								}}
								onchange={(e) => commitCountDraft((e.target as HTMLInputElement).value)}
								onkeydown={handleCountKeyDown}
							/>
							<span class="count-range-hint">days (0–{fullYearDays})</span>
						</div>
						{#if countError}
							<p class="count-error" role="alert">{countError}</p>
						{/if}
					{/if}
				</div>
			{:else if isPlacedInServiceYearQuestion}
				<div class="direct-count-wrap">
					<input
						id={`input-${question.fact}`}
						type="text"
						inputmode="numeric"
						maxlength={4}
						placeholder="e.g. 2020"
						class="text-field size-short direct-count-input"
						class:has-error={Boolean(countError)}
						aria-label={question.label}
						aria-invalid={countError ? 'true' : undefined}
						value={countDraft}
						oninput={(e) => {
							countDraft = (e.target as HTMLInputElement).value;
							if (countError) countError = '';
						}}
						onchange={(e) => commitCountDraft((e.target as HTMLInputElement).value)}
						onkeydown={handleCountKeyDown}
					/>
					<span class="count-range-hint">4-digit year (1900–{appState.taxYear})</span>
				</div>
				{#if countError}
					<p class="count-error" role="alert">{countError}</p>
				{/if}
			{:else if isPlacedInServiceMonthQuestion}
				<select
					id={`input-${question.fact}`}
					class="month-select"
					aria-label={question.label}
					value={typeof currentValue === 'number' && currentValue >= 1 && currentValue <= 12
						? String(currentValue)
						: ''}
					onchange={(e) => {
						const raw = (e.target as HTMLSelectElement).value;
						updateValue(raw ? Number.parseInt(raw, 10) : null);
					}}
				>
					<option value="">Select month…</option>
					{#each MONTHS_LIST as m (m.value)}
						<option value={String(m.value)}>{m.label}</option>
					{/each}
				</select>
			{:else}
				{@render countStepper()}
			{/if}
		{:else if question.kind === 'document'}
			<div class="document-prompt">
				<p class="document-summary-text">{currentValue}</p>
				<button
					type="button"
					class="btn-manage-docs"
					onclick={() => (appState.activeScreen = 'documents')}
				>
					Manage W-2s & 1099s →
				</button>
			</div>
		{/if}
	</fieldset>
	{#if questionIssues.length > 0}
		<p class="question-attention" role="note">
			<ProgressDot status="attention" />
			<span>{sanitizeDiagnosticMessage(questionIssues[0].message)}</span>
		</p>
	{/if}
	{#if question.fact in appState.interviewDrafts && !appState.interviewPending}
		<p role="alert">This answer has not been saved. <button type="button" onclick={() => updateValue(currentValue)}>Retry answer</button></p>
	{/if}
</div>

<style>
	.question-card {
		grid-column: span var(--q-span, 12);
		min-width: 0;
		width: 100%;
		padding: var(--space-0-5) 0;
		display: flex;
		flex-direction: column;
		justify-content: flex-start;
		gap: var(--space-1-5);
	}

	.question-card.has-attention {
		border-left: 3px solid var(--error);
		padding-left: var(--space-2-5);
		background: var(--error-bg);
		border-radius: var(--radius-sm);
		padding-top: var(--space-1-5);
		padding-bottom: var(--space-1-5);
		padding-right: var(--space-2);
	}

	.question-card.has-attention .question-label {
		color: var(--error);
	}

	.question-card.has-attention .text-field,
	.question-card.has-attention .choice-select,
	.question-card.has-attention .count-stepper {
		border-color: var(--error);
	}

	.question-card.has-attention .text-field:focus,
	.question-card.has-attention .choice-select:focus {
		border-color: var(--error);
		box-shadow: 0 0 0 2px var(--error-ring);
	}

	.question-card.has-attention .choice-card:not(.selected) {
		border-color: var(--error-border);
	}

	.question-card.has-attention :global(input[type='checkbox'].t4a-checkbox:not(:checked)) {
		border-color: var(--error);
		background-color: var(--error-bg);
	}

	.question-attention {
		margin: 0;
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--error);
		line-height: 1.35;
	}

	@media (max-width: 720px) {
		.question-card {
			grid-column: 1 / -1;
		}
	}

	.question-header {
		display: block;
		line-height: 1.35;
	}

	.question-label {
		display: inline;
		font-size: var(--text-sm);
		font-weight: 600;
		color: var(--text-primary);
		line-height: 1.35;
	}

	.question-inline-hint {
		margin: 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.4;
	}

	.required-mark {
		color: var(--error);
		margin-left: 2px;
	}

	.citation-badge {
		display: inline-block;
		margin-top: var(--space-1-5);
		font-family: var(--font-mono);
		font-size: var(--text-2xs);
		color: var(--text-muted);
		background: var(--bg-surface-sunken);
		padding: 1px 6px;
		border-radius: var(--radius-sm);
		width: fit-content;
		border: 1px solid var(--border-subtle);
	}

	.help-toggle {
		min-width: 22px;
		min-height: 22px;
		width: 22px;
		height: 22px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		vertical-align: middle;
		margin-left: 4px;
		margin-top: -2px;
		background: transparent;
		border: 1px solid transparent;
		padding: 0;
		border-radius: var(--radius-full);
		color: var(--text-muted);
		cursor: pointer;
		transition: color 0.14s ease, background-color 0.14s ease, border-color 0.14s ease;
	}

	.help-toggle:hover,
	.help-toggle.active {
		color: var(--primary);
		background: var(--primary-subtle);
		border-color: var(--primary-subtle);
	}

	.help-popover {
		position: fixed;
		z-index: 50;
		width: min(360px, calc(100vw - 24px));
		max-height: calc(100vh - 24px);
		overflow-y: auto;
		padding: var(--space-2-5) var(--space-3);
		border-radius: var(--radius-md);
		background: var(--bg-surface-elevated);
		border: 1px solid var(--border-default);
		border-top: 2px solid var(--primary);
		box-shadow: var(--shadow-lg);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
	}

	.help-popover p {
		margin: 0;
	}

	.help-summary {
		color: var(--text-primary);
	}

	.help-example {
		padding-top: var(--space-1-5);
		border-top: 1px solid var(--border-subtle);
		color: var(--text-secondary);
	}

	.help-example strong {
		color: var(--text-primary);
		font-weight: 600;
	}

	.question-control {
		border: 0;
		padding: 0;
		margin: 0;
		min-width: 0;
	}

	.bool-group {
		display: inline-flex;
		flex-wrap: wrap;
		gap: var(--space-1-5);
	}

	.choice-btn {
		min-width: 72px;
		min-height: 30px;
		padding: var(--space-1) var(--space-3);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		font-weight: 500;
		cursor: pointer;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--space-1-5);
		transition: all 0.14s ease;
	}

	.choice-btn:hover {
		border-color: var(--primary);
	}

	.choice-btn.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
	}

	.choice-list {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		max-width: 440px;
	}

	.choice-list.compact-choices {
		flex-direction: row;
		flex-wrap: wrap;
		gap: var(--space-1-5);
		max-width: none;
	}

	.choice-list.grid-choices {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
		gap: var(--space-1-5);
		max-width: none;
	}

	.choice-select {
		width: 100%;
		max-width: 24rem;
		min-height: 34px;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		outline: none;
		transition: border-color 0.15s ease;
	}

	.choice-select:focus {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.state-code-input {
		text-transform: uppercase;
		font-family: var(--font-mono);
	}

	.state-code-input::placeholder {
		text-transform: none;
	}

	.label-tail-nowrap {
		white-space: nowrap;
	}

	.choice-card {
		min-height: 30px;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		cursor: pointer;
		display: flex;
		align-items: center;
		gap: var(--space-2);
		text-align: left;
		transition: all 0.14s ease;
	}

	.choice-card.compact-choice {
		flex: 0 1 auto;
		padding: var(--space-1) var(--space-2-5);
	}

	.choice-card:hover {
		border-color: var(--primary);
	}

	.choice-card.selected {
		border-color: var(--primary);
		background: var(--primary-subtle);
		color: var(--primary);
		font-weight: 600;
	}

	.radio-indicator {
		width: 14px;
		height: 14px;
		flex-shrink: 0;
		border-radius: 50%;
		border: 1.75px solid var(--border-strong);
		display: flex;
		align-items: center;
		justify-content: center;
	}

	.selected .radio-indicator {
		border-color: var(--primary);
		background: var(--primary);
	}

	.text-field {
		width: 100%;
		max-width: 24rem;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		outline: none;
		transition: border-color 0.15s ease;
	}

	.text-field.size-short {
		max-width: 7rem;
	}

	.text-field.size-code {
		max-width: 12rem;
		font-family: var(--font-mono);
	}

	.business-code-wrap {
		display: flex;
		flex-direction: column;
		gap: 4px;
	}

	.business-code-row {
		display: flex;
		align-items: center;
		gap: var(--space-1-5);
		flex-wrap: nowrap;
	}

	.business-code-input {
		width: 5.75rem;
		max-width: 5.75rem;
		padding: var(--space-1-5) var(--space-2);
		flex: 0 0 auto;
	}

	.btn-code-finder {
		display: inline-flex;
		align-items: center;
		gap: 4px;
		padding: 5px 8px;
		border-radius: var(--radius-md);
		border: 1px solid var(--border-strong);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
		font-weight: 600;
		white-space: nowrap;
		cursor: pointer;
		transition: border-color 0.14s ease, background 0.14s ease, color 0.14s ease;
	}

	.btn-code-finder:hover {
		border-color: var(--primary);
		background: var(--primary-soft);
		color: var(--primary);
	}

	.code-match-caption {
		margin: 0;
		font-size: 11px;
		color: var(--text-secondary);
		line-height: 1.35;
	}

	.text-field.size-medium {
		max-width: 24rem;
	}

	.text-field.size-long {
		max-width: 30rem;
	}

	:global(.question-card .money-input-container) {
		max-width: 16rem;
	}

	@media (max-width: 720px) {
		.text-field,
		.text-field.size-short,
		.text-field.size-code,
		.text-field.size-medium,
		.text-field.size-long,
		:global(.question-card .money-input-container) {
			max-width: none;
		}
	}

	.text-field:focus {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.months-lived-wrap {
		display: flex;
		flex-direction: column;
		align-items: flex-start;
		gap: var(--space-2);
	}

	.count-field-wrap {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.direct-count-wrap {
		display: flex;
		align-items: center;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.direct-count-input {
		width: 7rem;
		max-width: 7rem;
		font-family: var(--font-mono);
		font-variant-numeric: tabular-nums;
	}

	.direct-count-input.has-error {
		border-color: var(--error);
	}

	.month-select {
		width: 100%;
		max-width: 12rem;
		padding: var(--space-1-5) var(--space-2-5);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-sm);
		outline: none;
		transition: border-color 0.15s ease;
	}

	.month-select:focus {
		border-color: var(--primary);
		box-shadow: 0 0 0 2px var(--primary-subtle);
	}

	.count-stepper {
		display: inline-flex;
		align-items: center;
		border: 1px solid var(--border-default);
		border-radius: var(--radius-md);
		background: var(--bg-surface);
		overflow: hidden;
	}

	.count-stepper.has-error {
		border-color: var(--error);
	}

	.stepper-btn {
		min-width: 30px;
		min-height: 30px;
		padding: var(--space-1) var(--space-2-5);
		border: none;
		background: transparent;
		color: var(--text-primary);
		font-size: var(--text-base);
		font-weight: 600;
		cursor: pointer;
		transition: background-color 0.15s ease;
	}

	.stepper-btn:hover:not(:disabled) {
		background: var(--bg-surface-sunken);
	}

	.stepper-btn:disabled {
		opacity: 0.3;
		cursor: not-allowed;
	}

	.count-input {
		width: 48px;
		min-height: 28px;
		padding: 0 var(--space-1);
		border: none;
		border-left: 1px solid var(--border-subtle);
		border-right: 1px solid var(--border-subtle);
		background: transparent;
		color: var(--text-primary);
		font-family: var(--font-mono);
		font-size: var(--text-sm);
		font-weight: 600;
		text-align: center;
		outline: none;
	}

	.count-input:focus {
		background: var(--primary-subtle);
	}

	.count-range-hint {
		font-size: var(--text-xs);
		color: var(--text-muted);
	}

	.count-error {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 500;
		color: var(--error);
	}

	.document-prompt {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--space-3);
		padding: var(--space-2) var(--space-3);
		background: var(--bg-surface-sunken);
		border-radius: var(--radius-md);
	}

	.document-summary-text {
		margin: 0;
		font-size: var(--text-sm);
		font-weight: 500;
		color: var(--text-secondary);
	}

	.btn-manage-docs {
		padding: var(--space-1) var(--space-2-5);
		background: var(--primary);
		color: var(--primary-contrast);
		border: none;
		border-radius: var(--radius-md);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
		white-space: nowrap;
	}

	.btn-manage-docs:hover {
		background: var(--primary-hover);
	}
</style>
