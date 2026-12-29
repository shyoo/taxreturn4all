//! Form 1116 — Foreign Tax Credit (`section_951a`, `branch`, `passive`, `general` + AMT Form 1116, TY2026).
//!
//! Coordinates with `foreign_tax_credit.rs` and `f6251.rs`:
//! - Preserves `IRC § 904(j)` direct election (`<= $300 / $600 MFJ`) when eligible (disabled whenever
//!   `section_951a` or `branch` has activity).
//! - Computes full Form 1116 for `cat in {section_951a, branch, passive, general}` (`Parts I–IV`)
//!   including `P.L. 119-21 § 70323` NCTI, `§ 70311` (`IRC § 904(b)(5)` zero indirect/interest
//!   allocation for `section_951a`), `IRC § 904(c)` zero carryover for `section_951a`, `§ 70312`
//!   (`IRC § 960(d)(4)` `10%` PTEP withholding disallowance), `§ 904(b)(6)` Line 18 senior addback,
//!   `§ 68` itemized deduction scaling, and `§ 904(b)(2)(B)` QDCG `< $20,000` exception gate.
//! - Computes AMT Form 1116 (`us.f1116.amt.*`) supporting both full `§ 59(a)(1)` AMT re-computation
//!   and the `§ 59(a)(3)` Simplified Limitation Election (`us.f6251.amt_ftc_simplified`), strictly
//!   acyclic with `f6251.rs`.

