use super::*;
const C: &str = "Schedule 8812 (2025) pp.1-2; i1040s8 (2025) pp.1-4,8-9";
/// Schedule 8812 (2025) p.2, "Next" after line 20: skip Part II-B (leave lines 21-26 blank)
/// unless line 16b is $5,100 or more and line 20 is less than line 17.
/// A printed Yes/No question: `None` when the form never reaches it.
type Answer = fn(&EvalContext) -> Option<bool>;
const PART_II_B: &str = "Schedule 8812 (2025) p.2, line 20 Next";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    sum(g, "us.sch8812.l1", "AGI", C, &["us.f1040.l11a"])?;
    for (line, dep) in [
        ("2a", "us.puerto_rico.excluded_income"),
        ("2b", "us.f2555.excluded_income"),
        ("2c", "us.f4563.l15"),
    ] {
        if line == "2b" {
            money(
                g,
                "us.sch8812.l2b",
                "Excluded income addback",
                "Form 2555 excluded income (unsupported boundary when > $0)",
                C,
                &[dep],
                |c| {
                    let v = c.get_money("us.f2555.excluded_income");
                    if v > Money::ZERO {
                        unsupported(c, "us.f2555.excluded_income", C);
                    }
                    v
                },
            )?;
        } else {
            boundary(
                g,
                &format!("us.sch8812.l{line}"),
                "Excluded income addback",
                C,
                &[dep],
            )?;
        }
    }
    sum(
        g,
        "us.sch8812.l2d",
        "Excluded income addbacks",
        C,
        &["us.sch8812.l2a", "us.sch8812.l2b", "us.sch8812.l2c"],
    )?;
    sum(
        g,
        "us.sch8812.l3",
        "Modified AGI",
        C,
        &["us.sch8812.l1", "us.sch8812.l2d"],
    )?;
    node(
        g,
        "us.sch8812.l4",
        "Qualifying children under 17",
        "Dependent qualifying child count; taxpayer or at least one joint spouse needs employment-valid SSN",
        C,
        &[
            "us.filing_status",
            "us.dependents.ctc_count",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
            "us.taxpayer.has_valid_tin",
            "us.spouse.has_valid_tin",
        ],
        |c| {
            let own = c.get_bool("us.taxpayer.ssn_valid_for_employment");
            let spouse = c.get_bool("us.spouse.ssn_valid_for_employment");
            let valid = if status(c) == FilingStatus::Mfj {
                (own || spouse)
                    && (own || c.get_bool("us.taxpayer.has_valid_tin"))
                    && (spouse || c.get_bool("us.spouse.has_valid_tin"))
            } else {
                own
            };
            Value::Integer(if valid {
                c.get_integer("us.dependents.ctc_count")
            } else {
                0
            })
        },
    )?;
    node(
        g,
        "us.sch8812.l6",
        "Other credit eligible dependents",
        "Other dependents plus children ineligible for CTC due to taxpayer SSN; taxpayer/spouse need valid TINs",
        C,
        &[
            "us.filing_status",
            "us.dependents.ctc_count",
            "us.dependents.odc_count",
            "us.sch8812.l4",
            "us.taxpayer.has_valid_tin",
            "us.spouse.has_valid_tin",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
        ],
        |c| {
            let valid = c.get_bool("us.taxpayer.has_valid_tin")
                || c.get_bool("us.taxpayer.ssn_valid_for_employment");
            let sp = c.get_bool("us.spouse.has_valid_tin")
                || c.get_bool("us.spouse.ssn_valid_for_employment");
            Value::Integer(if valid && (status(c) != FilingStatus::Mfj || sp) {
                c.get_integer("us.dependents.odc_count") + c.get_integer("us.dependents.ctc_count")
                    - c.get_integer("us.sch8812.l4")
            } else {
                0
            })
        },
    )?;
    for (line, dep, kind) in [
        ("5", "us.sch8812.l4", 0),
        ("7", "us.sch8812.l6", 1),
        ("16b", "us.sch8812.l4", 2),
    ] {
        money(
            g,
            &format!("us.sch8812.l{line}"),
            "Maximum dependent credit",
            "Eligible count × Params.child_tax_credit per-person amount",
            C,
            &[dep],
            move |c| {
                let p = &Params::load().child_tax_credit;
                times(
                    match kind {
                        0 => p.per_child,
                        1 => p.per_other_dependent,
                        _ => p.actc_max_per_child,
                    },
                    c.get_integer(dep),
                )
            },
        )?;
    }
    sum(
        g,
        "us.sch8812.l8",
        "Maximum CTC and ODC",
        C,
        &["us.sch8812.l5", "us.sch8812.l7"],
    )?;
    money(
        g,
        "us.sch8812.l9",
        "Credit phaseout threshold",
        "Params.child_tax_credit.phaseout_start[status]",
        C,
        &["us.filing_status"],
        |c| {
            *Params::load()
                .child_tax_credit
                .phaseout_start
                .get(status(c))
        },
    )?;
    money(
        g,
        "us.sch8812.l10",
        "Excess MAGI rounded upward",
        "Ceil(excess / Params phaseout step) × step",
        C,
        &["us.sch8812.l3", "us.sch8812.l9"],
        |c| {
            let step = Params::load().child_tax_credit.phaseout_step;
            times(
                step,
                ceil_steps(
                    c.get_money("us.sch8812.l3") - c.get_money("us.sch8812.l9"),
                    step,
                ),
            )
        },
    )?;
    money(
        g,
        "us.sch8812.l11",
        "Credit phaseout reduction",
        "line 10 × Params.child_tax_credit.phaseout_rate",
        C,
        &["us.sch8812.l10"],
        |c| {
            c.get_money("us.sch8812.l10")
                .mul_rate(Params::load().child_tax_credit.phaseout_rate)
        },
    )?;
    difference(
        g,
        "us.sch8812.l12",
        "Credit after phaseout",
        C,
        "us.sch8812.l8",
        "us.sch8812.l11",
    )?;
    sum(
        g,
        "us.sch8812.ws.a.l1",
        "Credit Limit Worksheet A: tax",
        C,
        &["us.f1040.l18"],
    )?;
    sum(
        g,
        "us.sch8812.ws.a.l2",
        "Credit Limit Worksheet A: preceding credits",
        C,
        &[
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l5b",
            "us.sch3.l6d",
            "us.sch3.l6f",
            "us.sch3.l6l",
            "us.sch3.l6m",
        ],
    )?;
    difference(
        g,
        "us.sch8812.ws.a.l3",
        "Credit Limit Worksheet A: available tax",
        C,
        "us.sch8812.ws.a.l1",
        "us.sch8812.ws.a.l2",
    )?;
    money(
        g,
        "us.sch8812.ws.a.l4",
        "Credit Limit Worksheet B adjustment",
        "Zero absent relevant credits; worksheet B unsupported",
        C,
        &[
            "us.f5695.l13",
            "us.f8839.l16",
            "us.sch3.l6g",
            "us.sch3.l6h",
            "us.sch8812.l4",
        ],
        |c| {
            if c.get_integer("us.sch8812.l4") > 0
                && ["us.f5695.l13", "us.f8839.l16", "us.sch3.l6g", "us.sch3.l6h"]
                    .iter()
                    .any(|id| c.get_money(id) > Money::ZERO)
            {
                unsupported(c, "us.sch8812.ws.b", C);
            }
            Money::ZERO
        },
    )?;
    difference(
        g,
        "us.sch8812.ws.a.l5",
        "Credit limit",
        C,
        "us.sch8812.ws.a.l3",
        "us.sch8812.ws.a.l4",
    )?;
    sum(
        g,
        "us.sch8812.l13",
        "Available tax credit limit",
        C,
        &["us.sch8812.ws.a.l5"],
    )?;
    minimum(
        g,
        "us.sch8812.l14",
        "Nonrefundable CTC and ODC",
        C,
        "us.sch8812.l12",
        "us.sch8812.l13",
    )?;
    difference(
        g,
        "us.sch8812.l16a",
        "Unused dependent credit",
        C,
        "us.sch8812.l12",
        "us.sch8812.l14",
    )?;
    minimum(
        g,
        "us.sch8812.l17",
        "Potential ACTC",
        C,
        "us.sch8812.l16a",
        "us.sch8812.l16b",
    )?;
    money(
        g,
        "us.sch8812.l18a",
        "ACTC earned income",
        "Earned Income Worksheet: wages + combat pay + net SE profit/loss - SE deduction - excluded Medicaid/incarcerated/NQDC wages",
        C,
        &[
            "us.f1040.l1z",
            "us.f1040.l1i",
            "us.sch1.l3",
            "us.sch1.l6",
            "us.sch1.l15",
            "us.sch1.l8s",
            "us.actc.exclude_medicaid",
            "us.actc.excluded_wages",
        ],
        |c| {
            (c.get_money("us.f1040.l1z")
                + c.get_money("us.f1040.l1i")
                + c.get_money("us.sch1.l3")
                + c.get_money("us.sch1.l6")
                - c.get_money("us.sch1.l15")
                - c.get_money("us.actc.excluded_wages")
                + if c.get_bool("us.actc.exclude_medicaid") {
                    c.get_money("us.sch1.l8s")
                } else {
                    Money::ZERO
                })
            .non_negative()
        },
    )?;
    sum(
        g,
        "us.sch8812.l18b",
        "Nontaxable combat pay",
        C,
        &["us.f1040.l1i"],
    )?;
    money(
        g,
        "us.sch8812.l19",
        "Earned income above ACTC floor",
        "max(0, earned income - Params.child_tax_credit.actc_earned_income_threshold)",
        C,
        &["us.sch8812.l18a"],
        |c| {
            (c.get_money("us.sch8812.l18a")
                - Params::load().child_tax_credit.actc_earned_income_threshold)
                .non_negative()
        },
    )?;
    money(
        g,
        "us.sch8812.l20",
        "Earned income ACTC amount",
        "line 19 × Params.child_tax_credit.actc_rate",
        C,
        &["us.sch8812.l19"],
        |c| {
            c.get_money("us.sch8812.l19")
                .mul_rate(Params::load().child_tax_credit.actc_rate)
        },
    )?;
    money(
        g,
        "us.sch8812.ws.b.l21",
        "Social Security and Medicare taxes paid",
        "W-2 boxes 4+6 + Additional Medicare wage liability - withholding + half SE Additional Medicare",
        C,
        &[
            "us.w2.*.box4",
            "us.w2.*.box6",
            "us.f8959.l7",
            "us.f8959.l22",
            "us.f8959.l13",
            "us.w2.*.box14_rrta_compensation",
        ],
        |c| {
            if !c.sum_money("us.w2.*.box14_rrta_compensation").is_zero() {
                unsupported(c, "us.sch8812.ws.rrta", C);
            }
            c.sum_money("us.w2.*.box4") + c.sum_money("us.w2.*.box6") + c.get_money("us.f8959.l7")
                - c.get_money("us.f8959.l22")
                + c.get_money("us.f8959.l13").mul_rate(Rate::new(1, 2))
        },
    )?;
    sum(
        g,
        "us.sch8812.ws.b.l22",
        "Other FICA taxes",
        C,
        &["us.sch1.l15", "us.sch2.l5", "us.sch2.l6", "us.sch2.l13"],
    )?;
    sum(
        g,
        "us.sch8812.ws.b.l23",
        "FICA tax total",
        C,
        &["us.sch8812.ws.b.l21", "us.sch8812.ws.b.l22"],
    )?;
    sum(
        g,
        "us.sch8812.ws.b.l24",
        "EIC and excess Social Security",
        C,
        &["us.f1040.l27a", "us.sch3.l11"],
    )?;
    difference(
        g,
        "us.sch8812.ws.b.l25",
        "Net FICA taxes",
        C,
        "us.sch8812.ws.b.l23",
        "us.sch8812.ws.b.l24",
    )?;
    money(
        g,
        "us.sch8812.ws.b.l26",
        "Alternative ACTC measure",
        "max(line 20, line 25)",
        C,
        &["us.sch8812.l20", "us.sch8812.ws.b.l25"],
        |c| {
            c.get_money("us.sch8812.l20")
                .max(c.get_money("us.sch8812.ws.b.l25"))
        },
    )?;
    // Schedule 8812 (2025) p.1 line 12 and p.2 lines 16a, 16b, 19 and "Next": the printed
    // Yes/No answers. Lines 19 and Next are reached only when lines 16a and 16b are not zero.
    let answers: [(&str, &[&str], Answer); 3] = [
        ("l12", &["us.sch8812.l8", "us.sch8812.l11"], |c| {
            Some(c.get_money("us.sch8812.l8") > c.get_money("us.sch8812.l11"))
        }),
        (
            "l19",
            &["us.sch8812.l16a", "us.sch8812.l16b", "us.sch8812.l18a"],
            |c| {
                (c.get_money("us.sch8812.l16a") > Money::ZERO
                    && c.get_money("us.sch8812.l16b") > Money::ZERO)
                    .then(|| {
                        c.get_money("us.sch8812.l18a")
                            > Params::load().child_tax_credit.actc_earned_income_threshold
                    })
            },
        ),
        (
            "l20.next",
            &["us.sch8812.l16a", "us.sch8812.l16b", "us.sch8812.l4"],
            |c| {
                (c.get_money("us.sch8812.l16a") > Money::ZERO
                    && c.get_money("us.sch8812.l16b") > Money::ZERO)
                    .then(|| {
                        c.get_integer("us.sch8812.l4")
                            >= Params::load().core.actc_alternative_children
                    })
            },
        ),
    ];
    for (line, deps, answer) in answers {
        for (suffix, want) in [("yes", true), ("no", false)] {
            node(
                g,
                &format!("us.sch8812.{line}.{suffix}"),
                "Schedule 8812 Yes/No answer",
                "Checked when the question is reached and answered this way",
                C,
                deps,
                move |c| Value::Bool(answer(c) == Some(want)),
            )?;
        }
    }
    node(
        g,
        "us.sch8812.part_ii_b",
        "Complete Part II-B",
        "line 16b >= Params.core.actc_alternative_children children's credit and line 20 < line 17 (Puerto Rico residents not modeled)",
        PART_II_B,
        &["us.sch8812.l4", "us.sch8812.l17", "us.sch8812.l20"],
        |c| {
            Value::Bool(
                c.get_integer("us.sch8812.l4") >= Params::load().core.actc_alternative_children
                    && c.get_money("us.sch8812.l20") < c.get_money("us.sch8812.l17"),
            )
        },
    )?;
    for line in ["21", "22", "23", "24", "25", "26"] {
        let worksheet = format!("us.sch8812.ws.b.l{line}");
        let source = worksheet.clone();
        money(
            g,
            &format!("us.sch8812.l{line}"),
            "Part II-B line",
            "Worksheet line when Part II-B applies; otherwise blank",
            PART_II_B,
            &["us.sch8812.part_ii_b", worksheet.as_str()],
            move |c| {
                if c.get_bool("us.sch8812.part_ii_b") {
                    c.get_money(&source)
                } else {
                    Money::ZERO
                }
            },
        )?;
    }
    money(
        g,
        "us.sch8812.l27",
        "Additional child tax credit",
        "min(line 17, line 26) when Part II-B applies; otherwise min(line 17, line 20)",
        C,
        &[
            "us.sch8812.part_ii_b",
            "us.sch8812.l17",
            "us.sch8812.l20",
            "us.sch8812.l26",
            "us.f2555.l45",
        ],
        |c| {
            if c.get_money("us.f2555.l45") > Money::ZERO {
                unsupported(c, "us.f2555.l45", C);
                return Money::ZERO;
            }
            c.get_money("us.sch8812.l17")
                .min(c.get_money(if c.get_bool("us.sch8812.part_ii_b") {
                    "us.sch8812.l26"
                } else {
                    "us.sch8812.l20"
                }))
        },
    )
}
