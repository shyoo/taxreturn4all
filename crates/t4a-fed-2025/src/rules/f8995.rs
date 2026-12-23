//! Form 8995: Qualified Business Income Deduction Simplified Computation — TY2025
use super::*;

const C: &str = "Form 8995 (2025) lines 1-17; i8995 (2025) pp.1-6; Rev. Proc. 2024-40 §2.27";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for n in 0..5 {
        register_business_qbi(g, n)?;
    }

    // Line 2: Total qualified business income or (loss)
    money(
        g,
        "us.f8995.l2",
        "Total qualified business income or loss",
        "Sum of line 1 column (c) for all businesses plus Schedule K-1 QBI income",
        C,
        &[
            "us.f8995.l1.0.c",
            "us.f8995.l1.1.c",
            "us.f8995.l1.2.c",
            "us.f8995.l1.3.c",
            "us.f8995.l1.4.c",
            "us.k1.qbi.0.income",
            "us.k1.qbi.1.income",
            "us.k1.qbi.2.income",
            "us.k1.qbi.3.income",
            "us.k1.qbi.4.income",
        ],
        |c| {
            let schc_sum: Money = (0..5)
                .map(|n| c.get_money(&format!("us.f8995.l1.{n}.c")))
                .sum();
            let k1_sum: Money = (0..super::k1::MAX_K1_FORMS)
                .map(|k| c.get_money(&format!("us.k1.qbi.{k}.income")))
                .sum();
            schc_sum + k1_sum
        },
    )?;

    // Line 3: Qualified business net (loss) carryforward from the prior year
    money(
        g,
        "us.f8995.l3",
        "Prior year qualified business loss carryforward",
        "us.qbi.prior_loss_carryforward (≤ 0)",
        C,
        &["us.qbi.prior_loss_carryforward"],
        |c| -c.get_money("us.qbi.prior_loss_carryforward").abs(),
    )?;

    // Line 4: Total qualified business income (max(0, line 2 + line 3))
    money(
        g,
        "us.f8995.l4",
        "Total qualified business income",
        "max(0, Line 2 + Line 3)",
        C,
        &["us.f8995.l2", "us.f8995.l3"],
        |c| (c.get_money("us.f8995.l2") + c.get_money("us.f8995.l3")).non_negative(),
    )?;

    // Line 5: Qualified business income component (line 4 * 20%)
    money(
        g,
        "us.f8995.l5",
        "Qualified business income component",
        "Line 4 * 20%",
        C,
        &["us.f8995.l4"],
        |c| {
            let l4 = c.get_money("us.f8995.l4");
            let rate = Params::load().qbi.rate; // 20%
            l4.mul_rate(rate)
        },
    )?;

    // Line 6: Qualified REIT dividends and PTP income or (loss)
    money(
        g,
        "us.f8995.l6",
        "Qualified REIT dividends",
        "Sum of 1099-DIV box 5 plus Schedule K-1 qualified REIT dividends",
        C,
        &["us.1099-div.*.box5", "us.k1.total_reit_dividends"],
        |c| c.sum_money("us.1099-div.*.box5") + c.get_money("us.k1.total_reit_dividends"),
    )?;

    // Line 7: Prior year REIT/PTP loss carryforward
    money(
        g,
        "us.f8995.l7",
        "Prior year REIT/PTP loss carryforward",
        "us.qbi.prior_reit_ptp_carryforward (≤ 0)",
        C,
        &["us.qbi.prior_reit_ptp_carryforward"],
        |c| -c.get_money("us.qbi.prior_reit_ptp_carryforward").abs(),
    )?;

    // Line 8: Total qualified REIT dividends and PTP income (max(0, line 6 + line 7))
    money(
        g,
        "us.f8995.l8",
        "Total qualified REIT dividends and PTP income",
        "max(0, Line 6 + Line 7)",
        C,
        &["us.f8995.l6", "us.f8995.l7"],
        |c| (c.get_money("us.f8995.l6") + c.get_money("us.f8995.l7")).non_negative(),
    )?;

    // Line 9: REIT and PTP component (line 8 * 20%)
    money(
        g,
        "us.f8995.l9",
        "REIT and PTP component",
        "Line 8 * 20%",
        C,
        &["us.f8995.l8"],
        |c| {
            let l8 = c.get_money("us.f8995.l8");
            let rate = Params::load().qbi.rate; // 20%
            l8.mul_rate(rate)
        },
    )?;

    // Line 10: QBI deduction before income limitation (line 5 + line 9)
    money(
        g,
        "us.f8995.l10",
        "QBI deduction before income limitation",
        "Line 5 + Line 9",
        C,
        &["us.f8995.l5", "us.f8995.l9"],
        |c| c.get_money("us.f8995.l5") + c.get_money("us.f8995.l9"),
    )?;

    // Line 11: Taxable income before QBI deduction
    money(
        g,
        "us.f8995.l11",
        "Taxable income before QBI deduction",
        "Form 1040 line 11a - line 12e - line 13b",
        C,
        &["us.f1040.l11a", "us.f1040.l12e", "us.f1040.l13b"],
        |c| {
            let l11a = c.get_money("us.f1040.l11a");
            let l12e = c.get_money("us.f1040.l12e");
            let l13b = c.get_money("us.f1040.l13b");
            (l11a - l12e - l13b).non_negative()
        },
    )?;

    // Line 12: Net capital gain increased by qualified dividends
    money(
        g,
        "us.f8995.l12",
        "Net capital gain increased by qualified dividends",
        "Form 1040 line 3a + net capital gain",
        C,
        &["us.f1040.l3a", "us.f1040.l7a", "us.schd.l15", "us.schd.l16"],
        |c| {
            let qualified_div = c.get_money("us.f1040.l3a");
            let schd_16 = c.get_money("us.schd.l16");
            let net_cg = if !schd_16.is_zero() || !c.get("us.schd.l16").is_absent() {
                let schd_15 = c.get_money("us.schd.l15");
                schd_15.min(schd_16).non_negative()
            } else {
                c.get_money("us.f1040.l7a").non_negative()
            };
            qualified_div + net_cg
        },
    )?;

    // Line 13: Subtract line 12 from line 11
    money(
        g,
        "us.f8995.l13",
        "Taxable income less net capital gain",
        "max(0, Line 11 - Line 12)",
        C,
        &["us.f8995.l11", "us.f8995.l12"],
        |c| (c.get_money("us.f8995.l11") - c.get_money("us.f8995.l12")).non_negative(),
    )?;

    // Line 14: Income limitation (line 13 * 20%)
    money(
        g,
        "us.f8995.l14",
        "QBI income limitation",
        "Line 13 * 20%",
        C,
        &["us.f8995.l13"],
        |c| {
            let l13 = c.get_money("us.f8995.l13");
            let rate = Params::load().qbi.rate; // 20%
            l13.mul_rate(rate)
        },
    )?;

    // Line 15: Qualified business income deduction (min(line 10, line 14))
    money(
        g,
        "us.f8995.l15",
        "Qualified business income deduction",
        "min(Line 10, Line 14)",
        C,
        &[
            "us.filing_status",
            "us.f8995.l10",
            "us.f8995.l11",
            "us.f8995.l14",
            "us.qbi.coop_patron",
            "us.f8995a.active",
            "us.f8995a.l39",
        ],
        |c| {
            if c.get_bool("us.f8995a.active") {
                return c.get_money("us.f8995a.l39");
            }
            let l10 = c.get_money("us.f8995.l10");
            if l10.is_zero() {
                return Money::ZERO;
            }
            if c.get_bool("us.qbi.coop_patron") {
                unsupported(c, "us.qbi.coop_patron", C);
                return Money::ZERO;
            }
            l10.min(c.get_money("us.f8995.l14"))
        },
    )?;

    // Line 16: Total qualified business loss carryforward
    money(
        g,
        "us.f8995.l16",
        "Total qualified business loss carryforward",
        "min(0, Line 2 + Line 3)",
        C,
        &["us.f8995.l2", "us.f8995.l3"],
        |c| {
            let comb = c.get_money("us.f8995.l2") + c.get_money("us.f8995.l3");
            if comb < Money::ZERO {
                comb
            } else {
                Money::ZERO
            }
        },
    )?;

    // Line 17: Total REIT/PTP loss carryforward
    money(
        g,
        "us.f8995.l17",
        "Total REIT/PTP loss carryforward",
        "min(0, Line 6 + Line 7)",
        C,
        &["us.f8995.l6", "us.f8995.l7"],
        |c| {
            let comb = c.get_money("us.f8995.l6") + c.get_money("us.f8995.l7");
            if comb < Money::ZERO {
                comb
            } else {
                Money::ZERO
            }
        },
    )?;

    Ok(())
}