use super::{bool_node, copy, money, node, status, sum, unsupported};
use crate::{Phase3Params, Phase5Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::international_credits::{
    DirectFtcParams, apply_f1116_sec68_scale, compute_f1116_apportioned_deductions,
    compute_f1116_credit_l24, compute_f1116_home_mortgage_interest, compute_f1116_income_ratio,
    compute_f1116_limitation_l21, compute_f1116_net_credit_l35, compute_f1116_net_taxes_l14,
    compute_f1116_other_interest, compute_f1116_ptep_creditable_tax,
    compute_f1116_sec68_scale_rate, compute_f1116_worldwide_taxable_income,
    f1116_qdcg_exception_applies, is_direct_ftc_election_eligible,
};

fn exact_rate(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn from_exact(r: ExactRate) -> Rate {
    Rate::new(r.num, r.den)
}

const CITE: &str = "irs.dft.f1116.2026, pp. 1-3; irs.dft.i1116.2026, pp. 2-5, 7, 11-12, 19-29; congress.usc26.2026 §§ 904(b)(2)(B), 904(b)(5), 904(b)(6), 904(c), 904(d), 904(j), 960(d)(4)";
const CITE_951A: &str = "irs.dft.f1116.2026, pp. 1-3; irs.dft.i1116.2026, pp. 2, 4, 7, 19-22; congress.pl119-21.2025 §§ 70311-70312, 70323, pp. 132-136; congress.usc26.2026 §§ 904(b)(5), 904(c), 951A, 960(d)(4)";
const CITE_AMT: &str = "irs.dft.i6251.2026, pp. 10-12; irs.dft.f6251.2026, Line 8; congress.usc26.2026 §§ 56(b)(1), 59(a)(1)-(3)";

pub(super) const CATS: [&str; 4] = ["section_951a", "branch", "passive", "general"];
const COUNTRIES: [&str; 3] = ["A", "B", "C"];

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
    let explicit = (c.get_money(&format!("us.f1116.{cat}.gross_foreign_income"))
        + c.get_money(&format!("us.f1116.{cat}.l1a_input"))
        + country_sum(c, cat, "gross_income"))
    .non_negative();
    if cat == "section_951a" && explicit.is_zero() {
        c.get_money("us.sch1.l8o").non_negative()
    } else {
        explicit
    }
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

fn has_category_activity(c: &EvalContext, cat: &str) -> bool {
    let gross = cat_gross_foreign_income(c, cat);
    let mut taxes = c
        .get_money(&format!("us.f1116.{cat}.tax_paid"))
        .non_negative()
        + c.get_money(&format!("us.f1116.{cat}.l8_input"))
            .non_negative()
        + country_sum(c, cat, "tax_paid");
    if cat == "section_951a" {
        taxes += c
            .get_money("us.f1116.section_951a.ptep_post_062825_tax_paid")
            .non_negative();
    }
    gross > Money::ZERO || taxes > Money::ZERO
}

fn direct_statement_taxes(c: &EvalContext) -> Money {
    (c.sum_money("us.1099-div.*.box7")
        + c.sum_money("us.1099-int.*.box6")
        + c.get_money("us.foreign_tax.paid_direct"))
    .non_negative()
}

/// Evaluates whether the `IRC § 904(j)` direct no-Form-1116 election applies.
pub(super) fn direct_election_applies(c: &EvalContext) -> bool {
    let any_cat_activity = has_category_activity(c, "section_951a")
        || has_category_activity(c, "branch")
        || has_category_activity(c, "general")
        || has_category_activity(c, "passive");
    let paid = direct_statement_taxes(c);
    let fp = &Phase3Params::load().f1116;
    let ind_ok = c
        .get("us.foreign_tax.is_eligible_individual")
        .as_bool()
        .unwrap_or(true);
    let div_ok = c
        .query("us.1099-div.*.foreign_tax.is_eligible")
        .into_iter()
        .all(|(_, v)| v.as_bool().unwrap_or(true));
    let has_disq_adj = !c.get_money("us.f1116.passive.l12_input").is_zero()
        || !c.get_money("us.f1116.passive.tax_reductions").is_zero()
        || !c.get_money("us.f1116.passive.l10_input").is_zero()
        || c.get_bool("us.f1116.has_redetermination");
    is_direct_ftc_election_eligible(
        paid.cents(),
        status(c) == FilingStatus::Mfj,
        c.get_bool("us.f1116.elect_full_form"),
        any_cat_activity,
        ind_ok,
        div_ok,
        has_disq_adj,
        DirectFtcParams {
            direct_credit_limit_single_cents: fp.direct_credit_limit_single.cents(),
            direct_credit_limit_mfj_cents: fp.direct_credit_limit_mfj.cents(),
        },
    )
}

fn sec68_scale_rate(c: &EvalContext) -> Option<ExactRate> {
    compute_f1116_sec68_scale_rate(
        c.get_bool("us.f1040.itemizes"),
        c.get_money("us.scha.ws.pre_sec68_total").cents(),
        c.get_money("us.scha.ws.sec68.reduction").cents(),
    )
}

fn scale_if_sec68(m: Money, scale: Option<ExactRate>) -> Money {
    Money::from_cents(apply_f1116_sec68_scale(m.cents(), scale))
}

/// Registers Form 1116 multi-basket (`section_951a`, `branch`, `passive`, `general`)
/// and AMT Form 1116 (`us.f1116.amt.*`) computations (`Parts I–IV`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let global_inputs = [
        (
            "us.f1116.elect_full_form",
            "Elect to file Form 1116 even if <= $300/$600",
        ),
        (
            "us.f1116.gross_worldwide_income",
            "Optional worldwide gross income override for Line 3e",
        ),
        ("us.f1116.category", "Form 1116 basket category override"),
        (
            "us.f1116.has_redetermination",
            "Has foreign tax redetermination (Schedule C)",
        ),
        (
            "us.f1116.contested_taxes_f7204",
            "Has contested foreign taxes (Form 7204)",
        ),
        (
            "us.f1116.has_carryover_or_carryback",
            "Claims Form 1116 Schedule B carryover/carryback",
        ),
        (
            "us.f1116.non_usd_unconverted",
            "Has foreign taxes not converted to USD",
        ),
        (
            "us.f1116.line_i_inventory_sourcing",
            "U.S.-produced inventory § 904(b)(6) sourcing",
        ),
        (
            "us.f1116.special_rules_flag",
            "§§ 960(c), 962, 909, or 901(m) special rules",
        ),
        ("us.f1116.l34", "International boycott reduction (Line 34)"),
        (
            "us.f1116.section_951a.ptep_post_062825_tax_paid",
            "Post-6/28/2025 § 951A PTEP withholding tax paid (subject to 10% disallowance)",
        ),
        (
            "us.f1116.section_951a.elects_sec962",
            "Elects IRC § 962 corporate-rate taxation on § 951A inclusion",
        ),
        (
            "us.f1116.section_951a.sec250_deduction",
            "IRC § 250(a)(1)(B) deduction on § 951A inclusion",
        ),
        (
            "us.f1116.amt.gross_worldwide_income",
            "Optional AMT worldwide gross income override for AMT Form 1116 Line 3e",
        ),
        (
            "us.f1116.sanctioned.*",
            "Category e (§ 901(j)) input (unsupported)",
        ),
        (
            "us.f1116.treaty.*",
            "Category f (Treaty-resourced) input (unsupported)",
        ),
        (
            "us.f1116.lump_sum.*",
            "Category g (Form 4972) input (unsupported)",
        ),
    ];
    for (id, label) in global_inputs {
        g.register_input(id, label);
    }

    for cat in CATS {
        for field in [
            "gross_foreign_income",
            "l1a_input",
            "l1b",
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
            for field in [
                "name",
                "gross_income",
                "tax_paid",
                "definitely_related_deductions",
            ] {
                let id = format!("us.f1116.{cat}.country.{col}.{field}");
                g.register_input(&id, &id);
            }
        }
        for field in [
            "gross_foreign_income",
            "l1a_input",
            "l2_input",
            "l3a_override",
            "l3b_override",
            "l4b_input",
            "l8_input",
            "l10_input",
            "l12_input",
            "l13_input",
            "l16_input",
            "foreign_qualified_dividends",
            "foreign_capital_gain_net",
        ] {
            let id = format!("us.f1116.amt.{cat}.{field}");
            g.register_input(&id, &id);
        }
    }

    let mut direct_deps = vec![
        "us.filing_status".to_string(),
        "us.f1116.elect_full_form".to_string(),
        "us.f1116.has_redetermination".to_string(),
        "us.foreign_tax.is_eligible_individual".to_string(),
        "us.foreign_tax.paid_direct".to_string(),
        "us.1099-div.*.box7".to_string(),
        "us.1099-div.*.foreign_tax.is_eligible".to_string(),
        "us.1099-int.*.box6".to_string(),
        "us.sch1.l8o".to_string(),
        "us.f1116.section_951a.ptep_post_062825_tax_paid".to_string(),
        "us.f1116.passive.l10_input".to_string(),
        "us.f1116.passive.l12_input".to_string(),
        "us.f1116.passive.tax_reductions".to_string(),
    ];
    for cat in CATS {
        direct_deps.push(format!("us.f1116.{cat}.gross_foreign_income"));
        direct_deps.push(format!("us.f1116.{cat}.l1a_input"));
        direct_deps.push(format!("us.f1116.{cat}.tax_paid"));
        direct_deps.push(format!("us.f1116.{cat}.l8_input"));
        for col in COUNTRIES {
            direct_deps.push(format!("us.f1116.{cat}.country.{col}.gross_income"));
            direct_deps.push(format!("us.f1116.{cat}.country.{col}.tax_paid"));
        }
    }
    let direct_dep_refs: Vec<&str> = direct_deps.iter().map(String::as_str).collect();
    bool_node(
        g,
        "us.f1116.direct_election_applied",
        "IRC § 904(j) direct foreign tax credit election applies",
        "True when passive qualified statement foreign taxes <= $300 ($600 MFJ) and Form 1116 not required",
        CITE,
        &direct_dep_refs,
        direct_election_applies,
    )?;

    // Line 18: Worldwide taxable income before exemptions + Schedule 1-A senior deduction addback (§ 904(b)(6))
    money(
        g,
        "us.f1116.l18",
        "Form 1116 Line 18: Worldwide taxable income (§ 904(b)(6) senior addback)",
        "max(0, (us.f1040.l11b - us.f1040.l14) + us.sch1a.l37)",
        CITE,
        &["us.f1040.l11b", "us.f1040.l14", "us.sch1a.l37"],
        |c| {
            Money::from_cents(compute_f1116_worldwide_taxable_income(
                c.get_money("us.f1040.l11b").cents(),
                c.get_money("us.f1040.l14").cents(),
                c.get_money("us.sch1a.l37").cents(),
            ))
        },
    )?;

    // Line 20: U.S. tax before credits (Form 1040 line 16 + Schedule 2 line 1z)
    sum(
        g,
        "us.f1116.l20",
        "Form 1116 Line 20: U.S. regular tax before credits",
        "Form 1040 line 16 + Schedule 2 line 1z",
        CITE,
        &["us.f1040.l16", "us.sch2.l1z"],
    )?;

    // Total gross foreign income across all 4 active baskets for the $5,000 interest exemption check
    let mut gross_all_deps = vec!["us.sch1.l8o".to_string()];
    for cat in CATS {
        gross_all_deps.push(format!("us.f1116.{cat}.gross_foreign_income"));
        gross_all_deps.push(format!("us.f1116.{cat}.l1a_input"));
        for col in COUNTRIES {
            gross_all_deps.push(format!("us.f1116.{cat}.country.{col}.gross_income"));
        }
    }
    let gross_all_refs: Vec<&str> = gross_all_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f1116.total_gross_foreign_income",
        "Total gross foreign-source income across Form 1116 baskets",
        "Used for the $5,000 interest apportionment exception (Lines 4a-4b)",
        CITE,
        &gross_all_refs,
        |c| {
            CATS.iter()
                .map(|cat| cat_gross_foreign_income(c, cat))
                .sum()
        },
    )?;

    for cat in CATS {
        register_category(g, cat)?;
    }

    // Scope & § 904(b)(2)(B) QDCG / non-core basket checks (strictly independent of f6251.l7 to prevent cycles)
    let mut scope_deps = vec![
        "us.filing_status".to_string(),
        "us.f1116.direct_election_applied".to_string(),
        "us.f1116.l18".to_string(),
        "us.f1116.category".to_string(),
        "us.f1116.has_redetermination".to_string(),
        "us.f1116.contested_taxes_f7204".to_string(),
        "us.f1116.has_carryover_or_carryback".to_string(),
        "us.f1116.non_usd_unconverted".to_string(),
        "us.f1116.line_i_inventory_sourcing".to_string(),
        "us.f1116.special_rules_flag".to_string(),
        "us.f1116.l34".to_string(),
        "us.f1116.section_951a.elects_sec962".to_string(),
        "us.f1116.section_951a.sec250_deduction".to_string(),
        "us.f1116.sanctioned.*".to_string(),
        "us.f1116.treaty.*".to_string(),
        "us.f1116.lump_sum.*".to_string(),
        "us.tax_calc.method".to_string(),
        "us.f1040.ws.qdcgt.l5".to_string(),
        "us.schd.ws.tax.l18".to_string(),
        "us.f2555.filed".to_string(),
        "us.foreign_tax.paid_direct".to_string(),
        "us.1099-div.*.box7".to_string(),
        "us.1099-int.*.box6".to_string(),
        "us.f1040.itemizes".to_string(),
        "us.scha.ws.sec68.reduction".to_string(),
        "us.scha.l4".to_string(),
        "us.scha.l7".to_string(),
        "us.scha.l10".to_string(),
        "us.scha.l15".to_string(),
        "us.scha.l17z".to_string(),
    ];
    for cat in CATS {
        for suf in [
            "l1a",
            "l14",
            "l15",
            "l17",
            "foreign_qualified_dividends",
            "foreign_capital_gain_net",
            "foreign_qdcg_confirmed_zero",
        ] {
            scope_deps.push(format!("us.f1116.{cat}.{suf}"));
        }
    }
    let scope_dep_refs: Vec<&str> = scope_deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f1116.supported_scope",
        "Form 1116 scope and § 904(b)(2)(B) gate checks",
        "Enforces § 904(b)(2)(B) QDCG < $20k exception, Schedule B/C, Form 2555, § 962/§ 250, and remaining non-core basket gates",
        CITE,
        &scope_dep_refs,
        |c| {
            for pat in [
                "us.f1116.sanctioned.*",
                "us.f1116.treaty.*",
                "us.f1116.lump_sum.*",
            ] {
                for (id, v) in c.query(pat) {
                    if !matches!(v, Value::Absent | Value::Bool(false))
                        && !matches!(v, Value::Money(m) if *m == Money::ZERO)
                    {
                        unsupported(c, id, CITE);
                    }
                }
            }
            if c.get_bool("us.f1116.section_951a.elects_sec962") {
                unsupported(c, "us.f1116.section_951a.elects_sec962", CITE_951A);
            }
            if c.get_money("us.f1116.section_951a.sec250_deduction") > Money::ZERO {
                unsupported(c, "us.f1116.section_951a.sec250_deduction", CITE_951A);
            }
            if let Some(cat_ov) = c.get_str("us.f1116.category")
                && !cat_ov.trim().is_empty()
                && !matches!(
                    cat_ov.trim(),
                    "section_951a" | "branch" | "passive" | "general"
                )
            {
                unsupported(c, "us.f1116.category", CITE);
            }
            for flag in [
                "us.f1116.has_redetermination",
                "us.f1116.contested_taxes_f7204",
                "us.f1116.has_carryover_or_carryback",
                "us.f1116.non_usd_unconverted",
                "us.f1116.line_i_inventory_sourcing",
                "us.f1116.special_rules_flag",
            ] {
                if c.get_bool(flag) {
                    unsupported(c, flag, CITE);
                }
            }
            if c.get_money("us.f1116.l34") > Money::ZERO {
                unsupported(c, "us.f1116.l34", CITE);
            }

            if c.get_bool("us.f1116.direct_election_applied") {
                return Value::Bool(true);
            }

            let any_gross = CATS
                .iter()
                .any(|cat| c.get_money(&format!("us.f1116.{cat}.l1a")) > Money::ZERO);
            let any_tax = CATS
                .iter()
                .any(|cat| c.get_money(&format!("us.f1116.{cat}.l14")) > Money::ZERO);
            let filing_1116 = any_gross || any_tax || direct_statement_taxes(c) > Money::ZERO;

            if !filing_1116 {
                return Value::Bool(true);
            }

            if c.get_bool("us.f2555.filed") {
                unsupported(c, "us.f2555.filed", CITE);
            }
            // § 68 multi-line apportionment check applies to branch, passive, general (not section_951a where l3g=l4a=$0)
            let has_non951a_activity = ["branch", "passive", "general"].iter().any(|cat| {
                c.get_money(&format!("us.f1116.{cat}.l1a")) > Money::ZERO
                    || c.get_money(&format!("us.f1116.{cat}.l14")) > Money::ZERO
            });
            if has_non951a_activity
                && c.get_bool("us.f1040.itemizes")
                && c.get_money("us.scha.ws.sec68.reduction") > Money::ZERO
            {
                let nonzero_lines = [
                    "us.scha.l4",
                    "us.scha.l7",
                    "us.scha.l10",
                    "us.scha.l15",
                    "us.scha.l17z",
                ]
                .iter()
                .filter(|id| c.get_money(id) > Money::ZERO)
                .count();
                if nonzero_lines > 1 {
                    unsupported(c, "us.scha.ws.sec68.reduction", CITE);
                }
            }
            // If direct taxes > $300/$600 were provided without any Form 1116 gross income, flag Unsupported
            if direct_statement_taxes(c) > Money::ZERO && !any_gross {
                c.emit_unsupported(
                    "Form 1116 requires foreign-source gross income (us.f1116.passive.gross_foreign_income) when foreign taxes exceed the § 904(j) direct limit",
                    vec!["us.f1116.passive.gross_foreign_income".into()],
                    Some(CITE.into()),
                );
            }

            // U.S. source loss check (combined foreign taxable > worldwide taxable)
            let tot_foreign_ti: Money = CATS
                .iter()
                .map(|cat| c.get_money(&format!("us.f1116.{cat}.l17")))
                .sum();
            if tot_foreign_ti > c.get_money("us.f1116.l18")
                && c.get_money("us.f1116.l18") > Money::ZERO
            {
                unsupported(c, "us.f1116.l18", CITE);
            }

            // § 904(b)(2)(B) QDCG Rate-Differential Adjustment Gate
            let method = c.get_str("us.tax_calc.method").unwrap_or("rate_schedule");
            if method != "rate_schedule" {
                let foreign_qdcg: Money = CATS
                    .iter()
                    .map(|cat| {
                        c.get_money(&format!("us.f1116.{cat}.foreign_qualified_dividends"))
                            + c.get_money(&format!("us.f1116.{cat}.foreign_capital_gain_net"))
                    })
                    .sum();
                let has_1099_div_ftc = c.sum_money("us.1099-div.*.box7") > Money::ZERO;
                let confirmed_zero = CATS
                    .iter()
                    .any(|cat| c.get_bool(&format!("us.f1116.{cat}.foreign_qdcg_confirmed_zero")))
                    || (foreign_qdcg == Money::ZERO && !has_1099_div_ftc);
                if foreign_qdcg != Money::ZERO || !confirmed_zero {
                    let fp = &Phase3Params::load().f1116;
                    let ord_line = if method == "schd_tax_ws" {
                        c.get_money("us.schd.ws.tax.l18")
                    } else {
                        c.get_money("us.f1040.ws.qdcgt.l5")
                    };
                    let exc_ok = f1116_qdcg_exception_applies(
                        foreign_qdcg.cents(),
                        fp.qdcg_exception_foreign_gain_limit.cents(),
                        ord_line.cents(),
                        fp.qdcg_ordinary_ceiling(status(c)).cents(),
                    );
                    if !exc_ok {
                        unsupported(c, "us.f1116.passive.foreign_capital_gain_net", CITE);
                    }
                }
            }

            Value::Bool(true)
        },
    )?;

    // Part IV Summary (Lines 25–35)
    copy(g, "us.f1116.l25", "us.f1116.section_951a.l24", CITE_951A)?;
    copy(g, "us.f1116.l26", "us.f1116.branch.l24", CITE)?;
    copy(g, "us.f1116.l27", "us.f1116.passive.l24", CITE)?;
    copy(g, "us.f1116.l28", "us.f1116.general.l24", CITE)?;
    for n in [29, 30, 31] {
        money(
            g,
            &format!("us.f1116.l{n}"),
            &format!("Form 1116 Line {n}"),
            "$0 in core scope",
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }
    sum(
        g,
        "us.f1116.l32",
        "Form 1116 Line 32: Total foreign tax credits before tax cap",
        "Lines 25 through 31",
        CITE,
        &[
            "us.f1116.l25",
            "us.f1116.l26",
            "us.f1116.l27",
            "us.f1116.l28",
            "us.f1116.l29",
            "us.f1116.l30",
            "us.f1116.l31",
        ],
    )?;
    super::minimum(
        g,
        "us.f1116.l33",
        "Form 1116 Line 33: Smaller of Line 20 or Line 32",
        CITE,
        "us.f1116.l20",
        "us.f1116.l32",
    )?;
    money(
        g,
        "us.f1116.l35",
        "Form 1116 Line 35: Total Foreign Tax Credit",
        "max(0, Line 33 - Line 34) (-> Schedule 3 line 1)",
        CITE,
        &["us.f1116.l33", "us.f1116.l34", "us.f1116.supported_scope"],
        |c| {
            let _ = c.get("us.f1116.supported_scope");
            Money::from_cents(compute_f1116_net_credit_l35(
                c.get_money("us.f1116.l33").cents(),
                c.get_money("us.f1116.l34").cents(),
            ))
        },
    )?;

    // AMT Form 1116 (`us.f1116.amt.*`)
    register_amt_f1116(g)?;

    Ok(())
}

