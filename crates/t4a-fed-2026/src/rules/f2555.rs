//! Form 2555 — Foreign Earned Income (`IRC § 911`;
//! `Rev. Proc. 2025-32 § 4.39`; `irs.dft.f2555.2026`; `irs.dft.i2555.2026`;
//! `irs.dft.i1040gi.2026`, p. 40 Foreign Earned Income Tax Worksheet).
//!
//! Computes Parts IV–IX (`l24..l50`), Schedule 1 line 8d negative exclusion (`-l45`), Schedule 1
//! line 24j housing deduction (`l50`), derived `us.f2555.filed` / `us.f2555.excluded_income`,
//! and Foreign Earned Income Tax Worksheet (`us.f2555.feiw_tax` -> `us.f1040.l16`).

use super::{bool_node, money, money_exact, node, status};
use crate::Phase7Params;
use crate::tax_computation::regular_tax;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::international_credits::{
    F2555Input, F2555ParamsKernel, compute_f2555, compute_f2555_feiw_stacking_bases,
    compute_f2555_feiw_tax,
};

fn from_exact(r: ExactRate) -> Rate {
    Rate::new(r.num, r.den)
}

const CITE: &str = "irs.dft.f2555.2026, pp. 2-4; irs.dft.i2555.2026, pp. 3-8; irs.dft.i1040gi.2026, p. 40; irs.rp-25-32.2025 § 4.39, p. 25; congress.usc26.2026 § 911";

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
    let p7 = &Phase7Params::load().f2555;
    let l19 = c.get_money("us.f2555.l19");
    let l20a = c.get_money("us.f2555.l20a");
    let l20b = c.get_money("us.f2555.l20b");
    let l21a = c.get_money("us.f2555.l21a");
    let l21b = c.get_money("us.f2555.l21b");
    let l21c = c.get_money("us.f2555.l21c");
    let l21d = c.get_money("us.f2555.l21d");
    let l22g = c.get_money("us.f2555.l22g_input");
    let l23 = c.get_money("us.f2555.l23");
    let l25 = c.get_money("us.f2555.l25");
    let l24 = l19.non_negative()
        + l20a.non_negative()
        + l20b.non_negative()
        + l21a.non_negative()
        + l21b.non_negative()
        + l21c.non_negative()
        + l21d.non_negative()
        + l22g.non_negative()
        + l23.non_negative();
    let l26 = (l24 - l25.non_negative()).non_negative();
    let elected = c.get_bool("us.f2555.elected");
    let l28 = c.get_money("us.f2555.l28");
    let has_data = l26 > Money::ZERO || l28.non_negative() > Money::ZERO || elected;
    if !has_data {
        return F2555Eval::default();
    }

    let qualifies_test = c.get("us.f2555.qualifies_test").as_bool() != Some(false);
    if !qualifies_test {
        if emit_diags {
            c.emit_error(
                "Taxpayer does not satisfy the bona fide residence or physical presence test (330 full days) required for Form 2555",
                vec!["us.f2555.qualifies_test".into()],
                Some(CITE.into()),
            );
        }
        return F2555Eval::default();
    }

    let out = compute_f2555(
        F2555Input {
            elected,
            qualifies_test,
            qualifying_days_opt: c.get("us.f2555.qualifying_days").as_integer(),
            l19_cents: l19.cents(),
            l20a_cents: l20a.cents(),
            l20b_cents: l20b.cents(),
            l21a_cents: l21a.cents(),
            l21b_cents: l21b.cents(),
            l21c_cents: l21c.cents(),
            l21d_cents: l21d.cents(),
            l22g_cents: l22g.cents(),
            l23_cents: l23.cents(),
            l25_cents: l25.cents(),
            claiming_housing: c.get_bool("us.f2555.claiming_housing"),
            l28_cents: l28.non_negative().cents(),
            l29b_override_cents: c.get("us.f2555.l29b_override").as_money().map(Money::cents),
            l34_override_cents: c.get("us.f2555.l34").as_money().map(Money::cents),
            l44_cents: c.get_money("us.f2555.l44").cents(),
            l49_prior_carryover_cents: c.get_money("us.f2555.l49_prior_carryover").cents(),
        },
        F2555ParamsKernel {
            max_exclusion_cents: p7.max_exclusion.cents(),
            tax_year_days: p7.tax_year_days,
            housing_base_daily_cents: p7.housing_base_daily.cents(),
            housing_base_annual_cents: p7.housing_base_annual.cents(),
            housing_limit_daily_cents: p7.housing_limit_daily.cents(),
            housing_limit_annual_cents: p7.housing_limit_annual.cents(),
        },
    );

    F2555Eval {
        filed: out.filed,
        l24: Money::from_cents(out.l24_cents),
        l26: Money::from_cents(out.l26_cents),
        l29b: Money::from_cents(out.l29b_cents),
        l30: Money::from_cents(out.l30_cents),
        l31: out.l31_days,
        l32: Money::from_cents(out.l32_cents),
        l33: Money::from_cents(out.l33_cents),
        l35: from_exact(out.l35_ratio),
        l36: Money::from_cents(out.l36_cents),
        l37: Money::from_cents(out.l37_cents),
        l39: from_exact(out.l39_ratio),
        l40: Money::from_cents(out.l40_cents),
        l41: Money::from_cents(out.l41_cents),
        l42: Money::from_cents(out.l42_cents),
        l43: Money::from_cents(out.l43_cents),
        l45: Money::from_cents(out.l45_cents),
        l46: Money::from_cents(out.l46_cents),
        l47: Money::from_cents(out.l47_cents),
        l48: Money::from_cents(out.l48_cents),
        l49: Money::from_cents(out.l49_cents),
        l50: Money::from_cents(out.l50_cents),
    }
}

