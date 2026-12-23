//! Guided stage, topic, ordering, plain-English label, and nonresident-gating catalog for
//! California TY2025 (Form 540 / Form 540NR / FTB 3532 / FTB 3514 / FTB 3506).

use std::sync::Arc;
use t4a_graph::Graph;
use t4a_model::{InterviewRegistry, QuestionDef, interview::humanize_fact_label};

fn is_ca_nonresident_or_part_year(g: &Graph) -> bool {
    matches!(
        g.get_value("ca.residency.status").as_str(),
        Some("nonresident" | "part_year" | "part_year_resident")
    ) || matches!(
        g.get_value("ca.residency").as_str(),
        Some("nonresident" | "part_year" | "part_year_resident")
    )
}

fn is_ca_hoh_box1f(g: &Graph) -> bool {
    g.get_value("ca.f540.l4.hoh").as_bool() == Some(true)
        && g.get_value("ca.ftb3532.marital_status").as_str() == Some("married_lived_together")
}

fn needs_ca_direct_capital_loss_carryover(g: &Graph) -> bool {
    g.get_value("ca.capital_loss.same_as_federal").as_bool() == Some(false)
        || !g
            .get_value("ca.capital_loss.prior.direct_carryover")
            .is_absent()
}

fn configure_question(q: &mut QuestionDef) {
    let fact = q.fact.clone();
    let f = fact.as_str();
    q.stage = Some("state".into());

    // Core full-year CA questions shown at the top of the California step
    match f {
        "ca.residency.status" => {
            q.topic = Some("state_core".into());
            q.order = 5;
            q.label = "California residency status (Form 540 vs Form 540NR)".into();
            q.advanced = false;
            return;
        }
        "ca.residency" => {
            q.topic = Some("state_core".into());
            q.order = 10;
            q.advanced = false;
            return;
        }
        "ca.filing_status" => {
            q.topic = Some("state_core".into());
            q.order = 15;
            q.label = "California filing status".into();
            q.advanced = false;
            return;
        }
        "ca.health_coverage.full_year" => {
            q.topic = Some("state_core".into());
            q.order = 20;
            q.advanced = false;
            return;
        }
        "ca.renters.paid_rent_half_year" => {
            q.topic = Some("state_core".into());
            q.order = 25;
            q.advanced = false;
            return;
        }
        "ca.use_tax.method" => {
            q.topic = Some("state_core".into());
            q.order = 30;
            q.advanced = false;
            return;
        }
        "ca.dependents.count" => {
            q.topic = Some("state_core".into());
            q.order = 35;
            q.advanced = false;
            return;
        }
        "ca.is_registered_domestic_partner" => {
            q.topic = Some("state_core".into());
            q.order = 40;
            q.label = "Are you in a California Registered Domestic Partnership (RDP)?".into();
            q.advanced = false;
            return;
        }
        _ => {}
    }

    if f.starts_with("ca.ftb3532.") {
        q.topic = Some("state_core".into());
        q.order = if f.contains(".lived_together.") {
            55
        } else {
            50
        };
        if f.starts_with("ca.ftb3532.lived_together.") {
            q.condition = Some(Arc::new(is_ca_hoh_box1f));
        }
        q.advanced = f.contains(".person.");
        return;
    }

    // Nonresident / part-year questions gated off full-year resident returns
    if f.starts_with("ca.schcanr.")
        || f.starts_with("ca.f540nr.")
        || f.starts_with("ca.renters_credit.")
        || f.starts_with("ca.schp_nr.")
        || f == "ca.interest.resident_amount"
        || f == "ca.dividends.resident_amount"
        || f == "ca.capital_gains.resident_amount"
        || f == "ca.capital_gains.nonresident_ca_amount"
        || f == "ca.business.resident_net_income"
        || f == "ca.business.nonresident_ca_net_income"
        || f == "ca.rental.resident_net_income"
        || f == "ca.rental.nonresident_ca_net_income"
    {
        q.topic = Some("state_nonresident".into());
        q.order = 120;
        q.condition = Some(Arc::new(is_ca_nonresident_or_part_year));
        q.advanced = !matches!(
            f,
            "ca.f540nr.domicile_state"
                | "ca.f540nr.days_in_ca"
                | "ca.f540nr.owned_ca_real_property"
                | "ca.f540nr.residency_from"
                | "ca.f540nr.residency_to"
                | "ca.f540nr.nonresident_full_year_state"
                | "ca.schcanr.l1a.ca_source"
                | "ca.renters_credit.eligible"
                | "ca.renters_credit.months_in_ca"
        );
        return;
    }

    // California Credits (CalEITC FTB 3514, Young Child, Child & Dependent Care FTB 3506)
    if f.starts_with("ca.ftb3514.")
        || f.starts_with("ca.ftb3506.")
        || f.starts_with("ca.f3506.")
        || f.starts_with("ca.special_credit.")
        || f.starts_with("ca.other_state_tax_credit.")
        || f.starts_with("ca.refundable_credit.")
    {
        q.topic = Some("state_credits".into());
        q.order = 210;
        q.advanced = !matches!(
            f,
            "ca.ftb3514.opt_out"
                | "ca.ftb3514.eligibility_confirmed"
                | "ca.ftb3514.prior_disallowance"
                | "ca.ftb3514.young_child_qualifies"
                | "ca.ftb3514.qualifying_children_count"
                | "ca.ftb3514.investment_income"
                | "ca.ftb3506.expenses_paid"
                | "ca.ftb3506.qualifying_persons_count"
        );
        return;
    }

    // California Income & Deduction Adjustments (HSA differences, Schedule D / capital loss carryover, charity, rental depreciation)
    if f.starts_with("ca.hsa.")
        || f.starts_with("ca.charity.")
        || f.starts_with("ca.adjustments.")
        || f.starts_with("ca.itemized.")
        || f.starts_with("ca.rental.")
        || f.starts_with("ca.ftb3801.")
        || f.starts_with("ca.ftb3885a.")
        || f.starts_with("ca.schd.")
        || f.starts_with("ca.capital_loss.")
        || f.starts_with("ca.capital_sales.")
        || f.starts_with("ca.interest.")
        || f.starts_with("ca.dividends.")
        || f.starts_with("ca.alimony")
        || f == "ca.mfs_lived_apart_all_year"
    {
        q.topic = Some("state_adjustments".into());
        q.order = match f {
            "ca.capital_loss.same_as_federal" => 315,
            "ca.capital_loss.prior.direct_carryover" => 316,
            _ => 310,
        };
        if f == "ca.capital_loss.prior.direct_carryover" {
            q.condition = Some(Arc::new(needs_ca_direct_capital_loss_carryover));
        }
        q.advanced = !matches!(
            f,
            "ca.hsa.interest"
                | "ca.hsa.dividends"
                | "ca.hsa.capital_gain"
                | "ca.capital_loss.same_as_federal"
                | "ca.capital_loss.prior.direct_carryover"
                | "ca.charity.carryover_same_as_federal"
                | "ca.mfs_lived_apart_all_year"
        );
        return;
    }

    // Remaining rare CA inputs -> State Other (Advanced)
    q.topic = Some("state_other".into());
    q.order = 900;
    q.advanced = true;
}

