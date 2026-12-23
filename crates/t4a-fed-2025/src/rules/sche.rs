//! Schedule E (Form 1040) Part I and Form 8582: Rental Real Estate & Passive Activity Loss Limitations — TY2025
use super::*;
use crate::rental_depreciation::{Asset, Eligibility, foreign_residential_ads_2025};
use crate::{FilingStatus, Params};

const C_SCHE: &str = "irs.f1040se.2025; irs.i1040se.2025 pp.1-12; irs.p527.2025";
const C_F8582: &str = "irs.f8582.2025; irs.i8582.2025 pp.1-13; irs.p925.2025; IRC § 469";

pub const MAX_RENTAL_PROPERTIES: usize = 3;

fn copy(g: &mut Graph, id: &str, dep: &str, cite: &str) -> Result<(), GraphError> {
    let dep_owned = dep.to_string();
    money(g, id, id, dep, cite, &[dep], move |c| {
        c.get_money(&dep_owned)
    })
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for p in 0..MAX_RENTAL_PROPERTIES {
        register_property(g, p)?;
    }

    register_summary(g)?;
    register_form_8582(g)?;

    Ok(())
}

fn register_property(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("us.rental.property.{p}");

    // Line 18: Depreciation expense or depletion
    money(
        g,
        &format!("{pref}.l18"),
        "Depreciation expense or depletion",
        "Depreciation from domestic 27.5-yr GDS, foreign 30-yr ADS, override or l18_user",
        C_SCHE,
        &[
            &format!("{pref}.is_foreign"),
            &format!("{pref}.depreciation_override"),
            &format!("{pref}.l18_user"),
            &format!("{pref}.building_basis"),
            &format!("{pref}.prior_depreciation"),
            &format!("{pref}.placed_in_service_year"),
            &format!("{pref}.placed_in_service_month"),
            &format!("{pref}.eligibility.owned_residential_building"),
            &format!("{pref}.eligibility.rental_only_from_placement"),
            &format!("{pref}.eligibility.mandatory_foreign_ads_from_placement"),
            &format!("{pref}.eligibility.no_tax_exempt_use"),
            &format!("{pref}.eligibility.no_tax_exempt_bond_financing"),
            &format!("{pref}.eligibility.no_lease_based_minimum"),
            &format!("{pref}.eligibility.unchanged_separate_building_cost_basis"),
            &format!("{pref}.eligibility.full_calendar_years_without_disposition"),
            &format!("{pref}.eligibility.non_table_sl_from_placement"),
            &format!("{pref}.eligibility.reconciled_allowed_or_allowable_history"),
            &format!("us.f4562.sche.{p}.l22"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                if !c.get(&format!("{pr}.depreciation_override")).is_absent() {
                    return c.get_money(&format!("{pr}.depreciation_override"));
                }
                let f4562_dep = c.get_money(&format!("us.f4562.sche.{p_idx}.l22"));
                if !f4562_dep.is_zero() {
                    return f4562_dep + c.get_money(&format!("{pr}.l18_user"));
                }
                let is_foreign = c.get_bool(&format!("{pr}.is_foreign"));
                if is_foreign {
                    let basis = c.get_money(&format!("{pr}.building_basis"));
                    let prior = c.get_money(&format!("{pr}.prior_depreciation"));
                    let year = c.get_integer(&format!("{pr}.placed_in_service_year"));
                    let month = c.get_integer(&format!("{pr}.placed_in_service_month"));
                    if !basis.is_zero() && year > 0 && month > 0 {
                        let elig = Eligibility {
                            owned_residential_building: c
                                .get(&format!("{pr}.eligibility.owned_residential_building"))
                                .as_bool()
                                .or(Some(true)),
                            rental_only_from_placement: c
                                .get(&format!("{pr}.eligibility.rental_only_from_placement"))
                                .as_bool()
                                .or(Some(true)),
                            mandatory_foreign_ads_from_placement: c
                                .get(&format!(
                                    "{pr}.eligibility.mandatory_foreign_ads_from_placement"
                                ))
                                .as_bool()
                                .or(Some(true)),
                            no_tax_exempt_use: c
                                .get(&format!("{pr}.eligibility.no_tax_exempt_use"))
                                .as_bool()
                                .or(Some(true)),
                            no_tax_exempt_bond_financing: c
                                .get(&format!("{pr}.eligibility.no_tax_exempt_bond_financing"))
                                .as_bool()
                                .or(Some(true)),
                            no_lease_based_minimum: c
                                .get(&format!("{pr}.eligibility.no_lease_based_minimum"))
                                .as_bool()
                                .or(Some(true)),
                            unchanged_separate_building_cost_basis: c
                                .get(&format!(
                                    "{pr}.eligibility.unchanged_separate_building_cost_basis"
                                ))
                                .as_bool()
                                .or(Some(true)),
                            full_calendar_years_without_disposition: c
                                .get(&format!(
                                    "{pr}.eligibility.full_calendar_years_without_disposition"
                                ))
                                .as_bool()
                                .or(Some(true)),
                            non_table_sl_from_placement: c
                                .get(&format!("{pr}.eligibility.non_table_sl_from_placement"))
                                .as_bool()
                                .or(Some(true)),
                            reconciled_allowed_or_allowable_history: c
                                .get(&format!(
                                    "{pr}.eligibility.reconciled_allowed_or_allowable_history"
                                ))
                                .as_bool()
                                .or(Some(true)),
                        };
                        let asset = Asset {
                            building_basis_usd: basis,
                            prior_allowed_or_allowable_usd: prior,
                            placed_in_service_year: year as i32,
                            placed_in_service_month: month as u8,
                            eligibility: elig,
                        };
                        match foreign_residential_ads_2025(&asset) {
                            Ok(dep) => return dep.depreciation_usd.round_dollars(),
                            Err(err) => {
                                use crate::rental_depreciation::DepreciationError;
                                match err {
                                    DepreciationError::UnsupportedServiceYear
                                    | DepreciationError::UnsupportedScope(_)
                                    | DepreciationError::MissingConfirmation(_) => {
                                        c.emit_unsupported(
                                            format!("Foreign rental depreciation: {err}"),
                                            vec![format!("{pr}.placed_in_service_year")],
                                            Some(C_SCHE.into()),
                                        );
                                    }
                                    DepreciationError::InvalidServiceMonth
                                    | DepreciationError::NonpositiveBuildingBasis
                                    | DepreciationError::InvalidPriorDepreciation
                                    | DepreciationError::PriorDepreciationInPlacementYear => {
                                        c.emit_error(
                                            format!("Foreign rental depreciation: {err}"),
                                            vec![format!("{pr}.prior_depreciation")],
                                            Some(C_SCHE.into()),
                                        );
                                    }
                                }
                            }
                        }
                    }
                } else {
                    let basis = c.get_money(&format!("{pr}.building_basis"));
                    let year = c.get_integer(&format!("{pr}.placed_in_service_year"));
                    let month = c.get_integer(&format!("{pr}.placed_in_service_month"));
                    if !basis.is_zero() && year > 0 && month > 0 {
                        let y = year as i32;
                        if y < 2025 && y > 1997 {
                            // Domestic 27.5-yr GDS full year: basis * 2 / 55
                            return basis.mul_rate(Rate::new(2, 55)).round_dollars();
                        } else if y == 2025 && (1..=12).contains(&month) {
                            let half_months = 2 * (12 - month as i128) + 1;
                            return basis.mul_rate(Rate::new(half_months, 660)).round_dollars();
                        }
                    }
                }
                c.get_money(&format!("{pr}.l18_user"))
            }
        },
    )?;

    // Line 19: Other rental expenses (including Form 4562 Part VI Line 44 amortization)
    money(
        g,
        &format!("{pref}.l19"),
        "Other rental expenses (including Form 4562 Line 44 amortization)",
        "l19_user + other_expenses + us.f4562.sche.{p}.l44",
        C_SCHE,
        &[
            &format!("{pref}.l19_user"),
            &format!("{pref}.other_expenses"),
            &format!("us.f4562.sche.{p}.l44"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                c.get_money(&format!("{pr}.l19_user"))
                    + c.get_money(&format!("{pr}.other_expenses"))
                    + c.get_money(&format!("us.f4562.sche.{p_idx}.l44"))
            }
        },
    )?;

    // Line 20: Total expenses
    let expense_lines: Vec<String> = (5..=17)
        .chain(19..=19)
        .map(|n| format!("{pref}.l{n}"))
        .collect();
    let mut exp_deps: Vec<&str> = expense_lines.iter().map(String::as_str).collect();
    let l18_str = format!("{pref}.l18");
    exp_deps.push(&l18_str);

    money(
        g,
        &format!("{pref}.l20"),
        "Total expenses",
        "sum(l5..l19)",
        C_SCHE,
        &exp_deps,
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                let mut sum = c.get_money(&format!("{pr}.l18"));
                for n in (5..=17).chain(19..=19) {
                    sum += c.get_money(&format!("{pr}.l{n}"));
                }
                sum
            }
        },
    )?;

    // Line 21: Net rental income or loss
    money(
        g,
        &format!("{pref}.l21"),
        "Net rental income or (loss)",
        "l3 - l20",
        C_SCHE,
        &[&format!("{pref}.l3"), &format!("{pref}.l20")],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                c.get_money(&format!("{pr}.l3")) - c.get_money(&format!("{pr}.l20"))
            }
        },
    )?;

    // Line 22: Deductible rental real estate loss after limitation
    money(
        g,
        &format!("{pref}.l22"),
        "Deductible rental real estate loss after limitation",
        "Zero if profit; full loss if exception applies or line 3 >= 0; Form 8582 Part VIII col c otherwise",
        C_SCHE,
        &[
            &format!("{pref}.l21"),
            "us.f8582.required",
            &format!("us.f8582.pt8.{p}.col_c"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                let l21 = c.get_money(&format!("{pr}.l21"));
                if l21 >= Money::ZERO {
                    Money::ZERO
                } else if !c.get_bool("us.f8582.required") {
                    -l21
                } else {
                    c.get_money(&format!("us.f8582.pt8.{p_idx}.col_c"))
                }
            }
        },
    )?;

    // Carryforward fact: unallowed passive loss carryforward to TY2026
    money(
        g,
        &format!("{pref}.unallowed_loss_carryforward"),
        "Unallowed rental loss carryforward to 2026",
        "Form 8582 Part VII col c; zero if exception applies or profit",
        C_F8582,
        &[
            &format!("{pref}.l21"),
            "us.f8582.required",
            &format!("us.f8582.pt7.{p}.col_c"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                let l21 = c.get_money(&format!("{pr}.l21"));
                if l21 >= Money::ZERO || !c.get_bool("us.f8582.required") {
                    Money::ZERO
                } else {
                    c.get_money(&format!("us.f8582.pt7.{p_idx}.col_c"))
                }
            }
        },
    )?;

    Ok(())
}

