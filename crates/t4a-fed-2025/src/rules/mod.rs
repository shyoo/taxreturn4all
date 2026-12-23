//! Cited TY2025 federal graph. Unimplemented upstream forms remain explicit boundaries.
use crate::{FilingStatus, Params};
use std::collections::BTreeSet;
use t4a_graph::{Citation, DerivedNodeDef, EvalContext, Graph, GraphError, Value};
use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind, RepeatGroupDef};
use t4a_money::{Money, Rate};

mod capital;
mod document_fields;
mod documents;
mod eic;
pub use eic::is_eic_node;
mod f1040;
mod f1040es;
mod f1116;
mod f2210;
mod f2441;
mod f2555;
mod f4562;
mod f461;
mod f4797;
mod f5695;
mod f6251;
mod f7206;
mod f8283;
mod f8615;
mod f8812;
mod f8814;
mod f8829;
mod f8839;
mod f8863;
mod f8880;
mod f8889;
mod f8959;
mod f8960;
mod f8962;
mod f8995;
mod f8995a;
mod fbar;
mod filing_status;
mod foreign_tax_credit;
mod interview_catalog;
mod k1;
mod retirement;
mod sch1;
mod sch1a;
mod sch2;
mod sch3;
mod scha;
mod schb;
mod schc;
mod sche;
mod schh;
mod schse;
mod ss_benefits;
mod standard_deduction;

