//! Guided stage, topic, ordering, plain-English labels, and gating catalog for New York TY2025
//! (Form IT-201, IT-203, NYC/Yonkers, IT-213/214/215/216/272, and IT-196/IT-225).

use std::sync::Arc;
use t4a_graph::Graph;
use t4a_model::{InterviewRegistry, QuestionDef, interview::humanize_fact_label};

fn not_full_year_resident(g: &Graph) -> bool {
    g.get_value("ny.residency").as_str() != Some("full_year_resident")
}

fn configure_question(q: &mut QuestionDef) {
    let fact = q.fact.clone();
    let f = fact.as_str();
    q.stage = Some("state".into());

    // Core New York questions shown immediately at top of New York step
    if let Some(order) = match f {
        "ny.residency" => Some(5),
        "ny.filing_status" => Some(10),
        "ny.county" => Some(15),
        "ny.school_district.name" => Some(20),
        "ny.school_district.code" => Some(25),
        "ny.sales_use_tax" => Some(30),
        "ny.nyc.full_year_resident" => Some(35),
        "ny.nyc.living_quarters" => Some(40),
        "ny.yonkers.full_year_resident" => Some(45),
        "ny.yonkers.living_quarters" => Some(50),
        _ => None,
    } {
        q.topic = Some("state_core".into());
        q.order = order;
        q.advanced = false;
        return;
    }

    // NYC & Yonkers / MCTMT topic
    if f.starts_with("ny.nyc.")
        || f == "ny.nyc_resident"
        || f == "ny.nyc_residency"
        || f.starts_with("ny.yonkers")
        || f.starts_with("ny.mctmt")
    {
        q.topic = Some("state_nyc_yonkers".into());
        q.order = 120;
        q.advanced = f == "ny.nyc.tax_withheld"
            || f.contains("it360_1")
            || f.contains("it201att")
            || f.starts_with("ny.y203.");
        if f.starts_with("ny.y203.") {
            q.topic = Some("state_nonresident".into());
            q.condition = Some(Arc::new(not_full_year_resident));
        }
        return;
    }

    // Nonresident / Part-Year IT-203, IT-203-B, IT-203-ATT, IT-360.1
    if f.starts_with("ny.it203")
        || f.starts_with("ny.it360_1")
        || f.starts_with("ny.part_year.")
        || f.starts_with("ny.y203")
    {
        q.topic = Some("state_nonresident".into());
        q.order = 410;
        // Keep questions registered until the user confirms `full_year_resident` so API tests
        // inspecting IT-203 / IT-360.1 registration before setting `ny.residency` still find them.
        q.condition = Some(Arc::new(not_full_year_resident));
        q.advanced = !matches!(
            f,
            "ny.it203.required"
                | "ny.it203.item_b"
                | "ny.it203.item_g_date_tp"
                | "ny.it203.item_g_status_tp"
                | "ny.it203.item_h_days"
        );
        return;
    }

    // New York State Credits (IT-213, IT-214, IT-215, IT-216, IT-272, IT-209, IT-112-R)
    if f.starts_with("ny.it213.")
        || f.starts_with("ny.it214.")
        || f.starts_with("ny.it215.")
        || f.starts_with("ny.it216.")
        || f.starts_with("ny.it272.")
        || f.starts_with("ny.it209.")
        || f.starts_with("ny.it112r.")
        || matches!(
            f,
            "ny.empire_state_child_credit_it213"
                | "ny.real_property_tax_credit_it214"
                | "ny.eic_it215"
                | "ny.nys_earned_income_credit_it215"
                | "ny.nyc_earned_income_credit_it215"
                | "ny.child_care_credit_it216"
                | "ny.college_tuition_credit_it272"
                | "ny.noncustodial_eic_it209"
                | "ny.noncustodial_parent_eic_it209"
                | "ny.resident_credit_it112r"
        )
    {
        q.topic = Some("state_credits".into());
        q.order = 210;
        q.advanced = !f.ends_with(".claim_credit");
        return;
    }

    // Itemized deductions & NY modifications (IT-196, IT-225, 529, US interest, pensions)
    if f == "ny.deduction_choice"
        || f.starts_with("ny.it196.")
        || f.starts_with("ny.it225.")
        || f.starts_with("ny.529_")
        || f.starts_with("ny.nys_529_")
        || f.starts_with("ny.pension_")
        || f == "ny.us_obligation_interest"
        || f == "ny.bond_interest_non_ny"
        || f == "ny.public_employee_414h"
    {
        q.topic = Some("state_itemized".into());
        q.order = 310;
        q.advanced = !matches!(
            f,
            "ny.deduction_choice"
                | "ny.nys_529_contributions"
                | "ny.us_obligation_interest"
                | "ny.pension_nys_govt"
        );
        return;
    }

    // Everything else (IT-201-ATT, IT-2105.9, IT-227 overrides, etc.) -> State Other (Advanced)
    q.topic = Some("state_other".into());
    q.order = 900;
    q.advanced = true;
}

/// Applies plain-English topics, ordering, labels, and gating to New York questions.
pub fn apply(registry: &mut InterviewRegistry) {
    for q in registry.questions_mut() {
        if q.section != "new_york" {
            continue;
        }
        let original_label = q.label.clone();
        let raw_with = q.fact.replace(['.', '_'], " ");
        let raw_without = q
            .fact
            .strip_prefix("ny.")
            .unwrap_or(&q.fact)
            .replace(['.', '_'], " ");
        let was_uncurated = original_label.eq_ignore_ascii_case(&raw_with)
            || original_label.eq_ignore_ascii_case(&raw_without);

        configure_question(q);

        if was_uncurated && q.label == original_label {
            q.label = humanize_fact_label(&q.fact);
        }
        if q.help.as_ref().is_none_or(String::is_empty) {
            q.help = Some(format!(
                "New York return input. See {}.",
                q.citation
                    .as_deref()
                    .unwrap_or("Form IT-201 Instructions (2025)")
            ));
        }
        if q.citation.as_ref().is_none_or(String::is_empty) {
            q.citation = Some("Form IT-201 Instructions (2025)".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use t4a_graph::{Graph, Value};
    use t4a_model::InterviewRegistry;
    use t4a_state::StateModule;

    #[test]
    fn new_york_catalog_curates_core_questions_and_gates_it203_when_full_year_selected() {
        let ny = crate::NewYork2025;
        let mut g = Graph::new();
        ny.register_rules(&mut g).unwrap();
        let mut reg = InterviewRegistry::new();
        ny.register_interview(&mut reg);

        let initial = reg.get_page(Some("new_york"), &g).unwrap();
        assert!(
            initial
                .questions
                .iter()
                .any(|q| q.fact == "ny.it203.required")
        );
        let core_count = initial
            .questions
            .iter()
            .filter(|q| q.topic.as_deref() == Some("state_core") && !q.advanced)
            .count();
        assert_eq!(core_count, 10);

        g.set_value("ny.residency", Value::Enum("full_year_resident".into()));
        let full_year = reg.get_page(Some("new_york"), &g).unwrap();
        assert!(
            !full_year
                .questions
                .iter()
                .any(|q| q.fact.starts_with("ny.it203."))
        );
    }
}
