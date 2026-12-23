//! California Schedule CA (540 & 540NR) Charitable Contributions & 5-Year FIFO Carryover Ledger — TY2025.
//!
//! Implements California's nonconformity with the federal 60% cash AGI limit (50% of federal AGI cap),
//! California 50%/30%/20% percentage limits based on federal AGI (`Form 540, line 13` / `Form 540NR, line 13`),
//! Schedule CA Part II / Part III Lines 11–14 Columns A/B/C, and the 5-year oldest-year-first (FIFO)
//! California charitable carryover ledger (`ca.schca.ws.charity_carryover.*`).

use crate::rules::{difference, money, node, sum, transfer};
use serde::Deserialize;
use std::sync::OnceLock;
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const C_CHARITY: &str = "ftb.p540.2025 pp.13, 57, 66-67; ftb.p1001.2025 p.24; ftb.b540nr.2025 p.65; irs.p526.2025 pp.23-29";
const SCHCA: &str = "FTB 540 Booklet (2025) pp.58-68, Schedule CA (540) instructions";

pub const CATS: [&str; 5] = [
    "cash_first",
    "ordinary_first",
    "ordinary_other",
    "capital_gain_first",
    "capital_gain_other",
];
const MAX_CARRYOVER_ROWS: usize = 10;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CharityTableParams {
    source: String,
    #[serde(deserialize_with = "crate::percent")]
    cash_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    ordinary_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    other_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    capital_gain_other_rate: Rate,
    #[serde(deserialize_with = "crate::percent")]
    qcc_rate: Rate,
    carryover_years: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaCharityParams {
    charity: CharityTableParams,
}

fn params() -> &'static CaCharityParams {
    static P: OnceLock<CaCharityParams> = OnceLock::new();
    P.get_or_init(|| {
        let p: CaCharityParams = toml::from_str(include_str!("../charity-params.toml"))
            .expect("validated California charity parameters");
        assert!(!p.charity.source.is_empty());
        assert_eq!(p.charity.cash_rate, p.charity.ordinary_rate);
        assert!(p.charity.qcc_rate > Rate::new(0, 1));
        assert_eq!(p.charity.carryover_years, 5);
        p
    })
}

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
    c.query(&pattern)
        .iter()
        .map(|(id, v)| {
            let base = id.trim_end_matches(".amount");
            let gross = v.as_money().unwrap_or_default();
            (gross - c.get_money(&format!("{base}.benefits"))).non_negative()
        })
        .sum()
}

