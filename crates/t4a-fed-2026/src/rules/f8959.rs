//! Form 8959 — Additional Medicare Tax (`irs.p505.2026`, p. 34; `irs.f8959.2025`, `irs.i8959.2025`).

use super::{money, status};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.p505.2026, p. 34; irs.f8959.2025; irs.i8959.2025";

/// Registers Form 8959 Additional Medicare Tax (`us.f8959.l18`) and withholding credit (`us.f8959.l24`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.f8959.rrta_compensation",
        "Railroad Retirement Tax Act compensation",
    );
    g.register_input(
        "us.f8959.uncollected_medicare_tips",
        "Unreported tips/Form 8919 Medicare wages",
    );

    money(
        g,
        "us.f8959.l18",
        "Form 8959 line 18: Total Additional Medicare Tax",
        "0.9% on Medicare wages + SE net earnings above $200k ($250k MFJ / $125k MFS)",
        CITE,
        &[
            "us.filing_status",
            "us.documents.medicare_wages",
            "us.schse.l4a",
            "us.f8959.uncollected_medicare_tips",
            "us.f8959.rrta_compensation",
        ],
        |c| {
            let p = Params::load();
            if c.get_money("us.f8959.rrta_compensation") > Money::ZERO {
                c.emit_unsupported(
                    "RRTA compensation on Form 8959 Part III is outside TY2026 core scope",
                    vec!["us.f8959.rrta_compensation".into()],
                    Some(CITE.into()),
                );
            }
            let thr = p.medicare_niit.addl_medicare_threshold(status(c));
            let wages = c.get_money("us.documents.medicare_wages")
                + c.get_money("us.f8959.uncollected_medicare_tips");
            let se = c.get_money("us.schse.l4a");
            let w_excess = (wages - thr).non_negative();
            let rem_thr = (thr - wages).non_negative();
            let se_excess = (se - rem_thr).non_negative();
            (w_excess + se_excess)
                .mul_rate(p.medicare_niit.addl_medicare_rate)
                .round_dollars()
        },
    )?;

    money(
        g,
        "us.f8959.l24",
        "Form 8959 line 24: Additional Medicare Tax withholding",
        "Excess W-2 box 6 withholding above 1.45% regular Medicare tax (-> Form 1040 line 25c)",
        CITE,
        &[
            "us.documents.medicare_wages",
            "us.documents.medicare_tax_withheld",
        ],
        |c| {
            let wages = c.get_money("us.documents.medicare_wages").non_negative();
            let withheld = c
                .get_money("us.documents.medicare_tax_withheld")
                .non_negative();
            let regular = wages.mul_rate(Rate::new(145, 10_000));
            (withheld - regular).non_negative().round_dollars()
        },
    )?;

    Ok(())
}
