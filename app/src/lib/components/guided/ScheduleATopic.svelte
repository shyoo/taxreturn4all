<script lang="ts">
	import { appState } from '../../engine/state.svelte';
	import { sanitizeDiagnosticMessage } from '../../engine/progress';
	import type { Diagnostic, FactId, FactValue, MortgagePointsHistory, Question } from '../../engine/types';
	import { centsToMoney, formatMoney, moneyToCents } from '../../util/money';
	import Icon from '../Icon.svelte';
	import MoneyInput from '../MoneyInput.svelte';
	import QuestionRenderer from '../QuestionRenderer.svelte';
	import GuidedExample from './GuidedExample.svelte';
	import LiveCalcStrip from './LiveCalcStrip.svelte';
	import MortgagePointsModal from './MortgagePointsModal.svelte';
	import YesNoGate from './YesNoGate.svelte';
	import {
		analyzeForm1098Statements,
		buildClearPointsFactPatch,
		buildPointsFactPatch,
		buildPointsHistoryRecord,
		computeFirstLastAverageCents,
		computePointsDeduction,
		formatBpsPercent,
		historyRecordToPointsInput,
		type MortgagePointsInput,
		type MortgageVintage
	} from './mortgageHelper';

	interface Props {
		mode: 'itemized_home' | 'itemized_medical';
		questions: Question[];
		disabled?: boolean;
	}

	let { mode, questions, disabled = false }: Props = $props();

	const hasCalifornia = $derived(
		appState.summary.jurisdictions.some((j) => j.id.toLowerCase() === 'ca')
	);
	const isMfs = $derived.by(() => {
		const fs = appState.progressFederalPage?.questions.find((item) => item.fact === 'us.filing_status')?.value;
		return typeof fs === 'string' && (fs.toLowerCase() === 'mfs' || fs.toLowerCase() === 'married_filing_separately');
	});

	const loanAnalysis = $derived(
		analyzeForm1098Statements(appState.progressDocuments, isMfs, appState.taxYear || 2025)
	);
	let mortgageTransferredChoice = $state<boolean | null>(null);

	const prePulledSaltCents = $derived(
		appState.progressDocuments.reduce((sum, doc) => {
			const k = doc.kind.toLowerCase();
			let next = sum;
			if (k === 'w2' || k === '1099-r') {
				next += moneyToCents(doc.data.state_withholding ?? doc.data.box14_state_withholding ?? '0');
			}
			if (k === 'w2' && doc.data.box14_items) {
				try {
					const items = JSON.parse(doc.data.box14_items) as Array<{ label?: string; amount?: string }>;
					for (const item of items) {
						if (/\b(?:ca\s*)?sdi\b|\bcasdi\b/i.test(item.label ?? '')) {
							next += moneyToCents(item.amount ?? '0');
						}
					}
				} catch {
					// ignore malformed draft json
				}
			}
			return next;
		}, 0n)
	);

	let liveStats = $state({
		stdDed: '0.00',
		itemized: '0.00',
		applied: '0.00',
		agi: '0.00',
		medDeductible: '0.00',
		l8a: '0.00',
		l8b: '0.00',
		l8c: '0.00',
		ratio: '1',
		avgBalance: '0.00',
		pointsReportedCurrent: '0.00',
		pointsUnreportedCurrent: '0.00'
	});

	let mortgageEligible = $state(false);
	let avgMode = $state<'direct' | 'first_last'>('direct');
	let selectedVintage = $state<MortgageVintage>('newer');
	let directAvgValue = $state('');
	let firstBalanceValue = $state('');
	let lastBalanceValue = $state('');
	let unreportedInterestValue = $state('');
	let mortgageLoaded = $state(false);
	let medical0PaidValue = $state('');
	let medical0EligibleValue = $state(false);

	// Rule 4b modal state for adding/editing mortgage or refinance points
	let pointsModalOpen = $state(false);
	let pointsModalMode = $state<'add' | 'edit'>('add');
	let pointsModalIndex = $state(0);
	let pointsModalInitial = $state<MortgagePointsInput>(defaultPointsInput());
	let pointsModalBusy = $state(false);
	let pointsModalError = $state('');

	function defaultPointsInput(overrides: Partial<MortgagePointsInput> = {}): MortgagePointsInput {
		return {
			label: '',
			loanType: 'refinance',
			pointsDate: loanAnalysis.earliestOriginationDate || '',
			pointsPaid: '',
			isReported: false,
			termMonths: 360,
			paymentsThisYear: 12,
			eligibleImmediateShare: '0.00',
			previouslyDeducted: '0.00',
			hasEnded: false,
			isSameLenderRefinance: false,
			isEligible: true,
			notes: '',
			...overrides
		};
	}

	const savedPointsList = $derived<MortgagePointsHistory[]>(
		appState.carryoverHistory?.mortgage_points ?? []
	);
	const allocatedReportedPointsCents = $derived(
		savedPointsList
			.filter((p) => p.is_reported)
			.reduce((sum, p) => sum + (moneyToCents(p.points_paid) > 0n ? moneyToCents(p.points_paid) : 0n), 0n)
	);
	const unallocatedBox6Cents = $derived(
		loanAnalysis.totalBox6Cents > allocatedReportedPointsCents
			? loanAnalysis.totalBox6Cents - allocatedReportedPointsCents
			: 0n
	);

	function qVal(factId: string): FactValue | undefined {
		return questions.find((q) => q.fact === factId)?.value ?? undefined;
	}

	let lastSeenValues: Record<string, unknown> = {};

	$effect(() => {
		const qPaid = questions.find((q) => q.fact === 'us.scha.medical.0.paid');
		if (qPaid && (!('us.scha.medical.0.paid' in lastSeenValues) || lastSeenValues['us.scha.medical.0.paid'] !== qPaid.value)) {
			lastSeenValues['us.scha.medical.0.paid'] = qPaid.value;
			medical0PaidValue =
				typeof qPaid.value === 'string' && moneyToCents(qPaid.value) > 0n ? qPaid.value : '';
		}
		const qElig = questions.find((q) => q.fact === 'us.scha.medical.0.is_eligible');
		if (qElig && (!('us.scha.medical.0.is_eligible' in lastSeenValues) || lastSeenValues['us.scha.medical.0.is_eligible'] !== qElig.value)) {
			lastSeenValues['us.scha.medical.0.is_eligible'] = qElig.value;
			medical0EligibleValue = qElig.value === true;
		}
	});

	$effect(() => {
		void appState.deltaCounter;
		const hasMedPaidInQuestions = questions.some((q) => q.fact === 'us.scha.medical.0.paid');
		const hasMedEligInQuestions = questions.some((q) => q.fact === 'us.scha.medical.0.is_eligible');
		let cancelled = false;
		void Promise.all([
			appState.engine.explain({ id: 'us.f1040.l12e' }).catch(() => null),
			appState.engine.explain({ id: 'us.f1040.l11a' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l4' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l1' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l8a' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l8b' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.l8c' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.ws.mortgage.l14' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.ws.mortgage.l12' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.mortgage.points_reported.current' }).catch(() => null),
			appState.engine.explain({ id: 'us.scha.mortgage.points_unreported.current' }).catch(() => null)
		]).then(([ded, agi, med, medL1, l8a, l8b, l8c, ratioNode, avgNode, ptsRep, ptsUnrep]) => {
			if (cancelled) return;
			const stdVal = ded?.inputs.find((i) => i.id.includes('std_deduction'))?.value ?? '0.00';
			const itemVal =
				ded?.inputs.find((i) => i.id.includes('scha.l17') || i.id.includes('itemized'))?.value ??
				'0.00';
			liveStats = {
				stdDed: stdVal,
				itemized: itemVal,
				applied: ded?.value ?? '0.00',
				agi: agi?.value ?? '0.00',
				medDeductible: med?.value ?? '0.00',
				l8a: l8a?.value ?? '0.00',
				l8b: l8b?.value ?? '0.00',
				l8c: l8c?.value ?? '0.00',
				ratio: ratioNode?.value ?? '0',
				avgBalance: avgNode?.value ?? '0.00',
				pointsReportedCurrent: ptsRep?.value ?? '0.00',
				pointsUnreportedCurrent: ptsUnrep?.value ?? '0.00'
			};
			if (medL1 && (!hasMedPaidInQuestions || !hasMedEligInQuestions)) {
				if (!hasMedPaidInQuestions) {
					const paid = medL1.inputs.find((i) => i.id === 'us.scha.medical.0.paid')?.value;
					medical0PaidValue = paid && moneyToCents(paid) > 0n ? paid : '';
				}
				if (!hasMedEligInQuestions) {
					const elig = medL1.inputs.find((i) => i.id === 'us.scha.medical.0.is_eligible')?.value;
					medical0EligibleValue = elig === 'true';
				}
			}
			if (ratioNode && !mortgageLoaded) {
				const eligIn = ratioNode.inputs.find((i) => i.id === 'us.scha.mortgage.is_eligible')?.value;
				mortgageEligible = eligIn === 'true';
				mortgageLoaded = true;
			}
		});
		return () => {
			cancelled = true;
		};
	});

	// Sync initial mortgage balance fields from interview questions when mounted / reloaded
	$effect(() => {
		const elig = qVal('us.scha.mortgage.is_eligible');
		if (elig !== undefined) mortgageEligible = elig === true;

		const method = qVal('us.scha.mortgage.average_method');
		const first = qVal('us.scha.mortgage.first_balance');
		const last = qVal('us.scha.mortgage.last_balance');
		const vintage = qVal('us.scha.mortgage.average_vintage');
		const newer = qVal('us.scha.mortgage.newer_acquisition_average');
		const older = qVal('us.scha.mortgage.older_acquisition_average');
		const gf = qVal('us.scha.mortgage.grandfathered_average');
		const unrep = qVal('us.scha.mortgage.interest_not_reported');

		if (method === 'first_last') {
			avgMode = 'first_last';
			if (typeof vintage === 'string' && (vintage === 'newer' || vintage === 'older' || vintage === 'grandfathered')) {
				selectedVintage = vintage;
			}
			if (typeof first === 'string' && moneyToCents(first) > 0n && !firstBalanceValue) firstBalanceValue = first;
			if (typeof last === 'string' && moneyToCents(last) > 0n && !lastBalanceValue) lastBalanceValue = last;
		} else {
			if (typeof newer === 'string' && moneyToCents(newer) > 0n) {
				selectedVintage = 'newer';
				if (!directAvgValue) directAvgValue = newer;
			} else if (typeof older === 'string' && moneyToCents(older) > 0n) {
				selectedVintage = 'older';
				if (!directAvgValue) directAvgValue = older;
			} else if (typeof gf === 'string' && moneyToCents(gf) > 0n) {
				selectedVintage = 'grandfathered';
				if (!directAvgValue) directAvgValue = gf;
			} else if (loanAnalysis.earliestOriginationDate) {
				selectedVintage = loanAnalysis.inferredVintage;
			}
		}
		if (typeof unrep === 'string' && moneyToCents(unrep) > 0n && !unreportedInterestValue) {
			unreportedInterestValue = unrep;
		}
	});

	// Exact BigInt-cent 7.5% AGI medical floor (`irs.i1040sca.2025` Line 3: 7.5% = 75/1000)
	const agiCents = $derived(moneyToCents(liveStats.agi) > 0n ? moneyToCents(liveStats.agi) : 0n);
	const medicalFloorCents = $derived((agiCents * 75n + 500n) / 1000n);

	const OTHER_TAX_ORDER: Record<string, number> = {
		'us.scha.taxes.income': 0,
		'us.scha.taxes.sales': 1,
		'us.scha.taxes.foreign_income': 2
	};

	const effectiveAvgCents = $derived(
		avgMode === 'first_last'
			? computeFirstLastAverageCents(moneyToCents(firstBalanceValue), moneyToCents(lastBalanceValue))
			: moneyToCents(directAvgValue) > 0n
				? moneyToCents(directAvgValue)
				: moneyToCents(liveStats.avgBalance)
	);
	const showCaCapNote = $derived(
		hasCalifornia && selectedVintage === 'newer' && effectiveAvgCents > 750_000_00n
	);
	const taxQuestions = $derived(questions.filter((q) => q.fact.startsWith('us.scha.taxes.')));
	const realEstateQuestion = $derived(
		taxQuestions.find((q) => q.fact === 'us.scha.taxes.real_estate') ?? null
	);
	const personalPropertyQuestion = $derived(
		taxQuestions.find((q) => q.fact === 'us.scha.taxes.personal_property') ?? null
	);
	const otherTaxQuestions = $derived(
		taxQuestions
			.filter(
				(q) =>
					q.fact !== 'us.scha.taxes.real_estate' && q.fact !== 'us.scha.taxes.personal_property'
			)
			.slice()
			.sort((a, b) => (OTHER_TAX_ORDER[a.fact] ?? 99) - (OTHER_TAX_ORDER[b.fact] ?? 99))
	);
	const otherHomeQuestions = $derived(
		questions.filter(
			(q) => !q.fact.startsWith('us.scha.mortgage.') && !q.fact.startsWith('us.scha.taxes.')
		)
	);

	function vintageFactId(v: MortgageVintage): FactId {
		if (v === 'grandfathered') return 'us.scha.mortgage.grandfathered_average';
		if (v === 'older') return 'us.scha.mortgage.older_acquisition_average';
		return 'us.scha.mortgage.newer_acquisition_average';
	}

	async function handleMortgageEligibleToggle(checked: boolean) {
		mortgageEligible = checked;
		await appState.setFact('us.scha.mortgage.is_eligible', checked ? true : null);
	}

	async function saveDirectAverage(vintage: MortgageVintage, value: string) {
		const cents = moneyToCents(value);
		directAvgValue = cents > 0n ? value : '';
		const patch: [FactId, FactValue | null][] = [
			['us.scha.mortgage.newer_acquisition_average', null],
			['us.scha.mortgage.older_acquisition_average', null],
			['us.scha.mortgage.grandfathered_average', null],
			['us.scha.mortgage.average_method', null],
			['us.scha.mortgage.average_vintage', null],
			['us.scha.mortgage.average_is_eligible', null]
		];
		if (cents > 0n) {
			patch.push([vintageFactId(vintage), centsToMoney(cents)]);
		}
		await appState.setFacts(patch);
	}

	async function saveFirstLastBalances(vintage: MortgageVintage, first: string, last: string) {
		const fCents = moneyToCents(first);
		const lCents = moneyToCents(last);
		const patch: [FactId, FactValue | null][] = [
			['us.scha.mortgage.newer_acquisition_average', null],
			['us.scha.mortgage.older_acquisition_average', null],
			['us.scha.mortgage.grandfathered_average', null]
		];
		if (fCents > 0n && lCents > 0n) {
			patch.push(
				['us.scha.mortgage.average_method', 'first_last'],
				['us.scha.mortgage.average_vintage', vintage],
				['us.scha.mortgage.average_is_eligible', true],
				['us.scha.mortgage.first_balance', centsToMoney(fCents)],
				['us.scha.mortgage.last_balance', centsToMoney(lCents)]
			);
		} else {
			patch.push(
				['us.scha.mortgage.first_balance', fCents > 0n ? centsToMoney(fCents) : null],
				['us.scha.mortgage.last_balance', lCents > 0n ? centsToMoney(lCents) : null]
			);
		}
		await appState.setFacts(patch);
	}

	async function handleModeSwitch(next: 'direct' | 'first_last') {
		if (next === avgMode) return;
		avgMode = next;
		if (next === 'direct') {
			await saveDirectAverage(selectedVintage, directAvgValue);
		} else {
			if (!firstBalanceValue && loanAnalysis.suggestedBalanceCents > 0n) {
				firstBalanceValue = centsToMoney(loanAnalysis.suggestedBalanceCents);
			}
			await saveFirstLastBalances(selectedVintage, firstBalanceValue, lastBalanceValue);
		}
	}

	async function handleVintageChange(next: MortgageVintage) {
		selectedVintage = next;
		if (avgMode === 'direct') {
			await saveDirectAverage(next, directAvgValue);
		} else {
			await saveFirstLastBalances(next, firstBalanceValue, lastBalanceValue);
		}
	}

	async function applySuggestedBalance() {
		if (loanAnalysis.suggestedBalanceCents <= 0n) return;
		const val = centsToMoney(loanAnalysis.suggestedBalanceCents);
		selectedVintage = loanAnalysis.inferredVintage;
		avgMode = 'direct';
		await saveDirectAverage(loanAnalysis.inferredVintage, val);
	}

	async function handleUnreportedInterestChange(val: string) {
		const cents = moneyToCents(val);
		unreportedInterestValue = cents > 0n ? val : '';
		await appState.setFact('us.scha.mortgage.interest_not_reported', cents > 0n ? centsToMoney(cents) : null);
	}

	function openAddPointsModal(overrides: Partial<MortgagePointsInput> = {}) {
		pointsModalMode = 'add';
		pointsModalIndex = savedPointsList.length;
		pointsModalInitial = defaultPointsInput(overrides);
		pointsModalError = '';
		pointsModalOpen = true;
	}

	function openEditPointsModal(record: MortgagePointsHistory) {
		pointsModalMode = 'edit';
		pointsModalIndex = record.points_index;
		pointsModalInitial = historyRecordToPointsInput(record);
		pointsModalError = '';
		pointsModalOpen = true;
	}

	async function handleSavePoints(input: MortgagePointsInput) {
		pointsModalBusy = true;
		pointsModalError = '';
		try {
			const patch = buildPointsFactPatch(pointsModalIndex, input);
			const ok = await appState.setFacts(patch);
			if (!ok) {
				pointsModalError = appState.error || 'Could not save mortgage points.';
				return;
			}
			const existing = appState.carryoverHistory;
			const nextRecord = buildPointsHistoryRecord(pointsModalIndex, input);
			const others = (existing?.mortgage_points ?? []).filter(
				(p) => p.points_index !== pointsModalIndex
			);
			others.push(nextRecord);
			others.sort((a, b) => a.points_index - b.points_index);
			await appState.saveCarryoverHistory({
				capital_loss: existing?.capital_loss ?? null,
				charitable: existing?.charitable ?? [],
				digital_assets_answer: existing?.digital_assets_answer ?? null,
				rental_assets: existing?.rental_assets ?? [],
				mortgage_points: others
			});
			pointsModalOpen = false;
		} catch (e) {
			pointsModalError = e instanceof Error ? e.message : String(e);
		} finally {
			pointsModalBusy = false;
		}
	}

	async function handleRemovePoints(index: number) {
		const existing = appState.carryoverHistory;
		const kept = (existing?.mortgage_points ?? [])
			.filter((p) => p.points_index !== index)
			.sort((a, b) => a.points_index - b.points_index);

		const patch: [FactId, FactValue | null][] = [];
		const maxOld = (existing?.mortgage_points ?? []).reduce((m, p) => Math.max(m, p.points_index), index);
		for (let i = 0; i <= maxOld; i++) {
			patch.push(...buildClearPointsFactPatch(i));
		}
		const reindexed = kept.map((rec, newIdx) => ({ ...rec, points_index: newIdx }));
		for (const rec of reindexed) {
			patch.push(...buildPointsFactPatch(rec.points_index, historyRecordToPointsInput(rec)));
		}

		await appState.setFacts(patch);
		await appState.saveCarryoverHistory({
			capital_loss: existing?.capital_loss ?? null,
			charitable: existing?.charitable ?? [],
			digital_assets_answer: existing?.digital_assets_answer ?? null,
			rental_assets: existing?.rental_assets ?? [],
			mortgage_points: reindexed
		});
		pointsModalOpen = false;
	}

	function hasAnswer(q: Question): boolean {
		const v = q.value;
		if (v === null || v === undefined || v === '' || v === false) return false;
		if (typeof v === 'string' && q.kind === 'money' && moneyToCents(v) === 0n) return false;
		return true;
	}

	const hasForm1098 = $derived(loanAnalysis.statements.length > 0);
	const blockingDiagnostics = $derived(
		appState.diagnostics.filter((d) => d.severity === 'error' || d.severity === 'unsupported')
	);

	function diagsMatching(predicate: (id: string) => boolean): Diagnostic[] {
		return blockingDiagnostics.filter((d) => (d.ids ?? []).some(predicate));
	}

	const AVG_BALANCE_FACT_IDS = new Set([
		'us.scha.mortgage.total_average',
		'us.scha.mortgage.average_method',
		'us.scha.mortgage.average_is_eligible',
		'us.scha.mortgage.first_balance',
		'us.scha.mortgage.last_balance',
		'us.scha.mortgage.newer_acquisition_average',
		'us.scha.mortgage.older_acquisition_average',
		'us.scha.mortgage.grandfathered_average'
	]);

	const mortgageEligibilityIssues = $derived(
		diagsMatching((id) => id === 'us.scha.mortgage' || id === 'us.scha.mortgage.is_eligible')
	);
	const mortgageEligibilityAttention = $derived(mortgageEligibilityIssues.length > 0);

	const avgBalanceIssues = $derived(diagsMatching((id) => AVG_BALANCE_FACT_IDS.has(id)));
	const avgBalanceAttention = $derived(avgBalanceIssues.length > 0);

	const firstBalanceAttention = $derived(
		avgBalanceAttention &&
			avgMode === 'first_last' &&
			(moneyToCents(firstBalanceValue) <= 0n ||
				avgBalanceIssues.some((d) => d.ids?.includes('us.scha.mortgage.first_balance')))
	);
	const lastBalanceAttention = $derived(
		avgBalanceAttention &&
			avgMode === 'first_last' &&
			(moneyToCents(lastBalanceValue) <= 0n ||
				avgBalanceIssues.some((d) => d.ids?.includes('us.scha.mortgage.last_balance')))
	);

	const pointsIssues = $derived(
		diagsMatching(
			(id) =>
				id === 'us.1098.*.box6' ||
				id === 'us.scha.mortgage.points_supported' ||
				id.startsWith('us.scha.mortgage.points.')
		)
	);
	const pointsAttention = $derived(pointsIssues.length > 0);

	function pointsEntryHasAttention(index: number): boolean {
		const exact = `us.scha.mortgage.points.${index}`;
		const prefix = `${exact}.`;
		return pointsIssues.some((d) =>
			(d.ids ?? []).some((id) => id === exact || id.startsWith(prefix))
		);
	}

	const medicalPaidIssues = $derived(diagsMatching((id) => id === 'us.scha.medical.0.paid'));
	const medicalPaidAttention = $derived(medicalPaidIssues.length > 0);

	const medicalEligibleIssues = $derived(
		diagsMatching((id) => id === 'us.scha.medical.0' || id === 'us.scha.medical.0.is_eligible')
	);
	const medicalEligibleAttention = $derived(
		medicalEligibleIssues.length > 0 && !medical0EligibleValue
	);

	const hasMortgageContext = $derived(
		hasForm1098 ||
			mortgageEligible ||
			effectiveAvgCents > 0n ||
			moneyToCents(unreportedInterestValue) > 0n ||
			savedPointsList.length > 0 ||
			questions.some((q) => {
				if (!q.fact.startsWith('us.scha.mortgage.')) return false;
				if (q.fact === 'us.scha.mortgage.is_eligible') return q.value === true;
				return hasAnswer(q);
			})
	);
	const hasRealEstateAnswer = $derived(realEstateQuestion ? hasAnswer(realEstateQuestion) : false);
	const hasPersonalPropertyAnswer = $derived(
		personalPropertyQuestion ? hasAnswer(personalPropertyQuestion) : false
	);

	let paidMortgagePointsOverride = $state<boolean | null>(null);
	const hasPointsContext = $derived(
		savedPointsList.length > 0 || unallocatedBox6Cents > 0n || pointsAttention
	);
	const paidMortgagePoints = $derived<boolean | null>(
		paidMortgagePointsOverride !== null
			? paidMortgagePointsOverride
			: hasPointsContext
				? true
				: null
	);
	const showPointsDetails = $derived(paidMortgagePoints === true || hasPointsContext);

	let paidHomeTaxOverride = $state<boolean | null>(null);
	let paidVehicleTaxOverride = $state<boolean | null>(null);

	const paidHomeTax = $derived<boolean | null>(
		paidHomeTaxOverride !== null ? paidHomeTaxOverride : hasRealEstateAnswer ? true : null
	);
	const paidVehicleTax = $derived<boolean | null>(
		paidVehicleTaxOverride !== null ? paidVehicleTaxOverride : hasPersonalPropertyAnswer ? true : null
	);

	$effect(() => {
		const focus = appState.focusFactId;
		if (focus === 'us.scha.taxes.real_estate') {
			paidHomeTaxOverride = true;
		} else if (focus === 'us.scha.taxes.personal_property') {
			paidVehicleTaxOverride = true;
		} else if (focus === 'us.1098.*.box6' || focus?.startsWith('us.scha.mortgage.points')) {
			paidMortgagePointsOverride = true;
		} else if (focus?.startsWith('us.scha.medical.0')) {
			hasMedicalOverride = true;
		}
	});

	const highlightHomeTax = $derived(
		hasMortgageContext && !hasRealEstateAnswer && paidHomeTaxOverride !== false
	);
	const highlightVehicleTax = $derived(
		!hasPersonalPropertyAnswer && paidVehicleTaxOverride !== false
	);

	const extraMedicalQuestions = $derived(
		questions.filter(
			(q) => q.fact !== 'us.scha.medical.0.paid' && q.fact !== 'us.scha.medical.0.is_eligible'
		)
	);

	let hasMedicalOverride = $state<boolean | null>(null);
	const hasMedical = $derived<boolean | null>(
		hasMedicalOverride !== null
			? hasMedicalOverride
			: moneyToCents(medical0PaidValue) > 0n ||
				  questions.some(hasAnswer) ||
				  medicalPaidAttention ||
				  medicalEligibleAttention
				? true
				: null
	);

	async function handleMedicalPaidChange(val: string) {
		const cents = moneyToCents(val);
		medical0PaidValue = cents > 0n ? val : '';
		if (cents > 0n) {
			await appState.setFact('us.scha.medical.0.paid', val);
		} else {
			await appState.setFact('us.scha.medical.0.paid', null);
		}
	}

	async function handleMedicalEligibleChange(checked: boolean) {
		medical0EligibleValue = checked;
		await appState.setFact('us.scha.medical.0.is_eligible', checked ? true : null);
	}

	function formatRatioPercent(ratioStr: string): string {
		const num = Number.parseFloat(ratioStr);
		if (!Number.isFinite(num) || num <= 0) return '0%';
		return `${Math.min(100, Math.round(num * 1000) / 10)}%`;
	}
