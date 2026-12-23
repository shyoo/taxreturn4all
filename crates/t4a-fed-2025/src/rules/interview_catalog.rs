//! Guided plain-English stage, topic, order, label, help, and condition catalog for Federal
//! TY2025 interview questions. Preserves all underlying fact IDs, citations, and rule semantics.

use std::sync::Arc;
use t4a_graph::Graph;
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind, interview::humanize_fact_label};

const F1040_HEADER: &str = "Form 1040 (2025) p.1, Name, Address, and Social Security Number";
const PUB501: &str = "Pub 501 (2025) pp.5-23, Filing Status and Dependents; i1040 (2025) pp.13-20";

fn person_index(fact: &str) -> Option<usize> {
    fact.strip_prefix("us.person.")?
        .split('.')
        .next()?
        .parse()
        .ok()
}

fn spouse_visible(g: &Graph) -> bool {
    let status = g.get_value("us.filing_status").as_str();
    let marital = g.get_value("us.taxpayer.marital_status_dec31").as_str();
    matches!(status, Some("mfj" | "mfs"))
        || (!matches!(status, Some("single")) && marital == Some("married"))
}

fn person_field_name(fact: &str) -> Option<&str> {
    let rest = fact.strip_prefix("us.person.")?;
    let (_, field) = rest.split_once('.')?;
    Some(field)
}

fn add_identity_questions(interview: &mut InterviewRegistry) {
    let id_questions = [
        (
            "id.taxpayer.name.first",
            "Your first name",
            "Enter your legal first name as shown on your Social Security card. Saved locally only.",
            F1040_HEADER,
            "personal",
            "about_you",
            10,
            false,
        ),
        (
            "id.taxpayer.name.last",
            "Your last name",
            "Enter your legal last name as shown on your Social Security card. Saved locally only.",
            F1040_HEADER,
            "personal",
            "about_you",
            15,
            false,
        ),
        (
            "id.taxpayer.ssn",
            "Your Social Security number (SSN)",
            "Enter your 9-digit SSN (or ITIN) as printed on your card. Encrypted locally if you save with a passphrase.",
            F1040_HEADER,
            "personal",
            "about_you",
            20,
            false,
        ),
        (
            "id.address.street",
            "Mailing street address",
            "Your current street address and apartment/unit number for Form 1040.",
            F1040_HEADER,
            "personal",
            "about_you",
            30,
            false,
        ),
        (
            "id.address.city",
            "City",
            "City or town for your mailing address on Form 1040.",
            F1040_HEADER,
            "personal",
            "about_you",
            35,
            false,
        ),
        (
            "id.address.state",
            "State (2-letter code)",
            "Two-letter postal abbreviation for your mailing state.",
            F1040_HEADER,
            "personal",
            "about_you",
            40,
            false,
        ),
        (
            "id.address.zip",
            "ZIP code",
            "5-digit or 9-digit postal ZIP code for your mailing address.",
            F1040_HEADER,
            "personal",
            "about_you",
            45,
            false,
        ),
    ];

    for (fact, label, help, cite, stage, topic, order, gated_spouse) in id_questions {
        let mut q = QuestionDef::new(fact, QuestionKind::Text, "federal", label)
            .with_help(help)
            .with_citation(cite)
            .with_stage(stage)
            .with_topic(topic)
            .with_order(order);
        if gated_spouse {
            q = q.with_condition(spouse_visible);
        }
        interview.register_question(q);
    }

    for (fact, label, help, order) in [
        (
            "id.spouse.name.first",
            "Spouse's first name",
            "Enter your spouse's legal first name as shown on their Social Security card.",
            210,
        ),
        (
            "id.spouse.name.last",
            "Spouse's last name",
            "Enter your spouse's legal last name as shown on their Social Security card.",
            215,
        ),
        (
            "id.spouse.ssn",
            "Spouse's Social Security number (SSN)",
            "Enter your spouse's 9-digit SSN (or ITIN) for joint or separate filing.",
            220,
        ),
    ] {
        interview.register_question(
            QuestionDef::new(fact, QuestionKind::Text, "federal", label)
                .with_help(help)
                .with_citation(F1040_HEADER)
                .with_stage("personal")
                .with_topic("spouse")
                .with_order(order)
                .with_condition(spouse_visible),
        );
    }
}

