//! TY2026 filing status validation and dependent / qualifying-person aggregation.

use super::{anniversary_age_at_year_end, bool_node, int_node, person_death_date, status};
use crate::{Params, TAX_YEAR};
use std::collections::BTreeSet;
use t4a_graph::{Date, EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;

const CITE_DEP: &str =
    "irs.rp-25-32.2025 §§ 4.05, 4.23; congress.usc26.2026 §§ 24(c)(1), 152; irs.p501.2025, Table 5";
const CITE_FS: &str = "congress.usc26.2026 §§ 2, 7703; irs.f1040.2025, p. 1; irs.p501.2025";

const CHILD_RELATIONSHIPS: &[&str] = &[
    "son",
    "daughter",
    "stepchild",
    "foster_child",
    "adopted_child",
    "brother",
    "sister",
    "half_brother",
    "half_sister",
    "stepbrother",
    "stepsister",
    "grandchild",
    "niece_nephew",
    "descendant",
];

/// Returns sorted person indices present under `us.person.<n>.*`.
pub fn person_indices(c: &EvalContext) -> Vec<usize> {
    let mut indices = BTreeSet::new();
    for (id, _) in c.query("us.person.*.*") {
        if let Some(idx) = id.split('.').nth(2).and_then(|s| s.parse::<usize>().ok()) {
            indices.insert(idx);
        }
    }
    indices.into_iter().collect()
}

fn is_qc_relationship(rel: &str) -> bool {
    CHILD_RELATIONSHIPS.contains(&rel.trim().to_ascii_lowercase().as_str())
}

fn is_us_citizen_or_resident(c: &EvalContext, prefix: &str, allow_can_mex: bool) -> bool {
    let cit = c
        .get_str(&format!("{prefix}.citizenship"))
        .unwrap_or("us_citizen")
        .trim()
        .to_ascii_lowercase();
    matches!(
        cit.as_str(),
        "us_citizen" | "us_resident" | "us_national" | "citizen" | "resident"
    ) || (allow_can_mex && matches!(cit.as_str(), "canada" | "mexico" | "canada_mexico"))
}

fn person_lived_over_half_year(
    c: &EvalContext,
    prefix: &str,
    dob: Date,
    death: Option<Date>,
) -> bool {
    if c.get_bool(&format!("{prefix}.lived_with_taxpayer_more_than_half_year"))
        || c.get_bool(&format!("{prefix}.lived_with_taxpayer_all_year"))
    {
        return true;
    }
    let months = c.get_integer(&format!("{prefix}.months_lived_with_taxpayer"));
    if months > 6 {
        return true;
    }
    // Born or died during the tax year and lived with taxpayer while alive.
    (dob.year == TAX_YEAR || death.is_some_and(|d| d.year == TAX_YEAR)) && months > 0
}

fn fails_joint_return_test(c: &EvalContext, prefix: &str) -> bool {
    c.get_bool(&format!("{prefix}.files_joint_return"))
        && !c.get_bool(&format!("{prefix}.joint_return_filed_only_for_refund"))
}

/// Evaluates whether `us.person.{idx}` is a qualifying child under IRC § 152(c) (ignoring citizenship/TIN).
pub fn is_qualifying_child_core(c: &EvalContext, idx: usize) -> Option<(i32, Date, Option<Date>)> {
    let p = Params::load();
    let prefix = format!("us.person.{idx}");
    let dob = c.get_date(&format!("{prefix}.dob"))?;
    let death = c.get_date(&format!("{prefix}.date_of_death"));
    let rel = c.get_str(&format!("{prefix}.relationship")).unwrap_or("");
    if !is_qc_relationship(rel) {
        return None;
    }
    if fails_joint_return_test(c, &prefix) {
        return None;
    }
    if c.get_bool(&format!("{prefix}.provided_over_half_own_support")) {
        return None;
    }
    if !person_lived_over_half_year(c, &prefix, dob, death) {
        return None;
    }
    let age = anniversary_age_at_year_end(dob, death);
    let disabled = c.get_bool(&format!("{prefix}.is_permanently_disabled"));
    let student = c.get_bool(&format!("{prefix}.is_full_time_student"));
    let age_ok = disabled
        || age < p.dependents.child_age_limit
        || (student && age < p.dependents.student_age_limit);
    if !age_ok {
        return None;
    }
    Some((age, dob, death))
}

/// Evaluates whether `us.person.{idx}` is a qualifying relative under IRC § 152(d).
pub fn is_qualifying_relative(c: &EvalContext, idx: usize) -> bool {
    if is_qualifying_child_core(c, idx).is_some() {
        return false;
    }
    let p = Params::load();
    let prefix = format!("us.person.{idx}");
    if fails_joint_return_test(c, &prefix) {
        return false;
    }
    if !is_us_citizen_or_resident(c, &prefix, true) {
        return false;
    }
    let gi = c.get_money(&format!("{prefix}.gross_income"));
    if gi >= p.dependents.qualifying_relative_gross_income_limit {
        return false;
    }
    let support_id = format!("{prefix}.taxpayer_provided_over_half_support");
    if !c.get_bool(&support_id) {
        return false;
    }
    true
}

fn is_valid_tin(c: &EvalContext, prefix: &str) -> bool {
    c.get_bool(&format!("{prefix}.has_valid_tin"))
        || c.get_bool(&format!("{prefix}.ssn_valid_for_employment"))
}

/// Registers filing-status checks and dependent counts (`ctc_count`, `odc_count`, `eic.qualifying_children`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.filing_status", "Filing status"),
        ("us.taxpayer.dob", "Taxpayer date of birth"),
        ("us.taxpayer.date_of_death", "Taxpayer date of death"),
        ("us.taxpayer.spouse_date_of_death", "Spouse date of death"),
        ("us.taxpayer.is_blind", "Taxpayer blind on last day of year"),
        (
            "us.taxpayer.ssn_valid_for_employment",
            "Taxpayer valid SSN for employment",
        ),
        (
            "us.taxpayer.ssn_valid_for_eic",
            "Taxpayer valid SSN for EIC",
        ),
        ("us.taxpayer.has_valid_tin", "Taxpayer valid TIN"),
        (
            "us.taxpayer.can_be_claimed_as_dependent",
            "Taxpayer can be claimed as dependent",
        ),
        (
            "us.taxpayer.is_qualifying_child_of_another",
            "Taxpayer qualifying child of another",
        ),
        (
            "us.taxpayer.is_dual_status",
            "Taxpayer dual-status or nonresident alien",
        ),
        (
            "us.taxpayer.is_full_time_student",
            "Taxpayer full-time student",
        ),
        (
            "us.taxpayer.is_student_5_months",
            "Taxpayer full-time student (5 months)",
        ),
        (
            "us.taxpayer.marital_status_dec31",
            "Taxpayer marital status on Dec 31",
        ),
        (
            "us.taxpayer.qualifying_widow_spouse_died_year",
            "Year spouse died for QSS",
        ),
        ("us.spouse.dob", "Spouse date of birth"),
        ("us.spouse.date_of_death", "Spouse date of death"),
        ("us.spouse.is_blind", "Spouse blind on last day of year"),
        (
            "us.spouse.ssn_valid_for_employment",
            "Spouse valid SSN for employment",
        ),
        ("us.spouse.ssn_valid_for_eic", "Spouse valid SSN for EIC"),
        ("us.spouse.has_valid_tin", "Spouse valid TIN"),
        (
            "us.spouse.can_be_claimed_as_dependent",
            "Spouse can be claimed as dependent",
        ),
        (
            "us.spouse.is_qualifying_child_of_another",
            "Spouse qualifying child of another",
        ),
        ("us.spouse.is_full_time_student", "Spouse full-time student"),
        (
            "us.spouse.is_student_5_months",
            "Spouse full-time student (5 months)",
        ),
        (
            "us.spouse.itemizes_separate",
            "MFS spouse itemizes deductions",
        ),
        (
            "us.spouse.lived_apart_all_year",
            "Spouses lived apart all year",
        ),
        (
            "us.married.lived_apart_all_year",
            "Married couple lived apart all year",
        ),
        (
            "us.mfs.lived_apart_last_6_months",
            "MFS lived apart last 6 months",
        ),
        (
            "us.mfs.separated_spouse_rule",
            "IRC § 7703(b) considered unmarried rule",
        ),
        (
            "us.hoh.paid_over_half_home_cost",
            "HOH paid over half cost of keeping up home",
        ),
        (
            "us.qss.paid_over_half_home_cost",
            "QSS paid over half cost of keeping up home",
        ),
        (
            "us.qss.did_not_remarry",
            "QSS did not remarry before end of year",
        ),
        ("us.qss.spouse_died_year", "Year spouse died for QSS"),
        ("us.person.*.dob", "Person date of birth"),
        ("us.person.*.date_of_death", "Person date of death"),
        (
            "us.person.*.relationship",
            "Person relationship to taxpayer",
        ),
        (
            "us.person.*.months_lived_with_taxpayer",
            "Months lived with taxpayer",
        ),
        (
            "us.person.*.lived_with_taxpayer_more_than_half_year",
            "Lived with taxpayer > 6 months",
        ),
        (
            "us.person.*.lived_with_taxpayer_all_year",
            "Lived with taxpayer all year",
        ),
        (
            "us.person.*.is_full_time_student",
            "Person full-time student",
        ),
        (
            "us.person.*.is_permanently_disabled",
            "Person permanently and totally disabled",
        ),
        ("us.person.*.gross_income", "Person gross income"),
        (
            "us.person.*.provided_over_half_own_support",
            "Person provided over half own support",
        ),
        (
            "us.person.*.taxpayer_provided_over_half_support",
            "Taxpayer provided over half person support",
        ),
        (
            "us.person.*.files_joint_return",
            "Person filed joint return",
        ),
        (
            "us.person.*.joint_return_filed_only_for_refund",
            "Person joint return only for refund",
        ),
        (
            "us.person.*.ssn_valid_for_employment",
            "Person SSN valid for employment",
        ),
        ("us.person.*.ssn_valid_for_eic", "Person SSN valid for EIC"),
        ("us.person.*.has_valid_tin", "Person has valid TIN"),
        (
            "us.person.*.citizenship",
            "Person citizenship/residency status",
        ),
        (
            "us.person.*.eic_home_in_us_confirmed",
            "Person main home in U.S. > 6 months",
        ),
        (
            "us.person.*.child_for_care_or_hoh_only",
            "Non-dependent qualifying child for HOH/EIC",
        ),
        ("us.person.*.is_dependent", "Explicit dependent indicator"),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    bool_node(
        g,
        "us.filing_status.valid",
        "Filing status validation",
        "Validates marital status and QSS spouse death year (`2024` or `2025` for TY2026)",
        CITE_FS,
        &[
            "us.filing_status",
            "us.taxpayer.marital_status_dec31",
            "us.qss.spouse_died_year",
            "us.taxpayer.qualifying_widow_spouse_died_year",
        ],
        |c| {
            let fs = status(c);
            let marital = c
                .get_str("us.taxpayer.marital_status_dec31")
                .map(|s| s.trim().to_ascii_lowercase());
            if let Some(m) = marital.as_deref() {
                let married = matches!(m, "married" | "married_dec31");
                if matches!(fs, FilingStatus::Mfj | FilingStatus::Mfs) && !married {
                    c.emit_error(
                        "Married filing status requires married status on December 31",
                        vec!["us.filing_status".into()],
                        Some(CITE_FS.into()),
                    );
                    return false;
                }
                if fs == FilingStatus::Single
                    && married
                    && !c.get_bool("us.mfs.separated_spouse_rule")
                {
                    c.emit_error(
                        "Married taxpayers generally cannot file Single unless considered unmarried",
                        vec!["us.filing_status".into()],
                        Some(CITE_FS.into()),
                    );
                    return false;
                }
            }
            if fs == FilingStatus::Qss {
                let died = c
                    .get_integer("us.qss.spouse_died_year")
                    .max(c.get_integer("us.taxpayer.qualifying_widow_spouse_died_year"));
                if died != 0 && !matches!(died, 2024 | 2025) {
                    c.emit_error(
                        "Qualifying Surviving Spouse for TY2026 requires spouse died in 2024 or 2025",
                        vec!["us.qss.spouse_died_year".into()],
                        Some(CITE_FS.into()),
                    );
                    return false;
                }
            }
            true
        },
    )?;

    int_node(
        g,
        "us.dependents.ctc_count",
        "Qualifying children for Child Tax Credit",
        "Under age 17 at TY2026 end (dob >= 2010-01-01 per Rev. Rul. 2003-72) with valid employment SSN and US citizenship/residency",
        CITE_DEP,
        &["us.person.*.*", "us.filing_status"],
        |c| {
            let p = Params::load();
            person_indices(c)
                .into_iter()
                .filter(|&idx| {
                    let prefix = format!("us.person.{idx}");
                    if c.get_bool(&format!("{prefix}.child_for_care_or_hoh_only")) {
                        return false;
                    }
                    let Some((age, _dob, _death)) = is_qualifying_child_core(c, idx) else {
                        return false;
                    };
                    age < p.child_tax_credit.qualifying_child_under_age
                        && is_us_citizen_or_resident(c, &prefix, false)
                        && c.get_bool(&format!("{prefix}.ssn_valid_for_employment"))
                })
                .count() as i64
        },
    )?;

    int_node(
        g,
        "us.dependents.odc_count",
        "Qualifying dependents for Credit for Other Dependents",
        "Dependents not qualifying for CTC who possess a valid TIN (`<= $5,300` QR gross income)",
        CITE_DEP,
        &["us.person.*.*"],
        |c| {
            let p = Params::load();
            person_indices(c)
                .into_iter()
                .filter(|&idx| {
                    let prefix = format!("us.person.{idx}");
                    if c.get_bool(&format!("{prefix}.child_for_care_or_hoh_only")) {
                        return false;
                    }
                    if let Some((age, _, _)) = is_qualifying_child_core(c, idx) {
                        let ctc_ok = age < p.child_tax_credit.qualifying_child_under_age
                            && is_us_citizen_or_resident(c, &prefix, false)
                            && c.get_bool(&format!("{prefix}.ssn_valid_for_employment"));
                        return !ctc_ok
                            && is_us_citizen_or_resident(c, &prefix, true)
                            && is_valid_tin(c, &prefix);
                    }
                    is_qualifying_relative(c, idx) && is_valid_tin(c, &prefix)
                })
                .count() as i64
        },
    )?;

    int_node(
        g,
        "us.dependents.total",
        "Total claimed dependents",
        "Total qualifying children and qualifying relatives claimed on Form 1040",
        CITE_DEP,
        &["us.person.*.*"],
        |c| {
            person_indices(c)
                .into_iter()
                .filter(|&idx| {
                    let prefix = format!("us.person.{idx}");
                    if c.get_bool(&format!("{prefix}.child_for_care_or_hoh_only")) {
                        return false;
                    }
                    is_qualifying_child_core(c, idx)
                        .is_some_and(|_| is_us_citizen_or_resident(c, &prefix, true))
                        || is_qualifying_relative(c, idx)
                })
                .count() as i64
        },
    )?;

    int_node(
        g,
        "us.eic.qualifying_children",
        "EITC qualifying children",
        "Count of qualifying children meeting IRC § 32(c)(3) relationship, age, residency, and SSN rules",
        "irs.rp-25-32.2025 § 4.06; congress.usc26.2026 § 32(c)(3)",
        &["us.person.*.*"],
        |c| {
            person_indices(c)
                .into_iter()
                .filter(|&idx| {
                    let prefix = format!("us.person.{idx}");
                    let Some(_qc) = is_qualifying_child_core(c, idx) else {
                        return false;
                    };
                    let valid_ssn = c.get_bool(&format!("{prefix}.ssn_valid_for_eic"))
                        || c.get_bool(&format!("{prefix}.ssn_valid_for_employment"));
                    let eic_us_home = c.get(&format!("{prefix}.eic_home_in_us_confirmed"));
                    let home_ok = eic_us_home.as_bool().unwrap_or(true);
                    valid_ssn && home_ok
                })
                .count() as i64
        },
    )?;

    int_node(
        g,
        "us.eic.n_children",
        "EITC qualifying child count alias",
        "Alias for us.eic.qualifying_children",
        "congress.usc26.2026 § 32(c)(3)",
        &["us.eic.qualifying_children"],
        |c| c.get_integer("us.eic.qualifying_children"),
    )?;

    // Also keep date_of_death referenced cleanly for decedent validation.
    bool_node(
        g,
        "us.taxpayer.is_decedent",
        "Taxpayer died in 2026",
        "True if taxpayer date_of_death is in 2026",
        CITE_FS,
        &["us.taxpayer.date_of_death"],
        |c| person_death_date(c, "taxpayer").is_some_and(|d| d.year == TAX_YEAR),
    )?;

    Ok(())
}
