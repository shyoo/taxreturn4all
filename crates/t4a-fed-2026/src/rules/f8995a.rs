//! Form 8995-A — Qualified Business Income Deduction (`IRC § 199A`;
//! `Rev. Proc. 2025-32 § 4.26`; `P.L. 119-21 § 70105`;
//! `irs.dft.f8995a.2026`; `irs.dft.i8995a.2026`).
//!
//! Computes Schedule A (SSTB phase-in), Schedule C (proportional loss netting & carryforward),
//! Parts II–III (W-2 wage / UBIA limitation and phase-in reduction across up to 5 businesses),
//! and Part IV (`l27..l42`, including `§ 199A(i)` $400 active QBI minimum on line 40 and total
//! deduction on line 41 -> `us.f8995.l15`).

use super::{bool_node, money, status};
use crate::Phase7Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_money::{Money, Rate};

const MAX_BIZ: usize = 5;
const TOTAL_BIZ: usize = MAX_BIZ + super::k1::MAX_K1_FORMS;
const CITE: &str = "irs.dft.f8995a.2026, pp. 1-2; irs.dft.i8995a.2026, pp. 2-11; irs.rp-25-32.2025 § 4.26, pp. 21-22; congress.pl119-21.2025 § 70105, pp. 91-92; congress.usc26.2026 § 199A";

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
    biz: [BizEval; MAX_BIZ],
    schc_l6: Money,
    l16: Money,
    l28: Money,
    l29: Money,
    l30: Money,
    l31: Money,
    l32: Money,
    l33: Money,
    l36: Money,
    l37: Money,
    l39: Money,
    l40: Money,
    l41: Money,
    l42: Money,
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
            || !c.get(&format!("{p}.is_active")).is_absent()
    })
}

