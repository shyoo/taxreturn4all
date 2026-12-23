//! Form 1116 — Foreign Tax Credit (`passive`, `general`, `branch` + AMT Form 1116, TY2025).
//!
//! Citations: `irs.i1116.2025`, pp. 1, 7, 9-11, 21-25; `irs.p514.2025`; `irs.i6251.2025`, p. 10;
//! `IRC §§ 904, 960(d)(4), 59(a)`.
//!
//! Key TY2025 rules (distinct from TY2026):
//! - NO TY2026 `§ 68` itemized deduction scaling (`us.scha.l17` used directly).
//! - Line 18 = `max(0, us.f1040.l11b - us.f1040.l14 + us.sch1a.l37)` (`irs.i1116.2025`, p. 23).
//! - `section_951a` (GILTI) remains explicitly `Unsupported` pending pre-2026 expense allocation.
//! - Preserves the affirmative `IRC § 904(j)` direct election (`<= $300` Single / `$600` MFJ) in
//!   `foreign_tax_credit.rs`; activates full Form 1116 when taxes exceed the threshold, when
//!   `us.f1116.elect_full_form` is true, or when basket inputs are entered.

use super::{money, node, status, sum, unsupported};
use crate::FilingStatus;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.i1116.2025 pp.1,7,9-11,21-25; irs.p514.2025; IRC §904";
const CITE_AMT: &str = "irs.i6251.2025 p.10; IRC §59(a)(1)-(3)";

pub(super) const CATS: [&str; 3] = ["passive", "general", "branch"];
const COUNTRIES: [&str; 3] = ["A", "B", "C"];
const RATIO_PLACES: u32 = 4;

fn copy(g: &mut Graph, out: &str, input: &str, cite: &str) -> Result<(), GraphError> {
    sum(g, out, out, cite, &[input])
}

fn country_sum(c: &EvalContext, cat: &str, field: &str) -> Money {
    COUNTRIES
        .iter()
        .map(|col| {
            c.get_money(&format!("us.f1116.{cat}.country.{col}.{field}"))
                .non_negative()
        })
        .sum()
}

fn cat_gross_foreign_income(c: &EvalContext, cat: &str) -> Money {
    (c.get_money(&format!("us.f1116.{cat}.gross_foreign_income"))
        + c.get_money(&format!("us.f1116.{cat}.l1a_input"))
        + country_sum(c, cat, "gross_income"))
    .non_negative()
}

fn cat_amt_gross_foreign_income(c: &EvalContext, cat: &str) -> Money {
    let has_override = !c
        .get(&format!("us.f1116.amt.{cat}.gross_foreign_income"))
        .is_absent()
        || !c.get(&format!("us.f1116.amt.{cat}.l1a_input")).is_absent();
    if has_override {
        (c.get_money(&format!("us.f1116.amt.{cat}.gross_foreign_income"))
            + c.get_money(&format!("us.f1116.amt.{cat}.l1a_input")))
        .non_negative()
    } else {
        c.get_money(&format!("us.f1116.{cat}.l1a"))
    }
}

fn cat_explicit_taxes(c: &EvalContext, cat: &str) -> Money {
    (c.get_money(&format!("us.f1116.{cat}.tax_paid"))
        + c.get_money(&format!("us.f1116.{cat}.l8_input"))
        + country_sum(c, cat, "tax_paid"))
    .non_negative()
}

fn has_category_input(c: &EvalContext, cat: &str) -> bool {
    cat_gross_foreign_income(c, cat) > Money::ZERO
        || cat_explicit_taxes(c, cat) > Money::ZERO
        || c.get_money(&format!("us.f1116.{cat}.l10_input")) > Money::ZERO
        || !c
            .get(&format!("us.f1116.{cat}.gross_foreign_income"))
            .is_absent()
        || !c.get(&format!("us.f1116.{cat}.l1a_input")).is_absent()
}

fn direct_threshold(c: &EvalContext) -> Money {
    if status(c) == FilingStatus::Mfj {
        Money::from_dollars(600)
    } else {
        Money::from_dollars(300)
    }
}

