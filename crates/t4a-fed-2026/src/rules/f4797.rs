//! Form 4797 — Sales of Business Property (Parts I–III Core, TY2026 Draft Line Numbers).
//!
//! Aligned with **`irs.dft.f4797.2026`** (Created 10/1/26) which inserts livestock Lines 7 & 18
//! and Line 27 QPP (`§ 168(n)(5)`) checkbox, shifting downstream lines:
//! - Part I: `l2..l10` (`l8` = net `§ 1231` gain/loss, `l9` = prior 5-yr lookback, `l10` = after lookback)
//! - Part II: `l11..l20b` (`l20b` -> `us.sch1.l4`)
//! - Part III: `l21..l34` (`l27a/l27b` § 1245, `l28a..l28g` § 1250, `l32..l34`)
//! - Part IV: `l35..l37` (`Unsupported` gate)
//! - Feeds `us.f4797.schd_l11_gain` -> `us.schd.l11` and `us.schd.ws.unrecaptured1250.l1..l9`.

use super::{bool_node, copy, money, sum, unsupported};
use crate::Phase5Params;
use std::collections::BTreeSet;
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::business_assets::{
    F4797PropertyKind, F4797SaleInputKernel, compute_f4797_ordinary_net,
    compute_f4797_part3_remaining_1231, compute_f4797_sales_summary,
    compute_f4797_sec1231_lookback, compute_f4797_unrecap_1250_ws,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE: &str = "irs.dft.f4797.2026, pp. 1-2; irs.i4797.2025, pp. 1-12; irs.i1040sd.2025, pp. 12-13; irs.p544.2025; congress.usc26.2026 §§ 1231, 1245, 1250";
const CITE_QPP: &str =
    "irs.dft.f4797.2026, Line 27; congress.pl119-21.2025 § 70307; congress.usc26.2026 § 168(n)(5)";

#[derive(Default, Clone, Copy)]
struct Form4797Summary {
    l1a_from_sales: Money,
    l1b_from_sales: Money,
    l1c_from_sales: Money,
    part1_l2: Money,
    part2_l11: Money,
    part3_l27a: Money,
    part3_l27b: Money,
    part3_l28a: Money,
    part3_l28b: Money,
    part3_l28c: Money,
    part3_l28d: Money,
    part3_l28e: Money,
    part3_l28f: Money,
    part3_l28g: Money,
    part3_l32: Money,
    part3_l33: Money,
    unrecap_ws_l1: Money,
    unrecap_ws_l2: Money,
    unrecap_ws_l3: Money,
}

fn value_triggered(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Money(m) => *m != Money::ZERO,
        Value::Integer(n) => *n != 0,
        Value::Enum(s) | Value::Text(s) => !s.trim().is_empty(),
        Value::Rate(_) | Value::Date(_) | Value::Absent => false,
    }
}

fn parse_date_value(v: &Value) -> Option<Date> {
    match v {
        Value::Date(d) => Some(*d),
        Value::Text(s) | Value::Enum(s) => s.trim().parse::<Date>().ok(),
        _ => None,
    }
}

fn is_inherited_date(v: &Value) -> bool {
    matches!(v, Value::Text(s) | Value::Enum(s) if s.trim().eq_ignore_ascii_case("INHERITED"))
}

fn add_years_clamped(d: Date, years: i32) -> Date {
    Date::from_ymd(d.year + years, d.month, d.day)
        .unwrap_or_else(|_| Date::new(d.year + years, 2, 28))
}

fn is_held_over_1_year(c: &EvalContext, prefix: &str) -> bool {
    let explicit = c.get(&format!("{prefix}.held_over_1_year"));
    if !explicit.is_absent() {
        return explicit.as_bool().unwrap_or(false);
    }
    let acq_val = c.get(&format!("{prefix}.date_acquired"));
    if is_inherited_date(acq_val) {
        return true;
    }
    if let (Some(acq), Some(sold)) = (
        parse_date_value(acq_val),
        parse_date_value(c.get(&format!("{prefix}.date_sold"))),
    ) {
        let years = Phase5Params::load().f4797.long_term_holding_years;
        return sold > add_years_clamped(acq, years);
    }
    true
}