/// Applies plain-English topics, ordering, labels, and NR gating to California questions.
pub fn apply(registry: &mut InterviewRegistry) {
    for q in registry.questions_mut() {
        if q.section != "california" {
            continue;
        }
        let original_label = q.label.clone();
        let raw_with = q.fact.replace(['.', '_'], " ");
        let raw_without = q
            .fact
            .strip_prefix("ca.")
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
                "California return input. See {}.",
                q.citation.as_deref().unwrap_or("FTB 540 Booklet (2025)")
            ));
        }
        if q.citation.as_ref().is_none_or(String::is_empty) {
            q.citation = Some("FTB 540 Booklet (2025)".into());
        }
    }
}

#[cfg(test)]
mod tests {
    use t4a_graph::{Graph, Value};
    use t4a_model::InterviewRegistry;
    use t4a_state::StateModule;

    #[test]
    fn resident_california_hides_nonresident_questions_until_selected() {
        let ca = crate::California2025;
        let mut g = Graph::new();
        ca.register_rules(&mut g).unwrap();
        let mut reg = InterviewRegistry::new();
        ca.register_interview(&mut reg);

        let full_year = reg.get_page(Some("california"), &g).unwrap();
        assert!(
            !full_year
                .questions
                .iter()
                .any(|q| q.fact.starts_with("ca.schcanr.") || q.fact.starts_with("ca.f540nr.")),
            "full-year CA resident must not see Form 540NR / Schedule CA (540NR) questions"
        );
        let core_count = full_year
            .questions
            .iter()
            .filter(|q| q.topic.as_deref() == Some("state_core") && !q.advanced)
            .count();
        assert!(
            core_count <= 15,
            "expected <= 15 core CA questions, got {core_count}"
        );

        g.set_value("ca.residency.status", Value::Enum("nonresident".into()));
        let nr_page = reg.get_page(Some("california"), &g).unwrap();
        assert!(
            nr_page
                .questions
                .iter()
                .any(|q| q.fact == "ca.f540nr.domicile_state")
        );
        assert!(
            nr_page
                .questions
                .iter()
                .any(|q| q.fact == "ca.schcanr.l1a.ca_source")
        );
    }

    #[test]
    fn capital_loss_carryover_questions_are_visible_in_state_adjustments() {
        let ca = crate::California2025;
        let mut g = Graph::new();
        ca.register_rules(&mut g).unwrap();
        let mut reg = InterviewRegistry::new();
        ca.register_interview(&mut reg);

        let initial = reg.get_page(Some("california"), &g).unwrap();
        for id in ["ca.capital_loss.same_as_federal", "ca.hsa.capital_gain"] {
            let q = initial
                .questions
                .iter()
                .find(|q| q.fact == id)
                .unwrap_or_else(|| panic!("expected {id} to be visible"));
            assert_eq!(q.topic.as_deref(), Some("state_adjustments"), "{id}");
            assert!(!q.advanced, "{id} should not be advanced");
        }
        assert!(
            !initial
                .questions
                .iter()
                .any(|q| q.fact == "ca.capital_loss.prior.direct_carryover"),
            "direct carryover entry should stay hidden until same_as_federal is No"
        );

        g.set_value("ca.capital_loss.same_as_federal", Value::Bool(false));
        let expanded = reg.get_page(Some("california"), &g).unwrap();
        let direct = expanded
            .questions
            .iter()
            .find(|q| q.fact == "ca.capital_loss.prior.direct_carryover")
            .expect("direct carryover entry should appear when same_as_federal is false");
        assert_eq!(direct.topic.as_deref(), Some("state_adjustments"));
        assert!(!direct.advanced);
    }
}
