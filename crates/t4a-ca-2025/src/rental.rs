//! California Rental Real Estate Adjustments: Schedule CA Line 5, FTB 3885A & FTB 3801 — TY2025
use crate::FilingStatus;
use crate::rules::{money, node, status, sum, transfer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

pub const MAX_RENTAL_PROPERTIES: usize = 3;

const C_FTB3885A: &str = "ftb.f3885a.2025; ftb.i3885a.2025 Part III; R&TC § 17250";
const C_FTB3801: &str = "ftb.f3801.2025; ftb.i3801.2025; R&TC §§ 17551, 17561";
const C_SCHCA: &str = "ftb.blank.schca.2025; FTB 540 Booklet (2025) p.61, Schedule CA Line 5";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_scope(g)?;

    for p in 0..MAX_RENTAL_PROPERTIES {
        register_ftb3885a(g, p)?;
        register_ftb3801_worksheet(g, p)?;
    }

    register_ftb3801_side1(g)?;

    for p in 0..MAX_RENTAL_PROPERTIES {
        register_ftb3801_allocations(g, p)?;
        register_ftb3801_step4(g, p)?;
    }

    register_schedule_ca_line5(g)?;

    Ok(())
}

fn register_scope(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "ca.rental.scope",
        "California rental real estate scope validation",
        "Validates that rental activities comply with California resident core boundaries",
        C_FTB3801,
        &[
            "us.rental.real_estate_professional",
            "us.rental.property.0.commercial_or_nonresidential",
            "us.rental.property.1.commercial_or_nonresidential",
            "us.rental.property.2.commercial_or_nonresidential",
            "us.rental.property.0.property_type",
            "us.rental.property.1.property_type",
            "us.rental.property.2.property_type",
            "us.rental.property.0.l3",
            "us.rental.property.1.l3",
            "us.rental.property.2.l3",
            "us.rental.property.0.fair_rental_days",
            "us.rental.property.1.fair_rental_days",
            "us.rental.property.2.fair_rental_days",
            "us.rental.property.0.personal_use_days",
            "us.rental.property.1.personal_use_days",
            "us.rental.property.2.personal_use_days",
            "us.rental.property.0.disposed_of_in_tax_year",
            "us.rental.property.1.disposed_of_in_tax_year",
            "us.rental.property.2.disposed_of_in_tax_year",
            "ca.rental.property.0.bonus_depreciation",
            "ca.rental.property.1.bonus_depreciation",
            "ca.rental.property.2.bonus_depreciation",
            "ca.rental.property.0.section_179",
            "ca.rental.property.1.section_179",
            "ca.rental.property.2.section_179",
            "ca.ftb3801.other_passive_activities",
            "ca.rental.passthrough_entity",
        ],
        |c| {
            if c.get_bool("us.rental.real_estate_professional") {
                c.emit_unsupported(
                    "California does not conform to IRC § 469(c)(7); real estate professional treatment is unsupported (R&TC § 17561)",
                    vec!["us.rental.real_estate_professional".into()],
                    Some(C_FTB3801.into()),
                );
            }
            for p in 0..MAX_RENTAL_PROPERTIES {
                let pr = format!("us.rental.property.{p}");
                let ca_pr = format!("ca.rental.property.{p}");
                let has_activity = c.get_integer(&format!("{pr}.property_type")) > 0
                    || !c.get(&format!("{pr}.l3")).is_absent()
                    || !c.get(&format!("{pr}.fair_rental_days")).is_absent();
                if !has_activity {
                    continue;
                }
                if c.get_bool(&format!("{pr}.commercial_or_nonresidential")) {
                    c.emit_unsupported(
                        format!("Commercial or nonresidential rental property {p} is unsupported"),
                        vec![format!("{pr}.commercial_or_nonresidential")],
                        Some(C_FTB3801.into()),
                    );
                }
                let ptype = c.get_integer(&format!("{pr}.property_type"));
                if ptype > 2 {
                    c.emit_unsupported(
                        format!("Rental property {p} type {ptype} is unsupported; only types 1 and 2 are supported"),
                        vec![format!("{pr}.property_type")],
                        Some(C_FTB3801.into()),
                    );
                }
                let personal_days = c.get_integer(&format!("{pr}.personal_use_days"));
                if personal_days > 0 {
                    c.emit_unsupported(
                        format!("Rental property {p} with personal use days ({personal_days}) is unsupported under IRC § 280A"),
                        vec![format!("{pr}.personal_use_days")],
                        Some(C_FTB3801.into()),
                    );
                }
                if c.get_bool(&format!("{pr}.disposed_of_in_tax_year")) {
                    c.emit_unsupported(
                        format!("Disposition of rental property {p} is unsupported"),
                        vec![format!("{pr}.disposed_of_in_tax_year")],
                        Some(C_FTB3801.into()),
                    );
                }
                if !c
                    .get_money(&format!("{ca_pr}.bonus_depreciation"))
                    .is_zero()
                {
                    c.emit_unsupported(
                        format!("California does not allow bonus depreciation on rental property {p} (R&TC § 17250)"),
                        vec![format!("{ca_pr}.bonus_depreciation")],
                        Some(C_FTB3885A.into()),
                    );
                }
                if !c.get_money(&format!("{ca_pr}.section_179")).is_zero() {
                    c.emit_unsupported(
                        format!(
                            "Section 179 expense deduction on rental property {p} is unsupported"
                        ),
                        vec![format!("{ca_pr}.section_179")],
                        Some(C_FTB3885A.into()),
                    );
                }
            }
            if !c.get("ca.ftb3801.other_passive_activities").is_absent()
                && !c.get_money("ca.ftb3801.other_passive_activities").is_zero()
            {
                c.emit_unsupported(
                    "FTB 3801 lines 2a-2d other passive activities are unsupported",
                    vec!["ca.ftb3801.other_passive_activities".into()],
                    Some(C_FTB3801.into()),
                );
            }
            if c.get_bool("ca.rental.passthrough_entity") {
                c.emit_unsupported(
                    "Rental activities through partnerships or S-corporations are unsupported",
                    vec!["ca.rental.passthrough_entity".into()],
                    Some(C_FTB3801.into()),
                );
            }
            Value::Bool(true)
        },
    )
}