fn has_explicit_ca_carryovers(c: &EvalContext) -> bool {
    for i in 0..MAX_CARRYOVER_ROWS {
        if c.get_money(&format!("ca.charity.carryover.{i}.amount")) > Money::ZERO {
            return true;
        }
    }
    for cat in CATS {
        for y in 2020..=2024 {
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
    if y == 2024 {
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
        for y in 2020..=2024 {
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

fn is_itemized_mode(c: &EvalContext) -> bool {
    if !c.get("ca.itemized.charity").is_absent() {
        return false;
    }
    let has_current_itemized = CATS
        .iter()
        .any(|cat| current_year_gift(c, cat) > Money::ZERO);
    has_current_itemized
        || has_explicit_ca_carryovers(c)
        || c.get_bool("ca.charity.carryover_same_as_federal")
        || qcc_present(c)
}

fn build_input_deps() -> Vec<String> {
    let mut deps = vec![
        "ca.f540.l13".to_string(),
        "ca.itemized.charity".to_string(),
        "us.scha.l11".to_string(),
        "us.scha.l12".to_string(),
        "us.scha.l13".to_string(),
        "us.scha.l14".to_string(),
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
        deps.push(format!("us.scha.charity.{cat}.*.amount"));
        deps.push(format!("us.scha.charity.{cat}.*.benefits"));
        deps.push(format!("us.scha.charity.{cat}.*.is_noncash"));
        deps.push(format!("us.scha.charity.{cat}"));
        deps.push(format!("us.scha.charity_carryover.{cat}"));
        deps.push(format!("us.scha.charity.carryover.{cat}"));
        for y in 2020..=2024 {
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

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let input_deps_owned = build_input_deps();
    let input_deps: Vec<&str> = input_deps_owned.iter().map(String::as_str).collect();
    let input_deps = input_deps.as_slice();

    // Opening carryover balances for each (cat, y in 2020..=2024)
    for cat in CATS {
        for y in 2020..=2024 {
            money(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"),
                "California opening TY2025 charitable carryover balance",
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
        let open_ids: Vec<String> = (2020..=2024)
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

    for y in 2020..=2024 {
        let open_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"))
            .collect();
        let open_refs: Vec<&str> = open_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{y}.opening"),
            "California aggregate opening TY2025 carryover for origin year",
            C_CHARITY,
            &open_refs,
        )?;
    }

    // Percentage limit caps based on Federal AGI (`ca.f540.l13`)
    for (name, rate_fn) in [
        (
            "cap50",
            (|p: &CharityTableParams| p.cash_rate) as fn(&CharityTableParams) -> Rate,
        ),
        ("cap30", |p: &CharityTableParams| p.other_rate),
        ("cap20", |p: &CharityTableParams| p.capital_gain_other_rate),
    ] {
        money(
            g,
            &format!("ca.schca.ws.charity.{name}"),
            "California charitable AGI ceiling",
            "max(0, ca.f540.l13) * CA category percentage",
            C_CHARITY,
            &["ca.f540.l13"],
            move |c| {
                c.get_money("ca.f540.l13")
                    .non_negative()
                    .mul_rate(rate_fn(&params().charity))
            },
        )?;
    }

    let register_ca_fifo =
        |g: &mut Graph, cat: &'static str, cur_excess_node: &str| -> Result<(), GraphError> {
            for y in 2020..=2024 {
                let open_id = format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening");
                let cap_id = format!("ca.schca.ws.charity_carryover.{cat}.avail_cap");
                let prior_abs: Vec<String> = (2020..y)
                    .map(|p| format!("ca.schca.ws.charity_carryover.{cat}.{p}.absorbed"))
                    .collect();
                let mut deps: Vec<String> = vec![open_id.clone(), cap_id.clone()];
                deps.extend(prior_abs.clone());
                let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
                money(
                    g,
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"),
                    "California FIFO absorbed carryover in TY2025",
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
                    "California remaining unabsorbed carryover after TY2025",
                    C_CHARITY,
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.opening"),
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"),
                )?;
            }
            let abs_ids: Vec<String> = (2020..=2024)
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
                &format!("ca.schca.ws.charity_carryover.{cat}.2020.expired"),
                &format!("ca.schca.ws.charity_carryover.{cat}.2020.remaining"),
                C_CHARITY,
            )?;
            for y in 2021..=2024 {
                transfer(
                    g,
                    &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2026.{y}"),
                    &format!("ca.schca.ws.charity_carryover.{cat}.{y}.remaining"),
                    C_CHARITY,
                )?;
            }
            transfer(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2026.2025"),
                cur_excess_node,
                C_CHARITY,
            )?;
            let cf_ids: Vec<String> = (2021..=2025)
                .map(|y| format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2026.{y}"))
                .collect();
            let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
            sum(
                g,
                &format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2026.total"),
                "California total 2026 carryforward for category",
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
        "min(current_2025(cash_first), cap50)",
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
        "max(0, current_2025(cash_first) - cur_ded)",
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
        "min(current_2025(ordinary_first), limit)",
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
        "max(0, current_2025(ordinary_first) - cur_ded)",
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
        "min(current_2025(ordinary_other), limit)",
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
        "max(0, current_2025(ordinary_other) - cur_ded)",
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
        "min(current_2025(capital_gain_first), limit)",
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
        "max(0, current_2025(capital_gain_first) - cur_ded)",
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
        "min(current_2025(capital_gain_other), limit)",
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
        "max(0, current_2025(capital_gain_other) - cur_ded)",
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

    // Aggregate per-year absorbed, remaining, 2020.expired, and 2026 carryforwards across all 5 categories
    for y in 2020..=2024 {
        let abs_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.{y}.absorbed"))
            .collect();
        let abs_refs: Vec<&str> = abs_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.{y}.absorbed"),
            "CA aggregate FIFO carryover absorbed in TY2025 for source year",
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
            "CA aggregate remaining carryover after TY2025 for source year",
            C_CHARITY,
            &rem_refs,
        )?;
    }

    let exp_ids: Vec<String> = CATS
        .iter()
        .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.2020.expired"))
        .collect();
    let exp_refs: Vec<&str> = exp_ids.iter().map(String::as_str).collect();
    sum(
        g,
        "ca.schca.ws.charity_carryover.2020.expired",
        "CA total 2020 carryover permanently expiring after TY2025",
        C_CHARITY,
        &exp_refs,
    )?;

    for y in 2021..=2025 {
        let cf_ids: Vec<String> = CATS
            .iter()
            .map(|cat| format!("ca.schca.ws.charity_carryover.{cat}.carryforward_2026.{y}"))
            .collect();
        let cf_refs: Vec<&str> = cf_ids.iter().map(String::as_str).collect();
        sum(
            g,
            &format!("ca.schca.ws.charity_carryover.carryforward_2026.{y}"),
            "CA total TY2026 carryforward for source year",
            C_CHARITY,
            &cf_refs,
        )?;
    }

    sum(
        g,
        "ca.schca.ws.charity_carryover.carryforward_2026.total",
        "CA grand total TY2026 charitable carryforward ledger balance",
        C_CHARITY,
        &[
            "ca.schca.ws.charity_carryover.carryforward_2026.2021",
            "ca.schca.ws.charity_carryover.carryforward_2026.2022",
            "ca.schca.ws.charity_carryover.carryforward_2026.2023",
            "ca.schca.ws.charity_carryover.carryforward_2026.2024",
            "ca.schca.ws.charity_carryover.carryforward_2026.2025",
        ],
    )?;

    // Scope & boundary diagnostics
    node(
        g,
        "ca.charity.scope",
        "California charitable contributions scope and carryover confirmation",
        "validates carryover confirmation, QCC, College Access Credit, seating rights, R&TC § 17275.4, and AGI base boundaries",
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
                            || !(2025 - params().charity.carryover_years..2025).contains(&year)
                        {
                            c.emit_unsupported(
                                "California charitable carryover year (2020..=2024) or category is out of supported range",
                                vec![format!("ca.charity.carryover.{i}.amount")],
                                Some(C_CHARITY.into()),
                            );
                        }
                    }
                }
                let fed_carry_present =
                    !c.get_money("us.scha.l13").is_zero() || any_fed_opening_carryover(c);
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
    transfer(g, "ca.schca.s2.l11.a", "us.scha.l11", C_CHARITY)?;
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
        "cash_first.cur_ded + ordinary_other.cur_ded (or us.scha.l11 in legacy mode)",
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
        "Schedule CA Line 11 Column C — Cash charitable additions",
        C_CHARITY,
        "ca.schca.s2.l11.ca",
        "ca.schca.s2.l11.a",
    )?;

    transfer(g, "ca.schca.s2.l12.a", "us.scha.l12", C_CHARITY)?;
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
            if is_itemized_mode(c) {
                c.get_money("ca.schca.ws.charity.ordinary_first.cur_ded")
                    + c.get_money("ca.schca.ws.charity.capital_gain_first.cur_ded")
                    + c.get_money("ca.schca.ws.charity.capital_gain_other.cur_ded")
            } else {
                c.get_money("ca.schca.s2.l12.a")
            }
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

    transfer(g, "ca.schca.s2.l13.a", "us.scha.l13", C_CHARITY)?;
    let deps_l13_ca = with_inputs(&[
        "ca.schca.s2.l13.a",
        "ca.schca.ws.charity_carryover.2020.absorbed",
        "ca.schca.ws.charity_carryover.2021.absorbed",
        "ca.schca.ws.charity_carryover.2022.absorbed",
        "ca.schca.ws.charity_carryover.2023.absorbed",
        "ca.schca.ws.charity_carryover.2024.absorbed",
    ]);
    let refs_l13_ca: Vec<&str> = deps_l13_ca.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l13.ca",
        "California allowed prior-year charitable carryover (Schedule CA Line 13)",
        "sum of CA FIFO absorbed carryovers 2020..=2024 across all categories",
        C_CHARITY,
        &refs_l13_ca,
        |c| {
            if is_itemized_mode(c) {
                (2020..=2024)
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
        "l11.a + l12.a + l13.a (or us.scha.l14 if lines 11-13 absent)",
        C_CHARITY,
        &[
            "ca.schca.s2.l11.a",
            "ca.schca.s2.l12.a",
            "ca.schca.s2.l13.a",
            "us.scha.l14",
        ],
        |c| {
            let sum_parts = c.get_money("ca.schca.s2.l11.a")
                + c.get_money("ca.schca.s2.l12.a")
                + c.get_money("ca.schca.s2.l13.a");
            if sum_parts.is_zero() && !c.get("us.scha.l14").is_absent() {
                c.get_money("us.scha.l14")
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

    let mut l14_deps = input_deps_owned.clone();
    for id in [
        "ca.charity.scope",
        "ca.schca.s2.l14.a",
        "ca.schca.s2.l14.b",
        "ca.schca.s2.l14.c",
        "ca.schca.ws.charity.cap50",
    ] {
        l14_deps.push(id.to_string());
    }
    let l14_dep_refs: Vec<&str> = l14_deps.iter().map(String::as_str).collect();
    money(
        g,
        "ca.schca.s2.l14",
        "California charitable deduction (Schedule CA Line 14 net)",
        "l14.a - l14.b + l14.c in itemized mode; legacy aggregate passthrough with boundary check otherwise",
        C_CHARITY,
        &l14_dep_refs,
        |c| {
            if is_itemized_mode(c) {
                (c.get_money("ca.schca.s2.l14.a") - c.get_money("ca.schca.s2.l14.b")
                    + c.get_money("ca.schca.s2.l14.c"))
                .non_negative()
            } else {
                let gifts = c
                    .get("ca.itemized.charity")
                    .as_money()
                    .unwrap_or_else(|| c.get_money("ca.schca.s2.l14.a"));
                if gifts > c.get_money("ca.schca.ws.charity.cap50")
                    || !c.get_money("us.scha.l12").is_zero()
                    || !c.get_money("us.scha.l13").is_zero()
                {
                    c.emit_unsupported(
                        "Charitable percentage limits, noncash gifts and carryovers require California-specific worksheet",
                        vec!["ca.itemized.charity".into()],
                        Some(SCHCA.into()),
                    );
                }
                gifts
            }
        },
    )
}

pub fn interview(registry: &mut InterviewRegistry) {
    registry.register_question(
        QuestionDef::new(
            "ca.charity.carryover_same_as_federal",
            QuestionKind::Bool,
            "california",
            "Confirm opening TY2025 California charitable carryover equals federal opening carryover",
        )
        .with_help(
            "Because California limits cash charitable deductions to 50% of federal AGI (versus 60% federally), your prior-year California carryover may exceed your federal carryover. Confirm whether your opening TY2025 California carryover is the same as federal, or enter California-specific prior-year carryovers.",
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
