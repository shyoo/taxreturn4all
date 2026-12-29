//! TY2026 Standard Deduction (`Rev. Proc. 2025-32 § 4.14`, `Pub 505 Worksheet 2-4`).

use super::{attained_age_by_year_end, bool_node, int_node, money, person_death_date, status};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{
    StandardDeductionParams, compute_additional_standard_deduction, compute_standard_deduction,
    count_additional_std_ded_conditions,
};

const CITE: &str = "irs.rp-25-32.2025 § 4.14, p. 18; irs.p505.2026, Worksheet 2-4, p. 35; congress.pl119-21.2025 § 70102, pp. 88-89";

fn is_65_or_older(c: &EvalContext, person: &str) -> bool {
    let Some(dob) = c.get_date(&format!("us.{person}.dob")) else {
        return false;
    };
    attained_age_by_year_end(dob, person_death_date(c, person), 65)
}

/// Registers Form 1040 lines 12a-12d and `us.std_deduction.*` nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    bool_node(
        g,
        "us.std_ded.taxpayer_65_or_older",
        "Taxpayer born before Jan 2, 1962 (age 65+)",
        "Day-before-65th-birthday attainment rule (`dob < 1962-01-02`, subject to 2026 death date)",
        CITE,
        &["us.taxpayer.dob", "us.taxpayer.date_of_death"],
        |c| is_65_or_older(c, "taxpayer"),
    )?;

    bool_node(
        g,
        "us.std_ded.spouse_65_or_older",
        "Spouse born before Jan 2, 1962 (age 65+)",
        "Day-before-65th-birthday attainment rule (`dob < 1962-01-02`, subject to 2026 death date)",
        CITE,
        &[
            "us.spouse.dob",
            "us.spouse.date_of_death",
            "us.taxpayer.spouse_date_of_death",
        ],
        |c| is_65_or_older(c, "spouse"),
    )?;

    int_node(
        g,
        "us.std_ded.additional_count",
        "Age 65+ and blind condition count",
        "Count of checked boxes across taxpayer/spouse 65+ and blind conditions",
        CITE,
        &[
            "us.filing_status",
            "us.std_ded.taxpayer_65_or_older",
            "us.std_ded.spouse_65_or_older",
            "us.taxpayer.is_blind",
            "us.spouse.is_blind",
        ],
        |c| {
            let fs = status(c);
            count_additional_std_ded_conditions(
                c.get_bool("us.std_ded.taxpayer_65_or_older"),
                c.get_bool("us.taxpayer.is_blind"),
                matches!(fs, FilingStatus::Mfj | FilingStatus::Mfs),
                c.get_bool("us.std_ded.spouse_65_or_older"),
                c.get_bool("us.spouse.is_blind"),
            )
        },
    )?;

    bool_node(
        g,
        "us.std_ded.ineligible",
        "Ineligible for standard deduction (§ 63(c)(6))",
        "MFS where spouse itemizes or dual-status/nonresident alien",
        CITE,
        &[
            "us.filing_status",
            "us.spouse.itemizes_separate",
            "us.taxpayer.is_dual_status",
        ],
        |c| {
            (status(c) == FilingStatus::Mfs && c.get_bool("us.spouse.itemizes_separate"))
                || c.get_bool("us.taxpayer.is_dual_status")
        },
    )?;

    money(
        g,
        "us.std_deduction.basic",
        "Basic standard deduction before age/blindness/dependent cap",
        "Single/MFS $16,100; MFJ/QSS $32,200; HOH $24,150",
        CITE,
        &["us.filing_status"],
        |c| Params::load().standard_deduction.basic(status(c)),
    )?;

    money(
        g,
        "us.std_deduction.additional",
        "Additional standard deduction for 65+ or blindness",
        "$2,050 unmarried (Single/HOH) or $1,650 married (MFJ/MFS/QSS) per condition",
        CITE,
        &["us.filing_status", "us.std_ded.additional_count"],
        |c| {
            let p = Params::load();
            let count = c.get_integer("us.std_ded.additional_count");
            Money::from_cents(compute_additional_standard_deduction(
                p.standard_deduction.additional(status(c)).cents(),
                count,
            ))
        },
    )?;

    money(
        g,
        "us.std_deduction.total",
        "TY2026 Standard Deduction",
        "Basic + additional age/blind amounts, limited for dependents and zeroed if § 63(c)(6) ineligible",
        CITE,
        &[
            "us.filing_status",
            "us.std_ded.ineligible",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.spouse.can_be_claimed_as_dependent",
            "us.std_deduction.basic",
            "us.std_deduction.additional",
            "us.documents.wages",
            "us.schc.total_net_profit",
        ],
        |c| {
            let p = Params::load();
            let fs = status(c);
            let basic = c.get_money("us.std_deduction.basic");
            let additional = c.get_money("us.std_deduction.additional");
            let dependent = c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || (fs == FilingStatus::Mfj && c.get_bool("us.spouse.can_be_claimed_as_dependent"));
            let earned =
                c.get_money("us.documents.wages") + c.get_money("us.schc.total_net_profit");
            Money::from_cents(compute_standard_deduction(
                c.get_bool("us.std_ded.ineligible"),
                dependent,
                additional.cents(),
                earned.cents(),
                StandardDeductionParams {
                    basic_cents: basic.cents(),
                    additional_per_condition_cents: p.standard_deduction.additional(fs).cents(),
                    dependent_min_cents: p.standard_deduction.dependent_min.cents(),
                    dependent_earned_add_cents: p.standard_deduction.dependent_earned_add.cents(),
                },
            ))
        },
    )?;

    Ok(())
}
