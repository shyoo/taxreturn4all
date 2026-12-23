//! Form 8995-A — Qualified Business Income Deduction (TY2025; `IRC § 199A`;
//! `Rev. Proc. 2024-40 §2.27`; `irs.i8995a.2025` pp. 1–7).
//!
//! Computes Schedule A (SSTB phase-in reduction), Schedule C (proportional loss netting and
//! carryforward), Parts II–III (W-2 wage / UBIA limitation and phase-in reduction across up to
//! 5 Schedule C businesses), and Part IV (`l28..l40`, including Form 1099-DIV Box 5 qualified
//! REIT dividends, which are NOT subject to the W-2/UBIA cap). Feeds `us.f8995.l15` -> Form
//! 1040 Line 13a.
//!
//! Authorized TY2025 exception: owner approved implementing real TY2025 Form 8995-A rather than
//! leaving high-income Schedule C / REIT taxpayers blocked at `unsupported.qbi.form_8995a`.

use super::{money, node, status};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

const MAX_BIZ: usize = 5;
const MAX_K1: usize = super::k1::MAX_K1_FORMS;
const MAX_SLOTS: usize = MAX_BIZ + MAX_K1;
const CITE: &str = "irs.i8995a.2025 pp.1-7; Rev. Proc. 2024-40 §2.27 (p.15); IRC §199A";

#[derive(Clone, Copy, Default)]
struct BizEval {
    l2: Money,
    l3: Money,
    l4: Money,
    l5: Money,
    l6: Money,
    l7: Money,
    l8: Money,
    l9: Money,
    l10: Money,
    l11: Money,
    l12: Money,
    l13: Money,
    l15: Money,
}

#[derive(Clone, Copy, Default)]
struct F8995AEval {
    active: bool,
    biz: [BizEval; MAX_SLOTS],
    schc_l6: Money,
    l16: Money,
    l28: Money,
    l29: Money,
    l30: Money,
    l31: Money,
    l32: Money,
    l33: Money,
    l34: Money,
    l35: Money,
    l36: Money,
    l37: Money,
    l39: Money,
    l40: Money,
}

fn scale_signed(amount: Money, rate: Rate) -> Money {
    if rate == Rate::ONE {
        amount
    } else if rate == Rate::ZERO {
        Money::ZERO
    } else if amount < Money::ZERO {
        -((-amount).mul_rate_dollars(rate))
    } else {
        amount.mul_rate_dollars(rate)
    }
}

fn any_explicit_f8995a_inputs(c: &EvalContext) -> bool {
    if c.get_bool("us.f8995a.uses_aggregation")
        || c.get_money("us.f8995a.coop_reduction") > Money::ZERO
        || c.get_money("us.f8995a.dpad_199a_g") > Money::ZERO
        || !c.get("us.f8995a.prior_loss").is_absent()
        || !c.get("us.f8995a.reit_ptp").is_absent()
        || !c.get("us.f8995a.reit_prior_loss").is_absent()
    {
        return true;
    }
    (0..MAX_BIZ).any(|i| {
        let p = format!("us.f8995a.biz.{i}");
        !c.get(&format!("{p}.qbi_input")).is_absent()
            || !c.get(&format!("{p}.is_sstb")).is_absent()
            || !c.get(&format!("{p}.w2_wages")).is_absent()
            || !c.get(&format!("{p}.ubia")).is_absent()
    })
}

fn has_qbi_or_reit_activity(c: &EvalContext) -> bool {
    if c.get_money("us.f8995.l3") != Money::ZERO
        || c.get_money("us.f8995.l6") != Money::ZERO
        || c.get_money("us.f8995.l7") != Money::ZERO
        || c.get_money("us.f8995.l10") > Money::ZERO
    {
        return true;
    }
    (0..MAX_BIZ).any(|i| c.get_money(&format!("us.f8995.l1.{i}.c")) != Money::ZERO)
        || (0..MAX_K1).any(|k| c.get_money(&format!("us.k1.qbi.{k}.income")) != Money::ZERO)
}

