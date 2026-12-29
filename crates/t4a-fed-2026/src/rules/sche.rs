//! Schedule E (Form 1040) Part I: Supplemental Income and Loss (Rental Real Estate) — TY2026
//!
//! Citations: `irs.dft.f1040se.2026`, `irs.p527.2025`, `irs.p946.2025` pp.33, 40-41,
//! `congress.usc26.2026 §§ 168(g), 469(i)`.

use super::*;
use crate::Phase2Params;
use t4a_tax_kernel::schedules_ace::{
    compute_sche_deductible_loss, compute_sche_domestic_gds_2026, compute_sche_foreign_ads_2026,
    compute_sche_l24_rental_and_royalty_income, compute_sche_part_net, compute_sche_rental_net,
    compute_sche_rental_total_expenses, compute_sche_total_income,
    compute_sche_unallowed_carryforward,
};

const C_SCHE: &str = "irs.dft.f1040se.2026; irs.p527.2025 p.14; irs.p946.2025 pp.33, 40-41";

pub const MAX_RENTAL_PROPERTIES: usize = 3;

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_return_inputs(g);

    for p in 0..MAX_RENTAL_PROPERTIES {
        register_property(g, p)?;
    }

    register_summary(g)?;
    Ok(())
}

fn register_return_inputs(g: &mut Graph) {
    let inputs = [
        (
            "us.sche.line_a_1099_required",
            "Schedule E Question A: Required to file Forms 1099",
        ),
        (
            "us.sche.line_b_1099_filed",
            "Schedule E Question B: Filed required Forms 1099",
        ),
        ("us.sche.royalties", "Schedule E royalties received"),
        (
            "us.sche.part_ii_k1",
            "Schedule E Part II: Partnership / S corp K-1 income or loss",
        ),
        (
            "us.sche.part_iii_estate",
            "Schedule E Part III: Estate or trust income or loss",
        ),
        (
            "us.sche.part_iv_remic",
            "Schedule E Part IV: REMIC income or loss",
        ),
        (
            "us.sche.farm_rental_4835",
            "Schedule E Part V: Form 4835 farm rental income or loss",
        ),
        (
            "us.rental.real_estate_professional",
            "IRC § 469(c)(7) real estate professional status",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }
}

fn register_property(g: &mut Graph, p: usize) -> Result<(), GraphError> {
    let pref = format!("us.rental.property.{p}");

    for field in [
        "address.street",
        "address.city",
        "address.state",
        "address.zip",
        "property_type",
        "fair_rental_days",
        "personal_use_days",
        "qjv",
        "active_participation",
        "disposed_of_in_tax_year",
        "prior_unallowed_loss",
        "building_basis",
        "prior_depreciation",
        "placed_in_service_year",
        "placed_in_service_month",
        "is_foreign",
        "l18_user",
        "depreciation_override",
        "eligibility.owned_residential_building",
        "eligibility.rental_only_from_placement",
        "eligibility.mandatory_foreign_ads_from_placement",
        "eligibility.no_tax_exempt_use",
        "eligibility.no_tax_exempt_bond_financing",
        "eligibility.no_lease_based_minimum",
        "eligibility.unchanged_separate_building_cost_basis",
        "eligibility.full_calendar_years_without_disposition",
        "eligibility.non_table_sl_from_placement",
        "eligibility.reconciled_allowed_or_allowable_history",
        "l3",
        "l4",
        "l5",
        "l6",
        "l7",
        "l8",
        "l9",
        "l10",
        "l11",
        "l12",
        "l13a",
        "l13b",
        "l13_user",
        "l14",
        "l15",
        "l16",
        "l17",
        "l19_user",
        "other_expenses",
    ] {
        g.register_input(format!("{pref}.{field}"), field);
    }

    // Property scope check
    node(
        g,
        &format!("{pref}.scope_check"),
        "Schedule E property supported scope check",
        "Flags personal use > 0, non-residential property type, disposition, or royalties as Unsupported",
        C_SCHE,
        &[
            &format!("{pref}.property_type"),
            &format!("{pref}.personal_use_days"),
            &format!("{pref}.disposed_of_in_tax_year"),
            &format!("{pref}.l4"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                let p_type = c.get_integer(&format!("{pr}.property_type"));
                if p_type != 0 && p_type != 1 && p_type != 2 {
                    unsupported(c, &format!("{pr}.property_type"), C_SCHE);
                }
                if c.get_integer(&format!("{pr}.personal_use_days")) > 0 {
                    unsupported(c, &format!("{pr}.personal_use_days"), C_SCHE);
                }
                if c.get_bool(&format!("{pr}.disposed_of_in_tax_year")) {
                    unsupported(c, &format!("{pr}.disposed_of_in_tax_year"), C_SCHE);
                }
                if !c.get_money(&format!("{pr}.l4")).is_zero() {
                    unsupported(c, &format!("{pr}.l4"), C_SCHE);
                }
                Value::Bool(true)
            }
        },
    )?;

    // Line 13: Non-mortgage interest (2026 Draft Schedule E splits 13a vehicle loan + 13b other)
    money(
        g,
        &format!("{pref}.l13"),
        "Interest (non-mortgage): Lines 13a + 13b",
        "Vehicle loan interest (l13a) + other interest (l13b) + direct l13_user",
        C_SCHE,
        &[
            &format!("{pref}.l13a"),
            &format!("{pref}.l13b"),
            &format!("{pref}.l13_user"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                c.get_money(&format!("{pr}.l13a"))
                    + c.get_money(&format!("{pr}.l13b"))
                    + c.get_money(&format!("{pr}.l13_user"))
            }
        },
    )?;

    // Line 18: Depreciation expense or depletion
    money(
        g,
        &format!("{pref}.l18"),
        "Depreciation expense or depletion",
        "Depreciation override, Form 4562 Schedule E deduction, domestic 27.5-yr GDS, foreign 30-yr ADS, or l18_user",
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
                let basis = c.get_money(&format!("{pr}.building_basis"));
                let prior = c.get_money(&format!("{pr}.prior_depreciation"));
                let year = c.get_integer(&format!("{pr}.placed_in_service_year"));
                let month = c.get_integer(&format!("{pr}.placed_in_service_month"));
                if !basis.is_zero() && year > 0 && month > 0 {
                    if is_foreign {
                        if let Some(dep) =
                            foreign_residential_ads_2026(c, &pr, basis, prior, year, month)
                        {
                            return dep;
                        }
                    } else if let Some(dep) =
                        compute_sche_domestic_gds_2026(basis.cents(), year, month)
                    {
                        return Money::from_cents(dep);
                    } else {
                        unsupported(c, &format!("{pr}.placed_in_service_year"), C_SCHE);
                        return Money::ZERO;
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
    let scope_str = format!("{pref}.scope_check");
    exp_deps.push(&l18_str);
    exp_deps.push(&scope_str);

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
                let mut all = [0i64; 15];
                for (idx, n) in (5..=17).chain(19..=19).enumerate() {
                    all[idx] = c.get_money(&format!("{pr}.l{n}")).cents();
                }
                all[14] = c.get_money(&format!("{pr}.l18")).cents();
                Money::from_cents(compute_sche_rental_total_expenses(&all))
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
                Money::from_cents(compute_sche_rental_net(
                    c.get_money(&format!("{pr}.l3")).cents(),
                    c.get_money(&format!("{pr}.l20")).cents(),
                ))
            }
        },
    )?;

    // Line 22: Deductible rental real estate loss after limitation
    money(
        g,
        &format!("{pref}.l22"),
        "Deductible rental real estate loss after limitation",
        "Zero if profit; full loss if exception applies; Form 8582 Part VIII col c otherwise",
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
                Money::from_cents(compute_sche_deductible_loss(
                    c.get_money(&format!("{pr}.l21")).cents(),
                    c.get_bool("us.f8582.required"),
                    c.get_money(&format!("us.f8582.pt8.{p_idx}.col_c")).cents(),
                ))
            }
        },
    )?;

    // Unallowed passive loss carryforward to TY2027 (matching t4a-import)
    money(
        g,
        &format!("{pref}.unallowed_loss_carryforward"),
        "Unallowed rental loss carryforward to 2027",
        "Form 8582 Part VII col c; zero if exception applies or profit",
        C_SCHE,
        &[
            &format!("{pref}.l21"),
            "us.f8582.required",
            &format!("us.f8582.pt7.{p}.col_c"),
        ],
        {
            let p_idx = p;
            move |c| {
                let pr = format!("us.rental.property.{p_idx}");
                Money::from_cents(compute_sche_unallowed_carryforward(
                    c.get_money(&format!("{pr}.l21")).cents(),
                    c.get_bool("us.f8582.required"),
                    c.get_money(&format!("us.f8582.pt7.{p_idx}.col_c")).cents(),
                ))
            }
        },
    )?;

    Ok(())
}

