//! Form 4797 — Sales of Business Property (Parts I–III Core, Official TY2025 Line Numbers).
//!
//! Aligned with **`irs.f4797.2025`** (NO TY2026 livestock Lines 7 & 18 and NO § 168(n) QPP):
//! - Header: `l1a`, `l1b`, `l1c`
//! - Part I: `l2..l9` (`l7` = net `§ 1231` gain/loss, `l8` = prior 5-yr lookback, `l9` = after lookback)
//! - Part II: `l10..l18b` (`l18b` -> `us.sch1.l4`)
//! - Part III: `l25a`/`l25b` § 1245, `l26a..l26g` § 1250, `l27..l29` §§ 1252/1254/1255, `l30..l32`
//! - Part IV: `l33..l35` (`Unsupported` gate)
//! - Feeds `us.f4797.schd_l11_gain` -> `us.schd.l11` and `us.schd.ws.unrecaptured1250.l1..l9`.

use super::{money, node, sum, unsupported};
use crate::Batch3Params;
use std::collections::BTreeSet;
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.f4797.2025, pp. 1-2; irs.i4797.2025, pp. 1-12; irs.i1040sd.2025, pp. 12-13; irs.p544.2025; IRC §§ 1231, 1245, 1250";

fn bool_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> bool + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| Value::Bool(f(c)))
}

fn copy(g: &mut Graph, id: &str, dep: &str, cite: &str) -> Result<(), GraphError> {
    let d = dep.to_string();
    money(g, id, id, dep, cite, &[dep], move |c| c.get_money(&d))
}

#[derive(Default, Clone, Copy)]
struct Form4797Summary {
    l1a_from_sales: Money,
    l1b_from_sales: Money,
    l1c_from_sales: Money,
    part1_l2: Money,
    part2_l10: Money,
    part3_l25a: Money,
    part3_l25b: Money,
    part3_l26a: Money,
    part3_l26b: Money,
    part3_l26c: Money,
    part3_l26d: Money,
    part3_l26e: Money,
    part3_l26f: Money,
    part3_l26g: Money,
    part3_l30: Money,
    part3_l31: Money,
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
        let years = Batch3Params::load().f4797.long_term_holding_years;
        return sold > add_years_clamped(acq, years);
    }
    true
}

