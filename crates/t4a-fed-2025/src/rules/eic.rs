//! EIC eligibility and Worksheets A/B, from the final 2025 instructions.
use super::*;
use t4a_graph::Date;

const C: &str = "i1040gi (2025) pp.40-48, EIC Steps 1-6 and Worksheets A/B; Pub 596 (2025) pp.5-23";
const CHILD: &str = "i1040gi (2025) pp.41,43-45; Pub 596 (2025) Rules 8-10; f1040sei (2025) pp.1-2";

fn count(c: &EvalContext) -> usize {
    usize::try_from(c.get_integer("us.eic.n_children"))
        .unwrap_or(0)
        .min(3)
}

fn children(c: &EvalContext) -> Vec<(String, bool)> {
    classify_children(c).0
}

/// Rule 8 children, plus the residence/SSN facts still unanswered for people who pass the
/// relationship and age tests. An unanswered fact must not silently drop a child.
fn classify_children(c: &EvalContext) -> (Vec<(String, bool)>, Vec<String>) {
    let mut result = Vec::new();
    let mut unanswered = Vec::new();
    for (id, _) in c.query("us.person.*.relationship") {
        let p = id.trim_end_matches("relationship");
        let b = |field: &str| c.get_bool(&format!("{p}{field}"));
        let n = |field: &str| c.get_integer(&format!("{p}{field}"));
        let m = |field: &str| c.get_money(&format!("{p}{field}"));
        if !matches!(
            c.get_str(id),
            Some(
                "son"
                    | "daughter"
                    | "stepchild"
                    | "foster_child"
                    | "brother"
                    | "sister"
                    | "half_sibling"
                    | "step_sibling"
                    | "grandchild"
                    | "niece"
                    | "nephew"
            )
        ) {
            continue;
        }
        let Some(dob) = c.get_date(&format!("{p}dob")) else {
            continue;
        };
        let younger = c.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (status(c) == FilingStatus::Mfj
                && c.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age = dob.age_on(2025, 12, 31);
        let age_ok = b("is_permanently_totally_disabled")
            || (younger
                && (age < Params::load().core.child_age_limit
                    || (age < Params::load().core.student_age_limit && b("is_full_time_student"))));
        // EIC has no support test. U.S. residence is a separate factual confirmation,
        // including temporary absences and the birth/death/placement exceptions.
        if !age_ok
            || (b("files_joint_return") && !b("joint_return_filed_only_for_refund"))
            || (b("is_married") && !b("married_dependency_exception_confirmed"))
        {
            continue;
        }
        let home = format!("{p}eic_home_in_us_confirmed");
        if c.get(&home).is_absent() {
            unanswered.push(home);
            continue;
        }
        if !b("eic_home_in_us_confirmed") {
            continue;
        }
        if b("has_competing_claim") {
            if c.get(&format!("{p}taxpayer_is_parent")).is_absent()
                || c.get(&format!("{p}other_claimant_is_parent")).is_absent()
            {
                c.emit_error(
                    "EIC competing claims require parent and residence facts",
                    vec![id.into()],
                    Some(CHILD.into()),
                );
                continue;
            }
            let ours = c.get_money("us.f1040.l11b");
            let wins = match (b("taxpayer_is_parent"), b("other_claimant_is_parent")) {
                (true, false) => !b("eic_claim_relinquished"),
                (true, true) => {
                    !b("other_parent_claims")
                        || n("nights_with_taxpayer") > n("nights_with_other_parent")
                        || (n("nights_with_taxpayer") == n("nights_with_other_parent")
                            && ours > m("other_claimant_agi"))
                }
                (false, true) => !b("other_parent_claims") && ours > m("max_eligible_parent_agi"),
                (false, false) => {
                    ours > m("other_claimant_agi")
                        && (!b("parent_can_claim") || ours > m("max_eligible_parent_agi"))
                }
            };
            if !wins {
                continue;
            }
        }
        let ssn = format!("{p}ssn_valid_for_eic");
        if c.get(&ssn).is_absent()
            && c.get(&format!("{p}eic_born_died_without_ssn_confirmed"))
                .is_absent()
        {
            unanswered.push(ssn);
        }
        result.push((
            p.into(),
            b("ssn_valid_for_eic") || b("eic_born_died_without_ssn_confirmed"),
        ));
    }
    (result, unanswered)
}

fn age_test(c: &EvalContext, person: &str) -> bool {
    let Some(dob) = c.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    let end = c
        .get_date(&format!("us.{person}.date_of_death"))
        .or_else(|| {
            if person == "spouse" {
                c.get_date("us.taxpayer.spouse_date_of_death")
            } else {
                None
            }
        })
        .filter(|d| d.year == 2025)
        .unwrap_or(Date::new(2025, 12, 31));
    let tomorrow = Date::from_ymd(end.year, end.month, end.day + 1).unwrap_or_else(|_| {
        if end.month == 12 {
            Date::new(end.year + 1, 1, 1)
        } else {
            Date::new(end.year, end.month + 1, 1)
        }
    });
    let p = &Params::load().eitc;
    dob.age_on(tomorrow.year, tomorrow.month, tomorrow.day) >= p.no_child_min_age
        && dob.age_on(end.year, end.month, end.day) < p.no_child_max_age
}

fn required_bool(c: &EvalContext, id: &str) -> bool {
    if c.get(id).is_absent() {
        c.emit_error(
            "Confirm EIC eligibility using the cited instructions, or elect out of EIC",
            vec![id.into()],
            Some(C.into()),
        );
    }
    c.get_bool(id)
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let child_deps = [
        "us.person.*.**",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.filing_status",
        "us.f1040.l11b",
    ];
    for (id, valid_ssn) in [
        ("us.eic.n_children", true),
        ("us.eic.qualifying_children", false),
    ] {
        node(
            g,
            id,
            "EIC qualifying children",
            "Count Rule 8 children after Rule 9 tiebreakers; SSN count capped at three",
            CHILD,
            &child_deps,
            move |c| {
                let n = children(c)
                    .iter()
                    .filter(|(_, ssn)| !valid_ssn || *ssn)
                    .count();
                Value::Integer(if valid_ssn { n.min(3) } else { n } as i64)
            },
        )?;
    }
    money(
        g,
        "us.eic.investment_income",
        "EIC investment income",
        "2a + 2b + 3b + max(0,7a); Worksheet 1 exceptions are unsupported",
        C,
        &[
            "us.f1040.l2a",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l7a",
        ],
        |c| {
            c.get_money("us.f1040.l2a")
                + c.get_money("us.f1040.l2b")
                + c.get_money("us.f1040.l3b")
                + c.get_money("us.f1040.l7a").non_negative()
        },
    )?;
    sum(
        g,
        "us.f1040.ws.eic_step5.l1",
        "Step 5 wages",
        C,
        &["us.f1040.l1z"],
    )?;
    money(
        g,
        "us.f1040.ws.eic_step5.l2",
        "Excluded Medicaid waiver payments",
        "Excluded payments unless elected into EIC earned income",
        C,
        &[
            "us.medicaid_waiver_exclusion",
            "us.eic.include_medicaid_election",
        ],
        |c| {
            if c.get_bool("us.eic.include_medicaid_election") {
                Money::ZERO
            } else {
                c.get_money("us.medicaid_waiver_exclusion")
            }
        },
    )?;
    money(
        g,
        "us.f1040.ws.eic_step5.l3",
        "Step 5 wages after exclusion",
        "line 1 - line 2 (signed)",
        C,
        &["us.f1040.ws.eic_step5.l1", "us.f1040.ws.eic_step5.l2"],
        |c| c.get_money("us.f1040.ws.eic_step5.l1") - c.get_money("us.f1040.ws.eic_step5.l2"),
    )?;
    money(
        g,
        "us.f1040.ws.eic_step5.l4",
        "Elected nontaxable combat pay",
        "Form 1040 line 1i when the full-return combat-pay election is made",
        C,
        &["us.f1040.l1i", "us.eic.include_combat_pay_election"],
        |c| {
            if c.get_bool("us.eic.include_combat_pay_election") {
                c.get_money("us.f1040.l1i")
            } else {
                Money::ZERO
            }
        },
    )?;
    sum(
        g,
        "us.f1040.ws.eic_step5.l5",
        "Step 5 earned income",
        C,
        &["us.f1040.ws.eic_step5.l3", "us.f1040.ws.eic_step5.l4"],
    )?;
    let se = [
        "us.filing_status",
        "us.schse.taxpayer.l3",
        "us.schse.taxpayer.l6",
        "us.schse.spouse.l3",
        "us.schse.spouse.l6",
    ];
    for (id, files_se) in [
        ("us.f1040.ws.eic_b.l1a", true),
        ("us.f1040.ws.eic_b.l2b", false),
    ] {
        money(
            g,
            id,
            "Worksheet B net business income",
            "Sum per-person Schedule SE line 3 (Schedule C profits/losses), partitioned by SE filing threshold",
            C,
            &se,
            move |c| {
                ["taxpayer", "spouse"]
                    .iter()
                    .filter(|p| **p == "taxpayer" || status(c) == FilingStatus::Mfj)
                    .filter(|p| (!c.get_money(&format!("us.schse.{p}.l6")).is_zero()) == files_se)
                    .map(|p| c.get_money(&format!("us.schse.{p}.l3")))
                    .sum()
            },
        )?;
    }
    for line in ["1b", "2a", "3"] {
        money(
            g,
            &format!("us.f1040.ws.eic_b.l{line}"),
            "Worksheet B unsupported income categories",
            "Zero for supported nonfarm Schedule C path; optional methods, farm, statutory employee and exempt earnings require review",
            C,
            &[],
            |_| Money::ZERO,
        )?;
    }
    sum(
        g,
        "us.f1040.ws.eic_b.l1c",
        "Combined SE earnings",
        C,
        &["us.f1040.ws.eic_b.l1a", "us.f1040.ws.eic_b.l1b"],
    )?;
    sum(
        g,
        "us.f1040.ws.eic_b.l1d",
        "Deductible SE tax",
        C,
        &["us.schse.l13"],
    )?;
    money(
        g,
        "us.f1040.ws.eic_b.l1e",
        "Net SE earned income",
        "line 1c - line 1d (signed)",
        C,
        &["us.f1040.ws.eic_b.l1c", "us.f1040.ws.eic_b.l1d"],
        |c| c.get_money("us.f1040.ws.eic_b.l1c") - c.get_money("us.f1040.ws.eic_b.l1d"),
    )?;
    sum(
        g,
        "us.f1040.ws.eic_b.l2c",
        "Business income not subject to SE tax",
        C,
        &["us.f1040.ws.eic_b.l2a", "us.f1040.ws.eic_b.l2b"],
    )?;
    sum(
        g,
        "us.f1040.ws.eic_b.l4a",
        "Worksheet B wages",
        C,
        &["us.f1040.ws.eic_step5.l5"],
    )?;
    sum(
        g,
        "us.f1040.ws.eic_b.l4b",
        "Worksheet B earned income",
        C,
        &[
            "us.f1040.ws.eic_b.l1e",
            "us.f1040.ws.eic_b.l2c",
            "us.f1040.ws.eic_b.l3",
            "us.f1040.ws.eic_b.l4a",
        ],
    )?;
    sum(
        g,
        "us.eic.earned_income",
        "Federal EIC earned income",
        C,
        &["us.f1040.ws.eic_b.l4b"],
    )?;
    sum(
        g,
        "us.f1040.ws.eic_b.l6",
        "Worksheet B total earned income",
        C,
        &["us.eic.earned_income"],
    )?;
    sum(
        g,
        "us.f1040.ws.eic_a.l1",
        "Worksheet A earned income",
        C,
        &["us.f1040.ws.eic_step5.l5"],
    )?;
    for (prefix, income, credit, agi, comparison, result) in [
        ("us.f1040.ws.eic_a", "l1", "l2", "l3", "l5", "l6"),
        ("us.f1040.ws.eic_b", "l6", "l7", "l8", "l10", "l11"),
    ] {
        let earned_id = format!("{prefix}.{income}");
        let credit_id = format!("{prefix}.{credit}");
        let agi_id = format!("{prefix}.{agi}");
        let comparison_id = format!("{prefix}.{comparison}");
        sum(g, &agi_id, "Worksheet AGI", C, &["us.f1040.l11b"])?;
        let input = earned_id.clone();
        money(
            g,
            &credit_id,
            "EIC Table earned-income amount",
            "Lookup the published EIC Table",
            C,
            &[&earned_id, "us.filing_status", "us.eic.n_children"],
            move |c| crate::eic_table::lookup(c.get_money(&input), status(c), count(c)),
        )?;
        let input = agi_id.clone();
        node(
            g,
            &comparison_id,
            "EIC Table AGI comparison",
            "Blank below phaseout start; otherwise table at AGI",
            C,
            &[&agi_id, "us.filing_status", "us.eic.n_children"],
            move |c| {
                let row = Params::load().eitc.row(count(c) as u8);
                let start = if status(c) == FilingStatus::Mfj {
                    row.phaseout_start_mfj
                } else {
                    row.phaseout_start_other
                };
                let agi = c.get_money(&input);
                if agi < start {
                    Value::Absent
                } else {
                    Value::Money(crate::eic_table::lookup(agi, status(c), count(c)))
                }
            },
        )?;
        let (credit, comparison) = (credit_id.clone(), comparison_id.clone());
        money(
            g,
            &format!("{prefix}.{result}"),
            "Worksheet EIC",
            "Smaller earned-income and AGI table amounts when AGI comparison applies",
            C,
            &[&credit_id, &comparison_id],
            move |c| {
                let earned = c.get_money(&credit);
                if c.get(&comparison).is_absent() {
                    earned
                } else {
                    earned.min(c.get_money(&comparison))
                }
            },
        )?;
    }
    eligibility(g)?;
    money(
        g,
        "us.eic.credit",
        "Earned income credit",
        "Worksheet B (also equals A with no SE income) if eligible and not opted out",
        C,
        &["us.eic.eligible", "us.f1040.ws.eic_b.l11"],
        |c| {
            if c.get_bool("us.eic.eligible") {
                c.get_money("us.f1040.ws.eic_b.l11")
            } else {
                Money::ZERO
            }
        },
    )?;
    schedule(g, &child_deps)?;
    Ok(())
}

fn eligibility(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.eic.eligible",
        "EIC eligibility",
        "Steps 1-5; enforce SSN, AGI, investment income, child or no-child tests and supported-income boundaries",
        C,
        &[
            "us.filing_status",
            "us.eic.n_children",
            "us.eic.qualifying_children",
            "us.eic.earned_income",
            "us.eic.investment_income",
            "us.f1040.l11b",
            "us.eic.opt_out",
            "us.taxpayer.ssn_valid_for_eic",
            "us.spouse.ssn_valid_for_eic",
            "us.taxpayer.dob",
            "us.spouse.dob",
            "us.taxpayer.date_of_death",
            "us.spouse.date_of_death",
            "us.taxpayer.spouse_date_of_death",
            "us.taxpayer.marital_status_dec31",
            "us.taxpayer.is_qualifying_child_of_another",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.main_home_in_us_over_half_year",
            "us.mfs.separated_spouse_rule",
            "us.f2555.filed",
            "us.eic.prior_disallowance",
            "us.eic.nonresident_alien",
            "us.eic.worksheet1_required",
            "us.eic.clergy_or_church_employee",
            "us.eic.statutory_or_exempt_earnings",
            "us.eic.split_spousal_election",
            "us.eic.community_property",
            "us.eic.prison_or_nonqualified_deferred_pay",
            "us.sch1.l5",
            "us.sch1.l8l",
            "us.f8814.l12",
            "us.f8814.total_l12",
            "us.f4797.l7",
            "us.schf.l34",
            "us.w2.*.box13.statutory",
            "us.person.*.**",
        ],
        |c| {
            if c.get_bool("us.eic.opt_out") {
                return Value::Bool(false);
            }
            // An unanswered child fact could add a qualifying child and so raise the
            // phaseout end; ask unless income is past the three-child limit anyway.
            let unanswered = classify_children(c).1;
            if !unanswered.is_empty() {
                let max = Params::load().eitc.row(3);
                let end = if status(c) == FilingStatus::Mfj {
                    max.phaseout_end_mfj
                } else {
                    max.phaseout_end_other
                };
                let earned = c.get_money("us.eic.earned_income");
                if c.get_money("us.f1040.l11b") < end && earned < end && earned > Money::ZERO {
                    c.emit_error(
                        "Answer the EIC residence and SSN questions for each child who meets the relationship and age tests, or elect out of EIC",
                        unanswered,
                        Some(CHILD.into()),
                    );
                    return Value::Bool(false);
                }
            }
            let row = Params::load().eitc.row(count(c) as u8);
            let end = if status(c) == FilingStatus::Mfj {
                row.phaseout_end_mfj
            } else {
                row.phaseout_end_other
            };
            if c.get_money("us.f1040.l11b") >= end
                || c.get_money("us.eic.earned_income") >= end
                || c.get_money("us.eic.earned_income") <= Money::ZERO
            {
                return Value::Bool(false);
            }
            let mut supported = true;
            for id in [
                "us.eic.worksheet1_required",
                "us.eic.clergy_or_church_employee",
                "us.eic.statutory_or_exempt_earnings",
                "us.eic.split_spousal_election",
                "us.eic.community_property",
                "us.eic.prison_or_nonqualified_deferred_pay",
                "us.eic.nonresident_alien",
            ] {
                if c.get_bool(id) {
                    unsupported(c, id, C);
                    supported = false;
                }
            }
            // Step 2 q.4 (Pub 596 Worksheet 1 cases) and Worksheet B line 2a (farm income).
            for id in [
                "us.sch1.l5",
                "us.sch1.l8l",
                "us.f8814.l12",
                "us.f8814.total_l12",
                "us.schf.l34",
            ] {
                if !c.get_money(id).is_zero() {
                    unsupported(c, id, C);
                    supported = false;
                }
            }
            // Step 2 q.2-3: above the limit, only a Form 4797 filer continues (to Worksheet 1).
            let over_limit = c.get_money("us.eic.investment_income")
                > Params::load().eitc.investment_income_limit;
            if over_limit && !c.get_money("us.f4797.l7").is_zero() {
                unsupported(c, "us.f4797.l7", C);
                supported = false;
            }
            if c.query("us.w2.*.box13.statutory")
                .iter()
                .any(|(_, v)| v.as_bool() == Some(true))
            {
                unsupported(c, "us.w2.*.box13.statutory", C);
                supported = false;
            }
            match c.get_str("us.eic.prior_disallowance") {
                Some("banned_2yr" | "banned_10yr") => return Value::Bool(false),
                Some("8862_required") => {
                    unsupported(c, "us.eic.prior_disallowance", C);
                    supported = false;
                }
                Some("none") | None => {}
                _ => {
                    c.emit_error(
                        "Select a valid EIC disallowance status",
                        vec!["us.eic.prior_disallowance".into()],
                        Some(C.into()),
                    );
                    supported = false;
                }
            }
            if !supported {
                return Value::Bool(false);
            }
            if over_limit || c.get_bool("us.f2555.filed") {
                return Value::Bool(false);
            }
            if !required_bool(c, "us.taxpayer.ssn_valid_for_eic")
                || (status(c) == FilingStatus::Mfj
                    && !required_bool(c, "us.spouse.ssn_valid_for_eic"))
            {
                return Value::Bool(false);
            }
            if status(c) != FilingStatus::Mfj
                && c.get_bool("us.taxpayer.is_qualifying_child_of_another")
            {
                return Value::Bool(false);
            }
            let has_child = c.get_integer("us.eic.qualifying_children") > 0;
            if has_child && count(c) == 0 {
                unsupported(c, "us.person.*.ssn_valid_for_eic", CHILD);
                return Value::Bool(false);
            }
            let separated = status(c) == FilingStatus::Mfs
                || (status(c) == FilingStatus::Hoh
                    && c.get_str("us.taxpayer.marital_status_dec31") == Some("married"));
            if separated && (!has_child || !required_bool(c, "us.mfs.separated_spouse_rule")) {
                return Value::Bool(false);
            }
            if !has_child {
                if !age_test(c, "taxpayer")
                    && !(status(c) == FilingStatus::Mfj && age_test(c, "spouse"))
                {
                    return Value::Bool(false);
                }
                if !required_bool(c, "us.main_home_in_us_over_half_year") {
                    return Value::Bool(false);
                }
                if status(c) != FilingStatus::Mfj
                    && c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                {
                    return Value::Bool(false);
                }
            }
            Value::Bool(true)
        },
    )
}