fn configure_personal_question(q: &mut QuestionDef) -> bool {
    match q.fact.as_str() {
        "us.taxpayer.dob" => {
            q.stage = Some("personal".into());
            q.topic = Some("about_you".into());
            q.order = 50;
            q.label = "Your date of birth".into();
            q.help = Some("Used to check age 65+ higher standard deduction and credit age rules (IRS Form 1040 instructions pp.33–35).".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.is_blind" | "us.f1040.l12d.taxpayer.blind" => {
            q.stage = Some("personal".into());
            q.topic = Some("about_you".into());
            q.order = 60;
            q.label = "Were you legally blind on December 31, 2025?".into();
            q.help = Some("Increases your standard deduction if you were totally blind or have a certified vision statement showing 20/200 or worse in your better eye.".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.can_be_claimed_as_dependent" => {
            q.stage = Some("personal".into());
            q.topic = Some("about_you".into());
            q.order = 70;
            q.label = "Can someone else claim you as a dependent on their 2025 return?".into();
            q.help = Some("Answer Yes if another taxpayer (such as a parent) can legally claim you as a dependent for 2025, even if they choose not to.".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.ssn_valid_for_employment" => {
            q.stage = Some("personal".into());
            q.topic = Some("about_you".into());
            q.order = 80;
            q.label = "Is your Social Security number valid for employment?".into();
            q.help = Some("Required by the return due date to claim the Earned Income Credit and certain refundable credits.".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.date_of_death" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 158;
            q.label = "Date of death (only if filing for a deceased taxpayer)".into();
            q.help = Some(
                "Leave blank unless you are preparing this return for a taxpayer who passed away."
                    .into(),
            );
            q.advanced = false;
            true
        }
        "us.taxpayer.marital_status_dec31" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 130;
            q.label = "What was your marital status on December 31, 2025?".into();
            q.help = Some("IRS rules look at December 31, 2025: choose Unmarried if you were single, divorced under a final decree, or legally separated by Dec 31. Choose Married if your spouse passed away during 2025 and you did not remarry.".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.spouse_date_of_death" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 140;
            q.label =
                "If your spouse passed away in 2023, 2024, or 2025, enter their date of death"
                    .into();
            q.help = Some("Leave blank otherwise. If your spouse passed away in 2025 you may still file jointly; if in 2023 or 2024 and you care for a child, you may qualify for Surviving Spouse rates.".into());
            q.advanced = false;
            true
        }
        "us.taxpayer.remarried_before_end_of_year" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 150;
            q.label = "Did you remarry before December 31, 2025?".into();
            q.help = Some("Only applies if your spouse passed away in 2023–2025. Remarrying before year-end changes your joint/surviving-spouse eligibility.".into());
            q.condition = Some(Arc::new(|g| {
                !g.get_value("us.taxpayer.spouse_date_of_death").is_absent()
            }));
            q.advanced = false;
            true
        }
        "us.taxpayer.qualified_mfj_in_death_year" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 160;
            q.label =
                "Were you eligible to file a joint return in the year your spouse passed away?"
                    .into();
            q.help = Some("Required for Qualifying Surviving Spouse status when your spouse passed away in 2023 or 2024.".into());
            q.condition = Some(Arc::new(|g| {
                g.get_value("us.taxpayer.spouse_date_of_death")
                    .as_date()
                    .is_some_and(|d| matches!(d.year, 2023 | 2024))
            }));
            q.advanced = false;
            true
        }
        "us.taxpayer.spouse_lived_in_home_last_6_months" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 170;
            q.label = "Did your spouse live in your home during the last 6 months of 2025?".into();
            q.help = Some("If you were married at year-end, lived apart for the entire last 6 months, paid over half home costs, and care for a qualifying child, you may qualify as Head of Household.".into());
            q.condition = Some(Arc::new(|g| {
                g.get_value("us.taxpayer.marital_status_dec31").as_str() == Some("married")
                    || matches!(
                        g.get_value("us.filing_status").as_str(),
                        Some("mfj" | "mfs" | "hoh")
                    )
            }));
            q.advanced = false;
            true
        }
        "us.taxpayer.paid_over_half_home_costs" => {
            q.stage = Some("personal".into());
            q.topic = Some("marital_life_events".into());
            q.order = 180;
            q.label = "Did you pay more than half the cost of keeping up your home in 2025?".into();
            q.help = Some("Include rent or mortgage interest, property taxes, utilities, repairs, and groceries eaten in the home. Needed to check Head of Household and Surviving Spouse eligibility.".into());
            q.advanced = false;
            true
        }
        "us.spouse.dob" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 230;
            q.label = "Spouse's date of birth".into();
            q.help = Some(
                "Used to check the age 65+ additional standard deduction for your spouse.".into(),
            );
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = false;
            true
        }
        "us.spouse.is_blind" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 240;
            q.label = "Was your spouse legally blind on December 31, 2025?".into();
            q.help = Some(
                "Adds the additional standard deduction amount for blindness when eligible.".into(),
            );
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = false;
            true
        }
        "us.spouse.can_be_claimed_as_dependent" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 250;
            q.label = "Can someone else claim your spouse as a dependent for 2025?".into();
            q.help = Some(
                "Affects dependent claims and standard deduction calculation on joint returns."
                    .into(),
            );
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = false;
            true
        }
        "us.spouse.ssn_valid_for_employment" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 260;
            q.label = "Does your spouse have a Social Security number valid for employment?".into();
            q.help = Some(
                "Used for joint Child Tax Credit and Earned Income Credit eligibility.".into(),
            );
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = false;
            true
        }
        "us.spouse.date_of_death" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 270;
            q.label = "Spouse's date of death (if applicable)".into();
            q.help = Some(
                "Leave blank unless preparing a return involving a spouse who passed away.".into(),
            );
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = false;
            true
        }
        "us.spouse.lived_apart_all_year"
        | "us.spouse.itemizes_separate"
        | "us.spouse.mfs_no_income_not_dependent"
        | "us.spouse.ssn_valid_for_eic"
        | "us.spouse.has_valid_tin" => {
            q.stage = Some("personal".into());
            q.topic = Some("spouse".into());
            q.order = 285;
            q.label = humanize_fact_label(&q.fact);
            q.condition = Some(Arc::new(spouse_visible));
            q.advanced = q.fact != "us.spouse.lived_apart_all_year"
                && q.fact != "us.spouse.itemizes_separate";
            true
        }
        "us.filing_status" => {
            q.stage = Some("personal".into());
            q.topic = Some("filing_status".into());
            q.order = 400;
            q.label = "Choose your 2025 filing status".into();
            q.help = Some("Based on your marital status, household costs, and dependents above, select your filing status for Form 1040 lines 1–5.".into());
            q.advanced = false;
            true
        }
        _ => false,
    }
}

