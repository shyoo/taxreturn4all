//! Form 2210 Schedule AI — Annualized Income Installment Method (`irs.dft.f2210.2026`, p. 3;
//! `irs.p505.2026`, Worksheets 2-2 through 2-11; `irs.i2210.2025`, pp. 8-10).
//!
//! Covers Part I (`l1..l27`) and Part II (`l28..l36`) across cumulative periods
//! `(a)` Jan–Mar (`4`), `(b)` Jan–May (`2.4`), `(c)` Jan–Aug (`1.5`), `(d)` Jan–Dec (`1`),
//! including prorated TY2026 Social Security caps (`$46,125 / $76,875 / $123,000 / $184,500`),
//! QBI (`§ 199A`), Schedule 1-A (`Line 9b`), QDCGT / Schedule D Tax Worksheet (`Line 14`),
//! AMT / NIIT / Additional Medicare (`Line 16`), and explicit `Unsupported` gates for
//! `§ 170(p)` non-itemizer charity and `§ 68` under Schedule AI pending final `i2210 (2026)`.

use super::{money, node, status, unsupported};
use crate::tax_computation::{qdcgt_worksheet, regular_tax, schedule_d_tax_worksheet};
use crate::{CapitalParams, Params, Phase2Params, Phase4Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::penalties_and_intake::{
    SchAiAmtBaseInput, SchAiAmtPrefInput, SchAiCreditsInput, SchAiItemizedInput, SchAiPart2Input,
    SchAiQbiInput, SchAiSch1aInput, compute_schai_addl_medicare, compute_schai_amt_base,
    compute_schai_amt_pref_tmt, compute_schai_annual_sch1a, compute_schai_credits_l18,
    compute_schai_installment_step, compute_schai_niit, compute_schai_part2_period,
    compute_schai_period_itemized, compute_schai_qbi_l9a, compute_schai_taxable_ss_annualized,
    schai_annualize_cents, schai_deannualize_cents, schai_period_se_deduction_cents,
};
use t4a_tax_kernel::ss_benefits::SsBenefitsParams;

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE: &str = "irs.dft.f2210.2026, p. 3; irs.p505.2026, pp. 27, 30, 33-43; irs.i2210.2025, pp. 8-10; irs.rp-25-32.2025 § 4.01";
const COLS: [&str; 4] = ["a", "b", "c", "d"];
const PERSONS: [&str; 2] = ["taxpayer", "spouse"];

pub fn is_box_c_active(c: &EvalContext) -> bool {
    c.get_bool("us.f2210.boxC")
        || c.get_bool("us.f2210.uneven_income")
        || c.get_bool("us.f2210.annualized_income")
}

fn period_person_money(c: &EvalContext, person: &str, col: &str, field: &str) -> Money {
    let specific = c.get(&format!("us.f2210.sch_ai.{person}.period.{col}.{field}"));
    if !specific.is_absent() {
        return specific.as_money().unwrap_or_default();
    }
    if person == "taxpayer" {
        return c.get_money(&format!("us.f2210.sch_ai.period.{col}.{field}"));
    }
    Money::ZERO
}

fn period_money(c: &EvalContext, col: &str, field: &str) -> Money {
    c.get_money(&format!("us.f2210.sch_ai.period.{col}.{field}"))
}

fn taxable_ss_annualized(
    c: &EvalContext,
    annual_other_income: Money,
    annual_gross_ss: Money,
) -> Money {
    let p = Params::load();
    let fs = status(c);
    let mfs_together = fs == FilingStatus::Mfs
        && !(c.get_bool("us.spouse.lived_apart_all_year")
            || c.get_bool("us.married.lived_apart_all_year"));
    let (base, adj_base) = if mfs_together {
        (
            p.social_security.base_mfs_lived_together,
            p.social_security.adjusted_base_mfs_lived_together,
        )
    } else if fs == FilingStatus::Mfj {
        (
            p.social_security.base_mfj,
            p.social_security.adjusted_base_mfj,
        )
    } else {
        (
            p.social_security.base_single,
            p.social_security.adjusted_base_single,
        )
    };
    Money::from_cents(compute_schai_taxable_ss_annualized(
        annual_gross_ss.cents(),
        annual_other_income.cents(),
        c.get_money("us.documents.tax_exempt_interest").cents(),
        SsBenefitsParams {
            base_cents: base.cents(),
            adjusted_base_cents: adj_base.cents(),
            tier1_rate: to_exact(p.social_security.tier1_rate),
            tier2_rate: to_exact(p.social_security.tier2_rate),
            max_taxable_rate: to_exact(p.social_security.max_taxable_rate),
            mfs_lived_together: mfs_together,
        },
    ))
}

#[derive(Debug, Clone, Copy)]
struct Part2Period {
    l28: Money,
    l29: Money,
    l30: Money,
    l31: Money,
    l32: Rate,
    l33: Money,
    l34: Rate,
    l35: Money,
    l36: Money,
}

impl Default for Part2Period {
    fn default() -> Self {
        Self {
            l28: Money::ZERO,
            l29: Money::ZERO,
            l30: Money::ZERO,
            l31: Money::ZERO,
            l32: Rate::ZERO,
            l33: Money::ZERO,
            l34: Rate::ZERO,
            l35: Money::ZERO,
            l36: Money::ZERO,
        }
    }
}

fn eval_part2_person(c: &EvalContext, person: &str, idx: usize, emit_diags: bool) -> Part2Period {
    let p = Params::load();
    let p4 = &Phase4Params::load().sch_ai;
    let col = COLS[idx];

    let f4137 = period_person_money(c, person, col, "f4137_8919_wages");
    if emit_diags && is_box_c_active(c) && f4137 > Money::ZERO {
        c.emit_unsupported(
            "Schedule AI Part II Form 4137 / 8919 unreported SS/Medicare wages are outside TY2026 core scope",
            vec![format!("us.f2210.sch_ai.{person}.period.{col}.f4137_8919_wages")],
            Some(CITE.into()),
        );
    }

    let out = compute_schai_part2_period(SchAiPart2Input {
        se_net_profit_cents: period_person_money(c, person, col, "se_net_profit").cents(),
        ss_wages_cents: period_person_money(c, person, col, "ss_wages").cents(),
        net_earnings_factor: to_exact(p.se_tax.net_earnings_factor),
        min_net_earnings_cents: p.se_tax.min_net_earnings.cents(),
        ss_limit_cents: p4.ss_limits[idx].cents(),
        se_ss_rate: to_exact(p4.se_ss_rates[idx]),
        se_medicare_rate: to_exact(p4.se_medicare_rates[idx]),
    });

    Part2Period {
        l28: Money::from_cents(out.l28_cents),
        l29: Money::from_cents(out.l29_cents),
        l30: Money::from_cents(out.l30_cents),
        l31: Money::from_cents(out.l31_cents),
        l32: p4.se_ss_rates[idx],
        l33: Money::from_cents(out.l33_cents),
        l34: p4.se_medicare_rates[idx],
        l35: Money::from_cents(out.l35_cents),
        l36: Money::from_cents(out.l36_cents),
    }
}

fn valid_joint_or_tp_ssn(c: &EvalContext) -> bool {
    c.get_bool("us.taxpayer.ssn_valid_for_employment")
        || (status(c) == FilingStatus::Mfj && c.get_bool("us.spouse.ssn_valid_for_employment"))
}

fn compute_annual_sch1a(
    c: &EvalContext,
    col: &str,
    factor: Rate,
    annual_magi: Money,
) -> (Money, Money) {
    let p = Params::load();
    let fs = status(c);
    let is_mfj = fs == FilingStatus::Mfj;
    let out = compute_schai_annual_sch1a(SchAiSch1aInput {
        factor: to_exact(factor),
        annual_magi_cents: annual_magi.cents(),
        is_mfs: fs == FilingStatus::Mfs,
        ssn_ok: valid_joint_or_tp_ssn(c),
        period_tips_cents: period_money(c, col, "qualified_tips").cents(),
        tips_max_cents: p.qualified_tips.max_deduction.cents(),
        tips_phaseout_cents: if is_mfj {
            p.qualified_tips.phaseout_mfj
        } else {
            p.qualified_tips.phaseout_single
        }
        .cents(),
        tips_step_cents: p.qualified_tips.step.cents(),
        tips_reduction_per_step_cents: p.qualified_tips.reduction_per_thousand.cents(),
        period_ot_cents: period_money(c, col, "qualified_overtime").cents(),
        ot_max_cents: if is_mfj {
            p.qualified_overtime.max_mfj
        } else {
            p.qualified_overtime.max_single
        }
        .cents(),
        ot_phaseout_cents: if is_mfj {
            p.qualified_overtime.phaseout_mfj
        } else {
            p.qualified_overtime.phaseout_single
        }
        .cents(),
        ot_step_cents: p.qualified_overtime.step.cents(),
        ot_reduction_per_step_cents: p.qualified_overtime.reduction_per_thousand.cents(),
        period_car_interest_cents: period_money(c, col, "car_loan_interest").cents(),
        car_max_cents: p.car_loan_interest.max_deduction.cents(),
        car_phaseout_cents: if is_mfj {
            p.car_loan_interest.phaseout_mfj
        } else {
            p.car_loan_interest.phaseout_single
        }
        .cents(),
        car_step_cents: p.car_loan_interest.step.cents(),
        car_reduction_per_step_cents: p.car_loan_interest.reduction_per_thousand.cents(),
        senior_amount_cents: p.senior_deduction.amount.cents(),
        senior_phaseout_cents: if is_mfj {
            p.senior_deduction.phaseout_mfj
        } else {
            p.senior_deduction.phaseout_single
        }
        .cents(),
        senior_phaseout_rate: to_exact(p.senior_deduction.phaseout_rate),
        tp_senior_eligible: c.get_bool("us.std_ded.taxpayer_65_or_older")
            && c.get_bool("us.taxpayer.ssn_valid_for_employment"),
        sp_senior_eligible: is_mfj
            && c.get_bool("us.std_ded.spouse_65_or_older")
            && c.get_bool("us.spouse.ssn_valid_for_employment"),
    });
    (
        Money::from_cents(out.total_cents),
        Money::from_cents(out.senior_cents),
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_annual_amt(
    fs: FilingStatus,
    l3_annual_agi: Money,
    l7_std: Money,
    l8_ded: Money,
    l9a_qbi: Money,
    l9b_sch1a: Money,
    l9b_senior: Money,
    l14_reg_tax: Money,
    itemizes: bool,
    annual_salt_ded: Money,
    annual_amt_prefs: Money,
    ann_qual_div: Money,
    ann_ltcg_pos: Money,
    ann_cap_net: Money,
    ann_1250: Money,
    ann_28: Money,
) -> (Money, Money) {
    let p = Params::load();
    let (bp, off) = if fs == FilingStatus::Mfs {
        (p.amt.breakpoint_mfs, p.amt.breakpoint_offset_mfs)
    } else {
        (p.amt.breakpoint_other, p.amt.breakpoint_offset_other)
    };
    let base = compute_schai_amt_base(SchAiAmtBaseInput {
        is_mfs: fs == FilingStatus::Mfs,
        l3_annual_agi_cents: l3_annual_agi.cents(),
        l7_std_cents: l7_std.cents(),
        l8_ded_cents: l8_ded.cents(),
        l9a_qbi_cents: l9a_qbi.cents(),
        l9b_sch1a_cents: l9b_sch1a.cents(),
        l9b_senior_cents: l9b_senior.cents(),
        itemizes,
        annual_salt_ded_cents: annual_salt_ded.cents(),
        annual_amt_prefs_cents: annual_amt_prefs.cents(),
        exemption_cents: p.amt.exemption(fs).cents(),
        exemption_mfs_cents: p.amt.exemption_mfs.cents(),
        phaseout_start_cents: p.amt.phaseout_start(fs).cents(),
        phaseout_rate: to_exact(p.amt.phaseout_rate),
        mfs_addback_start_cents: p.amt.mfs_addback_start.cents(),
        mfs_addback_rate: to_exact(p.amt.mfs_addback_rate),
        breakpoint_cents: bp.cents(),
        breakpoint_offset_cents: off.cents(),
        rate_26: to_exact(p.amt.rate_26),
        rate_28: to_exact(p.amt.rate_28),
    });
    if base.l6_cents <= 0 {
        return (Money::ZERO, Money::ZERO);
    }

    let has_pref =
        ann_qual_div > Money::ZERO || (ann_ltcg_pos > Money::ZERO && ann_cap_net > Money::ZERO);
    let tmt_cents = if !has_pref {
        base.ord_tmt_cents
    } else {
        let ann_ti = (l3_annual_agi - l8_ded - l9a_qbi - l9b_sch1a).non_negative();
        let needs_schd_ws = ann_ltcg_pos > Money::ZERO
            && ann_cap_net > Money::ZERO
            && (ann_28 > Money::ZERO || ann_1250 > Money::ZERO);
        let (l13, l14, l10_cap, l20_ord, l27_ord) = if needs_schd_ws {
            let ws = schedule_d_tax_worksheet(
                fs,
                ann_ti,
                ann_qual_div,
                Money::ZERO,
                Money::ZERO,
                ann_ltcg_pos,
                ann_cap_net,
                ann_28,
                ann_1250,
            );
            (
                ws.lines[13],
                ann_1250,
                ws.lines[10],
                ws.lines[14],
                ws.lines[21],
            )
        } else {
            let ncg = ann_ltcg_pos.min(ann_cap_net).non_negative();
            let q = qdcgt_worksheet(fs, ann_ti, ann_qual_div, ncg);
            (q.l4, Money::ZERO, q.l4, q.l5, q.l5)
        };
        compute_schai_amt_pref_tmt(SchAiAmtPrefInput {
            l6_cents: base.l6_cents,
            ord_tmt_cents: base.ord_tmt_cents,
            l10_cap_cents: l10_cap.cents(),
            l13_cents: l13.cents(),
            l14_cents: l14.cents(),
            l20_ord_cents: l20_ord.cents(),
            l27_ord_cents: l27_ord.cents(),
            zero_ceil_cents: p.capital_gains.zero_ceiling.get(fs).cents(),
            fifteen_ceil_cents: p.capital_gains.fifteen_ceiling.get(fs).cents(),
            rate_fifteen: to_exact(p.capital_gains.rates.fifteen),
            rate_twenty: to_exact(p.capital_gains.rates.twenty),
            rate_1250_max: to_exact(p.capital_gains.rates.unrecaptured_1250_max),
            breakpoint_cents: bp.cents(),
            breakpoint_offset_cents: off.cents(),
            rate_26: to_exact(p.amt.rate_26),
            rate_28: to_exact(p.amt.rate_28),
        })
    };

    let tmt = Money::from_cents(tmt_cents);
    ((tmt - l14_reg_tax).non_negative(), tmt)
}

#[derive(Debug, Clone, Copy)]
struct Part1Period {
    l1: Money,
    l2: Rate,
    l3: Money,
    l4: Money,
    l5: Rate,
    l6: Money,
    l7: Money,
    l8: Money,
    l9a: Money,
    l9b: Money,
    l10: Money,
    l11: Money,
    l12: Money,
    l13: Money,
    l14: Money,
    l15: Money,
    l16: Money,
    l17: Money,
    l18: Money,
    l19: Money,
    l20: Rate,
    l21: Money,
    l22: Money,
    l23: Money,
    l24: Money,
    l25: Money,
    l26: Money,
    l27: Money,
}

impl Default for Part1Period {
    fn default() -> Self {
        Self {
            l1: Money::ZERO,
            l2: Rate::ZERO,
            l3: Money::ZERO,
            l4: Money::ZERO,
            l5: Rate::ZERO,
            l6: Money::ZERO,
            l7: Money::ZERO,
            l8: Money::ZERO,
            l9a: Money::ZERO,
            l9b: Money::ZERO,
            l10: Money::ZERO,
            l11: Money::ZERO,
            l12: Money::ZERO,
            l13: Money::ZERO,
            l14: Money::ZERO,
            l15: Money::ZERO,
            l16: Money::ZERO,
            l17: Money::ZERO,
            l18: Money::ZERO,
            l19: Money::ZERO,
            l20: Rate::ZERO,
            l21: Money::ZERO,
            l22: Money::ZERO,
            l23: Money::ZERO,
            l24: Money::ZERO,
            l25: Money::ZERO,
            l26: Money::ZERO,
            l27: Money::ZERO,
        }
    }
}

fn has_any_sch_ai_period_input(c: &EvalContext) -> bool {
    !c.query("us.f2210.sch_ai.period.*.*").is_empty()
        || !c.query("us.f2210.sch_ai.taxpayer.period.*.*").is_empty()
        || !c.query("us.f2210.sch_ai.spouse.period.*.*").is_empty()
}

fn eval_all_periods(c: &EvalContext, diag_col: Option<usize>) -> [Part1Period; 4] {
    let p = Params::load();
    let p2 = Phase2Params::load();
    let p4 = &Phase4Params::load().sch_ai;
    let cp = CapitalParams::load();
    let fs = status(c);
    let box_c = is_box_c_active(c);

    if diag_col == Some(0) && box_c {
        for flag in [
            "us.f2210.sch_ai.is_form_1041",
            "us.f2210.sch_ai.is_1040nr_non_wage",
            "us.f2210.sch_ai.has_church_or_crp_se",
        ] {
            if c.get_bool(flag) {
                unsupported(c, flag, CITE);
            }
        }
        if c.get_money("us.charity.non_itemizer_cash") > Money::ZERO {
            c.emit_unsupported(
                "Schedule AI non-itemizer cash charity (§ 170(p) Line 7 vs Line 9b) is gated pending final i2210 (2026) instructions",
                vec!["us.charity.non_itemizer_cash".into(), "us.f2210.boxC".into()],
                Some(CITE.into()),
            );
        }
        if !has_any_sch_ai_period_input(c) && c.get_money("us.f1040.l9") > Money::ZERO {
            c.emit_error(
                "Enter cumulative period income inputs (us.f2210.sch_ai.period.{a..d}.*) when Box C / Schedule AI is elected",
                vec!["us.f2210.boxC".into()],
                Some(CITE.into()),
            );
        }
    }

    let itemizes = c.get_bool("us.f1040.itemizes");
    let l7_std = c.get_money("us.std_deduction.total");
    let l24_reg = c
        .get_money("us.f2210.l9")
        .mul_rate_dollars(p4.regular_installment_pct);

    let mut out = [Part1Period::default(); 4];
    let mut cum_l27 = Money::ZERO;

    for idx in 0..4 {
        let emit_col = diag_col == Some(idx);
        let col = COLS[idx];
        let factor = p4.factor(idx);
        let tp_p2 = eval_part2_person(c, "taxpayer", idx, emit_col);
        let sp_p2 = eval_part2_person(c, "spouse", idx, emit_col);
        let l15 = tp_p2.l36 + sp_p2.l36;
        let period_se_ded = Money::from_cents(schai_period_se_deduction_cents(
            l15.cents(),
            to_exact(factor),
        ));

        let tp_se_profit = period_person_money(c, "taxpayer", col, "se_net_profit");
        let sp_se_profit = period_person_money(c, "spouse", col, "se_net_profit");
        let se_profit_total = tp_se_profit + sp_se_profit;

        let wages = period_money(c, col, "wages");
        let tax_int = period_money(c, col, "taxable_interest");
        let qual_div = period_money(c, col, "qualified_dividends").non_negative();
        let ord_div = period_money(c, col, "ordinary_dividends").max(qual_div);

        let stcg = period_money(c, col, "short_term_cap_gain");
        let ltcg = period_money(c, col, "long_term_cap_gain");
        let cap_1250 = period_money(c, col, "unrecaptured_1250_gain").non_negative();
        let cap_28 = period_money(c, col, "collectibles_28_gain").non_negative();
        let cap_net_raw = if !c
            .get(&format!("us.f2210.sch_ai.period.{col}.capital_gain_net"))
            .is_absent()
        {
            period_money(c, col, "capital_gain_net")
        } else {
            stcg + ltcg
        };
        let cap_for_agi = cap_net_raw.max(-cp.loss_limit(fs).abs());

        let ira_pension = period_money(c, col, "ira_pension_taxable");
        let rental_other = period_money(c, col, "rental_other_income");
        let other_inc = period_money(c, col, "other_income");
        let period_adj = period_money(c, col, "adjustments").non_negative();

        let non_ss_income = wages
            + tax_int
            + ord_div
            + cap_for_agi
            + ira_pension
            + rental_other
            + other_inc
            + se_profit_total;
        let period_gross_ss = period_money(c, col, "gross_ss_benefits").non_negative();
        let annual_ss = if period_gross_ss > Money::ZERO {
            taxable_ss_annualized(
                c,
                (non_ss_income - period_adj - period_se_ded).mul_rate_dollars(factor),
                period_gross_ss.mul_rate_dollars(factor),
            )
        } else {
            Money::ZERO
        };
        let period_ss =
            Money::from_cents(schai_deannualize_cents(annual_ss.cents(), to_exact(factor)));

        let l1 = if let Some(direct_agi) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.agi"))
            .as_money()
        {
            direct_agi
        } else {
            non_ss_income + period_ss - period_adj - period_se_ded
        };
        let l2 = factor;
        let l3 = Money::from_cents(schai_annualize_cents(l1.cents(), to_exact(l2)));

        // Itemized deductions (Lines 4–6)
        let (l4, l6, ann_salt_ded) = if !itemizes {
            (Money::ZERO, Money::ZERO, Money::ZERO)
        } else if let Some(direct_item) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.itemized_deductions"))
            .as_money()
        {
            let d = direct_item.non_negative();
            let ann_d = Money::from_cents(schai_annualize_cents(d.cents(), to_exact(factor)));
            let ann_salt = Money::from_cents(schai_annualize_cents(
                period_money(c, col, "itemized_salt").non_negative().cents(),
                to_exact(factor),
            ));
            (d, ann_d, ann_salt)
        } else {
            let item = compute_schai_period_itemized(SchAiItemizedInput {
                factor: to_exact(factor),
                l3_annual_agi_cents: l3.cents(),
                med_paid_cents: period_money(c, col, "itemized_medical").cents(),
                med_agi_floor_rate: to_exact(p2.medical.agi_floor_rate),
                salt_paid_cents: period_money(c, col, "itemized_salt").cents(),
                is_mfs: fs == FilingStatus::Mfs,
                salt_mfs_divisor: p2.salt.mfs_divisor,
                salt_threshold_cents: p2.salt.threshold(fs).cents(),
                salt_phase_down_rate: to_exact(p2.salt.phase_down_rate),
                salt_cap_cents: p2.salt.cap.cents(),
                salt_floor_cents: p2.salt.floor.cents(),
                mort_mip_cents: period_money(c, col, "itemized_mortgage_mip").cents(),
                ch_cash_cents: period_money(c, col, "itemized_charity_cash").cents(),
                ch_noncash_cents: period_money(c, col, "itemized_charity_noncash").cents(),
                charity_agi_floor_rate: to_exact(p2.charity.agi_floor_rate),
                item_other_cents: period_money(c, col, "itemized_other").cents(),
            });
            (
                Money::from_cents(item.l4_cents),
                Money::from_cents(item.l6_cents),
                Money::from_cents(item.ann_salt_cents),
            )
        };
        let l5 = factor;
        let l8 = l6.max(l7_std);

        // Schedule 1-A annualized deductions (Line 9b)
        let (l9b, l9b_senior) = compute_annual_sch1a(c, col, factor, l3);

        // QBI deduction (Line 9a)
        let qbi_eligible = c
            .get(&format!("us.f2210.sch_ai.period.{col}.is_qbi_eligible"))
            .as_bool()
            .unwrap_or_else(|| c.get("us.schc.0.is_qbi_eligible").as_bool().unwrap_or(true));
        let period_qbi = if let Some(q) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.qbi"))
            .as_money()
        {
            q
        } else if !qbi_eligible {
            Money::ZERO
        } else {
            let excl_tips = period_money(c, col, "excluded_tips").non_negative();
            (se_profit_total - period_se_ded - excl_tips).non_negative()
        };
        let ann_qbi =
            Money::from_cents(schai_annualize_cents(period_qbi.cents(), to_exact(factor)));

        let ann_qual_div = qual_div.mul_rate_dollars(factor);
        let ann_ltcg_pos = ltcg.non_negative().mul_rate_dollars(factor);
        let ann_cap_net = cap_net_raw.mul_rate_dollars(factor);
        let ann_ncg = ann_ltcg_pos.min(ann_cap_net).non_negative();
        let ann_pref_total = ann_qual_div + ann_ncg;

        let ti_before_qbi = (l3 - l8 - l9b).non_negative();
        let is_active_qbi = c.get_bool(&format!("us.f2210.sch_ai.period.{col}.is_active_qbi"))
            || c.get_bool("us.schc.0.materially_participated");
        let qbi_out = compute_schai_qbi_l9a(SchAiQbiInput {
            ann_qbi_cents: ann_qbi.cents(),
            qbi_rate: to_exact(p.qbi.rate),
            ti_before_qbi_cents: ti_before_qbi.cents(),
            ann_pref_total_cents: ann_pref_total.cents(),
            is_active_qbi,
            active_qbi_min_threshold_cents: p.qbi.active_qbi_min_threshold.cents(),
            active_qbi_min_deduction_cents: p.qbi.active_qbi_min_deduction.cents(),
        });
        let qbi_20 = Money::from_cents(qbi_out.qbi_20_cents);
        let l9a = Money::from_cents(qbi_out.l9a_cents);

        if emit_col && box_c && qbi_20 > Money::ZERO && ti_before_qbi > p.qbi.threshold(fs) {
            c.emit_unsupported(
                "Schedule AI annualized taxable income exceeds Form 8995 threshold ($403,500 MFJ / $201,775 MFS / $201,750 Other); Form 8995-A is outside TY2026 core scope",
                vec![format!("us.f2210.sch_ai.l9a.{col}")],
                Some(CITE.into()),
            );
        }

        if emit_col && box_c && itemizes {
            let s68_thr = p2.sec68.threshold(fs);
            if (l3 - l8 - l9a - l9b).non_negative() > s68_thr {
                c.emit_unsupported(
                    "Schedule AI § 68 (2/37) itemized deduction phaseout interaction is gated pending final i2210 (2026) instructions",
                    vec![format!("us.f2210.sch_ai.l6.{col}")],
                    Some(CITE.into()),
                );
            }
        }

        let l10 = l8 + l9a + l9b;
        let l11 = (l3 - l10).non_negative();
        let l12 = Money::ZERO;
        let l13 = l11;

        let ann_1250 = cap_1250.mul_rate_dollars(factor);
        let ann_28 = cap_28.mul_rate_dollars(factor);
        let l14 = if ann_ncg > Money::ZERO && (ann_1250 > Money::ZERO || ann_28 > Money::ZERO) {
            schedule_d_tax_worksheet(
                fs,
                l13,
                ann_qual_div,
                Money::ZERO,
                Money::ZERO,
                ann_ltcg_pos,
                ann_cap_net,
                ann_28,
                ann_1250,
            )
            .lines[47]
        } else if ann_pref_total > Money::ZERO {
            qdcgt_worksheet(fs, l13, ann_qual_div, ann_ncg).l25
        } else {
            regular_tax(fs, l13)
        };

        // Line 16: AMT + NIIT + Add'l Medicare + Other Schedule 2 taxes
        let amt_prefs = (period_money(c, col, "amt_iso_spread")
            + period_money(c, col, "amt_other_adjustments")
            + period_money(c, col, "private_activity_bond_interest")
            - period_money(c, col, "amt_tax_refunds"))
        .mul_rate_dollars(factor);
        let (amt, tmt) = compute_annual_amt(
            fs,
            l3,
            l7_std,
            l8,
            l9a,
            l9b,
            l9b_senior,
            l14,
            itemizes,
            ann_salt_ded,
            amt_prefs,
            ann_qual_div,
            ann_ltcg_pos,
            ann_cap_net,
            ann_1250,
            ann_28,
        );

        let ann_nii = (tax_int + ord_div + cap_net_raw.non_negative())
            .non_negative()
            .mul_rate_dollars(factor);
        let niit = Money::from_cents(compute_schai_niit(
            ann_nii.cents(),
            l3.cents(),
            p.medicare_niit.niit_threshold(fs).cents(),
            to_exact(p.medicare_niit.niit_rate),
        ));

        let period_med_wages = if !c
            .get(&format!("us.f2210.sch_ai.period.{col}.medicare_wages"))
            .is_absent()
        {
            period_money(c, col, "medicare_wages").non_negative()
        } else {
            wages.non_negative()
        };
        let ann_med_wages = period_med_wages.mul_rate_dollars(factor);
        let ann_se_ne = (tp_p2.l28 + sp_p2.l28).mul_rate_dollars(factor);
        let addl_med = Money::from_cents(compute_schai_addl_medicare(
            ann_med_wages.cents(),
            ann_se_ne.cents(),
            p.medicare_niit.addl_medicare_threshold(fs).cents(),
            to_exact(p.medicare_niit.addl_medicare_rate),
        ));

        let other_taxes = if !c
            .get(&format!("us.f2210.sch_ai.period.{col}.other_taxes"))
            .is_absent()
        {
            period_money(c, col, "other_taxes")
                .non_negative()
                .mul_rate_dollars(factor)
        } else {
            c.get_money("us.sch2.l5")
                + c.get_money("us.sch2.l13c")
                + c.get_money("us.f2210.schh_included")
        };

        let l16 = amt + niit + addl_med + other_taxes;
        let l17 = l14 + l15 + l16;

        // Line 18: Annualized credits
        let l18 = if let Some(cr) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.credits"))
            .as_money()
        {
            cr.non_negative()
        } else {
            let ctc_thr = if fs == FilingStatus::Mfj {
                p.child_tax_credit.phaseout_threshold_mfj
            } else {
                p.child_tax_credit.phaseout_threshold_other
            };
            let other_nonref = c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l5a");
            Money::from_cents(compute_schai_credits_l18(SchAiCreditsInput {
                l14_reg_tax_cents: l14.cents(),
                amt_cents: amt.cents(),
                tmt_cents: tmt.cents(),
                l3_agi_cents: l3.cents(),
                tent_ctc_cents: c.get_money("us.sch8812.l8").cents(),
                ctc_threshold_cents: ctc_thr.cents(),
                ctc_step_cents: p.child_tax_credit.phaseout_step.cents(),
                ctc_reduction_cents: p.child_tax_credit.phaseout_reduction.cents(),
                f8880_l7_cents: c.get_money("us.f8880.l7").cents(),
                savers_rate: to_exact(p.savers_rate(fs, l3)),
                other_nonref_cents: other_nonref.cents(),
                refundable_credits_cents: (-c.get_money("us.f2210.l3")).cents(),
            }))
        };

        let l19 = (l17 - l18).non_negative();
        let l20 = p4.applicable_pcts[idx];
        let prev_unabsorbed = if idx == 0 {
            0
        } else {
            (out[idx - 1].l26 - out[idx - 1].l27).non_negative().cents()
        };
        let step = compute_schai_installment_step(
            l19.cents(),
            to_exact(l20),
            cum_l27.cents(),
            l24_reg.cents(),
            prev_unabsorbed,
        );
        let l21 = Money::from_cents(step.l21_cents);
        let l22 = Money::from_cents(step.l22_cents);
        let l23 = Money::from_cents(step.l23_cents);
        let l24 = Money::from_cents(step.l24_cents);
        let l25 = Money::from_cents(step.l25_cents);
        let l26 = Money::from_cents(step.l26_cents);
        let l27 = Money::from_cents(step.l27_cents);
        cum_l27 += l27;

        out[idx] = Part1Period {
            l1,
            l2,
            l3,
            l4,
            l5,
            l6,
            l7: l7_std,
            l8,
            l9a,
            l9b,
            l10,
            l11,
            l12,
            l13,
            l14,
            l15,
            l16,
            l17,
            l18,
            l19,
            l20,
            l21,
            l22,
            l23,
            l24,
            l25,
            l26,
            l27,
        };
    }

    out
}

/// Registers Schedule AI inputs, Part II (`l28..l36`), and Part I (`l1..l27`) nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f2210.sch_ai.is_form_1041",
            "Form 1041 estate/trust Schedule AI (unsupported)",
        ),
        (
            "us.f2210.sch_ai.is_1040nr_non_wage",
            "Form 1040-NR non-wage Schedule AI (unsupported)",
        ),
        (
            "us.f2210.sch_ai.has_church_or_crp_se",
            "Schedule AI church/CRP SE overrides (unsupported)",
        ),
        (
            "us.f2210.sch_ai.period.*.*",
            "Schedule AI cumulative period income/deduction/credit input",
        ),
        (
            "us.f2210.sch_ai.taxpayer.period.*.*",
            "Schedule AI taxpayer period SE profit / SS wages input",
        ),
        (
            "us.f2210.sch_ai.spouse.period.*.*",
            "Schedule AI spouse period SE profit / SS wages input",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    let part2_deps = &[
        "us.f2210.boxC",
        "us.f2210.uneven_income",
        "us.f2210.annualized_income",
        "us.f2210.sch_ai.period.*.*",
        "us.f2210.sch_ai.taxpayer.period.*.*",
        "us.f2210.sch_ai.spouse.period.*.*",
    ];

    for person in PERSONS {
        for (idx, col) in COLS.iter().enumerate() {
            let p = person.to_string();
            let c_str = (*col).to_string();
            macro_rules! p2_money {
                ($line:ident, $label:expr, $emit:expr) => {{
                    let p_c = p.clone();
                    money(
                        g,
                        &format!("us.f2210.sch_ai.{person}.{}.{}", stringify!($line), col),
                        &format!("Schedule AI ({person}) {} Col ({col})", $label),
                        $label,
                        CITE,
                        part2_deps,
                        move |c| eval_part2_person(c, &p_c, idx, $emit).$line,
                    )?;
                }};
            }
            p2_money!(l28, "Line 28: Net earnings from SE", false);
            p2_money!(l29, "Line 29: Prorated SS wage cap", false);
            p2_money!(l30, "Line 30: Actual period SS wages", false);
            p2_money!(l31, "Line 31: Remaining SS cap", false);
            let p_c = p.clone();
            node(
                g,
                &format!("us.f2210.sch_ai.{person}.l32.{col}"),
                &format!("Schedule AI ({person}) Line 32 Col ({col}): Annualized SS rate"),
                "factor * 12.4%",
                CITE,
                part2_deps,
                move |c| Value::Rate(eval_part2_person(c, &p_c, idx, false).l32),
            )?;
            p2_money!(l33, "Line 33: Annualized SS tax", false);
            let p_c2 = p.clone();
            node(
                g,
                &format!("us.f2210.sch_ai.{person}.l34.{col}"),
                &format!("Schedule AI ({person}) Line 34 Col ({col}): Annualized Medicare rate"),
                "factor * 2.9%",
                CITE,
                part2_deps,
                move |c| Value::Rate(eval_part2_person(c, &p_c2, idx, false).l34),
            )?;
            p2_money!(l35, "Line 35: Annualized Medicare tax", false);
            p2_money!(l36, "Line 36: Total annualized SE tax", true);
            let _ = c_str;
        }
    }

    let part1_deps = &[
        "us.filing_status",
        "us.f2210.boxC",
        "us.f2210.uneven_income",
        "us.f2210.annualized_income",
        "us.f2210.sch_ai.is_form_1041",
        "us.f2210.sch_ai.is_1040nr_non_wage",
        "us.f2210.sch_ai.has_church_or_crp_se",
        "us.f2210.sch_ai.period.*.*",
        "us.f2210.sch_ai.taxpayer.period.*.*",
        "us.f2210.sch_ai.spouse.period.*.*",
        "us.f2210.l9",
        "us.f2210.l3",
        "us.f2210.schh_included",
        "us.f1040.l9",
        "us.f1040.itemizes",
        "us.std_deduction.total",
        "us.std_ded.taxpayer_65_or_older",
        "us.std_ded.spouse_65_or_older",
        "us.taxpayer.ssn_valid_for_employment",
        "us.spouse.ssn_valid_for_employment",
        "us.spouse.lived_apart_all_year",
        "us.married.lived_apart_all_year",
        "us.documents.tax_exempt_interest",
        "us.charity.non_itemizer_cash",
        "us.schc.0.is_qbi_eligible",
        "us.schc.0.materially_participated",
        "us.sch2.l5",
        "us.sch2.l13c",
        "us.sch8812.l8",
        "us.f8880.l7",
        "us.sch3.l1",
        "us.sch3.l2",
        "us.sch3.l3",
        "us.sch3.l5a",
    ];

    for (idx, col) in COLS.iter().enumerate() {
        macro_rules! p1_money {
            ($line:ident, $label:expr, $emit:expr) => {
                money(
                    g,
                    &format!("us.f2210.sch_ai.{}.{}", stringify!($line), col),
                    &format!("Schedule AI {} Col ({col})", $label),
                    $label,
                    CITE,
                    part1_deps,
                    move |c| eval_all_periods(c, if $emit { Some(idx) } else { None })[idx].$line,
                )?;
            };
        }
        macro_rules! p1_rate {
            ($line:ident, $label:expr) => {
                node(
                    g,
                    &format!("us.f2210.sch_ai.{}.{}", stringify!($line), col),
                    &format!("Schedule AI {} Col ({col})", $label),
                    $label,
                    CITE,
                    part1_deps,
                    move |c| Value::Rate(eval_all_periods(c, None)[idx].$line),
                )?;
            };
        }

        p1_money!(l1, "Line 1: Cumulative period AGI", false);
        p1_rate!(l2, "Line 2: Annualization amount");
        p1_money!(l3, "Line 3: Annualized income", false);
        p1_money!(l4, "Line 4: Cumulative period itemized deductions", false);
        p1_rate!(l5, "Line 5: Annualization amount");
        p1_money!(l6, "Line 6: Annualized itemized deductions", false);
        p1_money!(l7, "Line 7: Standard deduction", false);
        p1_money!(l8, "Line 8: Larger of line 6 or line 7", false);
        p1_money!(l9a, "Line 9a: QBI deduction (§ 199A)", false);
        p1_money!(l9b, "Line 9b: Additional deductions (Schedule 1-A)", false);
        p1_money!(l10, "Line 10: Total deductions", false);
        p1_money!(l11, "Line 11: Annualized taxable income", false);
        p1_money!(l12, "Line 12: Exemptions", false);
        p1_money!(l13, "Line 13: Net taxable income", false);
        p1_money!(l14, "Line 14: Annualized regular tax", false);
        p1_money!(l15, "Line 15: Annualized SE tax", false);
        p1_money!(l16, "Line 16: Other annualized taxes", false);
        p1_money!(l17, "Line 17: Total annualized tax", false);
        p1_money!(l18, "Line 18: Annualized credits", false);
        p1_money!(l19, "Line 19: Net annualized tax", false);
        p1_rate!(l20, "Line 20: Applicable percentage");
        p1_money!(l21, "Line 21: Cumulative required target", false);
        p1_money!(l22, "Line 22: Prior required installments", false);
        p1_money!(l23, "Line 23: Incremental annualized installment", false);
        p1_money!(l24, "Line 24: Regular quarterly installment", false);
        p1_money!(l25, "Line 25: Prior unabsorbed regular cap", false);
        p1_money!(l26, "Line 26: Total regular cap", false);
        p1_money!(l27, "Line 27: Required installment", true);
    }

    Ok(())
}
