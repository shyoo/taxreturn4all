//! i1040 (2025) pp.38,68–80: Tax Table, computation worksheet, QDCGT worksheet.
use crate::rules::{difference, minimum, money, node, status, sum, unsupported};
use crate::{FilingStatus, Params, bracket_tax};
use t4a_graph::{Graph, GraphError, Value};
use t4a_money::{Money, Rate};

/// Row midpoint, including the irregular first four rows and $25 rows below $3,000.
pub fn table_row(income: Money) -> (Money, Money) {
    let p = &Params::load().tax_table;
    let income = income.non_negative();
    for w in p.small_rows.windows(2) {
        if income < w[1] {
            return (w[0], w[1]);
        }
    }
    let width = if income < p.narrow_rows_below {
        p.narrow_width
    } else {
        p.regular_width
    };
    let lo = Money::from_cents(income.cents() / width.cents() * width.cents());
    (lo, lo + width)
}
pub fn regular_tax(status: FilingStatus, income: Money) -> Money {
    let p = Params::load();
    let amount = if income < p.tax_table.use_table_below {
        let (lo, hi) = table_row(income);
        (lo + hi).mul_rate(Rate::new(1, 2))
    } else {
        income
    };
    bracket_tax(p.tax_brackets.get(status), amount).round_dollars()
}

