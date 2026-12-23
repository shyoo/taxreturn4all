use super::*;
use std::collections::BTreeMap;
const C: &str = "Pub 501 (2025) pp.5-23, filing status and qualifying child/relative tests; i1040 (2025) pp.17-20";

#[derive(Default)]
struct Counts {
    ctc: i64,
    odc: i64,
    dependents: i64,
    hoh: bool,
    hoh_parent_home: bool,
    hoh_child: bool,
    qss: bool,
    /// People who can be the qualifying person for head of household, by `us.person.N`
    /// index: `true` for a qualifying child, `false` for a qualifying relative.
    hoh_people: BTreeMap<usize, bool>,
    /// Dependents section checkboxes per `us.person.N` index: rows (5)(a), (5)(b), (6), (7).
    rows: BTreeMap<usize, [bool; 6]>,
}
/// Form 1040 (2025) p.1 Dependents section checkbox suffixes, in `Counts::rows` order.
const ROW_BOXES: [&str; 6] = ["lived", "us", "student", "disabled", "ctc", "odc"];
/// i1040gi (2025) p.17 (row (5)(a), row (6)), p.18 (row (7) child tax credit), p.20 (row (7)
/// credit for other dependents) and p.41 (row (5)(b): lived with you in the United States).
const ROWS: &str = "Form 1040 (2025) p.1 Dependents; i1040gi (2025) pp.17-18, 20, 41";
fn people(c: &EvalContext) -> Counts {
    let mut out = Counts::default();
    if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
        || (status(c) == FilingStatus::Mfj && c.get_bool("us.spouse.can_be_claimed_as_dependent"))
    {
        return out;
    }
    for (id, _) in c.query("us.person.*.relationship") {
        let prefix = id.trim_end_matches("relationship");
        let s = |field: &str| c.get_str(&format!("{prefix}{field}"));
        let b = |field: &str| c.get_bool(&format!("{prefix}{field}"));
        let n = |field: &str| c.get_integer(&format!("{prefix}{field}"));
        let m = |field: &str| c.get_money(&format!("{prefix}{field}"));
        if b("custodial_parent_released_claim") || b("multiple_support_agreement") {
            unsupported(c, id, C);
            continue;
        }
        let citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien" | "canada_mexico_resident")
        );
        let joint = !b("files_joint_return") || b("joint_return_filed_only_for_refund");
        if b("has_competing_claim") {
            if c.get(&format!("{prefix}taxpayer_is_parent")).is_absent()
                || c.get(&format!("{prefix}other_claimant_is_parent"))
                    .is_absent()
            {
                c.emit_error(
                    "Competing dependent claims require parent and residence comparison facts",
                    vec![id.into()],
                    Some(C.into()),
                );
                continue;
            }
            let ours = c.get_money("us.f1040.l11a");
            let wins = match (b("taxpayer_is_parent"), b("other_claimant_is_parent")) {
                (true, false) => true,
                (true, true) => {
                    n("nights_with_taxpayer") > n("nights_with_other_parent")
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
        let Some(dob) = c.get_date(&format!("{prefix}dob")) else {
            c.emit_error(
                "Dependent date of birth is required",
                vec![format!("{prefix}dob")],
                Some(C.into()),
            );
            continue;
        };
        let age = dob.age_on(2025, 12, 31);
        let residency = if let Some(value) = c
            .get(&format!("{prefix}lived_with_taxpayer_more_than_half_year"))
            .as_bool()
        {
            value
        } else if b("residency_birth_death_exception_confirmed") {
            true
        } else if n("months_lived_with_taxpayer") == 6
            || (dob.year == 2025 && n("months_lived_with_taxpayer") <= 6)
        {
            unsupported(
                c,
                &format!("{prefix}residency_birth_death_exception_confirmed"),
                C,
            );
            continue;
        } else {
            n("months_lived_with_taxpayer") > 6
        };
        let p = &Params::load().core;
        let child = matches!(
            s("relationship"),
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
        );
        let younger = c.get_date("us.taxpayer.dob").is_some_and(|d| dob > d)
            || (status(c) == FilingStatus::Mfj
                && c.get_date("us.spouse.dob").is_some_and(|d| dob > d));
        let age_test = b("is_permanently_totally_disabled")
            || (younger
                && (age < p.child_age_limit
                    || (age < p.student_age_limit && b("is_full_time_student"))));
        let qc = child
            && age_test
            && residency
            && !b("provided_over_half_own_support")
            && citizen
            && joint;
        let related = matches!(
            s("relationship"),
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
                    | "parent"
                    | "grandparent"
                    | "aunt"
                    | "uncle"
                    | "in_law"
            )
        );
        let qr = !qc
            && !b("is_qc_of_other_taxpayer")
            && (related
                || (n("months_lived_with_taxpayer") == 12 && b("household_relationship_is_legal")))
            && m("gross_income") < p.dependent_gross_income_limit
            && b("taxpayer_provided_over_half_support")
            && citizen
            && joint;
        if !qc && !qr {
            continue;
        }
        out.dependents += 1;
        let credit_citizen = matches!(
            s("citizenship"),
            Some("us_citizen" | "us_national" | "us_resident_alien")
        );
        let ctc = qc && age < p.ctc_age_limit && b("ssn_valid_for_employment") && credit_citizen;
        let odc = !ctc && credit_citizen && b("has_valid_tin");
        if ctc {
            out.ctc += 1;
        } else if odc {
            out.odc += 1;
        }
        if let Some(index) = prefix
            .strip_prefix("us.person.")
            .and_then(|rest| rest.trim_end_matches('.').parse::<usize>().ok())
        {
            out.rows.insert(
                index,
                [
                    residency,
                    residency && b("eic_home_in_us_confirmed"),
                    b("is_full_time_student"),
                    b("is_permanently_totally_disabled"),
                    ctc,
                    odc,
                ],
            );
        }
        let cohabiting_hoh = (qc || (qr && related)) && residency;
        let parent_home_hoh = (qc || (qr && related))
            && s("relationship") == Some("parent")
            && b("taxpayer_paid_over_half_parent_home");
        let hoh_person = cohabiting_hoh || parent_home_hoh;
        out.hoh |= cohabiting_hoh;
        out.hoh_parent_home |= parent_home_hoh;
        if hoh_person
            && let Some(index) = prefix
                .strip_prefix("us.person.")
                .and_then(|rest| rest.trim_end_matches('.').parse::<usize>().ok())
        {
            out.hoh_people.insert(index, qc);
        }
        out.hoh_child |= qc
            && matches!(
                s("relationship"),
                Some("son" | "daughter" | "stepchild" | "foster_child")
            );
        out.qss |= matches!(s("relationship"), Some("son" | "daughter" | "stepchild"))
            && n("months_lived_with_taxpayer") == 12;
    }
    out
}
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.dependent_taxpayer_test",
        "Taxpayer can be claimed by another person",
        "Taxpayer claimable, or spouse claimable on a joint return",
        C,
        &[
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
        ],
        |c| {
            Value::Bool(
                c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                    || (status(c) == FilingStatus::Mfj
                        && c.get_bool("us.spouse.can_be_claimed_as_dependent")),
            )
        },
    )?;
    let deps = [
        "us.filing_status",
        "us.taxpayer.can_be_claimed_as_dependent",
        "us.spouse.can_be_claimed_as_dependent",
        "us.taxpayer.dob",
        "us.spouse.dob",
        "us.f1040.l11a",
        "us.person.*.**",
    ];
    for (id, label, which) in [
        ("us.dependents.ctc_count", "Qualifying children under 17", 0),
        (
            "us.dependents.odc_count",
            "Other credit eligible dependents",
            1,
        ),
        ("us.dependents.count", "Dependents", 2),
    ] {
        node(
            g,
            id,
            label,
            "Count people satisfying Pub 501 and Schedule 8812 eligibility tests",
            C,
            &deps,
            move |c| {
                let p = people(c);
                Value::Integer(match which {
                    0 => p.ctc,
                    1 => p.odc,
                    _ => p.dependents,
                })
            },
        )?;
    }
    for index in 0..4 {
        for (column, suffix) in ROW_BOXES.iter().enumerate() {
            node(
                g,
                &format!("us.f1040.l0.dependent.{index}.{suffix}"),
                "Dependents section checkbox",
                "Checked for a dependent who meets the row's test",
                ROWS,
                &deps,
                move |c| Value::Bool(people(c).rows.get(&index).is_some_and(|row| row[column])),
            )?;
        }
    }
    // Read by California's FTB 3532 Part III, which names one of these people. The order is
    // the `us.person.N` index; "qc" marks a qualifying child, "qr" a qualifying relative.
    node(
        g,
        "us.hoh.qualifying_people",
        "People who can qualify the filer for head of household",
        "Comma-separated N:qc or N:qr for each us.person.N passing the HOH qualifying-person tests",
        C,
        &deps,
        |c| {
            Value::Text(
                people(c)
                    .hoh_people
                    .iter()
                    .map(|(index, qc)| format!("{index}:{}", if *qc { "qc" } else { "qr" }))
                    .collect::<Vec<_>>()
                    .join(","),
            )
        },
    )?;
    let mut all = deps.to_vec();
    all.extend([
        "us.taxpayer.marital_status_dec31",
        "us.taxpayer.paid_over_half_home_costs",
        "us.taxpayer.spouse_lived_in_home_last_6_months",
        "us.taxpayer.spouse_date_of_death",
        "us.taxpayer.remarried_before_end_of_year",
        "us.taxpayer.qualified_mfj_in_death_year",
    ]);
    for (id, selected) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        node(
            g,
            &format!("us.status.qualifies_{id}"),
            "Filing status qualification",
            "Pub 501 marital status, household costs, qualifying-person and surviving-spouse tests",
            C,
            &all,
            move |c| Value::Bool(qualifies(c, selected)),
        )?;
    }
    node(
        g,
        "us.status.valid",
        "Selected filing status eligibility",
        "Validate selected filing status using household, marital and dependent facts",
        C,
        &all,
        |c| {
            let selected = status(c);
            let Some(_) = c.get_str("us.taxpayer.marital_status_dec31") else {
                c.emit_error(
                    "Marital status at year end is required to validate filing status",
                    vec!["us.taxpayer.marital_status_dec31".into()],
                    Some(C.into()),
                );
                return Value::Bool(false);
            };
            let valid = qualifies(c, selected);
            if !valid {
                c.emit_error(
                    "Selected filing status does not meet the supplied eligibility facts",
                    vec!["us.filing_status".into()],
                    Some(C.into()),
                );
            }
            Value::Bool(valid)
        },
    )
}

fn qualifies(c: &EvalContext, selected: FilingStatus) -> bool {
    let Some(marital) = c.get_str("us.taxpayer.marital_status_dec31") else {
        return false;
    };
    let p = people(c);
    let married = marital == "married";
    let death = c.get_date("us.taxpayer.spouse_date_of_death");
    let remarry = c.get_bool("us.taxpayer.remarried_before_end_of_year");
    let death_year = death.is_some_and(|d| d.year == 2025) && !remarry;
    let home = c.get_bool("us.taxpayer.paid_over_half_home_costs");
    match selected {
        FilingStatus::Single => !married && !death_year,
        FilingStatus::Mfj | FilingStatus::Mfs => married || death_year,
        FilingStatus::Hoh => {
            ((!married && !death_year) && ((home && p.hoh) || p.hoh_parent_home))
                || (married
                    && p.hoh_child
                    && !c.get_bool("us.taxpayer.spouse_lived_in_home_last_6_months")
                    && home)
        }
        FilingStatus::Qss => {
            !married
                && !remarry
                && death.is_some_and(|d| matches!(d.year, 2023 | 2024))
                && c.get_bool("us.taxpayer.qualified_mfj_in_death_year")
                && home
                && p.qss
        }
    }
}
