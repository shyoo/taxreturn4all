use super::*;
const C: &str = "Schedule 1-A (2025) pp.1-2; i1040 (2025) pp.101-110";
fn employee_keys(c: &EvalContext) -> BTreeSet<String> {
    c.query("us.tips.employee.*.reported")
        .iter()
        .map(|(id, _)| id.trim_end_matches("reported").to_owned())
        .chain(
            c.query("us.tips.employee.*.unreported")
                .iter()
                .map(|(id, _)| id.trim_end_matches("unreported").to_owned()),
        )
        .collect()
}
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    sum(g, "us.sch1a.l1", "AGI", C, &["us.f1040.l11b"])?;
    for (line, dep) in [
        ("2a", "us.puerto_rico.excluded_income"),
        ("2b", "us.f2555.l45"),
        ("2c", "us.f2555.l50"),
        ("2d", "us.f4563.l15"),
    ] {
        if matches!(line, "2b" | "2c") {
            sum(
                g,
                &format!("us.sch1a.l{line}"),
                "Excluded income addback",
                C,
                &[dep],
            )?;
        } else {
            boundary(
                g,
                &format!("us.sch1a.l{line}"),
                "Excluded income addback",
                C,
                &[dep],
            )?;
        }
    }
    sum(
        g,
        "us.sch1a.l2e",
        "Excluded income total",
        C,
        &[
            "us.sch1a.l2a",
            "us.sch1a.l2b",
            "us.sch1a.l2c",
            "us.sch1a.l2d",
        ],
    )?;
    sum(
        g,
        "us.sch1a.l3",
        "Modified AGI",
        C,
        &["us.sch1a.l1", "us.sch1a.l2e"],
    )?;
    for (line, dep, label) in [
        (
            "14a",
            "us.overtime.w2_box1_qualified",
            "Qualified W-2 overtime premium",
        ),
        (
            "14b",
            "us.overtime.1099_qualified",
            "Qualified 1099 overtime premium",
        ),
    ] {
        sum(g, &format!("us.sch1a.l{line}"), label, C, &[dep])?;
    }
    for (line, field, fallback) in [
        ("4a", "reported", "us.w2.*.box7_qualified_tips"),
        ("4b", "unreported", "us.f4137.l1.a.c"),
    ] {
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Single employer qualified tips",
            "Zero for multiple employers; otherwise reported qualified tip component",
            C,
            &[
                "us.tips.employee.*.reported",
                "us.tips.employee.*.unreported",
                "us.w2.*.box7_qualified_tips",
                fallback,
            ],
            move |c| {
                let rows = employee_keys(c);
                if rows.len() > 1 {
                    Money::ZERO
                } else if let Some(prefix) = rows.first() {
                    c.get_money(&format!("{prefix}{field}"))
                } else if c.query("us.w2.*.box7_qualified_tips").len() > 1 {
                    Money::ZERO
                } else if fallback.contains('*') {
                    c.sum_money(fallback)
                } else {
                    c.get_money(fallback)
                }
            },
        )?;
    }
    money(
        g,
        "us.sch1a.l4c",
        "Qualified employee tips",
        "Single employer: larger of 4a/4b; multiple employer worksheet requires per-employer reconciliation",
        C,
        &[
            "us.sch1a.l4a",
            "us.sch1a.l4b",
            "us.w2.*.box7_qualified_tips",
            "us.tips.multiple_employers_worksheet",
            "us.tips.employee.*.reported",
            "us.tips.employee.*.unreported",
        ],
        |c| {
            let rows = employee_keys(c);
            if !rows.is_empty() {
                return rows
                    .iter()
                    .map(|prefix| {
                        c.get_money(&format!("{prefix}reported"))
                            .max(c.get_money(&format!("{prefix}unreported")))
                    })
                    .sum();
            }
            if c.query("us.w2.*.box7_qualified_tips").len() > 1 {
                unsupported(c, "us.tips.multiple_employers_worksheet", C);
                return c.get_money("us.tips.multiple_employers_worksheet");
            }
            c.get_money("us.sch1a.l4a").max(c.get_money("us.sch1a.l4b"))
        },
    )?;
    money(
        g,
        "us.sch1a.l5",
        "Qualified business tips",
        "min(tips, net income after allocable deductions)",
        C,
        &[
            "us.tips.trade_or_business",
            "us.tips.trade_or_business_net_income",
            "us.tips.allocable_deductions",
            "us.tips.business.*.qualified_tips",
            "us.tips.business.*.net_profit",
            "us.tips.business.*.other_deductions",
        ],
        |c| {
            let rows = c.query("us.tips.business.*.qualified_tips");
            if !rows.is_empty() {
                return rows
                    .iter()
                    .map(|(id, value)| {
                        let prefix = id.trim_end_matches("qualified_tips");
                        value.as_money().unwrap_or(Money::ZERO).min(
                            (c.get_money(&format!("{prefix}net_profit"))
                                - c.get_money(&format!("{prefix}other_deductions")))
                            .non_negative(),
                        )
                    })
                    .sum();
            }
            c.get_money("us.tips.trade_or_business").min(
                (c.get_money("us.tips.trade_or_business_net_income")
                    - c.get_money("us.tips.allocable_deductions"))
                .non_negative(),
            )
        },
    )?;
    sum(
        g,
        "us.sch1a.l6",
        "Total qualified tips",
        C,
        &["us.sch1a.l4c", "us.sch1a.l5"],
    )?;
    money(
        g,
        "us.sch1a.l7",
        "Capped qualified tips",
        "min(line 6, Params.tips_deduction.max_deduction)",
        C,
        &["us.sch1a.l6"],
        |c| {
            c.get_money("us.sch1a.l6")
                .min(Params::load().tips_deduction.max_deduction)
        },
    )?;
    sum(
        g,
        "us.sch1a.l14c",
        "Total qualified overtime",
        C,
        &["us.sch1a.l14a", "us.sch1a.l14b"],
    )?;
    money(
        g,
        "us.sch1a.l15",
        "Capped qualified overtime",
        "min(line 14c, Params.overtime_deduction.max_deduction[status])",
        C,
        &["us.sch1a.l14c", "us.filing_status"],
        |c| {
            c.get_money("us.sch1a.l14c").min(
                Params::load()
                    .overtime_deduction
                    .max_deduction
                    .get(status(c))
                    .copied()
                    .unwrap_or(Money::ZERO),
            )
        },
    )?;
    for (line, vehicle) in [("22a.iii", 0), ("22b.iii", 1)] {
        let paid = format!("us.car_loan.{vehicle}.interest_paid");
        let deducted = format!("us.car_loan.{vehicle}.interest_deducted_business");
        let eligibility = format!("us.car_loan.{vehicle}.is_eligible");
        let deps = [paid.as_str(), deducted.as_str(), eligibility.as_str()];
        let (a, b, e) = (paid.clone(), deducted.clone(), eligibility.clone());
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Qualified passenger vehicle interest",
            "Qualified loan interest less amount deducted elsewhere; eligibility must be confirmed",
            C,
            &deps,
            move |c| {
                if !c.get_money(&a).is_zero() && !c.get_bool(&e) {
                    unsupported(c, &e, C);
                    return Money::ZERO;
                }
                (c.get_money(&a) - c.get_money(&b)).non_negative()
            },
        )?;
    }
    sum(
        g,
        "us.sch1a.l23",
        "Qualified vehicle interest total",
        C,
        &["us.sch1a.l22a.iii", "us.sch1a.l22b.iii"],
    )?;
    money(
        g,
        "us.sch1a.l24",
        "Capped vehicle loan interest",
        "min(line 23, Params.car_loan_interest_deduction.max_deduction)",
        C,
        &["us.sch1a.l23"],
        |c| {
            c.get_money("us.sch1a.l23")
                .min(Params::load().car_loan_interest_deduction.max_deduction)
        },
    )?;
    // Parts II-IV are filled out only with qualified tips, overtime or vehicle loan interest
    // (Schedule 1-A (2025) pp.1-2, the Caution under each part). With none, the part's capped
    // amount (line 7, 15 or 24) is zero and its MAGI and threshold lines stay blank; its
    // deduction (line 13, 21 or 30) is zero either way. Part V has no such condition.
    const PARTS: [(u8, Option<u8>); 4] = [(8, Some(7)), (16, Some(15)), (25, Some(24)), (31, None)];
    for (line, label) in [
        (8, "Tips MAGI"),
        (16, "Overtime MAGI"),
        (25, "Car loan MAGI"),
        (31, "Senior MAGI"),
    ] {
        let cap = PARTS
            .iter()
            .find(|(magi, _)| *magi == line)
            .and_then(|(_, cap)| cap.map(|cap| format!("us.sch1a.l{cap}")));
        let mut deps = vec!["us.sch1a.l3".to_string()];
        deps.extend(cap.clone());
        let deps: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("us.sch1a.l{line}"),
            label,
            "Line 3 when the part applies",
            C,
            &deps,
            move |c| match &cap {
                Some(cap) if c.get_money(cap).is_zero() => Money::ZERO,
                _ => c.get_money("us.sch1a.l3"),
            },
        )?;
    }
    for (line, kind) in [(9, 0), (17, 1), (26, 2), (32, 3)] {
        let cap = PARTS[kind].1.map(|cap| format!("us.sch1a.l{cap}"));
        let mut deps = vec!["us.filing_status".to_string()];
        deps.extend(cap.clone());
        let deps: Vec<&str> = deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Deduction phaseout threshold",
            "Applicable Params threshold by filing status, when the part applies",
            C,
            &deps,
            move |c| {
                if cap.as_ref().is_some_and(|cap| c.get_money(cap).is_zero()) {
                    return Money::ZERO;
                }
                let p = Params::load();
                let s = status(c);
                match kind {
                    0 => p
                        .tips_deduction
                        .phaseout_start
                        .get(s)
                        .copied()
                        .unwrap_or(Money::ZERO),
                    1 => p
                        .overtime_deduction
                        .phaseout_start
                        .get(s)
                        .copied()
                        .unwrap_or(Money::ZERO),
                    2 => *p.car_loan_interest_deduction.phaseout_start.get(s),
                    _ => p
                        .senior_deduction
                        .phaseout_start
                        .get(s)
                        .copied()
                        .unwrap_or(Money::ZERO),
                }
            },
        )?;
    }
    for (line, a, b) in [(10, 8, 9), (18, 16, 17), (27, 25, 26), (33, 31, 32)] {
        difference(
            g,
            &format!("us.sch1a.l{line}"),
            "MAGI excess",
            C,
            &format!("us.sch1a.l{a}"),
            &format!("us.sch1a.l{b}"),
        )?;
    }
    for (line, input, kind) in [(11, 10, 0), (19, 18, 1), (28, 27, 2)] {
        let dep = format!("us.sch1a.l{input}");
        node(
            g,
            &format!("us.sch1a.l{line}"),
            "Phaseout step count",
            "Tips/overtime floor(excess / step); vehicle ceil(excess / step)",
            C,
            &[&dep.clone()],
            move |c| {
                let p = Params::load();
                let step = match kind {
                    0 => p.tips_deduction.step,
                    1 => p.overtime_deduction.step,
                    _ => p.car_loan_interest_deduction.step,
                };
                Value::Integer(if kind == 2 {
                    ceil_steps(c.get_money(&dep), step)
                } else {
                    c.get_money(&dep).cents() / step.cents()
                })
            },
        )?;
    }
    for (line, input, kind) in [(12, 11, 0), (20, 19, 1), (29, 28, 2)] {
        let dep = format!("us.sch1a.l{input}");
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Phaseout reduction",
            "Step count × Params reduction per step",
            C,
            &[&dep.clone()],
            move |c| {
                let p = Params::load();
                times(
                    match kind {
                        0 => p.tips_deduction.reduction_per_step,
                        1 => p.overtime_deduction.reduction_per_step,
                        _ => p.car_loan_interest_deduction.reduction_per_step,
                    },
                    c.get_integer(&dep),
                )
            },
        )?;
    }
    for (line, cap, reduction, ssn) in [(13, 7, 12, true), (21, 15, 20, true), (30, 24, 29, false)]
    {
        let a = format!("us.sch1a.l{cap}");
        let b = format!("us.sch1a.l{reduction}");
        let deps = [
            a.as_str(),
            b.as_str(),
            "us.filing_status",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
            "us.tips.is_eligible",
            "us.overtime.is_eligible",
        ];
        let (aa, bb) = (a.clone(), b.clone());
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Allowable additional deduction",
            "max(0, capped amount - reduction), subject to joint return and SSN requirements",
            C,
            &deps,
            move |c| {
                if ssn && status(c) == FilingStatus::Mfs {
                    return Money::ZERO;
                }
                if ssn && c.get_money(&aa) > Money::ZERO {
                    let eligibility = if line == 13 {
                        "us.tips.is_eligible"
                    } else {
                        "us.overtime.is_eligible"
                    };
                    if !c.get_bool(eligibility) {
                        unsupported(c, eligibility, C);
                        return Money::ZERO;
                    }
                    // Eligibility confirmation includes SSNs for every recipient, occupation/FLSA,
                    // qualified voluntary tips, and applicable reporting/transitional requirements.
                    if !c.get_bool("us.taxpayer.ssn_valid_for_employment")
                        && !(status(c) == FilingStatus::Mfj
                            && c.get_bool("us.spouse.ssn_valid_for_employment"))
                    {
                        return Money::ZERO;
                    }
                }
                (c.get_money(&aa) - c.get_money(&bb)).non_negative()
            },
        )?;
    }
    money(
        g,
        "us.sch1a.l34",
        "Senior deduction phaseout",
        "line 33 × Params.senior_deduction.phaseout_rate",
        C,
        &["us.sch1a.l33"],
        |c| {
            c.get_money("us.sch1a.l33")
                .mul_rate(Params::load().senior_deduction.phaseout_rate)
        },
    )?;
    money(
        g,
        "us.sch1a.l35",
        "Senior deduction per eligible person",
        "max(0, Params.senior_deduction.amount - line 34)",
        C,
        &["us.sch1a.l34"],
        |c| (Params::load().senior_deduction.amount - c.get_money("us.sch1a.l34")).non_negative(),
    )?;
    for (line, person) in [("36a", "taxpayer"), ("36b", "spouse")] {
        let age = format!("us.std_ded.{person}_65_or_older");
        let ssn = format!("us.{person}.ssn_valid_for_employment");
        let deps = [
            age.as_str(),
            ssn.as_str(),
            "us.filing_status",
            "us.sch1a.l35",
        ];
        let (a, s) = (age.clone(), ssn.clone());
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Individual senior deduction",
            "Eligible age and SSN; married taxpayers must file jointly",
            C,
            &deps,
            move |c| {
                if status(c) != FilingStatus::Mfs
                    && (person == "taxpayer" || status(c) == FilingStatus::Mfj)
                    && c.get_bool(&a)
                    && c.get_bool(&s)
                {
                    c.get_money("us.sch1a.l35")
                } else {
                    Money::ZERO
                }
            },
        )?;
    }
    sum(
        g,
        "us.sch1a.l37",
        "Enhanced deduction for seniors",
        C,
        &["us.sch1a.l36a", "us.sch1a.l36b"],
    )?;
    sum(
        g,
        "us.sch1a.l38",
        "Total additional deductions",
        C,
        &[
            "us.sch1a.l13",
            "us.sch1a.l21",
            "us.sch1a.l30",
            "us.sch1a.l37",
        ],
    )
}