fn register_category(g: &mut Graph, cat: &'static str) -> Result<(), GraphError> {
    let p = |s: &str| format!("us.f1116.{cat}.{s}");
    let is_951a = cat == "section_951a";
    let cite = if is_951a { CITE_951A } else { CITE };

    // Line 1a: Gross foreign income in basket
    let mut l1a_deps = vec![p("gross_foreign_income"), p("l1a_input"), p("l1b")];
    if is_951a {
        l1a_deps.push("us.sch1.l8o".into());
    }
    for col in COUNTRIES {
        l1a_deps.push(p(&format!("country.{col}.gross_income")));
    }
    let l1a_refs: Vec<&str> = l1a_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l1a"),
        &format!("Form 1116 ({cat}) Line 1a: Gross foreign-source income"),
        "Sum of country A-C and basket gross foreign-source income",
        cite,
        &l1a_refs,
        move |c| {
            let amt = cat_gross_foreign_income(c, cat);
            let l1b = c.get_money(&format!("us.f1116.{cat}.l1b")).non_negative();
            if l1b >= Phase3Params::load().f1116.alt_comp_sourcing_threshold {
                unsupported(c, &format!("us.f1116.{cat}.l1b"), cite);
            }
            amt
        },
    )?;

    // Line 2: Definitely related deductions
    let mut l2_deps = vec![p("l2_input")];
    for col in COUNTRIES {
        l2_deps.push(p(&format!("country.{col}.definitely_related_deductions")));
    }
    let l2_refs: Vec<&str> = l2_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l2"),
        &format!("Form 1116 ({cat}) Line 2: Definitely related deductions"),
        "Deductions definitely related to Line 1a (excl. interest)",
        cite,
        &l2_refs,
        move |c| {
            c.get_money(&format!("us.f1116.{cat}.l2_input"))
                .non_negative()
                + country_sum(c, cat, "definitely_related_deductions")
        },
    )?;

    // Line 3a & 3b & 3g: $0 for section_951a under IRC § 904(b)(5)(C)
    if is_951a {
        money(
            g,
            &p("l3a"),
            "Form 1116 (section_951a) Line 3a",
            "$0 under IRC § 904(b)(5)(C) (non-directly-allocable deductions allocated only to U.S. source)",
            CITE_951A,
            &[],
            |_| Money::ZERO,
        )?;
        money(
            g,
            &p("l3b"),
            "Form 1116 (section_951a) Line 3b",
            "$0 under IRC § 904(b)(5)(C)",
            CITE_951A,
            &[],
            |_| Money::ZERO,
        )?;
    } else {
        money(
            g,
            &p("l3a"),
            &format!("Form 1116 ({cat}) Line 3a: Standard deduction / certain itemized"),
            "Standard deduction (excl. § 170(p)) or medical + sales/real estate/personal property taxes",
            CITE,
            &[
                &p("l3a_override"),
                "us.f1040.itemizes",
                "us.std_deduction.total",
                "us.scha.l4",
                "us.scha.sales_tax_election",
                "us.scha.taxes.sales",
                "us.scha.l5b",
                "us.scha.l5c",
                "us.scha.ws.sec68.reduction",
                "us.scha.ws.pre_sec68_total",
                "us.scha.l7",
                "us.scha.l10",
                "us.scha.l15",
                "us.scha.l17z",
            ],
            move |c| {
                let ov = format!("us.f1116.{cat}.l3a_override");
                if !c.get(&ov).is_absent() {
                    return c.get_money(&ov).non_negative();
                }
                if !c.get_bool("us.f1040.itemizes") {
                    return c.get_money("us.std_deduction.total").non_negative();
                }
                let sales = if c.get_bool("us.scha.sales_tax_election") {
                    c.get_money("us.scha.taxes.sales").non_negative()
                } else {
                    Money::ZERO
                };
                let base = c.get_money("us.scha.l4").non_negative()
                    + sales
                    + c.get_money("us.scha.l5b").non_negative()
                    + c.get_money("us.scha.l5c").non_negative();
                scale_if_sec68(base, sec68_scale_rate(c))
            },
        )?;

        money(
            g,
            &p("l3b"),
            &format!("Form 1116 ({cat}) Line 3b: Other deductions not definitely related"),
            "Schedule 1 adjustments (excl. SLI l21) + charity + other Sch A (excl. Sch 1-A senior & car loan)",
            CITE,
            &[
                &p("l3b_override"),
                &p("other_deductions_3b"),
                "us.f1040.itemizes",
                "us.sch1.l26",
                "us.sch1.l21",
                "us.scha.l15",
                "us.scha.l17z",
                "us.f1040.charity_non_itemizer",
                "us.scha.ws.sec68.reduction",
                "us.scha.ws.pre_sec68_total",
                "us.scha.l4",
                "us.scha.l7",
                "us.scha.l10",
            ],
            move |c| {
                let ov = format!("us.f1116.{cat}.l3b_override");
                if !c.get(&ov).is_absent() {
                    return c.get_money(&ov).non_negative();
                }
                let sch1_other =
                    (c.get_money("us.sch1.l26") - c.get_money("us.sch1.l21")).non_negative();
                let extra = c
                    .get_money(&format!("us.f1116.{cat}.other_deductions_3b"))
                    .non_negative();
                let ded_part = if c.get_bool("us.f1040.itemizes") {
                    let raw = c.get_money("us.scha.l15").non_negative()
                        + c.get_money("us.scha.l17z").non_negative();
                    scale_if_sec68(raw, sec68_scale_rate(c))
                } else {
                    c.get_money("us.f1040.charity_non_itemizer").non_negative()
                };
                sch1_other + ded_part + extra
            },
        )?;
    }

    sum(
        g,
        &p("l3c"),
        &format!("Form 1116 ({cat}) Line 3c"),
        "Line 3a + Line 3b",
        cite,
        &[&p("l3a"), &p("l3b")],
    )?;
    copy(g, &p("l3d"), &p("l1a"), cite)?;
    money(
        g,
        &p("l3e"),
        &format!("Form 1116 ({cat}) Line 3e: Worldwide gross income"),
        "Form 1040 line 9 total income (or explicit worldwide override)",
        cite,
        &["us.f1040.l9", "us.f1116.gross_worldwide_income"],
        |c| {
            if !c.get("us.f1116.gross_worldwide_income").is_absent() {
                c.get_money("us.f1116.gross_worldwide_income")
                    .non_negative()
            } else {
                c.get_money("us.f1040.l9").non_negative()
            }
        },
    )?;

    node(
        g,
        &p("l3f"),
        &format!("Form 1116 ({cat}) Line 3f: Foreign-to-worldwide gross ratio"),
        "min(1, round_4_dec(Line 3d / Line 3e))",
        cite,
        &[&p("l3d"), &p("l3e")],
        move |c| {
            let d = c.get_money(&format!("us.f1116.{cat}.l3d")).non_negative();
            let e = c.get_money(&format!("us.f1116.{cat}.l3e")).non_negative();
            let places = Phase3Params::load().f1116.ratio_places;
            Value::Rate(from_exact(compute_f1116_income_ratio(
                d.cents(),
                e.cents(),
                places,
            )))
        },
    )?;

    money(
        g,
        &p("l3g"),
        &format!("Form 1116 ({cat}) Line 3g: Apportioned general deductions"),
        "round(Line 3c * Line 3f) ($0 for section_951a under § 904(b)(5)(C))",
        cite,
        &[&p("l3c"), &p("l3f")],
        move |c| {
            let l3c = c.get_money(&format!("us.f1116.{cat}.l3c"));
            let l3f = c
                .get_rate(&format!("us.f1116.{cat}.l3f"))
                .unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f1116_apportioned_deductions(
                l3c.cents(),
                exact_rate(l3f),
                is_951a,
            ))
        },
    )?;

    // Lines 4a & 4b: Interest apportionment ($5,000 gross foreign income exemption; $0 & Error on explicit input for section_951a under § 904(b)(5)(B))
    if is_951a {
        money(
            g,
            &p("l4a"),
            "Form 1116 (section_951a) Line 4a",
            "$0 under IRC § 904(b)(5)(B)",
            CITE_951A,
            &[],
            |_| Money::ZERO,
        )?;
        money(
            g,
            &p("l4b"),
            "Form 1116 (section_951a) Line 4b",
            "$0 under IRC § 904(b)(5)(B) (blocking Error if interest allocated)",
            CITE_951A,
            &[&p("l4b_input"), &p("apportioned_other_interest")],
            |c| {
                let l4b_in = c.get_money("us.f1116.section_951a.l4b_input");
                let app_in = c.get_money("us.f1116.section_951a.apportioned_other_interest");
                if l4b_in > Money::ZERO || app_in > Money::ZERO {
                    let bad_id = if l4b_in > Money::ZERO {
                        "us.f1116.section_951a.l4b_input"
                    } else {
                        "us.f1116.section_951a.apportioned_other_interest"
                    };
                    c.emit_error(
                        "IRC § 904(b)(5)(B) prohibits allocating or apportioning interest expense to § 951A NCTI income",
                        vec![bad_id.into()],
                        Some(CITE_951A.into()),
                    );
                }
                Money::ZERO
            },
        )?;
    } else {
        money(
            g,
            &p("l4a"),
            &format!("Form 1116 ({cat}) Line 4a: Apportioned home mortgage interest"),
            "$0 if total gross foreign income <= $5,000; else round(scha.l8e * l3f)",
            CITE,
            &[
                "us.f1116.total_gross_foreign_income",
                "us.f1040.itemizes",
                "us.scha.l8e",
                &p("l3f"),
                "us.scha.ws.sec68.reduction",
                "us.scha.ws.pre_sec68_total",
                "us.scha.l4",
                "us.scha.l7",
                "us.scha.l10",
                "us.scha.l15",
                "us.scha.l17z",
            ],
            move |c| {
                let exempt = Phase3Params::load()
                    .f1116
                    .gross_foreign_income_interest_exempt_threshold;
                let l3f = c
                    .get_rate(&format!("us.f1116.{cat}.l3f"))
                    .unwrap_or(Rate::ZERO);
                Money::from_cents(compute_f1116_home_mortgage_interest(
                    c.get_money("us.scha.l8e").cents(),
                    exact_rate(l3f),
                    c.get_money("us.f1116.total_gross_foreign_income").cents(),
                    exempt.cents(),
                    c.get_bool("us.f1040.itemizes"),
                    is_951a,
                    sec68_scale_rate(c),
                ))
            },
        )?;

        money(
            g,
            &p("l4b"),
            &format!("Form 1116 ({cat}) Line 4b: Apportioned other interest"),
            "$0 if total gross foreign income <= $5,000; else apportioned SLI (sch1.l21), car loan (sch1a.l30), & investment interest + explicit l4b",
            CITE,
            &[
                "us.f1116.total_gross_foreign_income",
                &p("l1a"),
                &p("l4b_input"),
                &p("apportioned_other_interest"),
                &p("interest_asset_ratio"),
                "us.sch1.l21",
                "us.sch1a.l30",
                "us.scha.l9",
            ],
            move |c| {
                let exempt = Phase3Params::load()
                    .f1116
                    .gross_foreign_income_interest_exempt_threshold;
                let tot_gross = c.get_money("us.f1116.total_gross_foreign_income");
                let cat_l1a = c.get_money(&format!("us.f1116.{cat}.l1a"));
                let explicit = (c.get_money(&format!("us.f1116.{cat}.l4b_input"))
                    + c.get_money(&format!("us.f1116.{cat}.apportioned_other_interest")))
                .non_negative();
                let other_int = c.get_money("us.sch1.l21").non_negative()
                    + c.get_money("us.sch1a.l30").non_negative()
                    + c.get_money("us.scha.l9").non_negative();
                let asset_ratio = c
                    .get(&format!("us.f1116.{cat}.interest_asset_ratio"))
                    .as_rate()
                    .map(exact_rate);
                if tot_gross > exempt
                    && !cat_l1a.is_zero()
                    && explicit.is_zero()
                    && !other_int.is_zero()
                    && asset_ratio.is_none()
                {
                    unsupported(c, &format!("us.f1116.{cat}.interest_asset_ratio"), CITE);
                }
                Money::from_cents(compute_f1116_other_interest(
                    tot_gross.cents(),
                    exempt.cents(),
                    cat_l1a.cents(),
                    explicit.cents(),
                    other_int.cents(),
                    asset_ratio,
                    is_951a,
                ))
            },
        )?;
    }

    money(
        g,
        &p("l5"),
        &format!("Form 1116 ({cat}) Line 5: Foreign losses"),
        "Unsupported when > 0",
        cite,
        &[&p("l5_input"), &p("foreign_losses")],
        move |c| {
            let l5 = (c.get_money(&format!("us.f1116.{cat}.l5_input"))
                + c.get_money(&format!("us.f1116.{cat}.foreign_losses")))
            .non_negative();
            if l5 > Money::ZERO {
                unsupported(c, &format!("us.f1116.{cat}.l5_input"), cite);
            }
            l5
        },
    )?;

    sum(
        g,
        &p("l6"),
        &format!("Form 1116 ({cat}) Line 6: Total deductions and losses"),
        "Lines 2 + 3g + 4a + 4b + 5",
        cite,
        &[&p("l2"), &p("l3g"), &p("l4a"), &p("l4b"), &p("l5")],
    )?;

    money(
        g,
        &p("l7"),
        &format!("Form 1116 ({cat}) Line 7: Foreign taxable income"),
        "Line 1a - Line 6",
        cite,
        &[&p("l1a"), &p("l6")],
        move |c| {
            c.get_money(&format!("us.f1116.{cat}.l1a")) - c.get_money(&format!("us.f1116.{cat}.l6"))
        },
    )?;

    // Part II: Foreign Taxes Paid or Accrued
    let mut l8_deps = vec![
        p("tax_paid"),
        p("l8_input"),
        "us.f1116.direct_election_applied".into(),
        "us.1099-div.*.box7".into(),
        "us.1099-int.*.box6".into(),
        "us.foreign_tax.paid_direct".into(),
    ];
    if is_951a {
        l8_deps.push(p("ptep_post_062825_tax_paid"));
    }
    for col in COUNTRIES {
        l8_deps.push(p(&format!("country.{col}.tax_paid")));
    }
    let l8_refs: Vec<&str> = l8_deps.iter().map(String::as_str).collect();
    money(
        g,
        &p("l8"),
        &format!("Form 1116 ({cat}) Line 8: Creditable foreign taxes paid or accrued"),
        "Sum of country A-C and basket foreign taxes paid (less 10% § 960(d)(4) disallowance on post-6/28/2025 PTEP)",
        cite,
        &l8_refs,
        move |c| {
            let mut explicit = (c.get_money(&format!("us.f1116.{cat}.tax_paid"))
                + c.get_money(&format!("us.f1116.{cat}.l8_input"))
                + country_sum(c, cat, "tax_paid"))
            .non_negative();
            if is_951a {
                let ptep_raw = c
                    .get_money("us.f1116.section_951a.ptep_post_062825_tax_paid")
                    .non_negative();
                let rate = Phase5Params::load().f1116_phase5.ptep_creditable_rate;
                explicit += Money::from_cents(compute_f1116_ptep_creditable_tax(
                    ptep_raw.cents(),
                    exact_rate(rate),
                ));
            }
            if explicit > Money::ZERO || cat != "passive" {
                return explicit;
            }
            if !c.get_bool("us.f1116.direct_election_applied") {
                direct_statement_taxes(c)
            } else {
                Money::ZERO
            }
        },
    )?;

    copy(g, &p("l9"), &p("l8"), cite)?;
    money(
        g,
        &p("l10"),
        &format!("Form 1116 ({cat}) Line 10: Carryback and carryover"),
        if is_951a {
            "$0 always under IRC § 904(c) (blocking Error if > 0)"
        } else {
            "Schedule B carryovers/carrybacks unsupported in core scope"
        },
        cite,
        &[&p("l10_input")],
        move |c| {
            let val = c
                .get_money(&format!("us.f1116.{cat}.l10_input"))
                .non_negative();
            if val > Money::ZERO {
                if is_951a {
                    c.emit_error(
                        "IRC § 904(c) prohibits foreign tax credit carrybacks or carryovers for § 951A NCTI income",
                        vec!["us.f1116.section_951a.l10_input".into()],
                        Some(CITE_951A.into()),
                    );
                    return Money::ZERO;
                }
                unsupported(c, &format!("us.f1116.{cat}.l10_input"), cite);
            }
            val
        },
    )?;
    sum(
        g,
        &p("l11"),
        &format!("Form 1116 ({cat}) Line 11"),
        "Line 9 + Line 10",
        cite,
        &[&p("l9"), &p("l10")],
    )?;
    money(
        g,
        &p("l12"),
        &format!("Form 1116 ({cat}) Line 12: Reduction in foreign taxes"),
        "Tax reductions (l12_input + tax_reductions)",
        cite,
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
        "HTKO unsupported when non-zero",
        cite,
        &[&p("l13_input")],
        move |c| {
            let val = c.get_money(&format!("us.f1116.{cat}.l13_input"));
            if !val.is_zero() {
                unsupported(c, &format!("us.f1116.{cat}.l13_input"), cite);
            }
            val
        },
    )?;
    money(
        g,
        &p("l14"),
        &format!("Form 1116 ({cat}) Line 14: Combined foreign taxes available for credit"),
        "max(0, Line 11 - Line 12)",
        cite,
        &[&p("l11"), &p("l12"), &p("l13")],
        move |c| {
            Money::from_cents(compute_f1116_net_taxes_l14(
                c.get_money(&format!("us.f1116.{cat}.l11")).cents(),
                c.get_money(&format!("us.f1116.{cat}.l12")).cents(),
            ))
        },
    )?;

    // Part III: Figuring the Credit
    money(
        g,
        &p("l15"),
        &format!("Form 1116 ({cat}) Line 15: Foreign taxable income"),
        "Line 7 (Unsupported if < $0)",
        cite,
        &[&p("l7")],
        move |c| {
            let l7 = c.get_money(&format!("us.f1116.{cat}.l7"));
            if l7 < Money::ZERO {
                unsupported(c, &format!("us.f1116.{cat}.l15"), cite);
            }
            l7
        },
    )?;
    money(
        g,
        &p("l16"),
        &format!("Form 1116 ({cat}) Line 16: Loss/recapture adjustments"),
        "Unsupported when non-zero (OFL/SLL/ODL recapture)",
        cite,
        &[&p("l16_input")],
        move |c| {
            let l16 = c.get_money(&format!("us.f1116.{cat}.l16_input"));
            if !l16.is_zero() {
                unsupported(c, &format!("us.f1116.{cat}.l16_input"), cite);
            }
            l16
        },
    )?;
    money(
        g,
        &p("l17"),
        &format!("Form 1116 ({cat}) Line 17: Net foreign taxable income"),
        "max(0, Line 15 + Line 16)",
        cite,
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
        &format!("Form 1116 ({cat}) Line 19: Foreign-to-worldwide taxable ratio"),
        "min(1, round_4_dec(Line 17 / Line 18))",
        cite,
        &[&p("l17"), "us.f1116.l18"],
        move |c| {
            let l17 = c.get_money(&format!("us.f1116.{cat}.l17"));
            let l18 = c.get_money("us.f1116.l18");
            let places = Phase3Params::load().f1116.ratio_places;
            Value::Rate(from_exact(compute_f1116_income_ratio(
                l17.cents(),
                l18.cents(),
                places,
            )))
        },
    )?;

    money(
        g,
        &p("l21"),
        &format!("Form 1116 ({cat}) Line 21: Maximum foreign tax credit limitation"),
        "round(Line 20 * Line 19)",
        cite,
        &["us.f1116.l20", &p("l19")],
        move |c| {
            let l20 = c.get_money("us.f1116.l20").non_negative();
            let l19 = c
                .get_rate(&format!("us.f1116.{cat}.l19"))
                .unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f1116_limitation_l21(l20.cents(), exact_rate(l19)))
        },
    )?;
    money(
        g,
        &p("l22"),
        &format!("Form 1116 ({cat}) Line 22: Increase in limitation (IRC § 960(c))"),
        "$0 in core scope",
        cite,
        &[],
        |_| Money::ZERO,
    )?;
    sum(
        g,
        &p("l23"),
        &format!("Form 1116 ({cat}) Line 23"),
        "Line 21 + Line 22",
        cite,
        &[&p("l21"), &p("l22")],
    )?;
    money(
        g,
        &p("l24"),
        &format!("Form 1116 ({cat}) Line 24: Foreign tax credit for basket"),
        "min(Line 14, Line 23)",
        cite,
        &[&p("l14"), &p("l23")],
        move |c| {
            Money::from_cents(compute_f1116_credit_l24(
                c.get_money(&format!("us.f1116.{cat}.l14")).cents(),
                c.get_money(&format!("us.f1116.{cat}.l23")).cents(),
            ))
        },
    )?;

    Ok(())
}