fn configure_person_question(q: &mut QuestionDef) -> bool {
    if q.fact.starts_with("id.dependent.") {
        q.stage = Some("personal".into());
        q.topic = Some("dependents".into());
        q.advanced = false;
        if q.fact.ends_with(".name.first") {
            q.label = "First name".into();
            q.order = 301;
        } else if q.fact.ends_with(".name.last") {
            q.label = "Last name".into();
            q.order = 302;
        } else if q.fact.ends_with(".ssn") {
            q.label = "Social Security number (SSN or ITIN)".into();
            q.order = 303;
        }
        return true;
    }

    let Some(field) = person_field_name(&q.fact) else {
        return false;
    };
    let field = field.to_owned();
    let idx = person_index(&q.fact);

    q.stage = Some("personal".into());
    q.topic = Some("dependents".into());
    q.citation.get_or_insert_with(|| PUB501.into());

    let (order, label, help, advanced) = match field.as_str() {
        "relationship" => (
            305,
            "Relationship to you",
            "How this child or relative is related to you under IRS Pub 501 dependency rules.",
            false,
        ),
        "dob" => (
            308,
            "Date of birth",
            "Used for Child Tax Credit (under age 17), student age 24 cutoff, and 2025 newborn residency rules.",
            false,
        ),
        "citizenship" => (
            310,
            "Citizenship or residency status",
            "Must generally be a U.S. citizen, U.S. national, U.S. resident alien, or resident of Canada or Mexico.",
            false,
        ),
        "months_lived_with_taxpayer" => (
            315,
            "How many months did they live with you in 2025?",
            "Enter 12 for a full year, or 12 for a child born or who passed away during 2025 if they lived with you the whole time they were alive.",
            false,
        ),
        "lived_with_taxpayer_more_than_half_year" => (
            317,
            "Did they live with you in your U.S. home for more than half of 2025?",
            "Required confirmation when months lived together is near the 6-month cutoff or born/deceased in 2025.",
            true,
        ),
        "residency_birth_death_exception_confirmed" => (
            318,
            "Born or passed away in 2025 and lived with you the entire time alive?",
            "IRS treats a child born or deceased during 2025 as living with you for the full year if your home was their home for the entire time they were alive.",
            false,
        ),
        "is_full_time_student" => (
            320,
            "Full-time student during at least 5 months of 2025?",
            "Qualifying children age 19–23 meet the age test if enrolled full-time during any part of 5 calendar months in 2025.",
            false,
        ),
        "is_permanently_totally_disabled" => (
            325,
            "Permanently and totally disabled?",
            "No age limit applies for a qualifying child who was permanently and totally disabled at any time in 2025.",
            false,
        ),
        "provided_over_half_own_support" => (
            330,
            "Did they pay more than half of their own support in 2025?",
            "A qualifying child cannot have provided over half of their own financial support for the year.",
            false,
        ),
        "taxpayer_provided_over_half_support" => (
            335,
            "Did you pay more than half of their total support in 2025?",
            "Required for a qualifying relative (parents, older children, or other household members).",
            false,
        ),
        "gross_income" => (
            340,
            "Their 2025 gross taxable income",
            "Qualifying relatives must generally have gross taxable income below the IRS annual threshold ($5,200 for 2025).",
            false,
        ),
        "ssn_valid_for_employment" => (
            345,
            "Does this person have an SSN valid for employment by the due date?",
            "Required to claim the $2,200 Child Tax Credit or Earned Income Credit for a qualifying child.",
            false,
        ),
        "ssn_valid_for_eic" => (
            347,
            "SSN valid for Earned Income Credit (issued on or before return due date)?",
            "Confirm their SSN was issued before the return due date and is valid for employment for EIC.",
            false,
        ),
        "has_valid_tin" => (
            348,
            "Does this person have a valid SSN, ITIN, or ATIN by the due date?",
            "Required to claim a dependent and the Credit for Other Dependents.",
            false,
        ),
        "eic_home_in_us_confirmed" => (
            350,
            "Was this person's main home in the United States for over half of 2025?",
            "Confirm Form 1040 line (5)(b) / Schedule EIC U.S. residency requirement.",
            false,
        ),
        "files_joint_return" => (
            355,
            "Did this person file a joint tax return with a spouse for 2025?",
            "Answer No unless they are married and filing a joint return.",
            false,
        ),
        "joint_return_filed_only_for_refund" => (
            358,
            "Was their joint return filed solely to claim a refund with no tax liability?",
            "A married dependent who filed jointly only to get a refund of withheld tax can still be claimed if neither spouse owes tax.",
            false,
        ),
        "taxpayer_paid_over_half_parent_home" => (
            360,
            "Did you pay over half the cost of keeping up your parent's main home?",
            "For Head of Household, your dependent parent does not need to live with you if you paid over half of their main home's upkeep.",
            false,
        ),
        "household_relationship_is_legal" => (
            362,
            "Household member relationship did not violate local law in 2025",
            "IRS Pub 501 requires that your relationship with an unrelated full-year household member did not violate local law at any time during 2025.",
            false,
        ),
        "has_competing_claim" => (
            365,
            "Could someone else (such as another parent) also claim this child?",
            "Answer No in most households. Answer Yes if separated parents or multiple relatives could claim the same child.",
            false,
        ),
        "custodial_parent_released_claim" => (
            370,
            "Did a custodial parent sign Form 8332 releasing this dependent claim?",
            "Required if you are a noncustodial parent claiming a child via a signed written declaration.",
            false,
        ),
        "multiple_support_agreement" => (
            375,
            "Are you claiming this person under a Form 2120 multiple support agreement?",
            "Applies only when two or more people together provided over half the support and signed Form 2120.",
            true,
        ),
        "is_qc_of_other_taxpayer" => (
            378,
            "Is this person the qualifying child of another taxpayer?",
            "A person cannot be your qualifying relative if they are someone else's qualifying child.",
            true,
        ),
        "taxpayer_is_parent" => (
            380,
            "Tiebreaker: Are you this child's parent?",
            "Used by IRS tiebreaker rules when two taxpayers could claim the same child.",
            false,
        ),
        "other_claimant_is_parent" => (
            382,
            "Tiebreaker: Is the other person claiming this child also a parent?",
            "Used by IRS tiebreaker rules for competing claims.",
            false,
        ),
        "nights_with_taxpayer" => (
            384,
            "Nights the child lived with you in 2025",
            "Used by IRS tiebreaker rules between parents who do not file jointly.",
            false,
        ),
        "nights_with_other_parent" => (
            386,
            "Nights the child lived with the other parent in 2025",
            "Used by IRS tiebreaker rules between parents who do not file jointly.",
            false,
        ),
        "other_claimant_agi" => (
            388,
            "Other claimant's Adjusted Gross Income (AGI)",
            "When nights are equal or neither claimant is a parent, the higher AGI wins the tiebreaker.",
            false,
        ),
        "parent_can_claim" => (
            390,
            "Could any parent claim this child (even if choosing not to)?",
            "Used when a nonparent claims a child.",
            false,
        ),
        "max_eligible_parent_agi" => (
            392,
            "Highest AGI of any eligible parent",
            "A nonparent may claim the child only if their AGI exceeds every eligible parent's AGI.",
            false,
        ),
        "other_parent_claims" => (
            394,
            "Is the eligible parent actually claiming this child?",
            "Determines IRS tiebreaker priority when a parent and nonparent both qualify.",
            false,
        ),
        _ => {
            q.order = 398;
            q.label = humanize_fact_label(&q.fact);
            if q.help.as_ref().is_none_or(String::is_empty) {
                q.help = Some("See IRS Pub 501 dependency instructions.".into());
            }
            q.advanced = true;
            return true;
        }
    };

    q.order = order;
    q.label = label.into();
    q.help = Some(help.into());
    q.advanced = advanced;

    if let Some(i) = idx {
        match field.as_str() {
            "joint_return_filed_only_for_refund" => {
                q.condition = Some(Arc::new(move |g| {
                    g.get_value(&format!("us.person.{i}.files_joint_return"))
                        .as_bool()
                        .unwrap_or(false)
                }));
            }
            "taxpayer_is_parent"
            | "other_claimant_is_parent"
            | "nights_with_taxpayer"
            | "nights_with_other_parent"
            | "other_claimant_agi"
            | "parent_can_claim"
            | "max_eligible_parent_agi"
            | "other_parent_claims" => {
                q.condition = Some(Arc::new(move |g| {
                    g.get_value(&format!("us.person.{i}.has_competing_claim"))
                        .as_bool()
                        .unwrap_or(false)
                }));
            }
            "taxpayer_paid_over_half_parent_home" => {
                q.condition = Some(Arc::new(move |g| {
                    g.get_value(&format!("us.person.{i}.relationship")).as_str() == Some("parent")
                }));
            }
            "household_relationship_is_legal" => {
                q.condition = Some(Arc::new(move |g| {
                    matches!(
                        g.get_value(&format!("us.person.{i}.relationship")).as_str(),
                        None | Some("other_member_of_household" | "unrelated")
                    )
                }));
            }
            "residency_birth_death_exception_confirmed" => {
                q.condition = Some(Arc::new(move |g| {
                    let born_2025 = g
                        .get_value(&format!("us.person.{i}.dob"))
                        .as_date()
                        .is_some_and(|d| d.year == 2025);
                    let months_val =
                        g.get_value(&format!("us.person.{i}.months_lived_with_taxpayer"));
                    let half_or_less =
                        !months_val.is_absent() && months_val.as_integer().unwrap_or(0) <= 6;
                    born_2025 || half_or_less
                }));
            }
            _ => {}
        }
    }

    true
}