fn schedule(g: &mut Graph, deps: &[&str]) -> Result<(), GraphError> {
    for index in 0..3 {
        for line in ["3", "4a", "4b", "5", "6"] {
            node(
                g,
                &format!("us.scheic.l{line}.{index}"),
                "Schedule EIC qualifying-child information",
                "First three qualifying children, prioritizing valid SSNs; identity supplied only by the identity layer",
                CHILD,
                deps,
                move |c| {
                    let mut children = children(c);
                    children.sort_by_key(|(_, ssn)| !ssn);
                    let Some((p, _)) = children.get(index) else {
                        return Value::Absent;
                    };
                    let dob = c
                        .get_date(&format!("{p}dob"))
                        .expect("qualified child has date");
                    let young = c.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
                        || (status(c) == FilingStatus::Mfj
                            && c.get_date("us.spouse.dob").is_some_and(|d| dob > d));
                    // Line 3: born after 2006 and younger than you (or spouse) skips lines 4a and 4b.
                    if matches!(line, "4a" | "4b") && dob.year > 2006 && young {
                        return Value::Absent;
                    }
                    match line {
                        "3" => Value::Integer(i64::from(dob.year)),
                        "4a" => Value::Bool(
                            dob.age_on(2025, 12, 31) < Params::load().core.student_age_limit
                                && young
                                && c.get_bool(&format!("{p}is_full_time_student")),
                        ),
                        "4b" => {
                            Value::Bool(c.get_bool(&format!("{p}is_permanently_totally_disabled")))
                        }
                        "5" => Value::Enum(
                            c.get_str(&format!("{p}relationship"))
                                .unwrap_or_default()
                                .into(),
                        ),
                        _ => Value::Integer(
                            if c.get_bool(&format!("{p}residency_birth_death_exception_confirmed"))
                            {
                                12
                            } else {
                                c.get_integer(&format!("{p}months_lived_with_taxpayer"))
                                    .clamp(7, 12)
                            },
                        ),
                    }
                },
            )?;
        }
    }
    Ok(())
}