fn ratio_4(num: Money, den: Money) -> Rate {
    if num <= Money::ZERO || den <= Money::ZERO {
        Rate::ZERO
    } else {
        num.ratio(den)
            .unwrap_or(Rate::ZERO)
            .round_places(RATIO_PLACES)
            .clamp_unit()
    }
}

fn is_full_form_active(c: &EvalContext) -> bool {
    if c.get_bool("us.f1116.elect_full_form") {
        return true;
    }
    if CATS.iter().any(|cat| has_category_input(c, cat)) {
        return true;
    }
    // Taxes on 1099-DIV/1099-INT exceeding the IRC § 904(j) direct-election threshold trigger Form 1116.
    c.get_money("us.f1116.ws.election.l1") > direct_threshold(c)
}

fn statement_taxes_for_passive(c: &EvalContext) -> Money {
    // Only pull brokerage statement taxes into passive Form 1116 when the direct § 904(j) election
    // is NOT being applied.
    if c.get_bool("us.f1116.ws.election.l3") {
        Money::ZERO
    } else {
        c.get_money("us.f1116.ws.election.l1").non_negative()
    }
}

fn has_unsupported_f1116_boundary(c: &EvalContext) -> bool {
    let section_951a = c.get_money("us.f1116.section_951a.gross_foreign_income") > Money::ZERO
        || c.get_money("us.f1116.section_951a.tax_paid") > Money::ZERO;
    section_951a
        || c.get_bool("us.f1116.has_redetermination")
        || c.get_bool("us.f1116.contested_taxes_f7204")
        || c.get_bool("us.f1116.non_usd_unconverted")
        || c.get_bool("us.f1116.special_rules_flag")
        || !c.query("us.f1116.sanctioned.*").is_empty()
        || !c.query("us.f1116.treaty.*").is_empty()
        || !c.query("us.f1116.lump_sum.*").is_empty()
}