fn register_summary(g: &mut Graph) -> Result<(), GraphError> {
    // Line 23a: Total rents
    sum(
        g,
        "us.sche.l23a",
        "Total rents received",
        C_SCHE,
        &[
            "us.rental.property.0.l3",
            "us.rental.property.1.l3",
            "us.rental.property.2.l3",
        ],
    )?;

    // Line 23b: Total royalties (Schedule K-1 royalties flow to Part I line 4)
    copy(g, "us.sche.l23b", "us.k1.part1.royalties", C_SCHE)?;

    // Line 23c: Total mortgage interest
    sum(
        g,
        "us.sche.l23c",
        "Total mortgage interest",
        C_SCHE,
        &[
            "us.rental.property.0.l12",
            "us.rental.property.1.l12",
            "us.rental.property.2.l12",
        ],
    )?;

    // Line 23d: Total depreciation
    sum(
        g,
        "us.sche.l23d",
        "Total depreciation expense",
        C_SCHE,
        &[
            "us.rental.property.0.l18",
            "us.rental.property.1.l18",
            "us.rental.property.2.l18",
        ],
    )?;

    // Line 23e: Total expenses
    sum(
        g,
        "us.sche.l23e",
        "Total expenses",
        C_SCHE,
        &[
            "us.rental.property.0.l20",
            "us.rental.property.1.l20",
            "us.rental.property.2.l20",
        ],
    )?;

    // Line 24: Positive amounts from line 21
    money(
        g,
        "us.sche.l24",
        "Rental real estate income (positive line 21)",
        "sum(max(0, property.p.l21))",
        C_SCHE,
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

    // Line 25: Losses from line 22
    sum(
        g,
        "us.sche.l25",
        "Total deductible rental real estate loss",
        C_SCHE,
        &[
            "us.rental.property.0.l22",
            "us.rental.property.1.l22",
            "us.rental.property.2.l22",
        ],
    )?;

    // Line 26: Total rental real estate and royalty income or (loss)
    money(
        g,
        "us.sche.l26",
        "Total rental real estate and royalty income or loss",
        "us.sche.l24 - us.sche.l25 + us.sche.l23b",
        C_SCHE,
        &["us.sche.l24", "us.sche.l25", "us.sche.l23b"],
        |c| c.get_money("us.sche.l24") - c.get_money("us.sche.l25") + c.get_money("us.sche.l23b"),
    )?;

    // Part II: Income or Loss From Partnerships and S Corporations (Schedule K-1)
    copy(g, "us.sche.l29a_h", "us.k1.part2.passive_income", C_SCHE)?;
    copy(g, "us.sche.l29a_k", "us.k1.part2.nonpassive_income", C_SCHE)?;
    copy(g, "us.sche.l29b_g", "us.k1.part2.passive_loss", C_SCHE)?;
    copy(g, "us.sche.l29b_i", "us.k1.part2.nonpassive_loss", C_SCHE)?;
    sum(
        g,
        "us.sche.l30",
        "Total partnership and S corporation income",
        C_SCHE,
        &["us.sche.l29a_h", "us.sche.l29a_k"],
    )?;
    sum(
        g,
        "us.sche.l31",
        "Total partnership and S corporation loss",
        C_SCHE,
        &["us.sche.l29b_g", "us.sche.l29b_i"],
    )?;
    money(
        g,
        "us.sche.l32",
        "Total partnership and S corporation income or loss",
        "us.sche.l30 - us.sche.l31",
        C_SCHE,
        &["us.sche.l30", "us.sche.l31"],
        |c| c.get_money("us.sche.l30") - c.get_money("us.sche.l31"),
    )?;

    // Part III: Income or Loss From Estates and Trusts (Schedule K-1 Form 1041)
    copy(g, "us.sche.l34a_d", "us.k1.part3.passive_income", C_SCHE)?;
    copy(g, "us.sche.l34a_f", "us.k1.part3.nonpassive_income", C_SCHE)?;
    copy(g, "us.sche.l34b_c", "us.k1.part3.passive_loss", C_SCHE)?;
    copy(g, "us.sche.l34b_e", "us.k1.part3.nonpassive_loss", C_SCHE)?;
    sum(
        g,
        "us.sche.l35",
        "Total estate and trust income",
        C_SCHE,
        &["us.sche.l34a_d", "us.sche.l34a_f"],
    )?;
    sum(
        g,
        "us.sche.l36",
        "Total estate and trust loss",
        C_SCHE,
        &["us.sche.l34b_c", "us.sche.l34b_e"],
    )?;
    money(
        g,
        "us.sche.l37",
        "Total estate and trust income or loss",
        "us.sche.l35 - us.sche.l36",
        C_SCHE,
        &["us.sche.l35", "us.sche.l36"],
        |c| c.get_money("us.sche.l35") - c.get_money("us.sche.l36"),
    )?;

    Ok(())
}

fn register_form_8582(g: &mut Graph) -> Result<(), GraphError> {
    // Form 8582 Part I lines:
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

    for line in ["2a", "2b", "2c", "2d"] {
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
        "us.f8582.l3",
        "Combine lines 1d and 2d",
        "us.f8582.l1d",
        C_F8582,
        &["us.f8582.l1d"],
        |c| c.get_money("us.f8582.l1d"),
    )?;

    // Form 8582 Part II: Special Allowance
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
        &["us.filing_status", "us.mfs_lived_apart_all_year"],
        |c| {
            let p = &Params::load().rental_passive_loss;
            match status(c) {
                FilingStatus::Mfs => {
                    if c.get_bool("us.mfs_lived_apart_all_year") {
                        p.phaseout_ceiling_mfs_apart
                    } else {
                        Money::ZERO
                    }
                }
                _ => p.phaseout_ceiling,
            }
        },
    )?;

    money(
        g,
        "us.f8582.l6",
        "Modified Adjusted Gross Income (MAGI)",
        "us.f1040.agi_before_passive_loss or derived pre-passive income",
        C_F8582,
        &[
            "us.f1040.agi_before_passive_loss",
            "us.f1040.l1z",
            "us.sch1.l3",
        ],
        |c| {
            if !c.get("us.f1040.agi_before_passive_loss").is_absent() {
                c.get_money("us.f1040.agi_before_passive_loss")
                    .non_negative()
            } else {
                (c.get_money("us.f1040.l1z") + c.get_money("us.sch1.l3")).non_negative()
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
        ],
        |c| {
            let p = &Params::load().rental_passive_loss;
            let max_allowance = match status(c) {
                FilingStatus::Mfs => {
                    if c.get_bool("us.mfs_lived_apart_all_year") {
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

    money(
        g,
        "us.f8582.l10",
        "Passive income from lines 1a and 2a",
        "us.f8582.l1a",
        C_F8582,
        &["us.f8582.l1a"],
        |c| c.get_money("us.f8582.l1a"),
    )?;

    sum(
        g,
        "us.f8582.l11",
        "Total losses allowed from all passive activities",
        C_F8582,
        &["us.f8582.l9", "us.f8582.l10"],
    )?;

    // Form 8582 filing requirement boolean check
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

            let p = &Params::load().rental_passive_loss;
            let fs = status(c);
            let (max_allowance, magi_ceiling) = match fs {
                FilingStatus::Mfs => {
                    if !c.get_bool("us.mfs_lived_apart_all_year") {
                        return Value::Bool(true);
                    }
                    (p.special_allowance_mfs_apart, p.phaseout_start_mfs_apart)
                }
                _ => (p.special_allowance_max, p.phaseout_start),
            };

            if net_loss > max_allowance {
                return Value::Bool(true);
            }
            let magi = c.get_money("us.f8582.l6");
            if magi > magi_ceiling {
                return Value::Bool(true);
            }

            // Check prior-year unallowed losses and active participation for each property with activity
            for p_idx in 0..MAX_RENTAL_PROPERTIES {
                let pr = format!("us.rental.property.{p_idx}");
                let has_activity = c.get_integer(&format!("{pr}.property_type")) > 0
                    || !c.get(&format!("{pr}.l3")).is_absent()
                    || !c.get(&format!("{pr}.fair_rental_days")).is_absent();
                if has_activity {
                    if !c.get_money(&format!("{pr}.prior_unallowed_loss")).is_zero() {
                        return Value::Bool(true);
                    }
                    if !c.get_bool(&format!("{pr}.active_participation")) {
                        return Value::Bool(true);
                    }
                }
            }

            Value::Bool(false)
        },
    )?;

    // Form 8582 Parts IV, VI, VII, VIII per-property lines
    for p in 0..MAX_RENTAL_PROPERTIES {
        // Part VIII col c: Allowed loss for property p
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

        // Part VII col c: Unallowed loss for property p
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

    // Compute Part IV col e (overall loss) for each property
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

    // Part VI: Allocation of special allowance among overall loss activities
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

    // Part VII: Allocation of unallowed loss proportional to remaining loss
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

pub(super) fn interview(interview: &mut InterviewRegistry) {
    let prop_letters = ["A", "B", "C"];
    for (p, &lettr) in prop_letters.iter().enumerate().take(MAX_RENTAL_PROPERTIES) {
        // Address
        for (field, desc) in [
            ("street", "Street address"),
            ("city", "City"),
            ("state", "State (2-letter code or foreign jurisdiction)"),
            ("zip", "ZIP or postal code"),
        ] {
            interview.register_question(
                QuestionDef::new(
                    format!("us.rental.property.{p}.address.{field}"),
                    QuestionKind::Text,
                    "federal",
                    format!("Rental property {lettr}: {desc}"),
                )
                .with_help(format!("Enter the {field} of rental property {lettr}."))
                .with_citation(C_SCHE),
            );
        }

        // Operation details
        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.property_type"),
                QuestionKind::Choice,
                "federal",
                format!("Rental property {lettr}: Property type (1-8)"),
            )
            .with_choices(vec![
                Choice::new("1", "Single-Family Residence (1)"),
                Choice::new("2", "Multi-Family Residence (2)"),
                Choice::new("3", "Vacation / Short-Term Rental (3)"),
                Choice::new("4", "Commercial (4)"),
                Choice::new("5", "Land (5)"),
                Choice::new("6", "Royalties (6)"),
                Choice::new("7", "Self-Rental (7)"),
                Choice::new("8", "Other (8)"),
            ])
            .with_help("Enter 1 for single-family or 2 for multi-family residential rental.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.fair_rental_days"),
                QuestionKind::Count,
                "federal",
                format!("Rental property {lettr}: Fair rental days"),
            )
            .with_help("Number of days rented at fair rental value during 2025.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.personal_use_days"),
                QuestionKind::Count,
                "federal",
                format!("Rental property {lettr}: Personal use days"),
            )
            .with_help("Number of days used for personal purposes. Must be 0 in supported scope.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.qjv"),
                QuestionKind::Bool,
                "federal",
                format!("Rental property {lettr}: Qualified Joint Venture (QJV)"),
            )
            .with_help("Check if electing Qualified Joint Venture with spouse on MFJ return.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.active_participation"),
                QuestionKind::Bool,
                "federal",
                format!("Rental property {lettr}: Active participation"),
            )
            .with_help(
                "Did you (or your spouse) actively participate in making management decisions for this rental activity?",
            )
            .with_citation(C_F8582),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.prior_unallowed_loss"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr}: Prior year unallowed passive loss"),
            )
            .with_help(
                "Enter prior-year unallowed passive activity loss carryforward from Form 8582.",
            )
            .with_citation(C_F8582),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.is_foreign"),
                QuestionKind::Bool,
                "federal",
                format!("Rental property {lettr}: Located outside the United States"),
            )
            .with_help(
                "True if property is located outside the US, requiring 30-year ADS depreciation under IRC § 168(g).",
            )
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.commercial_or_nonresidential"),
                QuestionKind::Bool,
                "federal",
                format!("Rental property {lettr}: Commercial or nonresidential property"),
            )
            .with_help("Commercial and nonresidential rentals are unsupported.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.disposed_of_in_tax_year"),
                QuestionKind::Bool,
                "federal",
                format!("Rental property {lettr}: Disposed of in 2025"),
            )
            .with_help("Dispositions of rental activities are unsupported.")
            .with_citation(C_SCHE),
        );

        // Depreciation inputs
        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.l18_user"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr}: Domestic depreciation deduction (27.5-yr GDS)"),
            )
            .with_help("User-entered domestic residential depreciation expense.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.depreciation_override"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr}: Depreciation override"),
            )
            .with_help("Explicit depreciation deduction override for line 18.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.building_basis"),
                QuestionKind::Money,
                "federal",
                format!(
                    "Rental property {lettr}: Depreciable building cost basis (excluding land)"
                ),
            )
            .with_help("Original depreciable building basis in USD.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.prior_depreciation"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr}: Prior depreciation allowed or allowable"),
            )
            .with_help("Cumulative depreciation allowed or allowable through Dec 31, 2024.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.placed_in_service_year"),
                QuestionKind::Count,
                "federal",
                format!("Rental property {lettr}: Placed in service year"),
            )
            .with_help("Four-digit year the rental building was placed in service.")
            .with_citation(C_SCHE),
        );

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.placed_in_service_month"),
                QuestionKind::Count,
                "federal",
                format!("Rental property {lettr}: Placed in service month (1-12)"),
            )
            .with_help("Month the rental building was placed in service (1 = Jan, 12 = Dec).")
            .with_citation(C_SCHE),
        );

        for (elig, desc) in [
            ("owned_residential_building", "Owned residential building"),
            (
                "rental_only_from_placement",
                "Rental use only from placement",
            ),
            (
                "mandatory_foreign_ads_from_placement",
                "Mandatory foreign ADS from placement",
            ),
            ("no_tax_exempt_use", "No tax-exempt use"),
            (
                "no_tax_exempt_bond_financing",
                "No tax-exempt bond financing",
            ),
            ("no_lease_based_minimum", "No lease-based minimum"),
            (
                "unchanged_separate_building_cost_basis",
                "Unchanged separate building cost basis",
            ),
            (
                "full_calendar_years_without_disposition",
                "Full calendar years without disposition",
            ),
            (
                "non_table_sl_from_placement",
                "Non-table straight-line from placement",
            ),
            (
                "reconciled_allowed_or_allowable_history",
                "Reconciled allowed or allowable history",
            ),
        ] {
            interview.register_question(
                QuestionDef::new(
                    format!("us.rental.property.{p}.eligibility.{elig}"),
                    QuestionKind::Bool,
                    "federal",
                    format!("Rental property {lettr} ADS eligibility: {desc}"),
                )
                .with_help(desc)
                .with_citation(C_SCHE),
            );
        }

        // Schedule E Part I Lines 3..22
        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.l3"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr} line 3: Rents received"),
            )
            .with_help("Total gross rental income received during 2025.")
            .with_citation(C_SCHE),
        );
        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.l4"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr} line 4: Royalties received"),
            )
            .with_help("Royalties received (unsupported on rental property).")
            .with_citation(C_SCHE),
        );

        for (line, desc) in [
            (5, "Advertising"),
            (6, "Auto and travel"),
            (7, "Cleaning and maintenance"),
            (8, "Commissions"),
            (9, "Insurance"),
            (10, "Legal and other professional fees"),
            (11, "Management fees"),
            (12, "Mortgage interest paid to banks"),
            (13, "Other interest"),
            (14, "Repairs"),
            (15, "Supplies"),
            (16, "Taxes"),
            (17, "Utilities"),
            (18, "Depreciation expense or depletion"),
            (19, "Other rental expenses"),
            (20, "Total expenses"),
            (21, "Net rental income or loss"),
            (22, "Deductible rental real estate loss after limitation"),
        ] {
            interview.register_question(
                QuestionDef::new(
                    format!("us.rental.property.{p}.l{line}"),
                    QuestionKind::Money,
                    "federal",
                    format!("Rental property {lettr} line {line}: {desc}"),
                )
                .with_help(desc)
                .with_citation(C_SCHE),
            );
        }

        interview.register_question(
            QuestionDef::new(
                format!("us.rental.property.{p}.unallowed_loss_carryforward"),
                QuestionKind::Money,
                "federal",
                format!("Rental property {lettr}: Unallowed rental loss carryforward to 2026"),
            )
            .with_help("Passive rental loss carryforward to TY2026 from Form 8582 Part VII.")
            .with_citation(C_F8582),
        );
    }

    // Schedule E Form-level lines & questions
    interview.register_question(
        QuestionDef::new(
            "us.rental.real_estate_professional",
            QuestionKind::Bool,
            "federal",
            "Qualifying real estate professional under IRC § 469(c)(7)",
        )
        .with_help(
            "Did you qualify as a real estate professional under IRC § 469(c)(7)? Unsupported in current release.",
        )
        .with_citation(C_F8582),
    );
    interview.register_question(
        QuestionDef::new(
            "us.sche.line_a_1099_required",
            QuestionKind::Bool,
            "federal",
            "Schedule E Question A: Did you make any payments in 2025 that would require you to file Form(s) 1099?",
        )
        .with_help("Check Yes if required to file Form(s) 1099.")
        .with_citation(C_SCHE),
    );
    interview.register_question(
        QuestionDef::new(
            "us.sche.line_b_1099_filed",
            QuestionKind::Bool,
            "federal",
            "Schedule E Question B: If 'Yes,' did you or will you file required Forms 1099?",
        )
        .with_help("Check Yes if required Form(s) 1099 have been or will be filed.")
        .with_citation(C_SCHE),
    );

    for (line, desc) in [
        ("l23a", "Total rents received across all properties"),
        ("l23b", "Total royalties received across all properties"),
        ("l23c", "Total mortgage interest across all properties"),
        ("l23d", "Total depreciation across all properties"),
        ("l23e", "Total expenses across all properties"),
        ("l24", "Income. Add positive amounts on line 21"),
        ("l25", "Losses. Add rental real estate losses on line 22"),
        (
            "l26",
            "Total rental real estate and royalty income or (loss)",
        ),
        (
            "l41",
            "Total income or (loss) transferred to Schedule 1 line 5",
        ),
    ] {
        interview.register_question(
            QuestionDef::new(
                format!("us.sche.{line}"),
                QuestionKind::Money,
                "federal",
                format!("Schedule E line {line}: {desc}"),
            )
            .with_help(desc)
            .with_citation(C_SCHE),
        );
    }

    // Form 8582 filing requirement & lines
    interview.register_question(
        QuestionDef::new(
            "us.f8582.must_file",
            QuestionKind::Bool,
            "federal",
            "Attach Form 8582 to the return",
        )
        .with_help("Force Form 8582 passive activity loss limitations schedule to be attached.")
        .with_citation(C_F8582),
    );
    interview.register_question(
        QuestionDef::new(
            "us.f8582.required",
            QuestionKind::Bool,
            "federal",
            "Form 8582 filing requirement",
        )
        .with_help("True if Form 8582 is required under IRS rules or must_file is set.")
        .with_citation(C_F8582),
    );
    interview.register_question(
        QuestionDef::new(
            "us.mfs_lived_apart_all_year",
            QuestionKind::Bool,
            "federal",
            "MFS lived apart from spouse at all times during 2025",
        )
        .with_help("For MFS filers, determines whether the $12,500 special allowance applies.")
        .with_citation(C_F8582),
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
        ("l5", "Maximum special allowance ($150,000 or $75,000 MFS)"),
        ("l6", "Modified adjusted gross income"),
        ("l7", "Subtract line 6 from line 5"),
        ("l8", "Multiply line 7 by 50%"),
        ("l9", "Smaller of line 4 or line 8"),
        ("l10", "Total passive income (add line 1a and line 2a)"),
        ("l11", "Total losses allowed (add line 9 and line 10)"),
        (
            "other_passive_activities",
            "Other passive activities income or loss",
        ),
    ] {
        interview.register_question(
            QuestionDef::new(
                format!("us.f8582.{line}"),
                QuestionKind::Money,
                "federal",
                format!("Form 8582 line {line}: {desc}"),
            )
            .with_help(desc)
            .with_citation(C_F8582),
        );
    }
}