fn eval_f8995a(c: &EvalContext, emit_diags: bool) -> F8995AEval {
    let p7 = &Phase7Params::load().f8995a;
    let fs = status(c);
    let ti = c.get_money("us.f8995.l11");
    let thresh = p7.threshold(fs);
    let span = p7.phasein_range(fs);
    let above_thresh = ti > thresh;
    let above_ceiling = ti >= thresh + span;
    let in_phasein = above_thresh && !above_ceiling;

    let active = above_thresh || any_explicit_f8995a_inputs(c);
    if !active {
        return F8995AEval::default();
    }

    let uses_agg = c.get_bool("us.f8995a.uses_aggregation");
    let coop_red = c.get_money("us.f8995a.coop_reduction").non_negative();
    let dpad = c.get_money("us.f8995a.dpad_199a_g").non_negative();
    if emit_diags {
        if uses_agg {
            c.emit_unsupported(
                "Schedule B (Form 8995-A) business aggregation is outside TY2026 core scope",
                vec!["us.f8995a.uses_aggregation".into()],
                Some(CITE.into()),
            );
        }
        if coop_red > Money::ZERO || dpad > Money::ZERO {
            c.emit_unsupported(
                "Schedule D (Form 8995-A) agricultural/horticultural cooperative patron reduction and § 199A(g) DPAD are outside TY2026 core scope",
                vec!["us.f8995a.coop_reduction".into(), "us.f8995a.dpad_199a_g".into()],
                Some(CITE.into()),
            );
        }
    }

    let phasein_pct = if in_phasein {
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

    // Step 1: Schedule A (SSTB applicable percentage scaling across Schedule C + Schedule K-1)
    let mut eff_qbi = [Money::ZERO; TOTAL_BIZ];
    let mut eff_w2 = [Money::ZERO; TOTAL_BIZ];
    let mut eff_ubia = [Money::ZERO; TOTAL_BIZ];
    let mut is_active = [false; TOTAL_BIZ];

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

    for i in 0..MAX_BIZ {
        let p = format!("us.f8995a.biz.{i}");
        let raw_qbi = c
            .get(&format!("{p}.qbi_input"))
            .as_money()
            .unwrap_or_else(|| c.get_money(&format!("us.f8995.l1.{i}.c")));
        let is_sstb = c.get_bool(&format!("{p}.is_sstb"));
        let raw_w2 = c.get_money(&format!("{p}.w2_wages")).non_negative();
        let raw_ubia = c.get_money(&format!("{p}.ubia")).non_negative();
        is_active[i] = c.get_bool(&format!("{p}.is_active"))
            || c.get_bool(&format!("us.schc.{i}.materially_participated"))
            || c.get_bool(&format!("us.schc.{i}.active"))
            || c.get_bool(&format!("us.f8995.l1.{i}.is_active"));

        let app_pct = if !is_sstb { Rate::ONE } else { sst_pct };
        eff_qbi[i] = scale_signed(raw_qbi, app_pct);
        eff_w2[i] = raw_w2.mul_rate_dollars(app_pct);
        eff_ubia[i] = raw_ubia.mul_rate_dollars(app_pct);
    }
    for k in 0..super::k1::MAX_K1_FORMS {
        let idx = MAX_BIZ + k;
        let p = format!("us.k1.qbi.{k}");
        let raw_qbi = c.get_money(&format!("{p}.income"));
        let is_sstb = c.get_bool(&format!("{p}.is_sstb"));
        let raw_w2 = c.get_money(&format!("{p}.w2_wages")).non_negative();
        let raw_ubia = c.get_money(&format!("{p}.ubia")).non_negative();
        is_active[idx] = c.get_bool(&format!("{p}.is_active"));

        let app_pct = if !is_sstb { Rate::ONE } else { sst_pct };
        eff_qbi[idx] = scale_signed(raw_qbi, app_pct);
        eff_w2[idx] = raw_w2.mul_rate_dollars(app_pct);
        eff_ubia[idx] = raw_ubia.mul_rate_dollars(app_pct);
    }

    // Step 2: Schedule C (Loss Netting and Carryforward)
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

    let mut adj_qbi = [Money::ZERO; TOTAL_BIZ];
    let schc_l6 = if loss_pool >= total_pos {
        loss_pool - total_pos
    } else {
        for i in 0..TOTAL_BIZ {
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

    // Step 3: Parts II & III per business
    let mut biz = [BizEval::default(); MAX_BIZ];
    let mut l16 = Money::ZERO;
    for i in 0..TOTAL_BIZ {
        let q = adj_qbi[i];
        if q <= Money::ZERO {
            continue;
        }
        let l3 = q.mul_rate_dollars(p7.qbi_rate);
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
            let l5 = l4.mul_rate_dollars(p7.w2_only_rate);
            let l6 = l4.mul_rate_dollars(p7.w2_mixed_rate);
            let l7 = eff_ubia[i];
            let l8 = l7.mul_rate_dollars(p7.ubia_rate);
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
        if i < MAX_BIZ {
            biz[i] = entry;
        }
    }

    // Step 4: Part IV (lines 27..42)
    let l28 = c.get("us.f8995a.reit_ptp").as_money().unwrap_or_else(|| {
        c.get_money("us.qbi.reit_ptp") + c.get_money("us.k1.total_reit_dividends")
    });
    let reit_prior = c
        .get("us.f8995a.reit_prior_loss")
        .as_money()
        .unwrap_or_else(|| c.get_money("us.f8995.l8"))
        .abs();
    let l29 = -reit_prior;
    let net_reit = l28 + l29;
    let l30 = net_reit.non_negative();
    let l31 = l30.mul_rate_dollars(p7.qbi_rate);
    let l32 = l16 + l31;
    let l33 = ti;
    let l36 = c.get_money("us.f8995.l14");
    let l37 = l32.min(l36);
    let l39 = l37;

    let active_qbi_sum: Money = (0..TOTAL_BIZ)
        .filter(|&i| is_active[i])
        .map(|i| adj_qbi[i])
        .sum();
    let l40 = if active_qbi_sum >= p7.active_qbi_min_threshold {
        p7.active_qbi_min_deduction
    } else {
        Money::ZERO
    };
    let l41 = l39.max(l40);
    let l42 = (-net_reit).non_negative();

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
        l36,
        l37,
        l39,
        l40,
        l41,
        l42,
    }
}

/// Registers Form 8995-A inputs and derived nodes (`us.f8995a.*`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        (
            "us.f8995a.prior_loss",
            "Schedule C (Form 8995-A) line 2: Prior-year qualified business net loss carryforward",
        ),
        (
            "us.f8995a.reit_ptp",
            "Form 8995-A line 28: Qualified REIT dividends and PTP income or (loss)",
        ),
        (
            "us.f8995a.reit_prior_loss",
            "Form 8995-A line 29: Qualified REIT dividends and PTP (loss) carryforward from prior years",
        ),
        (
            "us.f8995a.uses_aggregation",
            "Schedule B (Form 8995-A): Electing to aggregate multiple trades or businesses",
        ),
        (
            "us.f8995a.coop_reduction",
            "Form 8995-A line 14: Schedule D cooperative patron reduction",
        ),
        (
            "us.f8995a.dpad_199a_g",
            "Form 8995-A line 38: DPAD under IRC § 199A(g)",
        ),
    ] {
        g.register_input(id, label);
    }

    for i in 0..MAX_BIZ {
        let p = format!("us.f8995a.biz.{i}");
        let n = i + 1;
        for (suffix, label) in [
            ("qbi_input", format!("Business {n} QBI before Schedule A/C")),
            (
                "is_sstb",
                format!("Business {n} is a specified service trade or business (SSTB)"),
            ),
            (
                "w2_wages",
                format!("Business {n} allocable W-2 wages (Form 8995-A line 4)"),
            ),
            (
                "ubia",
                format!("Business {n} allocable UBIA of qualified property (Form 8995-A line 7)"),
            ),
            (
                "is_active",
                format!("Business {n} material participation (§ 469(h)) for $400 active QBI min"),
            ),
        ] {
            g.register_input(format!("{p}.{suffix}"), label);
        }
    }

    let mut deps: Vec<String> = vec![
        "us.filing_status".into(),
        "us.f8995.l11".into(),
        "us.f8995.l12".into(),
        "us.f8995.l13".into(),
        "us.f8995.l14".into(),
        "us.f8995.l3".into(),
        "us.f8995.l8".into(),
        "us.qbi.reit_ptp".into(),
        "us.f8995a.prior_loss".into(),
        "us.f8995a.reit_ptp".into(),
        "us.f8995a.reit_prior_loss".into(),
        "us.f8995a.uses_aggregation".into(),
        "us.f8995a.coop_reduction".into(),
        "us.f8995a.dpad_199a_g".into(),
    ];
    for i in 0..MAX_BIZ {
        deps.push(format!("us.f8995.l1.{i}.c"));
        deps.push(format!("us.f8995.l1.{i}.is_active"));
        deps.push(format!("us.schc.{i}.materially_participated"));
        deps.push(format!("us.schc.{i}.active"));
        for suffix in ["qbi_input", "is_sstb", "w2_wages", "ubia", "is_active"] {
            deps.push(format!("us.f8995a.biz.{i}.{suffix}"));
        }
    }
    for k in 0..super::k1::MAX_K1_FORMS {
        for suffix in ["income", "w2_wages", "ubia", "is_sstb", "is_active"] {
            deps.push(format!("us.k1.qbi.{k}.{suffix}"));
        }
    }
    deps.push("us.k1.total_reit_dividends".into());
    let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

    bool_node(
        g,
        "us.f8995a.active",
        "Form 8995-A required / active",
        "True when taxable income exceeds threshold or explicit Form 8995-A inputs apply",
        CITE,
        &dep_refs,
        |c| eval_f8995a(c, false).active,
    )?;

    for i in 0..MAX_BIZ {
        let p = format!("us.f8995a.biz.{i}");
        macro_rules! biz_line {
            ($line:expr, $field:ident, $desc:expr) => {
                money(
                    g,
                    &format!("{p}.{}", $line),
                    &format!("Form 8995-A business {} {}", i + 1, $line),
                    $desc,
                    CITE,
                    &dep_refs,
                    move |c| eval_f8995a(c, false).biz[i].$field,
                )?;
            };
        }
        biz_line!("l2", l2, "Adjusted QBI after Schedule A & Schedule C");
        biz_line!("l3", l3, "20% of adjusted QBI");
        biz_line!("l4", l4, "Allocable W-2 wages after Schedule A / C");
        biz_line!("l5", l5, "50% of W-2 wages");
        biz_line!("l6", l6, "25% of W-2 wages");
        biz_line!("l7", l7, "Allocable UBIA of qualified property");
        biz_line!("l8", l8, "2.5% of UBIA");
        biz_line!("l9", l9, "25% W-2 wages plus 2.5% UBIA");
        biz_line!(
            "l10",
            l10,
            "Greater of 50% W-2 wages or 25% W-2 + 2.5% UBIA"
        );
        biz_line!(
            "l11",
            l11,
            "W-2 wage and UBIA limitation: min(line 3, line 10)"
        );
        biz_line!("l12", l12, "Phased-in reduction from Part III line 26");
        biz_line!("l13", l13, "QBI deduction before patron reduction");
        biz_line!("l15", l15, "Qualified business income component");
    }

    macro_rules! summary_line {
        ($id:expr, $title:expr, $desc:expr, $field:ident, $emit:expr) => {
            money(g, $id, $title, $desc, CITE, &dep_refs, |c| {
                eval_f8995a(c, $emit).$field
            })?;
        };
    }

    summary_line!(
        "us.f8995a.schc_l6_carryforward",
        "Schedule C (Form 8995-A) line 6: QBI net loss carryforward to 2027",
        "Unabsorbed current/prior QBI losses after netting positive business QBI",
        schc_l6,
        false
    );
    summary_line!(
        "us.f8995a.l16",
        "Form 8995-A line 16: Total QBI component",
        "Sum of business lines 15",
        l16,
        false
    );
    summary_line!(
        "us.f8995a.l28",
        "Form 8995-A line 28: Net REIT/PTP income or (loss)",
        "Qualified REIT dividends and PTP income or (loss)",
        l28,
        false
    );
    summary_line!(
        "us.f8995a.l29",
        "Form 8995-A line 29: Prior REIT/PTP loss carryforward",
        "Prior-year REIT/PTP loss carryforward",
        l29,
        false
    );
    summary_line!(
        "us.f8995a.l30",
        "Form 8995-A line 30: Total REIT/PTP income",
        "max(0, line 28 + line 29)",
        l30,
        false
    );
    summary_line!(
        "us.f8995a.l31",
        "Form 8995-A line 31: REIT/PTP component",
        "20% of line 30",
        l31,
        false
    );
    summary_line!(
        "us.f8995a.l32",
        "Form 8995-A line 32: QBI deduction before income limit",
        "Line 27 + line 31",
        l32,
        false
    );
    summary_line!(
        "us.f8995a.l33",
        "Form 8995-A line 33: Taxable income before QBI deduction",
        "Pre-QBI taxable income",
        l33,
        false
    );
    summary_line!(
        "us.f8995a.l36",
        "Form 8995-A line 36: Income limitation",
        "20% of ordinary taxable income (line 33 - line 34)",
        l36,
        false
    );
    summary_line!(
        "us.f8995a.l37",
        "Form 8995-A line 37: QBI deduction before DPAD",
        "min(line 32, line 36)",
        l37,
        false
    );
    summary_line!(
        "us.f8995a.l39",
        "Form 8995-A line 39: Pre-minimum QBI deduction",
        "Line 37 + line 38",
        l39,
        false
    );
    summary_line!(
        "us.f8995a.l40",
        "Form 8995-A line 40: Minimum active QBI deduction",
        "$400 when aggregate active qualified business income >= $1,000 (§ 199A(i))",
        l40,
        false
    );
    summary_line!(
        "us.f8995a.l41",
        "Form 8995-A line 41: Total qualified business income deduction",
        "max(line 39, line 40) (-> Form 1040 line 13a via us.f8995.l15)",
        l41,
        true
    );
    summary_line!(
        "us.f8995a.l42",
        "Form 8995-A line 42: REIT/PTP loss carryforward to 2027",
        "max(0, -(line 28 + line 29))",
        l42,
        false
    );

    Ok(())
}