fn register_ftb3885a(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("ca.ftb3885a.{p}");
    let ca_rent = format!("ca.rental.property.{p}");
    let us_rent = format!("us.rental.property.{p}");

    // Line 6: Total California depreciation from this activity
    money(
        g,
        &format!("{pref}.l6"),
        "California depreciation deduction",
        "ca_depreciation_override, 40-yr ADS, or conforming federal l18",
        C_FTB3885A,
        &[
            &format!("{ca_rent}.ca_depreciation_override"),
            &format!("{ca_rent}.ca_basis_depreciation"),
            &format!("{ca_rent}.ca_recovery_period_years"),
            &format!("{us_rent}.building_basis"),
            &format!("{us_rent}.l18"),
        ],
        {
            let p_idx = p;
            move |c| {
                let ca_p = format!("ca.rental.property.{p_idx}");
                if !c
                    .get(&format!("{ca_p}.ca_depreciation_override"))
                    .is_absent()
                {
                    return c.get_money(&format!("{ca_p}.ca_depreciation_override"));
                }
                if c.get_integer(&format!("{ca_p}.ca_recovery_period_years")) == 40 {
                    let mut basis = c.get_money(&format!("{ca_p}.ca_basis_depreciation"));
                    if basis.is_zero() {
                        basis = c.get_money(&format!("us.rental.property.{p_idx}.building_basis"));
                    }
                    if !basis.is_zero() {
                        return basis.mul_rate(Rate::new(1, 40)).round_dollars();
                    }
                }
                c.get_money(&format!("us.rental.property.{p_idx}.l18"))
            }
        },
    )?;

    // Line 7: Total federal depreciation from this activity
    money(
        g,
        &format!("{pref}.l7"),
        "Federal depreciation deduction",
        "us.rental.property.p.l18",
        C_FTB3885A,
        &[&format!("{us_rent}.l18")],
        {
            let p_idx = p;
            move |c| c.get_money(&format!("us.rental.property.{p_idx}.l18"))
        },
    )?;

    // Line 8a: California excess depreciation (CA > Fed)
    money(
        g,
        &format!("{pref}.l8a"),
        "California excess depreciation",
        "max(0, l6 - l7)",
        C_FTB3885A,
        &[&format!("{pref}.l6"), &format!("{pref}.l7")],
        {
            let p_idx = p;
            move |c| {
                let l6 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l6"));
                let l7 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l7"));
                (l6 - l7).non_negative()
            }
        },
    )?;

    // Line 8b: Federal excess depreciation (CA < Fed)
    money(
        g,
        &format!("{pref}.l8b"),
        "Federal excess depreciation",
        "max(0, l7 - l6)",
        C_FTB3885A,
        &[&format!("{pref}.l6"), &format!("{pref}.l7")],
        {
            let p_idx = p;
            move |c| {
                let l6 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l6"));
                let l7 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l7"));
                (l7 - l6).non_negative()
            }
        },
    )?;

    Ok(())
}

