//! Form 8863: Education Credits (American Opportunity and Lifetime Learning) — TY2025
//!
//! Citations: Form 8863 (2025) pp.1-2; i8863 (2025) pp.1-9; Pub 970 (2025) pp.9-32
use super::*;

const C: &str = "Form 8863 (2025) pp.1-2; i8863 (2025) pp.1-9; Pub 970 (2025) pp.9-32";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // Register Part III for up to 5 students (indices 0..5)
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
        ],
        |c| {
            for id in ["us.f8863.has_recapture", "us.f8863.form_8862_required"] {
                if c.get_bool(id) {
                    unsupported(c, id, C);
                }
            }
            // i8863 (2025) pp.5-7, lines 3 and 14: excluded income raises MAGI.
            for id in [
                "us.puerto_rico.excluded_income",
                "us.f2555.excluded_income",
                "us.f4563.l15",
            ] {
                if !c.get_money(id).is_zero() {
                    unsupported(c, id, C);
                }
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

    // Line 2: $180,000 MFJ; $90,000 Single, HOH, QSS (0 / none for MFS)
    money(
        g,
        "us.f8863.l2",
        "MAGI phaseout ceiling",
        "$180,000 for MFJ; $90,000 for single, HOH, QSS; 0 for MFS",
        C,
        &["us.filing_status"],
        |c| {
            let p = Params::load();
            p.education_credits
                .magi_limit
                .get(status(c))
                .copied()
                .unwrap_or(Money::ZERO)
        },
    )?;

    // Line 3: Form 1040 line 11b
    sum(
        g,
        "us.f8863.l3",
        "Form 1040 line 11b MAGI",
        C,
        &["us.f1040.l11b"],
    )?;

    // Line 4: Line 2 - line 3. If <= 0, credit is 0.
    money(
        g,
        "us.f8863.l4",
        "Remaining MAGI headroom",
        "max(0, line 2 - line 3)",
        C,
        &["us.f8863.l2", "us.f8863.l3"],
        |c| (c.get_money("us.f8863.l2") - c.get_money("us.f8863.l3")).non_negative(),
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
            let p = Params::load();
            p.education_credits
                .phaseout_range
                .get(status(c))
                .copied()
                .unwrap_or(Money::ZERO)
        },
    )?;

    // Line 6: Phaseout decimal ratio (rounded to at least 3 places, half up)
    node(
        g,
        "us.f8863.l6",
        "Phaseout ratio",
        "line 4 / line 5 rounded to 3 decimal places (1.000 if line 4 >= line 5)",
        C,
        &["us.f8863.l4", "us.f8863.l5"],
        |c| {
            let l4 = c.get_money("us.f8863.l4");
            let l5 = c.get_money("us.f8863.l5");
            if l4.is_zero() || l5.is_zero() {
                Value::Rate(Rate::ZERO)
            } else if l4 >= l5 {
                Value::Rate(Rate::ONE)
            } else {
                let r = l4.ratio(l5).unwrap_or(Rate::ZERO).round_places(3);
                Value::Rate(r)
            }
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
            l1.mul_rate_dollars(l6)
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

    // Line 8: Refundable American opportunity credit (Multiply line 7 by 40%)
    // Feeds Form 1040 line 29
    money(
        g,
        "us.f8863.l8",
        "Refundable American opportunity credit",
        "line 7 * 40% (0 if under-24 restricted)",
        C,
        &[
            "us.f8863.l7",
            "us.f8863.under_24_restricted",
            "us.f8863.eligibility_confirmed",
        ],
        |c| {
            if !c.get_bool("us.f8863.eligibility_confirmed") {
                return Money::ZERO;
            }
            if c.get_bool("us.f8863.under_24_restricted") {
                Money::ZERO
            } else {
                let p = Params::load();
                c.get_money("us.f8863.l7")
                    .mul_rate_dollars(p.education_credits.aotc_refundable_rate)
            }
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
        |c| (c.get_money("us.f8863.l7") - c.get_money("us.f8863.l8")).non_negative(),
    )?;

    // Line 10: Total of all amounts from all Parts III, line 31 (Lifetime Learning Credit expenses)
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
            let p = Params::load();
            c.get_money("us.f8863.l10")
                .min(p.education_credits.llc_max_expenses)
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
            let p = Params::load();
            c.get_money("us.f8863.l11")
                .mul_rate_dollars(p.education_credits.llc_rate)
        },
    )?;

    // Lines 13-17: MAGI phaseout for Lifetime Learning Credit (mirrors lines 2-6)
    money(
        g,
        "us.f8863.l13",
        "LLC phaseout ceiling",
        "Same as line 2",
        C,
        &["us.f8863.l2"],
        |c| c.get_money("us.f8863.l2"),
    )?;

    money(
        g,
        "us.f8863.l14",
        "LLC Form 1040 line 11b MAGI",
        "Same as line 3",
        C,
        &["us.f8863.l3"],
        |c| c.get_money("us.f8863.l3"),
    )?;

    money(
        g,
        "us.f8863.l15",
        "LLC remaining MAGI headroom",
        "max(0, line 13 - line 14)",
        C,
        &["us.f8863.l13", "us.f8863.l14"],
        |c| (c.get_money("us.f8863.l13") - c.get_money("us.f8863.l14")).non_negative(),
    )?;

    money(
        g,
        "us.f8863.l16",
        "LLC phaseout range",
        "Same as line 5",
        C,
        &["us.f8863.l5"],
        |c| c.get_money("us.f8863.l5"),
    )?;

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
            if c.get_money("us.f8863.l10").is_zero() || c.get_money("us.f8863.l15").is_zero() {
                Money::ZERO
            } else {
                let l12 = c.get_money("us.f8863.l12");
                let l17 = c.get("us.f8863.l17").as_rate().unwrap_or(Rate::ZERO);
                l12.mul_rate_dollars(l17)
            }
        },
    )?;

    // Credit Limit Worksheet
    // Line 1: line 18
    // Line 2: line 9
    // Line 3: line 1 + line 2
    // Line 4: Form 1040 line 18
    // Line 5: Schedule 3 lines 1, 2, 6d, 6l
    // Line 6: max(0, line 4 - line 5)
    // Line 7: min(line 3, line 6)
    // Feeds Schedule 3 line 3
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
            if !c.get_bool("us.f8863.eligibility_confirmed") {
                return Money::ZERO;
            }
            let total_tentative = c.get_money("us.f8863.l18") + c.get_money("us.f8863.l9");
            let tax = c.get_money("us.f1040.l18");
            let prior_credits = c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            let limit = (tax - prior_credits).non_negative();
            total_tentative.min(limit)
        },
    )?;

    Ok(())
}

