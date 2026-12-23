//! Form 6251 — Alternative Minimum Tax (`Rev. Proc. 2025-32 §§ 4.10-4.11`,
//! `P.L. 119-21 § 70107`, `IRC §§ 55, 56(b)(1)(D)`).
//!
//! Key TY2026 rules:
//! - Exemptions: `$140,200` MFJ/QSS, `$90,100` Single/HOH, `$70,100` MFS.
//! - Phaseout reset to `$1,000,000` (MFJ/QSS) / `$500,000` (Single/HOH/MFS) at **`50%`**.
//! - `§ 59(j)` kiddie AMT exemption limit permanently suppressed (`IRC § 55(d)(4)(A)(iii)`).
//! - `us.f6251.l2a` equals `us.f1040.l12e` (`§ 63(c)` standard deduction only) and does NOT add
//!   back `us.f1040.charity_non_itemizer` (`IRC § 56(b)(1)(D)`).

use super::f1116::CATS as F1116_CATS;
use super::{bool_node, money, status, unsupported};
use crate::{Params, Phase3Params, Phase5Params};
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::Money;

const CITE: &str = "irs.rp-25-32.2025 §§ 4.10-4.11, pp. 16-17; congress.pl119-21.2025 § 70107, pp. 92-93; congress.usc26.2026 §§ 55(d)(2),(4), 56(b)(1)(D); irs.f6251.2025; irs.i6251.2025";
const CITE_AMT_FTC: &str = "irs.dft.f6251.2026, Line 8; irs.dft.i6251.2026, pp. 10-12; congress.usc26.2026 §§ 59(a)(1)-(3), 904(b)(2)(B)";

fn amt_ordinary_tax(fs: FilingStatus, amt_taxable_excess: Money) -> Money {
    let p = Params::load();
    let x = amt_taxable_excess.non_negative();
    let (bp, off) = if fs == FilingStatus::Mfs {
        (p.amt.breakpoint_mfs, p.amt.breakpoint_offset_mfs)
    } else {
        (p.amt.breakpoint_other, p.amt.breakpoint_offset_other)
    };
    if x <= bp {
        x.mul_rate(p.amt.rate_26).round_dollars()
    } else {
        (x.mul_rate(p.amt.rate_28) - off).round_dollars()
    }
}

fn tentative_minimum_tax_parts(c: &EvalContext) -> (Money, Money, bool) {
    let p = Params::load();
    let fs = status(c);
    let l12 = c.get_money("us.f6251.l6").non_negative();
    if l12.is_zero() {
        return (Money::ZERO, Money::ZERO, false);
    }
    let ord_tmt = amt_ordinary_tax(fs, l12);
    let has_pref = c.get_money("us.f1040.l3a") > Money::ZERO
        || if c.get_bool("us.capital.schedule_required") {
            c.get_money("us.schd.l15") > Money::ZERO && c.get_money("us.schd.l16") > Money::ZERO
        } else {
            c.get_money("us.f1040.l7a") > Money::ZERO
        };
    if !has_pref {
        return (ord_tmt, l12, false);
    }
    let needs_schd_ws = c.get_bool("us.tax_calc.needs_schd_ws");
    let (l13, l14, l10_cap, l20_ord, l27_ord) = if needs_schd_ws {
        (
            c.get_money("us.schd.ws.tax.l13"),
            c.get_money("us.schd.l19").non_negative(),
            c.get_money("us.schd.ws.tax.l10"),
            c.get_money("us.schd.ws.tax.l14"),
            c.get_money("us.schd.ws.tax.l21"),
        )
    } else {
        let q4 = c.get_money("us.f1040.ws.qdcgt.l4");
        let q5 = c.get_money("us.f1040.ws.qdcgt.l5");
        (q4, Money::ZERO, q4, q5, q5)
    };
    let l15 = (l13 + l14).min(l10_cap);
    let l16 = l12.min(l15);
    let l17 = (l12 - l16).non_negative();
    let l18 = amt_ordinary_tax(fs, l17);

    let zero_ceil = p.capital_gains.zero_ceiling.get(fs);
    let l21 = (zero_ceil - l20_ord).non_negative();
    let l22 = l12.min(l13);
    let l23 = l21.min(l22);
    let l24 = (l22 - l23).non_negative();
    let fifteen_ceil = p.capital_gains.fifteen_ceiling.get(fs);
    let l26 = l12.min(fifteen_ceil);
    let l29 = l27_ord + l23;
    let l30 = (l26 - l29).non_negative();
    let l31 = l24.min(l30);
    let l32 = l31.mul_rate(p.capital_gains.rates.fifteen).round_dollars();
    let l33 = l23 + l31;
    let l34 = (l22 - l33).non_negative();
    let l35 = l34.mul_rate(p.capital_gains.rates.twenty).round_dollars();
    let l38 = if l14 > Money::ZERO {
        let rem_25 = (l12 - l17 - l22).non_negative().min(l14);
        rem_25
            .mul_rate(p.capital_gains.rates.unrecaptured_1250_max)
            .round_dollars()
    } else {
        Money::ZERO
    };
    let pref_tmt = l18 + l32 + l35 + l38;
    (pref_tmt.min(ord_tmt), l17, pref_tmt < ord_tmt)
}

