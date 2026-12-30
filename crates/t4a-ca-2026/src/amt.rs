//! California Schedule P (540) — Alternative Minimum Tax (TY2026).
//!
//! Uses 2026 Form 540 and Schedule CA (540) Part II lines (`ca.schca.s2.l7`, `l25`, `l28`, `l29`)
//! with the conservative TY2025 exemption/phaseout floor (`[amt_floor_2025]` in `params.toml`),
//! pending late-December 2026 FTB Schedule P indexed threshold publication.
//!
//! - When conservative floor tentative minimum tax <= regular CA tax (`ca.f540.l31`) and no
//!   AMT preferences or FTB 3506 credit limitation trigger, `ca.f540.l61 = $0` cleanly.
//! - When floor TMT exceeds regular tax (or limits FTB 3506), emits `Unsupported` rather than
//!   guessing unpublished 2026 AMT exemption/phaseout amounts.

use crate::{
    FilingStatus, Params,
    amt_kernel::{adjust_mfs_income, phased_exemption, positive_difference},
    rules::{money, status, transfer},
};
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_money::{Money, Rate};

const CITE: &str = "ftb.schp.2025, Part I lines 1-21 & Part II lines 22-26; ftb.ischp.2025, General Info G; pending 2026 FTB Schedule P indexed exemption/phaseout thresholds";

fn is_itemized(c: &EvalContext) -> bool {
    c.get_money("ca.schca.s2.l29") > c.get_money("ca.standard_deduction")
        || (status(c) == FilingStatus::Mfs && c.get_bool("ca.spouse.itemizes"))
}

fn schedule_c_gross_receipts(c: &EvalContext) -> Money {
    let mut total = Money::ZERO;
    for i in 0..5 {
        let l3 = c.get(&format!("us.schc.{i}.l3"));
        if !l3.is_absent() {
            total += l3.as_money().unwrap_or(Money::ZERO).non_negative();
        } else {
            let gross = c.get_money(&format!("us.schc.{i}.gross_receipts"));
            let returns = c.get_money(&format!("us.schc.{i}.returns_allowances"));
            let other = c.get_money(&format!("us.schc.{i}.other_income"));
            total += (gross - returns + other).non_negative();
        }
    }
    total
}

fn rental_gross_receipts(c: &EvalContext) -> Money {
    (0..3)
        .map(|p| {
            c.get_money(&format!("us.rental.property.{p}.l3"))
                .non_negative()
        })
        .sum()
}

fn has_rental_properties(c: &EvalContext) -> bool {
    (0..3).any(|p| {
        c.get_integer(&format!("us.rental.property.{p}.property_type")) > 0
            || !c.get(&format!("us.rental.property.{p}.l3")).is_absent()
            || !c
                .get(&format!("us.rental.property.{p}.fair_rental_days"))
                .is_absent()
    })
}

fn has_k1_activity(c: &EvalContext) -> bool {
    (0..5).any(|k| !c.get(&format!("us.k1.{k}.entity_type")).is_absent())
}

fn has_k1_amt_items(c: &EvalContext) -> bool {
    (0..5).any(|k| !c.get_money(&format!("us.k1.{k}.amt_items")).is_zero())
}

fn has_schc_depr_or_depletion(c: &EvalContext) -> bool {
    for i in 0..5 {
        if c.get_money(&format!("us.schc.{i}.l13")) > Money::ZERO
            || c.get_money(&format!("us.schc.{i}.exp.l13")) > Money::ZERO
            || c.get_money(&format!("us.schc.{i}.exp.l12")) > Money::ZERO
        {
            return true;
        }
    }
    c.query("us.f4562.schc.**")
        .iter()
        .any(|(_, v)| v.as_money().is_some_and(|m| m > Money::ZERO))
}