pub(crate) fn register(g: &mut Graph) -> Result<(), GraphError> {
    const METHOD: &str = "i1040 (2025) p.36, Line 16 computation methods";
    node(
        g,
        "us.tax_calc.kiddie_tax_review",
        "Unearned income requires Form 8615 review",
        "Potential Form 8615 age/support, living-parent, unearned-income and separate-return tests",
        METHOD,
        &[
            "us.filing_status",
            "us.taxpayer.dob",
            "us.taxpayer.is_full_time_student",
            "us.taxpayer.earned_income_over_half_support",
            "us.taxpayer.has_living_parent",
            "us.f1040.l9",
            "us.f1040.l1z",
            "us.sch1.l3",
            "us.sch1.l6",
        ],
        |c| {
            let Some(dob) = c.get_date("us.taxpayer.dob") else {
                return Value::Bool(false);
            };
            let age = dob.age_on(2025, 12, 31);
            let p = &Params::load().kiddie_tax;
            let age_case = age < p.under_age
                || (age < p.student_under_age
                    && !c.get_bool("us.taxpayer.earned_income_over_half_support")
                    && (age == p.under_age
                        || c.get_bool("us.taxpayer.is_full_time_student")
                        || c.get("us.taxpayer.is_full_time_student").is_absent()));
            let parent_case = c.get("us.taxpayer.has_living_parent").is_absent()
                || c.get_bool("us.taxpayer.has_living_parent");
            let unearned = c.get_money("us.f1040.l9")
                - c.get_money("us.f1040.l1z")
                - c.get_money("us.sch1.l3")
                - c.get_money("us.sch1.l6");
            let needs = age_case
                && parent_case
                && status(c) != FilingStatus::Mfj
                && unearned > p.unearned_income_threshold;
            Value::Bool(needs)
        },
    )?;
    node(
        g,
        "us.tax_calc.needs_schd_ws",
        "Schedule D Tax Worksheet required",
        "Positive Schedule D lines 15 and 16 with line 18/19 gains, or Form 4952 line 4g",
        METHOD,
        &[
            "us.schd.l15",
            "us.schd.l16",
            "us.schd.l18",
            "us.schd.l19",
            "us.f4952.l4g",
        ],
        |c| {
            let needed = (c.get_money("us.schd.l15") > Money::ZERO
                && c.get_money("us.schd.l16") > Money::ZERO
                && (c.get_money("us.schd.l18") > Money::ZERO
                    || c.get_money("us.schd.l19") > Money::ZERO))
                || c.get_money("us.f4952.l4g") > Money::ZERO;
            if !c.get("us.f4952.l4g").is_absent() {
                unsupported(c, "us.f4952.l4g", METHOD);
            }
            Value::Bool(needed)
        },
    )?;
    node(
        g,
        "us.tax_calc.eligible_qdcgt",
        "QDCGT worksheet eligible",
        "No Schedule D worksheet requirement; qualified dividends or qualifying net capital gains",
        METHOD,
        &["us.tax_calc.needs_schd_ws", "us.f1040.ws.qdcgt.l4"],
        |c| {
            Value::Bool(
                !c.get_bool("us.tax_calc.needs_schd_ws")
                    && c.get_money("us.f1040.ws.qdcgt.l4") > Money::ZERO,
            )
        },
    )?;
    node(
        g,
        "us.tax_calc.method",
        "Selected income tax method",
        "Schedule D worksheet, QDCGT, Tax Table, or Tax Computation Worksheet",
        METHOD,
        &[
            "us.tax_calc.needs_schd_ws",
            "us.tax_calc.eligible_qdcgt",
            "us.f1040.l15",
        ],
        |c| {
            Value::Enum(
                if c.get_bool("us.tax_calc.needs_schd_ws") {
                    "schd_tax_ws"
                } else if c.get_bool("us.tax_calc.eligible_qdcgt") {
                    "qdcgt_ws"
                } else if c.get_money("us.f1040.l15") < Params::load().tax_table.use_table_below {
                    "tax_table"
                } else {
                    "tax_computation_ws"
                }
                .into(),
            )
        },
    )?;
    const C: &str = "i1040 (2025) p.38, Qualified Dividends and Capital Gain Tax Worksheet";
    let id = |n| format!("us.f1040.ws.qdcgt.l{n}");
    for (n, dep, label) in [
        (1, "us.f1040.l15", "Taxable income"),
        (2, "us.f1040.l3a", "Qualified dividends"),
    ] {
        sum(g, &id(n), label, C, &[dep])?;
    }
    money(
        g,
        &id(3),
        "Net eligible capital gain",
        "Schedule D: max(0, min(lines 15,16)); otherwise capital gain distributions",
        C,
        &["us.schd.l15", "us.schd.l16", "us.f1040.l7a"],
        |c| {
            if !c.get("us.schd.l16").is_absent() {
                c.get_money("us.schd.l15")
                    .min(c.get_money("us.schd.l16"))
                    .non_negative()
            } else {
                c.get_money("us.f1040.l7a").non_negative()
            }
        },
    )?;
    sum(
        g,
        &id(4),
        "Qualified dividends and capital gains",
        C,
        &[&id(2), &id(3)],
    )?;
    difference(g, &id(5), "Ordinary taxable income", C, &id(1), &id(4))?;
    money(
        g,
        &id(6),
        "Zero rate threshold",
        "Params.capital_gains.zero_rate_max[status]",
        C,
        &["us.filing_status"],
        |c| *Params::load().capital_gains.zero_rate_max.get(status(c)),
    )?;
    minimum(
        g,
        &id(7),
        "Income below zero rate threshold",
        C,
        &id(1),
        &id(6),
    )?;
    minimum(
        g,
        &id(8),
        "Ordinary income below threshold",
        C,
        &id(5),
        &id(7),
    )?;
    difference(g, &id(9), "Gain taxed at zero percent", C, &id(7), &id(8))?;
    minimum(
        g,
        &id(10),
        "Preferential income limited to taxable income",
        C,
        &id(1),
        &id(4),
    )?;
    sum(g, &id(11), "Zero rate gain", C, &[&id(9)])?;
    difference(g, &id(12), "Gain above zero rate band", C, &id(10), &id(11))?;
    money(
        g,
        &id(13),
        "Fifteen percent threshold",
        "Params.capital_gains.fifteen_rate_max[status]",
        C,
        &["us.filing_status"],
        |c| *Params::load().capital_gains.fifteen_rate_max.get(status(c)),
    )?;
    minimum(
        g,
        &id(14),
        "Income below fifteen percent threshold",
        C,
        &id(1),
        &id(13),
    )?;
    sum(
        g,
        &id(15),
        "Ordinary and zero rate income",
        C,
        &[&id(5), &id(9)],
    )?;
    difference(
        g,
        &id(16),
        "Available fifteen percent band",
        C,
        &id(14),
        &id(15),
    )?;
    minimum(
        g,
        &id(17),
        "Gain taxed at fifteen percent",
        C,
        &id(12),
        &id(16),
    )?;
    money(
        g,
        &id(18),
        "Tax at fifteen percent",
        "line 17 × Params.capital_gains.rate_fifteen",
        C,
        &[&id(17)],
        |c| {
            c.get_money("us.f1040.ws.qdcgt.l17")
                .mul_rate(Params::load().capital_gains.rate_fifteen)
        },
    )?;
    sum(
        g,
        &id(19),
        "Gain below twenty percent band",
        C,
        &[&id(9), &id(17)],
    )?;
    difference(
        g,
        &id(20),
        "Gain taxed at twenty percent",
        C,
        &id(10),
        &id(19),
    )?;
    money(
        g,
        &id(21),
        "Tax at twenty percent",
        "line 20 × Params.capital_gains.rate_twenty",
        C,
        &[&id(20)],
        |c| {
            c.get_money("us.f1040.ws.qdcgt.l20")
                .mul_rate(Params::load().capital_gains.rate_twenty)
        },
    )?;
    for (n, input, label) in [
        (22, 5, "Tax on ordinary income"),
        (24, 1, "Tax without preferential rates"),
    ] {
        let dep = id(input);
        money(
            g,
            &id(n),
            label,
            "Tax Table below Params.tax_table.use_table_below; otherwise Tax Computation Worksheet",
            C,
            &["us.filing_status", &id(input)],
            move |c| regular_tax(status(c), c.get_money(&dep)),
        )?;
    }
    sum(
        g,
        &id(23),
        "Tax with preferential rates",
        C,
        &[&id(18), &id(21), &id(22)],
    )?;
    minimum(g, &id(25), "Tax on all taxable income", C, &id(23), &id(24))
}
