//! Form 2555 — Foreign Earned Income — TY2025
//! (`congress.usc26.2026 § 911`; `irs.rp-24-40.2024 § 2.39, p. 18`;
//! `irs.i1040gi.2025, p. 37` Foreign Earned Income Tax Worksheet).
//!
//! Computes Parts IV–IX (`l24..l50`), Schedule 1 line 8d negative exclusion (`-l45`), Schedule 1
//! line 24j housing deduction (`l50`), derived `us.f2555.filed` / `us.f2555.excluded_income`,
//! and Foreign Earned Income Tax Worksheet (`us.f2555.feiw_tax` -> `us.f1040.l16`).

use super::{money, node, status};
use crate::Batch4Params;
use crate::tax_computation::regular_tax;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CITE: &str =
    "irs.rp-24-40.2024 § 2.39, p. 18; congress.usc26.2026 § 911; irs.i1040gi.2025, p. 37";

fn bool_node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> bool + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Bool(f(c))
    })
}

fn money_exact(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Money(f(c))
    })
}

#[derive(Clone, Copy)]
struct F2555Eval {
    filed: bool,
    l24: Money,
    l26: Money,
    l29b: Money,
    l30: Money,
    l31: i64,
    l32: Money,
    l33: Money,
    l35: Rate,
    l36: Money,
    l37: Money,
    l39: Rate,
    l40: Money,
    l41: Money,
    l42: Money,
    l43: Money,
    l45: Money,
    l46: Money,
    l47: Money,
    l48: Money,
    l49: Money,
    l50: Money,
}

impl Default for F2555Eval {
    fn default() -> Self {
        Self {
            filed: false,
            l24: Money::ZERO,
            l26: Money::ZERO,
            l29b: Money::ZERO,
            l30: Money::ZERO,
            l31: 0,
            l32: Money::ZERO,
            l33: Money::ZERO,
            l35: Rate::ZERO,
            l36: Money::ZERO,
            l37: Money::ZERO,
            l39: Rate::ZERO,
            l40: Money::ZERO,
            l41: Money::ZERO,
            l42: Money::ZERO,
            l43: Money::ZERO,
            l45: Money::ZERO,
            l46: Money::ZERO,
            l47: Money::ZERO,
            l48: Money::ZERO,
            l49: Money::ZERO,
            l50: Money::ZERO,
        }
    }
}

fn eval_f2555(c: &EvalContext, emit_diags: bool) -> F2555Eval {
    let params = &Batch4Params::load().f2555;
    let l19 = c.get_money("us.f2555.l19").non_negative();
    let l20a = c.get_money("us.f2555.l20a").non_negative();
    let l20b = c.get_money("us.f2555.l20b").non_negative();
    let l21a = c.get_money("us.f2555.l21a").non_negative();
    let l21b = c.get_money("us.f2555.l21b").non_negative();
    let l21c = c.get_money("us.f2555.l21c").non_negative();
    let l21d = c.get_money("us.f2555.l21d").non_negative();
    let l22g = c.get_money("us.f2555.l22g_input").non_negative();
    let l23 = c.get_money("us.f2555.l23").non_negative();
    let l24 = l19 + l20a + l20b + l21a + l21b + l21c + l21d + l22g + l23;
    let l25 = c.get_money("us.f2555.l25").non_negative();
    let l26 = (l24 - l25).non_negative();

    let elected = c.get_bool("us.f2555.elected");
    let has_data = l26 > Money::ZERO || c.get_money("us.f2555.l28") > Money::ZERO || elected;
    if !has_data {
        return F2555Eval::default();
    }

    if c.get("us.f2555.qualifies_test").as_bool() == Some(false) {
        if emit_diags {
            c.emit_error(
                "Taxpayer does not satisfy the bona fide residence or physical presence test (330 full days) required for Form 2555",
                vec!["us.f2555.qualifies_test".into()],
                Some(CITE.into()),
            );
        }
        return F2555Eval::default();
    }

    let raw_days = c.get("us.f2555.qualifying_days").as_integer();
    let l31 = raw_days
        .unwrap_or(params.days_in_year)
        .clamp(0, params.days_in_year);
    let claiming_housing =
        c.get_bool("us.f2555.claiming_housing") || c.get_money("us.f2555.l28") > Money::ZERO;
    let l28 = c.get_money("us.f2555.l28").non_negative();

    let day_ratio = Rate::new(i128::from(l31), i128::from(params.days_in_year));
    let (l29b, l30, l32, l33, l35, l36) = if claiming_housing {
        let annual_limit = params.housing_limit_annual();
        let annual_base = params.housing_base_annual();
        let limit = c
            .get("us.f2555.l29b_override")
            .as_money()
            .map(Money::non_negative)
            .unwrap_or_else(|| {
                if l31 >= params.days_in_year {
                    annual_limit
                } else {
                    annual_limit.mul_rate_dollars(day_ratio)
                }
            });
        let l30 = l28.min(limit);
        let l32 = if l31 >= params.days_in_year {
            annual_base
        } else {
            annual_base.mul_rate_dollars(day_ratio)
        };
        let l33 = (l30 - l32).non_negative();
        let emp_default = l19 + l21a + l21b + l21c + l21d + l22g + l23;
        let l34 = c
            .get("us.f2555.l34")
            .as_money()
            .map(Money::non_negative)
            .unwrap_or(emp_default);
        let l35 = if l33 <= Money::ZERO || l26 <= Money::ZERO {
            Rate::ZERO
        } else {
            l34.ratio(l26)
                .unwrap_or(Rate::ZERO)
                .round_places(4)
                .clamp_unit()
        };
        let l36 = l34.min(l33.mul_rate_dollars(l35));
        (limit, l30, l32, l33, l35, l36)
    } else {
        (
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Rate::ZERO,
            Money::ZERO,
        )
    };

    let l37 = params.max_exclusion;
    let l39 = if l31 >= params.days_in_year {
        Rate::ONE
    } else {
        day_ratio.round_places(4).clamp_unit()
    };
    let l40 = l37.mul_rate_dollars(l39);
    let l41 = (l26 - l36).non_negative();
    let l42 = l40.min(l41);
    let l43 = l36 + l42;
    let l44 = c.get_money("us.f2555.l44").non_negative();
    let l45 = (l43 - l44).non_negative();

    let (l46, l47, l48, l49, l50) = if l33 > l36 && l26 > l43 {
        let l46 = l33 - l36;
        let l47 = l26 - l43;
        let l48 = l46.min(l47);
        let prior = c.get_money("us.f2555.l49_prior_carryover").non_negative();
        let l49 = prior.min((l47 - l48).non_negative());
        let l50 = l48 + l49;
        (l46, l47, l48, l49, l50)
    } else {
        (
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
        )
    };

    F2555Eval {
        filed: l45 > Money::ZERO || l50 > Money::ZERO || elected,
        l24,
        l26,
        l29b,
        l30,
        l31,
        l32,
        l33,
        l35,
        l36,
        l37,
        l39,
        l40,
        l41,
        l42,
        l43,
        l45,
        l46,
        l47,
        l48,
        l49,
        l50,
    }
}