/// Whether `node` is one of this module's derived nodes. Every EIC diagnostic is emitted
/// by one of them, so a caller can tell EIC diagnostics apart from other rules' diagnostics
/// on the same shared fact (Schedule E, Form 4797, W-2 box 13, a person's relationship).
pub fn is_eic_node(node: &str) -> bool {
    ["us.eic.", "us.scheic.", "us.f1040.ws.eic_"]
        .iter()
        .any(|prefix| node.starts_with(prefix))
}

/// Facts whose interview questions this module registers itself (the generic input pass skips them).
const OWNED: [&str; 15] = [
    "us.taxpayer.ssn_valid_for_eic",
    "us.spouse.ssn_valid_for_eic",
    "us.main_home_in_us_over_half_year",
    "us.mfs.separated_spouse_rule",
    "us.eic.prior_disallowance",
    "us.eic.nonresident_alien",
    "us.eic.worksheet1_required",
    "us.eic.clergy_or_church_employee",
    "us.eic.statutory_or_exempt_earnings",
    "us.eic.split_spousal_election",
    "us.eic.community_property",
    "us.eic.prison_or_nonqualified_deferred_pay",
    "us.eic.include_combat_pay_election",
    "us.eic.include_medicaid_election",
    "us.taxpayer.is_qualifying_child_of_another",
];

