//! Guided stage, topic, ordering, and plain-English labels for New York TY2026 Form IT-201.

use t4a_model::{InterviewRegistry, QuestionDef, interview::humanize_fact_label};

fn configure_question(q: &mut QuestionDef) {
    let f = q.fact.clone();
    let f = f.as_str();
    q.stage = Some("state".into());

    if let Some(order) = match f {
        "ny.residency" => Some(5),
        "ny.filing_status" => Some(10),
        "ny.deduction_choice" => Some(15),
        "ny.county" => Some(20),
        "ny.school_district.name" => Some(25),
        "ny.school_district.code" => Some(30),
        "ny.sales_use_tax" => Some(35),
        "ny.nyc.full_year_resident" => Some(40),
        "ny.yonkers.full_year_resident" => Some(45),
        _ => None,
    } {
        q.topic = Some("state_core".into());
        q.order = order;
        q.advanced = false;
        return;
    }

    if f.starts_with("ny.nyc.")
        || f == "ny.nyc_resident"
        || f.starts_with("ny.yonkers.")
        || f.starts_with("ny.y203.")
        || f.starts_with("ny.mctmt.")
        || f.starts_with("ny.it360_1.")
    {
        q.topic = Some("state_nyc_yonkers".into());
        q.order = 120;
        q.advanced = f.contains("months_lived")
            || f.contains("days_spent")
            || f.contains("worked_in_")
            || f.starts_with("ny.y203.sch_")
            || f.starts_with("ny.mctmt.")
            || f.starts_with("ny.it360_1.");
        return;
    }

    if f == "ny.mfs_spouse_itemizes" || f.starts_with("ny.it196.") {
        q.topic = Some("state_itemized".into());
        q.order = 160;
        q.advanced = f.contains("home_equity");
        return;
    }

    if f.starts_with("ny.it213.") || f.starts_with("ny.it215.") || f.starts_with("ny.it112r.") {
        q.topic = Some("state_credits".into());
        q.order = 260;
        q.advanced = f.starts_with("ny.it112r.");
        return;
    }

    if f.starts_with("ny.it203.") || f.starts_with("ny.it203b.") || f == "ny.wages.resident_period"
    {
        q.topic = Some("state_nonresident".into());
        q.order = 110;
        q.advanced = f.starts_with("ny.it203b.");
        return;
    }

    if f.starts_with("ny.bond_")
        || f.starts_with("ny.public_employee_")
        || f.starts_with("ny.us_obligation")
        || f.starts_with("ny.pension_")
        || f.starts_with("ny.beneficiary_")
        || f.starts_with("ny.nys_529_")
        || f.starts_with("ny.529_")
        || f.starts_with("ny.state_local_tax_refund")
        || f.starts_with("ny.it225.")
    {
        q.topic = Some("state_modifications".into());
        q.order = 210;
        q.advanced = f.contains("prior_")
            || f.contains("nonqualified")
            || f.contains("beneficiary")
            || f.starts_with("ny.it225.");
        return;
    }

    if f.starts_with("ny.estimated_payments")
        || f.starts_with("ny.prior_year_overpayment")
        || f.starts_with("ny.extension_payment")
        || f.starts_with("ny.refund.")
    {
        q.topic = Some("state_payments".into());
        q.order = 310;
        q.advanced = f.starts_with("ny.refund.");
        return;
    }

    q.topic = Some("state_other".into());
    q.order = 400;
    q.advanced = true;
}

/// Applies stage, topic, ordering, and readable labels to New York TY2026 questions.
pub fn apply(registry: &mut InterviewRegistry) {
    for q in registry.questions_mut() {
        if q.fact.starts_with("ny.") {
            configure_question(q);
            if q.label.starts_with("ny ") {
                q.label = humanize_fact_label(&q.fact);
            }
        }
    }
}
