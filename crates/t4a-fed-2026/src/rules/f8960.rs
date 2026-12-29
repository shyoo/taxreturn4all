//! Form 8960 — Net Investment Income Tax (`irs.p505.2026`, p. 34; `irs.f8960.2025`, `irs.i8960.2025`).

use super::{money, status};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::core_forms::{compute_f8960_nii, compute_f8960_niit};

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
            Money::from_cents(compute_f8960_nii(
                &[
                    c.get_money("us.f1040.l2b").cents(),
                    c.get_money("us.f1040.l3b").cents(),
                    c.get_money("us.f1040.l7a").cents(),
                    c.get_money("us.f8814.total_l12_nii").cents(),
                    c.get_money("us.k1.nii").cents(),
                    c.get_money("us.f8960.other_nii").cents(),
                ],
                c.get_money("us.f8960.investment_expenses").cents(),
            ))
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
            let thr = p.medicare_niit.niit_threshold(status(c));
            let rate = ExactRate {
                num: p.medicare_niit.niit_rate.numerator(),
                den: p.medicare_niit.niit_rate.denominator(),
            };
            Money::from_cents(compute_f8960_niit(
                c.get_money("us.f8960.l12").cents(),
                c.get_money("us.f1040.l11b").cents(),
                thr.cents(),
                rate,
            ))
        },
    )?;

    Ok(())
}
