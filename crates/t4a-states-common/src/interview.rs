//! Standard Tier 1 resident interview registration helpers.

use t4a_model::{Choice, InterviewRegistry, QuestionDef, QuestionKind};

/// Registers the standard Tier 1 resident interview section and questions for a state:
/// - `<st>.residency` (`Choice`: full_year_resident / part_year_resident / nonresident)
/// - `<st>.estimated_payments` (`Money`)
/// - `<st>.other_state_credit_claimed` (`Bool`)
/// - `<st>.local_tax_applicable` (`Bool`, only when `has_local_tax` is `true`)
pub fn register_tier1_resident_interview(
    registry: &mut InterviewRegistry,
    state_code: &str,
    display_name: &str,
    citation: &str,
    has_local_tax: bool,
) {
    let st = state_code.to_ascii_lowercase();
    registry.add_section(st.clone(), format!("{display_name} resident return"));

    registry.register_question(
        QuestionDef::new(
            format!("{st}.residency"),
            QuestionKind::Choice,
            st.clone(),
            format!("{display_name} residency status"),
        )
        .with_topic("state_core")
        .with_choices(vec![
            Choice::new("full_year_resident", "Full-year resident"),
            Choice::new("part_year_resident", "Part-year resident"),
            Choice::new("nonresident", "Nonresident"),
        ])
        .with_citation(citation),
    );

    registry.register_question(
        QuestionDef::new(
            format!("{st}.estimated_payments"),
            QuestionKind::Money,
            st.clone(),
            format!("{display_name} estimated tax payments made"),
        )
        .with_topic("state_core")
        .with_citation(citation),
    );

    registry.register_question(
        QuestionDef::new(
            format!("{st}.other_state_credit_claimed"),
            QuestionKind::Bool,
            st.clone(),
            format!(
                "Claiming credit for income taxes paid to another state on {display_name} return"
            ),
        )
        .with_topic("state_core")
        .with_citation(citation),
    );

    if has_local_tax {
        registry.register_question(
            QuestionDef::new(
                format!("{st}.local_tax_applicable"),
                QuestionKind::Bool,
                st,
                format!("Subject to local or county income tax in {display_name}"),
            )
            .with_topic("state_core")
            .with_citation(citation),
        );
    }
}

/// Registers standard Tier 2 Other-State Tax Credit (OSTC) questions under `<st>`:
/// - `<st>.ostc.other_state` (`Text`, two-letter USPS state code)
/// - `<st>.ostc.qualifying_income` (`Money`, income taxed by both states)
/// - `<st>.ostc.tax_paid` (`Money`, net income tax liability paid to the other state)
pub fn register_tier2_ostc_interview(
    registry: &mut InterviewRegistry,
    state_code: &str,
    display_name: &str,
    citation: &str,
) {
    let st = state_code.to_ascii_lowercase();
    for (suffix, kind, label, help) in [
        (
            "ostc.other_state",
            QuestionKind::Text,
            format!("Other state code for {display_name} credit"),
            "Two-letter USPS postal code of the other taxing jurisdiction (e.g., NJ, NY, CA).",
        ),
        (
            "ostc.qualifying_income",
            QuestionKind::Money,
            format!("Income taxed by both {display_name} and the other state"),
            "Portion of income subject to income tax in both jurisdictions.",
        ),
        (
            "ostc.tax_paid",
            QuestionKind::Money,
            format!("Net income tax paid to the other state ({display_name} credit)"),
            "Net income tax liability shown on the other state's return (not W-2 withholding).",
        ),
    ] {
        registry.register_question(
            QuestionDef::new(format!("{st}.{suffix}"), kind, st.clone(), label)
                .with_topic("state_credits")
                .with_help(help)
                .with_citation(citation),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use t4a_graph::Graph;

    #[test]
    fn registers_tier1_questions_with_and_without_local_tax() {
        let mut reg_no_local = InterviewRegistry::new();
        register_tier1_resident_interview(
            &mut reg_no_local,
            "MA",
            "Massachusetts",
            "Form 1 Instructions (2025)",
            false,
        );
        let page = reg_no_local.get_page(Some("ma"), &Graph::new()).unwrap();
        let facts: Vec<&str> = page.questions.iter().map(|q| q.fact.as_str()).collect();
        assert_eq!(
            facts,
            vec![
                "ma.residency",
                "ma.estimated_payments",
                "ma.other_state_credit_claimed",
            ]
        );

        let mut reg_local = InterviewRegistry::new();
        register_tier1_resident_interview(
            &mut reg_local,
            "md",
            "Maryland",
            "Form 502 Instructions (2025)",
            true,
        );
        let page_md = reg_local.get_page(Some("md"), &Graph::new()).unwrap();
        let facts_md: Vec<&str> = page_md.questions.iter().map(|q| q.fact.as_str()).collect();
        assert_eq!(
            facts_md,
            vec![
                "md.residency",
                "md.estimated_payments",
                "md.other_state_credit_claimed",
                "md.local_tax_applicable",
            ]
        );
    }
}
