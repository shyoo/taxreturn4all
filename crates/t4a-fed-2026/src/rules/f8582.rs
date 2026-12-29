//! Form 8582: Passive Activity Loss Limitations — TY2026
//!
//! Citations: `congress.usc26.2026 § 469`, `irs.dft.f8582.2026`, `irs.p925.2025`.

use super::sche::MAX_RENTAL_PROPERTIES;
use super::*;
use crate::Phase2Params;
use t4a_money::ExactRate;
use t4a_tax_kernel::business_assets::{
    F8582AllowanceParamsKernel, compute_f8582_base_limit, compute_f8582_max_allowance,
    compute_f8582_part1, compute_f8582_phased_allowance, compute_f8582_property_allowed_loss,
    compute_f8582_property_unallowed_loss, compute_f8582_special_allowance,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn allowance_params() -> F8582AllowanceParamsKernel {
    let p = &Phase2Params::load().rental_passive_loss;
    F8582AllowanceParamsKernel {
        phaseout_ceiling_cents: p.phaseout_ceiling.cents(),
        phaseout_ceiling_mfs_apart_cents: p.phaseout_ceiling_mfs_apart.cents(),
        special_allowance_max_cents: p.special_allowance_max.cents(),
        special_allowance_mfs_apart_cents: p.special_allowance_mfs_apart.cents(),
        special_allowance_mfs_together_cents: p.special_allowance_mfs_together.cents(),
        phaseout_rate: to_exact(p.phaseout_rate),
    }
}

fn property_nets(c: &EvalContext) -> [i64; MAX_RENTAL_PROPERTIES] {
    let mut nets = [0i64; MAX_RENTAL_PROPERTIES];
    for (p, slot) in nets.iter_mut().enumerate() {
        *slot = c.get_money(&format!("us.rental.property.{p}.l21")).cents();
    }
    nets
}

fn property_priors(c: &EvalContext) -> [i64; MAX_RENTAL_PROPERTIES] {
    let mut priors = [0i64; MAX_RENTAL_PROPERTIES];
    for (p, slot) in priors.iter_mut().enumerate() {
        *slot = c
            .get_money(&format!("us.rental.property.{p}.prior_unallowed_loss"))
            .cents();
    }
    priors
}

const C_F8582: &str = "congress.usc26.2026 § 469(i); irs.dft.f8582.2026; irs.p925.2025";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        ("us.f8582.must_file", "Attach Form 8582 to the return"),
        (
            "us.f8582.other_passive_activities",
            "Other non-rental passive activity income or loss",
        ),
        (
            "us.mfs_lived_apart_all_year",
            "MFS lived apart from spouse at all times during 2026",
        ),
        (
            "us.mfs.lived_apart_all_year",
            "MFS lived apart from spouse at all times during 2026",
        ),
        (
            "us.f1040.agi_before_passive_loss",
            "Explicit MAGI before passive loss (Form 8582 line 6)",
        ),
    ] {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f8582.l1a",
        "Rental real estate net income",
        "sum(max(0, property.p.l21))",
        C_F8582,
        &[
            "us.rental.property.0.l21",
            "us.rental.property.1.l21",
            "us.rental.property.2.l21",
        ],
        |c| {
            let nets = property_nets(c);
            Money::from_cents(compute_f8582_part1(&nets, &[], 0).l1a_rental_income_cents)
        },
    )?;

    money(
        g,
        "us.f8582.l1b",
        "Rental real estate net loss",
        "sum(max(0, -property.p.l21))",
        C_F8582,
        &[
            "us.rental.property.0.l21",
            "us.rental.property.1.l21",
            "us.rental.property.2.l21",
        ],
        |c| {
            let nets = property_nets(c);
            Money::from_cents(compute_f8582_part1(&nets, &[], 0).l1b_rental_loss_cents)
        },
    )?;

    sum(
        g,
        "us.f8582.l1c",
        "Rental real estate prior years' unallowed losses",
        "Sum of property prior-year unallowed losses",
        C_F8582,
        &[
            "us.rental.property.0.prior_unallowed_loss",
            "us.rental.property.1.prior_unallowed_loss",
            "us.rental.property.2.prior_unallowed_loss",
        ],
    )?;

    money(
        g,
        "us.f8582.l1d",
        "Combine lines 1a, 1b, and 1c",
        "l1a - l1b - l1c",
        C_F8582,
        &["us.f8582.l1a", "us.f8582.l1b", "us.f8582.l1c"],
        |c| c.get_money("us.f8582.l1a") - c.get_money("us.f8582.l1b") - c.get_money("us.f8582.l1c"),
    )?;

    for line in ["2a", "2b", "2c"] {
        money(
            g,
            &format!("us.f8582.l{line}"),
            "All other passive activities",
            "Zero in supported rental scope",
            C_F8582,
            &[],
            |_| Money::ZERO,
        )?;
    }

    money(
        g,
        "us.f8582.l2d",
        "All other passive activities net income or (loss)",
        "Unsupported if non-zero other passive activity reported",
        C_F8582,
        &["us.f8582.other_passive_activities"],
        |c| {
            let v = c.get_money("us.f8582.other_passive_activities");
            if !v.is_zero() {
                unsupported(c, "us.f8582.other_passive_activities", C_F8582);
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "us.f8582.l3",
        "Combine lines 1d and 2d",
        "us.f8582.l1d + us.f8582.l2d",
        C_F8582,
        &["us.f8582.l1d", "us.f8582.l2d"],
        |c| c.get_money("us.f8582.l1d") + c.get_money("us.f8582.l2d"),
    )?;

    // Part II: Special Allowance ($25,000 / $12,500 MFS apart)
    money(
        g,
        "us.f8582.l4",
        "Smaller of loss on line 1d or line 3",
        "abs(min(0, line 3))",
        C_F8582,
        &["us.f8582.l1d", "us.f8582.l3"],
        |c| {
            let l3 = c.get_money("us.f8582.l3").cents();
            Money::from_cents(compute_f8582_part1(&[], &[], l3).l4_loss_for_allowance_cents)
        },
    )?;

    money(
        g,
        "us.f8582.l5",
        "Base allowance limit",
        "$150,000 standard; $75,000 MFS lived apart; $0 MFS lived together",
        C_F8582,
        &[
            "us.filing_status",
            "us.mfs_lived_apart_all_year",
            "us.mfs.lived_apart_all_year",
        ],
        |c| {
            Money::from_cents(compute_f8582_base_limit(
                status(c) == FilingStatus::Mfs,
                mfs_lived_apart(c),
                allowance_params(),
            ))
        },
    )?;

    // Cycle-free MAGI before passive loss, IRA deduction, taxable SS, and student loan interest
    money(
        g,
        "us.f8582.l6",
        "Modified Adjusted Gross Income (MAGI)",
        "us.f1040.agi_before_passive_loss or derived AGI excluding passive activity, taxable SS, IRA, and SLI",
        C_F8582,
        &[
            "us.f1040.agi_before_passive_loss",
            "us.f1040.l1z",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.sch1.l1",
            "us.sch1.l2a",
            "us.sch1.l3",
            "us.sch1.l4",
            "us.sch1.l7",
            "us.sch1.l8o",
            "us.sch1.l8z",
            "us.sch1.l11",
            "us.sch1.l13",
            "us.sch1.l15",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l24z",
        ],
        |c| {
            if !c.get("us.f1040.agi_before_passive_loss").is_absent() {
                c.get_money("us.f1040.agi_before_passive_loss")
                    .non_negative()
            } else {
                let income_excl = c.get_money("us.f1040.l1z")
                    + c.get_money("us.f1040.l2b")
                    + c.get_money("us.f1040.l3b")
                    + c.get_money("us.f1040.l4b")
                    + c.get_money("us.f1040.l5b")
                    + c.get_money("us.f1040.l7a")
                    + c.get_money("us.sch1.l1")
                    + c.get_money("us.sch1.l2a")
                    + c.get_money("us.sch1.l3")
                    + c.get_money("us.sch1.l4")
                    + c.get_money("us.sch1.l7")
                    + c.get_money("us.sch1.l8o")
                    + c.get_money("us.sch1.l8z");
                let adj_excl = c.get_money("us.sch1.l11")
                    + c.get_money("us.sch1.l13")
                    + c.get_money("us.sch1.l15")
                    + c.get_money("us.sch1.l17")
                    + c.get_money("us.sch1.l18")
                    + c.get_money("us.sch1.l19a")
                    + c.get_money("us.sch1.l24z");
                (income_excl - adj_excl).non_negative()
            }
        },
    )?;

    money(
        g,
        "us.f8582.l7",
        "Excess of line 5 over line 6",
        "max(0, line 5 - line 6)",
        C_F8582,
        &["us.f8582.l5", "us.f8582.l6"],
        |c| (c.get_money("us.f8582.l5") - c.get_money("us.f8582.l6")).non_negative(),
    )?;

    money(
        g,
        "us.f8582.l8",
        "50% of line 7 capped at statutory max",
        "min(max_allowance, 50% * line 7)",
        C_F8582,
        &[
            "us.f8582.l7",
            "us.filing_status",
            "us.mfs_lived_apart_all_year",
            "us.mfs.lived_apart_all_year",
        ],
        |c| {
            let ap = allowance_params();
            let max_allowance =
                compute_f8582_max_allowance(status(c) == FilingStatus::Mfs, mfs_lived_apart(c), ap);
            Money::from_cents(compute_f8582_phased_allowance(
                c.get_money("us.f8582.l7").cents(),
                max_allowance,
                ap.phaseout_rate,
            ))
        },
    )?;

    money(
        g,
        "us.f8582.l9",
        "Special allowance for rental real estate",
        "min(line 4, line 8)",
        C_F8582,
        &[
            "us.f8582.l4",
            "us.f8582.l5",
            "us.f8582.l6",
            "us.f8582.l8",
            "us.f8582.l1a",
            "us.filing_status",
            "us.mfs_lived_apart_all_year",
            "us.mfs.lived_apart_all_year",
        ],
        |c| {
            let out = compute_f8582_special_allowance(
                c.get_money("us.f8582.l4").cents(),
                c.get_money("us.f8582.l5").cents(),
                c.get_money("us.f8582.l6").cents(),
                c.get_money("us.f8582.l1a").cents(),
                status(c) == FilingStatus::Mfs,
                mfs_lived_apart(c),
                allowance_params(),
            );
            Money::from_cents(out.l9_special_allowance_cents)
        },
    )?;

    copy(g, "us.f8582.l10", "us.f8582.l1a", C_F8582)?;

    sum(
        g,
        "us.f8582.l11",
        "Total losses allowed from all passive activities",
        "Line 9 + line 10",
        C_F8582,
        &["us.f8582.l9", "us.f8582.l10"],
    )?;

    node(
        g,
        "us.f8582.required",
        "Form 8582 filing requirement",
        "True if overall net rental loss exceeds exception thresholds or fails active participation / prior loss rules, or must_file is set",
        C_F8582,
        &[
            "us.f8582.must_file",
            "us.f8582.l3",
            "us.f8582.l6",
            "us.filing_status",
            "us.mfs_lived_apart_all_year",
            "us.mfs.lived_apart_all_year",
            "us.rental.property.0.l21",
            "us.rental.property.1.l21",
            "us.rental.property.2.l21",
            "us.rental.property.0.property_type",
            "us.rental.property.1.property_type",
            "us.rental.property.2.property_type",
            "us.rental.property.0.l3",
            "us.rental.property.1.l3",
            "us.rental.property.2.l3",
            "us.rental.property.0.fair_rental_days",
            "us.rental.property.1.fair_rental_days",
            "us.rental.property.2.fair_rental_days",
            "us.rental.property.0.active_participation",
            "us.rental.property.1.active_participation",
            "us.rental.property.2.active_participation",
            "us.rental.property.0.prior_unallowed_loss",
            "us.rental.property.1.prior_unallowed_loss",
            "us.rental.property.2.prior_unallowed_loss",
        ],
        |c| {
            if c.get_bool("us.f8582.must_file") {
                return Value::Bool(true);
            }
            let l3 = c.get_money("us.f8582.l3");
            if l3 >= Money::ZERO {
                return Value::Bool(false);
            }
            let net_loss = -l3;

            let p = &Phase2Params::load().rental_passive_loss;
            let (max_allowance, magi_ceiling) = match status(c) {
                FilingStatus::Mfs => {
                    if !mfs_lived_apart(c) {
                        return Value::Bool(true);
                    }
                    (p.special_allowance_mfs_apart, p.phaseout_start_mfs_apart)
                }
                _ => (p.special_allowance_max, p.phaseout_start),
            };

            if net_loss > max_allowance || c.get_money("us.f8582.l6") > magi_ceiling {
                return Value::Bool(true);
            }

            for p_idx in 0..MAX_RENTAL_PROPERTIES {
                let pr = format!("us.rental.property.{p_idx}");
                let has_activity = c.get_integer(&format!("{pr}.property_type")) > 0
                    || !c.get(&format!("{pr}.l3")).is_absent()
                    || !c.get(&format!("{pr}.fair_rental_days")).is_absent();
                if has_activity
                    && (!c.get_money(&format!("{pr}.prior_unallowed_loss")).is_zero()
                        || !c.get_bool(&format!("{pr}.active_participation")))
                {
                    return Value::Bool(true);
                }
            }

            Value::Bool(false)
        },
    )?;

    for p in 0..MAX_RENTAL_PROPERTIES {
        money(
            g,
            &format!("us.f8582.pt8.{p}.col_c"),
            "Form 8582 Part VIII col c allowed loss",
            "Allowed loss allocated to property p",
            C_F8582,
            &[
                &format!("us.rental.property.{p}.l21"),
                &format!("us.rental.property.{p}.prior_unallowed_loss"),
                "us.f8582.l3",
                "us.f8582.l9",
                "us.rental.property.0.l21",
                "us.rental.property.1.l21",
                "us.rental.property.2.l21",
                "us.rental.property.0.prior_unallowed_loss",
                "us.rental.property.1.prior_unallowed_loss",
                "us.rental.property.2.prior_unallowed_loss",
            ],
            {
                let p_idx = p;
                move |c| compute_property_allowed_loss(c, p_idx)
            },
        )?;

        money(
            g,
            &format!("us.f8582.pt7.{p}.col_c"),
            "Form 8582 Part VII col c unallowed loss",
            "Unallowed loss allocated to property p",
            C_F8582,
            &[
                &format!("us.rental.property.{p}.l21"),
                &format!("us.rental.property.{p}.prior_unallowed_loss"),
                "us.f8582.l3",
                "us.f8582.l9",
                "us.rental.property.0.l21",
                "us.rental.property.1.l21",
                "us.rental.property.2.l21",
                "us.rental.property.0.prior_unallowed_loss",
                "us.rental.property.1.prior_unallowed_loss",
                "us.rental.property.2.prior_unallowed_loss",
            ],
            {
                let p_idx = p;
                move |c| compute_property_unallowed_loss(c, p_idx)
            },
        )?;
    }

    Ok(())
}

fn mfs_lived_apart(c: &EvalContext) -> bool {
    c.get_bool("us.mfs_lived_apart_all_year") || c.get_bool("us.mfs.lived_apart_all_year")
}

fn compute_property_unallowed_loss(c: &EvalContext, target_p: usize) -> Money {
    let nets = property_nets(c);
    let priors = property_priors(c);
    Money::from_cents(compute_f8582_property_unallowed_loss(
        c.get_money("us.f8582.l3").cents(),
        c.get_money("us.f8582.l9").cents(),
        &nets,
        &priors,
        target_p,
    ))
}

fn compute_property_allowed_loss(c: &EvalContext, target_p: usize) -> Money {
    let nets = property_nets(c);
    let priors = property_priors(c);
    Money::from_cents(compute_f8582_property_allowed_loss(
        c.get_money("us.f8582.l3").cents(),
        c.get_money("us.f8582.l9").cents(),
        &nets,
        &priors,
        target_p,
    ))
}
