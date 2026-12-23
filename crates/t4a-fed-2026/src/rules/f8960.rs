//! Form 8960 — Net Investment Income Tax (`irs.p505.2026`, p. 34; `irs.f8960.2025`, `irs.i8960.2025`).

use super::{money, status};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;

const CITE: &str = "irs.p505.2026, p. 34; irs.f8960.2025; irs.i8960.2025";

/// Registers Form 8960 Net Investment Income Tax (`us.f8960.l17 -> us.sch2.l6`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input("us.f8960.other_nii", "Other net investment income");
    g.register_input(
        "us.f8960.investment_expenses",
        "Properly allocable investment expenses",
    );

    money(
        g,
        "us.f8960.l12",
        "Form 8960 line 12: Net investment income",
        "Taxable interest + ordinary dividends + net positive capital gains + Form 8814 non-APFD line 12 + other NII less expenses",
        CITE,
        &[
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l7a",
            "us.f8814.total_l12_nii",
            "us.k1.nii",
            "us.f8960.other_nii",
            "us.f8960.investment_expenses",
        ],
        |c| {
            let gross_nii = c.get_money("us.f1040.l2b")
                + c.get_money("us.f1040.l3b")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.f8814.total_l12_nii")
                + c.get_money("us.k1.nii")
                + c.get_money("us.f8960.other_nii");
            (gross_nii - c.get_money("us.f8960.investment_expenses").non_negative()).non_negative()
        },
    )?;

    money(
        g,
        "us.f8960.l17",
        "Form 8960 line 17: Net investment income tax",
        "3.8% of smaller of NII or max(0, MAGI - threshold) ($250k MFJ/QSS, $200k Single/HOH, $125k MFS)",
        CITE,
        &["us.filing_status", "us.f8960.l12", "us.f1040.l11b"],
        |c| {
            let p = Params::load();
            let nii = c.get_money("us.f8960.l12");
            if nii <= Money::ZERO {
                return Money::ZERO;
            }
            let thr = p.medicare_niit.niit_threshold(status(c));
            let magi_excess = (c.get_money("us.f1040.l11b") - thr).non_negative();
            let base = nii.min(magi_excess);
            base.mul_rate(p.medicare_niit.niit_rate).round_dollars()
        },
    )?;

    Ok(())
}
