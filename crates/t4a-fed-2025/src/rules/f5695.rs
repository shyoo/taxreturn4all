//! Form 5695 — Residential Energy Credits — TY2025
//! (`congress.usc26.2026 §§ 25C, 25D`; `congress.pl119-21.2025 §§ 70505-70506, p. 181`;
//! `irs.i1040gi.2025, p. 116`).
//!
//! TY2025 is the final active year for both:
//! - Part I — Residential Clean Energy Credit (`IRC § 25D`, 30%, carryforward to 2026 allowed,
//!   `l15 -> us.sch3.l5a`, `l16` = carryforward to 2026).
//! - Part II — Energy Efficient Home Improvement Credit (`IRC § 25C`, 30%, no carryforward,
//!   Section A `$1,200` cap + Section B `$2,000` heat pump / biomass cap, `l32 -> us.sch3.l5b`).
//!
//! Credit limit ordering is strictly acyclic:
//!   `f5695 Part II (sch3.l5b)` -> `f8812 (f1040.l19)` -> `f8839 Part II (sch3.l6c)`
//!   -> `f5695 Part I (sch3.l5a)`.

use super::{difference, minimum, money, node, sum, unsupported};
use crate::Batch4Params;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CITE: &str = "congress.usc26.2026 §§ 25C, 25D; congress.pl119-21.2025 §§ 70505-70506, p. 181; irs.i1040gi.2025, p. 116";
const MAX_DOORS: usize = 6;

fn check_non_neg(c: &EvalContext, id: &str) -> Money {
    let v = c.get_money(id);
    if v < Money::ZERO {
        c.emit_error(
            "Form 5695 expenditure or carryforward amount cannot be negative",
            vec![id.into()],
            Some(CITE.into()),
        );
        Money::ZERO
    } else {
        v
    }
}

fn rate_credit(amount: Money) -> Money {
    amount
        .non_negative()
        .mul_rate_dollars(Batch4Params::load().f5695.credit_rate)
}