/// Foreign residential straight-line ADS depreciation: 30-yr (2018+) or 40-yr (1987-2017)
/// (`IRC § 168(g)`, `Pub 946 p. 25, p. 33 fn. 1, pp. 40-41`; `Pub 527 p. 14 Table 2-1 fn. 1`).
fn foreign_residential_ads_2026(
    c: &EvalContext,
    pr: &str,
    basis: Money,
    prior: Money,
    year: i64,
    month: i64,
) -> Option<Money> {
    let params = &Phase2Params::load().rental_passive_loss;
    for flag in [
        "owned_residential_building",
        "rental_only_from_placement",
        "mandatory_foreign_ads_from_placement",
        "no_tax_exempt_use",
        "no_tax_exempt_bond_financing",
        "no_lease_based_minimum",
        "unchanged_separate_building_cost_basis",
        "full_calendar_years_without_disposition",
        "non_table_sl_from_placement",
        "reconciled_allowed_or_allowable_history",
    ] {
        if c.get(&format!("{pr}.eligibility.{flag}")).as_bool() == Some(false) {
            unsupported(c, &format!("{pr}.eligibility.{flag}"), C_SCHE);
            return Some(Money::ZERO);
        }
    }
    let earliest = i64::from(params.foreign_pre_tcja_earliest_service_year);
    if !(earliest..=2026).contains(&year) || !(1..=12).contains(&month) || basis <= Money::ZERO {
        unsupported(c, &format!("{pr}.placed_in_service_year"), C_SCHE);
        return Some(Money::ZERO);
    }
    if prior < Money::ZERO || prior > basis || (year == 2026 && prior != Money::ZERO) {
        c.emit_error(
            "Prior depreciation must be nonnegative, at most basis, and $0 in placement year",
            vec![format!("{pr}.prior_depreciation")],
            Some(C_SCHE.into()),
        );
        return Some(Money::ZERO);
    }
    let recovery_years = if year < i64::from(params.foreign_earliest_service_year) {
        params.foreign_pre_tcja_ads_recovery_years
    } else {
        params.foreign_ads_recovery_years
    };
    Some(Money::from_cents(compute_sche_foreign_ads_2026(
        basis.cents(),
        prior.cents(),
        year,
        month,
        recovery_years,
    )))
}

