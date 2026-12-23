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
use t4a_money::{Money, Rate};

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

fn step_phaseout(
    magi: Money,
    threshold: Money,
    step: Money,
    reduction_per_step: Money,
    ceil: bool,
) -> Money {
    let excess = (magi - threshold).non_negative();
    if excess <= Money::ZERO {
        return Money::ZERO;
    }
    let step_c = step.cents();
    let steps = if ceil {
        (excess.cents() + step_c - 1) / step_c
    } else {
        excess.cents() / step_c
    };
    Money::from_cents(reduction_per_step.cents() * steps)
}

fn taxable_ss_annualized(
    c: &EvalContext,
    annual_other_income: Money,
    annual_gross_ss: Money,
) -> Money {
    if annual_gross_ss <= Money::ZERO {
        return Money::ZERO;
    }
    let p = Params::load();
    let half_ss = annual_gross_ss.mul_rate(Rate::new(1, 2));
    let tax_exempt = c.get_money("us.documents.tax_exempt_interest");
    let combined = (half_ss + annual_other_income + tax_exempt).non_negative();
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
    if combined <= base {
        return Money::ZERO;
    }
    let cap = annual_gross_ss
        .mul_rate(p.social_security.max_taxable_rate)
        .round_dollars();
    if mfs_together {
        return combined
            .mul_rate(p.social_security.tier2_rate)
            .round_dollars()
            .min(cap);
    }
    let l9 = (combined - base).non_negative();
    let tier1_max = (adj_base - base)
        .non_negative()
        .mul_rate(p.social_security.tier1_rate);
    let l12 = l9
        .mul_rate(p.social_security.tier1_rate)
        .min(tier1_max)
        .min(half_ss);
    let l13 = (combined - adj_base).non_negative();
    let l14 = l13.mul_rate(p.social_security.tier2_rate);
    (l12 + l14).round_dollars().min(cap)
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

    let se_profit = period_person_money(c, person, col, "se_net_profit").non_negative();
    let raw_ne = se_profit.mul_rate_dollars(p.se_tax.net_earnings_factor);
    let l28 = if raw_ne < p.se_tax.min_net_earnings {
        Money::ZERO
    } else {
        raw_ne
    };
    let l29 = p4.ss_limits[idx];
    let l30 = period_person_money(c, person, col, "ss_wages").non_negative();
    let l31 = (l29 - l30).non_negative();
    let l32 = p4.se_ss_rates[idx];
    let l33 = l28.min(l31).mul_rate_dollars(l32);
    let l34 = p4.se_medicare_rates[idx];
    let l35 = l28.mul_rate_dollars(l34);
    let l36 = l33 + l35;

    Part2Period {
        l28,
        l29,
        l30,
        l31,
        l32,
        l33,
        l34,
        l35,
        l36,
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
    let ssn_ok = valid_joint_or_tp_ssn(c);

    // Part II: Qualified Tips
    let tips_raw = period_money(c, col, "qualified_tips")
        .non_negative()
        .mul_rate_dollars(factor);
    let tips_ded = if tips_raw > Money::ZERO && fs != FilingStatus::Mfs && ssn_ok {
        let capped = tips_raw.min(p.qualified_tips.max_deduction);
        let thr = if fs == FilingStatus::Mfj {
            p.qualified_tips.phaseout_mfj
        } else {
            p.qualified_tips.phaseout_single
        };
        let red = step_phaseout(
            annual_magi,
            thr,
            p.qualified_tips.step,
            p.qualified_tips.reduction_per_thousand,
            false,
        );
        (capped - red).non_negative()
    } else {
        Money::ZERO
    };

    // Part III: Qualified Overtime
    let ot_raw = period_money(c, col, "qualified_overtime")
        .non_negative()
        .mul_rate_dollars(factor);
    let ot_ded = if ot_raw > Money::ZERO && fs != FilingStatus::Mfs && ssn_ok {
        let cap = if fs == FilingStatus::Mfj {
            p.qualified_overtime.max_mfj
        } else {
            p.qualified_overtime.max_single
        };
        let thr = if fs == FilingStatus::Mfj {
            p.qualified_overtime.phaseout_mfj
        } else {
            p.qualified_overtime.phaseout_single
        };
        let red = step_phaseout(
            annual_magi,
            thr,
            p.qualified_overtime.step,
            p.qualified_overtime.reduction_per_thousand,
            false,
        );
        (ot_raw.min(cap) - red).non_negative()
    } else {
        Money::ZERO
    };

    // Part IV: Car Loan Interest
    let car_raw = period_money(c, col, "car_loan_interest")
        .non_negative()
        .mul_rate_dollars(factor);
    let car_ded = if car_raw > Money::ZERO {
        let thr = if fs == FilingStatus::Mfj {
            p.car_loan_interest.phaseout_mfj
        } else {
            p.car_loan_interest.phaseout_single
        };
        let red = step_phaseout(
            annual_magi,
            thr,
            p.car_loan_interest.step,
            p.car_loan_interest.reduction_per_thousand,
            true,
        );
        (car_raw.min(p.car_loan_interest.max_deduction) - red).non_negative()
    } else {
        Money::ZERO
    };

    // Part V: Enhanced Senior Deduction
    let senior_ded = if fs != FilingStatus::Mfs {
        let thr = if fs == FilingStatus::Mfj {
            p.senior_deduction.phaseout_mfj
        } else {
            p.senior_deduction.phaseout_single
        };
        let red = (annual_magi - thr)
            .non_negative()
            .mul_rate_dollars(p.senior_deduction.phaseout_rate);
        let per_person = (p.senior_deduction.amount - red).non_negative();
        let tp_el = c.get_bool("us.std_ded.taxpayer_65_or_older")
            && c.get_bool("us.taxpayer.ssn_valid_for_employment");
        let sp_el = fs == FilingStatus::Mfj
            && c.get_bool("us.std_ded.spouse_65_or_older")
            && c.get_bool("us.spouse.ssn_valid_for_employment");
        (if tp_el { per_person } else { Money::ZERO })
            + (if sp_el { per_person } else { Money::ZERO })
    } else {
        Money::ZERO
    };

    (tips_ded + ot_ded + car_ded + senior_ded, senior_ded)
}

fn amt_ordinary_tax(fs: FilingStatus, excess: Money) -> Money {
    let p = Params::load();
    let x = excess.non_negative();
    let (bp, off) = if fs == FilingStatus::Mfs {
        (p.amt.breakpoint_mfs, p.amt.breakpoint_offset_mfs)
    } else {
        (p.amt.breakpoint_other, p.amt.breakpoint_offset_other)
    };
    if x <= bp {
        x.mul_rate_dollars(p.amt.rate_26)
    } else {
        (x.mul_rate(p.amt.rate_28) - off).round_dollars()
    }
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
    // Form 6251 Line 1a = regular deductions excluding Schedule 1-A senior deduction
    let f6251_l1a = l8_ded + l9a_qbi + (l9b_sch1a - l9b_senior).non_negative();
    let f6251_l1b = l3_annual_agi - f6251_l1a;
    let f6251_l2a = if itemizes { annual_salt_ded } else { l7_std };
    let l4_raw = f6251_l1b + f6251_l2a + annual_amt_prefs;
    let l4 = if fs == FilingStatus::Mfs && l4_raw > p.amt.mfs_addback_start {
        let addback = (l4_raw - p.amt.mfs_addback_start)
            .mul_rate_dollars(p.amt.mfs_addback_rate)
            .min(p.amt.exemption_mfs);
        l4_raw + addback
    } else {
        l4_raw
    };
    let ex = p.amt.exemption(fs);
    let start = p.amt.phaseout_start(fs);
    let red = (l4_raw - start)
        .non_negative()
        .mul_rate_dollars(p.amt.phaseout_rate);
    let l5 = (ex - red).non_negative();
    let l6 = (l4 - l5).non_negative();
    if l6 <= Money::ZERO {
        return (Money::ZERO, Money::ZERO);
    }

    let ord_tmt = amt_ordinary_tax(fs, l6);
    let has_pref =
        ann_qual_div > Money::ZERO || (ann_ltcg_pos > Money::ZERO && ann_cap_net > Money::ZERO);
    let tmt = if !has_pref {
        ord_tmt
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
        let l15 = (l13 + l14).min(l10_cap);
        let l16 = l6.min(l15);
        let l17 = (l6 - l16).non_negative();
        let l18 = amt_ordinary_tax(fs, l17);
        let zero_ceil = p.capital_gains.zero_ceiling.get(fs);
        let l21 = (zero_ceil - l20_ord).non_negative();
        let l22 = l6.min(l13);
        let l23 = l21.min(l22);
        let l24 = (l22 - l23).non_negative();
        let fifteen_ceil = p.capital_gains.fifteen_ceiling.get(fs);
        let l26 = l6.min(fifteen_ceil);
        let l29 = l27_ord + l23;
        let l30 = (l26 - l29).non_negative();
        let l31 = l24.min(l30);
        let l32 = l31.mul_rate_dollars(p.capital_gains.rates.fifteen);
        let l33 = l23 + l31;
        let l34 = (l22 - l33).non_negative();
        let l35 = l34.mul_rate_dollars(p.capital_gains.rates.twenty);
        let l38 = if l14 > Money::ZERO {
            (l6 - l17 - l22)
                .non_negative()
                .min(l14)
                .mul_rate_dollars(p.capital_gains.rates.unrecaptured_1250_max)
        } else {
            Money::ZERO
        };
        (l18 + l32 + l35 + l38).min(ord_tmt)
    };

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
        let period_se_ded =
            l15.mul_rate_dollars(Rate::new(factor.denominator(), 2 * factor.numerator()));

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
            annual_ss.mul_rate_dollars(Rate::new(factor.denominator(), factor.numerator()));

        let l1 = if let Some(direct_agi) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.agi"))
            .as_money()
        {
            direct_agi
        } else {
            non_ss_income + period_ss - period_adj - period_se_ded
        };
        let l2 = factor;
        let l3 = l1.mul_rate_dollars(l2);

        // Itemized deductions (Lines 4–6)
        let (l4, l6, ann_salt_ded) = if !itemizes {
            (Money::ZERO, Money::ZERO, Money::ZERO)
        } else if let Some(direct_item) = c
            .get(&format!("us.f2210.sch_ai.period.{col}.itemized_deductions"))
            .as_money()
        {
            let d = direct_item.non_negative();
            let ann_d = d.mul_rate_dollars(factor);
            let ann_salt = period_money(c, col, "itemized_salt")
                .non_negative()
                .mul_rate_dollars(factor);
            (d, ann_d, ann_salt)
        } else {
            let med_paid = period_money(c, col, "itemized_medical").non_negative();
            let ann_med = (med_paid.mul_rate_dollars(factor)
                - l3.non_negative()
                    .mul_rate_dollars(p2.medical.agi_floor_rate))
            .non_negative();
            let per_med =
                ann_med.mul_rate_dollars(Rate::new(factor.denominator(), factor.numerator()));

            let mfs_div = if fs == FilingStatus::Mfs {
                i128::from(p2.salt.mfs_divisor)
            } else {
                1
            };
            let div_r = Rate::new(1, mfs_div);
            let salt_red = (l3 - p2.salt.threshold(fs))
                .non_negative()
                .mul_rate_dollars(p2.salt.phase_down_rate);
            let salt_cap = (p2.salt.cap - salt_red)
                .max(p2.salt.floor)
                .mul_rate_dollars(div_r);
            let per_salt_cap =
                salt_cap.mul_rate_dollars(Rate::new(factor.denominator(), factor.numerator()));
            let salt_paid = period_money(c, col, "itemized_salt").non_negative();
            let per_salt = salt_paid.min(per_salt_cap);
            let ann_salt = per_salt.mul_rate_dollars(factor);

            let mort_mip = period_money(c, col, "itemized_mortgage_mip").non_negative();
            let ch_cash = period_money(c, col, "itemized_charity_cash").non_negative();
            let ch_noncash = period_money(c, col, "itemized_charity_noncash").non_negative();
            let ann_ch_total = (ch_cash + ch_noncash).mul_rate_dollars(factor);
            let ann_ch_floor = l3
                .non_negative()
                .mul_rate_dollars(p2.charity.agi_floor_rate);
            let per_ch = (ann_ch_total - ann_ch_floor)
                .non_negative()
                .mul_rate_dollars(Rate::new(factor.denominator(), factor.numerator()));
            let item_other = period_money(c, col, "itemized_other").non_negative();

            let d4 = per_med + per_salt + mort_mip + per_ch + item_other;
            (d4, d4.mul_rate_dollars(factor), ann_salt)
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
        let ann_qbi = period_qbi.mul_rate_dollars(factor);
        let qbi_20 = ann_qbi.non_negative().mul_rate_dollars(p.qbi.rate);

        let ann_qual_div = qual_div.mul_rate_dollars(factor);
        let ann_ltcg_pos = ltcg.non_negative().mul_rate_dollars(factor);
        let ann_cap_net = cap_net_raw.mul_rate_dollars(factor);
        let ann_ncg = ann_ltcg_pos.min(ann_cap_net).non_negative();
        let ann_pref_total = ann_qual_div + ann_ncg;

        let ti_before_qbi = (l3 - l8 - l9b).non_negative();
        let ord_ti_before_qbi = (ti_before_qbi - ann_pref_total).non_negative();
        let ti_qbi_cap = ord_ti_before_qbi.mul_rate_dollars(p.qbi.rate);

        if emit_col && box_c && qbi_20 > Money::ZERO && ti_before_qbi > p.qbi.threshold(fs) {
            c.emit_unsupported(
                "Schedule AI annualized taxable income exceeds Form 8995 threshold ($403,500 MFJ / $201,775 MFS / $201,750 Other); Form 8995-A is outside TY2026 core scope",
                vec![format!("us.f2210.sch_ai.l9a.{col}")],
                Some(CITE.into()),
            );
        }

        let is_active_qbi = c.get_bool(&format!("us.f2210.sch_ai.period.{col}.is_active_qbi"))
            || c.get_bool("us.schc.0.materially_participated");
        let l9a = if qbi_20 <= Money::ZERO
            && !(is_active_qbi && ann_qbi >= p.qbi.active_qbi_min_threshold)
        {
            Money::ZERO
        } else if is_active_qbi && ann_qbi >= p.qbi.active_qbi_min_threshold {
            qbi_20.min(ti_qbi_cap).max(p.qbi.active_qbi_min_deduction)
        } else {
            qbi_20.min(ti_qbi_cap)
        };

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
        let niit_excess = (l3 - p.medicare_niit.niit_threshold(fs)).non_negative();
        let niit = ann_nii
            .min(niit_excess)
            .mul_rate_dollars(p.medicare_niit.niit_rate);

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
        let addl_thr = p.medicare_niit.addl_medicare_threshold(fs);
        let w_ex = (ann_med_wages - addl_thr).non_negative();
        let rem_thr = (addl_thr - ann_med_wages).non_negative();
        let se_ex = (ann_se_ne - rem_thr).non_negative();
        let addl_med = (w_ex + se_ex).mul_rate_dollars(p.medicare_niit.addl_medicare_rate);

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
            let tax_cap = l14 + amt.max(tmt - l14);
            let tent_ctc = c.get_money("us.sch8812.l8");
            let ctc_thr = if fs == FilingStatus::Mfj {
                p.child_tax_credit.phaseout_threshold_mfj
            } else {
                p.child_tax_credit.phaseout_threshold_other
            };
            let ctc_red = step_phaseout(
                l3,
                ctc_thr,
                p.child_tax_credit.phaseout_step,
                p.child_tax_credit.phaseout_reduction,
                true,
            );
            let ctc_allowed = (tent_ctc - ctc_red).non_negative().min(tax_cap);
            let rem_tax = (tax_cap - ctc_allowed).non_negative();
            let savers = c
                .get_money("us.f8880.l7")
                .mul_rate_dollars(p.savers_rate(fs, l3))
                .min(rem_tax);
            let rem_tax2 = (rem_tax - savers).non_negative();
            let other_nonref = (c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l5a"))
            .min(rem_tax2);
            let refundable = (-c.get_money("us.f2210.l3")).non_negative();
            ctc_allowed + savers + other_nonref + refundable
        };

        let l19 = (l17 - l18).non_negative();
        let l20 = p4.applicable_pcts[idx];
        let l21 = l19.mul_rate_dollars(l20);
        let l22 = cum_l27;
        let l23 = (l21 - l22).non_negative();
        let l24 = l24_reg;
        let l25 = if idx == 0 {
            Money::ZERO
        } else {
            (out[idx - 1].l26 - out[idx - 1].l27).non_negative()
        };
        let l26 = l24 + l25;
        let l27 = l23.min(l26);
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