fn register_ftb3801_worksheet(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("ca.ftb3801.property.{p}");
    let ftb3885a = format!("ca.ftb3885a.{p}");
    let us_rent = format!("us.rental.property.{p}");

    // Column (d): Federal Amount
    money(
        g,
        &format!("{pref}.col_d"),
        "Federal net income or loss before PAL rules",
        "us.rental.property.p.l21",
        C_FTB3801,
        &[&format!("{us_rent}.l21")],
        {
            let p_idx = p;
            move |c| c.get_money(&format!("us.rental.property.{p_idx}.l21"))
        },
    )?;

    // Column (e): California Adjustment
    money(
        g,
        &format!("{pref}.col_e"),
        "California adjustment from FTB 3885A",
        "-l8a or +l8b",
        C_FTB3801,
        &[
            &format!("{ftb3885a}.l6"),
            &format!("{ftb3885a}.l7"),
            &format!("{ftb3885a}.l8a"),
            &format!("{ftb3885a}.l8b"),
        ],
        {
            let p_idx = p;
            move |c| {
                let l6 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l6"));
                let l7 = c.get_money(&format!("ca.ftb3885a.{p_idx}.l7"));
                if l6 > l7 {
                    -c.get_money(&format!("ca.ftb3885a.{p_idx}.l8a"))
                } else if l6 < l7 {
                    c.get_money(&format!("ca.ftb3885a.{p_idx}.l8b"))
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Column (f): California Amount
    money(
        g,
        &format!("{pref}.col_f"),
        "California net income or loss before PAL rules",
        "col_d + col_e",
        C_FTB3801,
        &[&format!("{pref}.col_d"), &format!("{pref}.col_e")],
        {
            let p_idx = p;
            move |c| {
                c.get_money(&format!("ca.ftb3801.property.{p_idx}.col_d"))
                    + c.get_money(&format!("ca.ftb3801.property.{p_idx}.col_e"))
            }
        },
    )?;

    Ok(())
}

fn register_ftb3801_side1(g: &mut Graph) -> Result<(), GraphError> {
    // Line 1a: Rental real estate net income
    money(
        g,
        "ca.ftb3801.l1a",
        "Rental real estate net income",
        "sum(max(0, col_f))",
        C_FTB3801,
        &[
            "ca.ftb3801.property.0.col_f",
            "ca.ftb3801.property.1.col_f",
            "ca.ftb3801.property.2.col_f",
        ],
        |c| {
            (0..MAX_RENTAL_PROPERTIES)
                .map(|p| {
                    c.get_money(&format!("ca.ftb3801.property.{p}.col_f"))
                        .non_negative()
                })
                .sum()
        },
    )?;

    // Line 1b: Rental real estate net loss
    money(
        g,
        "ca.ftb3801.l1b",
        "Rental real estate net loss",
        "sum(max(0, -col_f))",
        C_FTB3801,
        &[
            "ca.ftb3801.property.0.col_f",
            "ca.ftb3801.property.1.col_f",
            "ca.ftb3801.property.2.col_f",
        ],
        |c| {
            (0..MAX_RENTAL_PROPERTIES)
                .map(|p| (-c.get_money(&format!("ca.ftb3801.property.{p}.col_f"))).non_negative())
                .sum()
        },
    )?;

    // Line 1c: Prior year unallowed losses
    sum(
        g,
        "ca.ftb3801.l1c",
        "Prior year unallowed losses",
        C_FTB3801,
        &[
            "ca.rental.property.0.prior_unallowed_loss",
            "ca.rental.property.1.prior_unallowed_loss",
            "ca.rental.property.2.prior_unallowed_loss",
        ],
    )?;

    // Line 1d: Combine lines 1a, 1b, and 1c
    money(
        g,
        "ca.ftb3801.l1d",
        "Combine lines 1a, 1b, and 1c",
        "l1a - l1b - l1c",
        C_FTB3801,
        &["ca.ftb3801.l1a", "ca.ftb3801.l1b", "ca.ftb3801.l1c"],
        |c| {
            c.get_money("ca.ftb3801.l1a")
                - c.get_money("ca.ftb3801.l1b")
                - c.get_money("ca.ftb3801.l1c")
        },
    )?;

    // Lines 2a-2d: Other passive activities (unsupported scope = $0)
    for line in ["2a", "2b", "2c", "2d"] {
        money(
            g,
            &format!("ca.ftb3801.l{line}"),
            "All other passive activities",
            "Zero in supported rental scope",
            C_FTB3801,
            &[],
            |_| Money::ZERO,
        )?;
    }

    // Line 3: Combine line 1d and line 2d
    money(
        g,
        "ca.ftb3801.l3",
        "Combine lines 1d and 2d",
        "ca.ftb3801.l1d",
        C_FTB3801,
        &["ca.ftb3801.l1d"],
        |c| c.get_money("ca.ftb3801.l1d"),
    )?;

    // Part II: Special Allowance for Rental Real Estate Activities With Active Participation
    // Line 4: Smaller of losses from line 1d or line 3
    money(
        g,
        "ca.ftb3801.l4",
        "Smaller of losses from line 1d or line 3",
        "abs(min(0, line 3))",
        C_FTB3801,
        &["ca.ftb3801.l1d", "ca.ftb3801.l3"],
        |c| {
            let l3 = c.get_money("ca.ftb3801.l3");
            if l3 < Money::ZERO { -l3 } else { Money::ZERO }
        },
    )?;

    // Line 5: Base allowance limit
    money(
        g,
        "ca.ftb3801.l5",
        "Base allowance limit",
        "$150,000 standard; $75,000 MFS lived apart; $0 MFS lived together",
        C_FTB3801,
        &[
            "ca.filing_status",
            "us.filing_status",
            "ca.mfs_lived_apart_all_year",
            "us.mfs_lived_apart_all_year",
        ],
        |c| {
            let fs = status(c);
            let lived_apart = c.get_bool("ca.mfs_lived_apart_all_year")
                || c.get_bool("us.mfs_lived_apart_all_year");
            match fs {
                FilingStatus::Mfs => {
                    if lived_apart {
                        Money::from_dollars(75_000)
                    } else {
                        Money::ZERO
                    }
                }
                _ => Money::from_dollars(150_000),
            }
        },
    )?;

    // Line 6: Federal Modified AGI
    money(
        g,
        "ca.ftb3801.l6",
        "Federal Modified Adjusted Gross Income",
        "us.f8582.l6, us.f1040.agi_before_passive_loss, or pre-passive wage income",
        C_FTB3801,
        &[
            "us.f8582.l6",
            "us.f1040.agi_before_passive_loss",
            "us.f1040.l1z",
            "us.sch1.l3",
        ],
        |c| {
            if !c.get("us.f8582.l6").is_absent() {
                c.get_money("us.f8582.l6")
            } else if !c.get("us.f1040.agi_before_passive_loss").is_absent() {
                c.get_money("us.f1040.agi_before_passive_loss")
            } else {
                (c.get_money("us.f1040.l1z") + c.get_money("us.sch1.l3")).non_negative()
            }
        },
    )?;

    // Line 7: Subtract line 6 from line 5
    money(
        g,
        "ca.ftb3801.l7",
        "Excess of line 5 over line 6",
        "max(0, line 5 - line 6)",
        C_FTB3801,
        &["ca.ftb3801.l5", "ca.ftb3801.l6"],
        |c| (c.get_money("ca.ftb3801.l5") - c.get_money("ca.ftb3801.l6")).non_negative(),
    )?;

    // Line 8: 50% of line 7 capped at statutory max
    money(
        g,
        "ca.ftb3801.l8",
        "50% of line 7 capped at statutory max",
        "min(max_allowance, 50% * line 7)",
        C_FTB3801,
        &[
            "ca.ftb3801.l7",
            "ca.filing_status",
            "us.filing_status",
            "ca.mfs_lived_apart_all_year",
            "us.mfs_lived_apart_all_year",
        ],
        |c| {
            let fs = status(c);
            let lived_apart = c.get_bool("ca.mfs_lived_apart_all_year")
                || c.get_bool("us.mfs_lived_apart_all_year");
            let max_allowance = match fs {
                FilingStatus::Mfs => {
                    if lived_apart {
                        Money::from_dollars(12_500)
                    } else {
                        Money::ZERO
                    }
                }
                _ => Money::from_dollars(25_000),
            };
            let half = c
                .get_money("ca.ftb3801.l7")
                .mul_rate(Rate::new(1, 2))
                .round_dollars();
            half.min(max_allowance)
        },
    )?;

    // Line 9: Special allowance
    money(
        g,
        "ca.ftb3801.l9",
        "Special allowance for rental real estate",
        "min(line 4, line 8)",
        C_FTB3801,
        &["ca.ftb3801.l4", "ca.ftb3801.l8"],
        |c| {
            c.get_money("ca.ftb3801.l4")
                .min(c.get_money("ca.ftb3801.l8"))
        },
    )?;

    // Line 10: Income from lines 1a and 2a
    money(
        g,
        "ca.ftb3801.l10",
        "Passive income from line 1a",
        "ca.ftb3801.l1a",
        C_FTB3801,
        &["ca.ftb3801.l1a"],
        |c| c.get_money("ca.ftb3801.l1a"),
    )?;

    // Line 11: Total losses allowed
    sum(
        g,
        "ca.ftb3801.l11",
        "Total losses allowed from all passive activities",
        C_FTB3801,
        &["ca.ftb3801.l9", "ca.ftb3801.l10"],
    )?;

    Ok(())
}

fn register_ftb3801_allocations(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("ca.rental.property.{p}");
    let pt7 = format!("ca.ftb3801.pt7.{p}.col_c");
    let pt8 = format!("ca.ftb3801.pt8.{p}.col_c");

    // Part VII col c: Unallowed loss carryforward
    money(
        g,
        &format!("{pref}.unallowed_loss_carryforward"),
        "California unallowed loss carryforward",
        "Unallowed loss allocated to property p",
        C_FTB3801,
        &[
            &format!("ca.ftb3801.property.{p}.col_f"),
            &format!("{pref}.prior_unallowed_loss"),
            "ca.ftb3801.l3",
            "ca.ftb3801.l9",
            "ca.ftb3801.property.0.col_f",
            "ca.ftb3801.property.1.col_f",
            "ca.ftb3801.property.2.col_f",
            "ca.rental.property.0.prior_unallowed_loss",
            "ca.rental.property.1.prior_unallowed_loss",
            "ca.rental.property.2.prior_unallowed_loss",
        ],
        {
            let p_idx = p;
            move |c| compute_ca_unallowed_loss(c, p_idx)
        },
    )?;

    transfer(
        g,
        &pt7,
        &format!("{pref}.unallowed_loss_carryforward"),
        C_FTB3801,
    )?;

    // Part VIII col c: Allowed loss
    money(
        g,
        &format!("{pref}.allowed_loss"),
        "California allowed loss",
        "Allowed loss allocated to property p",
        C_FTB3801,
        &[
            &format!("ca.ftb3801.property.{p}.col_f"),
            &format!("{pref}.prior_unallowed_loss"),
            &format!("{pref}.unallowed_loss_carryforward"),
        ],
        {
            let p_idx = p;
            move |c| compute_ca_allowed_loss(c, p_idx)
        },
    )?;

    transfer(g, &pt8, &format!("{pref}.allowed_loss"), C_FTB3801)?;

    Ok(())
}

fn compute_ca_unallowed_loss(c: &EvalContext, target_p: usize) -> Money {
    let l3 = c.get_money("ca.ftb3801.l3");
    if l3 >= Money::ZERO {
        return Money::ZERO;
    }
    let special_allowance = c.get_money("ca.ftb3801.l9");
    let total_loss = -l3;
    let unallowed_total = (total_loss - special_allowance).non_negative();
    if unallowed_total.is_zero() {
        return Money::ZERO;
    }

    let mut overall_losses = [Money::ZERO; MAX_RENTAL_PROPERTIES];
    let mut total_overall_loss = Money::ZERO;
    for (p, loss_slot) in overall_losses.iter_mut().enumerate() {
        let col_f = c.get_money(&format!("ca.ftb3801.property.{p}.col_f"));
        let prior = c.get_money(&format!("ca.rental.property.{p}.prior_unallowed_loss"));
        let cur_loss = (-col_f).non_negative();
        let cur_inc = col_f.non_negative();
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

fn compute_ca_allowed_loss(c: &EvalContext, target_p: usize) -> Money {
    let col_f = c.get_money(&format!("ca.ftb3801.property.{target_p}.col_f"));
    if col_f >= Money::ZERO {
        return Money::ZERO;
    }
    let cur_loss = -col_f;
    let prior = c.get_money(&format!(
        "ca.rental.property.{target_p}.prior_unallowed_loss"
    ));
    let total_loss = cur_loss + prior;

    let unallowed = c.get_money(&format!(
        "ca.rental.property.{target_p}.unallowed_loss_carryforward"
    ));
    (total_loss - unallowed).non_negative()
}

fn register_ftb3801_step4(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("ca.ftb3801.step4.{p}");
    let ca_rent = format!("ca.rental.property.{p}");
    let us_rent = format!("us.rental.property.{p}");
    let col_f = format!("ca.ftb3801.property.{p}.col_f");

    // Column (c): California Amount (net income or allowed loss after PAL rules)
    money(
        g,
        &format!("{pref}.col_c"),
        "California amount after PAL rules",
        "If net income: +col_f; If net loss: -ca.rental.property.p.allowed_loss",
        C_FTB3801,
        &[&col_f, &format!("{ca_rent}.allowed_loss")],
        {
            let p_idx = p;
            move |c| {
                let f = c.get_money(&format!("ca.ftb3801.property.{p_idx}.col_f"));
                if f >= Money::ZERO {
                    f
                } else {
                    -c.get_money(&format!("ca.rental.property.{p_idx}.allowed_loss"))
                }
            }
        },
    )?;

    // Column (d): Federal Amount (net income or allowed loss after PAL rules)
    money(
        g,
        &format!("{pref}.col_d"),
        "Federal amount after PAL rules",
        "If net income: +us.rental.property.p.l21; If net loss: -us.rental.property.p.l22",
        C_FTB3801,
        &[&format!("{us_rent}.l21"), &format!("{us_rent}.l22")],
        {
            let p_idx = p;
            move |c| {
                let l21 = c.get_money(&format!("us.rental.property.{p_idx}.l21"));
                if l21 >= Money::ZERO {
                    l21
                } else {
                    -c.get_money(&format!("us.rental.property.{p_idx}.l22"))
                }
            }
        },
    )?;

    // Column (e): California Adjustment (col_c - col_d)
    money(
        g,
        &format!("{pref}.col_e"),
        "California adjustment for property",
        "col_c - col_d",
        C_FTB3801,
        &[&format!("{pref}.col_c"), &format!("{pref}.col_d")],
        {
            let p_idx = p;
            move |c| {
                c.get_money(&format!("ca.ftb3801.step4.{p_idx}.col_c"))
                    - c.get_money(&format!("ca.ftb3801.step4.{p_idx}.col_d"))
            }
        },
    )?;

    Ok(())
}

fn register_schedule_ca_line5(g: &mut Graph) -> Result<(), GraphError> {
    // Schedule CA Line 5 Column B (subtractions)
    money(
        g,
        "ca.schca.s1.l5.b",
        "Rental real estate subtractions",
        "If FTB 3801 Side 2 Step 4 total col(e) < 0: abs(total); Else: $0",
        C_SCHCA,
        &[
            "ca.ftb3801.step4.0.col_e",
            "ca.ftb3801.step4.1.col_e",
            "ca.ftb3801.step4.2.col_e",
        ],
        |c| {
            let total: Money = (0..MAX_RENTAL_PROPERTIES)
                .map(|p| c.get_money(&format!("ca.ftb3801.step4.{p}.col_e")))
                .sum();
            if total < Money::ZERO {
                -total
            } else {
                Money::ZERO
            }
        },
    )?;

    // Schedule CA Line 5 Column C (additions)
    money(
        g,
        "ca.schca.s1.l5.c",
        "Rental real estate additions",
        "If FTB 3801 Side 2 Step 4 total col(e) > 0: total; Else: $0",
        C_SCHCA,
        &[
            "ca.ftb3801.step4.0.col_e",
            "ca.ftb3801.step4.1.col_e",
            "ca.ftb3801.step4.2.col_e",
        ],
        |c| {
            let total: Money = (0..MAX_RENTAL_PROPERTIES)
                .map(|p| c.get_money(&format!("ca.ftb3801.step4.{p}.col_e")))
                .sum();
            if total > Money::ZERO {
                total
            } else {
                Money::ZERO
            }
        },
    )?;

    // Aliases to match alternative naming conventions from specs
    transfer(g, "ca.schca.part1_b.l5.col_b", "ca.schca.s1.l5.b", C_SCHCA)?;
    transfer(g, "ca.schca.part1_b.l5.col_c", "ca.schca.s1.l5.c", C_SCHCA)?;
    transfer(g, "ca.schca.part1_b.l5.col_a", "ca.schca.s1.l5.a", C_SCHCA)?;

    Ok(())
}

/// Registers California rental interview questions for FTB 3885A, FTB 3801, and Schedule CA Line 5.
pub fn interview(registry: &mut InterviewRegistry) {
    let prop_letters = ["A", "B", "C"];
    for (p, &lettr) in prop_letters.iter().enumerate().take(MAX_RENTAL_PROPERTIES) {
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.prior_unallowed_loss"),
                QuestionKind::Money,
                "california",
                format!("Rental property {lettr}: California prior-year unallowed passive loss"),
            )
            .with_help(
                "Enter California prior-year unallowed passive activity loss carryforward from 2024 FTB 3801.",
            )
            .with_citation(C_FTB3801),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.ca_depreciation_override"),
                QuestionKind::Money,
                "california",
                format!("Rental property {lettr}: California depreciation deduction override"),
            )
            .with_help(
                "Optional California depreciation override if different from federal Schedule E line 18.",
            )
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.ca_basis_depreciation"),
                QuestionKind::Money,
                "california",
                format!("Rental property {lettr}: California depreciable building basis"),
            )
            .with_help("Enter California depreciable basis if different from federal basis.")
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.ca_recovery_period_years"),
                QuestionKind::Count,
                "california",
                format!("Rental property {lettr}: California recovery period (years)"),
            )
            .with_help(
                "Enter recovery period in years (e.g. 40 for pre-TCJA foreign ADS under California law).",
            )
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.bonus_depreciation"),
                QuestionKind::Money,
                "california",
                format!("Rental property {lettr}: Federal bonus depreciation claimed"),
            )
            .with_help(
                "California does not allow bonus depreciation on rental property (R&TC § 17250).",
            )
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.rental.property.{p}.section_179"),
                QuestionKind::Money,
                "california",
                format!("Rental property {lettr}: Section 179 expense deduction"),
            )
            .with_help("California does not allow Section 179 expensing on rental property.")
            .with_citation(C_FTB3885A),
        );

        // FTB 3885A Part III lines
        registry.register_question(
            QuestionDef::new(
                format!("ca.ftb3885a.{p}.l6"),
                QuestionKind::Money,
                "california",
                format!("FTB 3885A Property {lettr} line 6: California depreciation deduction"),
            )
            .with_help("Total California depreciation deduction for this activity.")
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.ftb3885a.{p}.l7"),
                QuestionKind::Money,
                "california",
                format!("FTB 3885A Property {lettr} line 7: Federal depreciation deduction"),
            )
            .with_help("Federal depreciation deduction for this activity from Schedule E line 18.")
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.ftb3885a.{p}.l8a"),
                QuestionKind::Money,
                "california",
                format!("FTB 3885A Property {lettr} line 8a: California excess depreciation"),
            )
            .with_help("Excess of California depreciation over federal depreciation.")
            .with_citation(C_FTB3885A),
        );
        registry.register_question(
            QuestionDef::new(
                format!("ca.ftb3885a.{p}.l8b"),
                QuestionKind::Money,
                "california",
                format!("FTB 3885A Property {lettr} line 8b: Federal excess depreciation"),
            )
            .with_help("Excess of federal depreciation over California depreciation.")
            .with_citation(C_FTB3885A),
        );
    }

    // FTB 3801 general inputs & lines
    registry.register_question(
        QuestionDef::new(
            "ca.rental.passthrough_entity",
            QuestionKind::Bool,
            "california",
            "Rental activity held through pass-through entity (partnership or S corporation)",
        )
        .with_help(
            "California rental real estate held through pass-through entities is unsupported.",
        )
        .with_citation(C_FTB3801),
    );
    registry.register_question(
        QuestionDef::new(
            "ca.mfs_lived_apart_all_year",
            QuestionKind::Bool,
            "california",
            "Married filing separately and lived apart from spouse at all times during 2025",
        )
        .with_help(
            "Under R&TC § 17551, MFS filers who lived apart all year receive up to $12,500 special allowance.",
        )
        .with_citation(C_FTB3801),
    );
    registry.register_question(
        QuestionDef::new(
            "ca.ftb3801.other_passive_activities",
            QuestionKind::Money,
            "california",
            "FTB 3801 lines 2a-2d: Net income or loss from other passive activities",
        )
        .with_help("Other passive activities beyond rental real estate.")
        .with_citation(C_FTB3801),
    );

    for (line, desc) in [
        (
            "l1a",
            "Rental real estate activities with active participation - net income",
        ),
        (
            "l1b",
            "Rental real estate activities with active participation - net loss",
        ),
        (
            "l1c",
            "Rental real estate activities with active participation - prior year unallowed losses",
        ),
        ("l1d", "Combine lines 1a, 1b, and 1c"),
        ("l2a", "All other passive activities - net income"),
        ("l2b", "All other passive activities - net loss"),
        (
            "l2c",
            "All other passive activities - prior year unallowed losses",
        ),
        ("l2d", "Combine lines 2a, 2b, and 2c"),
        ("l3", "Combine lines 1d and 2d"),
        ("l4", "Smaller of line 1b or line 3"),
        (
            "l5",
            "California special allowance maximum ($150,000 or $75,000 MFS)",
        ),
        ("l6", "California modified adjusted gross income"),
        ("l7", "Subtract line 6 from line 5"),
        ("l8", "Multiply line 7 by 50%"),
        ("l9", "Smaller of line 4 or line 8"),
        ("l10", "Total passive income (add line 1a and line 2a)"),
        ("l11", "Total losses allowed (add line 9 and line 10)"),
    ] {
        registry.register_question(
            QuestionDef::new(
                format!("ca.ftb3801.{line}"),
                QuestionKind::Money,
                "california",
                format!("FTB 3801 line {line}: {desc}"),
            )
            .with_help(desc)
            .with_citation(C_FTB3801),
        );
    }
}