fn register_summary(g: &mut Graph) -> Result<(), GraphError> {
    sum(
        g,
        "us.sche.l23a",
        "Total rents received",
        "Sum of property rents",
        C_SCHE,
        &[
            "us.rental.property.0.l3",
            "us.rental.property.1.l3",
            "us.rental.property.2.l3",
        ],
    )?;

    money(
        g,
        "us.sche.l23b",
        "Total royalties received",
        "Schedule K-1 royalties (1065 Box 7 / 1120-S Box 6); direct Schedule E royalties remain unsupported",
        C_SCHE,
        &[
            "us.sche.royalties",
            "us.rental.property.0.l4",
            "us.rental.property.1.l4",
            "us.rental.property.2.l4",
            "us.k1.part1.royalties",
        ],
        |c| {
            let direct = c.get_money("us.sche.royalties")
                + c.get_money("us.rental.property.0.l4")
                + c.get_money("us.rental.property.1.l4")
                + c.get_money("us.rental.property.2.l4");
            if !direct.is_zero() {
                unsupported(c, "us.sche.royalties", C_SCHE);
            }
            direct + c.get_money("us.k1.part1.royalties")
        },
    )?;

    sum(
        g,
        "us.sche.l23c",
        "Total mortgage interest",
        "Sum of property mortgage interest",
        C_SCHE,
        &[
            "us.rental.property.0.l12",
            "us.rental.property.1.l12",
            "us.rental.property.2.l12",
        ],
    )?;

    sum(
        g,
        "us.sche.l23d",
        "Total depreciation expense",
        "Sum of property depreciation",
        C_SCHE,
        &[
            "us.rental.property.0.l18",
            "us.rental.property.1.l18",
            "us.rental.property.2.l18",
        ],
    )?;

    sum(
        g,
        "us.sche.l23e",
        "Total expenses",
        "Sum of property expenses",
        C_SCHE,
        &[
            "us.rental.property.0.l20",
            "us.rental.property.1.l20",
            "us.rental.property.2.l20",
        ],
    )?;

    money(
        g,
        "us.sche.l24",
        "Rental real estate and royalty income (positive line 21 + line 23b)",
        "sum(max(0, property.p.l21)) + max(0, us.sche.l23b)",
        C_SCHE,
        &[
            "us.rental.property.0.l21",
            "us.rental.property.1.l21",
            "us.rental.property.2.l21",
            "us.sche.l23b",
        ],
        |c| {
            let mut nets = [0i64; MAX_RENTAL_PROPERTIES];
            for (p, slot) in nets.iter_mut().enumerate() {
                *slot = c.get_money(&format!("us.rental.property.{p}.l21")).cents();
            }
            Money::from_cents(compute_sche_l24_rental_and_royalty_income(
                &nets,
                c.get_money("us.sche.l23b").cents(),
            ))
        },
    )?;

    sum(
        g,
        "us.sche.l25",
        "Total deductible rental real estate loss",
        "Sum of property deductible losses",
        C_SCHE,
        &[
            "us.rental.property.0.l22",
            "us.rental.property.1.l22",
            "us.rental.property.2.l22",
        ],
    )?;

    money(
        g,
        "us.sche.l26",
        "Total rental real estate income or loss",
        "us.sche.l24 - us.sche.l25",
        C_SCHE,
        &["us.sche.l24", "us.sche.l25"],
        |c| {
            Money::from_cents(compute_sche_part_net(
                c.get_money("us.sche.l24").cents(),
                c.get_money("us.sche.l25").cents(),
            ))
        },
    )?;

    // Part II: Partnerships and S Corporations (Schedule K-1)
    super::copy(g, "us.sche.l29a_h", "us.k1.part2.passive_income", C_SCHE)?;
    super::copy(g, "us.sche.l29a_k", "us.k1.part2.nonpassive_income", C_SCHE)?;
    super::copy(g, "us.sche.l29b_g", "us.k1.part2.passive_loss", C_SCHE)?;
    super::copy(g, "us.sche.l29b_i", "us.k1.part2.nonpassive_loss", C_SCHE)?;
    sum(
        g,
        "us.sche.l30",
        "Schedule E line 30: Total partnership & S corp income",
        "Line 29a columns (h) + (k)",
        C_SCHE,
        &["us.sche.l29a_h", "us.sche.l29a_k"],
    )?;
    sum(
        g,
        "us.sche.l31",
        "Schedule E line 31: Total partnership & S corp losses",
        "Line 29b columns (g) + (i) (loss magnitude)",
        C_SCHE,
        &["us.sche.l29b_g", "us.sche.l29b_i"],
    )?;
    money(
        g,
        "us.sche.l32",
        "Schedule E line 32: Total partnership and S corporation income or (loss)",
        "Line 30 - line 31",
        C_SCHE,
        &["us.sche.l30", "us.sche.l31"],
        |c| {
            Money::from_cents(compute_sche_part_net(
                c.get_money("us.sche.l30").cents(),
                c.get_money("us.sche.l31").cents(),
            ))
        },
    )?;

    // Part III: Estates and Trusts (Schedule K-1 Form 1041)
    super::copy(g, "us.sche.l34a_d", "us.k1.part3.passive_income", C_SCHE)?;
    super::copy(g, "us.sche.l34a_f", "us.k1.part3.nonpassive_income", C_SCHE)?;
    super::copy(g, "us.sche.l34b_c", "us.k1.part3.passive_loss", C_SCHE)?;
    super::copy(g, "us.sche.l34b_e", "us.k1.part3.nonpassive_loss", C_SCHE)?;
    sum(
        g,
        "us.sche.l35",
        "Schedule E line 35: Total estate & trust income",
        "Line 34a columns (d) + (f)",
        C_SCHE,
        &["us.sche.l34a_d", "us.sche.l34a_f"],
    )?;
    sum(
        g,
        "us.sche.l36",
        "Schedule E line 36: Total estate & trust deductions/losses",
        "Line 34b columns (c) + (e) (loss magnitude)",
        C_SCHE,
        &["us.sche.l34b_c", "us.sche.l34b_e"],
    )?;
    money(
        g,
        "us.sche.l37",
        "Schedule E line 37: Total estate and trust income or (loss)",
        "Line 35 - line 36",
        C_SCHE,
        &["us.sche.l35", "us.sche.l36"],
        |c| {
            Money::from_cents(compute_sche_part_net(
                c.get_money("us.sche.l35").cents(),
                c.get_money("us.sche.l36").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.sche.l41",
        "Total Schedule E income or (loss) (-> Schedule 1 line 5)",
        "Schedule E Parts I + II + III (lines 26 + 32 + 37); flags RE professional or unsupported legacy/Parts IV-V if present",
        C_SCHE,
        &[
            "us.sche.l26",
            "us.sche.l32",
            "us.sche.l37",
            "us.sche.l23b",
            "us.k1.scope_check",
            "us.sche.part_ii_k1",
            "us.sche.part_iii_estate",
            "us.sche.part_iv_remic",
            "us.sche.farm_rental_4835",
            "us.rental.real_estate_professional",
        ],
        |c| {
            if c.get_bool("us.rental.real_estate_professional") {
                unsupported(c, "us.rental.real_estate_professional", C_SCHE);
            }
            for id in [
                "us.sche.part_ii_k1",
                "us.sche.part_iii_estate",
                "us.sche.part_iv_remic",
                "us.sche.farm_rental_4835",
            ] {
                if !c.get_money(id).is_zero() {
                    unsupported(c, id, C_SCHE);
                }
            }
            let _ = c.get_money("us.sche.l23b");
            let _ = c.get_bool("us.k1.scope_check");
            Money::from_cents(compute_sche_total_income(
                c.get_money("us.sche.l26").cents(),
                c.get_money("us.sche.l32").cents(),
                c.get_money("us.sche.l37").cents(),
            ))
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_2018_foreign_residential_uses_40yr_ads_in_2026() {
        let mut g = Graph::new();
        let mut iv = t4a_model::InterviewRegistry::new();
        crate::register(&mut g, &mut iv).unwrap();
        g.set_value("us.filing_status", Value::Enum("single".into()));
        g.set_value("us.rental.property.0.property_type", Value::Integer(1));
        g.set_value("us.rental.property.0.is_foreign", Value::Bool(true));
        g.set_value(
            "us.rental.property.0.building_basis",
            Value::Money(Money::from_dollars(480_000)),
        );
        // Aug 2016: h=9 ($4,500) + 9 full years 2017..2025 ($108,000) = $112,500 prior.
        g.set_value(
            "us.rental.property.0.prior_depreciation",
            Value::Money(Money::from_dollars(112_500)),
        );
        g.set_value(
            "us.rental.property.0.placed_in_service_year",
            Value::Integer(2016),
        );
        g.set_value(
            "us.rental.property.0.placed_in_service_month",
            Value::Integer(8),
        );
        g.set_value("us.rental.property.0.fair_rental_days", Value::Integer(365));
        g.set_value("us.rental.property.0.personal_use_days", Value::Integer(0));
        g.set_value(
            "us.rental.property.0.l3",
            Value::Money(Money::from_dollars(20_000)),
        );
        assert_eq!(
            g.get_value("us.rental.property.0.l18"),
            &Value::Money(Money::from_dollars(12_000))
        );
    }
}
