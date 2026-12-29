//! Earned Income Credit (`Rev. Proc. 2025-32 § 4.06`, `congress.usc26.2026 § 32`).
//!
//! Pending final `i1040gi (2026)` printed EIC Table intervals, EITC is computed directly
//! from the statutory phase-in / plateau / phaseout formula and emits a non-blocking
//! `Info` diagnostic whenever `us.eic.credit > $0`.

use super::{anniversary_age_at_year_end, money, person_death_date, status};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::eic::{EitcRowKernel, compute_statutory_eitc};

const CITE: &str =
    "irs.rp-25-32.2025 § 4.06(1)-(2), pp. 14-15; congress.usc26.2026 § 32; irs.p596.2025, p. 17";

fn statutory_eitc(fs: FilingStatus, children: usize, earned: Money, agi: Money) -> Money {
    let p = Params::load();
    let row = p.eitc_row(children);
    let start = if fs == FilingStatus::Mfj {
        row.phaseout_start_mfj
    } else {
        row.phaseout_start_other
    };
    Money::from_cents(compute_statutory_eitc(
        earned.cents(),
        agi.cents(),
        start.cents(),
        EitcRowKernel {
            credit_rate: ExactRate {
                num: row.credit_rate.numerator(),
                den: row.credit_rate.denominator(),
            },
            max_credit_cents: row.max_credit.cents(),
            phaseout_rate: ExactRate {
                num: row.phaseout_rate.numerator(),
                den: row.phaseout_rate.denominator(),
            },
        },
    ))
}

fn ssn_ok(c: &EvalContext, person: &str) -> bool {
    c.get_bool(&format!("us.{person}.ssn_valid_for_eic"))
        || c.get_bool(&format!("us.{person}.ssn_valid_for_employment"))
}

fn no_child_age_eligible(c: &EvalContext) -> bool {
    let p = Params::load();
    let in_range = |person: &str| {
        c.get_date(&format!("us.{person}.dob")).is_some_and(|dob| {
            let age = anniversary_age_at_year_end(dob, person_death_date(c, person));
            age >= p.eitc.no_child_min_age && age < p.eitc.no_child_max_age
        })
    };
    if status(c) == FilingStatus::Mfj {
        in_range("taxpayer") || in_range("spouse")
    } else {
        in_range("taxpayer")
    }
}

