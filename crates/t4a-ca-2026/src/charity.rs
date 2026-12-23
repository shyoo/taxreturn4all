//! California Schedule CA (540) Part II charitable contributions and 5-year FIFO carryover ledger (TY2026).
//!
//! Under SB 711 / SB 1435 (`Jan 1, 2025` IRC conformity), California retains the 50% / 30% / 20%
//! federal-AGI percentage limits (`ca.f540.l13`) and does NOT conform to OBBBA (`P.L. 119-21`)
//! `0.5%` AGI floor (`§ 170(b)(1)(I)`) or `2/37` overall itemized deduction cap (`§ 68`).
//! Carryover window for TY2026: `2021..=2025` entering `2026` (`2021` expires permanently after
//! TY2026; unabsorbed `2022..=2025` plus TY2026 excess roll into TY2027).

use crate::rules::{difference, money, node, sum, transfer};
use crate::{Params, Phase2Params};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::Money;

const C_CHARITY: &str = "ftb.taxnews-2026-10.2026 (SB 711 / SB 1435); ftb.p540.2025 pp.57, 66-67; ftb.p1001.2025 p.24; irs.p526.2025";
const SCHCA: &str =
    "ftb.taxnews-2026-10.2026; ftb.p540.2025 pp.58-68; ftb.blank.schca.2025; irs.dft.f1040sa.2026";

pub const CATS: [&str; 5] = [
    "cash_first",
    "ordinary_first",
    "ordinary_other",
    "capital_gain_first",
    "capital_gain_other",
];
const MAX_CARRYOVER_ROWS: usize = 10;
const OPENING_YEARS: std::ops::RangeInclusive<i64> = 2021..=2025;

fn fed_ws_line_for_cat(cat: &str) -> &'static str {
    match cat {
        "cash_first" => "us.scha.ws.charity.l10",
        "ordinary_first" => "us.scha.ws.charity.l9",
        "ordinary_other" => "us.scha.ws.charity.l7",
        "capital_gain_first" => "us.scha.ws.charity.l8",
        "capital_gain_other" => "us.scha.ws.charity.l6",
        _ => unreachable!(),
    }
}

fn current_year_gift(c: &EvalContext, cat: &str) -> Money {
    let ws_id = fed_ws_line_for_cat(cat);
    if !c.get(ws_id).is_absent() {
        return c.get_money(ws_id).non_negative();
    }
    let pattern = format!("us.scha.charity.{cat}.*.amount");
    let mut total: Money = c
        .query(&pattern)
        .iter()
        .map(|(id, v)| {
            let base = id.trim_end_matches(".amount");
            let gross = v.as_money().unwrap_or_default().non_negative();
            (gross - c.get_money(&format!("{base}.benefits")).non_negative()).non_negative()
        })
        .sum();
    if cat == "cash_first" {
        total += c.get_money("us.scha.charity_cash").non_negative();
        let miles = c.get_integer("us.scha.charity_miles").max(0);
        if miles > 0 {
            total += Money::from_cents(miles * 14).round_dollars();
        }
        if total.is_zero()
            && c.query("us.scha.charity.ordinary_other.*.amount")
                .is_empty()
        {
            total += c.get_money("us.scha.l11").non_negative();
        }
    } else if cat == "ordinary_first" {
        total += c.get_money("us.scha.charity_noncash").non_negative();
        if total.is_zero()
            && c.query("us.scha.charity.capital_gain_first.*.amount")
                .is_empty()
            && c.query("us.scha.charity.capital_gain_other.*.amount")
                .is_empty()
        {
            total += c.get_money("us.scha.l12").non_negative();
        }
    }
    total
}

fn has_explicit_ca_carryovers(c: &EvalContext) -> bool {
    for i in 0..MAX_CARRYOVER_ROWS {
        if c.get_money(&format!("ca.charity.carryover.{i}.amount")) > Money::ZERO {
            return true;
        }
    }
    for cat in CATS {
        for y in OPENING_YEARS {
            if c.get_money(&format!("ca.charity.carryover.{cat}.{y}")) > Money::ZERO
                || c.get_money(&format!("ca.charity_carryover.{cat}.{y}")) > Money::ZERO
            {
                return true;
            }
        }
    }
    false
}

fn fed_opening_for(c: &EvalContext, cat: &str, y: i64) -> Money {
    let ws_id = format!("us.scha.ws.charity_carryover.{cat}.{y}.opening");
    if !c.get(&ws_id).is_absent() {
        return c.get_money(&ws_id).non_negative();
    }
    let mut total = c
        .get_money(&format!("us.scha.charity_carryover.{cat}.{y}"))
        .non_negative()
        + c.get_money(&format!("us.scha.charity.carryover.{cat}.{y}"))
            .non_negative();
    if y == 2025 {
        total += c
            .get_money(&format!("us.scha.charity_carryover.{cat}"))
            .non_negative()
            + c.get_money(&format!("us.scha.charity.carryover.{cat}"))
                .non_negative();
    }
    for i in 0..MAX_CARRYOVER_ROWS {
        let amt = c
            .get_money(&format!("us.scha.charity.carryover.{i}.amount"))
            .non_negative();
        if amt > Money::ZERO
            && c.get_integer(&format!("us.scha.charity.carryover.{i}.year")) == y
            && c.get_str(&format!("us.scha.charity.carryover.{i}.category")) == Some(cat)
        {
            total += amt;
        }
    }
    total
}

fn any_fed_opening_carryover(c: &EvalContext) -> bool {
    for cat in CATS {
        for y in OPENING_YEARS {
            if fed_opening_for(c, cat, y) > Money::ZERO {
                return true;
            }
        }
    }
    false
}

fn qcc_present(c: &EvalContext) -> bool {
    if c.get_str("us.f8283.b.l2.property_type") == Some("b")
        || c.get_bool("us.f8283.b.l2.certified_historic_structure")
        || c.get_money("ca.charity.qcc_carryover_expired_amount") > Money::ZERO
        || c.get_money("us.scha.charity.unsupported_category1") > Money::ZERO
        || c.get_money("us.scha.charity.unsupported_category2") > Money::ZERO
    {
        return true;
    }
    (0..4).any(|r| {
        !c.get_money(&format!("us.f8283.b.l3.{r}.qcc_relevant_basis"))
            .is_zero()
    })
}