fn eval_f8995a(c: &EvalContext, emit_diags: bool) -> F8995AEval {
    let params = &Params::load().qbi;
    let fs = status(c);
    let ti = c.get_money("us.f8995.l11");
    let thresh = *params.threshold.get(fs);
    let ceiling = *params.phase_in_end.get(fs);
    let span = (ceiling - thresh).non_negative();
    let above_thresh = ti > thresh;
    let above_ceiling = ti >= ceiling;
    let in_phasein = above_thresh && !above_ceiling;

    let active = (above_thresh && has_qbi_or_reit_activity(c)) || any_explicit_f8995a_inputs(c);
    if !active {
        return F8995AEval::default();
    }

    let uses_agg = c.get_bool("us.f8995a.uses_aggregation");
    let coop_patron = c.get_bool("us.qbi.coop_patron");
    let coop_red = c.get_money("us.f8995a.coop_reduction").non_negative();
    let dpad = c.get_money("us.f8995a.dpad_199a_g").non_negative();
    if emit_diags {
        if uses_agg {
            c.emit_unsupported(
                "Schedule B (Form 8995-A) business aggregation is outside TY2025 core scope",
                vec!["us.f8995a.uses_aggregation".into()],
                Some(CITE.into()),
            );
        }
        if coop_patron || coop_red > Money::ZERO || dpad > Money::ZERO {
            c.emit_unsupported(
                "Schedule D (Form 8995-A) cooperative patron reduction and § 199A(g) DPAD are outside TY2025 core scope",
                vec![
                    "us.qbi.coop_patron".into(),
                    "us.f8995a.coop_reduction".into(),
                    "us.f8995a.dpad_199a_g".into(),
                ],
                Some(CITE.into()),
            );
        }
    }

    let qbi_rate = params.rate; // 20%
    let w2_only_rate = Rate::percent("50").expect("50%");
    let w2_mixed_rate = Rate::percent("25").expect("25%");
    let ubia_rate = Rate::percent("2.5").expect("2.5%");

    let phasein_pct = if in_phasein && span > Money::ZERO {
        (ti - thresh)
            .ratio(span)
            .unwrap_or(Rate::ZERO)
            .round_places(4)
            .clamp_unit()
    } else if above_ceiling {
        Rate::ONE
    } else {
        Rate::ZERO
    };

    // Schedule A: SSTB applicable percentage scaling across up to 5 Schedule C businesses.
    let sst_pct = if !above_thresh {
        Rate::ONE
    } else if above_ceiling {
        Rate::ZERO
    } else {
        Rate::new(
            phasein_pct.denominator() - phasein_pct.numerator(),
            phasein_pct.denominator(),
        )
        .clamp_unit()
    };

    let mut eff_qbi = [Money::ZERO; MAX_SLOTS];
    let mut eff_w2 = [Money::ZERO; MAX_SLOTS];
    let mut eff_ubia = [Money::ZERO; MAX_SLOTS];

    for i in 0..MAX_BIZ {
        let p = format!("us.f8995a.biz.{i}");
        let raw_qbi = c
            .get(&format!("{p}.qbi_input"))
            .as_money()
            .unwrap_or_else(|| c.get_money(&format!("us.f8995.l1.{i}.c")));
        let is_sstb = c.get_bool(&format!("{p}.is_sstb"));
        let raw_w2 = c
            .get(&format!("{p}.w2_wages"))
            .as_money()
            .unwrap_or_else(|| c.get_money(&format!("us.schc.{i}.l26")))
            .non_negative();
        let raw_ubia = c.get_money(&format!("{p}.ubia")).non_negative();

        let app_pct = if !is_sstb { Rate::ONE } else { sst_pct };
        eff_qbi[i] = scale_signed(raw_qbi, app_pct);
        eff_w2[i] = raw_w2.mul_rate_dollars(app_pct);
        eff_ubia[i] = raw_ubia.mul_rate_dollars(app_pct);
    }
    for k in 0..MAX_K1 {
        let idx = MAX_BIZ + k;
        let p = format!("us.k1.qbi.{k}");
        let raw_qbi = c.get_money(&format!("{p}.income"));
        let is_sstb = c.get_bool(&format!("{p}.is_sstb"));
        let raw_w2 = c.get_money(&format!("{p}.w2_wages")).non_negative();
        let raw_ubia = c.get_money(&format!("{p}.ubia")).non_negative();

        let app_pct = if !is_sstb { Rate::ONE } else { sst_pct };
        eff_qbi[idx] = scale_signed(raw_qbi, app_pct);
        eff_w2[idx] = raw_w2.mul_rate_dollars(app_pct);
        eff_ubia[idx] = raw_ubia.mul_rate_dollars(app_pct);
    }

    // Schedule C: Proportional loss netting and carryforward.
    let prior_loss = c
        .get("us.f8995a.prior_loss")
        .as_money()
        .unwrap_or_else(|| c.get_money("us.f8995.l3"))
        .abs();
    let curr_losses: Money = eff_qbi
        .iter()
        .copied()
        .filter(|&q| q < Money::ZERO)
        .map(|q| -q)
        .sum();
    let loss_pool = prior_loss + curr_losses;
    let total_pos: Money = eff_qbi.iter().copied().filter(|&q| q > Money::ZERO).sum();

    let mut adj_qbi = [Money::ZERO; MAX_SLOTS];
    let schc_l6 = if loss_pool >= total_pos {
        loss_pool - total_pos
    } else {
        for i in 0..MAX_SLOTS {
            if eff_qbi[i] > Money::ZERO {
                if loss_pool > Money::ZERO {
                    let share = eff_qbi[i].ratio(total_pos).unwrap_or(Rate::ZERO);
                    let reduction = loss_pool.mul_rate_dollars(share);
                    adj_qbi[i] = (eff_qbi[i] - reduction).non_negative();
                } else {
                    adj_qbi[i] = eff_qbi[i];
                }
            }
        }
        Money::ZERO
    };

    // Parts II & III per business (Schedule C + Schedule K-1 slots).
    let mut biz = [BizEval::default(); MAX_SLOTS];
    let mut l16 = Money::ZERO;
    for i in 0..MAX_SLOTS {
        let q = adj_qbi[i];
        if q <= Money::ZERO {
            continue;
        }
        let l3 = q.mul_rate_dollars(qbi_rate);
        let entry = if !above_thresh {
            BizEval {
                l2: q,
                l3,
                l4: eff_w2[i],
                l7: eff_ubia[i],
                l13: l3,
                l15: l3,
                ..BizEval::default()
            }
        } else {
            let l4 = eff_w2[i];
            let l5 = l4.mul_rate_dollars(w2_only_rate);
            let l6 = l4.mul_rate_dollars(w2_mixed_rate);
            let l7 = eff_ubia[i];
            let l8 = l7.mul_rate_dollars(ubia_rate);
            let l9 = l6 + l8;
            let l10 = l5.max(l9);
            let l11 = l3.min(l10);
            let l12 = if in_phasein && l10 < l3 {
                let l19 = l3 - l10;
                let l25 = l19.mul_rate_dollars(phasein_pct);
                (l3 - l25).non_negative()
            } else {
                Money::ZERO
            };
            let l13 = l11.max(l12);
            let l15 = l13;
            BizEval {
                l2: q,
                l3,
                l4,
                l5,
                l6,
                l7,
                l8,
                l9,
                l10,
                l11,
                l12,
                l13,
                l15,
            }
        };
        l16 += entry.l15;
        biz[i] = entry;
    }

    // Part IV (2025 Form 8995-A lines 28–40; no $400 active minimum in TY2025).
    let l28 = c
        .get("us.f8995a.reit_ptp")
        .as_money()
        .unwrap_or_else(|| c.get_money("us.f8995.l6"));
    let reit_prior = c
        .get("us.f8995a.reit_prior_loss")
        .as_money()
        .unwrap_or_else(|| c.get_money("us.f8995.l7"))
        .abs();
    let l29 = -reit_prior;
    let net_reit = l28 + l29;
    let l30 = net_reit.non_negative();
    let l31 = l30.mul_rate_dollars(qbi_rate);
    let l32 = l16 + l31;
    let l33 = ti;
    let l34 = c.get_money("us.f8995.l12");
    let l35 = (l33 - l34).non_negative();
    let l36 = c.get_money("us.f8995.l14");
    let l37 = l32.min(l36);
    let l39 = l37;
    let l40 = (-net_reit).non_negative();

    F8995AEval {
        active: true,
        biz,
        schc_l6,
        l16,
        l28,
        l29,
        l30,
        l31,
        l32,
        l33,
        l34,
        l35,
        l36,
        l37,
        l39,
        l40,
    }
}