fn analyze_sales(c: &EvalContext, emit_diags: bool) -> Form4797Summary {
    let mut out = Form4797Summary::default();
    let mut indices = BTreeSet::new();
    for (id, _) in c.query("us.f4797.sale.*.*") {
        if let Some(idx) = id.split('.').nth(3).and_then(|s| s.parse::<usize>().ok()) {
            indices.insert(idx);
        }
    }

    let params = &Batch3Params::load().f4797;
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

        let total_cost = cost + impr + exp;
        let adj_basis = total_cost - depr;
        let gain = gross - adj_basis;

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

        if c.get_bool(&format!("{p}.is_1099s_or_1099b")) {
            out.l1a_from_sales += gross;
        }
        if c.get_bool(&format!("{p}.is_partial_macrs_disposition")) {
            if gain > Money::ZERO {
                out.l1b_from_sales += gain;
            } else if gain < Money::ZERO {
                out.l1c_from_sales += -gain;
            }
        }

        if emit_diags {
            if matches!(prop_type, "sec1252" | "sec1254" | "sec1255" | "unknown") {
                unsupported(c, &format!("{p}.property_type"), CITE);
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

        if !held_long
            || prop_type == "ordinary"
            || c.get_bool(&format!("{p}.is_de_minimis_safe_harbor"))
        {
            out.part2_l10 += gain;
        } else if gain > Money::ZERO && matches!(prop_type, "sec1245" | "sec1250") {
            out.part3_l30 += gain;
            if prop_type == "sec1245" {
                let l25a = depr.non_negative();
                let l25b = gain.min(l25a);
                out.part3_l25a += l25a;
                out.part3_l25b += l25b;
                out.part3_l31 += l25b;
            } else {
                let l26a = c
                    .get_money(&format!("{p}.additional_depreciation_post1975"))
                    .non_negative();
                let pct = c
                    .get(&format!("{p}.sec1250_applicable_pct"))
                    .as_rate()
                    .unwrap_or(params.sec1250_default_applicable_pct);
                let l26b = gain.min(l26a).mul_rate_dollars(pct);
                let l26c = (gain - l26a).non_negative();
                let is_res = c.get_bool(&format!("{p}.is_residential_rental"));
                let l26d = if is_res || gain <= l26a {
                    Money::ZERO
                } else {
                    c.get_money(&format!("{p}.additional_depreciation_1970_1975"))
                        .non_negative()
                };
                let pre76_pct = c
                    .get(&format!("{p}.sec1250_pre1976_applicable_pct"))
                    .as_rate()
                    .unwrap_or(Rate::ONE);
                if emit_diags && l26d > Money::ZERO && pre76_pct < Rate::ONE {
                    unsupported(c, &format!("{p}.sec1250_pre1976_applicable_pct"), CITE);
                }
                let l26e = if is_res || gain <= l26a {
                    Money::ZERO
                } else {
                    l26c.min(l26d).mul_rate_dollars(pre76_pct)
                };
                let l26f = Money::ZERO;
                let l26g = l26b + l26e + l26f;

                out.part3_l26a += l26a;
                out.part3_l26b += l26b;
                out.part3_l26c += l26c;
                out.part3_l26d += l26d;
                out.part3_l26e += l26e;
                out.part3_l26f += l26f;
                out.part3_l26g += l26g;
                out.part3_l31 += l26g;

                if gain - l26g > Money::ZERO {
                    let ws1 = depr.non_negative().min(gain);
                    let ws2 = l26g;
                    out.unrecap_ws_l1 += ws1;
                    out.unrecap_ws_l2 += ws2;
                    out.unrecap_ws_l3 += (ws1 - ws2).non_negative();
                }
            }
        } else {
            out.part1_l2 += gain;
        }
    }
    out
}

/// Registers official TY2025 Form 4797 (`l1a..l35`) and Unrecaptured `§ 1250` Gain WS Lines 1–9.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.f4797.nonrecaptured_1231_prior_5yr",
            "Nonrecaptured net section 1231 losses from prior 5 years (Line 8)",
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
            "us.f4797.l14_input",
            "Form 4797 Line 14: Loss from Form 4684 Part II",
        ),
        (
            "us.f4797.l15_input",
            "Form 4797 Line 15: Ordinary gain from Form 6252",
        ),
        (
            "us.f4797.l16_input",
            "Form 4797 Line 16: Ordinary gain/(loss) from Form 8824",
        ),
        (
            "us.f4797.l18a_input",
            "Form 4797 Line 18a: Form 4684 line 35(b)(ii) income-producing loss",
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
        "is_1099s_or_1099b",
        "is_partial_macrs_disposition",
        "is_home_business_part",
        "is_passive_activity_loss",
        "is_qof_deferred",
        "is_casualty_or_theft",
        "is_sec1244_or_1242_loss",
        "is_de_minimis_safe_harbor",
        "is_sec197_anti_churning",
    ] {
        let id = format!("us.f4797.sale.*.{field}");
        g.register_input(&id, &id);
    }

    bool_node(
        g,
        "us.f4797.supported_scope",
        "Form 4797 core scope and boundary checks",
        "Validates TY2025 Form 4797 inputs and gates unsupported pass-ins, Part IV, K-1, § 475(f), and §§ 1252/1254/1255",
        CITE,
        &[
            "us.f4797.sale.*.*",
            "us.f4797.nonrecaptured_1231_prior_5yr",
            "us.f4797.l3_input",
            "us.f4797.l4_input",
            "us.f4797.l5_input",
            "us.f4797.l14_input",
            "us.f4797.l15_input",
            "us.f4797.l16_input",
            "us.f4797.l18a_input",
            "us.f4797.has_k1_1231_or_179",
            "us.f4797.has_mtm_475f",
            "us.f4797.part4.*",
        ],
        |c| {
            if c.get_money("us.f4797.nonrecaptured_1231_prior_5yr") < Money::ZERO {
                c.emit_error(
                    "Form 4797 Line 8 prior 5-year nonrecaptured § 1231 losses cannot be negative",
                    vec!["us.f4797.nonrecaptured_1231_prior_5yr".into()],
                    Some(CITE.into()),
                );
            }
            for id in [
                "us.f4797.l3_input",
                "us.f4797.l4_input",
                "us.f4797.l5_input",
                "us.f4797.l14_input",
                "us.f4797.l15_input",
                "us.f4797.l16_input",
                "us.f4797.l18a_input",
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

    // Part III Lines 25..32 (official TY2025 numbering)
    money(
        g,
        "us.f4797.l25a",
        "Form 4797 Line 25a: § 1245 depreciation allowed or allowable",
        "Sum of depreciation allowed for Part III § 1245 gains",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l25a,
    )?;
    money(
        g,
        "us.f4797.l25b",
        "Form 4797 Line 25b: § 1245 ordinary recapture",
        "Sum of min(gain, Line 25a) across Part III § 1245 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l25b,
    )?;
    money(
        g,
        "us.f4797.l26a",
        "Form 4797 Line 26a: § 1250 post-1975 additional depreciation",
        "Sum of additional post-1975 depreciation for Part III § 1250 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26a,
    )?;
    money(
        g,
        "us.f4797.l26b",
        "Form 4797 Line 26b: § 1250 post-1975 ordinary recapture",
        "Sum of applicable_pct * min(gain, Line 26a)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26b,
    )?;
    money(
        g,
        "us.f4797.l26c",
        "Form 4797 Line 26c: Remaining gain over Line 26a",
        "Sum of max(0, gain - Line 26a)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26c,
    )?;
    money(
        g,
        "us.f4797.l26d",
        "Form 4797 Line 26d: § 1250 1970-1975 additional depreciation",
        "Additional 1970-1975 depreciation for non-residential § 1250 gains",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26d,
    )?;
    money(
        g,
        "us.f4797.l26e",
        "Form 4797 Line 26e: § 1250 1970-1975 ordinary recapture",
        "Sum of min(Line 26c, Line 26d)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26e,
    )?;
    money(
        g,
        "us.f4797.l26f",
        "Form 4797 Line 26f: § 291 corporate recapture ($0 for individuals)",
        "$0 for individual Form 1040 filers",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26f,
    )?;
    money(
        g,
        "us.f4797.l26g",
        "Form 4797 Line 26g: Total § 1250 ordinary recapture",
        "Line 26b + Line 26e + Line 26f",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l26g,
    )?;
    for (n, desc) in [
        (
            27,
            "§ 1252 soil/water conservation recapture ($0 in core scope)",
        ),
        (
            28,
            "§ 1254 intangible drilling/mining recapture ($0 in core scope)",
        ),
        (
            29,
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
        "us.f4797.l30",
        "Form 4797 Line 30: Total gains for all Part III properties",
        "Sum of gains across Part III sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l30,
    )?;
    money(
        g,
        "us.f4797.l31",
        "Form 4797 Line 31: Total Part III ordinary income recapture",
        "Lines 25b + 26g (+ 27 + 28 + 29) (-> Line 13)",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part3_l31,
    )?;
    money(
        g,
        "us.f4797.l32",
        "Form 4797 Line 32: Remaining § 1231 gain from Part III",
        "max(0, Line 30 - Line 31) (-> Line 6)",
        CITE,
        &["us.f4797.l30", "us.f4797.l31"],
        |c| (c.get_money("us.f4797.l30") - c.get_money("us.f4797.l31")).non_negative(),
    )?;

    // Part I Lines 2–9 (official TY2025 numbering: l7 = net § 1231 gain/loss)
    money(
        g,
        "us.f4797.l2",
        "Form 4797 Line 2: Sales or exchanges of § 1231 property",
        "Sum of gains/losses for Part I § 1231 sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part1_l2,
    )?;
    for n in [3, 4, 5] {
        copy(
            g,
            &format!("us.f4797.l{n}"),
            &format!("us.f4797.l{n}_input"),
            CITE,
        )?;
    }
    copy(g, "us.f4797.l6", "us.f4797.l32", CITE)?;
    sum(
        g,
        "us.f4797.l7",
        "Form 4797 Line 7: Net § 1231 gain or (loss)",
        CITE,
        &[
            "us.f4797.l2",
            "us.f4797.l3",
            "us.f4797.l4",
            "us.f4797.l5",
            "us.f4797.l6",
        ],
    )?;
    money(
        g,
        "us.f4797.l8",
        "Form 4797 Line 8: Nonrecaptured net § 1231 losses from prior 5 years",
        "Prior 5-year § 1231 losses when Line 7 > 0",
        CITE,
        &["us.f4797.l7", "us.f4797.nonrecaptured_1231_prior_5yr"],
        |c| {
            if c.get_money("us.f4797.l7") > Money::ZERO {
                c.get_money("us.f4797.nonrecaptured_1231_prior_5yr")
                    .non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "us.f4797.l9",
        "Form 4797 Line 9: Net § 1231 gain after lookback (when Line 8 > 0)",
        "max(0, Line 7 - Line 8) when Line 7 > 0 and Line 8 > 0; else $0",
        CITE,
        &["us.f4797.l7", "us.f4797.l8"],
        |c| {
            let l7 = c.get_money("us.f4797.l7");
            let l8 = c.get_money("us.f4797.l8");
            if l7 > Money::ZERO && l8 > Money::ZERO {
                (l7 - l8).non_negative()
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "us.f4797.schd_l11_gain",
        "Form 4797 Part I long-term capital gain -> Schedule D Line 11",
        "Line 7 if Line 7 > 0 and Line 8 == 0; Line 9 if Line 8 > 0; else $0",
        CITE,
        &[
            "us.f4797.l7",
            "us.f4797.l8",
            "us.f4797.l9",
            "us.f4797.supported_scope",
        ],
        |c| {
            let _ = c.get("us.f4797.supported_scope");
            let l7 = c.get_money("us.f4797.l7");
            if l7 <= Money::ZERO {
                Money::ZERO
            } else if c.get_money("us.f4797.l8").is_zero() {
                l7
            } else {
                c.get_money("us.f4797.l9")
            }
        },
    )?;

    // Part II Lines 10–18b (official TY2025 numbering)
    money(
        g,
        "us.f4797.l10",
        "Form 4797 Line 10: Ordinary gains and (losses)",
        "Sum of short-term, ordinary, and de minimis safe harbor sales",
        CITE,
        &["us.f4797.sale.*.*"],
        |c| analyze_sales(c, false).part2_l10,
    )?;
    money(
        g,
        "us.f4797.l11",
        "Form 4797 Line 11: Net § 1231 loss from Line 7",
        "Line 7 when Line 7 < 0; else $0",
        CITE,
        &["us.f4797.l7"],
        |c| {
            let l7 = c.get_money("us.f4797.l7");
            if l7 < Money::ZERO { l7 } else { Money::ZERO }
        },
    )?;
    money(
        g,
        "us.f4797.l12",
        "Form 4797 Line 12: § 1231(c) prior-year loss recapture",
        "min(Line 7, Line 8) when Line 7 > 0 and Line 8 > 0",
        CITE,
        &["us.f4797.l7", "us.f4797.l8"],
        |c| {
            let l7 = c.get_money("us.f4797.l7");
            let l8 = c.get_money("us.f4797.l8");
            if l7 > Money::ZERO && l8 > Money::ZERO {
                l7.min(l8)
            } else {
                Money::ZERO
            }
        },
    )?;
    copy(g, "us.f4797.l13", "us.f4797.l31", CITE)?;
    for n in [14, 15, 16] {
        copy(
            g,
            &format!("us.f4797.l{n}"),
            &format!("us.f4797.l{n}_input"),
            CITE,
        )?;
    }
    sum(
        g,
        "us.f4797.l17",
        "Form 4797 Line 17: Combined ordinary gain or (loss)",
        CITE,
        &[
            "us.f4797.l10",
            "us.f4797.l11",
            "us.f4797.l12",
            "us.f4797.l13",
            "us.f4797.l14",
            "us.f4797.l15",
            "us.f4797.l16",
        ],
    )?;
    copy(g, "us.f4797.l18a", "us.f4797.l18a_input", CITE)?;
    money(
        g,
        "us.f4797.l18b",
        "Form 4797 Line 18b: Net ordinary gain or (loss) (-> Schedule 1 Line 4)",
        "Line 17 - Line 18a",
        CITE,
        &["us.f4797.l17", "us.f4797.l18a", "us.f4797.supported_scope"],
        |c| {
            let _ = c.get("us.f4797.supported_scope");
            c.get_money("us.f4797.l17") - c.get_money("us.f4797.l18a")
        },
    )?;

    // Part IV Lines 33–35 ($0 in core scope; non-zero inputs gated by supported_scope)
    for n in [33, 34, 35] {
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
    for n in [1, 2, 4, 5, 8] {
        g.register_input(
            format!("us.capital.property1250.l{n}"),
            format!("Legacy Unrecaptured § 1250 Gain WS Line {n} override"),
        );
    }
    money(
        g,
        "us.schd.ws.unrecaptured1250.l1",
        "Unrecaptured § 1250 Gain WS Line 1: Depreciation allowed on § 1250 gains",
        "Sum of min(depreciation_allowed, gain) for § 1250 Part III sales with remaining § 1231 gain",
        CITE,
        &["us.f4797.sale.*.*", "us.capital.property1250.l1"],
        |c| {
            if !c.get("us.capital.property1250.l1").is_absent()
                && !c.get_money("us.capital.property1250.l1").is_zero()
            {
                unsupported(c, "us.capital.property1250.l1", CITE);
            }
            analyze_sales(c, false).unrecap_ws_l1 + c.get_money("us.capital.property1250.l1")
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l2",
        "Unrecaptured § 1250 Gain WS Line 2: Ordinary § 1250 recapture (Line 26g)",
        "Sum of Line 26g for § 1250 Part III sales contributing to WS Line 1",
        CITE,
        &["us.f4797.sale.*.*", "us.capital.property1250.l2"],
        |c| {
            if !c.get("us.capital.property1250.l2").is_absent()
                && !c.get_money("us.capital.property1250.l2").is_zero()
            {
                unsupported(c, "us.capital.property1250.l2", CITE);
            }
            analyze_sales(c, false).unrecap_ws_l2 + c.get_money("us.capital.property1250.l2")
        },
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
        let legacy = format!("us.capital.property1250.l{n}");
        let legacy_clone = legacy.clone();
        money(
            g,
            &format!("us.schd.ws.unrecaptured1250.l{n}"),
            &format!("Unrecaptured § 1250 Gain WS Line {n}"),
            "$0 in core scope; legacy input stays Unsupported",
            CITE,
            &[&legacy],
            move |c| {
                if !c.get(&legacy_clone).is_absent() && !c.get_money(&legacy_clone).is_zero() {
                    unsupported(c, &legacy_clone, CITE);
                }
                c.get_money(&legacy_clone)
            },
        )?;
    }
    sum(
        g,
        "us.schd.ws.unrecaptured1250.l6",
        "Unrecaptured § 1250 Gain WS Line 6",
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
        "min(Line 6, Form 4797 Line 7) when Form 4797 Line 7 > 0",
        CITE,
        &["us.schd.ws.unrecaptured1250.l6", "us.f4797.l7"],
        |c| {
            let l7 = c.get_money("us.f4797.l7");
            if l7 <= Money::ZERO {
                Money::ZERO
            } else {
                c.get_money("us.schd.ws.unrecaptured1250.l6").min(l7)
            }
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l8",
        "Unrecaptured § 1250 Gain WS Line 8",
        "Form 4797 Line 8 when Form 4797 Line 7 > 0",
        CITE,
        &["us.f4797.l7", "us.f4797.l8", "us.capital.property1250.l8"],
        |c| {
            if !c.get("us.capital.property1250.l8").is_absent()
                && !c.get_money("us.capital.property1250.l8").is_zero()
            {
                unsupported(c, "us.capital.property1250.l8", CITE);
            }
            if c.get_money("us.f4797.l7") <= Money::ZERO {
                Money::ZERO
            } else {
                c.get_money("us.f4797.l8") + c.get_money("us.capital.property1250.l8")
            }
        },
    )?;
    money(
        g,
        "us.schd.ws.unrecaptured1250.l9",
        "Unrecaptured § 1250 Gain WS Line 9",
        "max(0, Line 7 - Line 8) when Form 4797 Line 7 > 0",
        CITE,
        &[
            "us.f4797.l7",
            "us.schd.ws.unrecaptured1250.l7",
            "us.schd.ws.unrecaptured1250.l8",
        ],
        |c| {
            if c.get_money("us.f4797.l7") <= Money::ZERO {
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

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, QuestionKind, &str, &str, bool)] = &[
        (
            "us.f4797.nonrecaptured_1231_prior_5yr",
            QuestionKind::Money,
            "Prior 5-year nonrecaptured Section 1231 losses (Form 4797 Line 8)",
            "Enter net Section 1231 business property losses deducted in 2020–2024 that have not yet been recaptured as ordinary income.\nExample: Enter 0.00 if you did not sell business property at a loss in the last 5 years.",
            true,
        ),
        (
            "us.f4797.has_k1_1231_or_179",
            QuestionKind::Bool,
            "Schedule K-1 Section 1231 or Section 179 disposition pass-through",
            "Answer Yes if a partnership or S-corp Schedule K-1 reported a Section 1231 gain/loss or Section 179 recapture (outside core scope).\nExample: Choose No if you did not receive a K-1 disposition entry.",
            true,
        ),
        (
            "us.f4797.has_mtm_475f",
            QuestionKind::Bool,
            "IRC Section 475(f) mark-to-market trader disposition",
            "Answer Yes only if you elected mark-to-market trader accounting under IRC § 475(f).\nExample: Choose No for regular investors and employees.",
            true,
        ),
    ];
    for (id, kind, label, help, adv) in defs {
        let mut q = QuestionDef::new(*id, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("income")
            .with_topic("investments");
        q.advanced = *adv;
        interview.register_question(q);
    }
}