pub(super) fn owns_question(id: &str) -> bool {
    OWNED.contains(&id)
}

pub fn interview(r: &mut InterviewRegistry) {
    // Wildcard child reads are intentionally explicit in the interview registry.
    for (id, label, help) in [
        (
            "us.person.*.eic_home_in_us_confirmed",
            "Child lived with you in the U.S. over half the year",
            "Confirm more than half the year in the 50 states or DC, including permitted temporary absences, extended active military duty and birth/death/adoption/foster-placement exceptions. A noncustodial parent cannot use the child for EIC.",
        ),
        (
            "us.person.*.ssn_valid_for_eic",
            "Child has an EIC-valid SSN",
            "Confirm the SSN was issued by the return due date including extensions and is valid for EIC; no SSN value is collected here.",
        ),
        (
            "us.person.*.eic_born_died_without_ssn_confirmed",
            "Child born and died in 2025 without an SSN",
            "Confirm both events occurred in 2025; Schedule EIC requires Died and supporting live-birth records in the filing package.",
        ),
        (
            "us.person.*.is_married",
            "Child married at year end",
            "A married child must meet the dependency requirement or its divorced-parent exception.",
        ),
        (
            "us.person.*.married_dependency_exception_confirmed",
            "Married child meets dependency requirement",
            "You can claim the child as a dependent, or could except for the special rule for divorced or separated parents.",
        ),
        (
            "us.person.*.eic_claim_relinquished",
            "Parent permits another eligible person to claim child",
            "Other person must have higher AGI than every eligible parent; the same child's tax benefits cannot be split except as allowed for divorced or separated parents.",
        ),
    ] {
        r.register_question(
            QuestionDef::new(id, QuestionKind::Bool, "federal", label)
                .with_help(help)
                .with_citation(CHILD)
                .with_condition(|_| true),
        );
    }
    r.register_question(QuestionDef::new("us.eic.prior_disallowance", QuestionKind::Choice, "federal", "EIC disallowance status for 2025")
        .with_help("Determine whether Form 8862 is required or an IRS prohibition covers 2025 under Pub 596 chapter 5; math-only errors and the listed exceptions do not require Form 8862.")
        .with_choices(vec![Choice::new("none", "No current restriction"), Choice::new("8862_required", "Form 8862 required"), Choice::new("banned_2yr", "Two-year prohibition applies"), Choice::new("banned_10yr", "Ten-year prohibition applies")])
        .with_citation(C).with_condition(|_| true));
    for id in OWNED
        .iter()
        .filter(|id| **id != "us.eic.prior_disallowance")
    {
        let help = match *id {
            "us.mfs.separated_spouse_rule" => {
                "Confirm you lived apart from your spouse for the last six months of 2025, or were legally separated under a written agreement/decree and lived apart at year end. A qualifying child must live with you in the U.S. over half the year."
            }
            "us.main_home_in_us_over_half_year" => {
                "Confirm your home AND your spouse's on a joint return were in the 50 states or DC for over half the year, including qualifying extended active military duty."
            }
            "us.eic.worksheet1_required" => {
                "Select for Schedule E, personal-property rentals outside a business, Form 8814, passive income or loss, or Form 4797 amounts included in capital gain. Pub 596 Worksheet 1 is not supported."
            }
            "us.eic.include_combat_pay_election" => {
                "Elect to include all nontaxable combat pay (Form 1040 line 1i, W-2 box 12 code Q) in EIC earned income. It may raise or lower the credit; figure it both ways."
            }
            "us.eic.include_medicaid_election" => {
                "Elect to include the Medicaid waiver payments excluded on Schedule 1 line 8s in EIC earned income."
            }
            "us.eic.split_spousal_election" => {
                "Select if you and your spouse make different combat-pay or Medicaid-waiver elections; per-spouse elections are not supported."
            }
            "us.eic.prison_or_nonqualified_deferred_pay" => {
                "Select if line 1z includes pay for work done while an inmate in a penal institution, which is not earned income for the EIC."
            }
            "us.eic.community_property" => {
                "Select if you are married filing separately or HOH in a community-property state, or a registered domestic partner in NV, WA or CA; the earned-income split is not supported."
            }
            "us.taxpayer.is_qualifying_child_of_another" => {
                "Could you be another person's qualifying child for 2025 (relationship, age, U.S. residence and joint-return tests)? Answer No if that person is not required to file and files only for a refund, or does not file."
            }
            _ => {
                "Answer using EIC Steps 1-5. SSNs must be issued by the return due date including extensions and valid for EIC; no actual SSN is collected. Specialized income and split spousal elections require review."
            }
        };
        let mut q = QuestionDef::new(*id, QuestionKind::Bool, "federal", input_label(id))
            .with_help(help)
            .with_citation(C);
        q = if id.starts_with("us.spouse.") {
            q.with_condition(|g| g.get_value("us.filing_status").as_str() == Some("mfj"))
        } else {
            q.with_condition(|_| true)
        };
        r.register_question(q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eic_node_prefixes_match_exactly_this_modules_nodes() {
        let mut own = Graph::new();
        register(&mut own).unwrap();
        assert!(own.derived_defs().keys().all(|id| is_eic_node(id)));
        let mut full = Graph::new();
        crate::register(&mut full, &mut InterviewRegistry::new()).unwrap();
        let claimed: Vec<_> = full
            .derived_defs()
            .keys()
            .filter(|id| is_eic_node(id))
            .collect();
        assert_eq!(claimed, own.derived_defs().keys().collect::<Vec<_>>());
    }
}