/// Registers TY2025 Form 5695 Part I (§ 25D), Part II (§ 25C), and legacy ATS guard.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (id, label) in [
        // Part I (§ 25D)
        (
            "us.f5695.solar_electric",
            "Form 5695 line 1: Qualified solar electric property costs",
        ),
        (
            "us.f5695.solar_water_heating",
            "Form 5695 line 2: Qualified solar water heating property costs",
        ),
        (
            "us.f5695.small_wind",
            "Form 5695 line 3: Qualified small wind energy property costs",
        ),
        (
            "us.f5695.geothermal_heat_pump",
            "Form 5695 line 4: Qualified geothermal heat pump property costs",
        ),
        (
            "us.f5695.battery_storage",
            "Form 5695 line 5b: Qualified battery storage technology costs (>= 3 kWh)",
        ),
        (
            "us.f5695.fuel_cell",
            "Form 5695 line 7a: Qualified fuel cell property costs",
        ),
        (
            "us.f5695.fuel_cell_half_kw",
            "Form 5695 line 9: Fuel cell capacity in half-kilowatt (0.5 kW) units",
        ),
        (
            "us.f5695.carryforward_2024",
            "Form 5695 line 12: Credit carryforward from 2024 Form 5695 line 16",
        ),
        (
            "us.f5695.joint_occupancy_fuel_cell",
            "Fuel cell installed in jointly occupied dwelling unit (unsupported)",
        ),
        (
            "us.f5695.has_concurrent_other_credits",
            "Concurrent Form 8396 / 8859 / 8936 credits on Form 5695 limit worksheet",
        ),
        // Part II (§ 25C) — Section A ($1,200 aggregate cap)
        (
            "us.f5695.insulation",
            "Form 5695 line 18a: Insulation and air sealing materials or systems",
        ),
        (
            "us.f5695.doors_cost",
            "Form 5695 line 19: Total exterior door costs (use doors.0..5.cost for per-door cap)",
        ),
        (
            "us.f5695.door_count",
            "Form 5695 line 19: Number of qualifying exterior doors installed",
        ),
        (
            "us.f5695.windows",
            "Form 5695 line 20a: Exterior windows and skylights",
        ),
        (
            "us.f5695.central_ac",
            "Form 5695 line 22a: Central air conditioners",
        ),
        (
            "us.f5695.furnace_or_boiler",
            "Form 5695 line 23a: Natural gas, propane, or oil furnaces or hot water boilers",
        ),
        (
            "us.f5695.water_heater_non_hp",
            "Form 5695 line 24a: Natural gas, propane, or oil water heaters",
        ),
        (
            "us.f5695.electric_panel",
            "Form 5695 line 25a: Panelboards, sub-panelboards, branch circuits, or feeders",
        ),
        (
            "us.f5695.home_energy_audit",
            "Form 5695 line 26a: Home energy audits",
        ),
        // Part II (§ 25C) — Section B ($2,000 aggregate cap)
        (
            "us.f5695.heat_pump",
            "Form 5695 line 29a: Electric or natural gas heat pumps",
        ),
        (
            "us.f5695.heat_pump_water_heater",
            "Form 5695 line 29b: Electric or natural gas heat pump water heaters",
        ),
        (
            "us.f5695.biomass_stove_boiler",
            "Form 5695 line 29c: Biomass stoves and biomass boilers",
        ),
        // Legacy raw ATS input guard
        (
            "us.f5695.input.**",
            "Legacy raw Form 5695 input (incomplete without full credit/limit answers; stays Unsupported)",
        ),
    ] {
        g.register_input(id, label);
    }
    for i in 0..MAX_DOORS {
        g.register_input(
            format!("us.f5695.doors.{i}.cost"),
            format!("Form 5695 exterior door {} cost", i + 1),
        );
    }

    // -----------------------------------------------------------------------
    // Part II — Energy Efficient Home Improvement Credit (§ 25C, taken first)
    // -----------------------------------------------------------------------
    money(
        g,
        "us.f5695.l18b",
        "Form 5695 line 18b: Insulation credit",
        "30% of line 18a",
        CITE,
        &["us.f5695.insulation"],
        |c| rate_credit(check_non_neg(c, "us.f5695.insulation")),
    )?;

    let mut door_deps: Vec<String> =
        vec!["us.f5695.doors_cost".into(), "us.f5695.door_count".into()];
    for i in 0..MAX_DOORS {
        door_deps.push(format!("us.f5695.doors.{i}.cost"));
    }
    let door_dep_refs: Vec<&str> = door_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f5695.l19c",
        "Form 5695 line 19c: Exterior doors credit",
        "min(30% per door, $250 per door), capped at $500 aggregate",
        CITE,
        &door_dep_refs,
        |c| {
            let p = &Batch4Params::load().f5695;
            let mut per_door_sum = Money::ZERO;
            let mut has_per_door = false;
            for i in 0..MAX_DOORS {
                let id = format!("us.f5695.doors.{i}.cost");
                if !c.get(&id).is_absent() {
                    has_per_door = true;
                    let cost = check_non_neg(c, &id);
                    per_door_sum += rate_credit(cost).min(p.sec25c_door_per_item_cap);
                }
            }
            let raw = if has_per_door {
                per_door_sum
            } else {
                let total = check_non_neg(c, "us.f5695.doors_cost");
                if total <= Money::ZERO {
                    Money::ZERO
                } else {
                    let count = c.get_integer("us.f5695.door_count").max(1);
                    let cap_by_count = p
                        .sec25c_door_per_item_cap
                        .mul_rate_dollars(Rate::new(count.into(), 1));
                    rate_credit(total).min(cap_by_count)
                }
            };
            raw.min(p.sec25c_doors_aggregate_cap)
        },
    )?;

    for (line, input, title, cap_fn) in [
        (
            "l20b",
            "us.f5695.windows",
            "Form 5695 line 20b: Windows and skylights credit",
            (|p: &crate::F5695Params| p.sec25c_windows_cap) as fn(&crate::F5695Params) -> Money,
        ),
        (
            "l22b",
            "us.f5695.central_ac",
            "Form 5695 line 22b: Central air conditioners credit",
            |p| p.sec25c_energy_property_item_cap,
        ),
        (
            "l23b",
            "us.f5695.furnace_or_boiler",
            "Form 5695 line 23b: Furnaces/boilers credit",
            |p| p.sec25c_energy_property_item_cap,
        ),
        (
            "l24b",
            "us.f5695.water_heater_non_hp",
            "Form 5695 line 24b: Non-heat-pump water heaters credit",
            |p| p.sec25c_energy_property_item_cap,
        ),
        (
            "l25b",
            "us.f5695.electric_panel",
            "Form 5695 line 25b: Electric panel/feeders credit",
            |p| p.sec25c_energy_property_item_cap,
        ),
        (
            "l26b",
            "us.f5695.home_energy_audit",
            "Form 5695 line 26b: Home energy audit credit",
            |p| p.sec25c_home_energy_audit_cap,
        ),
    ] {
        money(
            g,
            &format!("us.f5695.{line}"),
            title,
            "min(30% of cost, statutory item cap)",
            CITE,
            &[input],
            move |c| {
                let cap = cap_fn(&Batch4Params::load().f5695);
                rate_credit(check_non_neg(c, input)).min(cap)
            },
        )?;
    }

    sum(
        g,
        "us.f5695.l27",
        "Form 5695 line 27: Section A total before $1,200 cap",
        CITE,
        &[
            "us.f5695.l18b",
            "us.f5695.l19c",
            "us.f5695.l20b",
            "us.f5695.l22b",
            "us.f5695.l23b",
            "us.f5695.l24b",
            "us.f5695.l25b",
            "us.f5695.l26b",
        ],
    )?;

    money(
        g,
        "us.f5695.l28",
        "Form 5695 line 28: Section A credit (capped at $1,200)",
        "min(line 27, $1,200)",
        CITE,
        &["us.f5695.l27"],
        |c| {
            c.get_money("us.f5695.l27")
                .min(Batch4Params::load().f5695.sec25c_general_annual_cap)
        },
    )?;

    sum(
        g,
        "us.f5695.l29d",
        "Form 5695 line 29d: Heat pumps and biomass total cost",
        CITE,
        &[
            "us.f5695.heat_pump",
            "us.f5695.heat_pump_water_heater",
            "us.f5695.biomass_stove_boiler",
        ],
    )?;

    money(
        g,
        "us.f5695.l29e",
        "Form 5695 line 29e: Heat pump / biomass credit (capped at $2,000)",
        "min(30% of line 29d, $2,000)",
        CITE,
        &[
            "us.f5695.heat_pump",
            "us.f5695.heat_pump_water_heater",
            "us.f5695.biomass_stove_boiler",
        ],
        |c| {
            let total = check_non_neg(c, "us.f5695.heat_pump")
                + check_non_neg(c, "us.f5695.heat_pump_water_heater")
                + check_non_neg(c, "us.f5695.biomass_stove_boiler");
            rate_credit(total).min(Batch4Params::load().f5695.sec25c_heat_pump_biomass_cap)
        },
    )?;

    sum(
        g,
        "us.f5695.l30",
        "Form 5695 line 30: Total Part II § 25C credit before tax limit",
        CITE,
        &["us.f5695.l28", "us.f5695.l29e"],
    )?;

    // Part II Credit Limit Worksheet — taken before f1040.l19, f8839, and f5695 Part I
    money(
        g,
        "us.f5695.l31",
        "Form 5695 line 31: Part II tax liability limit",
        "max(0, 1040.l18 - (sch3.l1 + l2 + l3 + l4 + l6d + l6l))",
        CITE,
        &[
            "us.f1040.l18",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l6d",
            "us.sch3.l6l",
            "us.f5695.l30",
            "us.f5695.has_concurrent_other_credits",
        ],
        |c| {
            if c.get_money("us.f5695.l30") > Money::ZERO
                && c.get_bool("us.f5695.has_concurrent_other_credits")
            {
                unsupported(c, "us.f5695.has_concurrent_other_credits", CITE);
            }
            let prior = c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l4")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            (c.get_money("us.f1040.l18") - prior).non_negative()
        },
    )?;

    minimum(
        g,
        "us.f5695.l32",
        "Form 5695 line 32: Energy efficient home improvement credit (-> Schedule 3 line 5b)",
        CITE,
        "us.f5695.l30",
        "us.f5695.l31",
    )?;

    // -----------------------------------------------------------------------
    // Part I — Residential Clean Energy Credit (§ 25D, carryforward allowed)
    // -----------------------------------------------------------------------
    money(
        g,
        "us.f5695.l6a",
        "Form 5695 line 6a: Total solar, wind, geothermal, and battery costs",
        "Lines 1 + 2 + 3 + 4 + 5b",
        CITE,
        &[
            "us.f5695.solar_electric",
            "us.f5695.solar_water_heating",
            "us.f5695.small_wind",
            "us.f5695.geothermal_heat_pump",
            "us.f5695.battery_storage",
        ],
        |c| {
            check_non_neg(c, "us.f5695.solar_electric")
                + check_non_neg(c, "us.f5695.solar_water_heating")
                + check_non_neg(c, "us.f5695.small_wind")
                + check_non_neg(c, "us.f5695.geothermal_heat_pump")
                + check_non_neg(c, "us.f5695.battery_storage")
        },
    )?;

    money(
        g,
        "us.f5695.l6b",
        "Form 5695 line 6b: Residential clean energy tentative credit (30%)",
        "30% of line 6a",
        CITE,
        &["us.f5695.l6a"],
        |c| rate_credit(c.get_money("us.f5695.l6a")),
    )?;

    money(
        g,
        "us.f5695.l11",
        "Form 5695 line 11: Fuel cell credit (capped at $500 per 0.5 kW)",
        "min(30% of line 7a, $500 * line 9 half-kW units)",
        CITE,
        &[
            "us.f5695.fuel_cell",
            "us.f5695.fuel_cell_half_kw",
            "us.f5695.joint_occupancy_fuel_cell",
        ],
        |c| {
            let cost = check_non_neg(c, "us.f5695.fuel_cell");
            if cost <= Money::ZERO {
                return Money::ZERO;
            }
            if c.get_bool("us.f5695.joint_occupancy_fuel_cell") {
                unsupported(c, "us.f5695.joint_occupancy_fuel_cell", CITE);
                return Money::ZERO;
            }
            let half_kw_val = c.get("us.f5695.fuel_cell_half_kw");
            let half_kw = if let Some(n) = half_kw_val.as_integer() {
                Rate::new(i128::from(n.max(0)), 1)
            } else if let Some(m) = half_kw_val.as_money() {
                Rate::new(i128::from(m.non_negative().cents()), 100)
            } else {
                Rate::ZERO
            };
            if half_kw == Rate::ZERO {
                c.emit_error(
                    "Enter fuel cell capacity in half-kilowatt (0.5 kW) units to cap Form 5695 line 11",
                    vec!["us.f5695.fuel_cell_half_kw".into()],
                    Some(CITE.into()),
                );
                return Money::ZERO;
            }
            let cap = Batch4Params::load()
                .f5695
                .fuel_cell_per_half_kw
                .mul_rate_dollars(half_kw);
            rate_credit(cost).min(cap)
        },
    )?;

    money(
        g,
        "us.f5695.l12",
        "Form 5695 line 12: Credit carryforward from 2024",
        "Unused residential clean energy credit from 2024 Form 5695 line 16",
        CITE,
        &["us.f5695.carryforward_2024"],
        |c| check_non_neg(c, "us.f5695.carryforward_2024"),
    )?;

    sum(
        g,
        "us.f5695.l13",
        "Form 5695 line 13: Total § 25D credit before tax limit",
        CITE,
        &["us.f5695.l6b", "us.f5695.l11", "us.f5695.l12"],
    )?;

    // Part I Credit Limit Worksheet — taken after Part II, f1040.l19, and Form 8839 (sch3.l6c)
    money(
        g,
        "us.f5695.l14",
        "Form 5695 line 14: Part I tax liability limit",
        "max(0, 1040.l18 - (1040.l19 + sch3.{l1,l2,l3,l4,l5b,l6c,l6d,l6l}))",
        CITE,
        &[
            "us.f5695.l13",
            "us.f5695.has_concurrent_other_credits",
            "us.f1040.l18",
            "us.f1040.l19",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l5b",
            "us.sch3.l6c",
            "us.sch3.l6d",
            "us.sch3.l6l",
        ],
        |c| {
            if c.get_money("us.f5695.l13") > Money::ZERO
                && c.get_bool("us.f5695.has_concurrent_other_credits")
            {
                unsupported(c, "us.f5695.has_concurrent_other_credits", CITE);
            }
            let prior = c.get_money("us.f1040.l19")
                + c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l4")
                + c.get_money("us.sch3.l5b")
                + c.get_money("us.sch3.l6c")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            (c.get_money("us.f1040.l18") - prior).non_negative()
        },
    )?;

    minimum(
        g,
        "us.f5695.l15",
        "Form 5695 line 15: Residential clean energy credit (-> Schedule 3 line 5a)",
        CITE,
        "us.f5695.l13",
        "us.f5695.l14",
    )?;

    difference(
        g,
        "us.f5695.l16",
        "Form 5695 line 16: Credit carryforward to 2026",
        CITE,
        "us.f5695.l13",
        "us.f5695.l15",
    )?;

    // Legacy raw ATS input guard (`ats-2025-s01.toml` stays fail-closed)
    node(
        g,
        "us.f5695.legacy_input_guard",
        "Legacy Form 5695 input guard",
        "Raw us.f5695.input.* facts remain Unsupported until entered as structured Form 5695 fields",
        CITE,
        &["us.f5695.input.**"],
        |c| {
            if !c.query("us.f5695.input.**").is_empty() {
                c.emit_unsupported(
                    "Raw Form 5695 input amounts (us.f5695.input.*) are incomplete without structured Part I/II and limit worksheet answers",
                    vec!["us.f5695".into()],
                    Some(CITE.into()),
                );
            }
            Value::Bool(true)
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, QuestionKind, &str, &str)] = &[
        (
            "us.f5695.solar_electric",
            QuestionKind::Money,
            "Solar electric property costs (Form 5695 line 1)",
            "Enter 2025 costs for qualified solar panels and installation on a U.S. residence (30% credit).\nExample: Enter 20000.00 if your solar system cost $20,000.",
        ),
        (
            "us.f5695.battery_storage",
            QuestionKind::Money,
            "Battery storage technology costs (Form 5695 line 5b)",
            "Enter 2025 costs for qualified battery storage (3 kWh or larger) on a U.S. residence.\nExample: Enter 10000.00 for a qualifying home battery.",
        ),
        (
            "us.f5695.carryforward_2024",
            QuestionKind::Money,
            "Residential clean energy credit carryforward from 2024 (line 12)",
            "Enter any unused Residential Clean Energy Credit from your 2024 Form 5695 line 16.\nExample: Enter 0.00 if you have no prior-year carryforward.",
        ),
        (
            "us.f5695.insulation",
            QuestionKind::Money,
            "Insulation and air sealing costs (Form 5695 line 18a)",
            "Enter 2025 costs for qualifying insulation or air sealing in your U.S. main home (30%, counts toward $1,200 limit).\nExample: Enter 2000.00 for $2,000 of attic insulation.",
        ),
        (
            "us.f5695.windows",
            QuestionKind::Money,
            "Exterior windows and skylights costs (Form 5695 line 20a)",
            "Enter 2025 costs for Energy Star Most Efficient windows/skylights (30% up to $600 cap).\nExample: Enter 2000.00 for qualifying windows.",
        ),
        (
            "us.f5695.heat_pump",
            QuestionKind::Money,
            "Qualifying heat pump costs (Form 5695 line 29a)",
            "Enter 2025 costs for qualifying electric or natural gas heat pumps (30% up to separate $2,000 cap).\nExample: Enter 8000.00 for a qualifying heat pump.",
        ),
    ];
    for (id, kind, label, help) in defs {
        let mut q = QuestionDef::new(*id, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("deductions")
            .with_topic("other_credits");
        q.advanced = true;
        interview.register_question(q);
    }
}