/// Registers TY2025 Form 1116 (`passive`, `general`, `branch` + AMT Form 1116) nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        (
            "us.f1116.elect_full_form",
            "Elect to file Form 1116 even if <= $300/$600",
        ),
        (
            "us.f1116.gross_worldwide_income",
            "Optional worldwide gross income override for Line 3e",
        ),
        (
            "us.f1116.has_redetermination",
            "Has foreign tax redetermination (Schedule C)",
        ),
        (
            "us.f1116.contested_taxes_f7204",
            "Has contested foreign taxes (Form 7204)",
        ),
        (
            "us.f1116.non_usd_unconverted",
            "Has foreign taxes not converted to USD",
        ),
        (
            "us.f1116.special_rules_flag",
            "Special foreign tax rules (sections 960(c), 962, 909, or 901(m))",
        ),
        ("us.f1116.l34", "International boycott reduction (Line 34)"),
        (
            "us.f1116.section_951a.gross_foreign_income",
            "Section 951A gross income (unsupported in TY2025)",
        ),
        (
            "us.f1116.section_951a.tax_paid",
            "Section 951A foreign tax paid (unsupported in TY2025)",
        ),
        (
            "us.f1116.amt.gross_worldwide_income",
            "Optional AMT worldwide gross income override for AMT Form 1116 Line 3e",
        ),
    ] {
        g.register_input(id, label);
    }

    for cat in CATS {
        for field in [
            "gross_foreign_income",
            "l1a_input",
            "l2_input",
            "l3a_override",
            "l3b_override",
            "other_deductions_3b",
            "l4b_input",
            "apportioned_other_interest",
            "interest_asset_ratio",
            "l5_input",
            "foreign_losses",
            "tax_paid",
            "l8_input",
            "l10_input",
            "l12_input",
            "tax_reductions",
            "l13_input",
            "l16_input",
            "foreign_qualified_dividends",
            "foreign_capital_gain_net",
            "foreign_qdcg_confirmed_zero",
        ] {
            let id = format!("us.f1116.{cat}.{field}");
            g.register_input(&id, &id);
        }
        for col in COUNTRIES {
            for field in ["gross_income", "tax_paid", "definitely_related_deductions"] {
                let id = format!("us.f1116.{cat}.country.{col}.{field}");
                g.register_input(&id, &id);
            }
        }
        for field in ["gross_foreign_income", "l1a_input", "l2_input", "l16_input"] {
            let id = format!("us.f1116.amt.{cat}.{field}");
            g.register_input(&id, &id);
        }
    }

    // Active / scope flag for Form 1116.
    let mut active_deps: Vec<String> = vec![
        "us.filing_status".into(),
        "us.f1116.elect_full_form".into(),
        "us.f1116.ws.election.l1".into(),
        "us.f1116.ws.election.l3".into(),
        "us.f1116.has_redetermination".into(),
        "us.f1116.contested_taxes_f7204".into(),
        "us.f1116.non_usd_unconverted".into(),
        "us.f1116.special_rules_flag".into(),
        "us.f1116.section_951a.gross_foreign_income".into(),
        "us.f1116.section_951a.tax_paid".into(),
        "us.f1116.sanctioned.*".into(),
        "us.f1116.treaty.*".into(),
        "us.f1116.lump_sum.*".into(),
        "us.scha.taxes.foreign_income".into(),
    ];
    for cat in CATS {
        for field in [
            "gross_foreign_income",
            "l1a_input",
            "tax_paid",
            "l8_input",
            "l10_input",
        ] {
            active_deps.push(format!("us.f1116.{cat}.{field}"));
        }
        for col in COUNTRIES {
            active_deps.push(format!("us.f1116.{cat}.country.{col}.gross_income"));
            active_deps.push(format!("us.f1116.{cat}.country.{col}.tax_paid"));
        }
    }
    let active_refs: Vec<&str> = active_deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f1116.full_form_active",
        "Form 1116 active",
        "True when Form 1116 applies (creditable taxes exceed $300/$600 MFJ, elected, or basket inputs entered)",
        CITE,
        &active_refs,
        |c| {
            let active = is_full_form_active(c);
            if active && c.get_money("us.scha.taxes.foreign_income") != Money::ZERO {
                c.emit_error(
                    "Foreign taxes cannot be both deducted on Schedule A and credited on Form 1116",
                    vec!["us.scha.taxes.foreign_income".into()],
                    Some(CITE.into()),
                );
                return Value::Bool(false);
            }
            if active {
                if c.get_money("us.f1116.section_951a.gross_foreign_income") > Money::ZERO
                    || c.get_money("us.f1116.section_951a.tax_paid") > Money::ZERO
                {
                    unsupported(c, "us.f1116.section_951a.gross_foreign_income", CITE);
                }
                for flag in [
                    "us.f1116.has_redetermination",
                    "us.f1116.contested_taxes_f7204",
                    "us.f1116.non_usd_unconverted",
                    "us.f1116.special_rules_flag",
                ] {
                    if c.get_bool(flag) {
                        unsupported(c, flag, CITE);
                    }
                }
                for pat in [
                    "us.f1116.sanctioned.*",
                    "us.f1116.treaty.*",
                    "us.f1116.lump_sum.*",
                ] {
                    if !c.query(pat).is_empty() {
                        unsupported(c, pat, CITE);
                    }
                }
                let has_gross = CATS
                    .iter()
                    .any(|cat| cat_gross_foreign_income(c, cat) > Money::ZERO);
                if !has_gross && !c.get_bool("us.f1116.ws.election.l3") {
                    c.emit_unsupported(
                        "Enter your foreign-source gross income to compute Form 1116.",
                        vec!["us.f1116.passive.gross_foreign_income".into()],
                        Some(CITE.into()),
                    );
                }
            }
            Value::Bool(active && !has_unsupported_f1116_boundary(c))
        },
    )?;

    // Line 18 (TY2025): Form 1040 line 11b - line 14 + Schedule 1-A line 37 (irs.i1116.2025 p. 23).
    money(
        g,
        "us.f1116.l18",
        "Form 1116 Line 18: Taxable income before QBI and senior deduction",
        "max(0, Form 1040 line 11b - line 14 + Schedule 1-A line 37)",
        CITE,
        &["us.f1040.l11b", "us.f1040.l14", "us.sch1a.l37"],
        |c| {
            (c.get_money("us.f1040.l11b") - c.get_money("us.f1040.l14")
                + c.get_money("us.sch1a.l37"))
            .non_negative()
        },
    )?;
    // Line 20 (TY2025): Form 1040 line 16 + Schedule 2 line 1z - Form 4972 line 30.
    money(
        g,
        "us.f1116.l20",
        "Form 1116 Line 20: U.S. income tax against which credit is allowed",
        "max(0, Form 1040 line 16 + Schedule 2 line 1z - Form 4972 line 30)",
        CITE,
        &["us.f1040.l16", "us.sch2.l1z", "us.f4972.l30"],
        |c| {
            (c.get_money("us.f1040.l16") + c.get_money("us.sch2.l1z") - c.get_money("us.f4972.l30"))
                .non_negative()
        },
    )?;

    // AMT Form 1116 shared denominators (acyclic with f6251.rs: l4 and l7 do not depend on l8).
    money(
        g,
        "us.f1116.amt.l18",
        "AMT Form 1116 Line 18: AMTI",
        "max(0, Form 6251 line 4)",
        CITE_AMT,
        &["us.f6251.l4"],
        |c| c.get_money("us.f6251.l4").non_negative(),
    )?;
    money(
        g,
        "us.f1116.amt.l20",
        "AMT Form 1116 Line 20: Pre-credit tentative minimum tax",
        "max(0, Form 6251 line 7)",
        CITE_AMT,
        &["us.f6251.l7"],
        |c| c.get_money("us.f6251.l7").non_negative(),
    )?;

    for cat in CATS {
        register_category(g, cat)?;
    }

    // Part IV summary lines (l25 passive, l26 general, l27 branch).
    let l25_id = "us.f1116.l25";
    let l26_id = "us.f1116.l26";
    let l27_id = "us.f1116.l27";
    copy(g, l25_id, "us.f1116.passive.l24", CITE)?;
    copy(g, l26_id, "us.f1116.general.l24", CITE)?;
    copy(g, l27_id, "us.f1116.branch.l24", CITE)?;
    sum(
        g,
        "us.f1116.l32",
        "Form 1116 Line 32: Total foreign tax credits across categories",
        CITE,
        &[l25_id, l26_id, l27_id],
    )?;
    super::minimum(
        g,
        "us.f1116.l33",
        "Form 1116 Line 33: Credit limited by U.S. tax",
        CITE,
        "us.f1116.l32",
        "us.f1116.l20",
    )?;
    money(
        g,
        "us.f1116.l35",
        "Form 1116 Line 35: Foreign tax credit",
        "max(0, Line 33 - Line 34 boycott reduction) when Form 1116 is active",
        CITE,
        &[
            "us.f1116.full_form_active",
            "us.f1116.ws.election.l3",
            "us.f1116.l33",
            "us.f1116.l34",
        ],
        |c| {
            if !c.get_bool("us.f1116.full_form_active") || c.get_bool("us.f1116.ws.election.l3") {
                return Money::ZERO;
            }
            (c.get_money("us.f1116.l33") - c.get_money("us.f1116.l34").non_negative())
                .non_negative()
        },
    )?;

    // AMT Part IV total.
    sum(
        g,
        "us.f1116.amt.l32",
        "AMT Form 1116 Line 32: Total AMT foreign tax credits",
        CITE_AMT,
        &[
            "us.f1116.amt.passive.l24",
            "us.f1116.amt.general.l24",
            "us.f1116.amt.branch.l24",
        ],
    )?;
    money(
        g,
        "us.f1116.amt.l35",
        "AMT Form 1116 Line 35: AMT foreign tax credit",
        "min(AMT Line 32, AMT Line 20) when Form 1116 is active",
        CITE_AMT,
        &[
            "us.f1116.full_form_active",
            "us.f1116.ws.election.l3",
            "us.f1116.amt.l32",
            "us.f1116.amt.l20",
        ],
        |c| {
            if !c.get_bool("us.f1116.full_form_active") || c.get_bool("us.f1116.ws.election.l3") {
                return Money::ZERO;
            }
            c.get_money("us.f1116.amt.l32")
                .min(c.get_money("us.f1116.amt.l20"))
        },
    )?;

    Ok(())
}

