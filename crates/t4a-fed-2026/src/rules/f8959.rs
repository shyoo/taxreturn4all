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
            if wages.is_zero() {
                return Money::ZERO;
            }
            let withheld = c
                .get_money("us.documents.medicare_tax_withheld")
                .non_negative();
            // Round regular 1.45% Medicare tax to whole dollars before subtracting (irs.i8959.2025 p. 4)
            // so a $0.50 W-2 Box 6 rounding tie (e.g., $35,000 * 1.45% = $507.50 vs $508) never
            // produces a phantom $1 Additional Medicare Tax withholding credit on Form 1040 line 25c.
            let regular = wages.mul_rate(Rate::new(145, 10_000)).round_dollars();
            (withheld - regular).non_negative().round_dollars()
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Graph, Value};

    fn eval_l24(wages: i64, withheld: i64) -> Money {
        let mut g = Graph::new();
        g.register_input("us.filing_status", "filing status");
        g.register_input("us.documents.medicare_wages", "medicare wages");
        g.register_input("us.documents.medicare_tax_withheld", "medicare withheld");
        g.register_input("us.schse.l4a", "se");
        register(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g.set_value(
            "us.documents.medicare_wages",
            Value::Money(Money::from_dollars(wages)),
        );
        g.set_value(
            "us.documents.medicare_tax_withheld",
            Value::Money(Money::from_dollars(withheld)),
        );
        g.recompute_all();
        g.get_value("us.f8959.l24")
            .as_money()
            .unwrap_or(Money::ZERO)
    }

    #[test]
    fn f8959_l24_ignores_blank_box5_and_half_dollar_rounding_ties() {
        // ATS 2026 S06: blank W-2 Box 5 with Box 6 = $33 must not produce $33 credit.
        assert_eq!(eval_l24(0, 33), Money::ZERO);
        // ATS 2026 S14: $35,000 * 1.45% = $507.50 -> $508 regular Medicare, zero excess.
        assert_eq!(eval_l24(35_000, 508), Money::ZERO);
        // High earner: $300,000 * 1.45% = $4,350; $5,250 withheld -> $900 credit.
        assert_eq!(eval_l24(300_000, 5_250), Money::from_dollars(900));
    }
}