fn register_student(g: &mut Graph, s: usize) -> Result<(), GraphError> {
    let p = format!("us.f8863.{s}");
    let f = format!("us.edu.student.{s}");
    let fact = move |field: &str| format!("us.edu.student.{s}.{field}");

    let mut aqee_deps = vec![fact("qee_paid_2025"), fact("tax_free_assistance_2025")];
    for period in 0..3 {
        aqee_deps.push(format!("{f}.period.{period}.qee_paid_2025"));
        aqee_deps.push(format!("{f}.period.{period}.tax_free_assistance_2025"));
    }
    let aqee_dep_refs: Vec<&str> = aqee_deps.iter().map(String::as_str).collect();
    let f_aqee = f.clone();

    // i8863 (2025) p.8, Adjusted Qualified Education Expenses Worksheet:
    // Expenses and assistance determined per academic period or at student level.
    money(
        g,
        &format!("{p}.aqee"),
        "Adjusted qualified education expenses",
        "Net qualified education expenses by academic period, or student-level QEE minus tax-free assistance",
        C,
        &aqee_dep_refs,
        move |c| {
            let has_period_inputs = (0..3).any(|period| {
                !c.get(&format!("{f_aqee}.period.{period}.qee_paid_2025"))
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
                    let qee_id = format!("{f_aqee}.period.{period}.qee_paid_2025");
                    let asst_id = format!("{f_aqee}.period.{period}.tax_free_assistance_2025");
                    let qee = c.get_money(&qee_id);
                    let asst = c.get_money(&asst_id);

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
                        total_aqee += (qee - asst).non_negative().round_dollars();
                    }
                }

                if has_error { Money::ZERO } else { total_aqee }
            } else {
                let qee_id = format!("{f_aqee}.qee_paid_2025");
                let asst_id = format!("{f_aqee}.tax_free_assistance_2025");
                let qee = c.get_money(&qee_id);
                let asst = c.get_money(&asst_id);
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
                    (qee - asst).non_negative().round_dollars()
                }
            }
        },
    )?;

    // i8863 (2025) p.8, lines 23-26: each "Yes" (line 24: "No") ends AOTC for the student.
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
            "l25",
            "Completed first 4 years of postsecondary education before 2025",
            "completed_4_years_before_2025",
        ),
        (
            "l26",
            "Felony drug conviction before the end of 2025",
            "felony_drug",
        ),
    ] {
        let id = fact(field);
        let dep = id.clone();
        node(
            g,
            &format!("{p}.{line}"),
            label,
            "Part III checkbox from the student's answer",
            C,
            &[&dep],
            move |c| match c.get(&id) {
                Value::Absent => Value::Absent,
                v if line == "l23" => Value::Bool(v.as_integer().unwrap_or(0) >= 4),
                v => Value::Bool(v.as_bool().unwrap_or(false)),
            },
        )?;
    }

    // AOTC eligibility follows the line 23-26 order; the first question still unanswered
    // is asked, never assumed. Absent means "not yet known".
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
                ("25", "completed_4_years_before_2025", true),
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
            if !c.get_bool(&format!("{p2}.aotc_eligible")) {
                return Money::ZERO;
            }
            c.get_money(&format!("{p2}.aqee"))
                .min(Params::load().education_credits.aotc_max_expenses)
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
            (c.get_money(&format!("{p3}.l27"))
                - Params::load().education_credits.aotc_full_rate_expenses)
                .non_negative()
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
            c.get_money(&format!("{p4}.l28"))
                .mul_rate_dollars(Params::load().education_credits.aotc_second_tier_rate)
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
                Params::load().education_credits.aotc_full_rate_expenses
                    + c.get_money(&format!("{p5}.l29"))
            }
        },
    )?;

    // i8863 (2025) p.8: a student who fails lines 23-26, or for whom the lifetime learning
    // credit is chosen, goes to line 31. The same student cannot have both credits.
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
            if to_llc {
                c.get_money(&format!("{p6}.aqee"))
            } else {
                Money::ZERO
            }
        },
    )?;

    Ok(())
}