fn configure_domain_question(q: &mut QuestionDef) {
    // 1. Personal & Family
    if configure_personal_question(q) || configure_person_question(q) {
        return;
    }

    let fact = q.fact.clone();
    let f = fact.as_str();

    // 2. Family / Education / Dependent Care Credits (must run before taxpayer/spouse fallbacks)
    if f.starts_with("us.eic.")
        || matches!(
            f,
            "us.main_home_in_us_over_half_year"
                | "us.taxpayer.is_qualifying_child_of_another"
                | "us.taxpayer.ssn_valid_for_eic"
                | "us.taxpayer.parent_alive"
                | "us.taxpayer.earned_income_under_half_support"
        )
        || f.starts_with("us.actc.")
    {
        q.stage = Some("credits".into());
        q.topic = Some("family_credits".into());
        q.order = match f {
            "us.main_home_in_us_over_half_year" => 510,
            "us.taxpayer.is_qualifying_child_of_another" => 520,
            "us.taxpayer.ssn_valid_for_eic" => 530,
            "us.eic.prior_disallowance" => 540,
            "us.eic.opt_out" => 550,
            _ => 580,
        };
        if matches!(
            f,
            "us.eic.clergy_or_church_employee"
                | "us.eic.community_property"
                | "us.eic.nonresident_alien"
                | "us.eic.prison_or_nonqualified_deferred_pay"
                | "us.eic.statutory_or_exempt_earnings"
                | "us.eic.split_spousal_election"
                | "us.eic.include_medicaid_election"
                | "us.eic.include_combat_pay_election"
                | "us.taxpayer.parent_alive"
                | "us.taxpayer.earned_income_under_half_support"
        ) || f.starts_with("us.actc.")
        {
            q.advanced = true;
        }
        return;
    }

    if f.starts_with("us.edu.") || f.starts_with("id.edu.") {
        q.stage = Some("credits".into());
        q.topic = Some("education".into());
        q.order = 600;
        q.advanced = f.starts_with("id.edu.") && f.contains(".institution.1.");
        return;
    }

    if f.starts_with("us.dcare.")
        || f.starts_with("us.taxpayer.dcare.")
        || f.starts_with("us.spouse.dcare.")
        || f.starts_with("id.provider.")
        || f.starts_with("id.careperson.")
    {
        q.stage = Some("credits".into());
        q.topic = Some("dependent_care".into());
        q.order = match f {
            "us.dcare.expenses_paid_2025" => 650,
            "us.dcare.expenses_incurred_2025" => 655,
            "us.dcare.qualifying_persons_count" => 660,
            "us.dcare.provider_count" => 665,
            _ => 675,
        };
        if f.contains(".benefits_in_box1") {
            q.order = 670;
        }
        q.advanced = matches!(
            f,
            "us.dcare.forfeited_or_carried"
                | "us.dcare.grace_period_used"
                | "us.dcare.plan_max"
                | "us.dcare.self_employed_benefits"
                | "us.dcare.monthly_earned_income"
                | "us.dcare.other_earned_income"
        ) || f.contains(".month.")
            || f.contains(".taxable_benefits");
        return;
    }

    if f.contains("educator") {
        q.stage = Some("deductions".into());
        q.topic = Some("education".into());
        q.order = 460;
        q.label = if f.contains("spouse") {
            "Spouse's qualified educator expenses (up to $300)"
        } else {
            "Your qualified educator expenses (up to $300)"
        }
        .into();
        q.advanced = f.contains("reductions");
        return;
    }

    // 3. Income topics
    if f.starts_with("us.schc.")
        || f.starts_with("us.f7206.")
        || (f.starts_with("us.1099-nec.") && f.ends_with(".schc"))
        || (f.starts_with("us.1099-k.") && f.ends_with(".schc"))
    {
        q.stage = Some("income".into());
        q.topic = Some("self_employment".into());
        q.order = 100;
        q.advanced = false;
        return;
    }

    if f.starts_with("us.rental.")
        || f.starts_with("us.sche.")
        || f.starts_with("us.f8582.")
        || f.starts_with("us.f4562.")
        || f.starts_with("us.k1.")
    {
        q.stage = Some("income".into());
        q.topic = Some("rental".into());
        if f.starts_with("us.k1.") {
            q.order = 220;
            return;
        }
        q.order = if f.starts_with("us.f4562.sche.") {
            240
        } else {
            200
        };
        q.advanced = f.starts_with("us.f8582.")
            || (f.starts_with("us.f4562.") && !f.starts_with("us.f4562.sche."));
        return;
    }

    if f.starts_with("us.capital_sales.")
        || f.starts_with("us.capital.")
        || f.starts_with("us.capital_loss.")
        || f.starts_with("us.investment.")
    {
        q.stage = Some("income".into());
        q.topic = Some("investments".into());
        q.order = 300;
        if f == "us.capital_loss.prior.taxable_income" {
            q.label = "Prior-year taxable income (for capital loss carryover worksheet)".into();
        }
        q.advanced = f.starts_with("us.investment.has_")
            || matches!(
                f,
                "us.capital.amt_basis_difference"
                    | "us.capital.distribution_review"
                    | "us.capital.market_discount_interest"
                    | "us.capital.unimplemented_form_inputs"
            )
            || f.contains("property1250")
            || f.contains("rate28_other");
        return;
    }

    if f.starts_with("us.ss.") || f.starts_with("us.retirement.") {
        q.stage = Some("income".into());
        q.topic = Some("retirement_income".into());
        q.order = 400;
        q.advanced = f.contains("lump_sum")
            || f.contains("treaty")
            || f.contains("terrorist")
            || f.contains("puerto_rico")
            || f.contains("coupled_ira")
            || f.contains("repayment")
            || f.contains("unsupported")
            || f.contains("historical_")
            || f.contains("prior_hsa_excess")
            || f.contains("prior_roth_excess")
            || f.contains("prior_traditional_excess")
            || f.contains("exception_");
        return;
    }

    if f == "us.prior_year.itemized_deductions" || f.starts_with("us.sch1.") {
        q.stage = Some("income".into());
        q.topic = Some("other_income".into());
        q.order = if f == "us.prior_year.itemized_deductions" {
            450
        } else {
            470
        };
        if f == "us.prior_year.itemized_deductions" {
            q.label = "Did you itemize deductions on your 2024 federal return?".into();
            q.advanced = false;
        } else {
            q.advanced = !matches!(f, "us.sch1.l8b" | "us.sch1.l21");
        }
        return;
    }

    // 4. Deductions topics
    if f.starts_with("us.scha.mortgage.") || f.starts_with("us.scha.taxes.") {
        q.stage = Some("deductions".into());
        q.topic = Some("itemized_home".into());
        q.order = 100;
        q.advanced = matches!(
            f,
            "us.scha.mortgage.average_is_eligible"
                | "us.scha.mortgage.average_method"
                | "us.scha.mortgage.average_vintage"
                | "us.scha.mortgage.annual_rate"
                | "us.scha.mortgage.annual_rate_percent"
                | "us.scha.mortgage.first_balance"
                | "us.scha.mortgage.last_balance"
                | "us.scha.mortgage.grandfathered_average"
                | "us.scha.mortgage.older_acquisition_average"
                | "us.scha.mortgage.newer_acquisition_average"
                | "us.scha.mortgage.has_nonacquisition_proceeds"
        ) || f.contains(".points.");
        return;
    }

    if f.starts_with("us.scha.charity.") {
        q.stage = Some("deductions".into());
        q.topic = Some("itemized_charity".into());
        q.order = 200;
        q.advanced = f.contains(".carryover.")
            || f.contains("elects_50pct_basis")
            || f.contains("has_complex_carryover");
        return;
    }

    if f.starts_with("us.f8283.") {
        q.stage = Some("deductions".into());
        q.topic = Some("charity_f8283".into());
        q.order = 250;
        // Surface only row 0 Section A core fields in the opt-in topic; keep additional rows
        // (1..4) and Section B appraisal overrides searchable in Advanced Fields.
        let is_row0_core = f.starts_with("us.f8283.a.l1.0.")
            && matches!(
                f.strip_prefix("us.f8283.a.l1.0."),
                Some(
                    "donee"
                        | "description"
                        | "date_contributed"
                        | "date_acquired"
                        | "acquisition_manner"
                        | "basis"
                        | "fmv"
                        | "fmv_method"
                        | "category"
                        | "is_clothing_or_household"
                        | "is_good_used_condition"
                        | "acknowledgment"
                        | "is_vehicle"
                )
            );
        q.advanced = !is_row0_core;
        return;
    }

    if f.starts_with("us.scha.medical.") {
        q.stage = Some("deductions".into());
        q.topic = Some("itemized_medical".into());
        q.order = 300;
        q.advanced = false;
        return;
    }

    if f.starts_with("us.scha.") {
        q.stage = Some("deductions".into());
        q.topic = Some("itemized_home".into());
        q.order = 350;
        q.advanced = true;
        return;
    }

    if f.starts_with("us.hsa.") {
        q.stage = Some("deductions".into());
        q.topic = Some("hsa".into());
        q.order = 400;
        q.advanced = !matches!(
            f,
            "us.hsa.taxpayer.coverage"
                | "us.hsa.spouse.coverage"
                | "us.hsa.taxpayer.contributions"
                | "us.hsa.spouse.contributions"
                | "us.hsa.taxpayer.qualified_medical_expenses"
                | "us.hsa.spouse.qualified_medical_expenses"
        );
        return;
    }

    if f.starts_with("us.tips.") || f.starts_with("us.overtime.") || f.starts_with("us.car_loan.") {
        q.stage = Some("deductions".into());
        q.topic = Some("obbba_2025".into());
        q.order = 440;
        q.advanced = f.contains("allocable_deductions") || f.contains("multiple_employers");
        return;
    }

    if f.starts_with("us.ira.") || f.starts_with("us.f8880.") {
        q.stage = Some("deductions".into());
        q.topic = Some("retirement_contrib".into());
        q.order = 480;
        q.advanced = f.contains("appendix_b")
            || f.contains("nondeductible")
            || f.contains("recharacteriz")
            || f.contains("rollover")
            || f.contains("basis")
            || f.contains("non_joint_years")
            || f.contains("additional_")
            || f.contains("all_contributions_in_2026")
            || f.contains("disaster_distributions")
            || f.contains("excise_year_end_value")
            || f.contains("has_unsupported_situation")
            || f.contains("roth_first_home");
        return;
    }

    // 5. Other Taxes, Foreign & Payments
    if f.starts_with("us.foreign_account.") {
        q.stage = Some("other".into());
        q.topic = Some("foreign_accounts".into());
        q.order = 100;
        q.advanced = false;
        return;
    }

    if f.starts_with("us.f8962.") || f.starts_with("us.1095a.") {
        q.stage = Some("deductions".into());
        q.topic = Some("f8962".into());
        q.order = 450;
        return;
    }

    if f.starts_with("us.f4797.") || f.starts_with("us.f8814.") || f.starts_with("us.f8615.") {
        q.stage = Some("income".into());
        q.topic = Some("investments".into());
        q.order = 360;
        return;
    }

    if f.starts_with("us.f5695.") || f.starts_with("us.f8839.") {
        q.stage = Some("deductions".into());
        q.topic = Some("other_credits".into());
        q.order = 460;
        return;
    }

    if f.starts_with("us.f8829.") || f.starts_with("us.f461.") {
        q.stage = Some("income".into());
        q.topic = Some("self_employment".into());
        q.order = 195;
        return;
    }

    if f.starts_with("us.schh.") {
        q.stage = Some("other".into());
        q.topic = Some("payments_penalties".into());
        q.order = 360;
        return;
    }

    if f.starts_with("us.foreign_tax.") || f.starts_with("us.f1116.") || f.starts_with("us.f2555.")
    {
        q.stage = Some("other".into());
        q.topic = Some("foreign_tax".into());
        q.order = if f.starts_with("us.f2555.") {
            220
        } else if f.starts_with("us.f1116.") {
            210
        } else {
            200
        };
        if !f.starts_with("us.f2555.") {
            q.advanced = false;
        }
        return;
    }

    if f.starts_with("us.payment.")
        || f.starts_with("us.prior.")
        || f.starts_with("us.f2210.")
        || f.starts_with("us.es2026.")
    {
        q.stage = Some("other".into());
        q.topic = Some("payments_penalties".into());
        q.order = if f == "us.payment.amount_enclosed" {
            300
        } else {
            320
        };
        if f == "us.payment.amount_enclosed" {
            q.label = "Amount you plan to enclose by check or money order (enter $0 if paying online or due a refund)".into();
            q.advanced = false;
        } else {
            q.advanced = f.starts_with("us.f2210.") || f.starts_with("us.es2026.");
        }
        return;
    }

    // 6. Remaining rare/specialty IRS form inputs -> Advanced drawer
    q.stage = Some("other".into());
    q.topic = Some("advanced".into());
    q.order = 900;
    q.advanced = true;
}