/// Registers EITC investment income, earned income, Worksheet B lines, and `us.eic.credit`.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.eic.opt_out", "Opt out of claiming EITC"),
        (
            "us.eic.include_combat_pay",
            "Elect to include combat pay in EIC earned income",
        ),
        (
            "us.eic.prior_disallowance",
            "Prior EITC disallowance (none/2_year/10_year)",
        ),
        (
            "us.eic.nonresident_alien",
            "Taxpayer or spouse is nonresident alien",
        ),
        (
            "us.main_home_in_us_over_half_year",
            "Main home in U.S. more than half of 2026",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.eic.investment_income",
        "EITC investment income",
        "Taxable interest + tax-exempt interest + ordinary dividends + net positive capital gains (Form 8814 lines 9/10 included via 1040 l3b/l7a) + Form 8814 line 12",
        CITE,
        &[
            "us.f1040.l2a",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l7a",
            "us.f8814.total_l12",
        ],
        |c| {
            c.get_money("us.f1040.l2a").non_negative()
                + c.get_money("us.f1040.l2b").non_negative()
                + c.get_money("us.f1040.l3b").non_negative()
                + c.get_money("us.f1040.l7a").non_negative()
                + c.get_money("us.f8814.total_l12").non_negative()
        },
    )?;

    money(
        g,
        "us.f1040.ws.eic_b.l1a",
        "EIC Worksheet B line 1a: Net SE profit",
        "Schedule C total net profit",
        CITE,
        &["us.schc.total_net_profit"],
        |c| c.get_money("us.schc.total_net_profit"),
    )?;
    super::copy(g, "us.f1040.ws.eic_b.l1d", "us.schse.l13", CITE)?;
    money(
        g,
        "us.f1040.ws.eic_b.l1e",
        "EIC Worksheet B line 1e: Net SE earned income",
        "Line 1a minus line 1d deductible SE tax",
        CITE,
        &["us.f1040.ws.eic_b.l1a", "us.f1040.ws.eic_b.l1d"],
        |c| c.get_money("us.f1040.ws.eic_b.l1a") - c.get_money("us.f1040.ws.eic_b.l1d"),
    )?;

    money(
        g,
        "us.eic.earned_income",
        "EITC earned income",
        "Wages (l1z) + optional combat pay + net SE earnings (l1e)",
        CITE,
        &[
            "us.f1040.l1z",
            "us.f1040.l1i",
            "us.eic.include_combat_pay",
            "us.f1040.ws.eic_b.l1e",
        ],
        |c| {
            let combat = if c.get_bool("us.eic.include_combat_pay") {
                c.get_money("us.f1040.l1i")
            } else {
                Money::ZERO
            };
            (c.get_money("us.f1040.l1z") + combat + c.get_money("us.f1040.ws.eic_b.l1e"))
                .non_negative()
        },
    )?;

    money(
        g,
        "us.eic.credit",
        "Earned Income Credit (Form 1040 line 27a)",
        "TY2026 statutory EITC (`Rev. Proc. 2025-32 § 4.06`); emits Info diagnostic when > $0",
        CITE,
        &[
            "us.eic.opt_out",
            "us.eic.prior_disallowance",
            "us.eic.nonresident_alien",
            "us.eic.qualifying_children",
            "us.eic.investment_income",
            "us.eic.earned_income",
            "us.f1040.l11b",
            "us.filing_status",
            "us.taxpayer.dob",
            "us.taxpayer.date_of_death",
            "us.spouse.dob",
            "us.spouse.date_of_death",
            "us.taxpayer.spouse_date_of_death",
            "us.taxpayer.ssn_valid_for_employment",
            "us.taxpayer.ssn_valid_for_eic",
            "us.spouse.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_eic",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.taxpayer.is_qualifying_child_of_another",
            "us.spouse.can_be_claimed_as_dependent",
            "us.spouse.is_qualifying_child_of_another",
            "us.main_home_in_us_over_half_year",
            "us.mfs.lived_apart_last_6_months",
            "us.spouse.lived_apart_all_year",
            "us.married.lived_apart_all_year",
            "us.f2555.filed",
        ],
        |c| {
            if c.get_bool("us.eic.opt_out")
                || c.get_bool("us.eic.nonresident_alien")
                || c.get_bool("us.f2555.filed")
            {
                return Money::ZERO;
            }
            if matches!(
                c.get_str("us.eic.prior_disallowance"),
                Some("2_year" | "10_year")
            ) {
                return Money::ZERO;
            }
            let p = Params::load();
            if c.get_money("us.eic.investment_income") > p.eitc.investment_income_limit {
                return Money::ZERO;
            }
            let fs = status(c);
            let children = c.get_integer("us.eic.qualifying_children").max(0) as usize;
            if fs == FilingStatus::Mfs {
                let separated = c.get_bool("us.mfs.lived_apart_last_6_months")
                    || c.get_bool("us.spouse.lived_apart_all_year")
                    || c.get_bool("us.married.lived_apart_all_year");
                if !(children > 0 && separated) {
                    return Money::ZERO;
                }
            }
            let earned = c.get_money("us.eic.earned_income");
            let agi = c.get_money("us.f1040.l11b");
            let tentative = statutory_eitc(fs, children, earned, agi);
            if tentative <= Money::ZERO {
                return Money::ZERO;
            }
            // Eligibility checks only reject if tentative > 0 (avoids spurious diagnostics when phased out).
            if !ssn_ok(c, "taxpayer") || (fs == FilingStatus::Mfj && !ssn_ok(c, "spouse")) {
                return Money::ZERO;
            }
            if c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                || c.get_bool("us.taxpayer.is_qualifying_child_of_another")
                || (fs == FilingStatus::Mfj
                    && (c.get_bool("us.spouse.can_be_claimed_as_dependent")
                        || c.get_bool("us.spouse.is_qualifying_child_of_another")))
            {
                return Money::ZERO;
            }
            if children == 0 {
                if !no_child_age_eligible(c) {
                    return Money::ZERO;
                }
                if c.get("us.main_home_in_us_over_half_year").as_bool() != Some(true) {
                    return Money::ZERO;
                }
            }
            c.emit_info(
                "EITC is computed from the exact TY2026 statutory formula (`Rev. Proc. 2025-32 § 4.06`); final `i1040gi (2026)` printed EIC Table midpoints may differ by a few dollars.",
                vec!["us.eic.credit".into()],
                Some(CITE.into()),
            );
            tentative
        },
    )?;

    Ok(())
}
