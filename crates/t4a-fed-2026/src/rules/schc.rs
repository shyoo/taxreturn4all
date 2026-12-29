//! Schedule C — Profit or Loss From Business (`irs.i1040sc.2025`, `irs.n-26-10.2026`, `irs.irb-26-29.2026`).

use std::collections::BTreeSet;

use super::f8829::MAX_HOMES;
use super::{doc_owner_matches, int_node, money, node, unsupported};
use crate::{Phase2Params, Phase4Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::schedules_ace::{
    SimplifiedHomeParamsKernel, compute_schc_gross_income, compute_schc_net_profit,
    compute_schc_simplified_home_office, compute_schc_tentative_profit,
    compute_schc_total_expenses, compute_split_mileage_dollars,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

fn from_exact(e: ExactRate) -> Rate {
    Rate::new(e.num, e.den)
}

const CITE: &str = "irs.i1040sc.2025, pp. 1-14; irs.n-26-10.2026 § 3, p. 3; irs.irb-26-29.2026, Ann. 2026-11, p. 49; congress.usc26.2026 §§ 199A, 469(h)";
const CITE_HOME_SIMPLIFIED: &str = "irs.rp-13-13.2013 §§ 4.01-4.08, pp. 4-9; irs.f1040sc.2026, Lines 29-31; irs.dft.i1040sc.2026, pp. 11-13";
const CITE_MILEAGE: &str =
    "irs.n-26-10.2026 §§ 2-3, pp. 2-3; irs.irb-26-29.2026, Ann. 2026-11, p. 49";
const MAX_BUSINESSES: usize = 10;

const EXPENSE_FIELDS: &[&str] = &[
    "advertising",
    "commissions_and_fees",
    "contract_labor",
    "depletion",
    "employee_benefit_programs",
    "insurance",
    "interest_mortgage",
    "interest_other",
    "legal_and_professional",
    "office_expense",
    "pension_and_profit_sharing",
    "rent_lease_vehicles",
    "rent_lease_other",
    "repairs_and_maintenance",
    "supplies",
    "taxes_and_licenses",
    "travel",
    "meals",
    "utilities",
    "wages",
    "home_office",
];

fn vehicle_indices(c: &EvalContext, p: &str) -> BTreeSet<String> {
    let mut indices = BTreeSet::new();
    let prefix = format!("{p}.vehicle.");
    for suffix in [
        "miles_h1",
        "miles_h2",
        "parking_tolls",
        "used_actual_first_year",
        "business_miles",
        "miles_business",
    ] {
        for (id, _) in c.query(&format!("{prefix}*.{suffix}")) {
            if let Some(rest) = id.strip_prefix(&prefix)
                && let Some((idx_str, _)) = rest.split_once('.')
            {
                indices.insert(idx_str.to_string());
            }
        }
    }
    indices
}

fn check_undated_mileage_and_compute_l9(c: &EvalContext, idx: usize) -> Money {
    let p = format!("us.schc.{idx}");
    for (pat, id_hint) in [
        (format!("{p}.business_miles"), format!("{p}.business_miles")),
        (
            format!("{p}.exp.car_and_truck_standard_miles"),
            format!("{p}.exp.car_and_truck_standard_miles"),
        ),
        (
            format!("{p}.car_and_truck_standard_miles"),
            format!("{p}.car_and_truck_standard_miles"),
        ),
    ] {
        let m = c.get_money(&pat);
        let n = c.get_integer(&pat);
        if m > Money::ZERO || n > 0 {
            c.emit_unsupported(
                "TY2026 standard mileage requires splitting miles into H1 (2026-01-01..=2026-06-30: $0.725/mi) and H2 (2026-07-01..=2026-12-31: $0.76/mi)",
                vec![id_hint],
                Some(CITE_MILEAGE.into()),
            );
        }
    }

    let v_indices = vehicle_indices(c, &p);
    let mut miles_h1_total: i64 = 0;
    let mut miles_h2_total: i64 = 0;
    let mut tolls_total = Money::ZERO;

    for v in &v_indices {
        let vp = format!("{p}.vehicle.{v}");
        if c.get_bool(&format!("{vp}.used_actual_first_year")) {
            c.emit_unsupported(
                "Cannot claim standard mileage after using actual vehicle expenses in the first year of business use",
                vec![format!("{vp}.used_actual_first_year")],
                Some(CITE_MILEAGE.into()),
            );
        }
        for field in ["business_miles", "miles_business"] {
            let id = format!("{vp}.{field}");
            if c.get_integer(&id) > 0 || c.get_money(&id) > Money::ZERO {
                c.emit_unsupported(
                    "TY2026 standard mileage requires splitting miles into H1 (2026-01-01..=2026-06-30: $0.725/mi) and H2 (2026-07-01..=2026-12-31: $0.76/mi)",
                    vec![id],
                    Some(CITE_MILEAGE.into()),
                );
            }
        }
        let h1 = c.get_integer(&format!("{vp}.miles_h1")).max(0);
        let h2 = c.get_integer(&format!("{vp}.miles_h2")).max(0);
        miles_h1_total = miles_h1_total.saturating_add(h1);
        miles_h2_total = miles_h2_total.saturating_add(h2);
        tolls_total += c.get_money(&format!("{vp}.parking_tolls")).non_negative();
    }

    let direct_actual = c
        .get_money(&format!("{p}.exp.car_and_truck"))
        .non_negative()
        + c.get_money(&format!("{p}.exp.l9")).non_negative();
    if direct_actual > Money::ZERO {
        return direct_actual.round_dollars();
    }

    let mp = &Phase2Params::load().mileage;
    let mileage_ded = Money::from_cents(compute_split_mileage_dollars(
        miles_h1_total,
        to_exact(mp.business_h1),
        miles_h2_total,
        to_exact(mp.business_h2),
    ));
    (mileage_ded + tolls_total).round_dollars()
}

fn net_profit_for_instance(c: &EvalContext, idx: usize) -> Money {
    let p = format!("us.schc.{idx}");
    if let Some(explicit) = c.get(&format!("{p}.l31_override")).as_money() {
        return explicit;
    }
    Money::from_cents(compute_schc_net_profit(
        c.get_money(&format!("{p}.l29")).cents(),
        c.get_money(&format!("{p}.l30")).cents(),
    ))
}

#[derive(Debug, Clone)]
struct SimplifiedHomeEval {
    total_sqft: i64,
    l1: Money,
    l2_rate: Rate,
    l2_floor: i64,
    l3a: Money,
    l3b: Rate,
    l3c: Money,
    l4: Money,
    l5: Money,
    l6a: Money,
    l6b: Money,
}

impl Default for SimplifiedHomeEval {
    fn default() -> Self {
        Self {
            total_sqft: 0,
            l1: Money::ZERO,
            l2_rate: Rate::ZERO,
            l2_floor: 0,
            l3a: Money::ZERO,
            l3b: Rate::ZERO,
            l3c: Money::ZERO,
            l4: Money::ZERO,
            l5: Money::ZERO,
            l6a: Money::ZERO,
            l6b: Money::ZERO,
        }
    }
}

fn read_sqft_int(c: &EvalContext, id: &str) -> i64 {
    c.get(id)
        .as_integer()
        .unwrap_or_else(|| c.get_money(id).cents() / 100)
        .max(0)
}

fn eval_simplified_home(c: &EvalContext, idx: usize, emit_diags: bool) -> SimplifiedHomeEval {
    let p = format!("us.schc.{idx}");
    let method = c
        .get_str(&format!("{p}.home.method"))
        .unwrap_or("none")
        .trim()
        .to_ascii_lowercase();
    if method != "simplified" {
        return SimplifiedHomeEval::default();
    }

    let sp = &Phase4Params::load().home_office_simplified;

    // Rev. Proc. 2013-13 § 4.08(6)-(7): detect multi-home simplified (>1 distinct home_id)
    // and enforce 300 sq ft combined cap across businesses sharing the same home.
    let mut distinct_homes = BTreeSet::new();
    let mut prior_sqft_allocated = 0_i64;
    let this_home_id = c
        .get_str(&format!("{p}.home.home_id"))
        .map(str::to_string)
        .unwrap_or_else(|| {
            c.get(&format!("{p}.home.home_id"))
                .as_integer()
                .map_or_else(|| "default".to_string(), |n| n.to_string())
        });

    for j in 0..MAX_BUSINESSES {
        let jp = format!("us.schc.{j}");
        let j_method = c
            .get_str(&format!("{jp}.home.method"))
            .unwrap_or("none")
            .trim()
            .to_ascii_lowercase();
        if j_method != "simplified" {
            continue;
        }
        let j_home_id = c
            .get_str(&format!("{jp}.home.home_id"))
            .map(str::to_string)
            .unwrap_or_else(|| {
                c.get(&format!("{jp}.home.home_id"))
                    .as_integer()
                    .map_or_else(|| "default".to_string(), |n| n.to_string())
            });
        distinct_homes.insert(j_home_id.clone());
        if j < idx && j_home_id == this_home_id {
            let j_area = read_sqft_int(c, &format!("{jp}.home.area_sqft")).min(sp.max_sqft);
            prior_sqft_allocated = prior_sqft_allocated.saturating_add(j_area);
        }
    }
    if emit_diags && distinct_homes.len() > 1 {
        c.emit_unsupported(
            "Rev. Proc. 2013-13 § 4.08(7) permits the simplified method for at most one home per year; additional homes require Form 8829",
            vec![format!("{p}.home.method")],
            Some(CITE_HOME_SIMPLIFIED.into()),
        );
    }

    if emit_diags {
        if c.get(&format!("{p}.home.all_income_from_home")).as_bool() == Some(false) {
            unsupported(
                c,
                &format!("{p}.home.all_income_from_home"),
                CITE_HOME_SIMPLIFIED,
            );
        }
        if c.get_money(&format!("{p}.home.home_use_gains")) != Money::ZERO {
            unsupported(c, &format!("{p}.home.home_use_gains"), CITE_HOME_SIMPLIFIED);
        }
        if c.get_money(&format!("{p}.home.non_home_losses")) != Money::ZERO {
            unsupported(
                c,
                &format!("{p}.home.non_home_losses"),
                CITE_HOME_SIMPLIFIED,
            );
        }
    }

    let total_sqft = read_sqft_int(c, &format!("{p}.home.total_sqft"));
    let l29 = c.get_money(&format!("{p}.l29"));

    let mut monthly_sqft_present = Vec::new();
    for m in 1..=12 {
        let mid = format!("{p}.home.monthly_sqft.{m}");
        if !c.get(&mid).is_absent() {
            monthly_sqft_present.push(read_sqft_int(c, &mid));
        }
    }
    let area_sqft = read_sqft_int(c, &format!("{p}.home.area_sqft"));

    let l3a = sp.rate_per_sqft;
    let daycare = c.get_bool(&format!("{p}.home.daycare_nonexclusive"));
    let l3b = if daycare {
        if let Some(d_rate) = c.get_rate(&format!("{p}.home.daycare_decimal")) {
            d_rate
        } else {
            if emit_diags {
                c.emit_unsupported(
                    "Simplified-method non-exclusive daycare requires the Daycare Facility Worksheet hours decimal",
                    vec![format!("{p}.home.daycare_nonexclusive")],
                    Some(CITE_HOME_SIMPLIFIED.into()),
                );
            }
            Rate::ZERO
        }
    } else {
        Rate::new(1, 1)
    };
    let out = compute_schc_simplified_home_office(
        l29.cents(),
        area_sqft,
        &monthly_sqft_present,
        prior_sqft_allocated,
        to_exact(l3b),
        SimplifiedHomeParamsKernel {
            rate_per_sqft_cents: l3a.cents(),
            max_sqft: sp.max_sqft,
            months_per_year: sp.months_per_year,
        },
    );
    let l6a = c
        .get_money(&format!("{p}.home.prior_operating_carryover"))
        .non_negative();
    let l6b = c
        .get_money(&format!("{p}.home.prior_depreciation_carryover"))
        .non_negative();

    SimplifiedHomeEval {
        total_sqft,
        l1: Money::from_cents(out.l1_cents),
        l2_rate: from_exact(out.l2_rate),
        l2_floor: out.l2_floor,
        l3a,
        l3b,
        l3c: Money::from_cents(out.l3c_cents),
        l4: Money::from_cents(out.l4_cents),
        l5: Money::from_cents(out.l5_cents),
        l6a,
        l6b,
    }
}

/// Registers Schedule C aggregates by owner and overall.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let patterns = [
        ("us.schc.*.owner", "Schedule C owner"),
        (
            "us.schc.*.l31_override",
            "Schedule C net profit direct override",
        ),
        ("us.schc.*.gross_receipts", "Schedule C gross receipts"),
        (
            "us.schc.*.returns_and_allowances",
            "Schedule C returns and allowances",
        ),
        (
            "us.schc.*.cost_of_goods_sold",
            "Schedule C cost of goods sold",
        ),
        ("us.schc.*.other_income", "Schedule C other income"),
        (
            "us.schc.*.total_expenses",
            "Schedule C direct total expenses",
        ),
        (
            "us.schc.*.is_sstb",
            "Schedule C specified service trade or business",
        ),
        ("us.schc.*.is_qbi_eligible", "Schedule C QBI eligibility"),
        (
            "us.schc.*.active",
            "Schedule C active trade or business (§ 469(h))",
        ),
        (
            "us.schc.*.materially_participated",
            "Schedule C taxpayer materially participated (§ 469(h))",
        ),
        (
            "us.schc.*.excluded_section_224_qualified_tips",
            "Schedule C § 224 qualified tips excluded from QBI (§ 199A(c)(4)(D))",
        ),
        ("us.schc.*.exp.*", "Schedule C expense line"),
        (
            "us.schc.*.exp.car_and_truck_standard_miles",
            "Schedule C standard business miles (undated)",
        ),
        (
            "us.schc.*.car_and_truck_standard_miles",
            "Schedule C standard business miles (undated)",
        ),
        (
            "us.schc.*.business_miles",
            "Schedule C business miles (undated)",
        ),
        (
            "us.schc.*.vehicle.*.miles_h1",
            "Schedule C vehicle H1 business miles (Jan 1 - Jun 30, 2026)",
        ),
        (
            "us.schc.*.vehicle.*.miles_h2",
            "Schedule C vehicle H2 business miles (Jul 1 - Dec 31, 2026)",
        ),
        (
            "us.schc.*.vehicle.*.parking_tolls",
            "Schedule C vehicle business parking fees and tolls",
        ),
        (
            "us.schc.*.vehicle.*.used_actual_first_year",
            "Schedule C vehicle used actual expenses in first year",
        ),
        (
            "us.schc.*.vehicle.*.business_miles",
            "Schedule C vehicle business miles (undated)",
        ),
        (
            "us.schc.*.vehicle.*.miles_business",
            "Schedule C vehicle business miles (undated)",
        ),
        (
            "us.schc.*.depreciation_no_4562",
            "Schedule C depreciation not requiring Form 4562",
        ),
        (
            "us.schc.*.depreciation_without_4562",
            "Schedule C depreciation without Form 4562",
        ),
        (
            "us.schc.*.other_expenses",
            "Schedule C Part V other expenses",
        ),
        (
            "us.schc.*.other_expenses.*.amount",
            "Schedule C Part V itemized other expense",
        ),
        (
            "us.schc.*.statutory_employee",
            "Schedule C statutory employee flag",
        ),
        (
            "us.schc.*.home.method",
            "Business use of home method (none | simplified | form8829)",
        ),
        (
            "us.schc.*.home.home_id",
            "Home identifier for simplified multi-home / multi-business checks",
        ),
        (
            "us.schc.*.home.total_sqft",
            "Line 30a total square footage of home",
        ),
        (
            "us.schc.*.home.area_sqft",
            "Square footage of home used for business",
        ),
        (
            "us.schc.*.home.monthly_sqft.*",
            "Monthly square footage of home used for business (months 1-12, >= 15 days)",
        ),
        (
            "us.schc.*.home.all_income_from_home",
            "Whether all business gross income was derived from home use",
        ),
        (
            "us.schc.*.home.daycare_nonexclusive",
            "Simplified method non-exclusive daycare use",
        ),
        (
            "us.schc.*.home.daycare_decimal",
            "Simplified method Daycare Facility Worksheet hours decimal",
        ),
        (
            "us.schc.*.home.home_use_gains",
            "Form 8949/4797 gains allocable to home business use",
        ),
        (
            "us.schc.*.home.non_home_losses",
            "Form 8949/4797 losses not allocable to home business use",
        ),
        (
            "us.schc.*.home.prior_operating_carryover",
            "Suspended prior Form 8829 line 43 operating expense carryover",
        ),
        (
            "us.schc.*.home.prior_depreciation_carryover",
            "Suspended prior Form 8829 line 44 depreciation carryover",
        ),
    ];
    for (id, label) in patterns {
        g.register_input(id, label);
    }

    for idx in 0..MAX_BUSINESSES {
        let p = format!("us.schc.{idx}");

        money(
            g,
            &format!("{p}.l7"),
            &format!("Schedule C business {idx} gross income"),
            "Gross receipts minus returns and COGS plus other income",
            CITE,
            &[
                &format!("{p}.gross_receipts"),
                &format!("{p}.returns_and_allowances"),
                &format!("{p}.cost_of_goods_sold"),
                &format!("{p}.other_income"),
            ],
            move |c| {
                let pr = format!("us.schc.{idx}");
                Money::from_cents(compute_schc_gross_income(
                    c.get_money(&format!("{pr}.gross_receipts")).cents(),
                    c.get_money(&format!("{pr}.returns_and_allowances")).cents(),
                    c.get_money(&format!("{pr}.cost_of_goods_sold")).cents(),
                    c.get_money(&format!("{pr}.other_income")).cents(),
                ))
            },
        )?;

        money(
            g,
            &format!("{p}.l9"),
            &format!("Schedule C business {idx} car and truck expenses"),
            "Direct car/truck expense, or TY2026 split-year standard mileage ($0.725 H1 / $0.76 H2) + parking/tolls",
            CITE_MILEAGE,
            &[
                &format!("{p}.exp.car_and_truck"),
                &format!("{p}.exp.l9"),
                &format!("{p}.exp.car_and_truck_standard_miles"),
                &format!("{p}.car_and_truck_standard_miles"),
                &format!("{p}.business_miles"),
                &format!("{p}.vehicle.*.miles_h1"),
                &format!("{p}.vehicle.*.miles_h2"),
                &format!("{p}.vehicle.*.parking_tolls"),
                &format!("{p}.vehicle.*.used_actual_first_year"),
                &format!("{p}.vehicle.*.business_miles"),
                &format!("{p}.vehicle.*.miles_business"),
            ],
            move |c| check_undated_mileage_and_compute_l9(c, idx),
        )?;

        let f4562_l22 = format!("us.f4562.schc.{idx}.l22");
        let f4562_l44 = format!("us.f4562.schc.{idx}.l44");

        money(
            g,
            &format!("{p}.l13"),
            &format!("Schedule C business {idx} depreciation and § 179"),
            "Form 4562 line 22 plus non-4562 depreciation",
            CITE,
            &[
                &format!("{p}.exp.depreciation"),
                &format!("{p}.exp.l13"),
                &format!("{p}.depreciation_no_4562"),
                &format!("{p}.depreciation_without_4562"),
                &f4562_l22,
            ],
            move |c| {
                let pr = format!("us.schc.{idx}");
                c.get_money(&format!("{pr}.exp.depreciation"))
                    + c.get_money(&format!("{pr}.exp.l13"))
                    + c.get_money(&format!("{pr}.depreciation_no_4562"))
                    + c.get_money(&format!("{pr}.depreciation_without_4562"))
                    + c.get_money(&format!("us.f4562.schc.{idx}.l22"))
            },
        )?;

        money(
            g,
            &format!("{p}.l48"),
            &format!("Schedule C business {idx} Part V other expenses"),
            "Other business expenses plus Form 4562 line 44 amortization",
            CITE,
            &[
                &format!("{p}.exp.other_expenses"),
                &format!("{p}.other_expenses"),
                &format!("{p}.other_expenses.*.amount"),
                &f4562_l44,
            ],
            move |c| {
                let pr = format!("us.schc.{idx}");
                c.get_money(&format!("{pr}.exp.other_expenses"))
                    + c.get_money(&format!("{pr}.other_expenses"))
                    + c.sum_money(&format!("{pr}.other_expenses.*.amount"))
                    + c.get_money(&format!("us.f4562.schc.{idx}.l44"))
            },
        )?;

        money(
            g,
            &format!("{p}.l28"),
            &format!("Schedule C business {idx} total expenses before home use"),
            "Sum of Part II expenses (l9, l13, l48, and exp.* excl. home_office with 50% meals)",
            CITE,
            &[
                &format!("{p}.total_expenses"),
                &format!("{p}.exp.*"),
                &format!("{p}.l9"),
                &format!("{p}.l13"),
                &format!("{p}.l48"),
            ],
            move |c| {
                let pr = format!("us.schc.{idx}");
                let mut part_ii = Vec::with_capacity(EXPENSE_FIELDS.len());
                let mut meals_cents = 0i64;
                for field in EXPENSE_FIELDS {
                    if *field == "home_office" {
                        continue;
                    }
                    let amt = c.get_money(&format!("{pr}.exp.{field}")).cents();
                    if *field == "meals" {
                        meals_cents = amt;
                    } else {
                        part_ii.push(amt);
                    }
                }
                Money::from_cents(compute_schc_total_expenses(
                    c.get_money(&format!("{pr}.total_expenses")).cents(),
                    c.get_money(&format!("{pr}.l9")).cents(),
                    c.get_money(&format!("{pr}.l13")).cents(),
                    c.get_money(&format!("{pr}.l48")).cents(),
                    &part_ii,
                    meals_cents,
                ))
            },
        )?;

        money(
            g,
            &format!("{p}.l29"),
            &format!("Schedule C business {idx} tentative profit or (loss)"),
            "Gross income (l7) less expenses before business use of home (l28)",
            CITE_HOME_SIMPLIFIED,
            &[&format!("{p}.l7"), &format!("{p}.l28")],
            move |c| {
                let pr = format!("us.schc.{idx}");
                Money::from_cents(compute_schc_tentative_profit(
                    c.get_money(&format!("{pr}.l7")).cents(),
                    c.get_money(&format!("{pr}.l28")).cents(),
                ))
            },
        )?;

        // Simplified Method Worksheet & Line 30a/30b
        let mut sm_deps: Vec<String> = vec![
            format!("{p}.l29"),
            format!("{p}.home.method"),
            format!("{p}.home.home_id"),
            format!("{p}.home.total_sqft"),
            format!("{p}.home.area_sqft"),
            format!("{p}.home.monthly_sqft.*"),
            format!("{p}.home.all_income_from_home"),
            format!("{p}.home.daycare_nonexclusive"),
            format!("{p}.home.daycare_decimal"),
            format!("{p}.home.home_use_gains"),
            format!("{p}.home.non_home_losses"),
            format!("{p}.home.prior_operating_carryover"),
            format!("{p}.home.prior_depreciation_carryover"),
        ];
        for j in 0..MAX_BUSINESSES {
            if j != idx {
                sm_deps.push(format!("us.schc.{j}.home.method"));
                sm_deps.push(format!("us.schc.{j}.home.home_id"));
                sm_deps.push(format!("us.schc.{j}.home.area_sqft"));
            }
        }
        let sm_refs: Vec<&str> = sm_deps.iter().map(String::as_str).collect();

        int_node(
            g,
            &format!("{p}.l30.a"),
            &format!("Schedule C business {idx} line 30a: Total home sq ft"),
            "Simplified method total square footage of home",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).total_sqft,
        )?;
        int_node(
            g,
            &format!("{p}.l30.b"),
            &format!("Schedule C business {idx} line 30b: Business sq ft"),
            "Simplified method allowable square footage (floor of ws.sm.l2)",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l2_floor,
        )?;
        money(
            g,
            &format!("{p}.ws.sm.l1"),
            &format!("Schedule C ({idx}) SMW 1: Gross income limitation"),
            "Tentative profit (l29)",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l1,
        )?;
        node(
            g,
            &format!("{p}.ws.sm.l2"),
            &format!("Schedule C ({idx}) SMW 2: Allowable square footage"),
            "Exact average allowable square footage (up to 300 sq ft)",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| Value::Rate(eval_simplified_home(c, idx, false).l2_rate),
        )?;
        money(
            g,
            &format!("{p}.ws.sm.l3a"),
            &format!("Schedule C ({idx}) SMW 3a: Prescribed rate"),
            "$5.00 per square foot (Rev. Proc. 2013-13)",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l3a,
        )?;
        node(
            g,
            &format!("{p}.ws.sm.l3b"),
            &format!("Schedule C ({idx}) SMW 3b: Daycare decimal"),
            "1.0 unless non-exclusive daycare",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| Value::Rate(eval_simplified_home(c, idx, false).l3b),
        )?;
        super::money_exact(
            g,
            &format!("{p}.ws.sm.l3c"),
            &format!("Schedule C ({idx}) SMW 3c: Adjusted rate"),
            "SMW 3a * SMW 3b to 2 decimal places",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l3c,
        )?;
        super::money_exact(
            g,
            &format!("{p}.ws.sm.l4"),
            &format!("Schedule C ({idx}) SMW 4: Tentative simplified amount"),
            "SMW 2 * SMW 3c",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l4,
        )?;
        money(
            g,
            &format!("{p}.ws.sm.l5"),
            &format!("Schedule C ({idx}) SMW 5: Allowable simplified deduction"),
            "max(0, min(SMW 1, round(SMW 4)))",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, true).l5,
        )?;
        money(
            g,
            &format!("{p}.ws.sm.l6a"),
            &format!("Schedule C ({idx}) SMW 6a: Suspended prior operating carryover"),
            "Informational carryover suspended during simplified method years",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l6a,
        )?;
        money(
            g,
            &format!("{p}.ws.sm.l6b"),
            &format!("Schedule C ({idx}) SMW 6b: Suspended prior depreciation carryover"),
            "Informational carryover suspended during simplified method years",
            CITE_HOME_SIMPLIFIED,
            &sm_refs,
            move |c| eval_simplified_home(c, idx, false).l6b,
        )?;

        let mut l30_deps: Vec<String> = vec![
            format!("{p}.home.method"),
            format!("{p}.ws.sm.l5"),
            format!("{p}.exp.home_office"),
        ];
        for h in 0..MAX_HOMES {
            l30_deps.push(format!("us.f8829.{h}.active"));
            l30_deps.push(format!("us.f8829.{h}.schc_idx"));
            l30_deps.push(format!("us.f8829.{h}.l36"));
        }
        let l30_refs: Vec<&str> = l30_deps.iter().map(String::as_str).collect();
        money(
            g,
            &format!("{p}.l30"),
            &format!("Schedule C business {idx} business use of home deduction"),
            "Simplified Method Worksheet line 5, Form 8829 line 36, or direct exp.home_office",
            CITE_HOME_SIMPLIFIED,
            &l30_refs,
            move |c| {
                let pr = format!("us.schc.{idx}");
                match c
                    .get_str(&format!("{pr}.home.method"))
                    .map(str::to_ascii_lowercase)
                    .as_deref()
                {
                    Some("simplified") => c.get_money(&format!("{pr}.ws.sm.l5")),
                    Some("form8829") => (0..MAX_HOMES)
                        .filter(|&h| {
                            c.get_bool(&format!("us.f8829.{h}.active"))
                                && c.get_integer(&format!("us.f8829.{h}.schc_idx")).max(0) as usize
                                    == idx
                        })
                        .map(|h| c.get_money(&format!("us.f8829.{h}.l36")))
                        .sum(),
                    Some("none") => c.get_money(&format!("{pr}.exp.home_office")),
                    _ => {
                        let f8829_sum: Money = (0..MAX_HOMES)
                            .filter(|&h| {
                                c.get_bool(&format!("us.f8829.{h}.active"))
                                    && c.get_integer(&format!("us.f8829.{h}.schc_idx")).max(0)
                                        as usize
                                        == idx
                            })
                            .map(|h| c.get_money(&format!("us.f8829.{h}.l36")))
                            .sum();
                        if f8829_sum > Money::ZERO {
                            f8829_sum
                        } else {
                            c.get_money(&format!("{pr}.exp.home_office"))
                        }
                    }
                }
            },
        )?;

        money(
            g,
            &format!("{p}.l31"),
            &format!("Schedule C business {idx} net profit or (loss)"),
            "Tentative profit (l29) less business use of home (l30)",
            CITE,
            &[
                &format!("{p}.l31_override"),
                &format!("{p}.l29"),
                &format!("{p}.l30"),
            ],
            move |c| net_profit_for_instance(c, idx),
        )?;
    }

    let agg_deps: Vec<String> = (0..MAX_BUSINESSES)
        .map(|i| format!("us.schc.{i}.l31"))
        .chain([
            "us.schc.*.owner".into(),
            "us.schc.*.statutory_employee".into(),
        ])
        .collect();
    let agg_refs: Vec<&str> = agg_deps.iter().map(String::as_str).collect();

    for person in ["taxpayer", "spouse"] {
        let p = person.to_string();
        money(
            g,
            &format!("us.schc.{person}.net_profit"),
            &format!("{person} Schedule C net profit"),
            "Sum of Schedule C net profit/loss for owner (excluding statutory employees)",
            CITE,
            &agg_refs,
            move |c| {
                (0..MAX_BUSINESSES)
                    .filter(|&idx| {
                        let root = format!("us.schc.{idx}");
                        doc_owner_matches(c, &root, &p)
                            && !c.get_bool(&format!("{root}.statutory_employee"))
                    })
                    .map(|idx| c.get_money(&format!("us.schc.{idx}.l31")))
                    .sum()
            },
        )?;
    }

    money(
        g,
        "us.schc.total_net_profit",
        "Total Schedule C net profit or (loss)",
        "Taxpayer + spouse Schedule C net profit transferred to Schedule 1 line 3",
        CITE,
        &agg_refs,
        |c| {
            (0..MAX_BUSINESSES)
                .map(|idx| c.get_money(&format!("us.schc.{idx}.l31")))
                .sum()
        },
    )?;

    Ok(())
}

/// Evaluates net profit of Schedule C instance `idx`.
pub fn instance_net_profit(c: &EvalContext, idx: usize) -> Money {
    net_profit_for_instance(c, idx)
}