fn has_ca_only_charity_inputs(c: &EvalContext) -> bool {
    !c.get("ca.itemized.charity").is_absent()
        || !c.get("ca.itemized.charity.cash").is_absent()
        || !c.get("ca.itemized.charity.noncash").is_absent()
        || !c.get("ca.itemized.charity.capital_gain_30").is_absent()
        || !c.get("ca.itemized.charity.capital_gain_20").is_absent()
        || !c.get("ca.itemized.charity.carryover").is_absent()
}

fn is_itemized_mode(c: &EvalContext) -> bool {
    if has_ca_only_charity_inputs(c) {
        return false;
    }
    let has_current = CATS
        .iter()
        .any(|cat| current_year_gift(c, cat) > Money::ZERO);
    has_current
        || has_explicit_ca_carryovers(c)
        || (c.get_bool("ca.charity.carryover_same_as_federal") && any_fed_opening_carryover(c))
        || !c.get_money("us.scha.l14").is_zero()
        || any_fed_opening_carryover(c)
        || qcc_present(c)
}

fn build_input_deps() -> Vec<String> {
    let mut deps = vec![
        "ca.f540.l13".to_string(),
        "ca.itemized.charity".to_string(),
        "ca.itemized.charity.cash".to_string(),
        "ca.itemized.charity.noncash".to_string(),
        "ca.itemized.charity.capital_gain_30".to_string(),
        "ca.itemized.charity.capital_gain_20".to_string(),
        "ca.itemized.charity.carryover".to_string(),
        "us.scha.l11".to_string(),
        "us.scha.l12".to_string(),
        "us.scha.l13".to_string(),
        "us.scha.l14".to_string(),
        "us.scha.l15".to_string(),
        "us.scha.charity_cash".to_string(),
        "us.scha.charity_noncash".to_string(),
        "us.scha.charity_miles".to_string(),
        "us.scha.ws.charity.l6".to_string(),
        "us.scha.ws.charity.l7".to_string(),
        "us.scha.ws.charity.l8".to_string(),
        "us.scha.ws.charity.l9".to_string(),
        "us.scha.ws.charity.l10".to_string(),
        "us.scha.charity.unsupported_category1".to_string(),
        "us.scha.charity.unsupported_category2".to_string(),
        "us.f8283.b.l2.property_type".to_string(),
        "us.f8283.b.l2.certified_historic_structure".to_string(),
        "ca.charity.carryover_same_as_federal".to_string(),
        "ca.charity.college_access_credit_amount".to_string(),
        "ca.charity.athletic_seating_rights".to_string(),
        "ca.charity.rt_c_17275_4_disallowance".to_string(),
        "ca.charity.pre2002_foundation_stock_diff".to_string(),
        "ca.charity.qcc_carryover_expired_amount".to_string(),
        "ca.charity.is_rdp".to_string(),
        "ca.charity.nonresident_alien_agi_adj".to_string(),
        "ca.f540nr.military_pay_exclusion".to_string(),
    ];
    for r in 0..4 {
        deps.push(format!("us.f8283.b.l3.{r}.qcc_relevant_basis"));
    }
    for cat in CATS {
        deps.push(format!("us.scha.ws.charity.{cat}.after_floor"));
        deps.push(format!("us.scha.charity.{cat}.*.amount"));
        deps.push(format!("us.scha.charity.{cat}.*.benefits"));
        deps.push(format!("us.scha.charity.{cat}.*.is_noncash"));
        deps.push(format!("us.scha.charity.{cat}"));
        deps.push(format!("us.scha.charity_carryover.{cat}"));
        deps.push(format!("us.scha.charity.carryover.{cat}"));
        for y in OPENING_YEARS {
            deps.push(format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"));
            deps.push(format!("us.scha.charity_carryover.{cat}.{y}"));
            deps.push(format!("us.scha.charity.carryover.{cat}.{y}"));
            deps.push(format!("ca.charity.carryover.{cat}.{y}"));
            deps.push(format!("ca.charity_carryover.{cat}.{y}"));
        }
    }
    for i in 0..MAX_CARRYOVER_ROWS {
        deps.push(format!("ca.charity.carryover.{i}.amount"));
        deps.push(format!("ca.charity.carryover.{i}.year"));
        deps.push(format!("ca.charity.carryover.{i}.category"));
        deps.push(format!("us.scha.charity.carryover.{i}.amount"));
        deps.push(format!("us.scha.charity.carryover.{i}.year"));
        deps.push(format!("us.scha.charity.carryover.{i}.category"));
    }
    deps
}

/// Registers Schedule CA (540) Part II charitable contributions (Lines 11–14) and
/// the 5-year FIFO carryover ledger (`2021..=2025` entering `2026`, `2021` expiring,
/// `2022..=2026` carrying forward to TY2027).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let input_deps_owned = build_input_deps();
    let input_deps: Vec<&str> = input_deps_owned.iter().map(String::as_str).collect();
    let input_deps = input_deps.as_slice();

    // Opening carryover balances for each (cat, y in 2021..=2025)
    for cat in CATS {
        for y in OPENING_YEARS {
            money(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"),
                "California opening TY2026 charitable carryover balance",
                "explicit CA carryover or federal opening when carryover_same_as_federal = true",
                C_CHARITY,
                input_deps,
                move |c| {
                    if !is_itemized_mode(c) {
                        return Money::ZERO;
                    }
                    if has_explicit_ca_carryovers(c) {
                        let mut total = c
                            .get_money(&format!("ca.charity.carryover.{cat}.{y}"))
                            .non_negative()
                            + c.get_money(&format!("ca.charity_carryover.{cat}.{y}"))
                                .non_negative();
                        for i in 0..MAX_CARRYOVER_ROWS {
                            let amt = c
                                .get_money(&format!("ca.charity.carryover.{i}.amount"))
                                .non_negative();
                            if amt > Money::ZERO
                                && c.get_integer(&format!("ca.charity.carryover.{i}.year")) == y
                                && c.get_str(&format!("ca.charity.carryover.{i}.category"))
                                    == Some(cat)
                            {
                                total += amt;
                            }
                        }
                        total
                    } else if c.get_bool("ca.charity.carryover_same_as_federal") {
                        fed_opening_for(c, cat, y)
                    } else {
                        Money::ZERO
                    }
                },
            )?;
        }
        let open_ids: Vec<String> = OPENING_YEARS
            .map(|y| format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{cat}.opening_total"),
            "California category total opening carryover",
            C_CHARITY,
            &open_refs,
        )?;
    }

    for y in OPENING_YEARS {
        let open_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{y}.opening"),
            "California aggregate opening TY2026 carryover for origin year",
            C_CHARITY,
            &open_refs,
        )?;
    }

    // Percentage limit caps based on Federal AGI (`ca.f540.l13`)
    let cp = &Params::load().charity;
    for (name, rate) in [
        ("cap50", cp.cash_rate),
        ("cap30", cp.other_rate),
        ("cap20", cp.capital_gain_other_rate),
    ] {
        money(
            g,
            &format!("ca.schca.ws.charity.{name}"),
            "California charitable AGI ceiling",
            "round(max(0, ca.f540.l13) * CA category percentage)",
            C_CHARITY,
            &["ca.f540.l13"],
            move |c| c.get_money("ca.f540.l13").non_negative().mul_rate(rate),
        )?;
    }

    let register_ca_fifo =
        |g: &mut Graph, cat: &'static str, cur_excess_node: &str| -> Result<(), GraphError> {
            for y in OPENING_YEARS {
                let open_id = format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening");
                let cap_id = format!("ca.schca.ws.charity_carryover.{cat}.avail_cap");
                let prior_abs: Vec<String> = (2021..y)
                    .map(|p| format!("ca.schca.ws.charity_carryover.{cat}.{p}.absorbed"))
                    .collect();
                let mut deps: Vec<String> = vec![open_id.clone(), cap_id.clone()];
                deps.extend(prior_abs.clone());
                let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
                money(
                    g,
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"),
                    "California FIFO absorbed carryover in TY2026",
                    "min(opening, max(0, avail_cap - prior_years_absorbed))",
                    C_CHARITY,
                    &dep_refs,
                    move |c| {
                        let used: Money = prior_abs.iter().map(|id| c.get_money(id)).sum();
                        let rem_cap = (c.get_money(&cap_id) - used).non_negative();
                        c.get_money(&open_id).min(rem_cap)
                    },
                )?;
                difference(
                    g,
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.remaining"),
                    "California remaining unabsorbed carryover after TY2026",
                    C_CHARITY,
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"),
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"),
                )?;
            }
            let abs_ids: Vec<String> = OPENING_YEARS
                .map(|y| format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"))
                .collect();
            let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
            sum(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.absorbed_total"),
                "California total absorbed carryover for category",
                C_CHARITY,
                &abs_refs,
            )?;
            transfer(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.2021.expired"),
                &format!("ca.schca.ws.charity_carryover.{cat}.2021.remaining"),
                C_CHARITY,
            )?;
            for y in 2022..=2025 {
                transfer(
                    g,
                    &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2027.{y}"),
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.remaining"),
                    C_CHARITY,
                )?;
            }
            transfer(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2027.2026"),
                cur_excess_node,
                C_CHARITY,
            )?;
            let cf_ids: Vec<String> = (2022..=2026)
                .map(|y| format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2027.{y}"))
                .collect();
            let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
            sum(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2027.total"),
                "California total 2027 carryforward for category",
                C_CHARITY,
                &cf_refs,
            )
        };

    let with_inputs = |extra: &[&str]| -> Vec<String> {
        let mut v = input_deps_owned.clone();
        for &e in extra {
            v.push(e.to_string());
        }
        v
    };

    // Step 1: cash_first (50% CA limit)
    let deps_cash_cur = with_inputs(&["ca.schca.ws.charity.cap50"]);
    let refs_cash_cur: Vec<&str> = deps_cash_cur.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.cash_first.cur_ded",
        "CA current-year cash_first allowed deduction",
        "min(current_2026(cash_first), cap50)",
        C_CHARITY,
        &refs_cash_cur,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            current_year_gift(c, "cash_first").min(c.get_money("ca.schca.ws.charity.cap50"))
        },
    )?;
    let deps_cash_exc = with_inputs(&["ca.schca.ws.charity.cash_first.cur_ded"]);
    let refs_cash_exc: Vec<&str> = deps_cash_exc.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.cash_first.cur_excess",
        "CA current-year cash_first excess carryforward",
        "max(0, current_2026(cash_first) - cur_ded)",
        C_CHARITY,
        &refs_cash_exc,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            (current_year_gift(c, "cash_first")
                - c.get_money("ca.schca.ws.charity.cash_first.cur_ded"))
            .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.ws.charity_carryover.cash_first.avail_cap",
        "CA remaining 50% capacity for cash_first carryovers",
        C_CHARITY,
        "ca.schca.ws.charity.cap50",
        "ca.schca.ws.charity.cash_first.cur_ded",
    )?;
    register_ca_fifo(g, "cash_first", "ca.schca.ws.charity.cash_first.cur_excess")?;

    // Step 2: ordinary_first (50% CA limit)
    money(
        g,
        "ca.schca.ws.charity.ordinary_first.limit",
        "CA remaining 50% cap for ordinary_first",
        "max(0, cap50 - (cash_first.cur_ded + cash_first.absorbed_total))",
        C_CHARITY,
        &[
            "ca.schca.ws.charity.cap50",
            "ca.schca.ws.charity.cash_first.cur_ded",
            "ca.schca.ws.charity_carryover.cash_first.absorbed_total",
        ],
        |c| {
            (c.get_money("ca.schca.ws.charity.cap50")
                - c.get_money("ca.schca.ws.charity.cash_first.cur_ded")
                - c.get_money("ca.schca.ws.charity_carryover.cash_first.absorbed_total"))
            .non_negative()
        },
    )?;
    let deps_ord_cur = with_inputs(&["ca.schca.ws.charity.ordinary_first.limit"]);
    let refs_ord_cur: Vec<&str> = deps_ord_cur.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.ordinary_first.cur_ded",
        "CA current-year ordinary_first allowed deduction",
        "min(current_2026(ordinary_first), limit)",
        C_CHARITY,
        &refs_ord_cur,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            current_year_gift(c, "ordinary_first")
                .min(c.get_money("ca.schca.ws.charity.ordinary_first.limit"))
        },
    )?;
    let deps_ord_exc = with_inputs(&["ca.schca.ws.charity.ordinary_first.cur_ded"]);
    let refs_ord_exc: Vec<&str> = deps_ord_exc.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.ordinary_first.cur_excess",
        "CA current-year ordinary_first excess carryforward",
        "max(0, current_2026(ordinary_first) - cur_ded)",
        C_CHARITY,
        &refs_ord_exc,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            (current_year_gift(c, "ordinary_first")
                - c.get_money("ca.schca.ws.charity.ordinary_first.cur_ded"))
            .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.ws.charity_carryover.ordinary_first.avail_cap",
        "CA remaining 50% capacity for ordinary_first carryovers",
        C_CHARITY,
        "ca.schca.ws.charity.ordinary_first.limit",
        "ca.schca.ws.charity.ordinary_first.cur_ded",
    )?;
    register_ca_fifo(
        g,
        "ordinary_first",
        "ca.schca.ws.charity.ordinary_first.cur_excess",
    )?;

    // Step 3: ordinary_other (30% CA limit)
    let deps_other_lim = with_inputs(&[
        "ca.schca.ws.charity.cap50",
        "ca.schca.ws.charity.cap30",
        "ca.schca.ws.charity_carryover.cash_first.opening_total",
        "ca.schca.ws.charity_carryover.ordinary_first.opening_total",
        "ca.schca.ws.charity_carryover.capital_gain_first.opening_total",
    ]);
    let refs_other_lim: Vec<&str> = deps_other_lim.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.ordinary_other.limit",
        "CA remaining cap for ordinary_other",
        "min(cap30, max(0, cap50 - all_ca_50pct_orgs))",
        C_CHARITY,
        &refs_other_lim,
        |c| {
            let all_50 = current_year_gift(c, "cash_first")
                + c.get_money("ca.schca.ws.charity_carryover.cash_first.opening_total")
                + current_year_gift(c, "ordinary_first")
                + c.get_money("ca.schca.ws.charity_carryover.ordinary_first.opening_total")
                + current_year_gift(c, "capital_gain_first")
                + c.get_money("ca.schca.ws.charity_carryover.capital_gain_first.opening_total");
            let rem_50 = (c.get_money("ca.schca.ws.charity.cap50") - all_50).non_negative();
            c.get_money("ca.schca.ws.charity.cap30").min(rem_50)
        },
    )?;
    let deps_other_cur = with_inputs(&["ca.schca.ws.charity.ordinary_other.limit"]);
    let refs_other_cur: Vec<&str> = deps_other_cur.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.ordinary_other.cur_ded",
        "CA current-year ordinary_other allowed deduction",
        "min(current_2026(ordinary_other), limit)",
        C_CHARITY,
        &refs_other_cur,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            current_year_gift(c, "ordinary_other")
                .min(c.get_money("ca.schca.ws.charity.ordinary_other.limit"))
        },
    )?;
    let deps_other_exc = with_inputs(&["ca.schca.ws.charity.ordinary_other.cur_ded"]);
    let refs_other_exc: Vec<&str> = deps_other_exc.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.ordinary_other.cur_excess",
        "CA current-year ordinary_other excess carryforward",
        "max(0, current_2026(ordinary_other) - cur_ded)",
        C_CHARITY,
        &refs_other_exc,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            (current_year_gift(c, "ordinary_other")
                - c.get_money("ca.schca.ws.charity.ordinary_other.cur_ded"))
            .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.ws.charity_carryover.ordinary_other.avail_cap",
        "CA remaining 30% capacity for ordinary_other carryovers",
        C_CHARITY,
        "ca.schca.ws.charity.ordinary_other.limit",
        "ca.schca.ws.charity.ordinary_other.cur_ded",
    )?;
    register_ca_fifo(
        g,
        "ordinary_other",
        "ca.schca.ws.charity.ordinary_other.cur_excess",
    )?;

    // Step 4: capital_gain_first (30% CA limit)
    money(
        g,
        "ca.schca.ws.charity.capital_gain_first.limit",
        "CA remaining cap for capital_gain_first",
        "min(cap30, max(0, cap50 - (d_ca_cash50 + d_ca_ord50 + d_ca_other30)))",
        C_CHARITY,
        &[
            "ca.schca.ws.charity.cap50",
            "ca.schca.ws.charity.cap30",
            "ca.schca.ws.charity.cash_first.cur_ded",
            "ca.schca.ws.charity_carryover.cash_first.absorbed_total",
            "ca.schca.ws.charity.ordinary_first.cur_ded",
            "ca.schca.ws.charity_carryover.ordinary_first.absorbed_total",
            "ca.schca.ws.charity.ordinary_other.cur_ded",
            "ca.schca.ws.charity_carryover.ordinary_other.absorbed_total",
        ],
        |c| {
            let used = c.get_money("ca.schca.ws.charity.cash_first.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.cash_first.absorbed_total")
                + c.get_money("ca.schca.ws.charity.ordinary_first.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.ordinary_first.absorbed_total")
                + c.get_money("ca.schca.ws.charity.ordinary_other.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.ordinary_other.absorbed_total");
            let rem_50 = (c.get_money("ca.schca.ws.charity.cap50") - used).non_negative();
            c.get_money("ca.schca.ws.charity.cap30").min(rem_50)
        },
    )?;
    let deps_cg1_cur = with_inputs(&["ca.schca.ws.charity.capital_gain_first.limit"]);
    let refs_cg1_cur: Vec<&str> = deps_cg1_cur.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.capital_gain_first.cur_ded",
        "CA current-year capital_gain_first allowed deduction",
        "min(current_2026(capital_gain_first), limit)",
        C_CHARITY,
        &refs_cg1_cur,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            current_year_gift(c, "capital_gain_first")
                .min(c.get_money("ca.schca.ws.charity.capital_gain_first.limit"))
        },
    )?;
    let deps_cg1_exc = with_inputs(&["ca.schca.ws.charity.capital_gain_first.cur_ded"]);
    let refs_cg1_exc: Vec<&str> = deps_cg1_exc.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.capital_gain_first.cur_excess",
        "CA current-year capital_gain_first excess carryforward",
        "max(0, current_2026(capital_gain_first) - cur_ded)",
        C_CHARITY,
        &refs_cg1_exc,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            (current_year_gift(c, "capital_gain_first")
                - c.get_money("ca.schca.ws.charity.capital_gain_first.cur_ded"))
            .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.ws.charity_carryover.capital_gain_first.avail_cap",
        "CA remaining 30% capacity for capital_gain_first carryovers",
        C_CHARITY,
        "ca.schca.ws.charity.capital_gain_first.limit",
        "ca.schca.ws.charity.capital_gain_first.cur_ded",
    )?;
    register_ca_fifo(
        g,
        "capital_gain_first",
        "ca.schca.ws.charity.capital_gain_first.cur_excess",
    )?;

    // Step 5: capital_gain_other (20% CA limit)
    money(
        g,
        "ca.schca.ws.charity.capital_gain_other.limit",
        "CA remaining cap for capital_gain_other",
        "min(cap20, cap30 - d_cg30, cap30 - d_other30, cap50 - prior_deductions)",
        C_CHARITY,
        &[
            "ca.schca.ws.charity.cap50",
            "ca.schca.ws.charity.cap30",
            "ca.schca.ws.charity.cap20",
            "ca.schca.ws.charity.cash_first.cur_ded",
            "ca.schca.ws.charity_carryover.cash_first.absorbed_total",
            "ca.schca.ws.charity.ordinary_first.cur_ded",
            "ca.schca.ws.charity_carryover.ordinary_first.absorbed_total",
            "ca.schca.ws.charity.ordinary_other.cur_ded",
            "ca.schca.ws.charity_carryover.ordinary_other.absorbed_total",
            "ca.schca.ws.charity.capital_gain_first.cur_ded",
            "ca.schca.ws.charity_carryover.capital_gain_first.absorbed_total",
        ],
        |c| {
            let d_cash = c.get_money("ca.schca.ws.charity.cash_first.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.cash_first.absorbed_total");
            let d_ord = c.get_money("ca.schca.ws.charity.ordinary_first.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.ordinary_first.absorbed_total");
            let d_other30 = c.get_money("ca.schca.ws.charity.ordinary_other.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.ordinary_other.absorbed_total");
            let d_cg30 = c.get_money("ca.schca.ws.charity.capital_gain_first.cur_ded")
                + c.get_money("ca.schca.ws.charity_carryover.capital_gain_first.absorbed_total");
            let cap30 = c.get_money("ca.schca.ws.charity.cap30");
            let rem_30_cg = (cap30 - d_cg30).non_negative();
            let rem_30_other = (cap30 - d_other30).non_negative();
            let rem_50 = (c.get_money("ca.schca.ws.charity.cap50")
                - (d_cash + d_ord + d_other30 + d_cg30))
                .non_negative();
            c.get_money("ca.schca.ws.charity.cap20")
                .min(rem_30_cg)
                .min(rem_30_other)
                .min(rem_50)
        },
    )?;
    let deps_cg2_cur = with_inputs(&["ca.schca.ws.charity.capital_gain_other.limit"]);
    let refs_cg2_cur: Vec<&str> = deps_cg2_cur.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.capital_gain_other.cur_ded",
        "CA current-year capital_gain_other allowed deduction",
        "min(current_2026(capital_gain_other), limit)",
        C_CHARITY,
        &refs_cg2_cur,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            current_year_gift(c, "capital_gain_other")
                .min(c.get_money("ca.schca.ws.charity.capital_gain_other.limit"))
        },
    )?;
    let deps_cg2_exc = with_inputs(&["ca.schca.ws.charity.capital_gain_other.cur_ded"]);
    let refs_cg2_exc: Vec<&str> = deps_cg2_exc.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.ws.charity.capital_gain_other.cur_excess",
        "CA current-year capital_gain_other excess carryforward",
        "max(0, current_2026(capital_gain_other) - cur_ded)",
        C_CHARITY,
        &refs_cg2_exc,
        |c| {
            if !is_itemized_mode(c) {
                return Money::ZERO;
            }
            (current_year_gift(c, "capital_gain_other")
                - c.get_money("ca.schca.ws.charity.capital_gain_other.cur_ded"))
            .non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.ws.charity_carryover.capital_gain_other.avail_cap",
        "CA remaining 20% capacity for capital_gain_other carryovers",
        C_CHARITY,
        "ca.schca.ws.charity.capital_gain_other.limit",
        "ca.schca.ws.charity.capital_gain_other.cur_ded",
    )?;
    register_ca_fifo(
        g,
        "capital_gain_other",
        "ca.schca.ws.charity.capital_gain_other.cur_excess",
    )?;

    // Aggregate per-year absorbed, remaining, 2021.expired, and 2027 carryforwards across all 5 categories
    for y in OPENING_YEARS {
        let abs_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{y}.absorbed"),
            "CA aggregate FIFO carryover absorbed in TY2026 for source year",
            C_CHARITY,
            &abs_refs,
        )?;
        let rem_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.{y}.remaining"))
            .collect();
        let rem_refs: Vec<&str> = rem_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{y}.remaining"),
            "CA aggregate remaining carryover after TY2026 for source year",
            C_CHARITY,
            &rem_refs,
        )?;
    }

    let exp_ids: Vec<String> = CATS
        .iter()
        .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.2021.expired"))
        .collect();
    let exp_refs: Vec<&str> = exp_ids.iter().map(String::as_str).collect();
    sum(
        g,
        "ca.schca.ws.charity_carryover.2021.expired",
        "CA total 2021 carryover permanently expiring after TY2026",
        C_CHARITY,
        &exp_refs,
    )?;

    for y in 2022..=2026 {
        let cf_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2027.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.carryforward_2027.{y}"),
            "CA total TY2027 carryforward for source year",
            C_CHARITY,
            &cf_refs,
        )?;
    }

    sum(
        g,
        "ca.schca.ws.charity_carryover.carryforward_2027.total",
        "CA grand total TY2027 charitable carryforward ledger balance",
        C_CHARITY,
        &[
            "ca.schca.ws.charity_carryover.carryforward_2027.2022",
            "ca.schca.ws.charity_carryover.carryforward_2027.2023",
            "ca.schca.ws.charity_carryover.carryforward_2027.2024",
            "ca.schca.ws.charity_carryover.carryforward_2027.2025",
            "ca.schca.ws.charity_carryover.carryforward_2027.2026",
        ],
    )?;

    // Scope & boundary diagnostics
    node(
        g,
        "ca.charity.scope",
        "California charitable contributions scope and carryover confirmation",
        "validates carryover confirmation, QCC, Form 8283, College Access Credit, seating rights, R&TC § 17275.4, and AGI base boundaries",
        C_CHARITY,
        input_deps,
        |c| {
            if is_itemized_mode(c) {
                for i in 0..MAX_CARRYOVER_ROWS {
                    let amt = c.get_money(&format!("ca.charity.carryover.{i}.amount"));
                    if amt > Money::ZERO {
                        let year = c.get_integer(&format!("ca.charity.carryover.{i}.year"));
                        let cat = c
                            .get_str(&format!("ca.charity.carryover.{i}.category"))
                            .unwrap_or("");
                        if !CATS.contains(&cat)
                            || !(2026 - Params::load().charity.carryover_years..2026)
                                .contains(&year)
                        {
                            c.emit_unsupported(
                                "California charitable carryover year (2021..=2025) or category is out of supported range",
                                vec![format!("ca.charity.carryover.{i}.amount")],
                                Some(C_CHARITY.into()),
                            );
                        }
                    }
                }
                let fed_carry_present =
                    !c.get_money("us.scha.l14").is_zero() || any_fed_opening_carryover(c);
                if fed_carry_present
                    && !has_explicit_ca_carryovers(c)
                    && !c.get_bool("ca.charity.carryover_same_as_federal")
                {
                    c.emit_unsupported(
                        "Confirm opening California charitable carryover balance (prior CA 50% cap can diverge from federal 60% cap)",
                        vec!["ca.charity.carryover_same_as_federal".into()],
                        Some(C_CHARITY.into()),
                    );
                }
            }
            for (id, msg) in [
                (
                    "ca.charity.college_access_credit_amount",
                    "College Access Tax Credit fund charitable contribution adjustment is unsupported",
                ),
                (
                    "ca.charity.athletic_seating_rights",
                    "College athletic seating rights 80% California deduction is unsupported",
                ),
                (
                    "ca.charity.rt_c_17275_4_disallowance",
                    "R&TC § 17275.4 postsecondary / Key Worldwide Foundation disallowance is unsupported",
                ),
                (
                    "ca.charity.pre2002_foundation_stock_diff",
                    "Pre-2002 private operating foundation appreciated stock carryover difference is unsupported",
                ),
                (
                    "ca.charity.qcc_carryover_expired_amount",
                    "Qualified conservation contribution 5-year CA vs 15-year federal carryover expiration difference is unsupported",
                ),
                (
                    "ca.charity.nonresident_alien_agi_adj",
                    "Nonresident alien worldwide-AGI adjustment for California charitable limits is unsupported",
                ),
                (
                    "ca.f540nr.military_pay_exclusion",
                    "Nonresident military pay exclusion from federal AGI charitable base is unsupported",
                ),
            ] {
                if c.get_money(id) > Money::ZERO {
                    c.emit_unsupported(msg, vec![id.into()], Some(C_CHARITY.into()));
                }
            }
            if c.get_bool("ca.charity.is_rdp") {
                c.emit_unsupported(
                    "Registered domestic partner (RDP) combined federal AGI charitable base is unsupported",
                    vec!["ca.charity.is_rdp".into()],
                    Some(C_CHARITY.into()),
                );
            }
            Value::Bool(true)
        },
    )?;

    // Schedule CA (540) Part II Lines 11–14 (Columns A, CA, B, C, and Net Line 14)
    // TY2026 Federal alignment:
    //   l11.a = fed_cur_cash (after_floor for cash_first + ordinary_other, or us.scha.l11)
    //   l12.a = fed_cur_noncash (after_floor for ordinary_first + capital_gain_first + capital_gain_other, or us.scha.l12)
    //   l13.a = us.scha.l14 (shifted from l13 in TY2026!)
    //   l14.a = l11.a + l12.a + l13.a (equals us.scha.l15)
    money(
        g,
        "ca.schca.s2.l11.a",
        "Schedule CA Line 11 Column A — Federal allowable current-year cash gifts",
        "us.scha.ws.charity.{cash_first,ordinary_other}.after_floor (or us.scha.l11 if unfloored)",
        SCHCA,
        &[
            "us.scha.ws.charity.cash_first.after_floor",
            "us.scha.ws.charity.ordinary_other.after_floor",
            "us.scha.l11",
        ],
        |c| {
            if !c
                .get("us.scha.ws.charity.cash_first.after_floor")
                .is_absent()
                || !c
                    .get("us.scha.ws.charity.ordinary_other.after_floor")
                    .is_absent()
            {
                c.get_money("us.scha.ws.charity.cash_first.after_floor")
                    + c.get_money("us.scha.ws.charity.ordinary_other.after_floor")
            } else {
                c.get_money("us.scha.l11")
            }
        },
    )?;

    let deps_l11_ca = with_inputs(&[
        "ca.schca.s2.l11.a",
        "ca.schca.ws.charity.cash_first.cur_ded",
        "ca.schca.ws.charity.ordinary_other.cur_ded",
    ]);
    let refs_l11_ca: Vec<&str> = deps_l11_ca.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l11.ca",
        "California allowed current-year cash gifts (Schedule CA Line 11)",
        "cash_first.cur_ded + ordinary_other.cur_ded (50%/30% CA limits, no 0.5% floor)",
        C_CHARITY,
        &refs_l11_ca,
        |c| {
            if is_itemized_mode(c) {
                c.get_money("ca.schca.ws.charity.cash_first.cur_ded")
                    + c.get_money("ca.schca.ws.charity.ordinary_other.cur_ded")
            } else {
                c.get_money("ca.schca.s2.l11.a")
            }
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l11.b",
        "Schedule CA Line 11 Column B — Cash charitable subtractions",
        C_CHARITY,
        "ca.schca.s2.l11.a",
        "ca.schca.s2.l11.ca",
    )?;
    difference(
        g,
        "ca.schca.s2.l11.c",
        "Schedule CA Line 11 Column C — Cash charitable additions (0.5% floor removed)",
        C_CHARITY,
        "ca.schca.s2.l11.ca",
        "ca.schca.s2.l11.a",
    )?;

    money(
        g,
        "ca.schca.s2.l12.a",
        "Schedule CA Line 12 Column A — Federal allowable current-year noncash gifts",
        "us.scha.ws.charity.{ordinary_first,capital_gain_first,capital_gain_other}.after_floor (or us.scha.l12)",
        SCHCA,
        &[
            "us.scha.ws.charity.ordinary_first.after_floor",
            "us.scha.ws.charity.capital_gain_first.after_floor",
            "us.scha.ws.charity.capital_gain_other.after_floor",
            "us.scha.l12",
        ],
        |c| {
            if !c
                .get("us.scha.ws.charity.ordinary_first.after_floor")
                .is_absent()
                || !c
                    .get("us.scha.ws.charity.capital_gain_first.after_floor")
                    .is_absent()
                || !c
                    .get("us.scha.ws.charity.capital_gain_other.after_floor")
                    .is_absent()
            {
                c.get_money("us.scha.ws.charity.ordinary_first.after_floor")
                    + c.get_money("us.scha.ws.charity.capital_gain_first.after_floor")
                    + c.get_money("us.scha.ws.charity.capital_gain_other.after_floor")
            } else {
                c.get_money("us.scha.l12")
            }
        },
    )?;
    let deps_l12_ca = with_inputs(&[
        "ca.schca.s2.l12.a",
        "ca.schca.ws.charity.ordinary_first.cur_ded",
        "ca.schca.ws.charity.capital_gain_first.cur_ded",
        "ca.schca.ws.charity.capital_gain_other.cur_ded",
    ]);
    let refs_l12_ca: Vec<&str> = deps_l12_ca.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l12.ca",
        "California allowed current-year noncash gifts (Schedule CA Line 12)",
        "ordinary_first.cur_ded + capital_gain_first.cur_ded + capital_gain_other.cur_ded",
        C_CHARITY,
        &refs_l12_ca,
        |c| {
            let amt = if is_itemized_mode(c) {
                c.get_money("ca.schca.ws.charity.ordinary_first.cur_ded")
                    + c.get_money("ca.schca.ws.charity.capital_gain_first.cur_ded")
                    + c.get_money("ca.schca.ws.charity.capital_gain_other.cur_ded")
            } else {
                c.get_money("ca.schca.s2.l12.a")
            };
            let form8283_thresh = Phase2Params::load().charity_phase2.form8283;
            if amt > form8283_thresh || c.get_money("us.scha.l12") > form8283_thresh {
                c.emit_unsupported(
                    "Noncash charitable gifts over $500 require Form 8283 verification",
                    vec!["ca.schca.s2.l12.ca".into()],
                    Some(Phase2Params::load().charity_phase2.source.clone()),
                );
            }
            amt
        },
    )?;
    let deps_l12_b = with_inputs(&["ca.schca.s2.l12.a", "ca.schca.s2.l12.ca"]);
    let refs_l12_b: Vec<&str> = deps_l12_b.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l12.b",
        "Schedule CA Line 12 Column B — Noncash charitable subtractions",
        "max(0, l12.a - l12.ca); emits Unsupported for QCC contributions",
        C_CHARITY,
        &refs_l12_b,
        |c| {
            if qcc_present(c) {
                c.emit_unsupported(
                    "California caps qualified conservation contributions at 30% of federal AGI with a 5-year carryover (vs. federal 50%/15-yr); QCCs are unsupported",
                    vec!["ca.schca.s2.l12.b".into()],
                    Some(C_CHARITY.into()),
                );
            }
            (c.get_money("ca.schca.s2.l12.a") - c.get_money("ca.schca.s2.l12.ca")).non_negative()
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l12.c",
        "Schedule CA Line 12 Column C — Noncash charitable additions",
        C_CHARITY,
        "ca.schca.s2.l12.ca",
        "ca.schca.s2.l12.a",
    )?;

    transfer(g, "ca.schca.s2.l13.a", "us.scha.l14", SCHCA)?;
    let deps_l13_ca = with_inputs(&[
        "ca.schca.s2.l13.a",
        "ca.schca.ws.charity_carryover.2021.absorbed",
        "ca.schca.ws.charity_carryover.2022.absorbed",
        "ca.schca.ws.charity_carryover.2023.absorbed",
        "ca.schca.ws.charity_carryover.2024.absorbed",
        "ca.schca.ws.charity_carryover.2025.absorbed",
    ]);
    let refs_l13_ca: Vec<&str> = deps_l13_ca.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l13.ca",
        "California allowed prior-year charitable carryover (Schedule CA Line 13)",
        "sum of CA FIFO absorbed carryovers 2021..=2025 across all categories",
        C_CHARITY,
        &refs_l13_ca,
        |c| {
            if is_itemized_mode(c) {
                OPENING_YEARS
                    .map(|y| c.get_money(&format!("ca.schca.ws.charity_carryover.{y}.absorbed")))
                    .sum()
            } else {
                c.get_money("ca.schca.s2.l13.a")
            }
        },
    )?;
    difference(
        g,
        "ca.schca.s2.l13.b",
        "Schedule CA Line 13 Column B — Carryover subtractions",
        C_CHARITY,
        "ca.schca.s2.l13.a",
        "ca.schca.s2.l13.ca",
    )?;
    difference(
        g,
        "ca.schca.s2.l13.c",
        "Schedule CA Line 13 Column C — Carryover additions",
        C_CHARITY,
        "ca.schca.s2.l13.ca",
        "ca.schca.s2.l13.a",
    )?;

    money(
        g,
        "ca.schca.s2.l14.a",
        "Schedule CA Line 14 Column A — Total federal charitable gifts",
        "l11.a + l12.a + l13.a (or us.scha.l15 if lines 11-13 absent)",
        SCHCA,
        &[
            "ca.schca.s2.l11.a",
            "ca.schca.s2.l12.a",
            "ca.schca.s2.l13.a",
            "us.scha.l15",
        ],
        |c| {
            let sum_parts = c.get_money("ca.schca.s2.l11.a")
                + c.get_money("ca.schca.s2.l12.a")
                + c.get_money("ca.schca.s2.l13.a");
            if sum_parts.is_zero() && !c.get("us.scha.l15").is_absent() {
                c.get_money("us.scha.l15")
            } else {
                sum_parts
            }
        },
    )?;
    sum(
        g,
        "ca.schca.s2.l14.b",
        "Schedule CA Line 14 Column B — Total charitable subtractions",
        C_CHARITY,
        &[
            "ca.schca.s2.l11.b",
            "ca.schca.s2.l12.b",
            "ca.schca.s2.l13.b",
        ],
    )?;
    sum(
        g,
        "ca.schca.s2.l14.c",
        "Schedule CA Line 14 Column C — Total charitable additions",
        C_CHARITY,
        &[
            "ca.schca.s2.l11.c",
            "ca.schca.s2.l12.c",
            "ca.schca.s2.l13.c",
        ],
    )?;

    let mut l14_deps = input_deps_owned;
    for id in [
        "ca.charity.scope",
        "ca.schca.s2.l14.a",
        "ca.schca.s2.l14.b",
        "ca.schca.s2.l14.c",
        "ca.schca.ws.charity.cap50",
        "ca.schca.ws.charity.cap30",
        "ca.schca.ws.charity.cap20",
    ] {
        l14_deps.push(id.to_string());
    }
    let l14_dep_refs: Vec<&str> = l14_deps.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l14",
        "California charitable deduction (Schedule CA Line 14 net)",
        "l14.a - l14.b + l14.c in federal/reconciliation mode; CA-only charity 50%/30%/20% otherwise",
        C_CHARITY,
        &l14_dep_refs,
        |c| {
            if is_itemized_mode(c) {
                (c.get_money("ca.schca.s2.l14.a") - c.get_money("ca.schca.s2.l14.b")
                    + c.get_money("ca.schca.s2.l14.c"))
                .non_negative()
            } else {
                let cash = (c.get_money("ca.itemized.charity")
                    + c.get_money("ca.itemized.charity.cash"))
                .non_negative();
                let noncash = c.get_money("ca.itemized.charity.noncash").non_negative();
                let cap30 = c
                    .get_money("ca.itemized.charity.capital_gain_30")
                    .non_negative();
                let cap20 = c
                    .get_money("ca.itemized.charity.capital_gain_20")
                    .non_negative();
                let carryover = c.get_money("ca.itemized.charity.carryover").non_negative();

                if carryover > Money::ZERO {
                    c.emit_unsupported(
                        "California charitable contribution carryovers require Schedule CA worksheet verification",
                        vec!["ca.itemized.charity.carryover".into()],
                        Some(C_CHARITY.into()),
                    );
                }
                if noncash > Phase2Params::load().charity_phase2.form8283 {
                    c.emit_unsupported(
                        "Noncash charitable gifts over $500 require Form 8283 verification",
                        vec!["ca.itemized.charity.noncash".into()],
                        Some(Phase2Params::load().charity_phase2.source.clone()),
                    );
                }

                let limit_50 = c.get_money("ca.schca.ws.charity.cap50");
                let limit_30 = c.get_money("ca.schca.ws.charity.cap30");
                let limit_20 = c.get_money("ca.schca.ws.charity.cap20");

                if cash > limit_50 || noncash > limit_30 || cap30 > limit_30 || cap20 > limit_20 {
                    c.emit_unsupported(
                        "California charitable contributions exceeding 50%/30%/20% AGI caps require California-specific carryover worksheet",
                        vec!["ca.itemized.charity".into()],
                        Some(C_CHARITY.into()),
                    );
                }

                let allowed_cash = cash.min(limit_50);
                let rem_50 = (limit_50 - allowed_cash).non_negative();
                let allowed_noncash = noncash.min(limit_30).min(rem_50);
                let rem_after_noncash = (rem_50 - allowed_noncash).non_negative();
                let allowed_cap30 = cap30.min(limit_30).min(rem_after_noncash);
                let rem_after_cap30 = (rem_after_noncash - allowed_cap30).non_negative();
                let allowed_cap20 = cap20.min(limit_20).min(rem_after_cap30);

                allowed_cash + allowed_noncash + allowed_cap30 + allowed_cap20
            }
        },
    )
}