fn register_category(g: &mut Graph, cat: &'static str) -> Result<(), GraphError> {
    let p = |f: &str| format!("us.f1116.{cat}.{f}");
    let ap = |f: &str| format!("us.f1116.amt.{cat}.{f}");

    let l1a_deps: Vec<String> = vec![
        p("gross_foreign_income"),
        p("l1a_input"),
        p("country.A.gross_income"),
        p("country.B.gross_income"),
        p("country.C.gross_income"),
    ];
    let l1a_refs: Vec<&str> = l1a_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l1a"),
        &format!("Form 1116 ({cat}) Line 1a: Gross income from foreign sources"),
        "gross_foreign_income + l1a_input + country columns",
        CITE,
        &l1a_refs,
        move |c| cat_gross_foreign_income(c, cat),
    )?;

    let l2_deps: Vec<String> = vec![
        p("l2_input"),
        p("country.A.definitely_related_deductions"),
        p("country.B.definitely_related_deductions"),
        p("country.C.definitely_related_deductions"),
    ];
    let l2_refs: Vec<&str> = l2_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l2"),
        &format!("Form 1116 ({cat}) Line 2: Definitely related deductions"),
        "l2_input + country definitely related deductions",
        CITE,
        &l2_refs,
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l2_input"))
                + country_sum(c, cat, "definitely_related_deductions"))
            .non_negative()
        },
    )?;

    // Line 3a: standard deduction or unscaled TY2025 itemized deductions not definitely related.
    money(
        g,
        &p("l3a"),
        &format!("Form 1116 ({cat}) Line 3a: Standard or itemized deductions"),
        "l3a_override if set; else Form 1040 line 12e (standard) or Schedule A line 17 minus Schedule A line 8e (apportioned separately on line 4a)",
        CITE,
        &[
            &p("l3a_override"),
            "us.f1040.itemizes",
            "us.f1040.l12e",
            "us.scha.l17",
            "us.scha.l8e",
        ],
        move |c| {
            if let Some(ov) = c.get(&format!("us.f1116.{cat}.l3a_override")).as_money() {
                return ov.non_negative();
            }
            if c.get_bool("us.f1040.itemizes") {
                (c.get_money("us.scha.l17") - c.get_money("us.scha.l8e")).non_negative()
            } else {
                c.get_money("us.f1040.l12e").non_negative()
            }
        },
    )?;

    money(
        g,
        &p("l3b"),
        &format!("Form 1116 ({cat}) Line 3b: Other deductions"),
        "l3b_override if set; else other_deductions_3b",
        CITE,
        &[&p("l3b_override"), &p("other_deductions_3b")],
        move |c| {
            c.get(&format!("us.f1116.{cat}.l3b_override"))
                .as_money()
                .unwrap_or_else(|| c.get_money(&format!("us.f1116.{cat}.other_deductions_3b")))
                .non_negative()
        },
    )?;
    sum(
        g,
        &p("l3c"),
        &format!("Form 1116 ({cat}) Line 3c"),
        CITE,
        &[&p("l3a"), &p("l3b")],
    )?;
    copy(g, &p("l3d"), &p("l1a"), CITE)?;
    money(
        g,
        &p("l3e"),
        &format!("Form 1116 ({cat}) Line 3e: Worldwide gross income"),
        "gross_worldwide_income override if set; else max(Form 1040 line 9, line 3d)",
        CITE,
        &["us.f1116.gross_worldwide_income", "us.f1040.l9", &p("l3d")],
        move |c| {
            let l3d = c.get_money(&format!("us.f1116.{cat}.l3d")).non_negative();
            if let Some(ov) = c.get("us.f1116.gross_worldwide_income").as_money() {
                ov.non_negative().max(l3d)
            } else {
                c.get_money("us.f1040.l9").non_negative().max(l3d)
            }
        },
    )?;
    node(
        g,
        &p("l3f"),
        &format!("Form 1116 ({cat}) Line 3f: Expense ratio"),
        "min(1, round_4_dec(line 3d / line 3e))",
        CITE,
        &[&p("l3d"), &p("l3e")],
        move |c| {
            Value::Rate(ratio_4(
                c.get_money(&format!("us.f1116.{cat}.l3d")),
                c.get_money(&format!("us.f1116.{cat}.l3e")),
            ))
        },
    )?;
    money(
        g,
        &p("l3g"),
        &format!("Form 1116 ({cat}) Line 3g: Apportioned deductions"),
        "round(line 3c * line 3f)",
        CITE,
        &[&p("l3c"), &p("l3f")],
        move |c| {
            let l3c = c.get_money(&format!("us.f1116.{cat}.l3c"));
            let r = c
                .get_rate(&format!("us.f1116.{cat}.l3f"))
                .unwrap_or(Rate::ZERO);
            l3c.mul_rate_dollars(r)
        },
    )?;
    money(
        g,
        &p("l4a"),
        &format!("Form 1116 ({cat}) Line 4a: Apportioned home mortgage interest"),
        "Schedule A line 8e * (interest_asset_ratio or line 3f) when itemizing",
        CITE,
        &[
            "us.f1040.itemizes",
            "us.scha.l8e",
            &p("interest_asset_ratio"),
            &p("l3f"),
        ],
        move |c| {
            if !c.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let mort = c.get_money("us.scha.l8e").non_negative();
            if mort.is_zero() {
                return Money::ZERO;
            }
            let r = c
                .get_rate(&format!("us.f1116.{cat}.interest_asset_ratio"))
                .unwrap_or_else(|| {
                    c.get_rate(&format!("us.f1116.{cat}.l3f"))
                        .unwrap_or(Rate::ZERO)
                })
                .clamp_unit();
            mort.mul_rate_dollars(r)
        },
    )?;
    money(
        g,
        &p("l4b"),
        &format!("Form 1116 ({cat}) Line 4b: Other interest expense"),
        "l4b_input + apportioned_other_interest",
        CITE,
        &[&p("l4b_input"), &p("apportioned_other_interest")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l4b_input"))
                + c.get_money(&format!("us.f1116.{cat}.apportioned_other_interest")))
            .non_negative()
        },
    )?;
    money(
        g,
        &p("l5"),
        &format!("Form 1116 ({cat}) Line 5: Losses from foreign sources"),
        "l5_input + foreign_losses",
        CITE,
        &[&p("l5_input"), &p("foreign_losses")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l5_input"))
                + c.get_money(&format!("us.f1116.{cat}.foreign_losses")))
            .non_negative()
        },
    )?;
    sum(
        g,
        &p("l6"),
        &format!("Form 1116 ({cat}) Line 6: Total deductions and losses"),
        CITE,
        &[&p("l2"), &p("l3g"), &p("l4a"), &p("l4b"), &p("l5")],
    )?;
    money(
        g,
        &p("l7"),
        &format!("Form 1116 ({cat}) Line 7: Net foreign-source income"),
        "max(0, line 1a - line 6)",
        CITE,
        &[
            &p("l1a"),
            &p("l6"),
            &p("foreign_qualified_dividends"),
            &p("foreign_capital_gain_net"),
            &p("foreign_qdcg_confirmed_zero"),
        ],
        move |c| {
            let l1a = c.get_money(&format!("us.f1116.{cat}.l1a"));
            let qd_cg = c.get_money(&format!("us.f1116.{cat}.foreign_qualified_dividends"))
                + c.get_money(&format!("us.f1116.{cat}.foreign_capital_gain_net"));
            if qd_cg >= Money::from_dollars(20_000)
                && !c.get_bool(&format!("us.f1116.{cat}.foreign_qdcg_confirmed_zero"))
            {
                c.emit_unsupported(
                    "Foreign qualified dividends / capital gains >= $20,000 require the Form 1116 QDCG rate-differential adjustment worksheet",
                    vec![format!("us.f1116.{cat}.foreign_qualified_dividends")],
                    Some(CITE.into()),
                );
            }
            (l1a - c.get_money(&format!("us.f1116.{cat}.l6"))).non_negative()
        },
    )?;

    // Part II: Foreign taxes paid or accrued.
    let mut l8_deps: Vec<String> = vec![
        p("tax_paid"),
        p("l8_input"),
        p("country.A.tax_paid"),
        p("country.B.tax_paid"),
        p("country.C.tax_paid"),
    ];
    if cat == "passive" {
        l8_deps.push("us.f1116.ws.election.l1".into());
        l8_deps.push("us.f1116.ws.election.l3".into());
    }
    let l8_refs: Vec<&str> = l8_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l8"),
        &format!("Form 1116 ({cat}) Line 8: Foreign taxes paid or accrued"),
        "Explicit category taxes plus (for passive) creditable 1099-DIV/1099-INT taxes when direct election not used",
        CITE,
        &l8_refs,
        move |c| {
            let mut total = cat_explicit_taxes(c, cat);
            if cat == "passive" {
                total += statement_taxes_for_passive(c);
            }
            total
        },
    )?;
    copy(g, &p("l9"), &p("l8"), CITE)?;
    money(
        g,
        &p("l10"),
        &format!("Form 1116 ({cat}) Line 10: Carryback or carryover"),
        "l10_input",
        CITE,
        &[&p("l10_input")],
        move |c| {
            c.get_money(&format!("us.f1116.{cat}.l10_input"))
                .non_negative()
        },
    )?;
    sum(
        g,
        &p("l11"),
        &format!("Form 1116 ({cat}) Line 11"),
        CITE,
        &[&p("l9"), &p("l10")],
    )?;
    money(
        g,
        &p("l12"),
        &format!("Form 1116 ({cat}) Line 12: Reduction in foreign taxes"),
        "l12_input + tax_reductions",
        CITE,
        &[&p("l12_input"), &p("tax_reductions")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l12_input"))
                + c.get_money(&format!("us.f1116.{cat}.tax_reductions")))
            .non_negative()
        },
    )?;
    money(
        g,
        &p("l13"),
        &format!("Form 1116 ({cat}) Line 13: Taxes reclassified under high-tax kickout"),
        "l13_input",
        CITE,
        &[&p("l13_input")],
        move |c| c.get_money(&format!("us.f1116.{cat}.l13_input")),
    )?;
    money(
        g,
        &p("l14"),
        &format!("Form 1116 ({cat}) Line 14: Total foreign taxes available for credit"),
        "max(0, line 11 - line 12 + line 13)",
        CITE,
        &[&p("l11"), &p("l12"), &p("l13")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l11"))
                - c.get_money(&format!("us.f1116.{cat}.l12"))
                + c.get_money(&format!("us.f1116.{cat}.l13")))
            .non_negative()
        },
    )?;

    // Part III: Credit limit.
    copy(g, &p("l15"), &p("l7"), CITE)?;
    money(
        g,
        &p("l16"),
        &format!("Form 1116 ({cat}) Line 16: Loss recapture / adjustments"),
        "l16_input",
        CITE,
        &[&p("l16_input")],
        move |c| c.get_money(&format!("us.f1116.{cat}.l16_input")),
    )?;
    money(
        g,
        &p("l17"),
        &format!("Form 1116 ({cat}) Line 17: Net foreign taxable income"),
        "max(0, line 15 + line 16)",
        CITE,
        &[&p("l15"), &p("l16")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l15"))
                + c.get_money(&format!("us.f1116.{cat}.l16")))
            .non_negative()
        },
    )?;
    node(
        g,
        &p("l19"),
        &format!("Form 1116 ({cat}) Line 19: Credit limit ratio"),
        "min(1, round_4_dec(line 17 / line 18))",
        CITE,
        &[&p("l17"), "us.f1116.l18"],
        move |c| {
            Value::Rate(ratio_4(
                c.get_money(&format!("us.f1116.{cat}.l17")),
                c.get_money("us.f1116.l18"),
            ))
        },
    )?;
    money(
        g,
        &p("l21"),
        &format!("Form 1116 ({cat}) Line 21: Maximum credit for category"),
        "round(line 20 * line 19)",
        CITE,
        &["us.f1116.l20", &p("l19")],
        move |c| {
            let l20 = c.get_money("us.f1116.l20").non_negative();
            let r = c
                .get_rate(&format!("us.f1116.{cat}.l19"))
                .unwrap_or(Rate::ZERO);
            l20.mul_rate_dollars(r)
        },
    )?;
    super::minimum(
        g,
        &p("l24"),
        &format!("Form 1116 ({cat}) Line 24: Category foreign tax credit"),
        CITE,
        &p("l14"),
        &p("l21"),
    )?;
    money(
        g,
        &p("excess_credit"),
        &format!("Form 1116 ({cat}) excess credit carryforward"),
        "max(0, line 14 - line 24)",
        CITE,
        &[&p("l14"), &p("l24")],
        move |c| {
            (c.get_money(&format!("us.f1116.{cat}.l14"))
                - c.get_money(&format!("us.f1116.{cat}.l24")))
            .non_negative()
        },
    )?;

    // AMT Form 1116 per category (acyclic with f6251.rs).
    money(
        g,
        &ap("l17"),
        &format!("AMT Form 1116 ({cat}) Line 17"),
        "Regular line 17 under § 59(a)(3) simplified election; else AMT net foreign income",
        CITE_AMT,
        &[
            "us.f6251.amt_ftc_simplified",
            &p("l17"),
            &p("l1a"),
            &p("l6"),
            &ap("gross_foreign_income"),
            &ap("l1a_input"),
            &ap("l2_input"),
            &ap("l16_input"),
        ],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                return c.get_money(&format!("us.f1116.{cat}.l17"));
            }
            let gross = cat_amt_gross_foreign_income(c, cat);
            let ded = c
                .get(&format!("us.f1116.amt.{cat}.l2_input"))
                .as_money()
                .unwrap_or_else(|| c.get_money(&format!("us.f1116.{cat}.l6")))
                .non_negative();
            let adj = c.get_money(&format!("us.f1116.amt.{cat}.l16_input"));
            (gross - ded + adj).non_negative()
        },
    )?;
    node(
        g,
        &ap("l19"),
        &format!("AMT Form 1116 ({cat}) Line 19"),
        "min(1, round_4_dec(AMT line 17 / AMT line 18))",
        CITE_AMT,
        &[&ap("l17"), "us.f1116.amt.l18"],
        move |c| {
            Value::Rate(ratio_4(
                c.get_money(&format!("us.f1116.amt.{cat}.l17")),
                c.get_money("us.f1116.amt.l18"),
            ))
        },
    )?;
    money(
        g,
        &ap("l24"),
        &format!("AMT Form 1116 ({cat}) Line 24"),
        "min(line 14, round(AMT line 20 * AMT line 19))",
        CITE_AMT,
        &[&p("l14"), "us.f1116.amt.l20", &ap("l19")],
        move |c| {
            let l14 = c.get_money(&format!("us.f1116.{cat}.l14")).non_negative();
            let l20 = c.get_money("us.f1116.amt.l20").non_negative();
            let r = c
                .get_rate(&format!("us.f1116.amt.{cat}.l19"))
                .unwrap_or(Rate::ZERO);
            l14.min(l20.mul_rate_dollars(r))
        },
    )?;

    Ok(())
}
