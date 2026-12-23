use super::*;
const C: &str = "Form 8960 (2025) lines 1-17; i8960 (2025) pp.5-18,22-23";
const L9B: &str = "i8960 (2025) pp.17-18, Line 9b";
const RATIO: &str = "i8960 (2025) pp.16-17, Reasonable method allocations";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (line, label, dep) in [
        ("1", "Taxable interest", "us.f1040.l2b"),
        ("2", "Ordinary dividends", "us.f1040.l3b"),
        (
            "3",
            "Nonqualified annuities",
            "us.nonqualified_annuities.taxable",
        ),
        ("4a", "Rental and passthrough income", "us.sch1.l5"),
        ("13", "Modified AGI", "us.f1040.l11b"),
    ] {
        sum(g, &format!("us.f8960.l{line}"), label, C, &[dep])?;
    }
    money(
        g,
        "us.f8960.l4b",
        "Non-section 1411 trade or business adjustment",
        "Subtract excluded active nonpassive Schedule E and K-1 trade or business net income",
        C,
        &[
            "us.sche.non_section_1411_trade_or_business",
            "us.k1.nonpassive_trade_or_business",
        ],
        |c| {
            -(c.get_money("us.sche.non_section_1411_trade_or_business")
                + c.get_money("us.k1.nonpassive_trade_or_business"))
        },
    )?;
    money(
        g,
        "us.f8960.l5b",
        "Non-section 1411 adjustment",
        "Subtract excluded net income/loss",
        C,
        &["us.disposition.non_section_1411_gain_loss"],
        |c| -c.get_money("us.disposition.non_section_1411_gain_loss"),
    )?;
    for (line, dep) in [
        ("5c", "us.niit.partnership_disposition_adjustment"),
        ("6", "us.niit.cfc_pfic_adjustment"),
        ("7", "us.niit.other_modifications"),
        ("10", "us.niit.additional_modifications"),
    ] {
        boundary(
            g,
            &format!("us.f8960.l{line}"),
            "Investment modification requiring additional rules",
            C,
            &[dep],
        )?;
    }
    money(
        g,
        "us.f8960.l9a",
        "Investment interest deducted on Schedule A",
        "Schedule A line 9 only when itemizing deductions",
        "i8960 (2025) p.17, Line 9a",
        &["us.scha.l9", "us.f1040.itemizes"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                c.get_money("us.scha.l9")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "us.f8960.l9b",
        "Taxes allocable to investment income",
        "Zero for standard deduction; else the entered allocation, or by default the income taxes \
         deducted on Schedule A lines 5a (not elected sales tax) and 6 × line 8 ÷ AGI, capped at 1; \
         unsupported when the SALT limit reduces line 5e",
        L9B,
        &[
            "us.f1040.itemizes",
            "us.investment_expenses.state_local_tax_alloc",
            "us.scha.sales_tax_election",
            "us.scha.l5a",
            "us.scha.l5d",
            "us.scha.l5e",
            "us.scha.l6",
            "us.f8960.l8",
            "us.f1040.l11a",
        ],
        |c| {
            if !c.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let entered = c.get("us.investment_expenses.state_local_tax_alloc");
            if !entered.is_absent() {
                return entered.as_money().unwrap_or(Money::ZERO);
            }
            // i8960 (2025) p.18, Line 9b: sales taxes aren't deductible in computing NII.
            let state_local = if c.get_bool("us.scha.sales_tax_election") {
                Money::ZERO
            } else {
                c.get_money("us.scha.l5a")
            };
            let income_taxes = state_local + c.get_money("us.scha.l6");
            let investment_income = c.get_money("us.f8960.l8");
            let agi = c.get_money("us.f1040.l11a");
            if income_taxes <= Money::ZERO || investment_income <= Money::ZERO || agi <= Money::ZERO
            {
                return Money::ZERO;
            }
            let ids = vec![
                "us.f8960.l9b".to_owned(),
                "us.investment_expenses.state_local_tax_alloc".to_owned(),
            ];
            if !state_local.is_zero() && c.get_money("us.scha.l5e") < c.get_money("us.scha.l5d") {
                // Which part of a limited SALT deduction is income tax is not prescribed; ask.
                c.emit_unsupported(
                    "The SALT limit reduced Schedule A line 5e; enter the state and local income \
                     tax allocable to investment income for Form 8960 line 9b",
                    ids,
                    Some(L9B.into()),
                );
                return Money::ZERO;
            }
            let ratio = investment_income
                .ratio(agi)
                .unwrap_or(Rate::ZERO)
                .clamp_unit();
            c.emit_info(
                "Form 8960 line 9b allocates the deducted income taxes by the ratio of line 8 to \
                 AGI, the method the IRS illustrates; enter an allocation to use another \
                 reasonable method or to add investment property taxes",
                ids,
                Some(RATIO.into()),
            );
            income_taxes.mul_rate(ratio)
        },
    )?;
    money(
        g,
        "us.f8960.l9c",
        "Miscellaneous investment deductions",
        "Zero: section 67(h) terminated miscellaneous itemized deductions",
        "i8960 (2025) p.18, Line 9c",
        &["us.investment_expenses.miscellaneous"],
        |c| {
            if !c
                .get_money("us.investment_expenses.miscellaneous")
                .is_zero()
            {
                c.emit_info(
                    "Miscellaneous investment fees are not deductible for 2025",
                    vec!["us.investment_expenses.miscellaneous".into()],
                    Some("i8960 (2025) p.18".into()),
                );
            }
            Money::ZERO
        },
    )?;
    for (line, label, deps) in [
        (
            "4c",
            "Net rental and passthrough income",
            vec!["us.f8960.l4a", "us.f8960.l4b"],
        ),
        (
            "5a",
            "Disposition income",
            vec!["us.f1040.l7a", "us.sch1.l4"],
        ),
        (
            "5d",
            "Net disposition income",
            vec!["us.f8960.l5a", "us.f8960.l5b", "us.f8960.l5c"],
        ),
        (
            "8",
            "Total investment income",
            vec![
                "us.f8960.l1",
                "us.f8960.l2",
                "us.f8960.l3",
                "us.f8960.l4c",
                "us.f8960.l5d",
                "us.f8960.l6",
                "us.f8960.l7",
            ],
        ),
        (
            "9d",
            "Investment expenses",
            vec!["us.f8960.l9a", "us.f8960.l9b", "us.f8960.l9c"],
        ),
        (
            "11",
            "Total investment deductions",
            vec!["us.f8960.l9d", "us.f8960.l10"],
        ),
    ] {
        sum(g, &format!("us.f8960.l{line}"), label, C, &deps)?;
    }
    difference(
        g,
        "us.f8960.l12",
        "Net investment income",
        C,
        "us.f8960.l8",
        "us.f8960.l11",
    )?;
    money(
        g,
        "us.f8960.l14",
        "NIIT threshold",
        "Params.niit.threshold[status]",
        C,
        &["us.filing_status"],
        |c| *Params::load().niit.threshold.get(status(c)),
    )?;
    difference(
        g,
        "us.f8960.l15",
        "Excess MAGI",
        C,
        "us.f8960.l13",
        "us.f8960.l14",
    )?;
    minimum(
        g,
        "us.f8960.l16",
        "Income subject to NIIT",
        C,
        "us.f8960.l12",
        "us.f8960.l15",
    )?;
    money(
        g,
        "us.f8960.l17",
        "Net investment income tax",
        "line 16 × Params.niit.rate",
        C,
        &["us.f8960.l16"],
        |c| {
            c.get_money("us.f8960.l16")
                .mul_rate(Params::load().niit.rate)
        },
    )
}