/// Registers interview questions for California charitable carryover confirmation and boundaries.
pub fn interview(registry: &mut InterviewRegistry) {
    registry.register_question(
        QuestionDef::new(
            "ca.charity.carryover_same_as_federal",
            QuestionKind::Bool,
            "california",
            "Confirm opening TY2026 California charitable carryover equals federal opening carryover",
        )
        .with_help(
            "Because California limits cash charitable deductions to 50% of federal AGI (versus 60% federally), your prior-year California carryover may exceed your federal carryover. Confirm whether your opening TY2026 California carryover is the same as federal, or enter California-specific prior-year carryovers.",
        )
        .with_citation(C_CHARITY),
    );
    for (id, kind, label) in [
        (
            "ca.charity.college_access_credit_amount",
            QuestionKind::Money,
            "Contribution to College Access Tax Credit Fund deducted on federal Schedule A",
        ),
        (
            "ca.charity.athletic_seating_rights",
            QuestionKind::Money,
            "Amount paid for college athletic seating rights eligible for California 80% deduction",
        ),
        (
            "ca.charity.rt_c_17275_4_disallowance",
            QuestionKind::Money,
            "Contributions disallowed under California R&TC § 17275.4",
        ),
        (
            "ca.charity.pre2002_foundation_stock_diff",
            QuestionKind::Money,
            "Pre-2002 private operating foundation appreciated stock carryover difference",
        ),
        (
            "ca.charity.qcc_carryover_expired_amount",
            QuestionKind::Money,
            "Federal qualified conservation contribution carryover expired after 5 years for California",
        ),
    ] {
        registry.register_question(
            QuestionDef::new(id, kind, "california", label).with_citation(C_CHARITY),
        );
    }
}