fn is_amti_exclusion_qualified(c: &EvalContext) -> bool {
    let agg_gross = schedule_c_gross_receipts(c) + rental_gross_receipts(c);
    let has_farm = c.get_money("us.sch1.l6") != Money::ZERO;
    let has_non_rental_sch1_l5 =
        c.get_money("us.sch1.l5") != Money::ZERO && !has_rental_properties(c);
    agg_gross > Money::ZERO
        && agg_gross < Money::from_dollars(1_000_000)
        && !has_farm
        && !has_non_rental_sch1_l5
}

pub(crate) fn register(g: &mut Graph) -> Result<(), GraphError> {
    let status_deps = [
        "ca.schca.s2.l29",
        "ca.standard_deduction",
        "ca.filing_status",
        "us.filing_status",
        "ca.spouse.itemizes",
    ];

    money(
        g,
        "ca.schp.l1",
        "Schedule P Line 1: Standard deduction",
        "Form 540 line 18 if taking the standard deduction; $0 if itemizing",
        CITE,
        &[
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.itemizes",
            "ca.f540.l18",
        ],
        |c| {
            if is_itemized(c) {
                Money::ZERO
            } else {
                c.get_money("ca.f540.l18")
            }
        },
    )?;

    money(
        g,
        "ca.schp.l2",
        "Schedule P Line 2: Medical and dental expenses",
        "If itemized: min(federal Schedule A line 4, 2.5% of federal AGI)",
        CITE,
        &[
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.itemizes",
            "us.scha.l4",
            "us.f1040.l11b",
            "ca.f540.l13",
        ],
        |c| {
            if !is_itemized(c) {
                return Money::ZERO;
            }
            let med = c.get_money("us.scha.l4").non_negative();
            if med.is_zero() {
                return Money::ZERO;
            }
            let fed_agi = c
                .get("us.f1040.l11b")
                .as_money()
                .unwrap_or_else(|| c.get_money("ca.f540.l13"))
                .non_negative();
            med.min(fed_agi.mul_rate(Rate::new(25, 1000)).round_dollars())
        },
    )?;

    money(
        g,
        "ca.schp.l3",
        "Schedule P Line 3: Personal and real property taxes",
        "If itemized: Schedule CA (540) Part II line 7",
        CITE,
        &[
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.itemizes",
            "ca.schca.s2.l7",
        ],
        |c| {
            if is_itemized(c) {
                c.get_money("ca.schca.s2.l7")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ca.schp.l5",
        "Schedule P Line 5: Miscellaneous itemized deductions",
        "If itemized: Schedule CA (540) Part II line 25",
        CITE,
        &[
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.itemizes",
            "ca.schca.s2.l25",
        ],
        |c| {
            if is_itemized(c) {
                c.get_money("ca.schca.s2.l25")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ca.schp.l14",
        "Schedule P Line 14: Total adjustments and preferences",
        "line 1 + line 2 + line 3 + line 4 + line 5 - line 6",
        CITE,
        &[
            "ca.schp.l1",
            "ca.schp.l2",
            "ca.schp.l3",
            "ca.schp.l4",
            "ca.schp.l5",
            "ca.schp.l6",
        ],
        |c| {
            c.get_money("ca.schp.l1")
                + c.get_money("ca.schp.l2")
                + c.get_money("ca.schp.l3")
                + c.get_money("ca.schp.l4")
                + c.get_money("ca.schp.l5")
                - c.get_money("ca.schp.l6").non_negative()
        },
    )?;

    money(
        g,
        "ca.schp.l15",
        "Schedule P Line 15: Taxable income",
        "Form 540 line 19 (or line 17 - line 18 if line 19 is zero)",
        CITE,
        &["ca.f540.l17", "ca.f540.l18", "ca.f540.l19"],
        |c| {
            let l19 = c.get_money("ca.f540.l19");
            if l19 > Money::ZERO {
                l19
            } else {
                c.get_money("ca.f540.l17") - c.get_money("ca.f540.l18")
            }
        },
    )?;

    let mut l17_deps: Vec<String> = vec![
        "ca.schp.l17_override".into(),
        "us.sch1.l3".into(),
        "us.sch1.l5".into(),
        "us.sch1.l6".into(),
        "us.f4562.schc.**".into(),
    ];
    for i in 0..5 {
        l17_deps.push(format!("us.schc.{i}.l3"));
        l17_deps.push(format!("us.schc.{i}.gross_receipts"));
        l17_deps.push(format!("us.schc.{i}.returns_allowances"));
        l17_deps.push(format!("us.schc.{i}.other_income"));
        l17_deps.push(format!("us.schc.{i}.l13"));
        l17_deps.push(format!("us.schc.{i}.exp.l13"));
        l17_deps.push(format!("us.schc.{i}.exp.l12"));
    }
    for p in 0..3 {
        l17_deps.push(format!("us.rental.property.{p}.property_type"));
        l17_deps.push(format!("us.rental.property.{p}.l3"));
        l17_deps.push(format!("us.rental.property.{p}.fair_rental_days"));
    }
    let l17_refs: Vec<&str> = l17_deps.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schp.l17",
        "Schedule P Line 17: AMTI exclusion",
        "Qualified small business (< $1M aggregate gross receipts): exclude positive Schedule C income",
        CITE,
        &l17_refs,
        |c| {
            if let Some(ov) = c.get("ca.schp.l17_override").as_money() {
                return ov.non_negative();
            }
            let biz_net = c.get_money("us.sch1.l3");
            if is_amti_exclusion_qualified(c) {
                return biz_net.non_negative();
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ca.schp.l18",
        "Schedule P Line 18: Itemized deductions limitation",
        "If itemized and federal AGI exceeds threshold: Schedule CA line 28 - line 29",
        CITE,
        &[
            "ca.schca.s2.l28",
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.f540.l13",
            "ca.filing_status",
            "us.filing_status",
            "ca.spouse.itemizes",
        ],
        |c| {
            if !is_itemized(c) {
                return Money::ZERO;
            }
            let threshold = *Params::load()
                .itemized_deductions_limitation
                .phaseout_floor_2025
                .get(status(c));
            if c.get_money("ca.f540.l13") > threshold {
                (c.get_money("ca.schca.s2.l28") - c.get_money("ca.schca.s2.l29")).non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ca.schp.l19",
        "Schedule P Line 19: AMTI before NOL deduction",
        "line 14 + line 15 - line 17 - line 18",
        CITE,
        &["ca.schp.l14", "ca.schp.l15", "ca.schp.l17", "ca.schp.l18"],
        |c| {
            c.get_money("ca.schp.l14") + c.get_money("ca.schp.l15")
                - c.get_money("ca.schp.l17")
                - c.get_money("ca.schp.l18")
        },
    )?;

    let mut l21_deps: Vec<String> = vec![
        "ca.schp.l19".into(),
        "ca.amt.*".into(),
        "ca.amt.tax".into(),
        "ca.itemized.investment_interest".into(),
        "us.sch1.l3".into(),
        "us.sch1.l5".into(),
        "us.sch1.l6".into(),
        "us.sch1.l8a".into(),
        "us.f6251.l2i".into(),
        "us.scha.l9".into(),
        "us.1099-int.*.box9".into(),
        "us.1099-div.*.box13".into(),
        "ca.f540nr.required".into(),
        "us.f4562.schc.**".into(),
    ];
    for d in status_deps {
        l21_deps.push(d.into());
    }
    for i in 0..5 {
        l21_deps.push(format!("us.schc.{i}.l3"));
        l21_deps.push(format!("us.schc.{i}.gross_receipts"));
        l21_deps.push(format!("us.schc.{i}.returns_allowances"));
        l21_deps.push(format!("us.schc.{i}.other_income"));
        l21_deps.push(format!("us.schc.{i}.l13"));
        l21_deps.push(format!("us.schc.{i}.exp.l13"));
        l21_deps.push(format!("us.schc.{i}.exp.l12"));
    }
    for p in 0..3 {
        l21_deps.push(format!("us.rental.property.{p}.property_type"));
        l21_deps.push(format!("us.rental.property.{p}.l3"));
        l21_deps.push(format!("us.rental.property.{p}.fair_rental_days"));
    }
    for k in 0..5 {
        l21_deps.push(format!("us.k1.{k}.entity_type"));
        l21_deps.push(format!("us.k1.{k}.amt_items"));
    }
    let l21_refs: Vec<&str> = l21_deps.iter().map(String::as_str).collect();

    money(
        g,
        "ca.schp.l21",
        "Alternative minimum taxable income",
        "Line 19 plus conservative MFS add-back when MFS line 19 exceeds 2025 floor",
        CITE,
        &l21_refs,
        |c| {
            if c.get_bool("ca.f540nr.required") {
                return Money::ZERO;
            }
            let p = &Params::load().amt_floor_2025;
            let s = status(c);
            if c.query("ca.amt.*")
                .iter()
                .any(|(id, v)| !id.ends_with(".tax") && !matches!(v, t4a_graph::Value::Bool(false)))
            {
                c.emit_unsupported(
                    "Schedule P preferences, business exclusions, NOLs, prior credits and specialized adjustments are unsupported",
                    vec!["ca.amt.*".into()],
                    Some(CITE.into()),
                );
            }
            let has_rentals = has_rental_properties(c);
            let has_k1 = has_k1_activity(c);
            let k1_has_amt_items = has_k1_amt_items(c);
            let schc_qualified = is_amti_exclusion_qualified(c);
            let pre_l19 = c.get_money("ca.schp.l19");
            let pre_exemption = *p.exemption.get(s);
            let k1_provably_zero_amt = has_k1
                && !k1_has_amt_items
                && (s != FilingStatus::Mfs || pre_l19 <= p.mfs_addback_threshold)
                && pre_l19 <= pre_exemption;
            for id in [
                "us.sch1.l3",
                "us.sch1.l5",
                "us.sch1.l6",
                "us.sch1.l8a",
                "us.f6251.l2i",
                "ca.itemized.investment_interest",
                "us.scha.l9",
            ] {
                if id == "us.sch1.l5" && ((has_rentals && !has_k1) || k1_provably_zero_amt) {
                    continue;
                }
                if id == "us.sch1.l3" {
                    let biz_net = c.get_money(id);
                    if biz_net.is_zero() || schc_qualified {
                        continue;
                    }
                    let schc_gross = schedule_c_gross_receipts(c);
                    if schc_gross > Money::ZERO && !has_schc_depr_or_depletion(c) {
                        continue;
                    }
                    c.emit_unsupported(
                        "Schedule P business depreciation, depletion, or high-receipts AMT adjustments require review",
                        vec![id.into()],
                        Some(CITE.into()),
                    );
                    continue;
                }
                if !c.get_money(id).is_zero() {
                    c.emit_unsupported(
                        "Schedule P business exclusions, NOLs, stock-option or investment-interest adjustments require a separate worksheet",
                        vec![id.into()],
                        Some(CITE.into()),
                    );
                }
            }
            for pattern in ["us.1099-int.*.box9", "us.1099-div.*.box13"] {
                if !c.sum_money(pattern).is_zero() {
                    c.emit_unsupported(
                        "Private-activity bond California AMT treatment requires issuer-specific review",
                        vec![pattern.into()],
                        Some(CITE.into()),
                    );
                }
            }
            if s == FilingStatus::Mfs {
                adjust_mfs_income(
                    pre_l19,
                    p.mfs_addback_threshold,
                    pre_exemption,
                    p.phaseout_rate,
                )
            } else {
                pre_l19
            }
        },
    )?;

    money(
        g,
        "ca.schp.l22",
        "AMT exemption (2025 conservative floor)",
        "2025 floor exemption less 25% of AMTI over phaseout threshold",
        CITE,
        &[
            "ca.schp.l21",
            "ca.filing_status",
            "us.filing_status",
            "us.taxpayer.dob",
            "ca.amt_child_limitation_applies",
            "ca.schca.s2.l29",
            "ca.standard_deduction",
            "ca.spouse.itemizes",
        ],
        |c| {
            let p = &Params::load().amt_floor_2025;
            let s = status(c);
            let amti = c.get_money("ca.schp.l21");
            if c.get_bool("ca.amt_child_limitation_applies") {
                c.emit_unsupported(
                    "Schedule P certain children under age 24 exemption worksheet is unsupported",
                    vec!["ca.amt_child_limitation_applies".into()],
                    Some(CITE.into()),
                );
            }
            if let Some(dob) = c.get_date("us.taxpayer.dob")
                && dob.year > 2002
                && (amti > Money::ZERO || is_itemized(c))
            {
                c.emit_unsupported(
                    "Review Schedule P exemption limitation for taxpayer under age 24",
                    vec!["us.taxpayer.dob".into()],
                    Some(CITE.into()),
                );
            }
            phased_exemption(
                amti,
                *p.exemption.get(s),
                *p.phaseout_start.get(s),
                *p.zero_exemption_at.get(s),
                p.phaseout_rate,
            )
        },
    )?;

    money(
        g,
        "ca.schp.l23",
        "Income subject to AMT (2025 floor)",
        "max(0, line 21 - line 22)",
        CITE,
        &["ca.schp.l21", "ca.schp.l22"],
        |c| positive_difference(c.get_money("ca.schp.l21"), c.get_money("ca.schp.l22")),
    )?;

    money(
        g,
        "ca.schp.l24",
        "Tentative minimum tax (2025 floor)",
        "line 23 × 7%",
        CITE,
        &["ca.schp.l23"],
        |c| {
            c.get_money("ca.schp.l23")
                .mul_rate(Params::load().amt_floor_2025.tax_rate)
        },
    )?;

    transfer(g, "ca.schp.l25", "ca.f540.l31", CITE)?;

    money(
        g,
        "ca.schp.l26",
        "Alternative minimum tax",
        "max(0, line 24 - line 25); emits Unsupported if 2025-floor AMT > $0 pending 2026 FTB thresholds",
        CITE,
        &[
            "ca.schp.l24",
            "ca.schp.l25",
            "ca.amt.tax",
            "ca.f540nr.required",
        ],
        |c| {
            if !c.get("ca.amt.tax").is_absent() {
                c.emit_unsupported(
                    "Explicit California AMT override requires manual verification pending 2026 FTB Schedule P",
                    vec!["ca.amt.tax".into()],
                    Some(CITE.into()),
                );
                return c.get_money("ca.amt.tax");
            }
            if c.get_bool("ca.f540nr.required") {
                return Money::ZERO;
            }
            let diff = positive_difference(c.get_money("ca.schp.l24"), c.get_money("ca.schp.l25"));
            if diff > Money::ZERO {
                c.emit_unsupported(
                    "California AMT may be owed under conservative 2025-floor Schedule P thresholds; pending 2026 FTB Schedule P indexed exemption/phaseout amounts",
                    vec!["ca.f540.l61".into()],
                    Some(CITE.into()),
                );
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ca.f540.l61",
        "Alternative minimum tax",
        "Schedule P line 26",
        CITE,
        &["ca.schp.l26"],
        |c| c.get_money("ca.schp.l26"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Severity, Value};

    #[test]
    fn schedule_p_mfs_line_rounding_and_regular_tax_boundary() {
        let mut g = Graph::new();
        register(&mut g).unwrap();
        g.set_input_deferred("ca.filing_status", Value::Enum("mfs".into()));
        g.set_input_deferred("ca.f540.l19", Value::Money(Money::from_dollars(479_190)));
        let tentative_tax = Money::from_dollars(33_543);
        g.set_input_deferred("ca.f540.l31", Value::Money(tentative_tax));
        g.recompute_all();

        for (id, expected) in [
            ("ca.schp.l21", Money::from_dollars(479_191)),
            ("ca.schp.l22", Money::ZERO),
            ("ca.schp.l23", Money::from_dollars(479_191)),
            ("ca.schp.l24", tentative_tax),
            ("ca.schp.l26", Money::ZERO),
            ("ca.f540.l61", Money::ZERO),
        ] {
            assert_eq!(g.get_value(id).as_money(), Some(expected), "{id}");
        }
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        g.set_input_deferred(
            "ca.f540.l31",
            Value::Money(tentative_tax - Money::from_dollars(1)),
        );
        g.recompute_all();
        assert_eq!(g.get_value("ca.f540.l61").as_money(), Some(Money::ZERO));
        assert!(
            g.get_diagnostics().iter().any(|d| {
                d.severity == Severity::Unsupported && d.message.contains("2025-floor")
            })
        );
    }

    #[test]
    fn ty2026_schedule_p_floor_clears_zero_amt_and_flags_positive_amt() {
        let mut g = Graph::new();
        register(&mut g).unwrap();
        for (id, v) in [
            ("ca.filing_status", Value::Enum("mfj".into())),
            ("ca.f540.l13", Value::Money(Money::from_dollars(625_000))),
            ("ca.f540.l17", Value::Money(Money::from_dollars(635_000))),
            (
                "ca.standard_deduction",
                Value::Money(Money::from_dollars(11_800)),
            ),
            ("ca.schca.s2.l7", Value::Money(Money::from_dollars(15_000))),
            ("ca.schca.s2.l28", Value::Money(Money::from_dollars(92_000))),
            ("ca.schca.s2.l29", Value::Money(Money::from_dollars(85_000))),
            ("ca.f540.l18", Value::Money(Money::from_dollars(85_000))),
            ("ca.f540.l19", Value::Money(Money::from_dollars(550_000))),
            ("ca.f540.l31", Value::Money(Money::from_dollars(50_000))),
            ("us.sch1.l3", Value::Money(Money::from_dollars(2_100))),
            (
                "us.schc.0.gross_receipts",
                Value::Money(Money::from_dollars(2_100)),
            ),
        ] {
            g.set_value(id, v);
        }
        g.recompute_all();
        assert_eq!(g.get_value("ca.f540.l61").as_money(), Some(Money::ZERO));
        assert!(
            !g.get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported)
        );

        // Positive floor AMT case: low-income high property taxes must emit Unsupported pending 2026 thresholds.
        let mut g_amt = Graph::new();
        register(&mut g_amt).unwrap();
        for (id, v) in [
            ("ca.filing_status", Value::Enum("single".into())),
            ("ca.f540.l13", Value::Money(Money::from_dollars(100_000))),
            ("ca.f540.l17", Value::Money(Money::from_dollars(100_000))),
            (
                "ca.standard_deduction",
                Value::Money(Money::from_dollars(5_900)),
            ),
            ("ca.schca.s2.l7", Value::Money(Money::from_dollars(90_000))),
            ("ca.schca.s2.l28", Value::Money(Money::from_dollars(90_000))),
            ("ca.schca.s2.l29", Value::Money(Money::from_dollars(90_000))),
            ("ca.f540.l18", Value::Money(Money::from_dollars(90_000))),
            ("ca.f540.l19", Value::Money(Money::from_dollars(10_000))),
            ("ca.f540.l31", Value::Money(Money::from_dollars(100))),
        ] {
            g_amt.set_value(id, v);
        }
        g_amt.recompute_all();
        assert!(
            g_amt
                .get_diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Unsupported && d.message.contains("2025-floor"))
        );
    }
}