pub fn register(graph: &mut Graph, interview: &mut InterviewRegistry) -> Result<(), GraphError> {
    graph.register_batch(|graph| {
        retirement::register(graph)?;
        documents::register(graph)?;
        eic::register(graph)?;
        fbar::register(graph)?;
        schb::register(graph)?;
        ss_benefits::register(graph)?;
        f8889::register(graph)?;
        filing_status::register(graph)?;
        f4797::register(graph)?;
        capital::register(graph)?;
        f8283::register(graph)?;
        scha::register(graph)?;
        f4562::register(graph)?;
        k1::register(graph)?;
        sche::register(graph)?;
        foreign_tax_credit::register(graph)?;
        f461::register(graph)?;
        sch1::register(graph)?;
        standard_deduction::register(graph)?;
        sch1a::register(graph)?;
        crate::tax_computation::register(graph)?;
        f1040::register(graph)?;
        schh::register(graph)?;
        sch2::register(graph)?;
        sch3::register(graph)?;
        f2441::register(graph)?;
        f8863::register(graph)?;
        f8812::register(graph)?;
        f8880::register(graph)?;
        f8959::register(graph)?;
        f8960::register(graph)?;
        f8962::register(graph)?;
        f6251::register(graph)?;
        f1116::register(graph)?;
        f2555::register(graph)?;
        f5695::register(graph)?;
        f8615::register(graph)?;
        f8814::register(graph)?;
        f8839::register(graph)?;
        f8829::register(graph)?;
        schc::register(graph)?;
        schse::register(graph)?;
        f7206::register(graph)?;
        f8995::register(graph)?;
        f8995a::register(graph)?;
        f2210::register(graph)?;
        f1040es::register(graph)?;
        Ok(())
    })?;
    // Every externally supplied dependency has interview metadata, including repeatable
    // document/person patterns. No identity or account-number facts are needed for computation.
    interview.add_section("federal", "Federal return facts");
    let mut inputs: BTreeSet<_> = graph
        .derived_defs()
        .values()
        .flat_map(|d| {
            d.dependencies
                .iter()
                .map(|id| (id.clone(), d.citations[0].text.clone()))
        })
        .filter(|(id, _)| !graph.derived_defs().contains_key(id))
        .collect();
    inputs.retain(|(id, _)| !id.ends_with("**"));
    let document_fields = document_fields::fields();
    for (id, _, _, cite) in &document_fields {
        inputs.insert((id.clone(), cite.clone()));
    }
    for field in [
        "relationship",
        "dob",
        "citizenship",
        "months_lived_with_taxpayer",
        "is_full_time_student",
        "is_permanently_totally_disabled",
        "provided_over_half_own_support",
        "taxpayer_provided_over_half_support",
        "gross_income",
        "files_joint_return",
        "joint_return_filed_only_for_refund",
        "ssn_valid_for_employment",
        "has_valid_tin",
        "custodial_parent_released_claim",
        "has_competing_claim",
        "multiple_support_agreement",
        "is_qc_of_other_taxpayer",
        "household_relationship_is_legal",
        "taxpayer_paid_over_half_parent_home",
        "taxpayer_is_parent",
        "other_claimant_is_parent",
        "nights_with_taxpayer",
        "nights_with_other_parent",
        "other_claimant_agi",
        "parent_can_claim",
        "max_eligible_parent_agi",
        "other_parent_claims",
        "lived_with_taxpayer_more_than_half_year",
        "residency_birth_death_exception_confirmed",
    ] {
        inputs.insert((
            format!("us.person.*.{field}"),
            "Pub 501 (2025) pp.11-22; i1040 (2025) pp.17-20".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    for (id, cite) in inputs {
        if id.starts_with("us.foreign_tax.")
            || id.starts_with("us.f1116.")
            || id.starts_with("us.k1.")
            || id.starts_with("us.f8962.")
            || id.starts_with("us.1095a.")
            || id.starts_with("us.f4797.")
            || id.starts_with("us.f8829.")
            || id.starts_with("us.f461.")
            || id.starts_with("us.schh.")
            || id.starts_with("us.f2555.")
            || id.starts_with("us.f5695.")
            || id.starts_with("us.f8615.")
            || id.starts_with("us.f8814.")
            || id.starts_with("us.f8839.")
            || id.starts_with("us.capital.property1250.")
            || id == "us.capital.f4797_gain"
            || id.contains(".foreign_tax.")
            || id.starts_with("us.1099-b.")
            || id.starts_with("us.capital_sales.")
            || id == "us.capital_loss.prior.**"
            || eic::owns_question(&id)
            || fbar::owns_question(&id)
            || id.starts_with("us.rental.")
            || id.starts_with("us.sche.")
            || id.starts_with("us.f8582.")
            || id.starts_with("us.f4562.")
        {
            continue;
        }
        if !seen.insert(id.clone()) {
            continue;
        }
        let document = document_fields.iter().find(|(fact, _, _, _)| fact == &id);
        let kind = document.map_or_else(|| input_kind(&id), |(_, kind, _, _)| *kind);
        let label = document.map_or_else(|| input_label(&id), |(_, _, label, _)| label.clone());
        if !id.contains('*') {
            graph.register_input(&id, &label);
        }
        let mut q = QuestionDef::new(&id, kind, "federal", &label)
            .with_help(input_help(&id, &label))
            .with_citation(cite)
            .with_condition(|_| true);
        if id == "us.filing_status" {
            q = q.with_required(true).with_choices(vec![
                Choice::new("single", "Single"),
                Choice::new("mfj", "Married filing jointly"),
                Choice::new("mfs", "Married filing separately"),
                Choice::new("hoh", "Head of household"),
                Choice::new("qss", "Qualifying surviving spouse"),
            ]);
        } else if id == "us.taxpayer.marital_status_dec31" {
            // The filing-status rules distinguish only "married"; other values are unmarried.
            q = q
                .with_choices(vec![
                    Choice::new("married", "Married"),
                    Choice::new("unmarried", "Unmarried or legally separated"),
                ])
                .with_help("Pub 501 (2025) p.6: you are unmarried for the whole year if on December 31 you were unmarried, divorced under a final decree, or legally separated under a divorce or separate maintenance decree. If your spouse died in 2025, you are considered married.")
                .with_citation("Pub 501 (2025) p.6, Marital Status");
        } else if id.ends_with(".coverage") {
            q = q.with_choices(vec![
                Choice::new("none", "No eligible coverage"),
                Choice::new("self_only", "Self-only HDHP"),
                Choice::new("family", "Family HDHP"),
            ]);
        } else if id.ends_with(".owner") {
            q = q.with_choices(vec![
                Choice::new("taxpayer", "Taxpayer"),
                Choice::new("spouse", "Spouse"),
            ]);
        } else if id.starts_with("us.spouse.") {
            q = q.with_condition(|g| {
                matches!(
                    g.get_value("us.filing_status").as_str(),
                    Some("mfj" | "mfs")
                )
            });
        } else if id == "us.scha.mortgage.average_method" {
            q = q.with_choices(vec![
                Choice::new("first_last", "First and last balance"),
                Choice::new("interest_rate", "Interest divided by annual rate"),
            ]);
        } else if id == "us.scha.mortgage.average_vintage" {
            q = q.with_choices(vec![
                Choice::new("grandfathered", "Grandfathered debt"),
                Choice::new("older", "Older acquisition debt"),
                Choice::new("newer", "Newer acquisition debt"),
            ]);
        }
        if id == "us.person.*.relationship" {
            q = q.with_choices(
                [
                    ("son", "Son"),
                    ("daughter", "Daughter"),
                    ("stepchild", "Stepchild"),
                    ("foster_child", "Eligible foster child"),
                    ("brother", "Brother"),
                    ("sister", "Sister"),
                    ("half_sibling", "Half sibling"),
                    ("step_sibling", "Step sibling"),
                    ("grandchild", "Grandchild"),
                    ("niece", "Niece"),
                    ("nephew", "Nephew"),
                    ("parent", "Parent"),
                    ("grandparent", "Grandparent"),
                    ("aunt", "Aunt"),
                    ("uncle", "Uncle"),
                    ("in_law", "In-law"),
                    ("other_member_of_household", "Other household member"),
                    ("unrelated", "Unrelated person"),
                ]
                .into_iter()
                .map(|(value, label)| Choice::new(value, label))
                .collect(),
            );
        } else if id == "us.person.*.citizenship" {
            q = q.with_choices(
                [
                    ("us_citizen", "U.S. citizen"),
                    ("us_national", "U.S. national"),
                    ("us_resident_alien", "U.S. resident alien"),
                    ("canada_mexico_resident", "Resident of Canada or Mexico"),
                    ("other", "Other"),
                ]
                .into_iter()
                .map(|(value, label)| Choice::new(value, label))
                .collect(),
            );
        }
        configure_credit_question(&mut q);
        f8283::configure_question(&mut q);
        interview.register_question(q);
    }
    register_credit_identities(interview);
    eic::interview(interview);
    capital::interview(interview);
    f4562::interview(interview);
    f4797::register_interview(interview);
    f8829::register_interview(interview);
    f461::register_interview(interview);
    schh::register_interview(interview);
    f2555::register_interview(interview);
    f5695::register_interview(interview);
    f8615::register_interview(interview);
    f8814::register_interview(interview);
    f8839::register_interview(interview);
    k1::register_interview(interview);
    f8962::register_interview(interview);
    sche::interview(interview);
    foreign_tax_credit::register_interview(interview);
    fbar::interview(interview);
    register_repeat_groups(interview);
    interview_catalog::apply(interview);
    graph.recompute_all();
    Ok(())
}

fn input_label(id: &str) -> String {
    id.strip_prefix("us.")
        .unwrap_or(id)
        .replace(['.', '_'], " ")
}

fn input_help(id: &str, label: &str) -> String {
    match id {
        _ if id.ends_with(".saver_distributions") => "Enter distributions after 2022 through the 2025 return due date including extensions, including IRA, ABLE and qualified plans. Exclude rollovers/transfers, in-plan Roth rollovers and conversions, deemed plan loans, corrective excess distributions and timely returned IRA contributions, section 404(k) dividends, military retirement other than TSP, and inherited IRA distributions to nonspouse beneficiaries. Include the full look-back total, not only the current Form 1099-R.".into(),
        _ if id.ends_with(".saver_distributions_non_joint_years") => "Enter the portion of this person's look-back distributions received in years when you did not file jointly with your current spouse. It cannot exceed this person's total distributions.".into(),
        _ if id.ends_with(".is_student_5_months") => "Was this person a full-time student during any part of five calendar months in 2025, including qualifying full-time on-farm training? Exclude on-the-job training, correspondence schools and Internet-only schools.".into(),
        _ if id.ends_with(".saver_eligible_amount") => "For W-2 code G, enter only your elective employee deferrals to a governmental 457(b) plan. Exclude employer contributions and nongovernmental plans. Enter zero if none qualify.".into(),
        _ if id.ends_with(".voluntary_employee_contrib") || id.ends_with(".c18d_contrib") => "Enter additional qualifying employee contributions not already reported in W-2 box 12. Exclude section 414(h)(2) employer contributions.".into(),
        "us.tips.is_eligible" => "Confirm qualified voluntary cash tips in an IRS-listed occupation, required 2025 reporting/substantiation, and a valid employment SSN by the due date for every recipient. Qualified tips must already be included in taxable income.".into(),
        "us.overtime.is_eligible" => "Confirm compensation is the premium above regular pay required by FLSA section 7, included in taxable income, and every recipient has an employment-valid SSN by the due date. Enter only the qualified premium, not total overtime pay.".into(),
        "us.prior_year.itemized_deductions" => "Did you itemize on the prior-year federal return? A taxable tax-benefit calculation is required for refunds if you did.".into(),
        "us.dcare.expenses_paid_2025" => "Enter qualified care expenses you incurred and paid in 2025, not counting any paid with dependent care benefits from your employer (Form 2441 line 2, column (d)). Leave out 2024 expenses paid in 2025 and care prepaid for 2026.".into(),
        "us.dcare.expenses_incurred_2025" => "Enter all qualified care expenses incurred in 2025, whenever paid, including those your dependent care benefits covered (Form 2441 line 16).".into(),
        "us.payment.amount_enclosed" => "Enter the amount you will enclose by check or money order. Enter zero if paying electronically or enclosing no payment. This amount determines the mailing-address column and Form 1040-V line 3.".into(),
        "us.eic.opt_out" =>"Elect not to claim EIC. Otherwise complete the EIC eligibility questions.".into(),
        _ if id.starts_with("us.car_loan.") && id.ends_with("is_eligible") => "Confirm a loan originated after 2024 to buy a new qualifying vehicle whose original use begins with you, secured by a first lien, with final assembly in the United States, and acquired for personal use. Keep the VIN for paper filing. Refinancing and related-party loans require additional review.".into(),
        "us.person.*.is_full_time_student" => "Was this person a full-time student during any part of each of at least five calendar months in 2025? Use the school's full-time attendance standard; the months need not be consecutive. See Pub 501 (2025) p.12.".into(),
        _ if id.starts_with("us.person.") => format!("Enter {label} under Pub 501. Residence includes qualifying temporary absences; support includes all sources. Enter gross taxable income, excluding nontaxable Social Security. Add a household person for each person being considered."),
        _=>format!("Enter {label}. Use the cited instructions to establish eligibility; amounts are dollars. Repeat * for each document or person."),
    }
}

/// "Add another" lists over the numbered instances the rules compute. The limits are
/// the engine's: f8863/schc/f7206 register instances 0..5, and Schedule C line 9 reads
/// only `vehicle.0` (more vehicles need an attached statement, not supported).
fn register_repeat_groups(interview: &mut InterviewRegistry) {
    interview.register_group(
        RepeatGroupDef::new("us.person", "us.person", "federal", "Household person", 4)
            .owning("us.person.{i}.")
            .owning("id.dependent.{i}.")
            .owning("ca.ftb3532.person.{i}.")
            .referenced_by("ca.ftb3532.qualifying_person", "ca.ftb3532.qualifying_person")
            .with_help("Add each person whose dependency or household eligibility you need to check. Removing a person deletes their answers, dependent identity and California residence days. Reassign an explicitly selected FTB 3532 qualifying person before removing that person. This interview supports four people; extra printed rows or statements require separate support.")
            .with_citation("Pub 501 (2025) pp.8-22; Form 1040 (2025) p.1, Dependents; FTB 3532 (2025) Part III"),
    );
    for index in 0..4 {
        for (field, label) in [
            ("name.first", "Dependent first name"),
            ("name.last", "Dependent last name"),
            ("ssn", "Dependent SSN or ITIN"),
        ] {
            interview.register_question(
                QuestionDef::new(format!("id.dependent.{index}.{field}"), QuestionKind::Text, "federal", label)
                    .with_help("Enter this person's identifying information for the official forms. It is saved locally with the return.")
                    .with_citation("Form 1040 (2025) p.1, Dependents; FTB 540 Booklet (2025) p.12, Line 10"),
            );
        }
    }
    interview.register_group(
        RepeatGroupDef::new("us.edu.student", "us.edu.student", "federal", "Student", 5)
            .owning("us.edu.student.{i}.")
            .owning("id.edu.student.{i}.")
            .with_help("Add each student for whom you claim an education credit. Removing a student deletes that student's expenses, eligibility answers, identity and school details.")
            .with_citation("i8863 (2025) p.6, Specific Instructions: a separate Part III for each individual"),
    );
    interview.register_group(
        RepeatGroupDef::new("us.schc", "us.schc", "federal", "Business", 5)
            .owning("us.schc.{i}.")
            .owning("us.f7206.{i}.")
            .referenced_by("us.1099-nec.*.box1", "us.1099-nec.*.schc")
            .referenced_by("us.1099-k.*.box1a", "us.1099-k.*.schc")
            .with_help("Add each sole-proprietor business. A 1099-NEC or 1099-K is reported on business 1 unless you choose another, so reassign or remove those forms before removing their business.")
            .with_citation("i1040sc (2025) p.3, Line A: a separate Schedule C for each business"),
    );
    interview.register_group(
        RepeatGroupDef::new("us.schc.vehicle", "us.schc.{p}.vehicle", "federal", "Vehicle", 1)
            .with_parent("us.schc")
            .owning("us.schc.{p}.vehicle.{i}.")
            .with_help("Add the vehicle used in this business. Only one vehicle per business is supported; additional vehicles need an attached statement this app does not prepare.")
            .with_citation("i1040sc (2025) p.7, Line 9: Part IV, with a statement for each additional vehicle"),
    );
    interview.register_group(
        RepeatGroupDef::new(
            "us.rental.property",
            "us.rental.property",
            "federal",
            "Rental property",
            sche::MAX_RENTAL_PROPERTIES,
        )
        .owning("us.rental.property.{i}.")
        .owning("ca.rental.property.{i}.")
        .owning("ca.ftb3885a.{i}.")
        .with_direct_set_compat()
        .with_help("Add each rental real estate property reported on Schedule E Part I. Removing a property deletes its federal and California rental answers and shifts later properties down. This interview supports up to three properties (columns A, B, and C).")
        .with_citation("i1040se (2025) pp.3-4, Part I Lines 1a-22; FTB 3801 / FTB 3885A (2025)"),
    );
}

fn input_kind(id: &str) -> QuestionKind {
    // Selects a business by zero-based index; a decimal string would be read as money.
    if id.ends_with(".schc") {
        return QuestionKind::Count;
    }
    if id.ends_with("claimed_value") || id.ends_with("amount_claimed") {
        return QuestionKind::Money;
    }
    if id.ends_with("exception_code")
        || id.ends_with("employer_key")
        || id.ends_with(".donee")
        || id.ends_with(".vin")
        || id.ends_with(".description")
        || id.ends_with(".condition")
        || id.ends_with(".date_acquired")
        || id.ends_with(".similar_group_id")
        || id.ends_with(".entity_name")
        || id.ends_with(".entity_tin")
        || id.ends_with(".nps_number")
        || id.ends_with(".l4a")
        || id.ends_with(".l4c.name")
        || id.ends_with(".l4c.address")
        || id.ends_with(".l4c.city_state_zip")
        || id.ends_with(".l4d")
        || id.ends_with(".l4e")
        || id.ends_with(".l4e.cont")
        || id.ends_with(".items_override")
        || id.ends_with(".appraiser_name")
        || id.ends_with(".title")
        || id.ends_with(".identifying_number")
        || id.ends_with(".business_address")
        || id.ends_with(".city_state_zip")
        || id.ends_with(".donee_name")
        || id.ends_with(".donee_ein")
        || id.ends_with(".donee_address")
        || id.ends_with(".donee_city_state_zip")
        || id.ends_with(".authorized_title")
    {
        return QuestionKind::Text;
    }
    if id.ends_with("coverage")
        || id.ends_with(".acquisition_manner")
        || id.ends_with(".fmv_method")
        || id.ends_with(".property_type")
    {
        return QuestionKind::Choice;
    }
    if id.contains("use_last_month_rule")
        || id.contains("prior_testing_failed")
        || id.ends_with(".family_passthrough")
        || id.ends_with(".prior_8283_copies_attached")
        || id.ends_with(".held_over_12_months")
        || id.ends_with(".good_used_condition")
        || id.ends_with(".acknowledgment")
        || id.ends_with(".elects_50pct_basis")
        || id.ends_with(".required_input")
        || id.ends_with(".multiple_donees")
        || id.ends_with(".multiple_unrelated_items")
        || id.ends_with(".multiple_boxes")
        || id.ends_with(".certified_historic_structure")
        || id.ends_with(".is_tangible_personal_property")
        || id.ends_with(".is_good_used_condition")
        || id.ends_with(".reasonable_cause_attached")
        || id.ends_with(".l5a")
        || id.ends_with(".l5b")
        || id.ends_with(".l5c")
        || id.ends_with(".signed")
        || id.ends_with(".donor_signed")
        || id.ends_with(".appraisal_received_on_time")
        || id.ends_with(".fee_not_percentage")
        || id.ends_with(".appraisal_attached")
        || id.ends_with(".multiple_appraisers")
        || id.ends_with(".unrelated_use")
        || id.ends_with(".impossible_explanation_attached")
        || id.ends_with(".vehicle_1098c_attached")
        || id.ends_with(".vehicle_exception_applies")
    {
        return QuestionKind::Bool;
    }
    if id.ends_with("dob")
        || id.ends_with("date_of_death")
        || id.ends_with(".date_contributed")
        || id.ends_with(".donated")
        || id.ends_with(".date_signed")
        || id.ends_with(".date_received")
    {
        return QuestionKind::Date;
    }
    if id.ends_with(".claimed_value") || id.ends_with(".amount_claimed") {
        return QuestionKind::Money;
    }
    if id.contains("num_")
        || id.contains("nights_with_")
        || id.ends_with("months_lived_with_taxpayer")
        || id.ends_with(".year")
        || id.ends_with("term_months")
        || id.ends_with("payments_this_year")
    {
        return QuestionKind::Count;
    }
    if id.ends_with("filing_status")
        || id.ends_with("relationship")
        || id.ends_with("citizenship")
        || id.ends_with("owner")
        || id.ends_with("marital_status_dec31")
        || id.ends_with("category")
        || id.ends_with("average_method")
        || id.ends_with("average_vintage")
    {
        return QuestionKind::Choice;
    }
    if [
        "is_",
        "_confirmed",
        "has_",
        "can_be_",
        "valid_",
        "eligible",
        "itemizes",
        "claimed",
        "qualifies",
        "files_",
        "only_for_",
        "paid_over_half",
        "provided_over_half",
        "_over_half_support",
        "multiple_support",
        "can_claim",
        "claims",
        "exception_confirmed",
        "itemized_deductions",
        "qualified_mfj",
        "exclude_medicaid",
        "more_than_half",
        "all_year",
        "other_taxpayer",
        "tiebreaker",
        "released_claim",
        "opt_out",
        "active",
        "no_income",
        "dual_status",
        "not_required",
        "covered_by",
        "remarried",
        "last_6_months",
        "election",
    ]
    .iter()
    .any(|s| id.contains(s))
    {
        return QuestionKind::Bool;
    }
    QuestionKind::Money
}

pub(super) fn status(c: &EvalContext) -> FilingStatus {
    match c.get_str("us.filing_status") {
        Some("mfj") => FilingStatus::Mfj,
        Some("mfs") => FilingStatus::Mfs,
        Some("hoh") => FilingStatus::Hoh,
        Some("qss") => FilingStatus::Qss,
        Some("single") => FilingStatus::Single,
        _ => {
            c.emit_error(
                "Select a valid filing status",
                vec!["us.filing_status".into()],
                Some("i1040 (2025) pp.13-16".into()),
            );
            FilingStatus::Single
        }
    }
}

pub(super) fn node(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Value + Send + Sync + 'static,
) -> Result<(), GraphError> {
    g.register_derived(DerivedNodeDef::new(
        id,
        label,
        formula,
        vec![Citation::new(cite)],
        deps.iter().map(|s| s.to_string()).collect(),
        f,
    ))
}
pub(super) fn money(
    g: &mut Graph,
    id: &str,
    label: &str,
    formula: &str,
    cite: &str,
    deps: &[&str],
    f: impl Fn(&EvalContext) -> Money + Send + Sync + 'static,
) -> Result<(), GraphError> {
    node(g, id, label, formula, cite, deps, move |c| {
        Value::Money(f(c).round_dollars())
    })
}
pub(super) fn sum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    deps: &[&str],
) -> Result<(), GraphError> {
    let owned: Vec<String> = deps.iter().map(|s| s.to_string()).collect();
    money(g, id, label, &deps.join(" + "), cite, deps, move |c| {
        owned
            .iter()
            .map(|s| {
                if s.contains('*') {
                    c.sum_money(s)
                } else {
                    c.get_money(s)
                }
            })
            .sum()
    })
}
pub(super) fn difference(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_owned(), b.to_owned());
    money(
        g,
        id,
        label,
        &format!("max(0, {a} - {b})"),
        cite,
        &[a, b],
        move |c| (c.get_money(&aa) - c.get_money(&bb)).non_negative(),
    )
}
pub(super) fn minimum(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    a: &str,
    b: &str,
) -> Result<(), GraphError> {
    let (aa, bb) = (a.to_owned(), b.to_owned());
    money(
        g,
        id,
        label,
        &format!("min({a}, {b})"),
        cite,
        &[a, b],
        move |c| c.get_money(&aa).min(c.get_money(&bb)),
    )
}
pub(super) fn unsupported(c: &EvalContext, id: &str, cite: &str) {
    c.emit_unsupported(
        format!("{id} requires a form or situation not implemented in the TY2025 federal core"),
        vec![id.into()],
        Some(cite.into()),
    );
}
/// Unimplemented upstream lines default to zero but supplied values always block filing.
pub(super) fn boundary(
    g: &mut Graph,
    id: &str,
    label: &str,
    cite: &str,
    upstream: &[&str],
) -> Result<(), GraphError> {
    let deps: Vec<String> = upstream.iter().map(|s| s.to_string()).collect();
    let citation = cite.to_owned();
    money(
        g,
        id,
        label,
        &format!(
            "{} (absent = 0; unsupported when supplied)",
            upstream.join(" + ")
        ),
        cite,
        upstream,
        move |c| {
            deps.iter()
                .map(|s| {
                    if !c.get(s).is_absent() {
                        unsupported(c, s, &citation);
                    }
                    c.get_money(s)
                })
                .sum()
        },
    )
}
pub(super) fn times(m: Money, n: i64) -> Money {
    m.mul_rate(Rate::new(i128::from(n), 1))
}
pub(super) fn ceil_steps(m: Money, step: Money) -> i64 {
    let n = m.non_negative().cents();
    (n + step.cents() - 1) / step.cents()
}

/// Missing evidence is an Error; a reported condition outside our supported
/// eligibility path is Unsupported. Neither is a filing-ready credit.
pub(super) fn require_credit_confirmation(c: &EvalContext, id: &str, cite: &str) -> bool {
    match c.get(id).as_bool() {
        Some(true) => true,
        Some(false) => {
            unsupported(c, id, cite);
            false
        }
        None => {
            c.emit_error(
                "Confirm this credit eligibility requirement using the cited instructions",
                vec![id.into()],
                Some(cite.into()),
            );
            false
        }
    }
}

fn configure_credit_question(q: &mut QuestionDef) {
    let id = q.fact.clone();
    if [
        "us.taxpayer.parent_alive",
        "us.taxpayer.earned_income_under_half_support",
    ]
    .contains(&id.as_str())
    {
        q.kind = QuestionKind::Bool;
    }
    if id.starts_with("us.edu.") || id.contains(".dcare.") {
        let title = if id.ends_with("filer_not_claimed_confirmed") {
            Some("Nobody claims me as a dependent")
        } else if id.ends_with("residency_confirmed") {
            Some("I meet the education-credit residency requirements")
        } else if id.ends_with("eligible_person_confirmed") {
            Some("This student is me, my spouse, or a dependent I claim")
        } else if id.ends_with("tin_by_due_date_confirmed") || id.ends_with("filer_tin_confirmed") {
            Some("The required TIN was issued by the return due date")
        } else if id.ends_with("institution_eligible_confirmed") {
            Some("The school is an eligible educational institution")
        } else if id.ends_with("form_1098t_requirement_confirmed") {
            Some("The Form 1098-T requirement or a permitted exception is met")
        } else if id.ends_with("aotc_ein_confirmed") {
            Some("I have the school EIN for the American opportunity credit")
        } else if id.ends_with("qualifying_persons_confirmed") {
            Some("Everyone counted meets the qualifying-person rules")
        } else if id.ends_with("providers_eligible_confirmed") {
            Some("The care providers meet the relationship restrictions")
        } else if id.ends_with("work_related_confirmed") {
            Some("The care expenses meet the work-related expense rules")
        } else if id.ends_with("benefits_in_box1") {
            Some("Dependent care benefits already included in W-2 wages")
        } else if id.contains(".period.") && id.ends_with(".qee_paid_2025") {
            Some("Academic period qualified education expenses")
        } else if id.contains(".period.") && id.ends_with(".tax_free_assistance_2025") {
            Some("Academic period tax-free educational assistance")
        } else {
            None
        };
        if let Some(title) = title {
            q.label = title.into();
        }
    }
    if id.starts_with("us.edu.") || id.contains(".dcare.") {
        if id.ends_with("_confirmed")
            || id.ends_with(".half_time_degree")
            || id.ends_with(".completed_4_years_before_2025")
            || id.ends_with(".felony_drug")
            || id.ends_with(".household_employee")
            || id.ends_with(".over12_disabled")
            || id.contains(".received_1098t_")
        {
            q.kind = QuestionKind::Bool;
        } else if id.ends_with("_count")
            || id.ends_with(".student_disabled_months")
            || id.ends_with(".aotc_prior_years")
        {
            q.kind = QuestionKind::Count;
        } else if id.ends_with(".credit_choice") {
            q.kind = QuestionKind::Choice;
            q.choices = Some(vec![
                Choice::new("aotc", "American opportunity credit"),
                Choice::new("llc", "Lifetime learning credit"),
            ]);
        }
    }
    let help = if id == "us.edu.filer_not_claimed_confirmed" {
        Some(
            "Confirm nobody actually claims you as a dependent on their 2025 return. Being eligible to be claimed is different from being claimed.",
        )
    } else if id == "us.edu.residency_confirmed" {
        Some(
            "Confirm you and your spouse were U.S. citizens or resident aliens throughout 2025, or made a valid election to be treated as resident aliens.",
        )
    } else if id.ends_with(".eligible_person_confirmed") {
        Some(
            "Confirm this student is you, your spouse, or a dependent you actually claim on this return. Expenses paid by a claimed dependent or a third party may be treated as paid by you.",
        )
    } else if id.ends_with("tin_by_due_date_confirmed") || id == "us.edu.filer_tin_confirmed" {
        Some(
            "Confirm the required taxpayer identification number was issued by the 2025 return due date, including extensions.",
        )
    } else if id.ends_with("institution_eligible_confirmed") {
        Some(
            "Confirm the school is an eligible postsecondary educational institution under the Form 8863 instructions.",
        )
    } else if id.ends_with("form_1098t_requirement_confirmed") {
        Some(
            "Confirm the student received Form 1098-T, the institution was exempt from furnishing it and enrollment/payment are substantiated, or you followed the IRS request and cooperation procedure after January 31, 2026 before filing. A missing form alone is not an exception.",
        )
    } else if id.ends_with("aotc_ein_confirmed") {
        Some(
            "Confirm you have the institution's EIN to enter on Form 8863 line 22(4) for the American opportunity credit.",
        )
    } else if id.ends_with("qee_paid_2025") {
        Some(
            "Enter expenses paid in 2025 for periods beginning in 2025 or January-March 2026. For AOTC include required course materials; for LLC include books/supplies only when payable to the institution as a condition of enrollment. Exclude personal costs and expenses used for other deductions or tax-free 529/Coverdell distributions.",
        )
    } else if id.ends_with("tax_free_assistance_2025") {
        Some(
            "Enter all reductions allocable to these academic periods: tax-free scholarships, employer/veterans' assistance and refunds received in 2025 or in 2026 before filing. Exclude assistance properly included in taxable income. Calculate each period separately before combining; do not move excess assistance between academic periods.",
        )
    } else if id == "us.dcare.qualifying_persons_confirmed" {
        Some(
            "Confirm every counted person qualifies under Form 2441: a child under 13 when care was provided whom you can claim (including the custodial-parent exception), or an eligible disabled spouse/dependent incapable of self-care. Apply the more-than-half-year residence rules and disability/dependency exceptions in the instructions.",
        )
    } else if id == "us.dcare.providers_eligible_confirmed" {
        Some(
            "Confirm no claimed care payment was to your spouse, your qualifying child's parent, your dependent, or your child under 19. Retain provider identification or the required due-diligence statement.",
        )
    } else if id == "us.dcare.work_related_confirmed" {
        Some(
            "Confirm these are qualifying care/household expenses enabling you and, when required, your spouse to work or look for work. Exclude overnight camp, schooling that does not qualify as care, reimbursed expenses and expenses used for another deduction or credit. Apply the daily allocation and student/disabled rules.",
        )
    } else if id.ends_with(".benefits_in_box1") {
        Some(
            "Enter the portion of this recipient's total W-2 box 10 dependent care benefits already included in W-2 box 1 as wages. Enter zero if none. Do not subtract the amount from the wages you entered.",
        )
    } else if id.ends_with(".student_disabled_months") {
        Some(
            "Enter months eligible for the Form 2441 student/disabled deemed-income rule. Student status requires full-time enrollment during part of five calendar months. Mixed actual earnings or both spouses using deemed income require monthly data and are currently unsupported.",
        )
    } else {
        None
    };
    if let Some(help) = help {
        q.help = Some(help.into());
    }
    if id.starts_with("us.edu.student.") && !id.ends_with("qee_paid_2025") {
        let n = id.split('.').nth(3).unwrap_or("0").to_string();
        let source = if id.contains(".period.") && id.ends_with(".tax_free_assistance_2025") {
            let p = id.split('.').nth(5).unwrap_or("0");
            format!("us.edu.student.{n}.period.{p}.qee_paid_2025")
        } else if id.ends_with(".tax_free_assistance_2025") {
            format!("us.edu.student.{n}.qee_paid_2025")
        } else if id.ends_with(".aotc_ein_confirmed") {
            format!("us.f8863.{n}.l30")
        } else {
            format!("us.f8863.{n}.aqee")
        };
        q.condition = Some(std::sync::Arc::new(move |g| {
            g.get_value(&source)
                .as_money()
                .is_some_and(|m| m > Money::ZERO)
        }));
    } else if id.starts_with("us.edu.filer_") || id == "us.edu.residency_confirmed" {
        q.condition = Some(std::sync::Arc::new(|g| {
            (0..5).any(|n| {
                g.get_value(&format!("us.f8863.{n}.aqee"))
                    .as_money()
                    .is_some_and(|m| m > Money::ZERO)
            })
        }));
    } else if id.starts_with("us.dcare.qp.") || id.starts_with("us.dcare.provider.") {
        let is_qp = id.starts_with("us.dcare.qp.");
        let index = id
            .split('.')
            .nth(3)
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(0);
        q.condition = Some(std::sync::Arc::new(move |g| {
            g.get_value(if is_qp {
                "us.dcare.qualifying_persons_count"
            } else {
                "us.dcare.provider_count"
            })
            .as_integer()
            .unwrap_or(0)
                > index
        }));
    } else if id.ends_with(".benefits_in_box1") {
        let person = if id.starts_with("us.spouse.") {
            "spouse"
        } else {
            "taxpayer"
        };
        q.condition = Some(std::sync::Arc::new(move |g| {
            g.values().iter().any(|(id, v)| {
                t4a_graph::matches_pattern("us.w2.*.box10", id)
                    && v.as_money().is_some_and(|m| m > Money::ZERO)
                    && g.get_value(&format!("{}owner", id.trim_end_matches("box10")))
                        .as_str()
                        .unwrap_or("taxpayer")
                        == person
            })
        }));
    } else if id == "us.dcare.provider_count"
        || id == "us.dcare.qualifying_persons_count"
        || id.ends_with(".student_disabled_months")
        || (id.starts_with("us.dcare.") && id.ends_with("_confirmed"))
    {
        let previous = q.condition.clone();
        q.condition = Some(std::sync::Arc::new(move |g| {
            [
                "us.dcare.expenses_paid_2025",
                "us.dcare.expenses_incurred_2025",
                "us.f2441.l12",
                "us.f2441.l13",
            ]
            .iter()
            .any(|id| g.get_value(id).as_money().is_some_and(|m| m > Money::ZERO))
                && previous.as_ref().is_none_or(|cond| cond(g))
        }));
    }
}

fn register_credit_identities(interview: &mut InterviewRegistry) {
    for (id, label) in [
        ("id.taxpayer.name", "Your name as shown on your return"),
        (
            "id.taxpayer.ssn",
            "Your SSN or taxpayer identification number",
        ),
    ] {
        interview.register_question(QuestionDef::new(id,QuestionKind::Text,"federal",label).with_help("Enter your name and taxpayer identification number as they appear on Form 1040.").with_citation("Forms 2441 and 8863 (2025), name and taxpayer identification headers").with_condition(|g| ["us.f8863.l1","us.f8863.l10","us.dcare.expenses_paid_2025","us.f2441.l12","us.f2441.l13"].iter().any(|id|g.get_value(id).as_money().is_some_and(|m|m>Money::ZERO))));
    }
    for i in 0..5 {
        let mut ids = vec![
            format!("id.edu.student.{i}.name"),
            format!("id.edu.student.{i}.ssn"),
        ];
        for j in 0..2 {
            for field in ["name", "address", "ein"] {
                ids.push(format!("id.edu.student.{i}.institution.{j}.{field}"));
            }
        }
        for id in ids {
            interview.register_question(QuestionDef::new(&id,QuestionKind::Text,"federal",input_label(&id)).with_help("Enter the student or institution information printed on your records. Use the first institution; fill the second only if attended. Names, addresses and taxpayer identifiers are saved locally.").with_citation("Form 8863 (2025) lines 20-22; i8863 (2025) p.8").with_condition(move|g| g.get_value(&format!("us.f8863.{i}.aqee")).as_money().is_some_and(|m|m>Money::ZERO)));
        }
    }
    for i in 0..3 {
        for (group, fields, count) in [
            (
                "provider",
                vec!["name", "address", "tin"],
                "us.dcare.provider_count",
            ),
            (
                "careperson",
                vec!["first", "last", "ssn"],
                "us.dcare.qualifying_persons_count",
            ),
        ] {
            for field in fields {
                let id = format!("id.{group}.{i}.{field}");
                interview.register_question(QuestionDef::new(&id,QuestionKind::Text,"federal",input_label(&id)).with_help("Enter the qualifying person's or provider's information from your records. Unsupported missing-identifier/due-diligence exceptions need separate review.").with_citation("i2441 (2025) p.3, Lines 1 and 2").with_condition(move|g| g.get_value(count).as_integer().unwrap_or(0)>i));
            }
        }
    }
}