fn analyze_sales(c: &EvalContext, emit_diags: bool) -> Form4797Summary {
    let mut indices = BTreeSet::new();
    for (id, _) in c.query("us.f4797.sale.*.*") {
        if let Some(idx) = id.split('.').nth(3).and_then(|s| s.parse::<usize>().ok()) {
            indices.insert(idx);
        }
    }

    let params = Phase5Params::load();
    let mut kernel_sales = Vec::with_capacity(indices.len());
    for idx in indices {
        let p = format!("us.f4797.sale.{idx}");
        let gross = c
            .get_money(&format!("{p}.gross_sales_price"))
            .round_dollars();
        let cost = c.get_money(&format!("{p}.cost_basis")).round_dollars();
        let impr = c.get_money(&format!("{p}.improvements")).round_dollars();
        let exp = c.get_money(&format!("{p}.expense_of_sale")).round_dollars();
        let depr = c
            .get_money(&format!("{p}.depreciation_allowed"))
            .round_dollars();

        if emit_diags {
            for (suffix, val) in [
                ("gross_sales_price", gross),
                ("cost_basis", cost),
                ("improvements", impr),
                ("expense_of_sale", exp),
                ("depreciation_allowed", depr),
            ] {
                if val < Money::ZERO {
                    c.emit_error(
                        format!("Form 4797 sale {idx} {suffix} cannot be negative"),
                        vec![format!("{p}.{suffix}")],
                        Some(CITE.into()),
                    );
                }
            }
        }

        let held_long = is_held_over_1_year(c, &p);
        let raw_type = c
            .get_str(&format!("{p}.property_type"))
            .map(|s| s.trim().to_ascii_lowercase());
        let prop_type = match raw_type.as_deref() {
            Some("") | None => {
                if depr > Money::ZERO {
                    "sec1245"
                } else if held_long {
                    "nondepreciable_1231"
                } else {
                    "ordinary"
                }
            }
            Some("sec1245") => "sec1245",
            Some("sec1250") => "sec1250",
            Some("nondepreciable_1231") => "nondepreciable_1231",
            Some("ordinary") => "ordinary",
            Some("sec1252") => "sec1252",
            Some("sec1254") => "sec1254",
            Some("sec1255") => "sec1255",
            Some(_) => "unknown",
        };

        if emit_diags {
            if matches!(prop_type, "sec1252" | "sec1254" | "sec1255" | "unknown") {
                unsupported(c, &format!("{p}.property_type"), CITE);
            }
            if c.get_bool(&format!("{p}.is_qpp_change_in_use")) {
                unsupported(c, &format!("{p}.is_qpp_change_in_use"), CITE_QPP);
            }
            for flag in [
                "is_home_business_part",
                "is_passive_activity_loss",
                "is_qof_deferred",
                "is_casualty_or_theft",
                "is_sec1244_or_1242_loss",
                "is_sec197_anti_churning",
            ] {
                if c.get_bool(&format!("{p}.{flag}")) {
                    unsupported(c, &format!("{p}.{flag}"), CITE);
                }
            }
        }

        let is_de_minimis_safe_harbor = c.get_bool(&format!("{p}.is_de_minimis_safe_harbor"));
        let l28a = c
            .get_money(&format!("{p}.additional_depreciation_post1975"))
            .non_negative();
        let pct = c
            .get(&format!("{p}.sec1250_applicable_pct"))
            .as_rate()
            .unwrap_or(params.f4797.sec1250_default_applicable_pct);
        let is_res = c.get_bool(&format!("{p}.is_residential_rental"));
        let l28d = c
            .get_money(&format!("{p}.additional_depreciation_1970_1975"))
            .non_negative();
        let pre76_pct = c
            .get(&format!("{p}.sec1250_pre1976_applicable_pct"))
            .as_rate()
            .unwrap_or(Rate::ONE);
        let gain = gross - (cost + impr + exp - depr);
        if emit_diags
            && held_long
            && prop_type == "sec1250"
            && !is_de_minimis_safe_harbor
            && gain > Money::ZERO
            && !is_res
            && gain > l28a
            && l28d > Money::ZERO
            && pre76_pct < Rate::ONE
        {
            unsupported(c, &format!("{p}.sec1250_pre1976_applicable_pct"), CITE);
        }

        let property_kind = match prop_type {
            "sec1245" => F4797PropertyKind::Sec1245,
            "sec1250" => F4797PropertyKind::Sec1250,
            "ordinary" => F4797PropertyKind::Ordinary,
            _ => F4797PropertyKind::Nondepreciable1231,
        };

        kernel_sales.push(F4797SaleInputKernel {
            gross_sales_price_cents: gross.cents(),
            cost_basis_cents: cost.cents(),
            improvements_cents: impr.cents(),
            expense_of_sale_cents: exp.cents(),
            depreciation_allowed_cents: depr.cents(),
            held_over_1_year: held_long,
            property_kind,
            is_de_minimis_safe_harbor,
            is_1099s_or_1099b: c.get_bool(&format!("{p}.is_1099s_or_1099b")),
            is_partial_macrs_disposition: c.get_bool(&format!("{p}.is_partial_macrs_disposition")),
            additional_depr_post1975_cents: l28a.cents(),
            sec1250_applicable_pct: to_exact(pct),
            is_residential_rental: is_res,
            additional_depr_1970_1975_cents: l28d.cents(),
            sec1250_pre1976_applicable_pct: to_exact(pre76_pct),
        });
    }

    let k = compute_f4797_sales_summary(&kernel_sales);
    Form4797Summary {
        l1a_from_sales: Money::from_cents(k.l1a_from_sales_cents),
        l1b_from_sales: Money::from_cents(k.l1b_from_sales_cents),
        l1c_from_sales: Money::from_cents(k.l1c_from_sales_cents),
        part1_l2: Money::from_cents(k.part1_l2_cents),
        part2_l11: Money::from_cents(k.part2_l11_cents),
        part3_l27a: Money::from_cents(k.part3_l27a_cents),
        part3_l27b: Money::from_cents(k.part3_l27b_cents),
        part3_l28a: Money::from_cents(k.part3_l28a_cents),
        part3_l28b: Money::from_cents(k.part3_l28b_cents),
        part3_l28c: Money::from_cents(k.part3_l28c_cents),
        part3_l28d: Money::from_cents(k.part3_l28d_cents),
        part3_l28e: Money::from_cents(k.part3_l28e_cents),
        part3_l28f: Money::from_cents(k.part3_l28f_cents),
        part3_l28g: Money::from_cents(k.part3_l28g_cents),
        part3_l32: Money::from_cents(k.part3_l32_cents),
        part3_l33: Money::from_cents(k.part3_l33_cents),
        unrecap_ws_l1: Money::from_cents(k.unrecap_ws_l1_cents),
        unrecap_ws_l2: Money::from_cents(k.unrecap_ws_l2_cents),
        unrecap_ws_l3: Money::from_cents(k.unrecap_ws_l3_cents),
    }
}