/// Registers Form 6251 AMT lines (`l1a`, `l1b`, `l2a..l11`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.amt.iso_spread",
            "Incentive stock option (ISO) bargain element",
        ),
        (
            "us.amt.private_activity_bond_interest",
            "Direct private activity bond interest",
        ),
        (
            "us.amt.other_tax_refunds",
            "Direct taxable state/local tax refunds for AMT line 2b",
        ),
        ("us.amt.adjustment2c", "Form 6251 line 2c adjustment"),
        (
            "us.amt.other_adjustments",
            "Other Form 6251 AMT preferences and adjustments",
        ),
        (
            "us.amt.foreign_tax_credit",
            "Alternative minimum tax foreign tax credit (line 8)",
        ),
        (
            "us.f6251.amt_ftc_simplified",
            "Elect IRC § 59(a)(3) Simplified Limitation Election for AMTFTC",
        ),
        (
            "us.amt.track_unused_amtftc",
            "Track unused AMTFTC carryback/carryforward when Line 10 >= Line 7",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f6251.l1a",
        "Form 6251 line 1a: Form 1040 deductions excluding Schedule 1-A senior deduction",
        "Form 1040 line 14 minus Schedule 1-A line 37",
        CITE,
        &["us.f1040.l14", "us.sch1a.l37"],
        |c| c.get_money("us.f1040.l14") - c.get_money("us.sch1a.l37"),
    )?;

    money(
        g,
        "us.f6251.l1b",
        "Form 6251 line 1b: AGI less line 1a",
        "Form 1040 line 11b minus Form 6251 line 1a",
        CITE,
        &["us.f1040.l11b", "us.f6251.l1a"],
        |c| c.get_money("us.f1040.l11b") - c.get_money("us.f6251.l1a"),
    )?;

    money(
        g,
        "us.f6251.l2a",
        "Form 6251 line 2a: Taxes from Schedule A (line 7) or standard deduction",
        "Schedule A line 7 if itemizing (§ 56(b)(1)(A)(ii)), or standard deduction (line 12e) excluding § 170(p) non-itemizer charity (§ 56(b)(1)(D))",
        CITE,
        &["us.f1040.itemizes", "us.scha.l7", "us.f1040.l12e"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                c.get_money("us.scha.l7")
            } else {
                c.get_money("us.f1040.l12e")
            }
        },
    )?;

    money(
        g,
        "us.f6251.l3",
        "Form 6251 line 3: IRC § 68 overall itemized deduction limitation adjustment",
        "Negative of IRC § 68 reduction when itemizing (§ 56(b)(1)(E))",
        CITE,
        &["us.f1040.itemizes", "us.scha.ws.sec68.reduction"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                -c.get_money("us.scha.ws.sec68.reduction")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.f6251.l2b",
        "Form 6251 line 2b: Tax refund adjustment",
        "Negative of Schedule 1 line 1 plus other tax refunds",
        CITE,
        &["us.sch1.l1", "us.amt.other_tax_refunds"],
        |c| -(c.get_money("us.sch1.l1") + c.get_money("us.amt.other_tax_refunds")).non_negative(),
    )?;

    money(
        g,
        "us.f6251.l2g",
        "Form 6251 line 2g: Private activity bond interest",
        "Document box 9/13 PAB interest plus direct us.amt.private_activity_bond_interest plus Form 8814 child PAB interest",
        CITE,
        &[
            "us.documents.private_activity_bond_interest",
            "us.amt.private_activity_bond_interest",
            "us.f8814.total_pab_interest",
        ],
        |c| {
            c.get_money("us.documents.private_activity_bond_interest")
                + c.get_money("us.amt.private_activity_bond_interest")
                + c.get_money("us.f8814.total_pab_interest")
        },
    )?;

    super::copy(g, "us.f6251.l2i", "us.amt.iso_spread", CITE)?;

    money(
        g,
        "us.f6251.l4_raw",
        "Alternative minimum taxable income before MFS addback",
        "Line 1b + line 2a + line 2b + line 2g + line 2i + line 3 + other adjustments",
        CITE,
        &[
            "us.f6251.l1b",
            "us.f6251.l2a",
            "us.f6251.l2b",
            "us.f6251.l2g",
            "us.f6251.l2i",
            "us.f6251.l3",
            "us.amt.adjustment2c",
            "us.amt.other_adjustments",
        ],
        |c| {
            c.get_money("us.f6251.l1b")
                + c.get_money("us.f6251.l2a")
                + c.get_money("us.f6251.l2b")
                + c.get_money("us.f6251.l2g")
                + c.get_money("us.f6251.l2i")
                + c.get_money("us.f6251.l3")
                + c.get_money("us.amt.adjustment2c")
                + c.get_money("us.amt.other_adjustments")
        },
    )?;

    money(
        g,
        "us.f6251.l4",
        "Form 6251 line 4: Alternative minimum taxable income (AMTI)",
        "AMTI including IRC § 55(d)(2) MFS 50% addback above $640,200 (capped at $70,100)",
        CITE,
        &["us.filing_status", "us.f6251.l4_raw"],
        |c| {
            let p = Params::load();
            let raw = c.get_money("us.f6251.l4_raw");
            if status(c) == FilingStatus::Mfs && raw > p.amt.mfs_addback_start {
                let addback = (raw - p.amt.mfs_addback_start)
                    .mul_rate(p.amt.mfs_addback_rate)
                    .round_dollars()
                    .min(p.amt.exemption_mfs);
                raw + addback
            } else {
                raw
            }
        },
    )?;

    money(
        g,
        "us.f6251.l5",
        "Form 6251 line 5: AMT exemption",
        "$140,200 MFJ/QSS / $90,100 Single/HOH / $70,100 MFS phased out at 50% above $1,000,000 / $500,000 (§ 59(j) inapplicable)",
        CITE,
        &["us.filing_status", "us.f6251.l4_raw"],
        |c| {
            let p = Params::load();
            let fs = status(c);
            let ex = p.amt.exemption(fs);
            let start = p.amt.phaseout_start(fs);
            let excess = (c.get_money("us.f6251.l4_raw") - start).non_negative();
            let red = excess.mul_rate(p.amt.phaseout_rate).round_dollars();
            (ex - red).non_negative()
        },
    )?;

    money(
        g,
        "us.f6251.l6",
        "Form 6251 line 6: AMT taxable excess",
        "max(0, AMTI - exemption)",
        CITE,
        &["us.f6251.l4", "us.f6251.l5"],
        |c| (c.get_money("us.f6251.l4") - c.get_money("us.f6251.l5")).non_negative(),
    )?;

    let tmt_deps = [
        "us.filing_status",
        "us.f6251.l6",
        "us.f2555.filed",
        "us.f1040.l3a",
        "us.capital.schedule_required",
        "us.schd.l15",
        "us.schd.l16",
        "us.schd.l19",
        "us.f1040.l7a",
        "us.tax_calc.needs_schd_ws",
        "us.f1040.ws.qdcgt.l4",
        "us.f1040.ws.qdcgt.l5",
        "us.schd.ws.tax.l10",
        "us.schd.ws.tax.l13",
        "us.schd.ws.tax.l14",
        "us.schd.ws.tax.l21",
    ];
    money(
        g,
        "us.f6251.l17",
        "Form 6251 Part III Line 17: AMT taxable excess taxed at ordinary 26%/28% rates",
        "Used for the AMTFTC QDCG adjustment exception ($244,500 / $122,250 MFS)",
        CITE_AMT_FTC,
        &tmt_deps,
        |c| tentative_minimum_tax_parts(c).1,
    )?;
    bool_node(
        g,
        "us.f6251.part3_reduced",
        "Form 6251 Part III reduced TMT below ordinary AMT",
        "True when Part III preferential capital-gain/dividend tax (Line 38) < ordinary TMT (Line 39)",
        CITE_AMT_FTC,
        &tmt_deps,
        |c| tentative_minimum_tax_parts(c).2,
    )?;
    money(
        g,
        "us.f6251.l7",
        "Form 6251 line 7: Tentative minimum tax before FTC",
        "26%/28% AMT brackets ($244,500 / $122,250 MFS) and Part III capital gains",
        CITE,
        &tmt_deps,
        |c| {
            let (tmt, _, _) = tentative_minimum_tax_parts(c);
            if tmt > Money::ZERO && c.get_bool("us.f2555.filed") {
                c.emit_unsupported(
                    "Form 6251 Line 7 Foreign Earned Income Tax Worksheet adjustment is outside TY2026 core scope",
                    vec!["us.f6251.l7".into(), "us.f2555.filed".into()],
                    Some(CITE.into()),
                );
            }
            tmt
        },
    )?;

    let mut amt_scope_deps = vec![
        "us.filing_status".to_string(),
        "us.amt.foreign_tax_credit".to_string(),
        "us.amt.track_unused_amtftc".to_string(),
        "us.amt.adjustment2c".to_string(),
        "us.amt.other_adjustments".to_string(),
        "us.f6251.amt_ftc_simplified".to_string(),
        "us.f6251.l10".to_string(),
        "us.f6251.l7".to_string(),
        "us.f6251.l17".to_string(),
        "us.f6251.part3_reduced".to_string(),
        "us.f1116.direct_election_applied".to_string(),
        "us.f1116.amt.l18".to_string(),
        "us.f1116.amt.l34".to_string(),
        "us.f1116.amt.gross_worldwide_income".to_string(),
        "us.f1116.amt.total_gross_foreign_income".to_string(),
        "us.1099-div.*.box7".to_string(),
        "us.scha.l9".to_string(),
        "us.sch1.l21".to_string(),
        "us.sch1a.l30".to_string(),
    ];
    for cat in F1116_CATS {
        for suf in [
            "l1a",
            "l4b_input",
            "apportioned_other_interest",
            "interest_asset_ratio",
            "l14",
            "l17",
            "foreign_qualified_dividends",
            "foreign_capital_gain_net",
            "foreign_qdcg_confirmed_zero",
        ] {
            amt_scope_deps.push(format!("us.f1116.{cat}.{suf}"));
        }
        for suf in [
            "l1a",
            "l4b_input",
            "l10_input",
            "l13_input",
            "l14",
            "l15",
            "l16",
            "l17",
            "foreign_qualified_dividends",
            "foreign_capital_gain_net",
        ] {
            amt_scope_deps.push(format!("us.f1116.amt.{cat}.{suf}"));
        }
    }
    let amt_scope_refs: Vec<&str> = amt_scope_deps.iter().map(String::as_str).collect();
    bool_node(
        g,
        "us.f6251.amt_ftc_supported_scope",
        "AMT Foreign Tax Credit (Form 6251 Line 8) scope and QDCG gates",
        "Isolates AMTFTC unsupported gates (QDCG differential, AMT adjustments without override, carryovers) cleanly after f1116 & f6251.l7",
        CITE_AMT_FTC,
        &amt_scope_refs,
        |c| {
            if c.get_bool("us.amt.track_unused_amtftc") {
                unsupported(c, "us.amt.track_unused_amtftc", CITE_AMT_FTC);
            }
            if !c.get("us.amt.foreign_tax_credit").is_absent() {
                return true;
            }
            for cat in F1116_CATS {
                let l10_in = c
                    .get_money(&format!("us.f1116.amt.{cat}.l10_input"))
                    .non_negative();
                if l10_in > Money::ZERO {
                    if cat == "section_951a" {
                        c.emit_error(
                            "IRC § 904(c) prohibits foreign tax credit carrybacks or carryovers for § 951A NCTI income",
                            vec![format!("us.f1116.amt.{cat}.l10_input")],
                            Some(CITE_AMT_FTC.into()),
                        );
                    } else {
                        unsupported(c, &format!("us.f1116.amt.{cat}.l10_input"), CITE_AMT_FTC);
                    }
                }
                if !c
                    .get_money(&format!("us.f1116.amt.{cat}.l13_input"))
                    .is_zero()
                {
                    unsupported(c, &format!("us.f1116.amt.{cat}.l13_input"), CITE_AMT_FTC);
                }
            }
            if c.get_money("us.f6251.l10") >= c.get_money("us.f6251.l7")
                || c.get_bool("us.f1116.direct_election_applied")
            {
                return true;
            }

            let simplified = c.get_bool("us.f6251.amt_ftc_simplified");
            let amt_taxes = F1116_CATS
                .iter()
                .any(|cat| c.get_money(&format!("us.f1116.amt.{cat}.l14")) > Money::ZERO);
            let amt_income = F1116_CATS.iter().any(|cat| {
                let id = if simplified {
                    format!("us.f1116.{cat}.l1a")
                } else {
                    format!("us.f1116.amt.{cat}.l1a")
                };
                c.get_money(&id) > Money::ZERO
            });
            if !amt_taxes && !amt_income {
                return true;
            }

            if c.get_money("us.f1116.amt.l34") > Money::ZERO {
                unsupported(c, "us.f1116.amt.l34", CITE_AMT_FTC);
            }

            if !simplified {
                if !c.get_money("us.amt.other_adjustments").is_zero()
                    && c.get("us.f1116.amt.gross_worldwide_income").is_absent()
                {
                    unsupported(c, "us.amt.other_adjustments", CITE_AMT_FTC);
                }
                let adj2c = c.get_money("us.amt.adjustment2c");
                let amt_tot_gross = c.get_money("us.f1116.amt.total_gross_foreign_income");
                let exempt = Phase3Params::load()
                    .f1116
                    .gross_foreign_income_interest_exempt_threshold;
                let amt_other_int = (c.get_money("us.scha.l9") + adj2c).non_negative()
                    + c.get_money("us.sch1.l21").non_negative()
                    + c.get_money("us.sch1a.l30").non_negative();

                let mut tot_amt_ti = Money::ZERO;
                for cat in F1116_CATS {
                    if c.get_money(&format!("us.f1116.amt.{cat}.l15")) < Money::ZERO {
                        unsupported(c, &format!("us.f1116.amt.{cat}.l15"), CITE_AMT_FTC);
                    }
                    if !c.get_money(&format!("us.f1116.amt.{cat}.l16")).is_zero() {
                        unsupported(c, &format!("us.f1116.amt.{cat}.l16"), CITE_AMT_FTC);
                    }
                    tot_amt_ti += c.get_money(&format!("us.f1116.amt.{cat}.l17"));

                    let cat_gross = c.get_money(&format!("us.f1116.amt.{cat}.l1a"));
                    if cat != "section_951a" && cat_gross > Money::ZERO {
                        if !adj2c.is_zero()
                            && c.get(&format!("us.f1116.amt.{cat}.l4b_input")).is_absent()
                        {
                            unsupported(c, "us.amt.adjustment2c", CITE_AMT_FTC);
                        }
                        if amt_tot_gross > exempt
                            && c.get(&format!("us.f1116.amt.{cat}.l4b_input")).is_absent()
                            && c.get_money(&format!("us.f1116.{cat}.l4b_input")).is_zero()
                            && c.get_money(&format!("us.f1116.{cat}.apportioned_other_interest"))
                                .is_zero()
                            && amt_other_int > Money::ZERO
                            && c.get(&format!("us.f1116.{cat}.interest_asset_ratio"))
                                .as_rate()
                                .is_none()
                        {
                            unsupported(
                                c,
                                &format!("us.f1116.{cat}.interest_asset_ratio"),
                                CITE_AMT_FTC,
                            );
                        }
                    }
                }
                let amt_l18 = c.get_money("us.f1116.amt.l18");
                if tot_amt_ti > amt_l18 && amt_l18 > Money::ZERO {
                    unsupported(c, "us.f1116.amt.l18", CITE_AMT_FTC);
                }
            }

            if c.get_bool("us.f6251.part3_reduced") && c.get_money("us.f6251.l17") > Money::ZERO {
                let amt_foreign_qdcg: Money = F1116_CATS
                    .iter()
                    .map(|cat| {
                        let fqd_id = format!("us.f1116.amt.{cat}.foreign_qualified_dividends");
                        let fqd = if !c.get(&fqd_id).is_absent() {
                            c.get_money(&fqd_id)
                        } else {
                            c.get_money(&format!("us.f1116.{cat}.foreign_qualified_dividends"))
                        };
                        let fcg_id = format!("us.f1116.amt.{cat}.foreign_capital_gain_net");
                        let fcg = if !c.get(&fcg_id).is_absent() {
                            c.get_money(&fcg_id)
                        } else {
                            c.get_money(&format!("us.f1116.{cat}.foreign_capital_gain_net"))
                        };
                        fqd + fcg
                    })
                    .sum();
                let has_1099_div_ftc = c.sum_money("us.1099-div.*.box7") > Money::ZERO;
                let confirmed_zero = F1116_CATS
                    .iter()
                    .any(|cat| c.get_bool(&format!("us.f1116.{cat}.foreign_qdcg_confirmed_zero")))
                    || (amt_foreign_qdcg == Money::ZERO && !has_1099_div_ftc);
                if amt_foreign_qdcg != Money::ZERO || !confirmed_zero {
                    let p5 = &Phase5Params::load().amt_ftc;
                    let exc_ok = amt_foreign_qdcg >= Money::ZERO
                        && amt_foreign_qdcg < p5.qdcg_exception_foreign_gain_limit
                        && c.get_money("us.f6251.l17") <= p5.qdcg_ceiling(status(c));
                    if !exc_ok {
                        unsupported(c, "us.f6251.l8", CITE_AMT_FTC);
                    }
                }
            }
            true
        },
    )?;

    money(
        g,
        "us.f6251.l8",
        "Form 6251 line 8: Alternative minimum tax foreign tax credit",
        "Direct § 904(j) credit, AMT Form 1116 (us.f1116.amt.total), $0 when l10 >= l7, or explicit us.amt.foreign_tax_credit",
        CITE_AMT_FTC,
        &[
            "us.amt.foreign_tax_credit",
            "us.f6251.l10",
            "us.f6251.l7",
            "us.f1116.direct_election_applied",
            "us.sch3.l1",
            "us.f1116.amt.total",
            "us.f6251.amt_ftc_supported_scope",
        ],
        |c| {
            let _ = c.get("us.f6251.amt_ftc_supported_scope");
            if !c.get("us.amt.foreign_tax_credit").is_absent() {
                c.get_money("us.amt.foreign_tax_credit").non_negative()
            } else if c.get_bool("us.f1116.direct_election_applied") {
                c.get_money("us.sch3.l1")
            } else if c.get_money("us.f6251.l10") >= c.get_money("us.f6251.l7") {
                Money::ZERO
            } else {
                c.get_money("us.f1116.amt.total")
            }
        },
    )?;

    money(
        g,
        "us.f6251.l9",
        "Form 6251 line 9: Tentative minimum tax",
        "max(0, line 7 - line 8 AMT foreign tax credit)",
        CITE,
        &["us.f6251.l7", "us.f6251.l8"],
        |c| (c.get_money("us.f6251.l7") - c.get_money("us.f6251.l8")).non_negative(),
    )?;

    money(
        g,
        "us.f6251.l10",
        "Form 6251 line 10: Regular tax",
        "Form 1040 line 16 less foreign tax credit (Schedule 3 line 1)",
        CITE,
        &["us.f1040.l16", "us.sch3.l1"],
        |c| (c.get_money("us.f1040.l16") - c.get_money("us.sch3.l1")).non_negative(),
    )?;

    money(
        g,
        "us.f6251.l11",
        "Form 6251 line 11: Alternative minimum tax",
        "max(0, tentative minimum tax - regular tax) (-> Schedule 2 line 2)",
        CITE,
        &["us.f6251.l9", "us.f6251.l10"],
        |c| (c.get_money("us.f6251.l9") - c.get_money("us.f6251.l10")).non_negative(),
    )?;

    Ok(())
}
