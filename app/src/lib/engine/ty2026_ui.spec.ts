import { describe, expect, it } from 'vitest';
import {
	FORM_TAB_LABELS,
	effectiveStateTopic,
	resolveFactTarget,
	topicsForStage
} from './guided';
import { MockEngine } from './mock';
import { TaxAppState } from './state.svelte';

describe('TY2026 forms, routing, and jurisdiction metadata', () => {
	it('MockEngine lists TY2026 CA and NY jurisdictions with nonresident & Y-203 metadata', async () => {
		const engine = new MockEngine();
		const jurisdictions = await engine.listJurisdictions({ tax_year: 2026 });
		expect(jurisdictions).toHaveLength(2);
		expect(jurisdictions.every((j) => j.tax_year === 2026)).toBe(true);

		const ny = jurisdictions.find((j) => j.code === 'ny');
		const ca = jurisdictions.find((j) => j.code === 'ca');
		expect(ny).toBeDefined();
		expect(ca).toBeDefined();
		expect(ny?.supported_residencies).toContain('nonresident');
		expect(ca?.supported_residencies).toContain('part_year_resident');
		expect(ny?.forms.some((f) => f.id === 'ny.y203')).toBe(true);
		expect(ca?.forms.some((f) => f.id === 'ca.f540nr')).toBe(true);
	});

	it('TaxAppState.jumpToFix routes TY2026 form lines to Forms View and TY2026 inputs to Guided Interview', () => {
		const state = new TaxAppState();
		const formCases: [string, string][] = [
			['us.sch1.l8d', 'us.f1040'],
			['us.f1040.l16', 'us.f1040'],
			['ny.y203.l6', 'ny.y203'],
			['ny.it203.l52f', 'ny.it203'],
			['ny.it360_1.l55', 'ny.it360_1'],
			['ca.f540nr.l32', 'ca.f540nr'],
			['ca.schcanr.l5', 'ca.schcanr']
		];

		for (const [id, expectedForm] of formCases) {
			state.jumpToFix({ severity: 'info', message: `Inspect ${id}`, ids: [id] });
			expect(state.activeScreen).toBe('forms');
			expect(state.activeForm).toBe(expectedForm);
			expect(state.explainLineId).toBe(id);
		}

		// TY2026 interview inputs route cleanly without falling over
		state.isMock = false;
		state.jumpToFix({ severity: 'error', message: 'Check Y-203 wages', ids: ['ny.y203.wages'] });
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('new_york');

		state.jumpToFix({ severity: 'error', message: 'Check FTB 3506', ids: ['ca.ftb3506.qualified_expenses'] });
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('california');
	});

	it('generalizes Wave A-D state topic visibility, form labels, resolveFactTarget, and jumpToFix', () => {
		expect(effectiveStateTopic({ fact: 'il.residency', topic: undefined })).toBe('state_core');
		expect(effectiveStateTopic({ fact: 'il.schnr.il_wages', topic: 'state_core' })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'il.other_state_credit_claimed', topic: 'state_core' })).toBe(
			'state_core'
		);
		expect(effectiveStateTopic({ fact: 'ky.f740np.ky_wages', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'ut.tc40s.other_state', topic: undefined })).toBe(
			'state_credits'
		);
		expect(effectiveStateTopic({ fact: 'pa40.estimated_payments', topic: undefined })).toBe(
			'state_core'
		);
		expect(effectiveStateTopic({ fact: 'al.ostc.qualifying_income', topic: 'state_credits' })).toBe(
			'state_credits'
		);

		const buckets = topicsForStage(
			'state',
			[
				{
					fact: 'ky.f740np.ky_wages',
					kind: 'money',
					label: 'Kentucky-sourced wages',
					value: '40000',
					required: false
				},
				{
					fact: 'ky.ostc.other_state',
					kind: 'text',
					label: 'Other state code',
					value: null,
					required: false
				}
			],
			[]
		);
		const nrBucket = buckets.find((b) => b.meta.id === 'state_nonresident');
		const crBucket = buckets.find((b) => b.meta.id === 'state_credits');
		expect(nrBucket?.totalCount).toBe(1);
		expect(nrBucket?.doneCount).toBe(1);
		expect(nrBucket?.hasActivity).toBe(true);
		expect(crBucket?.totalCount).toBe(1);
		expect(crBucket?.hasActivity).toBe(false);

		const state = new TaxAppState();
		state.isMock = false;
		const waveFormCases: [string, string][] = [
			['il.schcr.l8', 'il.schcr'],
			['pa40.l12', 'pa40'],
			['pa.pa40.l12', 'pa40'],
			['pa.schgl.l6', 'pa.schgl'],
			['ga.sch3.l14', 'ga.f500.sch3'],
			['nc.schpn.l1', 'nc.d400schpn'],
			['al.schoc.part_a.a6', 'al.schoc'],
			['ct.sch2.allowable_credit', 'ct.sch2'],
			['ky.f740np.l12', 'ky.f740np'],
			['ky.ostc.ws.l10', 'ky.sch_itc'],
			['la.r10606.col3', 'la.r10606'],
			['ok.f511nr.l18', 'ok.f511nr'],
			['ut.tc40s.l7', 'ut.tc40s']
		];
		for (const [id, expectedForm] of waveFormCases) {
			state.jumpToFix({ severity: 'info', message: `Inspect ${id}`, ids: [id] });
			expect(state.activeScreen).toBe('forms');
			expect(state.activeForm).toBe(expectedForm);
			expect(state.explainLineId).toBe(id);
		}

		expect(resolveFactTarget('il.ostc.qualifying_income', false)).toEqual({
			section: 'il',
			stage: 'state',
			topic: 'state_credits'
		});
		state.jumpToFix({
			severity: 'error',
			message: 'Check KY wages',
			ids: ['ky.f740np.ky_wages']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('ky');
		expect(state.activeGuidedStage).toBe('state');
		expect(state.activeTopic).toBe('state_nonresident');

		state.jumpToFix({
			severity: 'error',
			message: 'Check AL residency',
			ids: ['al.residency']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('al');
		expect(state.activeTopic).toBeNull();

		for (const fid of [
			'il.schnr',
			'il.schcr',
			'pa.schgl',
			'co.dr0104pn',
			'mn.m1cr',
			'al.f40nr',
			'ct.nrpy',
			'ct.sch2',
			'ky.f740np',
			'ky.f740npr',
			'la.it540b',
			'la.r10606',
			'ok.f511nr',
			'ok.f511tx',
			'ut.tc40b',
			'ut.tc40s',
			'ia.ia126',
			'ia.ia130',
			'ks.schs',
			'ks.ostc',
			'ms.f80205',
			'ms.f80160',
			'ne.sch2',
			'ne.sch3',
			'wv.sch_a',
			'wv.sch_e',
			'de.pitnon',
			'de.sch1',
			'hi.n15',
			'hi.schcr',
			'pr.sch_a',
			'pr.sch_c',
			'ri.ri1040nr',
			'ri.ri1040nr_sch2',
			'ri.ri1040nr_sch3',
			'vt.in113',
			'vt.in117'
		]) {
			expect(FORM_TAB_LABELS[fid]).toBeTruthy();
		}
	});

	it('routes Wave E-F form lines, aliases, OSTC inputs, and topics cleanly', () => {
		expect(effectiveStateTopic({ fact: 'ia.ia126.ia_wages', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'ks.ostc.qualifying_income', topic: undefined })).toBe(
			'state_credits'
		);
		expect(effectiveStateTopic({ fact: 'ms.f80205.ms_wages', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'wv.sch_e.tax_paid', topic: undefined })).toBe(
			'state_credits'
		);
		expect(effectiveStateTopic({ fact: 'de.pitnon.de_wages', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'hi.n15.hi_capital_gain', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'pr.is_us_citizen', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'ri.ri1040nr.ri_wages', topic: undefined })).toBe(
			'state_nonresident'
		);
		expect(effectiveStateTopic({ fact: 'vt.in117.tax_paid', topic: undefined })).toBe(
			'state_credits'
		);

		const state = new TaxAppState();
		state.isMock = false;
		const waveEFCases: [string, string][] = [
			['ia.ia126.l34', 'ia.ia126'],
			['ia.ia130.l27', 'ia.ia130'],
			['ks.schs.b23', 'ks.schs'],
			['ks.ostc.max_credit', 'ks.ostc'],
			['ms.f80205.l20', 'ms.f80205'],
			['ms.f80160.l12', 'ms.f80160'],
			['ne.sch3.l9', 'ne.sch3'],
			['wv.sch_a.l26', 'wv.sch_a'],
			['wv.sch_e.l10', 'wv.sch_e'],
			['de.pitres.l28.ws.l3', 'de.sch1'],
			['de.pitnon.l45.ws.l10', 'de.sch1'],
			['hi.ostc.ws.l16', 'hi.schcr'],
			['pr.sch_c.p4.l6c', 'pr.sch_c'],
			['ri.ri1040nr.sch2.l15', 'ri.ri1040nr_sch2'],
			['ri.ri1040nr.sch3.l28', 'ri.ri1040nr_sch3'],
			['vt.in113.l35', 'vt.in113'],
			['vt.in112.ii.l17', 'vt.in112']
		];
		for (const [id, expectedForm] of waveEFCases) {
			state.jumpToFix({ severity: 'info', message: `Inspect ${id}`, ids: [id] });
			expect(state.activeScreen).toBe('forms');
			expect(state.activeForm).toBe(expectedForm);
			expect(state.explainLineId).toBe(id);
		}

		expect(resolveFactTarget('ks.ostc.qualifying_income', false)).toEqual({
			section: 'ks',
			stage: 'state',
			topic: 'state_credits'
		});
		state.jumpToFix({
			severity: 'error',
			message: 'Check KS OSTC qualifying income',
			ids: ['ks.ostc.qualifying_income']
		});
		expect(state.activeScreen).toBe('interview');
		expect(state.activeInterviewSection).toBe('ks');
		expect(state.activeTopic).toBe('state_credits');
	});
});