</script>

<div class="guided-surface" data-testid={mode === 'itemized_home' ? 'schedule-a-home-guided-topic' : 'schedule-a-medical-guided-topic'}>
	{#if mode === 'itemized_home'}
		<LiveCalcStrip
			ariaLabel="Standard vs Itemized Comparison"
			items={[
				{ label: 'Standard Deduction', value: formatMoney(liveStats.stdDed) },
				{ label: 'Itemized (Schedule A L17)', value: formatMoney(liveStats.itemized) },
				{
					label: 'Applied to Form 1040',
					value: formatMoney(liveStats.applied),
					hint:
						moneyToCents(liveStats.itemized) > moneyToCents(liveStats.stdDed)
							? 'Itemizing wins'
							: 'Standard deduction wins',
					tone: 'primary'
				}
			]}
		/>

		<section class="guided-section" aria-label="Home Mortgage Interest and Points">
			<div class="section-head-row">
				<div>
					<h4 class="section-kicker">1. Home Mortgage Interest &amp; Points (Form 1098 &amp; Schedule A Lines 8a–8c)</h4>
					<p class="section-copy">
						Enter your lender's Form 1098 statements below — Box 1 interest flows automatically into Schedule A Line 8a.
					</p>
				</div>
				<div class="inline-actions">
					<button
						type="button"
						class="btn btn-primary btn-sm"
						onclick={() => appState.openDocumentImport('1098')}
					>
						<Icon name="sparkles" size={14} />
						<span>Import / Add Form 1098</span>
					</button>
				</div>
			</div>

			{#if loanAnalysis.statements.length > 0}
				<div class="compact-list" role="list" aria-label="Entered Form 1098 statements">
					{#each loanAnalysis.statements as stmt (stmt.doc.id)}
						<div class="compact-row" role="listitem">
							<div class="row-main">
								<span class="row-title">
									{stmt.lender}
									{#if stmt.isTransferredIn}
										<span class="row-badge">Transferred {stmt.box11Date}</span>
									{/if}
								</span>
								<span class="row-meta tabular-nums">
									Box 1: <strong>{formatMoney(centsToMoney(stmt.box1Cents))}</strong>
									{#if stmt.box2Cents > 0n}
										· Box 2: {formatMoney(centsToMoney(stmt.box2Cents))}
									{/if}
									{#if stmt.box3Date}
										· Originated {stmt.box3Date}
									{/if}
								</span>
							</div>
							<button
								type="button"
								class="btn btn-secondary btn-sm"
								onclick={() => appState.openDocumentTarget('1098', stmt.index, null)}
							>
								<Icon name="edit" size={13} />
								<span>Edit</span>
							</button>
						</div>
					{/each}
					{#if loanAnalysis.statements.length >= 2}
						<div class="compact-row row-total">
							<span class="row-title">Combined Form 1098 Box 1 interest</span>
							<strong class="tabular-nums">{formatMoney(centsToMoney(loanAnalysis.totalBox1Cents))}</strong>
						</div>
					{/if}
				</div>
			{/if}

			{#if loanAnalysis.isServicingTransfer}
				<div class="transfer-callout" role="note" data-testid="mortgage-transfer-callout">
					<strong>Servicing transfer detected:</strong>
					Your mortgage appears to have moved between servicers during {appState.taxYear}.
					Both <strong>Box 1 interest amounts are summed</strong> ({formatMoney(centsToMoney(loanAnalysis.totalBox1Cents))}),
					but <strong>do NOT add both Box 2 balances together</strong>
					{#if loanAnalysis.doubleCountWouldTriggerCap}
						— adding them ({formatMoney(centsToMoney(loanAnalysis.sumBox2Cents))}) would exceed the {formatMoney(centsToMoney(loanAnalysis.federalCapCents))} limit and wrongly cut your deduction.
					{:else}
						— enter the single-loan average balance below (around {formatMoney(centsToMoney(loanAnalysis.suggestedBalanceCents))}).
					{/if}
				</div>
			{:else if loanAnalysis.statements.length === 1}
				{@const singleStmt = loanAnalysis.statements[0]}
				{#if loanAnalysis.suspectedMissingTransferForm && mortgageTransferredChoice === null}
					<div class="transfer-callout" role="note" data-testid="mortgage-suspected-transfer-callout">
						<p class="transfer-callout-copy">
							{#if loanAnalysis.suspectedTransferReason === 'box11_single'}
								<strong>Suspected missing Form 1098 (servicing transfer):</strong>
								{singleStmt.lender} lists a Box 11 acquisition date ({singleStmt.box11Date}), which
								usually means another servicer held your mortgage earlier in {appState.taxYear}.
								Double-check whether you have a Form 1098 from your previous servicer so you don’t
								miss part of your deductible interest.
							{:else}
								<strong>Suspected mortgage transfer — interest looks low for a full year:</strong>
								Box 1 interest ({formatMoney(centsToMoney(singleStmt.box1Cents))}) is only about
								<strong>{formatBpsPercent(loanAnalysis.impliedAnnualRateBps ?? 0n)}</strong> of your
								Box 2 balance ({formatMoney(centsToMoney(singleStmt.box2Cents))}). If your mortgage
								was transferred to another servicer or refinanced in {appState.taxYear}, double-check
								whether you received a second Form 1098.
							{/if}
						</p>
						<div class="callout-actions">
							<button
								type="button"
								class="btn btn-secondary btn-sm"
								onclick={() => appState.openDocumentImport('1098')}
							>
								<Icon name="plus" size={13} />
								<span>Add 2nd Form 1098</span>
							</button>
						</div>
					</div>
				{/if}

				<div class="transfer-gate">
					<YesNoGate
						id="mortgage-transfer-check"
						question={`Was this mortgage transferred to a new servicer or refinanced in ${appState.taxYear}?`}
						help="Loans are frequently transferred to a new servicer mid-year, producing two Form 1098s (one per servicer). Confirming here prevents missing half your interest."
						value={mortgageTransferredChoice}
						yesLabel="Yes — my loan was transferred or refinanced"
						noLabel="No — I only had one lender/servicer all year"
						{disabled}
						onchange={(val) => (mortgageTransferredChoice = val)}
					/>
					{#if mortgageTransferredChoice === true}
						<div class="transfer-action-note" data-testid="mortgage-transfer-action-note">
							<p class="transfer-callout-copy">
								Add the other servicer’s Form 1098 — we sum <strong>Box 1</strong> interest from both
								forms automatically without double-counting your <strong>Box 2</strong> loan balance.
							</p>
							<div class="callout-actions">
								<button
									type="button"
									class="btn btn-secondary btn-sm"
									onclick={() => appState.openDocumentImport('1098')}
								>
									<Icon name="plus" size={13} />
									<span>Add 2nd Form 1098</span>
								</button>
							</div>
						</div>
					{/if}
				</div>
			{/if}

			<div class="substep" class:has-attention={mortgageEligibilityAttention}>
				<span class="substep-title">1A. Confirm loan eligibility</span>
				<label
					class="verify-row-inline"
					class:t4a-field-attention={mortgageEligibilityAttention}
					id="q-us.scha.mortgage"
					data-focus-facts="us.scha.mortgage us.scha.mortgage.is_eligible"
				>
					<input
						id="input-us.scha.mortgage.is_eligible"
						type="checkbox"
						class="t4a-checkbox is-verified"
						checked={mortgageEligible}
						aria-invalid={mortgageEligibilityAttention ? 'true' : undefined}
						aria-describedby={mortgageEligibilityAttention ? 'mortgage-eligibility-error' : undefined}
						{disabled}
						onchange={(e) => handleMortgageEligibleToggle((e.currentTarget as HTMLInputElement).checked)}
					/>
					<span>
						<strong>Qualified home acquisition debt</strong> — These loans were used to buy, build, or substantially improve my main or second home secured by the property (IRS Pub. 936).
					</span>
				</label>
				{#if mortgageEligibilityAttention}
					<span
						id="mortgage-eligibility-error"
						class="t4a-field-error"
						role="alert"
						data-testid="mortgage-eligibility-error"
					>
						<Icon name="error" size={13} />
						<span>{sanitizeDiagnosticMessage(mortgageEligibilityIssues[0].message, appState.progressDocuments)}</span>
					</span>
				{/if}
			</div>

			<div class="substep" class:has-attention={avgBalanceAttention}>
				<div class="substep-head">
					<span class="substep-title">1B. Average mortgage balance (IRS Pub. 936 Table 1)</span>
					<div class="mode-toggle" role="group" aria-label="Average balance method">
						<button
							type="button"
							class="mode-btn"
							class:is-active={avgMode === 'direct'}
							aria-pressed={avgMode === 'direct'}
							onclick={() => handleModeSwitch('direct')}
						>
							Enter average balance
						</button>
						<button
							type="button"
							class="mode-btn"
							class:is-active={avgMode === 'first_last'}
							aria-pressed={avgMode === 'first_last'}
							onclick={() => handleModeSwitch('first_last')}
						>
							Jan. 1 &amp; Dec. 31 calculator
						</button>
					</div>
				</div>

				<div class="balance-grid-12">
					<label class="field-cell span-6">
						<span class="field-label">Loan origination date period</span>
						<select
							class="select-bound"
							value={selectedVintage}
							{disabled}
							onchange={(e) => handleVintageChange((e.currentTarget as HTMLSelectElement).value as MortgageVintage)}
						>
							<option value="newer">After Dec. 15, 2017 ({isMfs ? '$375,000' : '$750,000'} cap)</option>
							<option value="older">Oct. 14, 1987 – Dec. 15, 2017 ({isMfs ? '$500,000' : '$1,000,000'} cap)</option>
							<option value="grandfathered">On or before Oct. 13, 1987 (Grandfathered)</option>
						</select>
					</label>

					{#if avgMode === 'direct'}
						<div
							class="field-cell span-6"
							class:t4a-field-attention={avgBalanceAttention}
							id="q-us.scha.mortgage.total_average"
							data-focus-facts="us.scha.mortgage.total_average us.scha.mortgage.newer_acquisition_average us.scha.mortgage.older_acquisition_average us.scha.mortgage.grandfathered_average us.scha.mortgage.average_method us.scha.mortgage.average_is_eligible"
						>
							<span class="field-label">Single-loan average balance for {appState.taxYear}</span>
							<div class="inline-balance-row">
								<div class="money-bound">
									<MoneyInput
										id="input-us.scha.mortgage.total_average"
										ariaLabel="Single-loan average mortgage balance"
										placeholder="$0.00"
										value={directAvgValue}
										invalid={avgBalanceAttention}
										ariaDescribedby={avgBalanceAttention ? 'mortgage-avg-balance-error' : ''}
										{disabled}
										onchange={(val) => saveDirectAverage(selectedVintage, val)}
									/>
								</div>
								{#if loanAnalysis.suggestedBalanceCents > 0n && moneyToCents(directAvgValue) !== loanAnalysis.suggestedBalanceCents}
									<button
										type="button"
										class="btn btn-secondary btn-sm"
										{disabled}
										onclick={applySuggestedBalance}
									>
										Use {formatMoney(centsToMoney(loanAnalysis.suggestedBalanceCents))}
									</button>
								{/if}
							</div>
							{#if avgBalanceAttention}
								<span
									id="mortgage-avg-balance-error"
									class="t4a-field-error"
									role="alert"
									data-testid="mortgage-avg-balance-error"
								>
									<Icon name="error" size={13} />
									<span>
										{#if loanAnalysis.suggestedBalanceCents > 0n}
											Enter your average mortgage balance (or click Use {formatMoney(centsToMoney(loanAnalysis.suggestedBalanceCents))}) to check the federal debt limit.
										{:else}
											{sanitizeDiagnosticMessage(avgBalanceIssues[0].message, appState.progressDocuments)}
										{/if}
									</span>
								</span>
							{/if}
							{#if loanAnalysis.suggestedBalanceSource}
								<span class="field-hint">Suggestion uses {loanAnalysis.suggestedBalanceSource}.</span>
							{/if}
						</div>
					{:else}
						<div
							class="field-cell span-3"
							class:t4a-field-attention={firstBalanceAttention}
							data-focus-facts="us.scha.mortgage.total_average us.scha.mortgage.first_balance us.scha.mortgage.average_method us.scha.mortgage.average_is_eligible"
						>
							<span class="field-label">Jan. 1 balance</span>
							<div class="money-bound">
								<MoneyInput
									id="input-us.scha.mortgage.first_balance"
									ariaLabel="Mortgage balance on January 1"
									placeholder="$0.00"
									value={firstBalanceValue}
									invalid={firstBalanceAttention}
									ariaDescribedby={avgBalanceAttention ? 'mortgage-avg-balance-error' : ''}
									{disabled}
									onchange={(val) => {
										firstBalanceValue = val;
										void saveFirstLastBalances(selectedVintage, val, lastBalanceValue);
									}}
								/>
							</div>
						</div>
						<div
							class="field-cell span-3"
							class:t4a-field-attention={lastBalanceAttention}
							data-focus-facts="us.scha.mortgage.last_balance"
						>
							<span class="field-label">Dec. 31 balance</span>
							<div class="money-bound">
								<MoneyInput
									id="input-us.scha.mortgage.last_balance"
									ariaLabel="Mortgage balance on December 31"
									placeholder="$0.00"
									value={lastBalanceValue}
									invalid={lastBalanceAttention}
									ariaDescribedby={avgBalanceAttention ? 'mortgage-avg-balance-error' : ''}
									{disabled}
									onchange={(val) => {
										lastBalanceValue = val;
										void saveFirstLastBalances(selectedVintage, firstBalanceValue, val);
									}}
								/>
							</div>
						</div>
					{/if}
				</div>
				{#if avgBalanceAttention && avgMode === 'first_last'}
					<span
						id="mortgage-avg-balance-error"
						class="t4a-field-error"
						role="alert"
						data-testid="mortgage-avg-balance-error"
					>
						<Icon name="error" size={13} />
						<span>{sanitizeDiagnosticMessage(avgBalanceIssues[0].message, appState.progressDocuments)}</span>
					</span>
				{/if}

				{#if effectiveAvgCents > 0n}
					<div class="mortgage-calc-summary tabular-nums">
						<span>
							Average balance: <strong>{formatMoney(centsToMoney(effectiveAvgCents))}</strong>
						</span>
						<span>
							Federal deductible share:
							<strong>{mortgageEligible ? formatRatioPercent(liveStats.ratio) : 'Confirm 1A'}</strong>
						</span>
						<span>
							Line 8a: <strong>{formatMoney(liveStats.l8a)}</strong>
						</span>
						{#if moneyToCents(liveStats.l8c) > 0n}
							<span>
								Line 8c (points): <strong>{formatMoney(liveStats.l8c)}</strong>
							</span>
						{/if}
					</div>
				{/if}

				{#if showCaCapNote}
					<p class="field-hint" role="note">
						California note: CA conforms to the higher $1,000,000 acquisition debt cap ($500,000 MFS) — review California Return adjustments if your loan exceeds $750,000.
					</p>
				{/if}

				<details class="unreported-details">
					<summary>Mortgage interest not reported on Form 1098 (Line 8b)</summary>
					<div class="unreported-body">
						<div class="field-cell">
							<span class="field-label">Seller-financed / private mortgage interest paid</span>
							<div class="money-bound">
								<MoneyInput
									ariaLabel="Home mortgage interest not reported on Form 1098"
									placeholder="$0.00"
									value={unreportedInterestValue}
									{disabled}
									onchange={handleUnreportedInterestChange}
								/>
							</div>
						</div>
					</div>
				</details>
			</div>

			<div
				class="substep"
				class:has-attention={pointsAttention}
				id="q-us.scha.mortgage.points"
				data-focus-facts="us.1098.*.box6 us.scha.mortgage.points us.scha.mortgage.points.*"
				data-testid="scha-mortgage-points-section"
			>
				<span class="substep-title">1C. Mortgage &amp; Refinance Points (Pub. 936 pp. 8–9)</span>
				<YesNoGate
					id="scha-mortgage-points"
					question="Did you pay discount points when buying or refinancing your home (or have remaining points from an earlier refinance)?"
					help="Discount points are upfront prepaid interest paid at closing to lower your mortgage rate (sometimes shown in Form 1098 Box 6 or on your Closing Disclosure). Saved entries roll forward automatically in your .t4a file next year."
					value={paidMortgagePoints}
					yesLabel="Yes — I paid mortgage or refinance points"
					noLabel="No mortgage points"
					invalid={pointsAttention}
					{disabled}
					onchange={(val) => (paidMortgagePointsOverride = val)}
				/>

				{#if showPointsDetails}
					{#if pointsAttention}
						<span
							class="t4a-field-error"
							role="alert"
							data-testid="mortgage-points-error"
						>
							<Icon name="error" size={13} />
							<span>{sanitizeDiagnosticMessage(pointsIssues[0].message, appState.progressDocuments)}</span>
						</span>
					{/if}

					{#if unallocatedBox6Cents > 0n}
						<div class="transfer-callout" class:is-attention={pointsAttention} role="note">
							Form 1098 Box 6 shows <strong>{formatMoney(centsToMoney(unallocatedBox6Cents))}</strong> in points not yet allocated.
							<button
								type="button"
								class="link-inline"
								aria-haspopup="dialog"
								onclick={() =>
									openAddPointsModal({
										loanType: 'purchase',
										isReported: true,
										pointsPaid: centsToMoney(unallocatedBox6Cents),
										eligibleImmediateShare: centsToMoney(unallocatedBox6Cents),
										label: 'Form 1098 Box 6 points'
									})}
							>
								Allocate Box 6 points →
							</button>
						</div>
					{/if}

					{#if savedPointsList.length > 0}
						<div class="compact-list" role="list" aria-label="Saved mortgage and refinance points" data-testid="mortgage-points-list">
							{#each savedPointsList as entry (entry.points_index)}
								{@const preview = computePointsDeduction(historyRecordToPointsInput(entry))}
								<div
									class="compact-row"
									class:has-attention={pointsEntryHasAttention(entry.points_index)}
									role="listitem"
								>
									<div class="row-main">
										<span class="row-title">
											{entry.label || (entry.loan_type === 'purchase' ? 'Home Purchase Points' : 'Mortgage Refinance Points')}
											<span class="row-badge">Line {preview.targetLine}</span>
										</span>
										<span class="row-meta tabular-nums">
											Paid: {formatMoney(entry.points_paid)}
											{#if entry.has_ended}
												· Paid off in {appState.taxYear}
											{:else}
												· {entry.term_months} mo term · {entry.payments_this_year} payments
											{/if}
											· {appState.taxYear} deduction: <strong>{formatMoney(centsToMoney(preview.deductibleThisYearCents))}</strong>
										</span>
									</div>
									<div class="inline-actions">
										<button
											type="button"
											class="btn btn-secondary btn-sm"
											aria-haspopup="dialog"
											{disabled}
											onclick={() => openEditPointsModal(entry)}
										>
											<Icon name="edit" size={13} />
											<span>Edit</span>
										</button>
										<button
											type="button"
											class="btn btn-danger-ghost btn-sm"
											aria-label={`Remove ${entry.label || 'points entry'}`}
											{disabled}
											onclick={() => handleRemovePoints(entry.points_index)}
										>
											<Icon name="trash" size={13} />
										</button>
									</div>
								</div>
							{/each}
						</div>
					{/if}

					<div class="inline-actions">
						<button
							type="button"
							class="btn btn-secondary btn-sm"
							aria-haspopup="dialog"
							{disabled}
							onclick={() => openAddPointsModal()}
						>
							<Icon name="plus" size={14} />
							<span>Add mortgage or refinance points</span>
						</button>
					</div>
				{/if}
			</div>
		</section>

		{#if realEstateQuestion}
			<section class="guided-section" data-testid="scha-home-property-tax-section">
				<h4 class="section-kicker">2. Home Real Estate (Property) Taxes (Schedule A Line 5b)</h4>
				<div class="tax-highlight-block" class:is-home-recommended={highlightHomeTax}>
					{#if highlightHomeTax}
						<p class="highlight-callout is-warning" data-testid="home-property-tax-highlight" role="note">
							<Icon name="home" size={14} />
							<span>
								{#if hasForm1098}
									<strong>Recommended because you entered Form 1098 mortgage info</strong> — most homeowners also pay annual state or county real estate (property) taxes.
								{:else}
									<strong>Recommended because you entered home mortgage info</strong> — most homeowners also pay annual state or county real estate (property) taxes.
								{/if}
							</span>
						</p>
					{/if}
					<YesNoGate
						id="scha-home-property-tax"
						question={`Did you pay property taxes on your home in ${appState.taxYear}?`}
						help="Enter annual state, county, or city real estate (property) taxes paid on your primary or secondary home (Schedule A Line 5b). Often shown on Form 1098 Box 10, your mortgage escrow statement, or your county tax bill."
						value={paidHomeTax}
						yesLabel="Yes — I paid home property taxes"
						noLabel="No home property taxes"
						{disabled}
						onchange={(val) => (paidHomeTaxOverride = val)}
					/>
					<GuidedExample title="Where to find your home real estate (property) taxes">
						<p>
							Check <strong>Form 1098 Box 10</strong>, your lender’s annual escrow statement, or your county
							property tax bills. Only deduct taxes actually <strong>paid to the taxing authority</strong> during
							{appState.taxYear} (not amounts still sitting in an escrow account).
						</p>
					</GuidedExample>
					{#if paidHomeTax === true}
						<div class="guided-questions-12">
							<QuestionRenderer question={realEstateQuestion} />
						</div>
					{/if}
				</div>
			</section>
		{/if}

		{#if personalPropertyQuestion}
			<section class="guided-section" data-testid="scha-vehicle-tax-section">
				<h4 class="section-kicker">3. Car Registration &amp; Personal Property Taxes (Schedule A Line 5c)</h4>
				<div class="tax-highlight-block" class:is-common-deduction={highlightVehicleTax}>
					{#if highlightVehicleTax}
						<p class="highlight-callout is-info" data-testid="vehicle-tax-highlight" role="note">
							<Icon name="info" size={14} />
							<span>
								<strong>Common for U.S. drivers</strong> — many states charge an annual value-based vehicle license fee (VLF) or personal property tax on your DMV registration renewal.
							</span>
						</p>
					{/if}
					<YesNoGate
						id="scha-vehicle-tax"
						question={`Did you have a car or pay a vehicle license fee / personal property tax in ${appState.taxYear}?`}
						help="Many states (including CA, CO, VA, MN, NV, AZ, and others) include a deductible value-based vehicle license fee (VLF) or personal property tax on annual DMV renewals. Only the value-based portion qualifies (Schedule A Line 5c) — not flat registration, title, or smog fees."
						value={paidVehicleTax}
						yesLabel="Yes — I paid a vehicle license fee / personal property tax"
						noLabel="No value-based vehicle tax"
						{disabled}
						onchange={(val) => (paidVehicleTaxOverride = val)}
					/>
					<GuidedExample title="Example: Finding the deductible Vehicle License Fee (VLF) on a DMV bill">
						<p>
							Suppose your California DMV renewal notice totals <strong>$480</strong>, broken down into
							Registration Fee ($69), CHP Fee ($32), Weight/TIF Fee ($164), and <strong>Vehicle License Fee (VLF) ($215)</strong>.
							Only the <strong>$215</strong> value-based VLF line is deductible as a personal property tax — flat
							registration, title, and smog fees do not qualify.
						</p>
					</GuidedExample>
					{#if paidVehicleTax === true}
						<div class="guided-questions-12">
							<QuestionRenderer question={personalPropertyQuestion} />
						</div>
					{/if}
				</div>
			</section>
		{/if}

		{#if otherTaxQuestions.length > 0 || prePulledSaltCents > 0n}
			<section class="guided-section">
				<h4 class="section-kicker">4. Other State, Local &amp; Foreign Taxes (SALT — Schedule A Lines 5a &amp; 6)</h4>
				{#if prePulledSaltCents > 0n}
					<p class="section-copy salt-prepulled-note" role="note">
						<strong>Already pulled from your W-2/1099s: {formatMoney(centsToMoney(prePulledSaltCents))}</strong> — enter only additional state/local tax payments made directly.
					</p>
				{/if}
				<GuidedExample title="What to enter for SALT (and avoiding double-counting W-2 state taxes)">
					<p>
						<strong>State income tax (Line 5a):</strong> W-2 Box 17 state withholding and mandatory CA SDI
						are already pulled from your Tax Documents automatically — enter only <em>additional</em> state
						estimated payments or balances you paid directly during {appState.taxYear}.
					</p>
					<p>
						<strong>Sales tax alternative:</strong> Enter general sales tax only if you elect to deduct sales
						tax instead of state and local income tax.
					</p>
				</GuidedExample>

				{#if otherTaxQuestions.length > 0}
					<div class="guided-questions-12">
						{#each otherTaxQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				{/if}
			</section>
		{/if}

		{#if otherHomeQuestions.length > 0}
			<section class="guided-section">
				<h4 class="section-kicker">Additional Home &amp; Tax Details</h4>
				<div class="guided-questions-12">
					{#each otherHomeQuestions as question (question.fact)}
						<QuestionRenderer {question} />
					{/each}
				</div>
			</section>
		{/if}
	{:else}
		<!-- itemized_medical -->
		<LiveCalcStrip
			ariaLabel="Medical Expense 7.5% AGI Threshold"
			items={[
				{ label: 'Federal AGI', value: formatMoney(liveStats.agi) },
				{
					label: '7.5% AGI Floor (Sch. A L3)',
					value: formatMoney(centsToMoney(medicalFloorCents)),
					hint: 'Only expenses above this amount count'
				},
				{
					label: 'Deductible Medical (Sch. A L4)',
					value: formatMoney(liveStats.medDeductible),
					tone: moneyToCents(liveStats.medDeductible) > 0n ? 'positive' : 'primary'
				}
			]}
		/>

		<section class="guided-section">
			<YesNoGate
				id="scha-medical"
				question={`Did your out-of-pocket medical & dental expenses exceed ${formatMoney(centsToMoney(medicalFloorCents))} (7.5% of your AGI) in ${appState.taxYear}?`}
				help="IRS Schedule A Line 4 only deducts the portion of unreimbursed medical expenses above 7.5% of your Adjusted Gross Income — and only if you itemize deductions (irs.i1040sca.2025 pp. 1–2)."
				value={hasMedical}
				yesLabel="Yes — enter my medical & dental expenses"
				noLabel="No — below 7.5% of AGI (skip)"
				{disabled}
				onchange={(val) => (hasMedicalOverride = val)}
			/>

			<GuidedExample title="What counts as qualified medical expenses (and what doesn't)">
				<p>
					<strong>Counts:</strong> Unreimbursed doctor/hospital bills, deductibles, prescriptions, dental,
					eyeglasses/contacts, and health insurance premiums paid with <em>after-tax</em> dollars.
				</p>
				<p>
					<strong>Does NOT count:</strong> Pre-tax payroll health premiums, expenses reimbursed by insurance,
					or bills paid using an HSA or FSA card.
				</p>
			</GuidedExample>

			{#if hasMedical === true}
				<div class="medical-entry-grid">
					<div
						class="field-cell span-5"
						class:t4a-field-attention={medicalPaidAttention}
						data-focus-facts="us.scha.medical.0.paid"
					>
						<span class="field-label">Total unreimbursed medical &amp; dental expenses paid</span>
						<div class="money-bound">
							<MoneyInput
								id="input-us.scha.medical.0.paid"
								ariaLabel="Total unreimbursed medical and dental expenses paid"
								placeholder="$0.00"
								value={medical0PaidValue}
								invalid={medicalPaidAttention}
								ariaDescribedby={medicalPaidAttention ? 'medical-paid-error' : ''}
								{disabled}
								onchange={handleMedicalPaidChange}
							/>
						</div>
						{#if medicalPaidAttention}
							<span id="medical-paid-error" class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(medicalPaidIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
						<span class="field-hint">
							Enter your full annual total — we automatically subtract the 7.5% AGI floor ({formatMoney(centsToMoney(medicalFloorCents))}).
						</span>
					</div>

					<div class="span-7 medical-verify-col">
						<label
							class="verify-row"
							class:t4a-field-attention={medicalEligibleAttention}
							id="q-us.scha.medical.0"
							data-focus-facts="us.scha.medical.0 us.scha.medical.0.is_eligible"
						>
							<input
								id="input-us.scha.medical.0.is_eligible"
								type="checkbox"
								class="t4a-checkbox is-verified"
								checked={medical0EligibleValue}
								aria-invalid={medicalEligibleAttention ? 'true' : undefined}
								aria-describedby={medicalEligibleAttention ? 'medical-eligible-error' : undefined}
								{disabled}
								onchange={(e) =>
									handleMedicalEligibleChange((e.currentTarget as HTMLInputElement).checked)}
							/>
							<span>
								<strong>Qualified &amp; unreimbursed</strong> — Paid out-of-pocket with after-tax dollars
								(not reimbursed by insurance and not paid with HSA/FSA funds), and I keep receipts.
							</span>
						</label>
						{#if medicalEligibleAttention}
							<span id="medical-eligible-error" class="t4a-field-error" role="alert">
								<Icon name="error" size={13} />
								<span>{sanitizeDiagnosticMessage(medicalEligibleIssues[0].message, appState.progressDocuments)}</span>
							</span>
						{/if}
					</div>
				</div>

				{#if extraMedicalQuestions.length > 0}
					<div class="guided-questions-12">
						{#each extraMedicalQuestions as question (question.fact)}
							<QuestionRenderer {question} />
						{/each}
					</div>
				{/if}
			{/if}
		</section>
	{/if}
</div>

{#if pointsModalOpen}
	<MortgagePointsModal
		mode={pointsModalMode}
		taxYear={appState.taxYear}
		initial={pointsModalInitial}
		busy={pointsModalBusy}
		error={pointsModalError}
		onsave={handleSavePoints}
		onremove={pointsModalMode === 'edit' ? () => handleRemovePoints(pointsModalIndex) : undefined}
		onclose={() => {
			if (!pointsModalBusy) pointsModalOpen = false;
		}}
	/>
{/if}

<style>
	.guided-surface {
		display: flex;
		flex-direction: column;
		gap: var(--space-3);
		background: var(--bg-surface);
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-md);
		padding: var(--space-3-5);
	}

	.guided-section {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
		padding-top: var(--space-3);
		border-top: 1px solid var(--border-subtle);
	}

	.guided-section:first-child {
		padding-top: 0;
		border-top: none;
	}

	.section-head-row {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2-5);
	}

	.section-kicker {
		margin: 0;
		font-size: var(--text-xs);
		font-weight: 700;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: var(--text-muted);
	}

	.section-copy {
		margin: var(--space-1) 0 0 0;
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
	}

	.inline-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.compact-list {
		display: flex;
		flex-direction: column;
		border-top: 1px solid var(--border-subtle);
	}

	.compact-row {
		display: flex;
		align-items: center;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
		padding: var(--space-2) 0;
		border-bottom: 1px solid var(--border-subtle);
	}

	.compact-row.has-attention {
		border-left: 3px solid var(--error);
		padding-left: var(--space-2);
		background: var(--error-bg);
	}

	.compact-row.row-total {
		font-size: var(--text-xs);
		color: var(--text-primary);
		background: transparent;
	}

	.row-main {
		display: flex;
		flex-direction: column;
		gap: 2px;
		min-width: 0;
	}

	.row-title {
		display: inline-flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-1-5);
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.row-badge {
		padding: 1px 6px;
		border-radius: var(--radius-sm);
		background: var(--bg-surface-sunken);
		color: var(--text-secondary);
		font-size: 11px;
		font-weight: 500;
	}

	.row-meta {
		font-size: 11.5px;
		color: var(--text-muted);
	}

	.transfer-callout {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding: var(--space-2) var(--space-3);
		border-left: 3px solid var(--primary);
		border-radius: var(--radius-sm);
		background: var(--info-bg);
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-primary);
	}

	.transfer-callout-copy {
		margin: 0;
		font-size: var(--text-xs);
		line-height: 1.45;
		color: var(--text-primary);
	}

	.callout-actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.transfer-gate {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2);
		border-top: 1px solid var(--border-subtle);
	}

	.transfer-action-note {
		display: flex;
		flex-direction: column;
		gap: var(--space-1-5);
		padding-left: var(--space-3);
		border-left: 2px solid var(--primary);
	}

	.transfer-callout.is-attention {
		border-left-color: var(--error);
		background: var(--error-bg);
	}

	.link-inline {
		margin-left: var(--space-1);
		padding: 0;
		border: none;
		background: transparent;
		color: var(--primary);
		font-size: var(--text-xs);
		font-weight: 600;
		cursor: pointer;
	}

	.link-inline:hover {
		text-decoration: underline;
	}

	.substep {
		display: flex;
		flex-direction: column;
		gap: var(--space-2);
		padding-top: var(--space-2-5);
		border-top: 1px solid var(--border-subtle);
	}

	.substep.has-attention {
		border-left: 3px solid var(--error);
		padding-left: var(--space-3);
	}

	.substep.has-attention .substep-title {
		color: var(--error);
	}

	.substep-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		flex-wrap: wrap;
		gap: var(--space-2);
	}

	.substep-title {
		font-size: var(--text-xs);
		font-weight: 600;
		color: var(--text-primary);
	}

	.verify-row-inline {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		cursor: pointer;
	}

	.mode-toggle {
		display: inline-flex;
		align-items: center;
		gap: var(--space-1);
	}

	.mode-btn {
		padding: 0.25rem 0.6rem;
		border: 1px solid var(--border-subtle);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-secondary);
		font-size: 11.5px;
		font-weight: 500;
		cursor: pointer;
	}

	.mode-btn.is-active {
		border-color: var(--primary);
		background: var(--info-bg);
		color: var(--primary);
		font-weight: 600;
	}

	.balance-grid-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.select-bound {
		height: 2.15rem;
		max-width: 24rem;
		padding: 0 var(--space-2);
		border: 1px solid var(--border-default);
		border-radius: var(--radius-sm);
		background: var(--bg-surface);
		color: var(--text-primary);
		font-size: var(--text-xs);
	}

	.inline-balance-row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--space-2);
	}

	.mortgage-calc-summary {
		display: flex;
		flex-wrap: wrap;
		gap: var(--space-3);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		padding-top: var(--space-1);
	}

	.unreported-details {
		font-size: var(--text-xs);
		color: var(--text-secondary);
	}

	.unreported-details summary {
		cursor: pointer;
		font-weight: 500;
		color: var(--primary);
	}

	.unreported-body {
		padding-top: var(--space-2);
	}

	.tax-highlight-block {
		display: flex;
		flex-direction: column;
		gap: var(--space-2-5);
	}

	.tax-highlight-block.is-home-recommended {
		background: var(--warning-bg);
		border-left: 3px solid var(--warning);
		padding: var(--space-3);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
	}

	.tax-highlight-block.is-common-deduction {
		background: var(--info-bg);
		border-left: 3px solid var(--primary);
		padding: var(--space-3);
		border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
	}

	.highlight-callout {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		margin: 0;
		font-size: var(--text-xs);
		line-height: 1.45;
	}

	.highlight-callout.is-warning {
		color: var(--warning);
	}

	.highlight-callout.is-info {
		color: var(--info);
	}

	.highlight-callout strong {
		font-weight: 600;
	}
	.guided-questions-12 {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-2-5) var(--space-3);
		align-items: start;
	}

	.medical-entry-grid {
		display: grid;
		grid-template-columns: repeat(12, minmax(0, 1fr));
		gap: var(--space-3);
		align-items: start;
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
		font-size: var(--text-2xs);
		color: var(--text-muted);
		line-height: 1.35;
	}

	.money-bound {
		max-width: 190px;
	}

	.medical-verify-col {
		display: flex;
		flex-direction: column;
		gap: var(--space-1);
		min-width: 0;
	}

	.verify-row {
		display: flex;
		align-items: flex-start;
		gap: var(--space-2);
		font-size: var(--text-xs);
		color: var(--text-secondary);
		line-height: 1.45;
		padding-top: var(--space-4);
		cursor: pointer;
	}

	@media (max-width: 720px) {
		.guided-questions-12,
		.medical-entry-grid,
		.balance-grid-12 {
			grid-template-columns: 1fr;
		}

		.span-3,
		.span-5,
		.span-6,
		.span-7 {
			grid-column: span 1;
		}

		.select-bound {
			max-width: 100%;
		}

		.verify-row {
			padding-top: 0;
		}
	}
</style>