/// Registers TY2026 Form 4797 (`l1a..l37`) and Unrecaptured `§ 1250` Gain Worksheet Lines 1–9.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f4797.nonrecaptured_1231_prior_5yr",
            "Nonrecaptured net section 1231 losses from prior 5 years (Line 9)",
        ),
        (
            "us.f4797.l1a_1099_proceeds",
            "Form 4797 Line 1a: Gross proceeds from Forms 1099-B/1099-S override",
        ),
        (
            "us.f4797.l1b_partial_macrs_gain",
            "Form 4797 Line 1b: Gain from partial MACRS dispositions override",
        ),
        (
            "us.f4797.l1c_partial_macrs_loss",
            "Form 4797 Line 1c: Loss from partial MACRS dispositions override",
        ),
        (
            "us.f4797.l3_input",
            "Form 4797 Line 3: Gain from Form 4684 Part I",
        ),
        (
            "us.f4797.l4_input",
            "Form 4797 Line 4: § 1231 gain from Form 6252",
        ),
        (
            "us.f4797.l5_input",
            "Form 4797 Line 5: § 1231 gain/(loss) from Form 8824",
        ),
        (
            "us.f4797.l7_input",
            "Form 4797 Line 7: Livestock § 1231 gain/(loss) (TY2026 new line)",
        ),
        (
            "us.f4797.l15_input",
            "Form 4797 Line 15: Loss from Form 4684 Part II",
        ),
        (
            "us.f4797.l16_input",
            "Form 4797 Line 16: Ordinary gain from Form 6252",
        ),
        (
            "us.f4797.l17_input",
            "Form 4797 Line 17: Ordinary gain/(loss) from Form 8824",
        ),
        (
            "us.f4797.l18_input",
            "Form 4797 Line 18: Livestock ordinary gain/(loss) (TY2026 new line)",
        ),
        (
            "us.f4797.l20a_input",
            "Form 4797 Line 20a: Form 4684 line 35(b)(ii) income-producing loss",
        ),
        (
            "us.f4797.has_k1_1231_or_179",
            "Has Schedule K-1 § 1231 or § 179 disposition pass-through",
        ),
        (
            "us.f4797.has_mtm_475f",
            "Has IRC § 475(f) mark-to-market trader disposition",
        ),
        (
            "us.f4797.part4.*",
            "Form 4797 Part IV §§ 179/280F(b)(2) recapture input (unsupported)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    for field in [
        "description",
        "date_acquired",
        "date_sold",
        "held_over_1_year",
        "property_type",
        "is_residential_rental",
        "gross_sales_price",
        "cost_basis",
        "improvements",
        "expense_of_sale",
        "depreciation_allowed",
        "additional_depreciation_post1975",
        "sec1250_applicable_pct",
        "additional_depreciation_1970_1975",
        "sec1250_pre1976_applicable_pct",
        "is_qpp_change_in_use",
        "is_1099s_or_1099b",
        "is_partial_macrs_disposition",
        "is_home_business_part",
        "is_passive_activity_loss",
        "is_qof_deferred",
        "is_casualty_or_theft",
        "is_de_minimis_safe_harbor",
        "is_sec1244_or_1242_loss",
        "is_sec197_anti_churning",
    ] {
        let id = format!("us.f4797.sale.*.{field}");
        g.register_input(&id, &id);
    }

    bool_node(
        g,
        "us.f4797.supported_scope",
        "Form 4797 core scope and boundary checks",
        "Validates Form 4797 inputs and gates unsupported pass-ins, Part IV, QPP, K-1, § 475(f), and §§ 1252/1254/1255",
        CITE,
        &[
            "us.f4797.sale.*.*",
            "us.f4797.nonrecaptured_1231_prior_5yr",
            "us.f4797.l3_input",
            "us.f4797.l4_input",
            "us.f4797.l5_input",
            "us.f4797.l7_input",
            "us.f4797.l15_input",
            "us.f4797.l16_input",
            "us.f4797.l17_input",
            "us.f4797.l18_input",
            "us.f4797.l20a_input",
            "us.f4797.has_k1_1231_or_179",
            "us.f4797.has_mtm_475f",
            "us.f4797.part4.*",
        ],
        |c| {
            if c.get_money("us.f4797.nonrecaptured_1231_prior_5yr") < Money::ZERO {
                c.emit_error(
                    "Form 4797 Line 9 prior 5-year nonrecaptured § 1231 losses cannot be negative",
                    vec!["us.f4797.nonrecaptured_1231_prior_5yr".into()],
                    Some(CITE.into()),
                );
            }
            for id in [
                "us.f4797.l3_input",
                "us.f4797.l4_input",
                "us.f4797.l5_input",
                "us.f4797.l7_input",
                "us.f4797.l15_input",
                "us.f4797.l16_input",
                "us.f4797.l17_input",
                "us.f4797.l18_input",
                "us.f4797.l20a_input",
            ] {
                if c.get_money(id) != Money::ZERO {
                    unsupported(c, id, CITE);
                }
            }
            for flag in ["us.f4797.has_k1_1231_or_179", "us.f4797.has_mtm_475f"] {
                if c.get_bool(flag) {
                    unsupported(c, flag, CITE);
                }
            }
            for (id, v) in c.query("us.f4797.part4.*") {
                if value_triggered(v) {
                    unsupported(c, id, CITE);
                }
            }
            let _ = analyze_sales(c, true);
            true
        },
    )?;

    // Header Lines 1a–1c
    money(
        g,
        "us.f4797.l1a",
        "Form 4797 Line 1a: Gross proceeds from Forms 1099-B / 1099-S",
        "Explicit override or sum of sales marked is_1099s_or_1099b",
        CITE,
        &["us.f4797.l1a_1099_proceeds", "us.f4797.sale.*.*"],
        |c| {
            if !c.get("us.f4797.l1a_1099_proceeds").is_absent() {
                c.get_money("us.f4797.l1a_1099_proceeds").non_negative()
            } else {
                analyze_sales(c, false).l1a_from_sales
            }
        },
    )?;
    money(
        g,
        "us.f4797.l1b",
        "Form 4797 Line 1b: Gain from partial MACRS dispositions",
        "Gains from partial_macrs_disposition sales plus explicit override",
        CITE,
        &["us.f4797.l1b_partial_macrs_gain", "us.f4797.sale.*.*"],
        |c| {
            c.get_money("us.f4797.l1b_partial_macrs_gain")
                .non_negative()
                + analyze_sales(c, false).l1b_from_sales
        },
    )?;
    money(
        g,
        "us.f4797.l1c",
        "Form 4797 Line 1c: Loss from partial MACRS dispositions",
        "Losses from partial_macrs_disposition sales plus explicit override",
        CITE,
        &["us.f4797.l1c_partial_macrs_loss", "us.f4797.sale.*.*"],
        |c| {
            c.get_money("us.f4797.l1c_partial_macrs_loss").abs()
                + analyze_sales(c, false).l1c_from_sales
        },
    )?;

    // Part III Lines 27..34 (evaluated before Part I Line 6 and Part II Line 14)
    bool_node(
        g,
        "us.f4797.l27.qpp_checkbox",
        "Form 4797 Line 27: Qualified Production Property (§ 168(n)(5)) checkbox",
        "True if any sale has is_qpp_change_in_use (Unsupported)",
        CITE_QPP,
        &["us.f4797.sale.*.*"],
        |c| {
            c.query("us.f4797.sale.*.is_qpp_change_in_use")
                .into_iter()
                .any(|(_, v)| v.as_bool() == Some(true))
        },
    )?;
    money(
        g,
        "us.f4797.l27a",
        "Form 4797 Line 27a: § 1245 depreciation allowed or allowable",
        "Sum of depreciation allowed for Part III § 1245 gains",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l27a,
    )?;
    money(
        g,
        "us.f4797.l27b",
        "Form 4797 Line 27b: § 1245 ordinary recapture",
        "Sum of min(gain, Line 27a) across Part III § 1245 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l27b,
    )?;
    money(
        g,
        "us.f4797.l28a",
        "Form 4797 Line 28a: § 1250 post-1975 additional depreciation",
        "Sum of additional post-1975 depreciation for Part III § 1250 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28a,
    )?;
    money(
        g,
        "us.f4797.l28b",
        "Form 4797 Line 28b: § 1250 post-1975 ordinary recapture",
        "Sum of applicable_pct * min(gain, Line 28a)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28b,
    )?;
    money(
        g,
        "us.f4797.l28c",
        "Form 4797 Line 28c: Remaining gain over Line 28a",
        "Sum of max(0, gain - Line 28a)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28c,
    )?;
    money(
        g,
        "us.f4797.l28d",
        "Form 4797 Line 28d: § 1250 1970-1975 additional depreciation",
        "Additional 1970-1975 depreciation for non-residential § 1250 gains",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28d,
    )?;
    money(
        g,
        "us.f4797.l28e",
        "Form 4797 Line 28e: § 1250 1970-1975 ordinary recapture",
        "Sum of min(Line 28c, Line 28d)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28e,
    )?;
    money(
        g,
        "us.f4797.l28f",
        "Form 4797 Line 28f: § 291 corporate recapture ($0 for individuals)",
        "$0 for individual Form 1040 filers",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28f,
    )?;
    money(
        g,
        "us.f4797.l28g",
        "Form 4797 Line 28g: Total § 1250 ordinary recapture",
        "Line 28b + Line 28e + Line 28f",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l28g,
    )?;
    for (n, desc) in [
        (
            29,
            "§ 1252 soil/water conservation recapture ($0 in core scope)",
        ),
        (
            30,
            "§ 1254 intangible drilling/mining recapture ($0 in core scope)",
        ),
        (
            31,
            "§ 1255 conservation cost-sharing recapture ($0 in core scope)",
        ),
    ] {
        money(
            g,
            &format!("us.f4797.l{n}"),
            &format!("Form 4797 Line {n}"),
            desc,
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }
    money(
        g,
        "us.f4797.l32",
        "Form 4797 Line 32: Total gains for all Part III properties",
        "Sum of gains across Part III sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l32,
    )?;
    money(
        g,
        "us.f4797.l33",
        "Form 4797 Line 33: Total Part III ordinary income recapture",
        "Lines 27b + 28g (+ 29 + 30 + 31) (-> Line 14)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l33,
    )?;
    money(
        g,
        "us.f4797.l34",
        "Form 4797 Line 34: Remaining § 1231 gain from Part III",
        "max(0, Line 32 - Line 33) (-> Line 6)",
        CITE,
        &["us.f4797.l32", "us.f4797.l33"],
        |c| {
            Money::from_cents(compute_f4797_part3_remaining_1231(
                c.get_money("us.f4797.l32").cents(),
                c.get_money("us.f4797.l33").cents(),
            ))
        },
    )?;

    // Part I Lines 2–10
    money(
        g,
        "us.f4797.l2",
        "Form 4797 Line 2: Sales or exchanges of § 1231 property",
        "Sum of gains/losses for Part I § 1231 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part1_l2,
    )?;
    for n in [3, 4, 5, 7] {
        copy(
            g,
            &format!("us.f4797.l{n}"),
            &format!("us.f4797.l{n}_input"),
            CITE,
        )?;
    }
    copy(g, "us.f4797.l6", "us.f4797.l34", CITE)?;
    sum(
        g,
        "us.f4797.l8",
        "Form 4797 Line 8: Net § 1231 gain or (loss) (TY2026 line 8)",
        "Lines 2 + 3 + 4 + 5 + 6 + 7",
        CITE,
        &[
            "us.f4797.l2",
            "us.f4797.l3",
            "us.f4797.l4",
            "us.f4797.l5",
            "us.f4797.l6",
            "us.f4797.l7",
        ],
    )?;
    money(
        g,
        "us.f4797.l9",
        "Form 4797 Line 9: Nonrecaptured net § 1231 losses from prior 5 years",
        "Prior 5-year § 1231 losses when Line 8 > 0",
        CITE,
        &["us.f4797.l8", "us.f4797.nonrecaptured_1231_prior_5yr"],
        |c| {
            Money::from_cents(
                compute_f4797_sec1231_lookback(
                    c.get_money("us.f4797.l8").cents(),
                    c.get_money("us.f4797.nonrecaptured_1231_prior_5yr").cents(),
                )
                .l9_prior_5yr_applied_cents,
            )
        },
    )?;
    money(
        g,
        "us.f4797.l10",
        "Form 4797 Line 10: Net § 1231 gain after lookback (when Line 9 > 0)",
        "max(0, Line 8 - Line 9) when Line 8 > 0 and Line 9 > 0; else $0",
        CITE,
        &["us.f4797.l8", "us.f4797.l9"],
        |c| {
            Money::from_cents(
                compute_f4797_sec1231_lookback(
                    c.get_money("us.f4797.l8").cents(),
                    c.get_money("us.f4797.l9").cents(),
                )
                .l10_net_1231_after_lookback_cents,
            )
        },
    )?;
    money(
        g,
        "us.f4797.schd_l11_gain",
        "Form 4797 Part I long-term capital gain -> Schedule D Line 11",
        "Line 8 if Line 8 > 0 and Line 9 == 0; Line 10 if Line 9 > 0; else $0",
        CITE,
        &[
            "us.f4797.l8",
            "us.f4797.l9",
            "us.f4797.l10",
            "us.f4797.supported_scope",
        ],
        |c| {
            let _ = c.get("us.f4797.supported_scope");
            Money::from_cents(
                compute_f4797_sec1231_lookback(
                    c.get_money("us.f4797.l8").cents(),
                    c.get_money("us.f4797.l9").cents(),
                )
                .schd_l11_gain_cents,
            )
        },
    )?;

    // Part II Lines 11–20b
    money(
        g,
        "us.f4797.l11",
        "Form 4797 Line 11: Ordinary gains and (losses)",
        "Sum of short-term, ordinary, and de minimis safe harbor sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part2_l11,
    )?;
    money(
        g,
        "us.f4797.l12",
        "Form 4797 Line 12: Net § 1231 loss from Line 8",
        "Line 8 when Line 8 < 0; else $0",
        CITE,
        &["us.f4797.l8"],
        |c| {
            Money::from_cents(
                compute_f4797_sec1231_lookback(c.get_money("us.f4797.l8").cents(), 0)
                    .l12_net_1231_loss_cents,
            )
        },
    )?;
    money(
        g,
        "us.f4797.l13",
        "Form 4797 Line 13: § 1231(c) prior-year loss recapture",
        "min(Line 8, Line 9) when Line 8 > 0 and Line 9 > 0",
        CITE,
        &["us.f4797.l8", "us.f4797.l9"],
        |c| {
            Money::from_cents(
                compute_f4797_sec1231_lookback(
                    c.get_money("us.f4797.l8").cents(),
                    c.get_money("us.f4797.l9").cents(),
                )
                .l13_recaptured_1231_ordinary_cents,
            )
        },
    )?;
    copy(g, "us.f4797.l14", "us.f4797.l33", CITE)?;
    for n in [15, 16, 17, 18] {
        copy(
            g,
            &format!("us.f4797.l{n}"),
            &format!("us.f4797.l{n}_input"),
            CITE,
        )?;
    }
    sum(
        g,
        "us.f4797.l19",
        "Form 4797 Line 19: Combined ordinary gain or (loss)",
        "Lines 11 + 12 + 13 + 14 + 15 + 16 + 17 + 18",
        CITE,
        &[
            "us.f4797.l11",
            "us.f4797.l12",
            "us.f4797.l13",
            "us.f4797.l14",
            "us.f4797.l15",
            "us.f4797.l16",
            "us.f4797.l17",
            "us.f4797.l18",
        ],
    )?;
    copy(g, "us.f4797.l20a", "us.f4797.l20a_input", CITE)?;
    money(
        g,
        "us.f4797.l20b",
        "Form 4797 Line 20b: Net ordinary gain or (loss) (-> Schedule 1 Line 4)",
        "Line 19 - Line 20a",
        CITE,
        &["us.f4797.l19", "us.f4797.l20a", "us.f4797.supported_scope"],
        |c| {
            let _ = c.get("us.f4797.supported_scope");
            Money::from_cents(compute_f4797_ordinary_net(
                c.get_money("us.f4797.l19").cents(),
                c.get_money("us.f4797.l20a").cents(),
            ))
        },
    )?;

    // Part IV Lines 35–37 ($0 in core scope; non-zero inputs gated by supported_scope)
    for n in [35, 36, 37] {
        money(
            g,
            &format!("us.f4797.l{n}"),
            &format!("Form 4797 Line {n}"),
            "Part IV §§ 179/280F(b)(2) recapture ($0 in core scope)",
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }

    // Unrecaptured § 1250 Gain Worksheet Lines 1–9 (`irs.i1040sd.2025`, pp. 12–13)
    money(
        g,
        "us.schd.ws.unrecaptured1250.l1",
        "Unrecaptured § 1250 Gain WS Line 1: Depreciation allowed on § 1250 gains",
        "Sum of min(depreciation_allowed, gain) for § 1250 Part III sales with remaining § 1231 gain",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).unrecap_ws_l1,
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l2",
        "Unrecaptured § 1250 Gain WS Line 2: Ordinary § 1250 recapture (Line 28g)",
        "Sum of Line 28g for § 1250 Part III sales contributing to WS Line 1",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).unrecap_ws_l2,
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l3",
        "Unrecaptured § 1250 Gain WS Line 3: Potential unrecaptured § 1250 gain from Form 4797",
        "Sum of max(0, Line 1(s) - Line 2(s)) across § 1250 Part III sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).unrecap_ws_l3,
    )?;
    for n in [4, 5] {
        money(
            g,
            &format!("us.schd.ws.unrecaptured1250.l{n}"),
            &format!("Unrecaptured § 1250 Gain WS Line {n}"),
            "$0 in core scope",
            CITE,
            &[],
            |_| Money::ZERO,
        )?;
    }
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l6",
        "Unrecaptured § 1250 Gain WS Line 6",
        "Lines 3 + 4 + 5",
        CITE,
        &[
            "us.schd.ws.unrecaptured1250.l3",
            "us.schd.ws.unrecaptured1250.l4",
            "us.schd.ws.unrecaptured1250.l5",
        ],
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l7",
        "Unrecaptured § 1250 Gain WS Line 7",
        "min(Line 6, Form 4797 Line 8) when Form 4797 Line 8 > 0",
        CITE,
        &["us.schd.ws.unrecaptured1250.l6", "us.f4797.l8"],
        |c| {
            Money::from_cents(
                compute_f4797_unrecap_1250_ws(
                    c.get_money("us.schd.ws.unrecaptured1250.l6").cents(),
                    c.get_money("us.f4797.l8").cents(),
                    0,
                )
                .l7_cents,
            )
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l8",
        "Unrecaptured § 1250 Gain WS Line 8",
        "Form 4797 Line 9 when Form 4797 Line 8 > 0",
        CITE,
        &["us.f4797.l8", "us.f4797.l9"],
        |c| {
            Money::from_cents(
                compute_f4797_unrecap_1250_ws(
                    0,
                    c.get_money("us.f4797.l8").cents(),
                    c.get_money("us.f4797.l9").cents(),
                )
                .l8_cents,
            )
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l9",
        "Unrecaptured § 1250 Gain WS Line 9",
        "max(0, Line 7 - Line 8) when Form 4797 Line 8 > 0",
        CITE,
        &[
            "us.f4797.l8",
            "us.schd.ws.unrecaptured1250.l7",
            "us.schd.ws.unrecaptured1250.l8",
        ],
        |c| {
            let l8 = c.get_money("us.f4797.l8");
            if l8 <= Money::ZERO {
                Money::ZERO
            } else {
                (c.get_money("us.schd.ws.unrecaptured1250.l7")
                    - c.get_money("us.schd.ws.unrecaptured1250.l8"))
                .non_negative()
            }
        },
    )?;

    Ok(())
}