fn register_business_qbi(g: &mut Graph, n: usize) -> Result<(), GraphError> {
    let p = format!("us.schc.{n}");

    money(
        g,
        &format!("us.f8995.l1.{n}.c"),
        "Qualified business income or loss for this business",
        "Schedule C net profit minus attributable SE tax and retirement/health deductions",
        C,
        &[
            &format!("{p}.l31"),
            &format!("{p}.qbi_adjustments"),
            &format!("{p}.suspended_losses"),
            "us.sch1.l15",
            "us.sch1.l16",
            "us.sch1.l17",
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
        ],
        {
            let p = p.clone();
            move |c| {
                if c.get_bool(&format!("{p}.suspended_losses")) {
                    unsupported(c, "unsupported.qbi.suspended_losses", C);
                }

                let l31 = c.get_money(&format!("{p}.l31"));
                if l31.is_zero() && c.get(&format!("{p}.l31")).is_absent() {
                    return Money::ZERO;
                }

                let direct_adj = c.get_money(&format!("{p}.qbi_adjustments"));
                if !direct_adj.is_zero() {
                    return l31 - direct_adj;
                }

                // If only one Schedule C has profit/loss, all Sch 1 lines 15, 16, 17 belong to it
                let total_positive_profits: Money = (0..5)
                    .map(|k| c.get_money(&format!("us.schc.{k}.l31")).non_negative())
                    .sum();

                let se_tax_ded = c.get_money("us.sch1.l15");
                let ret_ded = c.get_money("us.sch1.l16");
                let sehi_ded = c.get_money("us.sch1.l17");

                let allocable_se_ded = if total_positive_profits > Money::ZERO && l31 > Money::ZERO
                {
                    se_tax_ded.mul_rate(l31.ratio(total_positive_profits).unwrap_or(Rate::ZERO))
                } else if total_positive_profits.is_zero() && n == 0 {
                    se_tax_ded
                } else {
                    Money::ZERO
                };

                let other_adj = if n == 0 {
                    ret_ded + sehi_ded
                } else {
                    Money::ZERO
                };

                l31 - allocable_se_ded - other_adj
            }
        },
    )?;

    Ok(())
}
