//! Form 8863: Education Credits (American Opportunity and Lifetime Learning) — TY2026
//!
//! Citations: `congress.pl119-21.2025 § 70606`, `congress.usc26.2026 § 25A`,
//! `irs.dft.f8863.2026` pp.1-3, `irs.dft.i8863.2026` pp.1-10, `irs.p970.2025` pp.9-32.

use super::*;
use crate::Phase2Params;
use t4a_money::ExactRate;
use t4a_tax_kernel::family_education::{
    F8863AotcStudentParams, compute_f8863_allowable_aotc, compute_f8863_llc_allowable,
    compute_f8863_llc_capped_expenses, compute_f8863_llc_tentative, compute_f8863_magi_headroom,
    compute_f8863_nonrefundable_aotc, compute_f8863_nonrefundable_credit_limit,
    compute_f8863_period_aqee, compute_f8863_phaseout_ratio, compute_f8863_refundable_aotc,
    compute_f8863_student,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn student_aotc_params() -> F8863AotcStudentParams {
    let p = &Phase2Params::load().education_credits;
    F8863AotcStudentParams {
        max_expenses_cents: p.aotc_max_expenses.cents(),
        full_rate_expenses_cents: p.aotc_full_rate_expenses.cents(),
        second_tier_rate: to_exact(p.aotc_second_tier_rate),
    }
}

const C: &str = "congress.pl119-21.2025 § 70606; congress.usc26.2026 § 25A; irs.dft.f8863.2026 pp.1-3; irs.dft.i8863.2026 pp.1-10";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_inputs(g);

    for s in 0..5 {
        register_student(g, s)?;
    }

    register_eligibility(g)?;

    // Diagnostics for unsupported features
    node(
        g,
        "us.f8863.diagnostics",
        "Form 8863 diagnostics",
        "Checks for recapture, Form 8862, and foreign/PR exclusions",
        C,
        &[
            "us.f8863.has_recapture",
            "us.f8863.form_8862_required",
            "us.puerto_rico.excluded_income",
            "us.f2555.excluded_income",
            "us.f4563.l15",
            "us.f8863.l1",
            "us.f8863.l10",
        ],
        |c| {
            for id in ["us.f8863.has_recapture", "us.f8863.form_8862_required"] {
                if c.get_bool(id) {
                    unsupported(c, id, C);
                }
            }
            for id in ["us.puerto_rico.excluded_income", "us.f4563.l15"] {
                if !c.get_money(id).is_zero() {
                    unsupported(c, id, C);
                }
            }
            let has_ed_expenses = c.get_money("us.f8863.l1") > Money::ZERO
                || c.get_money("us.f8863.l10") > Money::ZERO;
            if has_ed_expenses && !c.get_money("us.f2555.excluded_income").is_zero() {
                unsupported(c, "us.f2555.excluded_income", C);
            }
            Value::Bool(true)
        },
    )?;

    // --- Part I — Refundable American Opportunity Credit ---

    // Line 1: Total of all amounts from all Parts III, line 30
    money(
        g,
        "us.f8863.l1",
        "Total tentative American opportunity credit",
        "Sum of line 30 for all eligible students",
        C,
        &[
            "us.f8863.0.l30",
            "us.f8863.1.l30",
            "us.f8863.2.l30",
            "us.f8863.3.l30",
            "us.f8863.4.l30",
        ],
        |c| {
            (0..5)
                .map(|s| c.get_money(&format!("us.f8863.{s}.l30")))
                .sum()
        },
    )?;

    // Line 2: $180,000 MFJ; $90,000 Single, HOH, QSS (0 / ineligible for MFS)
    money(
        g,
        "us.f8863.l2",
        "MAGI phaseout ceiling",
        "$180,000 for MFJ; $90,000 for single, HOH, QSS; 0 for MFS",
        C,
        &["us.filing_status"],
        |c| {
            Phase2Params::load()
                .education_credits
                .limits_for(status(c))
                .map_or(Money::ZERO, |(limit, _)| limit)
        },
    )?;

    // Line 3: Form 1040 line 11b
    copy(g, "us.f8863.l3", "us.f1040.l11b", C)?;

    // Line 4: Line 2 - line 3. If <= 0, credit is 0.
    money(
        g,
        "us.f8863.l4",
        "Remaining MAGI headroom",
        "max(0, line 2 - line 3)",
        C,
        &["us.f8863.l2", "us.f8863.l3"],
        |c| {
            Money::from_cents(compute_f8863_magi_headroom(
                c.get_money("us.f8863.l2").cents(),
                c.get_money("us.f8863.l3").cents(),
            ))
        },
    )?;

    // Line 5: Phaseout range ($20,000 MFJ; $10,000 Single, HOH, QSS)
    money(
        g,
        "us.f8863.l5",
        "Phaseout range",
        "$20,000 for MFJ; $10,000 for single, HOH, QSS",
        C,
        &["us.filing_status"],
        |c| {
            Phase2Params::load()
                .education_credits
                .limits_for(status(c))
                .map_or(Money::ZERO, |(_, range)| range)
        },
    )?;

    // Line 6: Phaseout decimal ratio (rounded to 3 places, half up)
    node(
        g,
        "us.f8863.l6",
        "Phaseout ratio",
        "line 4 / line 5 rounded to 3 decimal places (1.000 if line 4 >= line 5)",
        C,
        &["us.f8863.l4", "us.f8863.l5"],
        |c| {
            let er = compute_f8863_phaseout_ratio(
                c.get_money("us.f8863.l4").cents(),
                c.get_money("us.f8863.l5").cents(),
            );
            Value::Rate(Rate::new(er.num, er.den))
        },
    )?;

    // Line 7: Multiply line 1 by line 6
    money(
        g,
        "us.f8863.l7",
        "Allowable American opportunity credit",
        "line 1 * line 6",
        C,
        &["us.f8863.l1", "us.f8863.l6"],
        |c| {
            let l1 = c.get_money("us.f8863.l1");
            let l6 = c.get("us.f8863.l6").as_rate().unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f8863_allowable_aotc(l1.cents(), to_exact(l6)))
        },
    )?;

    // Checkbox next to line 7 / Under-24 test
    node(
        g,
        "us.f8863.under_24_restricted",
        "Under-24 refundable AOTC restriction",
        "Checked if taxpayer meets under-24 conditions prohibiting refundable AOTC",
        C,
        &[
            "us.filing_status",
            "us.f8863.l7",
            "us.taxpayer.dob",
            "us.taxpayer.parent_alive",
            "us.taxpayer.earned_income_under_half_support",
            "us.taxpayer.is_full_time_student",
        ],
        |c| Value::Bool(is_under_24_restricted(c)),
    )?;

    // Line 8: Refundable American opportunity credit (feeds Form 1040 line 29)
    money(
        g,
        "us.f8863.l8",
        "Refundable American opportunity credit",
        "line 7 * 40% (0 if under-24 restricted or ineligible)",
        C,
        &[
            "us.f8863.l7",
            "us.f8863.under_24_restricted",
            "us.f8863.eligibility_confirmed",
        ],
        |c| {
            let p = &Phase2Params::load().education_credits;
            Money::from_cents(compute_f8863_refundable_aotc(
                c.get_money("us.f8863.l7").cents(),
                c.get_bool("us.f8863.eligibility_confirmed"),
                c.get_bool("us.f8863.under_24_restricted"),
                to_exact(p.aotc_refundable_rate),
            ))
        },
    )?;

    // --- Part II — Nonrefundable Education Credits ---

    // Line 9: Subtract line 8 from line 7
    money(
        g,
        "us.f8863.l9",
        "Nonrefundable American opportunity credit",
        "line 7 - line 8",
        C,
        &["us.f8863.l7", "us.f8863.l8"],
        |c| {
            Money::from_cents(compute_f8863_nonrefundable_aotc(
                c.get_money("us.f8863.l7").cents(),
                c.get_money("us.f8863.l8").cents(),
            ))
        },
    )?;

    // Line 10: Total of all amounts from all Parts III, line 31
    money(
        g,
        "us.f8863.l10",
        "Total lifetime learning credit expenses",
        "Sum of line 31 for all students",
        C,
        &[
            "us.f8863.0.l31",
            "us.f8863.1.l31",
            "us.f8863.2.l31",
            "us.f8863.3.l31",
            "us.f8863.4.l31",
        ],
        |c| {
            (0..5)
                .map(|s| c.get_money(&format!("us.f8863.{s}.l31")))
                .sum()
        },
    )?;

    // Line 11: Smaller of line 10 or $10,000
    money(
        g,
        "us.f8863.l11",
        "Capped lifetime learning expenses",
        "min(line 10, $10,000)",
        C,
        &["us.f8863.l10"],
        |c| {
            let p = &Phase2Params::load().education_credits;
            Money::from_cents(compute_f8863_llc_capped_expenses(
                c.get_money("us.f8863.l10").cents(),
                p.llc_max_expenses.cents(),
            ))
        },
    )?;

    // Line 12: Line 11 * 20%
    money(
        g,
        "us.f8863.l12",
        "Tentative lifetime learning credit",
        "line 11 * 20%",
        C,
        &["us.f8863.l11"],
        |c| {
            let p = &Phase2Params::load().education_credits;
            Money::from_cents(compute_f8863_llc_tentative(
                c.get_money("us.f8863.l11").cents(),
                to_exact(p.llc_rate),
            ))
        },
    )?;

    // Lines 13-17: MAGI phaseout for LLC (mirrors lines 2-6)
    copy(g, "us.f8863.l13", "us.f8863.l2", C)?;
    copy(g, "us.f8863.l14", "us.f8863.l3", C)?;
    money(
        g,
        "us.f8863.l15",
        "LLC remaining MAGI headroom",
        "max(0, line 13 - line 14)",
        C,
        &["us.f8863.l13", "us.f8863.l14"],
        |c| {
            Money::from_cents(compute_f8863_magi_headroom(
                c.get_money("us.f8863.l13").cents(),
                c.get_money("us.f8863.l14").cents(),
            ))
        },
    )?;
    copy(g, "us.f8863.l16", "us.f8863.l5", C)?;
    node(
        g,
        "us.f8863.l17",
        "LLC phaseout ratio",
        "Same as line 6",
        C,
        &["us.f8863.l6"],
        |c| c.get("us.f8863.l6").clone(),
    )?;

    // Line 18: Line 12 * line 17
    money(
        g,
        "us.f8863.l18",
        "Allowable lifetime learning credit",
        "line 12 * line 17 (0 if line 10 is 0 or line 15 is 0)",
        C,
        &[
            "us.f8863.l10",
            "us.f8863.l12",
            "us.f8863.l15",
            "us.f8863.l17",
        ],
        |c| {
            let l17 = c.get("us.f8863.l17").as_rate().unwrap_or(Rate::ZERO);
            Money::from_cents(compute_f8863_llc_allowable(
                c.get_money("us.f8863.l10").cents(),
                c.get_money("us.f8863.l12").cents(),
                c.get_money("us.f8863.l15").cents(),
                to_exact(l17),
            ))
        },
    )?;

    // Line 19: Nonrefundable education credits (Credit Limit Worksheet -> Schedule 3 line 3)
    money(
        g,
        "us.f8863.l19",
        "Nonrefundable education credits",
        "Credit Limit Worksheet: min(line 18 + line 9, max(0, 1040 l18 - Sch 3 (l1 + l2 + l6d + l6l)))",
        C,
        &[
            "us.f8863.eligibility_confirmed",
            "us.f8863.l18",
            "us.f8863.l9",
            "us.f1040.l18",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l6d",
            "us.sch3.l6l",
        ],
        |c| {
            let prior_credits = c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            Money::from_cents(compute_f8863_nonrefundable_credit_limit(
                c.get_bool("us.f8863.eligibility_confirmed"),
                c.get_money("us.f8863.l18").cents(),
                c.get_money("us.f8863.l9").cents(),
                c.get_money("us.f1040.l18").cents(),
                prior_credits.cents(),
            ))
        },
    )?;

    Ok(())
}

