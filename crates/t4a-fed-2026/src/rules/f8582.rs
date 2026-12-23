//! Form 8582: Passive Activity Loss Limitations — TY2026
//!
//! Citations: `congress.usc26.2026 § 469`, `irs.dft.f8582.2026`, `irs.p925.2025`.

use super::sche::MAX_RENTAL_PROPERTIES;
use super::*;
use crate::Phase2Params;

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
            (0..MAX_RENTAL_PROPERTIES)
                .map(|p| {
                    c.get_money(&format!("us.rental.property.{p}.l21"))
                        .non_negative()
                })
                .sum()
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
            (0..MAX_RENTAL_PROPERTIES)
                .map(|p| (-c.get_money(&format!("us.rental.property.{p}.l21"))).non_negative())
                .sum()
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
            let l3 = c.get_money("us.f8582.l3");
            if l3 < Money::ZERO { -l3 } else { Money::ZERO }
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
            let p = &Phase2Params::load().rental_passive_loss;
            match status(c) {
                FilingStatus::Mfs => {
                    if mfs_lived_apart(c) {
                        p.phaseout_ceiling_mfs_apart
                    } else {
                        Money::ZERO
                    }
                }
                _ => p.phaseout_ceiling,
            }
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
            let p = &Phase2Params::load().rental_passive_loss;
            let max_allowance = match status(c) {
                FilingStatus::Mfs => {
                    if mfs_lived_apart(c) {
                        p.special_allowance_mfs_apart
                    } else {
                        p.special_allowance_mfs_together
                    }
                }
                _ => p.special_allowance_max,
            };
            let half = c
                .get_money("us.f8582.l7")
                .mul_rate(p.phaseout_rate)
                .round_dollars();
            half.min(max_allowance)
        },
    )?;

    money(
        g,
        "us.f8582.l9",
        "Special allowance for rental real estate",
        "min(line 4, line 8)",
        C_F8582,
        &["us.f8582.l4", "us.f8582.l8"],
        |c| c.get_money("us.f8582.l4").min(c.get_money("us.f8582.l8")),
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
    let l3 = c.get_money("us.f8582.l3");
    if l3 >= Money::ZERO {
        return Money::ZERO;
    }
    let special_allowance = c.get_money("us.f8582.l9");
    let total_loss = -l3;
    let unallowed_total = (total_loss - special_allowance).non_negative();
    if unallowed_total.is_zero() {
        return Money::ZERO;
    }

    let mut overall_losses = [Money::ZERO; MAX_RENTAL_PROPERTIES];
    let mut total_overall_loss = Money::ZERO;
    for (p, loss_slot) in overall_losses.iter_mut().enumerate() {
        let pr = format!("us.rental.property.{p}");
        let l21 = c.get_money(&format!("{pr}.l21"));
        let prior = c.get_money(&format!("{pr}.prior_unallowed_loss"));
        let cur_loss = (-l21).non_negative();
        let cur_inc = l21.non_negative();
        let overall_loss = (cur_loss + prior - cur_inc).non_negative();
        *loss_slot = overall_loss;
        total_overall_loss += overall_loss;
    }

    if total_overall_loss.is_zero() {
        return Money::ZERO;
    }

    let mut remaining_losses = [Money::ZERO; MAX_RENTAL_PROPERTIES];
    let mut total_remaining_loss = Money::ZERO;
    for p in 0..MAX_RENTAL_PROPERTIES {
        if !overall_losses[p].is_zero() {
            let allowance_p = special_allowance
                .mul_rate(Rate::new(
                    overall_losses[p].cents() as i128,
                    total_overall_loss.cents() as i128,
                ))
                .round_dollars();
            let rem_p = (overall_losses[p] - allowance_p).non_negative();
            remaining_losses[p] = rem_p;
            total_remaining_loss += rem_p;
        }
    }

    if total_remaining_loss.is_zero() {
        return Money::ZERO;
    }

    unallowed_total
        .mul_rate(Rate::new(
            remaining_losses[target_p].cents() as i128,
            total_remaining_loss.cents() as i128,
        ))
        .round_dollars()
}

fn compute_property_allowed_loss(c: &EvalContext, target_p: usize) -> Money {
    let pr = format!("us.rental.property.{target_p}");
    let l21 = c.get_money(&format!("{pr}.l21"));
    if l21 >= Money::ZERO {
        return Money::ZERO;
    }
    let cur_loss = -l21;
    let prior = c.get_money(&format!("{pr}.prior_unallowed_loss"));
    let total_loss = cur_loss + prior;

    let unallowed = compute_property_unallowed_loss(c, target_p);
    (total_loss - unallowed).non_negative()
}
