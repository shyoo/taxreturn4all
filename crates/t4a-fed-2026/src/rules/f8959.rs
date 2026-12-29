//! Form 8959 — Additional Medicare Tax (`irs.p505.2026`, p. 34; `irs.f8959.2025`, `irs.i8959.2025`).

use super::{money, status};
use crate::Params;
use std::collections::BTreeSet;
use t4a_graph::{Graph, GraphError};
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::f8959::{
    W2MedicareRow, compute_f8959_part1_2_tax, compute_f8959_part5_withholding,
    w2_has_blank_box5_with_box6,
};

const CITE: &str = "irs.p505.2026, p. 34; irs.f8959.2025; irs.i8959.2025";
const PART5_CITE: &str = "irs.i8959.2025, p. 4";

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
            let addl_rate = ExactRate {
                num: p.medicare_niit.addl_medicare_rate.numerator(),
                den: p.medicare_niit.addl_medicare_rate.denominator(),
            };
            Money::from_cents(compute_f8959_part1_2_tax(
                wages.cents(),
                se.cents(),
                thr.cents(),
                addl_rate,
            ))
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
            "us.w2.*.box5",
            "us.w2.*.box6",
        ],
        |c| {
            let mut indices = BTreeSet::new();
            for pattern in ["us.w2.*.box5", "us.w2.*.box6"] {
                for (id, _) in c.query(pattern) {
                    if let Some(idx) = id.split('.').nth(2).and_then(|s| s.parse::<usize>().ok()) {
                        indices.insert(idx);
                    }
                }
            }
            // Exact reduced 1.45% = 145/10000 = 29/2000 (irs.i8959.2025, p. 4).
            let reg_rate = ExactRate { num: 29, den: 2000 };
            if !indices.is_empty() {
                let mut rows = Vec::with_capacity(indices.len());
                for idx in indices {
                    let b5_id = format!("us.w2.{idx}.box5");
                    let b6_id = format!("us.w2.{idx}.box6");
                    let row = W2MedicareRow {
                        box5_wages_cents: c.get_money(&b5_id).cents(),
                        box6_withheld_cents: c.get_money(&b6_id).cents(),
                    };
                    if w2_has_blank_box5_with_box6(row) {
                        c.emit_warning(
                            format!(
                                "Form W-2 #{idx} reports Medicare tax withheld (Box 6) with blank or zero Medicare wages (Box 5); excluded from Form 8959 line 24. Verify Box 5 on your W-2."
                            ),
                            vec![b5_id, b6_id],
                            Some(PART5_CITE.into()),
                        );
                    }
                    rows.push(row);
                }
                Money::from_cents(compute_f8959_part5_withholding(&rows, reg_rate))
            } else {
                let fallback = [W2MedicareRow {
                    box5_wages_cents: c.get_money("us.documents.medicare_wages").cents(),
                    box6_withheld_cents: c.get_money("us.documents.medicare_tax_withheld").cents(),
                }];
                Money::from_cents(compute_f8959_part5_withholding(&fallback, reg_rate))
            }
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::{Diagnostic, Graph, Severity, Value};

    fn make_graph() -> Graph {
        let mut g = Graph::new();
        g.register_input("us.filing_status", "filing status");
        g.register_input("us.documents.medicare_wages", "medicare wages");
        g.register_input("us.documents.medicare_tax_withheld", "medicare withheld");
        g.register_input("us.w2.*.box5", "w2 box 5");
        g.register_input("us.w2.*.box6", "w2 box 6");
        g.register_input("us.schse.l4a", "se");
        register(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Text("single".into()));
        g
    }

    fn eval_l24(wages: i64, withheld: i64) -> Money {
        let mut g = make_graph();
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

    fn eval_w2s(w2s: &[(Option<i64>, i64)]) -> (Money, Vec<Diagnostic>) {
        let mut g = make_graph();
        let mut sum5 = 0i64;
        let mut sum6 = 0i64;
        for (idx, &(b5, b6)) in w2s.iter().enumerate() {
            if let Some(w) = b5 {
                g.set_value(
                    format!("us.w2.{idx}.box5"),
                    Value::Money(Money::from_dollars(w)),
                );
                sum5 += w;
            }
            g.set_value(
                format!("us.w2.{idx}.box6"),
                Value::Money(Money::from_dollars(b6)),
            );
            sum6 += b6;
        }
        g.set_value(
            "us.documents.medicare_wages",
            Value::Money(Money::from_dollars(sum5)),
        );
        g.set_value(
            "us.documents.medicare_tax_withheld",
            Value::Money(Money::from_dollars(sum6)),
        );
        g.recompute_all();
        let val = g
            .get_value("us.f8959.l24")
            .as_money()
            .unwrap_or(Money::ZERO);
        (val, g.get_diagnostics().to_vec())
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

    #[test]
    fn f8959_l24_multi_w2_excludes_blank_box5_with_warning() {
        let (val, diags) = eval_w2s(&[(Some(50_000), 725), (None, 33)]);
        assert_eq!(val, Money::ZERO);
        let warning = diags
            .iter()
            .find(|d| d.severity == Severity::Warning)
            .expect("expected warning for blank Box 5 with positive Box 6");
        assert!(warning.ids.contains(&"us.w2.1.box5".to_string()));
        assert!(warning.ids.contains(&"us.w2.1.box6".to_string()));
        assert_eq!(warning.citation.as_deref(), Some("irs.i8959.2025, p. 4"));

        // Half-dollar tie via W-2 rows: $35,000 / $508 -> $0, no warning.
        let (tie_val, tie_diags) = eval_w2s(&[(Some(35_000), 508)]);
        assert_eq!(tie_val, Money::ZERO);
        assert!(tie_diags.iter().all(|d| d.severity != Severity::Warning));

        // Multi-W-2 excess: ($150k + $250k) * 1.45% = $5,800; ($2,175 + $4,075) = $6,250 -> $450.
        let (multi_val, multi_diags) = eval_w2s(&[(Some(150_000), 2_175), (Some(250_000), 4_075)]);
        assert_eq!(multi_val, Money::from_dollars(450));
        assert!(multi_diags.iter().all(|d| d.severity != Severity::Warning));
    }
}