fn register_inputs(g: &mut Graph) {
    let inputs = [
        (
            "us.edu.filer_not_claimed_confirmed",
            "Confirm filer cannot be claimed as a dependent",
        ),
        (
            "us.edu.residency_confirmed",
            "Confirm residency status meets education credit rules",
        ),
        (
            "us.edu.filer_tin_confirmed",
            "Confirm valid work-authorized SSN issued by return due date",
        ),
        (
            "us.taxpayer.ssn_valid_for_employment",
            "Taxpayer SSN is valid for employment",
        ),
        (
            "us.spouse.ssn_valid_for_employment",
            "Spouse SSN is valid for employment",
        ),
        (
            "us.f8863.has_recapture",
            "Education credit recapture applies",
        ),
        (
            "us.f8863.form_8862_required",
            "Form 8862 required after prior disallowance",
        ),
        (
            "us.puerto_rico.excluded_income",
            "Excluded Puerto Rico source income",
        ),
        ("us.f4563.l15", "American Samoa income exclusion"),
        (
            "us.taxpayer.parent_alive",
            "Either parent alive at end of 2026",
        ),
        (
            "us.taxpayer.earned_income_under_half_support",
            "Earned income was less than half of support",
        ),
        (
            "us.taxpayer.is_full_time_student",
            "Taxpayer was a full-time student in 2026",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }
    for s in 0..5 {
        let fields = [
            "is_dependent",
            "person_index",
            "qee_paid_2026",
            "tax_free_assistance_2026",
            "qee_paid_2025",
            "tax_free_assistance_2025",
            "aotc_prior_years",
            "half_time_degree",
            "completed_4_years_before_2026",
            "completed_4_years_before_2025",
            "felony_drug",
            "credit_choice",
            "eligible_person_confirmed",
            "tin_by_due_date_confirmed",
            "institution_eligible_confirmed",
            "form_1098t_requirement_confirmed",
            "aotc_ein_confirmed",
        ];
        for field in fields {
            g.register_input(format!("us.edu.student.{s}.{field}"), field);
        }
        for period in 0..3 {
            for suffix in [
                "qee_paid_2026",
                "tax_free_assistance_2026",
                "qee_paid_2025",
                "tax_free_assistance_2025",
            ] {
                g.register_input(
                    format!("us.edu.student.{s}.period.{period}.{suffix}"),
                    suffix,
                );
            }
        }
        for inst in 0..2 {
            for suffix in [
                "received_1098t_2026",
                "received_1098t_2025_box7",
                "received_1098t_2025",
                "received_1098t_2024_box7",
                "ein",
            ] {
                g.register_input(
                    format!("us.edu.student.{s}.institution.{inst}.{suffix}"),
                    suffix,
                );
            }
        }
    }
}

fn register_student(g: &mut Graph, s: usize) -> Result<(), GraphError> {
    let p = format!("us.f8863.{s}");
    let f = format!("us.edu.student.{s}");
    let fact = move |field: &str| format!("us.edu.student.{s}.{field}");

    let mut aqee_deps = vec![
        fact("qee_paid_2026"),
        fact("tax_free_assistance_2026"),
        fact("qee_paid_2025"),
        fact("tax_free_assistance_2025"),
    ];
    for period in 0..3 {
        for suffix in [
            "qee_paid_2026",
            "tax_free_assistance_2026",
            "qee_paid_2025",
            "tax_free_assistance_2025",
        ] {
            aqee_deps.push(format!("{f}.period.{period}.{suffix}"));
        }
    }
    let aqee_dep_refs: Vec<&str> = aqee_deps.iter().map(String::as_str).collect();
    let f_aqee = f.clone();

    money(
        g,
        &format!("{p}.aqee"),
        "Adjusted qualified education expenses",
        "Net qualified education expenses by academic period, or student-level QEE minus tax-free assistance",
        C,
        &aqee_dep_refs,
        move |c| {
            let has_period_inputs = (0..3).any(|period| {
                !c.get(&format!("{f_aqee}.period.{period}.qee_paid_2026"))
                    .is_absent()
                    || !c
                        .get(&format!(
                            "{f_aqee}.period.{period}.tax_free_assistance_2026"
                        ))
                        .is_absent()
                    || !c
                        .get(&format!("{f_aqee}.period.{period}.qee_paid_2025"))
                        .is_absent()
                    || !c
                        .get(&format!(
                            "{f_aqee}.period.{period}.tax_free_assistance_2025"
                        ))
                        .is_absent()
            });

            if has_period_inputs {
                let mut has_error = false;
                let mut total_aqee = Money::ZERO;

                for period in 0..3 {
                    let (qee_id, qee) = read_year_money(
                        c,
                        &format!("{f_aqee}.period.{period}.qee_paid_2026"),
                        &format!("{f_aqee}.period.{period}.qee_paid_2025"),
                    );
                    let (asst_id, asst) = read_year_money(
                        c,
                        &format!("{f_aqee}.period.{period}.tax_free_assistance_2026"),
                        &format!("{f_aqee}.period.{period}.tax_free_assistance_2025"),
                    );

                    if qee < Money::ZERO {
                        c.emit_error(
                            "Academic period qualified education expenses cannot be negative",
                            vec![qee_id],
                            Some(C.into()),
                        );
                        has_error = true;
                    }
                    if asst < Money::ZERO {
                        c.emit_error(
                            "Academic period tax-free educational assistance cannot be negative",
                            vec![asst_id],
                            Some(C.into()),
                        );
                        has_error = true;
                    }

                    if !has_error {
                        total_aqee +=
                            Money::from_cents(compute_f8863_period_aqee(qee.cents(), asst.cents()));
                    }
                }

                if has_error { Money::ZERO } else { total_aqee }
            } else {
                let (qee_id, qee) = read_year_money(
                    c,
                    &format!("{f_aqee}.qee_paid_2026"),
                    &format!("{f_aqee}.qee_paid_2025"),
                );
                let (asst_id, asst) = read_year_money(
                    c,
                    &format!("{f_aqee}.tax_free_assistance_2026"),
                    &format!("{f_aqee}.tax_free_assistance_2025"),
                );
                let mut has_error = false;

                if qee < Money::ZERO {
                    c.emit_error(
                        "Qualified education expenses cannot be negative",
                        vec![qee_id],
                        Some(C.into()),
                    );
                    has_error = true;
                }
                if asst < Money::ZERO {
                    c.emit_error(
                        "Tax-free educational assistance cannot be negative",
                        vec![asst_id],
                        Some(C.into()),
                    );
                    has_error = true;
                }

                if has_error {
                    Money::ZERO
                } else {
                    Money::from_cents(compute_f8863_period_aqee(qee.cents(), asst.cents()))
                }
            }
        },
    )?;

    // Lines 23, 24, 26
    for (line, label, field) in [
        (
            "l23",
            "AOTC claimed for any 4 prior tax years",
            "aotc_prior_years",
        ),
        (
            "l24",
            "Enrolled at least half-time in a degree program",
            "half_time_degree",
        ),
        (
            "l26",
            "Felony drug conviction before the end of 2026",
            "felony_drug",
        ),
    ] {
        let id = fact(field);
        let dep = id.clone();
        let max_years = Phase2Params::load().education_credits.aotc_max_years;
        node(
            g,
            &format!("{p}.{line}"),
            label,
            "Part III checkbox from the student's answer",
            C,
            &[&dep],
            move |c| match c.get(&id) {
                Value::Absent => Value::Absent,
                v if line == "l23" => Value::Bool(v.as_integer().unwrap_or(0) >= max_years),
                v => Value::Bool(v.as_bool().unwrap_or(false)),
            },
        )?;
    }

    // Line 25: completed first 4 years before 2026 (fallback to _2025 alias if present)
    let f25_2026 = fact("completed_4_years_before_2026");
    let f25_2025 = fact("completed_4_years_before_2025");
    let (f25_26_c, f25_25_c) = (f25_2026.clone(), f25_2025.clone());
    node(
        g,
        &format!("{p}.l25"),
        "Completed first 4 years of postsecondary education before 2026",
        "Part III checkbox from the student's answer",
        C,
        &[&f25_2026, &f25_2025],
        move |c| {
            let v = c.get(&f25_26_c);
            if !v.is_absent() {
                Value::Bool(v.as_bool().unwrap_or(false))
            } else {
                let legacy = c.get(&f25_25_c);
                if legacy.is_absent() {
                    Value::Absent
                } else {
                    Value::Bool(legacy.as_bool().unwrap_or(false))
                }
            }
        },
    )?;

    let p0 = p.clone();
    let f0 = f.clone();
    node(
        g,
        &format!("{p}.aotc_eligible"),
        "Student eligible for the American opportunity credit",
        "Line 23 No, line 24 Yes, line 25 No, line 26 No",
        C,
        &[
            &format!("{p}.aqee"),
            &format!("{p}.l23"),
            &format!("{p}.l24"),
            &format!("{p}.l25"),
            &format!("{p}.l26"),
            &fact("credit_choice"),
        ],
        move |c| {
            if c.get_money(&format!("{p0}.aqee")).is_zero() || claims_llc(c, &f0) {
                return Value::Bool(false);
            }
            for (line, field, disqualifying) in [
                ("23", "aotc_prior_years", true),
                ("24", "half_time_degree", false),
                ("25", "completed_4_years_before_2026", true),
                ("26", "felony_drug", true),
            ] {
                match c.get(&format!("{p0}.l{line}")).as_bool() {
                    None => {
                        c.emit_error(
                            format!(
                                "Answer Form 8863 line {line} for this student, or choose the lifetime learning credit"
                            ),
                            vec![format!("{f0}.{field}")],
                            Some(C.into()),
                        );
                        return Value::Absent;
                    }
                    Some(answer) if answer == disqualifying => return Value::Bool(false),
                    Some(_) => {}
                }
            }
            Value::Bool(true)
        },
    )?;

    let p2 = p.clone();
    money(
        g,
        &format!("{p}.l27"),
        "AOTC adjusted qualified expenses",
        "min(aqee, $4,000) when the student is AOTC-eligible",
        C,
        &[&format!("{p}.aqee"), &format!("{p}.aotc_eligible")],
        move |c| {
            Money::from_cents(
                compute_f8863_student(
                    c.get_money(&format!("{p2}.aqee")).cents(),
                    c.get_bool(&format!("{p2}.aotc_eligible")),
                    false,
                    student_aotc_params(),
                )
                .l27_cents,
            )
        },
    )?;

    let p3 = p.clone();
    money(
        g,
        &format!("{p}.l28"),
        "AOTC expenses over $2,000",
        "max(0, line 27 - $2,000)",
        C,
        &[&format!("{p}.l27")],
        move |c| {
            Money::from_cents(
                compute_f8863_student(
                    c.get_money(&format!("{p3}.l27")).cents(),
                    true,
                    false,
                    student_aotc_params(),
                )
                .l28_cents,
            )
        },
    )?;

    let p4 = p.clone();
    money(
        g,
        &format!("{p}.l29"),
        "AOTC tier 2 credit",
        "line 28 * 25%",
        C,
        &[&format!("{p}.l28")],
        move |c| {
            let params = student_aotc_params();
            let l27_equiv =
                c.get_money(&format!("{p4}.l28")).cents() + params.full_rate_expenses_cents;
            let s_params = F8863AotcStudentParams {
                max_expenses_cents: l27_equiv,
                ..params
            };
            Money::from_cents(compute_f8863_student(l27_equiv, true, false, s_params).l29_cents)
        },
    )?;

    let p5 = p.clone();
    money(
        g,
        &format!("{p}.l30"),
        "Tentative American opportunity credit",
        "If line 28 is zero: line 27; else $2,000 + line 29",
        C,
        &[
            &format!("{p}.l27"),
            &format!("{p}.l28"),
            &format!("{p}.l29"),
        ],
        move |c| {
            if c.get_money(&format!("{p5}.l28")).is_zero() {
                c.get_money(&format!("{p5}.l27"))
            } else {
                Phase2Params::load()
                    .education_credits
                    .aotc_full_rate_expenses
                    + c.get_money(&format!("{p5}.l29"))
            }
        },
    )?;

    let p6 = p.clone();
    money(
        g,
        &format!("{p}.l31"),
        "Lifetime learning credit expenses",
        "Adjusted QEE if claiming LLC for this student; 0 if claiming AOTC",
        C,
        &[
            &format!("{p}.aqee"),
            &format!("{p}.aotc_eligible"),
            &fact("credit_choice"),
        ],
        move |c| {
            let to_llc =
                claims_llc(c, &f) || c.get(&format!("{p6}.aotc_eligible")).as_bool() == Some(false);
            Money::from_cents(
                compute_f8863_student(
                    c.get_money(&format!("{p6}.aqee")).cents(),
                    false,
                    to_llc,
                    student_aotc_params(),
                )
                .l31_cents,
            )
        },
    )?;

    Ok(())
}

fn read_year_money(c: &EvalContext, preferred: &str, legacy: &str) -> (String, Money) {
    let v = c.get(preferred);
    if !v.is_absent() {
        (preferred.to_string(), v.as_money().unwrap_or(Money::ZERO))
    } else {
        (legacy.to_string(), c.get_money(legacy))
    }
}

fn claims_llc(c: &EvalContext, student: &str) -> bool {
    match c.get_str(&format!("{student}.credit_choice")) {
        Some("llc") => true,
        Some("aotc") | None => false,
        Some(_) => {
            c.emit_error(
                "Choose aotc or llc for this student",
                vec![format!("{student}.credit_choice")],
                Some(C.into()),
            );
            false
        }
    }
}

fn is_under_24_restricted(c: &EvalContext) -> bool {
    if status(c) == FilingStatus::Mfj || c.get_money("us.f8863.l7").is_zero() {
        return false;
    }
    let ask = |id: &str| -> bool {
        let answer = c.get(id).as_bool();
        if answer.is_none() {
            c.emit_error(
                "Answer this question to determine whether the American opportunity credit is refundable",
                vec![id.into()],
                Some(C.into()),
            );
        }
        answer.unwrap_or(true)
    };
    let Some(dob) = c.get_date("us.taxpayer.dob") else {
        c.emit_error(
            "Enter your date of birth to determine whether the American opportunity credit is refundable",
            vec!["us.taxpayer.dob".into()],
            Some(C.into()),
        );
        return true;
    };
    let age = dob.age_on(2026, 12, 31);
    if age >= 24 {
        return false;
    }
    if age > 18 && !ask("us.taxpayer.is_full_time_student") {
        return false;
    }
    if age >= 18 && !ask("us.taxpayer.earned_income_under_half_support") {
        return false;
    }
    ask("us.taxpayer.parent_alive")
}

fn register_eligibility(g: &mut Graph) -> Result<(), GraphError> {
    let mut deps = vec![
        "us.filing_status".to_string(),
        "us.f8863.l4".into(),
        "us.f8863.l1".into(),
        "us.edu.filer_not_claimed_confirmed".into(),
        "us.edu.residency_confirmed".into(),
        "us.edu.filer_tin_confirmed".into(),
        "us.taxpayer.ssn_valid_for_employment".into(),
        "us.spouse.ssn_valid_for_employment".into(),
        "us.person.*.ssn_valid_for_employment".into(),
    ];
    for i in 0..5 {
        deps.push(format!("us.f8863.{i}.aqee"));
        deps.push(format!("us.f8863.{i}.l30"));
        for field in [
            "is_dependent",
            "person_index",
            "eligible_person_confirmed",
            "tin_by_due_date_confirmed",
            "institution_eligible_confirmed",
            "form_1098t_requirement_confirmed",
            "aotc_ein_confirmed",
            "institution.0.ein",
            "institution.1.ein",
        ] {
            deps.push(format!("us.edu.student.{i}.{field}"));
        }
    }
    let refs: Vec<_> = deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f8863.eligibility_confirmed",
        "Education credit eligibility (§ 70606 SSN & EIN gates)",
        "Required filer, student, work-authorized SSN, and institution EIN confirmations",
        C,
        &refs,
        |c| {
            if status(c) == FilingStatus::Mfs || c.get_money("us.f8863.l4").is_zero() {
                return Value::Bool(false);
            }
            if !(0..5).any(|i| c.get_money(&format!("us.f8863.{i}.aqee")) > Money::ZERO) {
                return Value::Bool(false);
            }
            let mut eligible = true;
            for id in [
                "us.edu.filer_not_claimed_confirmed",
                "us.edu.residency_confirmed",
            ] {
                eligible &= require_credit_confirmation(
                    c,
                    id,
                    "irs.dft.i8863.2026 pp.3-4, Who cannot claim a credit",
                );
            }

            // P.L. 119-21 § 70606 (§ 25A(g)(1)(A),(C)): applies to BOTH AOTC and LLC.
            // On MFJ, at least one spouse must have a valid work-authorized SSN.
            let tp_ssn = c.get("us.taxpayer.ssn_valid_for_employment").as_bool();
            let sp_ssn = c.get("us.spouse.ssn_valid_for_employment").as_bool();
            let ssn_flag_outcome = if status(c) == FilingStatus::Mfj {
                match (tp_ssn, sp_ssn) {
                    (Some(true), _) | (_, Some(true)) => Some(true),
                    (Some(false), Some(false)) => Some(false),
                    _ => None,
                }
            } else {
                tp_ssn
            };
            match ssn_flag_outcome {
                Some(false) => eligible = false,
                Some(true) => {
                    if c.get("us.edu.filer_tin_confirmed").as_bool() == Some(false) {
                        eligible = false;
                    }
                }
                None => {
                    eligible &= require_credit_confirmation(
                        c,
                        "us.edu.filer_tin_confirmed",
                        "congress.pl119-21.2025 § 70606; irs.dft.i8863.2026 pp.2-3, SSN needed by due date",
                    );
                }
            }

            for i in 0..5 {
                if c.get_money(&format!("us.f8863.{i}.aqee")).is_zero() {
                    continue;
                }
                for field in [
                    "eligible_person_confirmed",
                    "tin_by_due_date_confirmed",
                    "institution_eligible_confirmed",
                    "form_1098t_requirement_confirmed",
                ] {
                    eligible &= require_credit_confirmation(
                        c,
                        &format!("us.edu.student.{i}.{field}"),
                        "irs.dft.i8863.2026 pp.1-4",
                    );
                }
                // Dependent student must also have valid work-authorized SSN if flag provided.
                if c.get_bool(&format!("us.edu.student.{i}.is_dependent"))
                    && let Some(pidx) = c
                        .get(&format!("us.edu.student.{i}.person_index"))
                        .as_integer()
                    && c.get(&format!("us.person.{pidx}.ssn_valid_for_employment"))
                        .as_bool()
                        == Some(false)
                {
                    eligible = false;
                }

                // P.L. 119-21 § 70606 (§ 25A(g)(1)(B)): AOTC requires institution EIN.
                if c.get_money(&format!("us.f8863.{i}.l30")) > Money::ZERO {
                    let ein_confirmed = c
                        .get(&format!("us.edu.student.{i}.aotc_ein_confirmed"))
                        .as_bool();
                    let has_ein_str = (0..2).any(|j| {
                        c.get_str(&format!("us.edu.student.{i}.institution.{j}.ein"))
                            .is_some_and(|s| !s.trim().is_empty())
                    });
                    match ein_confirmed {
                        Some(false) => eligible = false,
                        Some(true) => {}
                        None if has_ein_str => {}
                        None => {
                            eligible &= require_credit_confirmation(
                                c,
                                &format!("us.edu.student.{i}.aotc_ein_confirmed"),
                                "congress.pl119-21.2025 § 70606; irs.dft.i8863.2026 pp.2,4,8, Institution EIN",
                            );
                        }
                    }
                }
            }
            Value::Bool(eligible)
        },
    )?;

    for i in 0..5 {
        for j in 0..2 {
            for (suffix_26, suffix_25, out_suffix) in [
                ("2026", "2025", "2026"),
                ("2025_box7", "2024_box7", "2025box7"),
            ] {
                let in_26 =
                    format!("us.edu.student.{i}.institution.{j}.received_1098t_{suffix_26}");
                let in_25 =
                    format!("us.edu.student.{i}.institution.{j}.received_1098t_{suffix_25}");
                let d1 = in_26.clone();
                let d2 = in_25.clone();
                node(
                    g,
                    &format!("us.f8863.{i}.l22.{j}.received{out_suffix}"),
                    "Form 1098-T received",
                    "Reported institution checkbox",
                    "irs.dft.f8863.2026 line 22",
                    &[&d1, &d2],
                    move |c| {
                        let v = c.get(&in_26);
                        if !v.is_absent() {
                            v.clone()
                        } else {
                            c.get(&in_25).clone()
                        }
                    },
                )?;
            }
        }
    }
    Ok(())
}
