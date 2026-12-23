//! Guided stage, topic, ordering, and plain-English labels for California TY2026 Form 540
//! and Schedule CA (540) Part II.

use std::sync::Arc;
use t4a_graph::Graph;
use t4a_model::{InterviewRegistry, QuestionDef, interview::humanize_fact_label};

fn needs_ca_direct_capital_loss_carryover(g: &Graph) -> bool {
    g.get_value("ca.capital_loss.same_as_federal").as_bool() == Some(false)
        || !g
            .get_value("ca.capital_loss.prior.direct_carryover")
            .is_absent()
}

fn configure_question(q: &mut QuestionDef) {
    let f = q.fact.clone();
    let f = f.as_str();
    q.stage = Some("state".into());

    if let Some(order) = match f {
        "ca.residency" | "ca.residency.status" => Some(5),
        "ca.filing_status" => Some(10),
        "ca.ftb3532.confirmed" => Some(15),
        "ca.health_coverage.full_year" => Some(20),
        "ca.dependents.count" => Some(25),
        "ca.is_registered_domestic_partner" => Some(30),
        "ca.spouse.itemizes" => Some(32),
        "ca.renters.paid_rent_half_year" => Some(35),
        "ca.use_tax.method" => Some(40),
        _ => None,
    } {
        q.topic = Some("state_core".into());
        q.order = order;
        q.advanced = f == "ca.residency.status";
        return;
    }

    if f.starts_with("ca.ftb3532.") {
        q.topic = Some("state_core".into());
        q.order = 18;
        q.advanced = true;
        return;
    }

    if f.starts_with("ca.f540nr.") || f.starts_with("ca.schcanr.") {
        q.topic = Some("state_residency_nr".into());
        q.order = 50;
        q.advanced = false;
        return;
    }

    if f.starts_with("ca.hsa.")
        || f.starts_with("ca.interest.")
        || f.starts_with("ca.dividends.")
        || f.starts_with("ca.capital_gains.")
        || f.starts_with("ca.business.")
        || f.starts_with("ca.rental.")
        || f.starts_with("ca.ftb3801.")
        || f.starts_with("ca.ftb3885a.")
        || f.starts_with("ca.alimony.")
        || f.starts_with("ca.itemized.")
        || f.starts_with("ca.charity.")
        || f.starts_with("ca.schd.")
        || f.starts_with("ca.capital_loss.")
        || f.starts_with("ca.capital_sales.")
        || f == "ca.mfs_lived_apart_all_year"
    {
        q.topic = Some("state_adjustments".into());
        q.order = match f {
            "ca.capital_loss.same_as_federal" => 125,
            "ca.capital_loss.prior.direct_carryover" => 126,
            _ => 120,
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
                | "ca.itemized.home_equity_average"
                | "ca.itemized.home_equity_interest"
        );
        return;
    }

    if f.starts_with("ca.renters.")
        || f.starts_with("ca.renters_credit.")
        || f.starts_with("ca.ftb3506.")
        || f == "ca.taxpayer.earned_income"
        || f == "ca.spouse.earned_income"
    {
        q.topic = Some("state_credits".into());
        q.order = 210;
        q.advanced = f != "ca.renters.paid_rent_half_year";
        return;
    }

    if f.starts_with("ca.use_tax.") {
        q.topic = Some("state_use_tax".into());
        q.order = 260;
        q.advanced = true;
        return;
    }

    if f.starts_with("ca.estimated_payments")
        || f.starts_with("ca.withholding_")
        || f.starts_with("ca.refund.")
        || f.starts_with("ca.contributions.")
    {
        q.topic = Some("state_payments".into());
        q.order = 310;
        q.advanced = !matches!(f, "ca.estimated_payments_made" | "ca.withholding_592b_593");
        return;
    }

    q.topic = Some("state_other".into());
    q.order = 400;
    q.advanced = true;
}

/// Applies stage, topic, ordering, and readable labels to California TY2026 questions.
pub fn apply(registry: &mut InterviewRegistry) {
    for q in registry.questions_mut() {
        if q.section == "california" || q.fact.starts_with("ca.") {
            configure_question(q);
            if q.label.starts_with("ca ") {
                q.label = humanize_fact_label(&q.fact);
            }
        }
    }
}
