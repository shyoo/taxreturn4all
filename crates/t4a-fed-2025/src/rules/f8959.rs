use super::*;
const C: &str = "Form 8959 (2025) lines 1-24; i8959 (2025) pp.1-4";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (n, label, dep) in [
        (1, "Medicare wages", "us.w2.*.box5"),
        (14, "RRTA compensation", "us.w2.*.box14_rrta_compensation"),
        (20, "Medicare wage base", "us.f8959.l1"),
        (
            23,
            "RRTA Additional Medicare withholding",
            "us.w2.*.box14_rrta_additional_medicare_withheld",
        ),
    ] {
        sum(g, &format!("us.f8959.l{n}"), label, C, &[dep])?;
    }
    boundary(
        g,
        "us.f8959.l2",
        "Unreported tips subject to Medicare",
        C,
        &["us.f4137.l6"],
    )?;
    boundary(g, "us.f8959.l3", "Form 8919 wages", C, &["us.f8919.l6"])?;
    sum(
        g,
        "us.f8959.l8",
        "Net self-employment earnings",
        C,
        &["us.schse.l6"],
    )?;
    sum(
        g,
        "us.f8959.l4",
        "Total Medicare wages",
        C,
        &["us.f8959.l1", "us.f8959.l2", "us.f8959.l3"],
    )?;
    money(
        g,
        "us.f8959.l10",
        "Medicare wages carried into active self-employment part",
        "Line 4 if line 8 is positive; otherwise skip Part II",
        "i8959 (2025) p.3, Part II",
        &["us.f8959.l4", "us.f8959.l8"],
        |c| {
            if c.get_money("us.f8959.l8") > Money::ZERO {
                c.get_money("us.f8959.l4")
            } else {
                Money::ZERO
            }
        },
    )?;
    for (n, activity) in [
        (5, None),
        (9, Some("us.f8959.l8")),
        (15, Some("us.f8959.l14")),
    ] {
        let mut deps = vec!["us.filing_status"];
        if let Some(id) = activity {
            deps.push(id);
        }
        money(
            g,
            &format!("us.f8959.l{n}"),
            "Additional Medicare threshold",
            "Threshold by status; skip inactive Parts II and III",
            C,
            &deps,
            move |c| {
                if activity.is_some_and(|id| c.get_money(id) <= Money::ZERO) {
                    Money::ZERO
                } else {
                    *Params::load().additional_medicare.threshold.get(status(c))
                }
            },
        )?;
    }
    for (n, a, b) in [
        (6, 4, 5),
        (11, 9, 10),
        (12, 8, 11),
        (16, 14, 15),
        (22, 19, 21),
    ] {
        difference(
            g,
            &format!("us.f8959.l{n}"),
            "Excess over threshold",
            C,
            &format!("us.f8959.l{a}"),
            &format!("us.f8959.l{b}"),
        )?;
    }
    for (n, input) in [(7, 6), (13, 12), (17, 16)] {
        let dep = format!("us.f8959.l{input}");
        money(
            g,
            &format!("us.f8959.l{n}"),
            "Additional Medicare tax",
            "Excess × Params.additional_medicare.rate",
            C,
            &[&dep.clone()],
            move |c| {
                c.get_money(&dep)
                    .non_negative()
                    .mul_rate(Params::load().additional_medicare.rate)
            },
        )?;
    }
    sum(
        g,
        "us.f8959.l18",
        "Total Additional Medicare Tax",
        C,
        &["us.f8959.l7", "us.f8959.l13", "us.f8959.l17"],
    )?;
    money(
        g,
        "us.f8959.l21",
        "Regular Medicare withholding",
        "line 20 × Params.core.employee_medicare_rate",
        C,
        &["us.f8959.l20"],
        |c| {
            c.get_money("us.f8959.l20")
                .mul_rate(Params::load().core.employee_medicare_rate)
        },
    )?;
    sum(
        g,
        "us.f8959.l24",
        "Additional Medicare withholding credit",
        C,
        &["us.f8959.l22", "us.f8959.l23"],
    )?;
    sum(
        g,
        "us.f8959.l19",
        "Medicare tax withheld including uncollected tax",
        "i8959 (2025) p.4, Line 19",
        &[
            "us.w2.*.box6",
            "us.documents.uncollected_medicare",
            "us.w2.*.box12_code_b",
            "us.w2.*.box12_code_n",
        ],
    )?;
    node(
        g,
        "us.f8959.must_file",
        "Form 8959 must be attached",
        "Excess Medicare/SE wages or RRTA compensation, or Additional Medicare withholding",
        "i8959 (2025) p.1, Who Must File",
        &[
            "us.f8959.l4",
            "us.f8959.l5",
            "us.f8959.l8",
            "us.f8959.l14",
            "us.f8959.l15",
            "us.f8959.l24",
        ],
        |c| {
            Value::Bool(
                c.get_money("us.f8959.l4") + c.get_money("us.f8959.l8").non_negative()
                    > c.get_money("us.f8959.l5")
                    || c.get_money("us.f8959.l14") > c.get_money("us.f8959.l15")
                    || c.get_money("us.f8959.l24") > Money::ZERO,
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instructions_parts_ii_and_iii_are_blank_when_their_income_is_absent() {
        // i8959 (2025) pp.3-4 requires skipping the SE and RRTA parts when absent.
        // Synthetic amounts also check that activating those parts preserves their tax.
        let mut g = Graph::new();
        register(&mut g).unwrap();
        g.set_value("us.filing_status", Value::Enum("mfj".into()));
        let set = |g: &mut Graph, id: &str, dollars| {
            g.set_value(id, Value::Money(Money::from_dollars(dollars)));
        };
        set(&mut g, "us.w2.0.box5", 330_000);
        set(&mut g, "us.w2.0.box6", 4_875);
        for id in ["us.f8959.l9", "us.f8959.l10", "us.f8959.l15"] {
            assert_eq!(g.get_value(id), &Value::Money(Money::ZERO), "{id}");
        }
        assert_eq!(
            g.get_value("us.f8959.l18"),
            &Value::Money(Money::from_dollars(720))
        );
        assert_eq!(
            g.get_value("us.f8959.l24"),
            &Value::Money(Money::from_dollars(90))
        );
        set(&mut g, "us.schse.l6", 80_000);
        assert_eq!(
            g.get_value("us.f8959.l9"),
            &Value::Money(Money::from_dollars(250_000))
        );
        assert_eq!(
            g.get_value("us.f8959.l10"),
            &Value::Money(Money::from_dollars(330_000))
        );
        assert_eq!(
            g.get_value("us.f8959.l18"),
            &Value::Money(Money::from_dollars(1_440))
        );
        set(&mut g, "us.w2.0.box14_rrta_compensation", 300_000);
        assert_eq!(
            g.get_value("us.f8959.l15"),
            &Value::Money(Money::from_dollars(250_000))
        );
        assert_eq!(
            g.get_value("us.f8959.l18"),
            &Value::Money(Money::from_dollars(1_890))
        );
        set(&mut g, "us.schse.l6", 0);
        set(&mut g, "us.w2.0.box14_rrta_compensation", 0);
        for id in ["us.f8959.l9", "us.f8959.l10", "us.f8959.l15"] {
            assert_eq!(g.get_value(id), &Value::Money(Money::ZERO), "{id}");
        }
        set(&mut g, "us.w2.0.box5", 100_000);
        set(&mut g, "us.w2.0.box6", 1_450);
        assert_eq!(g.get_value("us.f8959.must_file"), &Value::Bool(false));
    }
}
