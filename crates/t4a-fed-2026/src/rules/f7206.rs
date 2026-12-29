//! Form 7206 — Self-Employed Health Insurance Deduction (`irs.i7206.2025`, `irs.rp-25-32.2025 § 4.27`).

use super::{anniversary_age_at_year_end, money, person_death_date};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{compute_f7206_ltc_deductible, compute_f7206_sehi_deduction};

const CITE: &str = "irs.i7206.2025; irs.rp-25-32.2025 § 4.27, p. 22";

/// Registers Form 7206 nodes feeding Schedule 1 line 17 (`us.f7206.l14`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f7206.health_insurance_premiums",
            "Self-employed health insurance premiums paid",
        ),
        (
            "us.f7206.ltc_premiums",
            "Self-employed qualified LTC premiums paid",
        ),
        (
            "us.f7206.ltc_spouse_premiums",
            "Spouse qualified LTC premiums paid",
        ),
        (
            "us.f7206.eligible_for_employer_plan",
            "Eligible for subsidized employer health plan",
        ),
        (
            "us.f7206.months_ineligible",
            "Months covered under Form 7206 without employer subsidy",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f7206.l2",
        "Qualified LTC premium deduction cap",
        "IRC § 213(d)(10) age-graded TY2026 LTC cap for taxpayer and spouse",
        CITE,
        &[
            "us.f7206.ltc_premiums",
            "us.f7206.ltc_spouse_premiums",
            "us.taxpayer.dob",
            "us.taxpayer.date_of_death",
            "us.spouse.dob",
            "us.spouse.date_of_death",
            "us.taxpayer.spouse_date_of_death",
        ],
        |c| {
            let p = Params::load();
            let tp_ltc = c.get_money("us.f7206.ltc_premiums");
            let tp_cap = c
                .get_date("us.taxpayer.dob")
                .map_or(p.ltc.age_40_or_less, |dob| {
                    p.ltc_cap(anniversary_age_at_year_end(
                        dob,
                        person_death_date(c, "taxpayer"),
                    ))
                });
            let sp_ltc = c.get_money("us.f7206.ltc_spouse_premiums");
            let sp_cap = c
                .get_date("us.spouse.dob")
                .map_or(p.ltc.age_40_or_less, |dob| {
                    p.ltc_cap(anniversary_age_at_year_end(
                        dob,
                        person_death_date(c, "spouse"),
                    ))
                });
            Money::from_cents(compute_f7206_ltc_deductible(
                tp_ltc.cents(),
                tp_cap.cents(),
                sp_ltc.cents(),
                sp_cap.cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f7206.l14",
        "Self-employed health insurance deduction",
        "Smaller of qualified premiums and net SE profit less deductible SE tax (Schedule 1 line 17)",
        CITE,
        &[
            "us.f7206.health_insurance_premiums",
            "us.f7206.l2",
            "us.f7206.eligible_for_employer_plan",
            "us.schc.total_net_profit",
            "us.schse.l13",
        ],
        |c| {
            Money::from_cents(compute_f7206_sehi_deduction(
                c.get_bool("us.f7206.eligible_for_employer_plan"),
                c.get_money("us.f7206.health_insurance_premiums").cents(),
                c.get_money("us.f7206.l2").cents(),
                c.get_money("us.schc.total_net_profit").cents(),
                c.get_money("us.schse.l13").cents(),
            ))
        },
    )?;

    Ok(())
}