fn register_amt_f1116(g: &mut Graph) -> Result<(), GraphError> {
    let mut amt_gross_deps = vec!["us.f6251.amt_ftc_simplified".to_string()];
    for cat in CATS {
        amt_gross_deps.push(format!("us.f1116.{cat}.l1a"));
        amt_gross_deps.push(format!("us.f1116.amt.{cat}.gross_foreign_income"));
        amt_gross_deps.push(format!("us.f1116.amt.{cat}.l1a_input"));
    }
    let amt_gross_refs: Vec<&str> = amt_gross_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f1116.amt.total_gross_foreign_income",
        "Total AMT gross foreign-source income across Form 1116 baskets",
        "Used for the $5,000 AMT interest apportionment exception ($0 when § 59(a)(3) simplified election applies)",
        CITE_AMT,
        &amt_gross_refs,
        |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                return Money::ZERO;
            }
            CATS.iter()
                .map(|cat| cat_amt_gross_foreign_income(c, cat))
                .sum()
        },
    )?;

    money(
        g,
        "us.f1116.amt.l18",
        "AMT Form 1116 Line 18: Alternative minimum taxable income (AMTI)",
        "max(0, us.f6251.l4)",
        CITE_AMT,
        &["us.f6251.l4"],
        |c| c.get_money("us.f6251.l4").non_negative(),
    )?;

    money(
        g,
        "us.f1116.amt.l20",
        "AMT Form 1116 Line 20: Pre-credit tentative minimum tax",
        "us.f6251.l7 (§ 59(a)(2))",
        CITE_AMT,
        &["us.f6251.l7"],
        |c| c.get_money("us.f6251.l7").non_negative(),
    )?;

    for cat in CATS {
        register_amt_category(g, cat)?;
    }

    copy(
        g,
        "us.f1116.amt.l25",
        "us.f1116.amt.section_951a.l24",
        CITE_AMT,
    )?;
    copy(g, "us.f1116.amt.l26", "us.f1116.amt.branch.l24", CITE_AMT)?;
    copy(g, "us.f1116.amt.l27", "us.f1116.amt.passive.l24", CITE_AMT)?;
    copy(g, "us.f1116.amt.l28", "us.f1116.amt.general.l24", CITE_AMT)?;
    for n in [29, 30, 31] {
        money(
            g,
            &format!("us.f1116.amt.l{n}"),
            &format!("AMT Form 1116 Line {n}"),
            "$0 in core scope",
            CITE_AMT,
            &[],
            |_| Money::ZERO,
        )?;
    }
    sum(
        g,
        "us.f1116.amt.l32",
        "AMT Form 1116 Line 32: Total AMT foreign tax credits before TMT cap",
        "Lines 25 through 31",
        CITE_AMT,
        &[
            "us.f1116.amt.l25",
            "us.f1116.amt.l26",
            "us.f1116.amt.l27",
            "us.f1116.amt.l28",
            "us.f1116.amt.l29",
            "us.f1116.amt.l30",
            "us.f1116.amt.l31",
        ],
    )?;
    super::minimum(
        g,
        "us.f1116.amt.l33",
        "AMT Form 1116 Line 33: Smaller of AMT Line 20 or Line 32",
        CITE_AMT,
        "us.f1116.amt.l20",
        "us.f1116.amt.l32",
    )?;
    copy(g, "us.f1116.amt.l34", "us.f1116.l34", CITE_AMT)?;
    money(
        g,
        "us.f1116.amt.l35",
        "AMT Form 1116 Line 35: Alternative Minimum Tax Foreign Tax Credit",
        "max(0, AMT Line 33 - AMT Line 34) (-> Form 6251 Line 8)",
        CITE_AMT,
        &["us.f1116.amt.l33", "us.f1116.amt.l34"],
        |c| {
            Money::from_cents(compute_f1116_net_credit_l35(
                c.get_money("us.f1116.amt.l33").cents(),
                c.get_money("us.f1116.amt.l34").cents(),
            ))
        },
    )?;
    copy(g, "us.f1116.amt.total", "us.f1116.amt.l35", CITE_AMT)?;

    Ok(())
}