/// Registers TY2025 Form 2555 Parts IV–IX (`us.f2555.*`) and Foreign Earned Income Tax Worksheet (`feiw_tax`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        (
            "us.f2555.elected",
            "Electing Form 2555 Foreign Earned Income Exclusion",
        ),
        (
            "us.f2555.qualifies_test",
            "Satisfies bona fide residence or physical presence test (330 full days)",
        ),
        (
            "us.f2555.qualifying_days",
            "Days in qualifying period falling within 2025 (Form 2555 lines 31/38)",
        ),
        (
            "us.f2555.l19",
            "Form 2555 line 19: Foreign wages, salaries, bonuses",
        ),
        (
            "us.f2555.l20a",
            "Form 2555 line 20a: Business/farm personal service share",
        ),
        (
            "us.f2555.l20b",
            "Form 2555 line 20b: Partnership personal service share",
        ),
        (
            "us.f2555.l21a",
            "Form 2555 line 21a: Noncash home (lodging) furnished",
        ),
        (
            "us.f2555.l21b",
            "Form 2555 line 21b: Noncash meals furnished",
        ),
        ("us.f2555.l21c", "Form 2555 line 21c: Noncash car furnished"),
        ("us.f2555.l21d", "Form 2555 line 21d: Other noncash income"),
        (
            "us.f2555.l22g_input",
            "Form 2555 line 22g: Allowances and reimbursements",
        ),
        (
            "us.f2555.l23",
            "Form 2555 line 23: Other foreign earned income",
        ),
        (
            "us.f2555.l25",
            "Form 2555 line 25: § 119 excludable employer meals and lodging",
        ),
        (
            "us.f2555.claiming_housing",
            "Claiming Form 2555 foreign housing exclusion or deduction",
        ),
        (
            "us.f2555.l28",
            "Form 2555 line 28: Qualified foreign housing expenses",
        ),
        (
            "us.f2555.l29b_override",
            "High-cost locality housing limit (optional line 29b override)",
        ),
        (
            "us.f2555.l34",
            "Form 2555 line 34: Employer-provided foreign earned amounts",
        ),
        (
            "us.f2555.l44",
            "Form 2555 line 44: Deductions allowed in figuring AGI allocable to excluded income",
        ),
        (
            "us.f2555.l49_prior_carryover",
            "Form 2555 line 49: Unabsorbed 2024 housing deduction carryover (1-year limit)",
        ),
        (
            "us.f2555.feitw_disallowed_itemized",
            "FEITW line 2b: Disallowed itemized deductions/exclusions related to excluded income",
        ),
    ] {
        g.register_input(id, label);
    }

    let deps = [
        "us.f2555.elected",
        "us.f2555.qualifies_test",
        "us.f2555.qualifying_days",
        "us.f2555.l19",
        "us.f2555.l20a",
        "us.f2555.l20b",
        "us.f2555.l21a",
        "us.f2555.l21b",
        "us.f2555.l21c",
        "us.f2555.l21d",
        "us.f2555.l22g_input",
        "us.f2555.l23",
        "us.f2555.l25",
        "us.f2555.claiming_housing",
        "us.f2555.l28",
        "us.f2555.l29b_override",
        "us.f2555.l34",
        "us.f2555.l44",
        "us.f2555.l49_prior_carryover",
    ];

    bool_node(
        g,
        "us.f2555.filed",
        "Form 2555 filed / active",
        "True when Form 2555 foreign earned income exclusion or housing deduction applies",
        CITE,
        &deps,
        |c| eval_f2555(c, false).filed,
    )?;

    macro_rules! f2555_money {
        ($id:expr, $title:expr, $desc:expr, $field:ident, $emit:expr) => {
            money(g, $id, $title, $desc, CITE, &deps, |c| {
                eval_f2555(c, $emit).$field
            })?;
        };
    }

    f2555_money!(
        "us.f2555.l24",
        "Form 2555 line 24: Gross foreign earned income",
        "Lines 19 through 23",
        l24,
        false
    );
    f2555_money!(
        "us.f2555.l26",
        "Form 2555 line 26: 2025 foreign earned income",
        "Line 24 - line 25",
        l26,
        false
    );
    f2555_money!(
        "us.f2555.l29b",
        "Form 2555 line 29b: Housing expense limit",
        "$39,000 standard (30% of $130,000), prorated by days/365, or override",
        l29b,
        false
    );
    f2555_money!(
        "us.f2555.l30",
        "Form 2555 line 30",
        "min(line 28, line 29b)",
        l30,
        false
    );

    node(
        g,
        "us.f2555.l31",
        "Form 2555 line 31: Qualifying days in 2025",
        "Qualifying days in 2025 (0..=365)",
        CITE,
        &deps,
        |c| Value::Integer(eval_f2555(c, false).l31),
    )?;

    f2555_money!(
        "us.f2555.l32",
        "Form 2555 line 32: Base housing amount",
        "$20,800 (16% of $130,000), prorated by days/365",
        l32,
        false
    );
    f2555_money!(
        "us.f2555.l33",
        "Form 2555 line 33: Housing amount",
        "max(0, line 30 - line 32)",
        l33,
        false
    );

    node(
        g,
        "us.f2555.l35",
        "Form 2555 line 35: Employer-provided ratio",
        "min(1.000, line 34 / line 26)",
        CITE,
        &deps,
        |c| Value::Rate(eval_f2555(c, false).l35),
    )?;

    f2555_money!(
        "us.f2555.l36",
        "Form 2555 line 36: Foreign housing exclusion",
        "min(line 34, line 33 * line 35)",
        l36,
        false
    );
    f2555_money!(
        "us.f2555.l37",
        "Form 2555 line 37: Maximum exclusion",
        "$130,000 (Rev. Proc. 2024-40 § 2.39)",
        l37,
        false
    );

    node(
        g,
        "us.f2555.l39",
        "Form 2555 line 39: Proration decimal",
        "Days / 365 (1.000 for 365 days)",
        CITE,
        &deps,
        |c| Value::Rate(eval_f2555(c, false).l39),
    )?;

    f2555_money!(
        "us.f2555.l40",
        "Form 2555 line 40: Prorated exclusion limit",
        "line 37 * line 39",
        l40,
        false
    );
    f2555_money!(
        "us.f2555.l41",
        "Form 2555 line 41",
        "max(0, line 26 - line 36)",
        l41,
        false
    );
    f2555_money!(
        "us.f2555.l42",
        "Form 2555 line 42: Foreign earned income exclusion",
        "min(line 40, line 41)",
        l42,
        false
    );
    f2555_money!(
        "us.f2555.l43",
        "Form 2555 line 43: Total exclusions before allocable deductions",
        "Line 36 + line 42",
        l43,
        false
    );
    f2555_money!(
        "us.f2555.l45",
        "Form 2555 line 45: Net foreign earned income & housing exclusion",
        "max(0, line 43 - line 44) (-> negative Schedule 1 line 8d)",
        l45,
        true
    );

    money_exact(
        g,
        "us.f2555.sch1_l8d",
        "Schedule 1 line 8d: Foreign earned income exclusion adjustment",
        "-Form 2555 line 45 (entered negative on Schedule 1 line 8d)",
        CITE,
        &["us.f2555.l45"],
        |c| -c.get_money("us.f2555.l45"),
    )?;

    f2555_money!(
        "us.f2555.l46",
        "Form 2555 line 46",
        "max(0, line 33 - line 36) if line 26 > line 43",
        l46,
        false
    );
    f2555_money!(
        "us.f2555.l47",
        "Form 2555 line 47",
        "max(0, line 26 - line 43)",
        l47,
        false
    );
    f2555_money!(
        "us.f2555.l48",
        "Form 2555 line 48: Current-year housing deduction",
        "min(line 46, line 47)",
        l48,
        false
    );
    f2555_money!(
        "us.f2555.l49",
        "Form 2555 line 49: Prior-year housing carryover allowed",
        "min(prior_carryover, max(0, line 47 - line 48))",
        l49,
        false
    );
    f2555_money!(
        "us.f2555.l50",
        "Form 2555 line 50: Foreign housing deduction (-> Schedule 1 line 24j)",
        "Line 48 + line 49",
        l50,
        false
    );

    money(
        g,
        "us.f2555.excluded_income",
        "Total Form 2555 excluded income (lines 45 + 50)",
        "Sum of Form 2555 line 45 exclusion and line 50 housing deduction",
        CITE,
        &["us.f2555.l45", "us.f2555.l50"],
        |c| c.get_money("us.f2555.l45") + c.get_money("us.f2555.l50"),
    )?;

    // Foreign Earned Income Tax Worksheet — Form 1040 line 16 (`irs.i1040gi.2025`, p. 37)
    money(
        g,
        "us.f2555.feiw_tax",
        "Foreign Earned Income Tax Worksheet tax (-> Form 1040 line 16)",
        "tax(line 15 + net excluded income) - tax(net excluded income)",
        CITE,
        &[
            "us.filing_status",
            "us.f2555.filed",
            "us.f2555.excluded_income",
            "us.f2555.feitw_disallowed_itemized",
            "us.f1040.l15",
            "us.tax_calc.needs_schd_ws",
            "us.tax_calc.eligible_qdcgt",
            "us.f8615.required",
        ],
        |c| {
            if !c.get_bool("us.f2555.filed") {
                return Money::ZERO;
            }
            let l15 = c.get_money("us.f1040.l15");
            if l15 <= Money::ZERO {
                return Money::ZERO;
            }
            if c.get_bool("us.tax_calc.needs_schd_ws")
                || c.get_bool("us.tax_calc.eligible_qdcgt")
                || c.get_bool("us.f8615.required")
            {
                c.emit_unsupported(
                    "Foreign Earned Income Tax Worksheet combined with QDCG / Schedule D capital gains or Form 8615 is outside TY2025 core scope",
                    vec!["us.f2555.feiw_tax".into()],
                    Some(CITE.into()),
                );
            }
            let fs = status(c);
            let line2c = (c.get_money("us.f2555.excluded_income")
                - c.get_money("us.f2555.feitw_disallowed_itemized")
                    .non_negative())
            .non_negative();
            let line3 = l15 + line2c;
            let line4 = regular_tax(fs, line3);
            let line5 = regular_tax(fs, line2c);
            (line4 - line5).non_negative()
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, QuestionKind, &str, &str)] = &[
        (
            "us.f2555.qualifies_test",
            QuestionKind::Bool,
            "Do you meet the foreign bona fide residence or physical presence test?",
            "Answer Yes if you lived abroad as a bona fide resident or spent at least 330 full days abroad during a 12-month period.\nExample: Select Yes for a full year working abroad.",
        ),
        (
            "us.f2555.qualifying_days",
            QuestionKind::Count,
            "Qualifying days abroad in 2025 (Form 2555 lines 31/38)",
            "Enter the number of days in your qualifying period that fell inside 2025 (0 to 365).\nExample: Enter 365 for a full calendar year abroad.",
        ),
        (
            "us.f2555.l19",
            QuestionKind::Money,
            "Foreign wages, salaries, and bonuses (Form 2555 line 19)",
            "Enter 2025 wages earned for personal services performed in a foreign country.\nExample: Enter 120000.00 for $120,000 of foreign salary.",
        ),
        (
            "us.f2555.l28",
            QuestionKind::Money,
            "Qualified foreign housing expenses (Form 2555 line 28)",
            "Enter eligible 2025 foreign rent, utilities (other than phone), and related housing expenses.\nExample: Enter 30000.00 for $30,000 of qualifying rent and utilities.",
        ),
    ];
    for (id, kind, label, help) in defs {
        let mut q = QuestionDef::new(*id, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("other")
            .with_topic("foreign_tax");
        q.advanced = true;
        interview.register_question(q);
    }
}
