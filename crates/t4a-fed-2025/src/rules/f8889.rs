use super::*;

const C: &str = "irs.blank.f8889.2025 p.1; irs.i8889.2025 pp.4-9; irs.i5329.2025 p.8 line 43";
const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

fn h(owner: &str, field: &str) -> String {
    format!("us.hsa.{owner}.{field}")
}
fn f(owner: &str, field: &str) -> String {
    format!("us.f8889.{owner}.{field}")
}
fn married(c: &EvalContext) -> bool {
    matches!(c.get_str("us.filing_status"), Some("mfj" | "mfs"))
}
fn coverage<'a>(c: &'a EvalContext, owner: &str, month: &str) -> &'a str {
    c.get_str(&h(owner, &format!("months.{month}.coverage")))
        .unwrap_or("none")
}
fn effective_family(c: &EvalContext, owner: &str, month: &str) -> bool {
    let other = if owner == "taxpayer" {
        "spouse"
    } else {
        "taxpayer"
    };
    coverage(c, owner, month) == "family" || (married(c) && coverage(c, other, month) == "family")
}
fn catch_up(c: &EvalContext, owner: &str) -> Money {
    if c.get_date(&format!("us.{owner}.dob"))
        .is_some_and(|d| d.age_on(2025, 12, 31) >= Params::load().hsa.catch_up_age)
    {
        Params::load().hsa.catch_up
    } else {
        Money::ZERO
    }
}
fn monthly(c: &EvalContext, owner: &str, month: &str) -> Money {
    if coverage(c, owner, month) == "none" {
        return Money::ZERO;
    }
    let p = Params::load();
    let family = effective_family(c, owner, month);
    (if family {
        p.hsa.family
    } else {
        p.hsa.self_only
    }) + if !family || !married(c) {
        catch_up(c, owner)
    } else {
        Money::ZERO
    }
}
fn dependencies(owner: &str) -> Vec<String> {
    let mut deps = vec![
        "us.filing_status".into(),
        format!("us.{owner}.dob"),
        h(owner, "use_last_month_rule"),
    ];
    for who in ["taxpayer", "spouse"] {
        for month in MONTHS {
            deps.push(h(who, &format!("months.{month}.coverage")));
        }
    }
    deps
}
fn refs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}
fn raw_money(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    deps: &[&str],
    rule: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, C, deps, move |c| {
        Value::Money(rule(c))
    })
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for owner in ["taxpayer", "spouse"] {
        let deps = dependencies(owner);
        for month in MONTHS {
            raw_money(
                g,
                &f(owner, &format!("ws.limit.{month}")),
                "Monthly HSA annualized limit",
                "Eligible first day: self-only/family annual limit plus permitted catch-up; otherwise zero",
                &refs(&deps),
                move |c| monthly(c, owner, month),
            )?;
        }
        let rows: Vec<String> = MONTHS
            .iter()
            .map(|m| f(owner, &format!("ws.limit.{m}")))
            .collect();
        let row_copy = rows.clone();
        raw_money(
            g,
            &f(owner, "ws.limit.total"),
            "Annualized monthly total",
            "Sum twelve monthly entries",
            &refs(&rows),
            move |c| row_copy.iter().map(|id| c.get_money(id)).sum(),
        )?;
        let total = f(owner, "ws.limit.total");
        raw_money(
            g,
            &f(owner, "ws.limit.limitation"),
            "Actual monthly HSA limitation",
            "Monthly total / 12; retain cents for future testing obligation",
            &[&total.clone()],
            move |c| c.get_money(&total).mul_rate(Rate::new(1, 12)),
        )?;
        let mut ds = deps.clone();
        ds.push(f(owner, "ws.limit.limitation"));
        money(
            g,
            &f(owner, "l3"),
            "HSA contribution limit",
            "Greater of monthly worksheet and December annual limit when last-month rule is elected",
            C,
            &refs(&ds),
            move |c| {
                let actual = c.get_money(&f(owner, "ws.limit.limitation"));
                if c.get_bool(&h(owner, "use_last_month_rule")) {
                    actual.max(monthly(c, owner, "december"))
                } else {
                    actual
                }
            },
        )?;
        node(
            g,
            &f(owner, "l1"),
            "HDHP coverage",
            "Family if either eligible spouse has family coverage during the year; otherwise self-only",
            C,
            &refs(&deps),
            move |c| {
                Value::Enum(
                    if MONTHS.iter().any(|m| effective_family(c, owner, m)) {
                        "family"
                    } else {
                        "self_only"
                    }
                    .into(),
                )
            },
        )?;
        // Validation is separate from arithmetic so an incomplete eligibility ledger blocks filing.
        let mut validation = deps.clone();
        for field in [
            "contributions",
            "employer_contributions",
            "distributions",
            "is_active",
            "has_unsupported_situation",
            "is_eligibility_confirmed",
        ] {
            validation.push(h(owner, field));
        }
        node(
            g,
            &f(owner, "validated"),
            "HSA eligibility and scope",
            "Require complete first-day monthly eligibility ledger for contributions",
            C,
            &refs(&validation),
            move |c| {
                let active = c.get_bool(&h(owner, "is_active"))
                    || c.get_money(&h(owner, "contributions")) > Money::ZERO
                    || c.get_money(&h(owner, "employer_contributions")) > Money::ZERO
                    || c.get_money(&h(owner, "distributions")) > Money::ZERO;
                if active
                    && (c.get_money(&h(owner, "contributions"))
                        + c.get_money(&h(owner, "employer_contributions"))
                        > Money::ZERO)
                {
                    if !c.get_bool(&h(owner, "is_eligibility_confirmed")) {
                        unsupported(
                            c,
                            &h(owner, "is_eligibility_confirmed"),
                            "irs.i8889.2025 pp.2-4: qualifying HDHP, other coverage, Medicare, dependency",
                        );
                    }
                    for month in MONTHS {
                        let id = h(owner, &format!("months.{month}.coverage"));
                        if !matches!(c.get_str(&id), Some("none" | "self_only" | "family")) {
                            c.emit_error("Enter first-day eligible coverage (none includes Medicare/disqualifying coverage)",vec![id],Some(C.into()));
                        }
                    }
                    if c.get_date(&format!("us.{owner}.dob")).is_none() {
                        c.emit_error(
                            "HSA contribution limit requires owner's birth date",
                            vec![format!("us.{owner}.dob")],
                            Some(C.into()),
                        );
                    }
                }
                if c.get_bool(&h(owner, "has_unsupported_situation")) {
                    unsupported(
                        c,
                        &h(owner, "has_unsupported_situation"),
                        "irs.i8889.2025 pp.3-4,7-9: inherited nonspouse/decedent, MSA, prohibited transaction, mistaken repayment",
                    );
                }
                Value::Bool(active)
            },
        )?;
        for (line, input) in [("l2", "contributions"), ("l14a", "distributions")] {
            let id = h(owner, input);
            sum(g, &f(owner, line), "HSA ledger amount", C, &[&id])?;
        }
        for (line, input) in [
            ("l4", "archer_msa_contributions"),
            ("l10", "qualified_funding_distribution"),
            ("l19", "funding_testing_recapture"),
        ] {
            let id = h(owner, input);
            boundary(
                g,
                &f(owner, line),
                "Unsupported HSA special contribution",
                C,
                &[&id],
            )?;
        }
        difference(
            g,
            &f(owner, "l5"),
            "Limit after MSA",
            C,
            &f(owner, "l3"),
            &f(owner, "l4"),
        )?;
        let mut ds = deps.clone();
        ds.extend([
            f(owner, "l5"),
            h(owner, "family_allocation"),
            h(owner, "is_family_allocation_confirmed"),
        ]);
        money(
            g,
            &f(owner, "l6"),
            "Allocated HSA base limit",
            "Line 5 less spouse's agreed family share; mixed coverage uses line 6 steps 1-4",
            C,
            &refs(&ds),
            move |c| {
                let other = if owner == "taxpayer" {
                    "spouse"
                } else {
                    "taxpayer"
                };
                let own_limit = c.get_money(&f(owner, "l5"));
                let shared = married(c)
                    && MONTHS.iter().any(|m| {
                        coverage(c, owner, m) != "none"
                            && coverage(c, other, m) != "none"
                            && effective_family(c, owner, m)
                    });
                if !shared {
                    return own_limit;
                }
                let december = c.get_bool(&h(owner, "use_last_month_rule"))
                    && effective_family(c, owner, "december")
                    && coverage(c, owner, "december") != "none";
                let family_limit = if december {
                    Params::load().hsa.family
                } else {
                    Params::load().hsa.family.mul_rate(Rate::new(
                        MONTHS
                            .iter()
                            .filter(|m| {
                                coverage(c, owner, m) != "none" && effective_family(c, owner, m)
                            })
                            .count() as i128,
                        12,
                    ))
                };
                let mut asymmetric = false;
                for m in MONTHS {
                    if effective_family(c, owner, m)
                        && (coverage(c, owner, m) == "none") != (coverage(c, other, m) == "none")
                    {
                        asymmetric = true;
                    }
                }
                if asymmetric {
                    unsupported(
                        c,
                        &h(owner, "family_allocation"),
                        "irs.i8889.2025 p.7 line 6: asymmetric spousal monthly eligibility requires allocation review",
                    );
                }
                let allocation_id = h(owner, "family_allocation");
                let allocation = if c.get(&allocation_id).is_absent() {
                    family_limit.mul_rate(Rate::new(1, 2))
                } else {
                    if !c.get_bool(&h(owner, "is_family_allocation_confirmed")) {
                        unsupported(
                            c,
                            &allocation_id,
                            "irs.i8889.2025 p.7: both spouses must agree on allocation",
                        );
                    }
                    c.get_money(&allocation_id)
                };
                if allocation < Money::ZERO || allocation > family_limit {
                    c.emit_error(
                        "Family allocation must be between zero and the shared family pool",
                        vec![allocation_id],
                        Some(C.into()),
                    );
                }
                (own_limit - family_limit).non_negative() + allocation
            },
        )?;
        money(
            g,
            &f(owner, "l7"),
            "Married family catch-up contribution",
            "Age 55+: $1,000 times eligible family months / 12; last-month rule may treat December coverage as annual",
            C,
            &refs(&deps),
            move |c| {
                if !married(c) {
                    return Money::ZERO;
                }
                let months = if c.get_bool(&h(owner, "use_last_month_rule"))
                    && coverage(c, owner, "december") != "none"
                    && effective_family(c, owner, "december")
                {
                    12
                } else {
                    MONTHS
                        .iter()
                        .filter(|m| {
                            coverage(c, owner, m) != "none" && effective_family(c, owner, m)
                        })
                        .count() as i128
                };
                catch_up(c, owner).mul_rate(Rate::new(months, 12))
            },
        )?;
        sum(
            g,
            &f(owner, "l8"),
            "Total contribution limit",
            C,
            &[&f(owner, "l6"), &f(owner, "l7")],
        )?;
        let employer = h(owner, "employer_contributions");
        let prior = h(owner, "employer_for_prior_year");
        let next = h(owner, "employer_next_year_for_current");
        money(
            g,
            &f(owner, "l9"),
            "Employer contribution worksheet",
            "2025 code W minus prior-year designation plus 2026 designated 2025",
            C,
            &[&employer.clone(), &prior.clone(), &next.clone()],
            move |c| {
                (c.get_money(&employer) - c.get_money(&prior) + c.get_money(&next)).non_negative()
            },
        )?;
        for (out, input) in [
            ("ws.employer.l1", h(owner, "employer_contributions")),
            ("ws.employer.l2", h(owner, "employer_for_prior_year")),
            ("ws.employer.l4", h(owner, "employer_next_year_for_current")),
            ("ws.employer.l5", f(owner, "l9")),
            ("ws.additional.l2", f(owner, "l7")),
        ] {
            sum(
                g,
                &f(owner, out),
                "HSA supporting worksheet amount",
                C,
                &[&input],
            )?;
        }
        difference(
            g,
            &f(owner, "ws.employer.l3"),
            "Employer worksheet prior-year adjustment",
            C,
            &f(owner, "ws.employer.l1"),
            &f(owner, "ws.employer.l2"),
        )?;
        raw_money(
            g,
            &f(owner, "ws.additional.l1"),
            "Catch-up annualized monthly amount",
            "$1,000 times eligible married family months before division by 12",
            &refs(&deps),
            move |c| {
                if !married(c) {
                    return Money::ZERO;
                }
                let months = if c.get_bool(&h(owner, "use_last_month_rule"))
                    && coverage(c, owner, "december") != "none"
                    && effective_family(c, owner, "december")
                {
                    12
                } else {
                    MONTHS
                        .iter()
                        .filter(|m| {
                            coverage(c, owner, m) != "none" && effective_family(c, owner, m)
                        })
                        .count() as i128
                };
                catch_up(c, owner).mul_rate(Rate::new(months, 1))
            },
        )?;
        sum(
            g,
            &f(owner, "l11"),
            "Employer and funding reductions",
            C,
            &[&f(owner, "l9"), &f(owner, "l10")],
        )?;
        difference(
            g,
            &f(owner, "l12"),
            "Deduction limit",
            C,
            &f(owner, "l8"),
            &f(owner, "l11"),
        )?;
        let returned = h(owner, "returned_personal_excess");
        money(
            g,
            &f(owner, "l13"),
            "HSA deduction",
            "Current personal deduction plus prior excess absorbed under Form 5329 line 43",
            C,
            &[
                &f(owner, "l2"),
                &f(owner, "l12"),
                &returned.clone(),
                &format!("us.f5329.{owner}.l42"),
                &format!("us.f5329.{owner}.l43"),
                &format!("us.f5329.{owner}.l44"),
            ],
            move |c| {
                (c.get_money(&f(owner, "l2")) - c.get_money(&returned))
                    .non_negative()
                    .min(c.get_money(&f(owner, "l12")))
                    + c.get_money(&format!("us.f5329.{owner}.l43")).min(
                        (c.get_money(&format!("us.f5329.{owner}.l42"))
                            - c.get_money(&format!("us.f5329.{owner}.l44")))
                        .non_negative(),
                    )
            },
        )?;
        let returned = h(owner, "returned_personal_excess");
        let returned_employer = h(owner, "returned_employer_excess");
        money(
            g,
            &f(owner, "excess_contributions"),
            "Current-year excess HSA contributions",
            "Undeductible personal contributions plus excess employer contributions less timely returned excess",
            C,
            &[
                &f(owner, "l2"),
                &f(owner, "l13"),
                &f(owner, "l9"),
                &f(owner, "l8"),
                &f(owner, "l10"),
                &returned.clone(),
                &returned_employer.clone(),
            ],
            move |c| {
                (c.get_money(&f(owner, "l2"))
                    - c.get_money(&f(owner, "l13"))
                    - c.get_money(&returned))
                .non_negative()
                    + (c.get_money(&f(owner, "l9")) + c.get_money(&f(owner, "l10"))
                        - c.get_money(&f(owner, "l8"))
                        - c.get_money(&returned_employer))
                    .non_negative()
            },
        )?;
        let wages = h(owner, "excess_employer_in_wages");
        money(
            g,
            &f(owner, "excess_employer_income"),
            "Excess employer HSA other income",
            "Employer excess above total limit, except amount already included in W-2 wages",
            C,
            &[
                &f(owner, "l9"),
                &f(owner, "l8"),
                &f(owner, "l10"),
                &wages.clone(),
            ],
            move |c| {
                (c.get_money(&f(owner, "l9")) + c.get_money(&f(owner, "l10"))
                    - c.get_money(&f(owner, "l8"))
                    - c.get_money(&wages))
                .non_negative()
            },
        )?;
        let roll = h(owner, "rollovers");
        let ret = h(owner, "returned_excess_distributions");
        let confirmed = h(owner, "is_distribution_exclusion_confirmed");
        money(
            g,
            &f(owner, "l14b"),
            "Rollovers and timely returned excess including earnings",
            "Substantiated rollover plus timely excess return already in distributions",
            C,
            &[
                &roll.clone(),
                &ret.clone(),
                &confirmed.clone(),
                &f(owner, "l14a"),
            ],
            move |c| {
                let n = c.get_money(&roll) + c.get_money(&ret);
                if n > Money::ZERO && !c.get_bool(&confirmed) {
                    unsupported(
                        c,
                        &confirmed,
                        "irs.i8889.2025 pp.3,8: rollover 60 days/one year; timely excess plus earnings",
                    );
                }
                if n > c.get_money(&f(owner, "l14a")) {
                    c.emit_error(
                        "Excluded HSA distributions exceed total distributions",
                        vec![f(owner, "l14b")],
                        Some(C.into()),
                    );
                }
                n
            },
        )?;
        difference(
            g,
            &f(owner, "l14c"),
            "Net distributions",
            C,
            &f(owner, "l14a"),
            &f(owner, "l14b"),
        )?;
        let expenses = h(owner, "qualified_expenses");
        let confirmed = h(owner, "is_expense_qualification_confirmed");
        money(
            g,
            &f(owner, "l15"),
            "Qualified medical expenses",
            "Substantiated unreimbursed expenses incurred after HSA establishment; no Schedule A duplication",
            C,
            &[&expenses.clone(), &confirmed.clone(), &f(owner, "l14c")],
            move |c| {
                let n = c.get_money(&expenses);
                if n > Money::ZERO && !c.get_bool(&confirmed) {
                    unsupported(
                        c,
                        &confirmed,
                        "irs.i8889.2025 pp.2-3,8-9: HSA qualified expense substantiation",
                    );
                }
                if n > c.get_money(&f(owner, "l14c")) {
                    c.emit_error(
                        "Qualified medical distributions exceed net distributions",
                        vec![expenses.clone()],
                        Some(C.into()),
                    );
                }
                n
            },
        )?;
        difference(
            g,
            &f(owner, "l16"),
            "Taxable HSA distributions",
            C,
            &f(owner, "l14c"),
            &f(owner, "l15"),
        )?;
        let exception = h(owner, "exception_distributions");
        let confirmed = h(owner, "is_exception_confirmed");
        node(
            g,
            &f(owner, "l17a"),
            "Additional tax exception",
            "Check if taxable distributions made after age 65, disability or death",
            C,
            &[&exception.clone()],
            move |c| Value::Bool(c.get_money(&h(owner, "exception_distributions")) > Money::ZERO),
        )?;
        money(
            g,
            &f(owner, "l17b"),
            "HSA additional distribution tax",
            "20% of taxable distributions without a confirmed age/disability exception",
            C,
            &[&f(owner, "l16"), &exception.clone(), &confirmed.clone()],
            move |c| {
                let n = c.get_money(&exception);
                if n > Money::ZERO && !c.get_bool(&confirmed) {
                    unsupported(
                        c,
                        &confirmed,
                        "irs.i8889.2025 p.9: distribution must follow age 65, disability or death",
                    );
                }
                if n > c.get_money(&f(owner, "l16")) {
                    c.emit_error(
                        "HSA exception amount exceeds taxable distributions",
                        vec![exception.clone()],
                        Some(C.into()),
                    );
                }
                (c.get_money(&f(owner, "l16")) - n)
                    .non_negative()
                    .mul_rate(Params::load().hsa.distribution_additional_rate)
            },
        )?;
        let failed = h(owner, "prior_testing_failed");
        let actual = h(owner, "prior_testing_contributions");
        let limit = h(owner, "prior_testing_monthly_limit");
        let exempt = h(owner, "is_testing_failure_death_or_disability");
        money(
            g,
            &f(owner, "l18"),
            "Last-month testing recapture",
            "Prior contribution less prior actual monthly limitation on testing failure; death/disability excluded",
            C,
            &[
                &failed.clone(),
                &actual.clone(),
                &limit.clone(),
                &exempt.clone(),
            ],
            move |c| {
                if !c.get_bool(&failed) || c.get_bool(&exempt) {
                    return Money::ZERO;
                }
                if c.get(&actual).is_absent() || c.get(&limit).is_absent() {
                    unsupported(
                        c,
                        &failed,
                        "irs.i8889.2025 p.9 line 18: prior eligibility and contribution records required",
                    );
                }
                (c.get_money(&actual) - c.get_money(&limit)).non_negative()
            },
        )?;
        sum(
            g,
            &f(owner, "l20"),
            "Testing recapture income",
            C,
            &[&f(owner, "l18"), &f(owner, "l19")],
        )?;
        money(
            g,
            &f(owner, "l21"),
            "Testing failure additional tax",
            "10% of line 20",
            C,
            &[&f(owner, "l20")],
            move |c| {
                c.get_money(&f(owner, "l20"))
                    .mul_rate(Params::load().hsa.testing_additional_rate)
            },
        )?;
        let mut ds = deps.clone();
        ds.extend([
            f(owner, "ws.limit.limitation"),
            f(owner, "l2"),
            f(owner, "l9"),
            f(owner, "l8"),
        ]);
        raw_money(
            g,
            &f(owner, "future_testing_obligation"),
            "2026 last-month testing exposure",
            "2025 contributions above actual monthly limitation, capped at permitted limit; retain through December 31, 2026",
            &refs(&ds),
            move |c| {
                if c.get_bool(&h(owner, "use_last_month_rule")) {
                    c.emit_info("Retain HSA eligibility through December 31, 2026 under the last-month rule; later failure may require income and 10% additional tax",vec![f(owner,"future_testing_obligation")],Some("irs.p969.2025 pp.5-6".into()));
                    let other = if owner == "taxpayer" {
                        "spouse"
                    } else {
                        "taxpayer"
                    };
                    let family_months = MONTHS
                        .iter()
                        .filter(|m| {
                            coverage(c, owner, m) != "none" && effective_family(c, owner, m)
                        })
                        .count() as i128;
                    if married(c)
                        && family_months > 0
                        && family_months < 12
                        && MONTHS.iter().any(|m| {
                            coverage(c, other, m) != "none" && effective_family(c, owner, m)
                        })
                    {
                        unsupported(
                            c,
                            &h(owner, "use_last_month_rule"),
                            "irs.i8889.2025 pp.7,9: partial-year spousal allocation testing exposure requires prior monthly allocation records",
                        );
                    }
                    let actual_catch_up = if married(c) {
                        catch_up(c, owner).mul_rate(Rate::new(family_months, 12))
                    } else {
                        Money::ZERO
                    };
                    ((c.get_money(&f(owner, "l2")) + c.get_money(&f(owner, "l9")))
                        .min(c.get_money(&f(owner, "l8")))
                        - c.get_money(&f(owner, "ws.limit.limitation"))
                        - actual_catch_up)
                        .non_negative()
                } else {
                    Money::ZERO
                }
            },
        )?;
    }
    for line in ["l13", "l16", "l17b", "l20", "l21", "excess_employer_income"] {
        sum(
            g,
            &format!("us.f8889.{line}"),
            "Combined HSA return amount",
            C,
            &[&f("taxpayer", line), &f("spouse", line)],
        )?;
    }
    let mut allocation_deps = dependencies("taxpayer");
    allocation_deps.extend(dependencies("spouse"));
    allocation_deps.extend([
        f("taxpayer", "l5"),
        f("spouse", "l5"),
        f("taxpayer", "l6"),
        f("spouse", "l6"),
    ]);
    node(
        g,
        "us.f8889.family_allocation_validated",
        "Combined spousal family allocation",
        "Two agreed family shares must sum to one common family pool",
        C,
        &refs(&allocation_deps),
        |c| {
            if married(c) {
                let shared_months = MONTHS
                    .iter()
                    .filter(|m| {
                        coverage(c, "taxpayer", m) != "none"
                            && coverage(c, "spouse", m) != "none"
                            && effective_family(c, "taxpayer", m)
                    })
                    .count() as i128;
                if shared_months > 0 {
                    let last_month = c.get_bool(&h("taxpayer", "use_last_month_rule"))
                        && c.get_bool(&h("spouse", "use_last_month_rule"))
                        && coverage(c, "taxpayer", "december") != "none"
                        && coverage(c, "spouse", "december") != "none"
                        && effective_family(c, "taxpayer", "december");
                    let pool = Params::load()
                        .hsa
                        .family
                        .mul_rate(Rate::new(if last_month { 12 } else { shared_months }, 12));
                    let expected =
                        c.get_money(&f("taxpayer", "l5")) + c.get_money(&f("spouse", "l5")) - pool;
                    let actual =
                        c.get_money(&f("taxpayer", "l6")) + c.get_money(&f("spouse", "l6"));
                    if (expected - actual).abs() > Money::from_dollars(1) {
                        c.emit_error("Spouses' agreed family allocations must add to the shared family contribution pool",vec![h("taxpayer","family_allocation"),h("spouse","family_allocation")],Some(C.into()));
                    }
                }
            }
            Value::Bool(true)
        },
    )?;
    Ok(())
}