/// The credit choice is the taxpayer's election; without one an AOTC-eligible student
/// gets the AOTC (i8863 (2025) p.8: the same student cannot have both).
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

/// i8863 (2025) pp.6-7, line 7 questions 1-7: whether the refundable part is denied.
/// A relevant unanswered question is asked; until it is answered the credit is treated
/// as nonrefundable, the smaller result.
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
    let age = dob.age_on(2025, 12, 31);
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
    ];
    for i in 0..5 {
        deps.push(format!("us.f8863.{i}.aqee"));
        deps.push(format!("us.f8863.{i}.l30"));
        for field in [
            "eligible_person_confirmed",
            "tin_by_due_date_confirmed",
            "institution_eligible_confirmed",
            "form_1098t_requirement_confirmed",
            "aotc_ein_confirmed",
        ] {
            deps.push(format!("us.edu.student.{i}.{field}"));
        }
    }
    let refs: Vec<_> = deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f8863.eligibility_confirmed",
        "Education credit eligibility",
        "Required filer, student, TIN and institution confirmations",
        "i8863 (2025) pp.1-4",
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
                    "i8863 (2025) p.3, Who cannot claim a credit",
                );
            }
            if c.get_money("us.f8863.l1") > Money::ZERO {
                eligible &= require_credit_confirmation(
                    c,
                    "us.edu.filer_tin_confirmed",
                    "i8863 (2025) pp.1,3, TIN needed by due date",
                );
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
                        "i8863 (2025) pp.1-4",
                    );
                }
                if c.get_money(&format!("us.f8863.{i}.l30")) > Money::ZERO {
                    eligible &= require_credit_confirmation(
                        c,
                        &format!("us.edu.student.{i}.aotc_ein_confirmed"),
                        "i8863 (2025) pp.1,4,8, Institution EIN",
                    );
                }
            }
            Value::Bool(eligible)
        },
    )?;
    // Line 22 checkboxes are recorded per institution; identities stay under id.*.
    for i in 0..5 {
        for j in 0..2 {
            for year in ["2025", "2024_box7"] {
                let input = format!("us.edu.student.{i}.institution.{j}.received_1098t_{year}");
                let dep = input.clone();
                node(
                    g,
                    &format!("us.f8863.{i}.l22.{j}.received{}", year.replace('_', "")),
                    "Form 1098-T received",
                    "Reported institution checkbox",
                    "Form 8863 (2025) line 22",
                    &[&dep],
                    move |c| c.get(&input).clone(),
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use t4a_graph::{Date, Graph, Severity, Value};
    use t4a_model::InterviewRegistry;
    use t4a_money::Money;

    fn setup_graph() -> Graph {
        let mut g = Graph::new();
        let mut reg = InterviewRegistry::new();
        crate::register(&mut g, &mut reg).unwrap();
        // Set standard filing facts
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value(
            "us.taxpayer.marital_status_dec31",
            Value::Enum("never_married".into()),
        );
        g.set_value("us.f1040.l11", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.f1040.l11b", Value::Money(Money::from_dollars(50_000)));
        g.set_value("us.f1040.l18", Value::Money(Money::from_dollars(10_000)));
        g.set_value(
            "us.taxpayer.dob",
            Value::Date(Date::from_ymd(1990, 1, 1).unwrap()),
        );

        // Confirm education eligibility
        for id in [
            "us.edu.filer_not_claimed_confirmed",
            "us.edu.residency_confirmed",
            "us.edu.filer_tin_confirmed",
            "us.edu.student.0.eligible_person_confirmed",
            "us.edu.student.0.tin_by_due_date_confirmed",
            "us.edu.student.0.institution_eligible_confirmed",
            "us.edu.student.0.form_1098t_requirement_confirmed",
            "us.edu.student.0.aotc_ein_confirmed",
        ] {
            g.set_value(id, Value::Bool(true));
        }

        // Student 0 AOTC qualifications
        g.set_value("us.edu.student.0.aotc_prior_years", Value::Integer(0));
        g.set_value("us.edu.student.0.half_time_degree", Value::Bool(true));
        g.set_value(
            "us.edu.student.0.completed_4_years_before_2025",
            Value::Bool(false),
        );
        g.set_value("us.edu.student.0.felony_drug", Value::Bool(false));

        g
    }

    #[test]
    fn test_per_period_expenses_and_excess_scholarship() {
        let mut g = setup_graph();

        // Period 0: $1,500 QEE, $2,500 tax-free assistance ($1,000 excess scholarship)
        g.set_value(
            "us.edu.student.0.period.0.qee_paid_2025",
            Value::Money(Money::from_dollars(1500)),
        );
        g.set_value(
            "us.edu.student.0.period.0.tax_free_assistance_2025",
            Value::Money(Money::from_dollars(2500)),
        );

        // Period 1: $4,000 QEE, $0 assistance
        g.set_value(
            "us.edu.student.0.period.1.qee_paid_2025",
            Value::Money(Money::from_dollars(4000)),
        );
        g.set_value(
            "us.edu.student.0.period.1.tax_free_assistance_2025",
            Value::Money(Money::ZERO),
        );

        // Check no error diagnostics
        let errors: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "Unexpected errors: {:?}", errors);

        // AQEE should be $4,000 (0 from Period 0 + 4,000 from Period 1)
        assert_eq!(
            g.get_value("us.f8863.0.aqee").as_money(),
            Some(Money::from_dollars(4000))
        );
        assert_eq!(
            g.get_value("us.f8863.0.l27").as_money(),
            Some(Money::from_dollars(4000))
        );
        // Line 28: 4,000 - 2,000 = 2,000. Line 29: 2,000 * 25% = 500. Line 30: 2,000 + 500 = $2,500
        assert_eq!(
            g.get_value("us.f8863.0.l30").as_money(),
            Some(Money::from_dollars(2500))
        );

        // Contrast with student-level naive net: if entered at student level as $5,500 QEE and $2,500 scholarship,
        // naive net would be $3,000 yielding only $2,250 credit.
        let mut g_naive = setup_graph();
        g_naive.set_value(
            "us.edu.student.0.qee_paid_2025",
            Value::Money(Money::from_dollars(5500)),
        );
        g_naive.set_value(
            "us.edu.student.0.tax_free_assistance_2025",
            Value::Money(Money::from_dollars(2500)),
        );
        assert_eq!(
            g_naive.get_value("us.f8863.0.aqee").as_money(),
            Some(Money::from_dollars(3000))
        );
        assert_eq!(
            g_naive.get_value("us.f8863.0.l30").as_money(),
            Some(Money::from_dollars(2250))
        );
    }

    #[test]
    fn test_negative_period_expenses_or_assistance_rejected() {
        let mut g = setup_graph();
        g.set_value(
            "us.edu.student.0.period.0.qee_paid_2025",
            Value::Money(Money::from_dollars(-500)),
        );
        g.set_value(
            "us.edu.student.0.period.0.tax_free_assistance_2025",
            Value::Money(Money::from_dollars(1000)),
        );

        let errors: Vec<_> = g
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert!(!errors.is_empty(), "Expected error for negative period QEE");
        assert!(errors.iter().any(|d| {
            d.ids
                .iter()
                .any(|id| id == "us.edu.student.0.period.0.qee_paid_2025")
        }));
        assert_eq!(g.get_value("us.f8863.0.aqee").as_money(), Some(Money::ZERO));

        // Also test negative assistance
        let mut g2 = setup_graph();
        g2.set_value(
            "us.edu.student.0.period.0.qee_paid_2025",
            Value::Money(Money::from_dollars(1000)),
        );
        g2.set_value(
            "us.edu.student.0.period.0.tax_free_assistance_2025",
            Value::Money(Money::from_dollars(-200)),
        );

        let errors2: Vec<_> = g2
            .get_diagnostics()
            .into_iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert!(
            !errors2.is_empty(),
            "Expected error for negative period assistance"
        );
        assert!(errors2.iter().any(|d| {
            d.ids
                .iter()
                .any(|id| id == "us.edu.student.0.period.0.tax_free_assistance_2025")
        }));
        assert_eq!(
            g2.get_value("us.f8863.0.aqee").as_money(),
            Some(Money::ZERO)
        );
    }
}