/// Applies plain-English stages, topics, ordering, help text, and conditional visibility to all
/// Federal questions registered by `t4a_fed_2025::rules::register`.
pub fn apply(interview: &mut InterviewRegistry) {
    for q in interview.questions_mut() {
        if q.section != "federal" {
            continue;
        }
        let original_label = q.label.clone();
        let raw_label = q
            .fact
            .strip_prefix("us.")
            .unwrap_or(&q.fact)
            .replace(['.', '_'], " ");
        let was_uncurated_label = original_label.eq_ignore_ascii_case(&raw_label);

        configure_domain_question(q);

        // Preserve any curated plain-English label set by configure_domain_question; only
        // humanize labels that were still raw fact-ID strings.
        if was_uncurated_label && q.label == original_label {
            q.label = humanize_fact_label(&q.fact);
        }

        // Hide remaining unexpanded wildcards (e.g. us.scha.charity.*.*, us.foreign_account.*.*)
        // from normal guided steps while keeping active 1099-to-business links visible once added.
        if q.fact.contains(".*") && !q.fact.ends_with(".schc") {
            q.advanced = true;
        }

        // Gate any spouse-specific input that does not already carry an explicit condition.
        if q.condition.is_none()
            && (q.fact.contains(".spouse.") || q.fact.starts_with("us.spouse."))
        {
            q.condition = Some(Arc::new(spouse_visible));
        }

        if q.help.as_ref().is_none_or(String::is_empty) {
            q.help = Some(format!(
                "Enter this value if it applies to your 2025 return. See {}.",
                q.citation
                    .as_deref()
                    .unwrap_or("IRS Form 1040 instructions")
            ));
        }
        if q.citation.as_ref().is_none_or(String::is_empty) {
            q.citation = Some("Form 1040 (2025) instructions".into());
        }
    }

    // Register taxpayer, address, and spouse identity inputs after domain classification so
    // their curated `personal` stage/topics and ordering are preserved intact.
    add_identity_questions(interview);
}