/// Registers Form 2555 Parts IV–IX (`us.f2555.*`) and Foreign Earned Income Tax Worksheet (`feiw_tax`).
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
            "Days in qualifying period falling within 2026 (Form 2555 lines 31/38)",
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
            "Notice 2026-25 high-cost locality housing limit (optional line 29b override)",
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
            "Form 2555 line 49: Unabsorbed 2025 housing deduction carryover (1-year limit)",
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
        "Form 2555 line 26: 2026 foreign earned income",
        "Line 24 - line 25",
        l26,
        false
    );
    f2555_money!(
        "us.f2555.l29b",
        "Form 2555 line 29b: Housing expense limit",
        "$39,870 ($109.23/day) or Notice 2026-25 override",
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
        "Form 2555 line 31: Qualifying days in 2026",
        "Qualifying days in 2026 (0..=365)",
        CITE,
        &deps,
        |c| Value::Integer(eval_f2555(c, false).l31),
    )?;

    f2555_money!(
        "us.f2555.l32",
        "Form 2555 line 32: Base housing amount",
        "$58.26 * days ($21,264 for 365 days)",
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
        "min(1.000, line 34 / line 27)",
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
        "$132,900 (Rev. Proc. 2025-32 § 4.39)",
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
        "max(0, line 27 - line 36)",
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
        "max(0, line 33 - line 36) if line 27 > line 43",
        l46,
        false
    );
    f2555_money!(
        "us.f2555.l47",
        "Form 2555 line 47",
        "max(0, line 27 - line 43)",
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

    // Foreign Earned Income Tax Worksheet — Line 16 (`i1040gi` p. 40)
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
                    "Foreign Earned Income Tax Worksheet combined with QDCG / Schedule D capital gains or Form 8615 is outside TY2026 core scope",
                    vec!["us.f2555.feiw_tax".into()],
                    Some(CITE.into()),
                );
            }
            let fs = status(c);
            let (line2c_cents, line3_cents) = compute_f2555_feiw_stacking_bases(
                l15.cents(),
                c.get_money("us.f2555.excluded_income").cents(),
                c.get_money("us.f2555.feitw_disallowed_itemized").cents(),
            );
            let line4 = regular_tax(fs, Money::from_cents(line3_cents));
            let line5 = regular_tax(fs, Money::from_cents(line2c_cents));
            Money::from_cents(compute_f2555_feiw_tax(line4.cents(), line5.cents()))
        },
    )?;

    Ok(())
}
