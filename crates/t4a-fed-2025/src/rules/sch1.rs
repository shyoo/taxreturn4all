use super::*;
const C: &str = "Schedule 1 (2025) pp.1-2; i1040 (2025) pp.88-101";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "us.sch1.l1",
        "Taxable state income tax refunds",
        "Zero for prior non-itemizers; tax-benefit worksheet required for itemizers",
        C,
        &[
            "us.1099-g.*.box2",
            "us.prior_year.itemized_deductions",
            "us.prior_year.taxable_refund",
        ],
        |c| {
            if c.sum_money("us.1099-g.*.box2").is_zero() {
                return Money::ZERO;
            }
            if c.get("us.prior_year.itemized_deductions").is_absent() {
                c.emit_error("Confirm whether the prior-year federal return itemized deductions before classifying a state tax refund",vec!["us.prior_year.itemized_deductions".into()],Some(C.into()));
                return Money::ZERO;
            }
            if c.get_bool("us.prior_year.itemized_deductions") {
                unsupported(c, "us.prior_year.taxable_refund", C);
                c.get_money("us.prior_year.taxable_refund")
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "us.sch1.l4",
        "Other gains or losses",
        "Form 4797 line 18b plus optional Form 4684 line 38b (Unsupported if nonzero)",
        C,
        &["us.f4797.l18b", "us.f4684.l38b"],
        |c| {
            if !c.get("us.f4684.l38b").is_absent() && !c.get_money("us.f4684.l38b").is_zero() {
                unsupported(c, "us.f4684.l38b", C);
            }
            c.get_money("us.f4797.l18b") + c.get_money("us.f4684.l38b")
        },
    )?;
    money(
        g,
        "us.sch1.l8p",
        "Excess business loss",
        "Disallowed excess business loss from Form 461 (IRC § 461(l))",
        C,
        &["us.f461.excess_business_loss"],
        |c| c.get_money("us.f461.excess_business_loss"),
    )?;
    for (line, label, deps) in [
        ("2a", "Alimony received", vec!["us.alimony.received"]),
        ("6", "Farm income", vec!["us.schf.l34"]),
        ("8a", "Net operating loss", vec!["us.nol.deduction"]),
        (
            "8c",
            "Taxable cancellation of debt",
            vec!["us.cancellation_of_debt"],
        ),
        ("8e", "Archer MSA income", vec!["us.f8853.income"]),
        ("8f", "HSA income", vec!["us.f8889.l16", "us.f8889.l20"]),
        ("8m", "Olympic prizes", vec!["us.olympic_prizes"]),
        ("8n", "Section 951 inclusion", vec!["us.f5471.inclusion"]),
        ("8o", "GILTI inclusion", vec!["us.f8992.inclusion"]),
        ("8q", "ABLE distributions", vec!["us.able.taxable"]),
        (
            "12",
            "Business expenses from Form 2106",
            vec!["us.f2106.l10"],
        ),
        ("13", "HSA deduction", vec!["us.f8889.l13"]),
        ("14", "Armed Forces moving expenses", vec!["us.f3903.l5"]),
        (
            "16",
            "Self-employed retirement plans",
            vec!["us.self_employed_sep_simple_qualified"],
        ),
        ("19a", "Alimony paid", vec!["us.alimony.paid"]),
        ("23", "Archer MSA deduction", vec!["us.f8853.l5"]),
    ] {
        if matches!(line, "8f" | "13") {
            sum(g, &format!("us.sch1.l{line}"), label, C, &deps)?;
        } else {
            boundary(g, &format!("us.sch1.l{line}"), label, C, &deps)?;
        }
    }
    node(
        g,
        "us.sch1.scope",
        "Schedule 1 and Schedule E scope check",
        "Validates that rental real estate facts are within supported scope",
        "Schedule 1 (2025) line 5; i1040se (2025) pp.1-12",
        &[
            "us.rental.property.*.property_type",
            "us.rental.property.*.commercial_or_nonresidential",
            "us.rental.property.*.personal_use_days",
            "us.rental.property.*.disposition",
            "us.rental.property.*.disposed_of_in_tax_year",
            "us.sche.real_estate_professional",
            "us.rental.real_estate_professional",
            "us.f8582.other_passive_activities",
            "us.f4835.**",
            "us.k1.scope_check",
        ],
        |c| {
            let _ = c.get_bool("us.k1.scope_check");
            if !c.query("us.f4835.**").is_empty() {
                unsupported(
                    c,
                    "us.sche",
                    "f1040se (2025) line 40, Form 4835 farm rental is unsupported",
                );
            }
            for (id, val) in c.query("us.rental.property.*.commercial_or_nonresidential") {
                if val.as_bool() == Some(true) {
                    unsupported(
                        c,
                        id,
                        "i1040se (2025) p.5, commercial or nonresidential rental property is unsupported",
                    );
                }
            }
            for (id, val) in c.query("us.rental.property.*.property_type") {
                if let Some(s) = val.as_str() {
                    if !matches!(s, "single_family" | "multi_family" | "1" | "2") {
                        unsupported(
                            c,
                            id,
                            "i1040se (2025) p.5, property types other than single-family or multi-family residential are unsupported",
                        );
                    }
                } else if let Some(n) = val.as_integer() {
                    if !(1..=2).contains(&n) {
                        unsupported(
                            c,
                            id,
                            "i1040se (2025) p.5, property types other than 1 or 2 are unsupported",
                        );
                    }
                }
            }
            for (id, val) in c.query("us.rental.property.*.personal_use_days") {
                if val.as_integer().unwrap_or(0) > 0 {
                    unsupported(
                        c,
                        id,
                        "i1040se (2025) p.5; IRC § 280A, personal use days > 0 is unsupported",
                    );
                }
            }
            for (id, val) in c.query("us.rental.property.*.disposition") {
                if val.as_bool() == Some(true) {
                    unsupported(
                        c,
                        id,
                        "IRC § 469(g), dispositions of rental activities are unsupported",
                    );
                }
            }
            for (id, val) in c.query("us.rental.property.*.disposed_of_in_tax_year") {
                if val.as_bool() == Some(true) {
                    unsupported(
                        c,
                        id,
                        "IRC § 469(g), dispositions of rental activities are unsupported",
                    );
                }
            }
            if c.get_bool("us.sche.real_estate_professional")
                || c.get_bool("us.rental.real_estate_professional")
            {
                unsupported(
                    c,
                    "us.sche.real_estate_professional",
                    "IRC § 469(c)(7), real estate professional status is unsupported",
                );
            }
            if !c.get("us.f8582.other_passive_activities").is_absent()
                && !c.get_money("us.f8582.other_passive_activities").is_zero()
            {
                unsupported(
                    c,
                    "us.f8582.other_passive_activities",
                    "f8582 (2025) lines 2a-2d, other passive activities are unsupported",
                );
            }
            Value::Bool(true)
        },
    )?;
    money(
        g,
        "us.sch1.l5",
        "Rental and passthrough income",
        "Schedule E line 26 when rental properties are present; fallback to us.sche.l41 or us.sche.net_rental_royalty input when no property facts are entered",
        C,
        &[
            "us.sche.l23b",
            "us.sche.l26",
            "us.sche.l32",
            "us.sche.l37",
            "us.sche.l41",
            "us.sche.net_rental_royalty",
            "us.rental.property.0.property_type",
            "us.rental.property.1.property_type",
            "us.rental.property.2.property_type",
            "us.rental.property.0.l3",
            "us.rental.property.1.l3",
            "us.rental.property.2.l3",
            "us.rental.property.0.fair_rental_days",
            "us.rental.property.1.fair_rental_days",
            "us.rental.property.2.fair_rental_days",
            "us.k1.scope_check",
            "us.sch1.scope",
        ],
        |c| {
            let _ = c.get_bool("us.k1.scope_check");
            let has_properties = (0..3).any(|p| {
                c.get_integer(&format!("us.rental.property.{p}.property_type")) > 0
                    || !c.get(&format!("us.rental.property.{p}.l3")).is_absent()
                    || !c
                        .get(&format!("us.rental.property.{p}.fair_rental_days"))
                        .is_absent()
            });
            let has_k1_sche = !c.get_money("us.sche.l23b").is_zero()
                || !c.get_money("us.sche.l32").is_zero()
                || !c.get_money("us.sche.l37").is_zero();
            if has_properties || has_k1_sche {
                c.get_money("us.sche.l26") + c.get_money("us.sche.l32") + c.get_money("us.sche.l37")
            } else if !c.get("us.sche.l41").is_absent() {
                unsupported(c, "us.sche.l41", C);
                c.get_money("us.sche.l41")
            } else if !c.get("us.sche.net_rental_royalty").is_absent() {
                unsupported(c, "us.sche.net_rental_royalty", C);
                c.get_money("us.sche.net_rental_royalty")
            } else {
                Money::ZERO
            }
        },
    )?;
    sum(g, "us.sch1.l3", "Business income", C, &["us.schc.l31"])?;
    sum(g, "us.sch1.l15", "Deductible SE tax", C, &["us.schse.l13"])?;
    // Line 8a is printed as a subtraction, while the upstream NOL deduction is positive.
    money(
        g,
        "us.sch1.l8a",
        "Income exclusion",
        "Negative upstream deduction; unsupported if supplied",
        C,
        &["us.nol.deduction"],
        |c| {
            if !c.get("us.nol.deduction").is_absent() {
                unsupported(c, "us.nol.deduction", C);
            }
            -c.get_money("us.nol.deduction")
        },
    )?;
    // Line 8d is derived from Form 2555 line 45 (negative).
    sum(
        g,
        "us.sch1.l8d",
        "Foreign earned income exclusion",
        "irs.rp-24-40.2024 § 2.39, p. 18; congress.usc26.2026 § 911",
        &["us.f2555.sch1_l8d"],
    )?;
    for (line, label, dep) in [
        ("8b", "Gambling winnings", "us.gambling.winnings"),
        (
            "8g",
            "Alaska dividends",
            "us.alaska_permanent_fund_dividends",
        ),
        ("8h", "Jury duty pay", "us.jury_duty_pay"),
        ("8i", "Prizes and awards", "us.prizes_and_awards"),
        ("8j", "Hobby income", "us.hobby_income"),
        (
            "8k",
            "Stock option income",
            "us.stock_options_ordinary_income",
        ),
        (
            "8l",
            "Personal property rental income",
            "us.personal_property_rental_income",
        ),
        (
            "8r",
            "Taxable scholarships",
            "us.taxable_scholarships_not_on_w2",
        ),
        (
            "8t",
            "Nonqualified deferred compensation",
            "us.nonqualified_deferred_compensation",
        ),
        ("8u", "Incarcerated wages", "us.incarcerated_wages"),
        (
            "8v",
            "Digital asset ordinary income",
            "us.digital_assets.ordinary_income",
        ),
        (
            "18",
            "Early savings withdrawal penalty",
            "us.documents.early_savings_penalty",
        ),
        (
            "24a",
            "Jury duty pay given to employer",
            "us.jury_duty_pay_given_to_employer",
        ),
        (
            "24b",
            "Personal property rental expenses",
            "us.personal_property_rental_expenses",
        ),
    ] {
        sum(g, &format!("us.sch1.l{line}"), label, C, &[dep])?;
    }
    sum(
        g,
        "us.sch1.l8z",
        "Other income",
        C,
        &[
            "us.sch1.other_income",
            "us.documents.rtaa",
            "us.f8889.excess_employer_income",
            "us.hsa.taxpayer.returned_excess_earnings",
            "us.hsa.spouse.returned_excess_earnings",
            "us.f8814.total_l12",
        ],
    )?;
    money(
        g,
        "us.sch1.l8s",
        "Excluded Medicaid waiver payments",
        "Negative excludable payments included in wages",
        C,
        &["us.medicaid_waiver_exclusion"],
        |c| -c.get_money("us.medicaid_waiver_exclusion"),
    )?;
    money(
        g,
        "us.sch1.l7",
        "Unemployment compensation",
        "1099-G box 1 total less same-year repayment, minimum zero",
        C,
        &["us.1099-g.*.box1", "us.unemployment_repaid_2025"],
        |c| {
            (c.sum_money("us.1099-g.*.box1") - c.get_money("us.unemployment_repaid_2025"))
                .non_negative()
        },
    )?;
    let income: Vec<_> = "abcdefghijklmnopqrstuvz"
        .chars()
        .map(|a| format!("us.sch1.l8{a}"))
        .collect();
    sum(
        g,
        "us.sch1.l9",
        "Total other income",
        C,
        &income.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    sum(
        g,
        "us.sch1.l10",
        "Total additional income",
        C,
        &[
            "us.sch1.l1",
            "us.sch1.l2a",
            "us.sch1.l3",
            "us.sch1.l4",
            "us.sch1.l5",
            "us.sch1.l6",
            "us.sch1.l7",
            "us.sch1.l9",
        ],
    )?;
    money(
        g,
        "us.sch1.l11",
        "Educator expenses",
        "Each eligible educator's expenses capped at Params.core.educator_limit; spouse only MFJ",
        "i1040 (2025) pp.93-94, line 11",
        &[
            "us.filing_status",
            "us.taxpayer.is_eligible_educator",
            "us.taxpayer.educator_expenses",
            "us.taxpayer.educator.reductions",
            "us.spouse.is_eligible_educator",
            "us.spouse.educator_expenses",
            "us.spouse.educator.reductions",
        ],
        |c| {
            let cap = Params::load().core.educator_limit;
            let own_net = if c.get_bool("us.taxpayer.is_eligible_educator") {
                let own_red = c.get_money("us.taxpayer.educator.reductions");
                (c.get_money("us.taxpayer.educator_expenses") - own_red)
                    .non_negative()
                    .min(cap)
            } else {
                Money::ZERO
            };
            let spouse_net =
                if status(c) == FilingStatus::Mfj && c.get_bool("us.spouse.is_eligible_educator") {
                    let spouse_red = c.get_money("us.spouse.educator.reductions");
                    (c.get_money("us.spouse.educator_expenses") - spouse_red)
                        .non_negative()
                        .min(cap)
                } else {
                    Money::ZERO
                };
            own_net + spouse_net
        },
    )?;
    // us.sch1.l17 registered by f7206 module
    for letter in "cdefghikz".chars() {
        boundary(
            g,
            &format!("us.sch1.l24{letter}"),
            "Other adjustment requiring supporting rules",
            C,
            &[&format!("us.sch1.adjustment24{letter}")],
        )?;
    }
    money(
        g,
        "us.sch1.l24j",
        "Foreign housing deduction",
        "Form 2555 line 50 plus guarded legacy adjustment input",
        "irs.rp-24-40.2024 § 2.39, p. 18; congress.usc26.2026 § 911",
        &["us.f2555.l50", "us.sch1.adjustment24j"],
        |c| {
            if !c.get("us.sch1.adjustment24j").is_absent() {
                unsupported(c, "us.sch1.adjustment24j", C);
            }
            c.get_money("us.f2555.l50") + c.get_money("us.sch1.adjustment24j")
        },
    )?;
    let adjustments: Vec<_> = "abcdefghijkz"
        .chars()
        .map(|a| format!("us.sch1.l24{a}"))
        .collect();
    sum(
        g,
        "us.sch1.l25",
        "Total other adjustments",
        C,
        &adjustments.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    let before_ira: Vec<_> = (11..=18)
        .map(|n| format!("us.sch1.l{n}"))
        .chain(
            ["us.sch1.l19a", "us.sch1.l23", "us.sch1.l25"]
                .into_iter()
                .map(str::to_owned),
        )
        .collect();
    sum(
        g,
        "us.sch1.ws.ira.adjustments",
        "Adjustments before IRA and student interest",
        "i1040 (2025) p.97, IRA Worksheet line 4",
        &before_ira.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    sum(
        g,
        "us.sch1.l20",
        "IRA deduction",
        "i1040 (2025) pp.97-98, IRA Deduction Worksheet; Pub 590-B (2025) pp.16-17",
        &["us.ira.taxpayer.deduction", "us.ira.spouse.deduction"],
    )?;
    money(
        g,
        "us.sch1.l21",
        "Student loan interest deduction",
        "Qualified interest capped, less rounded phaseout product; ineligible MFS/dependents; MAGI excludes this deduction",
        "i1040 (2025) pp.98-99, Student Loan Interest Deduction Worksheet",
        &[
            "us.filing_status",
            "us.1098-e.*.box1",
            "us.f1040.l9",
            "us.sch1.ws.ira.adjustments",
            "us.sch1.l20",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            let p = &Params::load().student_loan_interest;
            let fs = status(c);
            let Some(start) = p.phaseout_start.get(fs) else {
                return Money::ZERO;
            };
            if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (fs == FilingStatus::Mfj && c.get_bool("us.spouse.can_be_claimed_as_dependent"))
            {
                return Money::ZERO;
            }
            let interest = c.sum_money("us.1098-e.*.box1").min(p.max_deduction);
            let magi = c.get_money("us.f1040.l9")
                - c.get_money("us.sch1.ws.ira.adjustments")
                - c.get_money("us.sch1.l20");
            let fraction = (magi - *start)
                .non_negative()
                .ratio(*p.phaseout_range.get(fs).expect("eligible status"))
                .expect("phaseout range")
                .round_places(3)
                .clamp_unit();
            interest - interest.mul_rate(fraction).round_dollars()
        },
    )?;
    let mut total = before_ira;
    total.extend(["us.sch1.l20".into(), "us.sch1.l21".into()]);
    sum(
        g,
        "us.sch1.l26",
        "Adjustments to income",
        C,
        &total.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}