/// Registers TY2025 Form 8995-A inputs and derived nodes (`us.f8995a.*`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps: Vec<String> = vec![
        "us.filing_status".into(),
        "us.qbi.coop_patron".into(),
        "us.f8995.l3".into(),
        "us.f8995.l6".into(),
        "us.f8995.l7".into(),
        "us.f8995.l10".into(),
        "us.f8995.l11".into(),
        "us.f8995.l12".into(),
        "us.f8995.l14".into(),
        "us.f8995a.prior_loss".into(),
        "us.f8995a.reit_ptp".into(),
        "us.f8995a.reit_prior_loss".into(),
        "us.f8995a.uses_aggregation".into(),
        "us.f8995a.coop_reduction".into(),
        "us.f8995a.dpad_199a_g".into(),
    ];
    for i in 0..MAX_BIZ {
        deps.push(format!("us.f8995.l1.{i}.c"));
        deps.push(format!("us.schc.{i}.l26"));
        for suffix in ["qbi_input", "is_sstb", "w2_wages", "ubia"] {
            deps.push(format!("us.f8995a.biz.{i}.{suffix}"));
        }
    }
    for k in 0..MAX_K1 {
        for suffix in ["income", "w2_wages", "ubia", "is_sstb"] {
            deps.push(format!("us.k1.qbi.{k}.{suffix}"));
        }
    }
    let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

    node(
        g,
        "us.f8995a.active",
        "Form 8995-A required",
        "Taxable income before QBI exceeds threshold with QBI/REIT activity, or explicit Form 8995-A inputs supplied",
        CITE,
        &dep_refs,
        |c| Value::Bool(eval_f8995a(c, false).active),
    )?;

    for i in 0..MAX_BIZ {
        let p = format!("us.f8995a.biz.{i}");
        macro_rules! biz_line {
            ($suffix:expr, $label:expr, $field:ident) => {
                money(
                    g,
                    &format!("{p}.{}", $suffix),
                    $label,
                    concat!("Form 8995-A per-business ", stringify!($field)),
                    CITE,
                    &dep_refs,
                    move |c| eval_f8995a(c, false).biz[i].$field,
                )?;
            };
        }
        biz_line!("l2", "Qualified business income (adjusted)", l2);
        biz_line!("l3", "QBI x 20%", l3);
        biz_line!("l4", "W-2 wages paid", l4);
        biz_line!("l5", "50% of W-2 wages", l5);
        biz_line!("l6", "25% of W-2 wages", l6);
        biz_line!("l7", "UBIA of qualified property", l7);
        biz_line!("l8", "2.5% of UBIA", l8);
        biz_line!("l9", "25% of W-2 wages + 2.5% of UBIA", l9);
        biz_line!("l10", "W-2 wage / UBIA limit", l10);
        biz_line!("l11", "Lesser of QBI x 20% or W-2/UBIA limit", l11);
        biz_line!("l12", "Phase-in reduction result (Part III)", l12);
        biz_line!("l13", "Allowed QBI component before patron reduction", l13);
        biz_line!("l15", "Allowed QBI component for business", l15);
    }

    macro_rules! summary_line {
        ($id:expr, $label:expr, $formula:expr, $field:ident, $emit:expr) => {
            money(g, $id, $label, $formula, CITE, &dep_refs, |c| {
                eval_f8995a(c, $emit).$field
            })?;
        };
    }

    summary_line!(
        "us.f8995a.schc_l6_carryforward",
        "Schedule C (Form 8995-A) Line 6: QBI net loss carryforward",
        "max(0, loss pool - positive QBI)",
        schc_l6,
        false
    );
    summary_line!(
        "us.f8995a.l16",
        "Form 8995-A Line 16: Total QBI component",
        "Sum of per-business Line 15",
        l16,
        false
    );
    summary_line!(
        "us.f8995a.l28",
        "Form 8995-A Line 28: Qualified REIT dividends and PTP income or (loss)",
        "1099-DIV Box 5 or explicit REIT/PTP input",
        l28,
        false
    );
    summary_line!(
        "us.f8995a.l29",
        "Form 8995-A Line 29: Qualified REIT/PTP (loss) carryforward",
        "Prior-year REIT/PTP loss carryforward (<= 0)",
        l29,
        false
    );
    summary_line!(
        "us.f8995a.l30",
        "Form 8995-A Line 30: Total qualified REIT dividends and PTP income",
        "max(0, Line 28 + Line 29)",
        l30,
        false
    );
    summary_line!(
        "us.f8995a.l31",
        "Form 8995-A Line 31: REIT and PTP component",
        "Line 30 x 20%",
        l31,
        false
    );
    summary_line!(
        "us.f8995a.l32",
        "Form 8995-A Line 32: QBI deduction before income limitation",
        "Line 16 + Line 31",
        l32,
        false
    );
    summary_line!(
        "us.f8995a.l33",
        "Form 8995-A Line 33: Taxable income before QBI deduction",
        "Form 1040 Line 11a - Line 12e - Line 13b",
        l33,
        false
    );
    summary_line!(
        "us.f8995a.l34",
        "Form 8995-A Line 34: Net capital gain increased by qualified dividends",
        "Form 1040 Line 3a + net capital gain",
        l34,
        false
    );
    summary_line!(
        "us.f8995a.l35",
        "Form 8995-A Line 35: Taxable income less net capital gain",
        "max(0, Line 33 - Line 34)",
        l35,
        false
    );
    summary_line!(
        "us.f8995a.l36",
        "Form 8995-A Line 36: Income limitation",
        "Line 35 x 20%",
        l36,
        false
    );
    summary_line!(
        "us.f8995a.l37",
        "Form 8995-A Line 37: Qualified business income deduction before §199A(g)",
        "min(Line 32, Line 36)",
        l37,
        false
    );
    summary_line!(
        "us.f8995a.l39",
        "Form 8995-A Line 39: Total qualified business income deduction",
        "Line 37 (feeds Form 1040 Line 13a)",
        l39,
        true
    );
    summary_line!(
        "us.f8995a.l40",
        "Form 8995-A Line 40: REIT/PTP loss carryforward to next year",
        "max(0, -(Line 28 + Line 29))",
        l40,
        false
    );

    Ok(())
}