fn register_amt_category(g: &mut Graph, cat: &'static str) -> Result<(), GraphError> {
    let ap = |s: &str| format!("us.f1116.amt.{cat}.{s}");
    let rp = |s: &str| format!("us.f1116.{cat}.{s}");
    let is_951a = cat == "section_951a";

    money(
        g,
        &ap("l1a"),
        &format!("AMT Form 1116 ({cat}) Line 1a"),
        "AMT foreign gross income ($0 when § 59(a)(3) simplified election applies)",
        CITE_AMT,
        &[
            "us.f6251.amt_ftc_simplified",
            &rp("l1a"),
            &ap("gross_foreign_income"),
            &ap("l1a_input"),
        ],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                Money::ZERO
            } else {
                cat_amt_gross_foreign_income(c, cat)
            }
        },
    )?;

    money(
        g,
        &ap("l2"),
        &format!("AMT Form 1116 ({cat}) Line 2"),
        "AMT definitely related deductions",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &rp("l2"), &ap("l2_input")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                return Money::ZERO;
            }
            let ov = format!("us.f1116.amt.{cat}.l2_input");
            if !c.get(&ov).is_absent() {
                c.get_money(&ov).non_negative()
            } else {
                c.get_money(&format!("us.f1116.{cat}.l2"))
            }
        },
    )?;

    if is_951a {
        money(
            g,
            &ap("l3a"),
            "AMT Form 1116 (section_951a) Line 3a",
            "$0 under IRC § 904(b)(5)(C)",
            CITE_AMT,
            &[],
            |_| Money::ZERO,
        )?;
        money(
            g,
            &ap("l3b"),
            "AMT Form 1116 (section_951a) Line 3b",
            "$0 under IRC § 904(b)(5)(C)",
            CITE_AMT,
            &[],
            |_| Money::ZERO,
        )?;
    } else {
        money(
            g,
            &ap("l3a"),
            &format!("AMT Form 1116 ({cat}) Line 3a"),
            "AMT medical expenses only (standard deduction & SALT disallowed; no § 68 scaling)",
            CITE_AMT,
            &[
                "us.f6251.amt_ftc_simplified",
                &ap("l3a_override"),
                "us.f1040.itemizes",
                "us.scha.l4",
            ],
            move |c| {
                if c.get_bool("us.f6251.amt_ftc_simplified") {
                    return Money::ZERO;
                }
                let ov = format!("us.f1116.amt.{cat}.l3a_override");
                if !c.get(&ov).is_absent() {
                    return c.get_money(&ov).non_negative();
                }
                if !c.get_bool("us.f1040.itemizes") {
                    Money::ZERO
                } else {
                    c.get_money("us.scha.l4").non_negative()
                }
            },
        )?;

        money(
            g,
            &ap("l3b"),
            &format!("AMT Form 1116 ({cat}) Line 3b"),
            "Schedule 1 other adjustments + unscaled Sch A charity/other (or § 170(p) non-itemizer charity)",
            CITE_AMT,
            &[
                "us.f6251.amt_ftc_simplified",
                &ap("l3b_override"),
                &rp("other_deductions_3b"),
                "us.f1040.itemizes",
                "us.sch1.l26",
                "us.sch1.l21",
                "us.scha.l15",
                "us.scha.l17z",
                "us.f1040.charity_non_itemizer",
            ],
            move |c| {
                if c.get_bool("us.f6251.amt_ftc_simplified") {
                    return Money::ZERO;
                }
                let ov = format!("us.f1116.amt.{cat}.l3b_override");
                if !c.get(&ov).is_absent() {
                    return c.get_money(&ov).non_negative();
                }
                let sch1_other =
                    (c.get_money("us.sch1.l26") - c.get_money("us.sch1.l21")).non_negative();
                let extra = c
                    .get_money(&format!("us.f1116.{cat}.other_deductions_3b"))
                    .non_negative();
                let ded_part = if c.get_bool("us.f1040.itemizes") {
                    c.get_money("us.scha.l15").non_negative()
                        + c.get_money("us.scha.l17z").non_negative()
                } else {
                    c.get_money("us.f1040.charity_non_itemizer").non_negative()
                };
                sch1_other + ded_part + extra
            },
        )?;
    }

    sum(
        g,
        &ap("l3c"),
        &format!("AMT Form 1116 ({cat}) Line 3c"),
        "AMT Line 3a + Line 3b",
        CITE_AMT,
        &[&ap("l3a"), &ap("l3b")],
    )?;
    copy(g, &ap("l3d"), &ap("l1a"), CITE_AMT)?;
    money(
        g,
        &ap("l3e"),
        &format!("AMT Form 1116 ({cat}) Line 3e: AMT worldwide gross income"),
        "Regular Line 3e + Form 6251 lines 2b + 2g + 2i (or explicit AMT override)",
        CITE_AMT,
        &[
            "us.f1116.amt.gross_worldwide_income",
            &rp("l3e"),
            "us.f6251.l2b",
            "us.f6251.l2g",
            "us.f6251.l2i",
        ],
        move |c| {
            if !c.get("us.f1116.amt.gross_worldwide_income").is_absent() {
                c.get_money("us.f1116.amt.gross_worldwide_income")
                    .non_negative()
            } else {
                (c.get_money(&format!("us.f1116.{cat}.l3e"))
                    + c.get_money("us.f6251.l2b")
                    + c.get_money("us.f6251.l2g")
                    + c.get_money("us.f6251.l2i"))
                .non_negative()
            }
        },
    )?;

    node(
        g,
        &ap("l3f"),
        &format!("AMT Form 1116 ({cat}) Line 3f"),
        "min(1, round_4_dec(AMT Line 3d / AMT Line 3e))",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &ap("l3d"), &ap("l3e")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") || is_951a {
                return Value::Rate(Rate::ZERO);
            }
            let d = c
                .get_money(&format!("us.f1116.amt.{cat}.l3d"))
                .non_negative();
            let e = c
                .get_money(&format!("us.f1116.amt.{cat}.l3e"))
                .non_negative();
            let places = Phase3Params::load().f1116.ratio_places;
            Value::Rate(from_exact(compute_f1116_income_ratio(
                d.cents(),
                e.cents(),
                places,
            )))
        },
    )?;

    money(
        g,
        &ap("l3g"),
        &format!("AMT Form 1116 ({cat}) Line 3g"),
        "round(AMT Line 3c * AMT Line 3f) ($0 for section_951a or simplified election)",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &ap("l3c"), &ap("l3f")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                return Money::ZERO;
            }
            let l3c = c.get_money(&format!("us.f1116.amt.{cat}.l3c"));
            let l3f = c
                .get_rate(&format!("us.f1116.amt.{cat}.l3f"))
                .unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f1116_apportioned_deductions(
                l3c.cents(),
                exact_rate(l3f),
                is_951a,
            ))
        },
    )?;

    if is_951a {
        money(
            g,
            &ap("l4a"),
            "AMT Form 1116 (section_951a) Line 4a",
            "$0 under IRC § 904(b)(5)(B)",
            CITE_AMT,
            &[],
            |_| Money::ZERO,
        )?;
        money(
            g,
            &ap("l4b"),
            "AMT Form 1116 (section_951a) Line 4b",
            "$0 under IRC § 904(b)(5)(B)",
            CITE_AMT,
            &[],
            |_| Money::ZERO,
        )?;
    } else {
        money(
            g,
            &ap("l4a"),
            &format!("AMT Form 1116 ({cat}) Line 4a"),
            "$0 if simplified or AMT total foreign gross <= $5,000; else round(scha.l8e * amt.l3f) (unscaled by § 68)",
            CITE_AMT,
            &[
                "us.f6251.amt_ftc_simplified",
                "us.f1116.amt.total_gross_foreign_income",
                "us.f1040.itemizes",
                "us.scha.l8e",
                &ap("l3f"),
            ],
            move |c| {
                let exempt = Phase3Params::load()
                    .f1116
                    .gross_foreign_income_interest_exempt_threshold;
                if c.get_bool("us.f6251.amt_ftc_simplified") {
                    return Money::ZERO;
                }
                let l3f = c
                    .get_rate(&format!("us.f1116.amt.{cat}.l3f"))
                    .unwrap_or(Rate::ZERO);
                Money::from_cents(compute_f1116_home_mortgage_interest(
                    c.get_money("us.scha.l8e").cents(),
                    exact_rate(l3f),
                    c.get_money("us.f1116.amt.total_gross_foreign_income")
                        .cents(),
                    exempt.cents(),
                    c.get_bool("us.f1040.itemizes"),
                    is_951a,
                    None,
                ))
            },
        )?;

        money(
            g,
            &ap("l4b"),
            &format!("AMT Form 1116 ({cat}) Line 4b"),
            "AMT apportioned other interest",
            CITE_AMT,
            &[
                "us.f6251.amt_ftc_simplified",
                "us.f1116.amt.total_gross_foreign_income",
                &ap("l1a"),
                &ap("l4b_input"),
                &rp("l4b_input"),
                &rp("apportioned_other_interest"),
                &rp("interest_asset_ratio"),
                "us.scha.l9",
                "us.amt.adjustment2c",
                "us.sch1.l21",
                "us.sch1a.l30",
            ],
            move |c| {
                let exempt = Phase3Params::load()
                    .f1116
                    .gross_foreign_income_interest_exempt_threshold;
                let tot_gross = c.get_money("us.f1116.amt.total_gross_foreign_income");
                let cat_l1a = c.get_money(&format!("us.f1116.amt.{cat}.l1a"));
                if c.get_bool("us.f6251.amt_ftc_simplified")
                    || tot_gross <= exempt
                    || cat_l1a.is_zero()
                {
                    return Money::ZERO;
                }
                let amt_ov = format!("us.f1116.amt.{cat}.l4b_input");
                if !c.get(&amt_ov).is_absent() {
                    return c.get_money(&amt_ov).non_negative();
                }
                let explicit = (c.get_money(&format!("us.f1116.{cat}.l4b_input"))
                    + c.get_money(&format!("us.f1116.{cat}.apportioned_other_interest")))
                .non_negative();
                let other_int = (c.get_money("us.scha.l9") + c.get_money("us.amt.adjustment2c"))
                    .non_negative()
                    + c.get_money("us.sch1.l21").non_negative()
                    + c.get_money("us.sch1a.l30").non_negative();
                let asset_ratio = c
                    .get(&format!("us.f1116.{cat}.interest_asset_ratio"))
                    .as_rate()
                    .map(exact_rate);
                Money::from_cents(compute_f1116_other_interest(
                    tot_gross.cents(),
                    exempt.cents(),
                    cat_l1a.cents(),
                    explicit.cents(),
                    other_int.cents(),
                    asset_ratio,
                    is_951a,
                ))
            },
        )?;
    }

    money(
        g,
        &ap("l5"),
        &format!("AMT Form 1116 ({cat}) Line 5"),
        "AMT foreign losses",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &rp("l5")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                Money::ZERO
            } else {
                c.get_money(&format!("us.f1116.{cat}.l5"))
            }
        },
    )?;

    sum(
        g,
        &ap("l6"),
        &format!("AMT Form 1116 ({cat}) Line 6"),
        "AMT Lines 2 + 3g + 4a + 4b + 5",
        CITE_AMT,
        &[&ap("l2"), &ap("l3g"), &ap("l4a"), &ap("l4b"), &ap("l5")],
    )?;

    money(
        g,
        &ap("l7"),
        &format!("AMT Form 1116 ({cat}) Line 7"),
        "AMT Line 1a - Line 6 ($0 if simplified election)",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &ap("l1a"), &ap("l6")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                Money::ZERO
            } else {
                c.get_money(&format!("us.f1116.amt.{cat}.l1a"))
                    - c.get_money(&format!("us.f1116.amt.{cat}.l6"))
            }
        },
    )?;

    money(
        g,
        &ap("l8"),
        &format!("AMT Form 1116 ({cat}) Line 8"),
        "Creditable foreign taxes (regular Line 8 or AMT override)",
        CITE_AMT,
        &[&rp("l8"), &ap("l8_input")],
        move |c| {
            let ov = format!("us.f1116.amt.{cat}.l8_input");
            if !c.get(&ov).is_absent() {
                c.get_money(&ov).non_negative()
            } else {
                c.get_money(&format!("us.f1116.{cat}.l8"))
            }
        },
    )?;
    copy(g, &ap("l9"), &ap("l8"), CITE_AMT)?;
    money(
        g,
        &ap("l10"),
        &format!("AMT Form 1116 ({cat}) Line 10"),
        "$0 in core scope (AMTFTC carryback/carryforward gated)",
        CITE_AMT,
        &[],
        |_| Money::ZERO,
    )?;
    sum(
        g,
        &ap("l11"),
        &format!("AMT Form 1116 ({cat}) Line 11"),
        "AMT Line 9 + Line 10",
        CITE_AMT,
        &[&ap("l9"), &ap("l10")],
    )?;
    money(
        g,
        &ap("l12"),
        &format!("AMT Form 1116 ({cat}) Line 12"),
        "Regular Line 12 or AMT override",
        CITE_AMT,
        &[&rp("l12"), &ap("l12_input")],
        move |c| {
            let ov = format!("us.f1116.amt.{cat}.l12_input");
            if !c.get(&ov).is_absent() {
                c.get_money(&ov).non_negative()
            } else {
                c.get_money(&format!("us.f1116.{cat}.l12"))
            }
        },
    )?;
    copy(g, &ap("l13"), &ap("l13_input"), CITE_AMT)?;
    money(
        g,
        &ap("l14"),
        &format!("AMT Form 1116 ({cat}) Line 14"),
        "max(0, AMT Line 11 - AMT Line 12)",
        CITE_AMT,
        &[&ap("l11"), &ap("l12"), &ap("l13")],
        move |c| {
            Money::from_cents(compute_f1116_net_taxes_l14(
                c.get_money(&format!("us.f1116.amt.{cat}.l11")).cents(),
                c.get_money(&format!("us.f1116.amt.{cat}.l12")).cents(),
            ))
        },
    )?;

    money(
        g,
        &ap("l15"),
        &format!("AMT Form 1116 ({cat}) Line 15"),
        "AMT Line 7 ($0 if simplified election)",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &ap("l7")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                Money::ZERO
            } else {
                c.get_money(&format!("us.f1116.amt.{cat}.l7"))
            }
        },
    )?;
    money(
        g,
        &ap("l16"),
        &format!("AMT Form 1116 ({cat}) Line 16"),
        "AMT Line 16 adjustment ($0 if simplified election)",
        CITE_AMT,
        &["us.f6251.amt_ftc_simplified", &ap("l16_input")],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                Money::ZERO
            } else {
                c.get_money(&format!("us.f1116.amt.{cat}.l16_input"))
            }
        },
    )?;
    money(
        g,
        &ap("l17"),
        &format!("AMT Form 1116 ({cat}) Line 17"),
        "Regular Line 17 if § 59(a)(3) simplified election; else max(0, AMT Line 15 + AMT Line 16)",
        CITE_AMT,
        &[
            "us.f6251.amt_ftc_simplified",
            &rp("l17"),
            &ap("l15"),
            &ap("l16"),
        ],
        move |c| {
            if c.get_bool("us.f6251.amt_ftc_simplified") {
                c.get_money(&format!("us.f1116.{cat}.l17"))
            } else {
                (c.get_money(&format!("us.f1116.amt.{cat}.l15"))
                    + c.get_money(&format!("us.f1116.amt.{cat}.l16")))
                .non_negative()
            }
        },
    )?;

    node(
        g,
        &ap("l19"),
        &format!("AMT Form 1116 ({cat}) Line 19"),
        "min(1, round_4_dec(AMT Line 17 / AMT Line 18))",
        CITE_AMT,
        &[&ap("l17"), "us.f1116.amt.l18"],
        move |c| {
            let l17 = c.get_money(&format!("us.f1116.amt.{cat}.l17"));
            let l18 = c.get_money("us.f1116.amt.l18");
            let places = Phase3Params::load().f1116.ratio_places;
            Value::Rate(from_exact(compute_f1116_income_ratio(
                l17.cents(),
                l18.cents(),
                places,
            )))
        },
    )?;

    money(
        g,
        &ap("l21"),
        &format!("AMT Form 1116 ({cat}) Line 21"),
        "round(AMT Line 20 * AMT Line 19)",
        CITE_AMT,
        &["us.f1116.amt.l20", &ap("l19")],
        move |c| {
            let l20 = c.get_money("us.f1116.amt.l20").non_negative();
            let l19 = c
                .get_rate(&format!("us.f1116.amt.{cat}.l19"))
                .unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f1116_limitation_l21(l20.cents(), exact_rate(l19)))
        },
    )?;
    money(
        g,
        &ap("l22"),
        &format!("AMT Form 1116 ({cat}) Line 22"),
        "$0 in core scope",
        CITE_AMT,
        &[],
        |_| Money::ZERO,
    )?;
    sum(
        g,
        &ap("l23"),
        &format!("AMT Form 1116 ({cat}) Line 23"),
        "AMT Line 21 + Line 22",
        CITE_AMT,
        &[&ap("l21"), &ap("l22")],
    )?;
    money(
        g,
        &ap("l24"),
        &format!("AMT Form 1116 ({cat}) Line 24"),
        "min(AMT Line 14, AMT Line 23)",
        CITE_AMT,
        &[&ap("l14"), &ap("l23")],
        move |c| {
            Money::from_cents(compute_f1116_credit_l24(
                c.get_money(&format!("us.f1116.amt.{cat}.l14")).cents(),
                c.get_money(&format!("us.f1116.amt.{cat}.l23")).cents(),
            ))
        },
    )?;

    Ok(())
}
