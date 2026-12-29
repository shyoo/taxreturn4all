//! Form 8283 (Sections A & B) — Noncash Charitable Contributions (TY2026).
//!
//! Section A: items <= $5,000, publicly traded securities of any value, and qualified vehicles > $500
//! limited to gross proceeds with Form 1098-C attached.
//! Section B: appraised property or similar-item groups > $5,000, single clothing/household items
//! over $500 not in good used condition, and vehicles > $5,000 meeting Form 1098-C Exceptions 1/2.
//! Feeds `us.scha.ws.charity.{l6,l8,l9}` -> `us.scha.l12`.

use super::{money, node, sum, unsupported};
use crate::{Phase3Params, TAX_YEAR};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_money::Money;
use t4a_tax_kernel::family_education::{
    compute_f8283_section_a_effective_fmv, compute_f8283_section_a_waivers,
    compute_f8283_section_b_deductible_claim, is_f8283_appraisal_too_early,
    is_f8283_held_over_months, is_f8283_required, requires_f8283_section_b_by_value,
};

const CITE_A: &str = "irs.f8283.2025, p. 1; irs.i8283.2025, pp. 1-8";
const CITE_B: &str =
    "irs.f8283.2025, pp. 1-2; irs.i8283.2025, pp. 2-3, 8-12; irs.p526.2025, pp. 19-20, 25, 32-34";
const CITE_VEH: &str =
    "irs.i8283.2025, pp. 6-7, 9; irs.p526.2025, pp. 11-12, 33; congress.usc26.2026 § 170(f)(12)";
const CITE_COND: &str =
    "irs.i8283.2025, pp. 6, 8-9; irs.p526.2025, pp. 11, 33; congress.usc26.2026 § 170(f)(16)";
const CITE_CWA: &str =
    "irs.i8283.2025, p. 11; irs.p526.2025, p. 30; congress.usc26.2026 § 170(f)(8)";
const CITE_CARRY: &str = "irs.i8283.2025, p. 12";

pub const MAX_F8283_A_ROWS: usize = 5;
pub const MAX_F8283_B_ROWS: usize = 4;
const PROPERTY_TYPES_B: [&str; 12] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];

fn value_as_string(v: &Value) -> Option<String> {
    match v {
        Value::Text(s) | Value::Enum(s) if !s.is_empty() => Some(s.clone()),
        Value::Date(d) => Some(d.to_string()),
        _ => None,
    }
}

fn parse_date_value(v: &Value) -> Option<Date> {
    match v {
        Value::Date(d) => Some(*d),
        Value::Text(s) | Value::Enum(s) => s.parse::<Date>().ok(),
        _ => None,
    }
}

fn parse_year_month(s: &str) -> Option<(i32, i32)> {
    let mut parts = s.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    Some((y, m))
}

fn parse_ymd(s: &str) -> Option<(i32, i32, i32)> {
    let mut parts = s.split('-');
    let y: i32 = parts.next()?.parse().ok()?;
    let m: i32 = parts.next()?.parse().ok()?;
    let d: i32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(1);
    Some((y, m, d))
}

fn is_nonresponsive_text(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case("available upon request")
}

fn infer_a_held_over_12_months(
    c: &EvalContext,
    r: usize,
    date_acquired: &str,
    date_contributed: &str,
    is_security: bool,
    category: &str,
) -> bool {
    let explicit_id = format!("us.f8283.a.l1.{r}.held_over_12_months");
    if let Some(b) = c.get(&explicit_id).as_bool() {
        return b;
    }
    if let (Some((ay, am)), Some((cy, cm, _))) =
        (parse_year_month(date_acquired), parse_ymd(date_contributed))
    {
        return is_f8283_held_over_months(
            ay,
            am,
            cy,
            cm,
            Phase3Params::load().f8283.long_term_holding_months,
        );
    }
    is_security || matches!(category, "capital_gain_first" | "capital_gain_other")
}

fn infer_b_tangible_personal_property(c: &EvalContext, r: usize, prop_type: &str) -> bool {
    let id = format!("us.f8283.b.l3.{r}.is_tangible_personal_property");
    if let Some(b) = c.get(&id).as_bool() {
        return b;
    }
    matches!(prop_type, "a" | "c" | "e" | "g" | "i" | "j")
}

fn infer_b_held_over_12_months(
    c: &EvalContext,
    r: usize,
    date_acquired: &str,
    date_received: Option<Date>,
    category: &str,
) -> bool {
    let explicit_id = format!("us.f8283.b.l3.{r}.held_over_12_months");
    if let Some(b) = c.get(&explicit_id).as_bool() {
        return b;
    }
    if let (Some((ay, am)), Some(dr)) = (parse_year_month(date_acquired), date_received) {
        return is_f8283_held_over_months(
            ay,
            am,
            dr.year,
            i32::from(dr.month),
            Phase3Params::load().f8283.long_term_holding_months,
        );
    }
    matches!(category, "capital_gain_first" | "capital_gain_other")
}

fn row_raw_fmv(c: &EvalContext, r: usize) -> Money {
    for suffix in ["fmv", "claimed_value", "amount_claimed"] {
        let id = format!("us.f8283.a.l1.{r}.{suffix}");
        if !c.get(&id).is_absent() {
            return c.get_money(&id);
        }
    }
    Money::ZERO
}

fn is_a_row_active(c: &EvalContext, r: usize) -> bool {
    let prefix = format!("us.f8283.a.l1.{r}.");
    for suffix in [
        "fmv",
        "claimed_value",
        "amount_claimed",
        "basis",
        "donee",
        "description",
        "vin",
        "date_contributed",
        "date_acquired",
        "acquisition_manner",
        "fmv_method",
        "category",
        "property_type",
        "similar_group_id",
    ] {
        match c.get(&format!("{prefix}{suffix}")) {
            Value::Money(m) if *m != Money::ZERO => return true,
            Value::Text(s) | Value::Enum(s) if !s.is_empty() => return true,
            Value::Date(_) => return true,
            _ => {}
        }
    }
    for suffix in [
        "is_vehicle",
        "is_publicly_traded_security",
        "is_clothing_or_household",
    ] {
        if c.get_bool(&format!("{prefix}{suffix}")) {
            return true;
        }
    }
    false
}

fn is_b_row_active(c: &EvalContext, r: usize) -> bool {
    let prefix = format!("us.f8283.b.l3.{r}.");
    for suffix in [
        "appraised_fmv",
        "fmv",
        "basis",
        "bargain_sale_received",
        "qcc_relevant_basis",
        "amount_claimed",
        "description",
        "condition",
        "date_acquired",
        "acquisition_manner",
        "category",
        "similar_group_id",
    ] {
        match c.get(&format!("{prefix}{suffix}")) {
            Value::Money(m) if *m != Money::ZERO => return true,
            Value::Text(s) | Value::Enum(s) if !s.is_empty() => return true,
            Value::Date(_) => return true,
            _ => {}
        }
    }
    c.get_bool(&format!("{prefix}is_vehicle"))
}

fn row_b_appraised_fmv(c: &EvalContext, r: usize) -> Money {
    for suffix in ["appraised_fmv", "fmv"] {
        let id = format!("us.f8283.b.l3.{r}.{suffix}");
        if !c.get(&id).is_absent() {
            return c.get_money(&id);
        }
    }
    Money::ZERO
}

#[derive(Clone, Debug)]
struct F8283ARowEval {
    active: bool,
    valid_for_section_a: bool,
    is_vehicle: bool,
    basis: Money,
    raw_fmv: Money,
    effective_fmv: Money,
    category: String,
    group_fmv: Money,
    cols_efg_waived: bool,
    col_e_waived: bool,
    col_f_waived: bool,
    col_g_waived: bool,
}

#[derive(Clone, Debug)]
struct F8283BRowEval {
    active: bool,
    appraised_fmv: Money,
    basis: Money,
    category: String,
    deductible_claim: Money,
}

#[derive(Clone, Debug)]
struct F8283BEval {
    active: bool,
    p3_required: bool,
    p3_items: String,
    rows: Vec<F8283BRowEval>,
}

fn build_a_deps() -> Vec<String> {
    let mut deps = vec![
        "us.f8283.l0.family_passthrough".to_string(),
        "us.f8283.l0.entity_name".to_string(),
        "us.f8283.l0.entity_tin".to_string(),
        "us.f8283.l0.has_noncash_carryover".to_string(),
        "us.f8283.l0.prior_8283_copies_attached".to_string(),
        "us.f8283.l1".to_string(),
        "us.f8283.input.cost".to_string(),
        "us.f8283.input.deduction".to_string(),
        "us.f8283.input.donated".to_string(),
        "us.scha.charity.elects_50pct_basis".to_string(),
    ];
    for r in 0..MAX_F8283_A_ROWS {
        for field in [
            "donee",
            "is_vehicle",
            "vin",
            "description",
            "date_contributed",
            "date_acquired",
            "acquisition_manner",
            "basis",
            "fmv",
            "claimed_value",
            "amount_claimed",
            "fmv_method",
            "category",
            "property_type",
            "is_publicly_traded_security",
            "held_over_12_months",
            "is_clothing_or_household",
            "is_good_used_condition",
            "good_used_condition",
            "similar_group_id",
            "acknowledgment",
            "has_acknowledgment",
            "vehicle_1098c_attached",
            "vehicle_gross_proceeds_limited",
        ] {
            deps.push(format!("us.f8283.a.l1.{r}.{field}"));
        }
    }
    for r in MAX_F8283_A_ROWS..=8 {
        deps.push(format!("us.f8283.a.l1.{r}.fmv"));
        deps.push(format!("us.f8283.a.l1.{r}.claimed_value"));
        deps.push(format!("us.f8283.a.l1.{r}.amount_claimed"));
    }
    deps
}

fn build_b_deps() -> Vec<String> {
    let mut deps = vec![
        "us.f8283.b.required_input".to_string(),
        "us.f8283.b.multiple_donees".to_string(),
        "us.f8283.b.multiple_unrelated_items".to_string(),
        "us.f8283.b.l2.property_type".to_string(),
        "us.f8283.b.l2.multiple_boxes".to_string(),
        "us.f8283.b.l2.certified_historic_structure".to_string(),
        "us.f8283.b.l2.nps_number".to_string(),
        "us.f8283.b.has_partial_interest".to_string(),
        "us.f8283.b.l4a".to_string(),
        "us.f8283.b.l4b.1".to_string(),
        "us.f8283.b.l4b.2".to_string(),
        "us.f8283.b.l4c.name".to_string(),
        "us.f8283.b.l4c.address".to_string(),
        "us.f8283.b.l4c.city_state_zip".to_string(),
        "us.f8283.b.l4d".to_string(),
        "us.f8283.b.l4e".to_string(),
        "us.f8283.b.l4e.cont".to_string(),
        "us.f8283.b.l5a".to_string(),
        "us.f8283.b.l5b".to_string(),
        "us.f8283.b.l5c".to_string(),
        "us.f8283.b.p3.items_override".to_string(),
        "us.f8283.b.p3.donor_signed".to_string(),
        "us.f8283.b.p3.date_signed".to_string(),
        "us.f8283.b.p4.appraiser_name".to_string(),
        "us.f8283.b.p4.title".to_string(),
        "us.f8283.b.p4.identifying_number".to_string(),
        "us.f8283.b.p4.business_address".to_string(),
        "us.f8283.b.p4.city_state_zip".to_string(),
        "us.f8283.b.p4.signed".to_string(),
        "us.f8283.b.p4.date_signed".to_string(),
        "us.f8283.b.p4.appraisal_received_on_time".to_string(),
        "us.f8283.b.p4.fee_not_percentage".to_string(),
        "us.f8283.b.p4.appraisal_attached".to_string(),
        "us.f8283.b.p4.multiple_appraisers".to_string(),
        "us.f8283.b.p5.date_received".to_string(),
        "us.f8283.b.p5.unrelated_use".to_string(),
        "us.f8283.b.p5.donee_name".to_string(),
        "us.f8283.b.p5.donee_ein".to_string(),
        "us.f8283.b.p5.donee_address".to_string(),
        "us.f8283.b.p5.donee_city_state_zip".to_string(),
        "us.f8283.b.p5.authorized_title".to_string(),
        "us.f8283.b.p5.signed".to_string(),
        "us.f8283.b.p5.date_signed".to_string(),
        "us.f8283.b.p5.impossible_explanation_attached".to_string(),
        "us.f8283.b.p5.vehicle_1098c_attached".to_string(),
        "us.f8283.b.p5.vehicle_exception_applies".to_string(),
        "us.f8283.b.vehicle_1098c_attached".to_string(),
        "us.f8283.b.vehicle_exception_applies".to_string(),
        "us.scha.charity.elects_50pct_basis".to_string(),
        "us.f8283.l0.family_passthrough".to_string(),
        "us.f8283.l0.entity_name".to_string(),
        "us.f8283.l0.entity_tin".to_string(),
    ];
    for r in 0..MAX_F8283_B_ROWS {
        for field in [
            "description",
            "condition",
            "appraised_fmv",
            "fmv",
            "date_acquired",
            "acquisition_manner",
            "basis",
            "bargain_sale_received",
            "qcc_relevant_basis",
            "amount_claimed",
            "category",
            "held_over_12_months",
            "is_tangible_personal_property",
            "is_clothing_or_household",
            "is_good_used_condition",
            "is_vehicle",
            "similar_group_id",
            "acknowledgment",
            "reasonable_cause_attached",
        ] {
            deps.push(format!("us.f8283.b.l3.{r}.{field}"));
        }
    }
    for r in MAX_F8283_B_ROWS..=6 {
        deps.push(format!("us.f8283.b.l3.{r}.appraised_fmv"));
        deps.push(format!("us.f8283.b.l3.{r}.fmv"));
        deps.push(format!("us.f8283.b.l3.{r}.description"));
    }
    deps
}

fn evaluate_section_a(c: &EvalContext, emit_diagnostics: bool) -> Vec<F8283ARowEval> {
    let t = &Phase3Params::load().f8283;
    let mut rows = Vec::with_capacity(MAX_F8283_A_ROWS);
    let mut group_meta = Vec::with_capacity(MAX_F8283_A_ROWS);

    for r in 0..MAX_F8283_A_ROWS {
        let active = is_a_row_active(c, r);
        let raw_fmv = row_raw_fmv(c, r).non_negative();
        let basis = c
            .get_money(&format!("us.f8283.a.l1.{r}.basis"))
            .non_negative();
        let prop_type = c
            .get_str(&format!("us.f8283.a.l1.{r}.property_type"))
            .unwrap_or("");
        let is_vehicle =
            c.get_bool(&format!("us.f8283.a.l1.{r}.is_vehicle")) || prop_type == "vehicle";
        let date_contributed_val = c.get(&format!("us.f8283.a.l1.{r}.date_contributed"));
        let date_contributed = value_as_string(date_contributed_val).unwrap_or_default();
        let date_acquired =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.date_acquired"))).unwrap_or_default();
        let is_publicly_traded_security = c
            .get_bool(&format!("us.f8283.a.l1.{r}.is_publicly_traded_security"))
            || matches!(prop_type, "publicly_traded_security" | "security");
        let is_clothing_or_household = c
            .get_bool(&format!("us.f8283.a.l1.{r}.is_clothing_or_household"))
            || matches!(prop_type, "clothing_household" | "clothing" | "household");
        let is_good_used_condition = !matches!(
            c.get(&format!("us.f8283.a.l1.{r}.is_good_used_condition")),
            Value::Bool(false)
        ) && !matches!(
            c.get(&format!("us.f8283.a.l1.{r}.good_used_condition")),
            Value::Bool(false)
        );
        let default_cat = if is_publicly_traded_security {
            "capital_gain_first"
        } else {
            "ordinary_first"
        };
        let category = c
            .get_str(&format!("us.f8283.a.l1.{r}.category"))
            .unwrap_or(default_cat)
            .to_string();
        let held_over_12_months = infer_a_held_over_12_months(
            c,
            r,
            &date_acquired,
            &date_contributed,
            is_publicly_traded_security,
            &category,
        );
        let similar_group_id =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.similar_group_id")))
                .unwrap_or_default();

        group_meta.push((
            is_publicly_traded_security,
            held_over_12_months,
            is_clothing_or_household,
            is_good_used_condition,
            similar_group_id.clone(),
            parse_date_value(date_contributed_val),
        ));

        rows.push(F8283ARowEval {
            active,
            valid_for_section_a: active,
            is_vehicle,
            basis,
            raw_fmv,
            effective_fmv: raw_fmv,
            category,
            group_fmv: raw_fmv,
            cols_efg_waived: false,
            col_e_waived: false,
            col_f_waived: false,
            col_g_waived: false,
        });
    }

    for i in 0..rows.len() {
        let gid = &group_meta[i].4;
        if rows[i].active && !gid.is_empty() {
            let sum_group: Money = rows
                .iter()
                .enumerate()
                .filter(|(j, row)| row.active && group_meta[*j].4 == *gid)
                .map(|(_, row)| row.raw_fmv)
                .sum();
            rows[i].group_fmv = sum_group;
        }
    }

    let elects_50pct_basis = c.get_bool("us.scha.charity.elects_50pct_basis");

    for (r, row) in rows.iter_mut().enumerate() {
        if !row.active {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            continue;
        }
        let (is_sec, held_12, is_ch, good_cond, _, contrib_date) = &group_meta[r];
        let fmv_id = format!("us.f8283.a.l1.{r}.fmv");

        if let Some(d) = contrib_date
            && d.year != TAX_YEAR
        {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_error(
                    "Form 8283 Section A contribution date must be within tax year 2026",
                    vec![format!("us.f8283.a.l1.{r}.date_contributed")],
                    Some(CITE_A.into()),
                );
            }
            continue;
        }

        if *is_ch && !*good_cond {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                if row.raw_fmv <= t.form8283 {
                    if row.raw_fmv > Money::ZERO {
                        c.emit_error(
                            "Clothing and household items must be in good used condition or better to be deductible",
                            vec![fmv_id],
                            Some(CITE_COND.into()),
                        );
                    }
                } else {
                    c.emit_unsupported(
                        "Single clothing or household item over $500 not in good used condition must be reported on Form 8283 Section B with qualified appraisal",
                        vec![fmv_id],
                        Some(CITE_COND.into()),
                    );
                }
            }
            continue;
        }

        // Qualified vehicle > $500 on Section A (requires Form 1098-C and gross-proceeds limit)
        let mut vehicle_section_a_exempt = false;
        if row.is_vehicle && row.raw_fmv > t.form8283 {
            match c
                .get(&format!("us.f8283.a.l1.{r}.vehicle_1098c_attached"))
                .as_bool()
            {
                Some(false) => {
                    row.effective_fmv = Money::ZERO;
                    row.valid_for_section_a = false;
                    if emit_diagnostics {
                        c.emit_error(
                            "Qualified vehicle contribution over $500 requires Copy B of Form 1098-C or qualifying written acknowledgment",
                            vec![format!("us.f8283.a.l1.{r}.vehicle_1098c_attached")],
                            Some(CITE_VEH.into()),
                        );
                    }
                    continue;
                }
                None => {
                    row.effective_fmv = Money::ZERO;
                    row.valid_for_section_a = false;
                    if emit_diagnostics {
                        c.emit_unsupported(
                            "Form 1098-C written acknowledgment verification required for qualified vehicle over $500",
                            vec![fmv_id],
                            Some(CITE_VEH.into()),
                        );
                    }
                    continue;
                }
                Some(true) => {
                    if c.get_bool(&format!("us.f8283.a.l1.{r}.vehicle_gross_proceeds_limited")) {
                        vehicle_section_a_exempt = true;
                    } else {
                        row.effective_fmv = Money::ZERO;
                        row.valid_for_section_a = false;
                        if emit_diagnostics {
                            c.emit_unsupported(
                                "Vehicle over $500 not limited to gross proceeds requires Section B Form 1098-C Exceptions 1/2",
                                vec![format!("us.f8283.a.l1.{r}.vehicle_gross_proceeds_limited")],
                                Some(CITE_VEH.into()),
                            );
                        }
                        continue;
                    }
                }
            }
        }

        // Section B boundary (> $5,000 non-exempt item or similar-item group)
        if requires_f8283_section_b_by_value(
            *is_sec,
            vehicle_section_a_exempt,
            row.group_fmv.cents(),
            t.appraisal.cents(),
        ) {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Section B and qualified appraisal required for noncash item or similar-item group over $5,000",
                    vec![fmv_id],
                    Some(CITE_B.into()),
                );
            }
            continue;
        }

        if row.category == "ordinary_other" {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Noncash contributions to 30%-limit organizations (ordinary_other) require special valuation/allocation rules",
                    vec![format!("us.f8283.a.l1.{r}.category")],
                    Some(CITE_A.into()),
                );
            }
            continue;
        }

        let explicit_no_ack = matches!(
            c.get(&format!("us.f8283.a.l1.{r}.acknowledgment")),
            Value::Bool(false)
        ) || matches!(
            c.get(&format!("us.f8283.a.l1.{r}.has_acknowledgment")),
            Value::Bool(false)
        );
        if row.raw_fmv >= t.acknowledgment && explicit_no_ack {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_error(
                    "Noncash contribution of $250 or more requires a contemporaneous written acknowledgment",
                    vec![format!("us.f8283.a.l1.{r}.acknowledgment")],
                    Some(CITE_CWA.into()),
                );
            }
            continue;
        }

        // Basis cap for short-term, ordinary_first, or 50% basis election (when basis provided)
        row.effective_fmv = Money::from_cents(compute_f8283_section_a_effective_fmv(
            row.raw_fmv.cents(),
            row.basis.cents(),
            *held_12,
            row.category == "ordinary_first",
            row.category == "capital_gain_first",
            elects_50pct_basis,
        ));

        let waivers = compute_f8283_section_a_waivers(
            row.group_fmv.cents(),
            t.form8283.cents(),
            *is_sec,
            *held_12,
            elects_50pct_basis,
        );
        row.cols_efg_waived = waivers.cols_efg_waived;
        row.col_e_waived = waivers.col_e_waived;
        row.col_f_waived = waivers.col_f_waived;
        row.col_g_waived = waivers.col_g_waived;
    }

    rows
}

fn evaluate_section_b(c: &EvalContext, emit_diagnostics: bool) -> F8283BEval {
    let t = &Phase3Params::load().f8283;
    let prop_type = c.get_str("us.f8283.b.l2.property_type").unwrap_or("");
    let certified_historic = c.get_bool("us.f8283.b.l2.certified_historic_structure");

    let mut rows = Vec::with_capacity(MAX_F8283_B_ROWS);
    let mut any_row_active = false;
    let mut p3_items_list = Vec::new();
    let mut p3_required = false;
    let mut total_raw_fmv = Money::ZERO;

    for r in 0..MAX_F8283_B_ROWS {
        let active = is_b_row_active(c, r);
        if active {
            any_row_active = true;
        }
        let appraised_fmv = row_b_appraised_fmv(c, r).non_negative();
        let basis = c
            .get_money(&format!("us.f8283.b.l3.{r}.basis"))
            .non_negative();
        let description =
            value_as_string(c.get(&format!("us.f8283.b.l3.{r}.description"))).unwrap_or_default();
        let category = c
            .get_str(&format!("us.f8283.b.l3.{r}.category"))
            .unwrap_or("capital_gain_first")
            .to_string();

        if active {
            total_raw_fmv += appraised_fmv;
            if appraised_fmv > Money::ZERO && appraised_fmv <= t.form8283 {
                p3_required = true;
                let letter = (b'A' + (r as u8)) as char;
                if description.is_empty() {
                    p3_items_list.push(format!("Property {letter}"));
                } else {
                    p3_items_list.push(format!("Property {letter}: {description}"));
                }
            }
        }
        rows.push(F8283BRowEval {
            active,
            appraised_fmv,
            basis,
            category,
            deductible_claim: Money::ZERO,
        });
    }

    let section_b_active =
        any_row_active || !prop_type.is_empty() || c.get_bool("us.f8283.b.required_input");
    let valid_box = PROPERTY_TYPES_B.contains(&prop_type);
    let p3_items = if p3_required {
        value_as_string(c.get("us.f8283.b.p3.items_override"))
            .unwrap_or_else(|| p3_items_list.join("; "))
    } else {
        String::new()
    };

    if !section_b_active {
        return F8283BEval {
            active: false,
            p3_required: false,
            p3_items,
            rows,
        };
    }

    let mut blocked = false;
    for r in MAX_F8283_B_ROWS..=6 {
        for field in ["appraised_fmv", "fmv", "description"] {
            let id = format!("us.f8283.b.l3.{r}.{field}");
            if !c.get(&id).is_absent() {
                blocked = true;
                if emit_diagnostics {
                    c.emit_unsupported(
                        "Form 8283 Section B supports at most 4 rows (indices 0..=3) per form",
                        vec![id],
                        Some(CITE_B.into()),
                    );
                }
            }
        }
    }

    for r in 0..MAX_F8283_B_ROWS {
        for field in [
            "appraised_fmv",
            "fmv",
            "basis",
            "bargain_sale_received",
            "amount_claimed",
        ] {
            let id = format!("us.f8283.b.l3.{r}.{field}");
            let v = c.get(&id);
            if !v.is_absent() && v.as_money().is_none_or(Money::is_negative) {
                blocked = true;
                if emit_diagnostics {
                    c.emit_error(
                        "Form 8283 Section B amounts must be nonnegative money",
                        vec![id],
                        Some(CITE_B.into()),
                    );
                }
            }
        }
    }

    if c.get_bool("us.f8283.b.l2.multiple_boxes") {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Only one property type box may be checked per Form 8283 Section B (Line 2)",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if certified_historic && prop_type != "b" {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Line 2 box b(1) certified historic structure may only be checked with box b",
                vec!["us.f8283.b.l2.certified_historic_structure".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if !valid_box {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Select a valid property type box (a through l) on Form 8283 Section B Line 2",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(CITE_B.into()),
            );
        }
    }

    if prop_type == "b" || certified_historic {
        if emit_diagnostics {
            c.emit_unsupported(
                "Qualified conservation contributions (Form 8283 Section B Line 2 box b / b(1)) are outside TY2026 core scope",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(CITE_B.into()),
            );
        }
        return F8283BEval {
            active: true,
            p3_required,
            p3_items,
            rows,
        };
    }
    if prop_type == "h" {
        if emit_diagnostics {
            c.emit_unsupported(
                "Intellectual property contributions (Form 8283 Section B Line 2 box h / Form 8899) are unsupported",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(CITE_B.into()),
            );
        }
        return F8283BEval {
            active: true,
            p3_required,
            p3_items,
            rows,
        };
    }

    if c.get_bool("us.f8283.b.multiple_donees") || c.get_bool("us.f8283.b.multiple_unrelated_items")
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Separate Form 8283 Section B forms for multiple donees or multiple unrelated items are unsupported",
                vec!["us.f8283.b.multiple_donees".into()],
                Some(CITE_B.into()),
            );
        }
    }
    let partial_interest = c.get_bool("us.f8283.b.has_partial_interest")
        || !value_as_string(c.get("us.f8283.b.l4a"))
            .unwrap_or_default()
            .is_empty()
        || c.get_bool("us.f8283.b.l5a")
        || c.get_bool("us.f8283.b.l5b")
        || c.get_bool("us.f8283.b.l5c");
    if partial_interest {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Form 8283 Section B Part II partial-interest and restricted-use contributions are unsupported",
                vec!["us.f8283.b.l4a".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if c.get_bool("us.f8283.b.p4.multiple_appraisers") {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Form 8283 Section B contributions with multiple appraisers require separate Part IV declarations",
                vec!["us.f8283.b.p4.multiple_appraisers".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if c.get_bool("us.f8283.b.p5.impossible_explanation_attached") {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Impossible-to-obtain donee signature explanation statements require manual review",
                vec!["us.f8283.b.p5.impossible_explanation_attached".into()],
                Some(CITE_B.into()),
            );
        }
    }

    for id in [
        "us.f8283.b.p4.appraiser_name",
        "us.f8283.b.p4.title",
        "us.f8283.b.p4.identifying_number",
        "us.f8283.b.p4.business_address",
        "us.f8283.b.p4.city_state_zip",
        "us.f8283.b.p5.donee_name",
        "us.f8283.b.p5.donee_ein",
        "us.f8283.b.p5.donee_address",
        "us.f8283.b.p5.donee_city_state_zip",
        "us.f8283.b.p5.authorized_title",
    ] {
        if let Value::Text(s) | Value::Enum(s) = c.get(id)
            && (s.trim().is_empty() || is_nonresponsive_text(s))
        {
            blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Blank or nonresponsive entry ('available upon request') is not allowed on Form 8283 Section B",
                    vec![id.into()],
                    Some(CITE_B.into()),
                );
            }
        }
    }

    // Part IV Appraiser Declaration gates
    if !matches!(c.get("us.f8283.b.p4.signed"), Value::Bool(true)) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Qualified appraiser signature in Form 8283 Section B Part IV is required",
                vec!["us.f8283.b.p4.signed".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if matches!(
        c.get("us.f8283.b.p4.appraisal_received_on_time"),
        Value::Bool(false)
    ) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Written qualified appraisal must be received before the return due date (including extensions)",
                vec!["us.f8283.b.p4.appraisal_received_on_time".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if matches!(
        c.get("us.f8283.b.p4.fee_not_percentage"),
        Value::Bool(false)
    ) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Qualified appraisal fee cannot be based on a percentage of the appraised property value",
                vec!["us.f8283.b.p4.fee_not_percentage".into()],
                Some(CITE_B.into()),
            );
        }
    }

    let p5_date_received = parse_date_value(c.get("us.f8283.b.p5.date_received"));
    if let Some(recv_d) = p5_date_received
        && (recv_d < t.tax_year_start || recv_d > t.tax_year_end)
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Form 8283 Section B Part V date received must fall within TY2026 (2026-01-01..=2026-12-31)",
                vec!["us.f8283.b.p5.date_received".into()],
                Some(CITE_B.into()),
            );
        }
    }
    let p4_date_signed = parse_date_value(c.get("us.f8283.b.p4.date_signed"));
    if let Some(signed_d) = p4_date_signed {
        if signed_d > t.return_due_date {
            blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Qualified appraiser signing date cannot be after the return due date (2027-04-15)",
                    vec!["us.f8283.b.p4.date_signed".into()],
                    Some(CITE_B.into()),
                );
            }
        }
        if let Some(recv_d) = p5_date_received
            && is_f8283_appraisal_too_early(
                recv_d.year,
                recv_d.month,
                recv_d.day,
                signed_d.year,
                signed_d.month,
                signed_d.day,
                t.earliest_appraisal_days_before,
            )
        {
            blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Qualified appraisal valuation/signing date cannot be earlier than 60 days before the contribution date",
                    vec!["us.f8283.b.p4.date_signed".into()],
                    Some(CITE_B.into()),
                );
            }
        }
    }

    if !c.get_bool("us.f8283.b.p5.impossible_explanation_attached")
        && !matches!(c.get("us.f8283.b.p5.signed"), Value::Bool(true))
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Authorized donee acknowledgment signature in Form 8283 Section B Part V is required",
                vec!["us.f8283.b.p5.signed".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if p3_required && !matches!(c.get("us.f8283.b.p3.donor_signed"), Value::Bool(true)) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Taxpayer signature in Form 8283 Section B Part III is required for any item appraised at $500 or less",
                vec!["us.f8283.b.p3.donor_signed".into()],
                Some(CITE_B.into()),
            );
        }
    }

    let appraisal_attached = c.get_bool("us.f8283.b.p4.appraisal_attached");
    if (prop_type == "a" || (prop_type == "c" && total_raw_fmv >= t.art_appraisal_attach))
        && !appraisal_attached
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Art contributions of $20,000 or more require attaching a complete signed copy of the qualified appraisal",
                vec!["us.f8283.b.p4.appraisal_attached".into()],
                Some(CITE_B.into()),
            );
        }
    }
    if total_raw_fmv > t.general_appraisal_attach && !appraisal_attached {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Noncash charitable deductions over $500,000 require attaching a complete signed copy of the qualified appraisal",
                vec!["us.f8283.b.p4.appraisal_attached".into()],
                Some(CITE_B.into()),
            );
        }
    }

    // Qualified vehicle Form 1098-C checks (support both p5.* and legacy b.* keys)
    let any_vehicle = prop_type == "i"
        || (0..MAX_F8283_B_ROWS)
            .any(|r| rows[r].active && c.get_bool(&format!("us.f8283.b.l3.{r}.is_vehicle")));
    if any_vehicle && total_raw_fmv > t.form8283 {
        let attached = c
            .get("us.f8283.b.p5.vehicle_1098c_attached")
            .as_bool()
            .or_else(|| c.get("us.f8283.b.vehicle_1098c_attached").as_bool());
        match attached {
            Some(false) => {
                blocked = true;
                if emit_diagnostics {
                    c.emit_error(
                        "Qualified vehicle contribution over $500 requires Copy B of Form 1098-C or qualifying written acknowledgment",
                        vec!["us.f8283.b.p5.vehicle_1098c_attached".into()],
                        Some(CITE_VEH.into()),
                    );
                }
            }
            None => {
                blocked = true;
                if emit_diagnostics {
                    c.emit_unsupported(
                        "Form 1098-C written acknowledgment verification is required for qualified vehicle over $500",
                        vec!["us.f8283.b.p5.vehicle_1098c_attached".into()],
                        Some(CITE_VEH.into()),
                    );
                }
            }
            Some(true) if total_raw_fmv > t.appraisal => {
                let exc = c
                    .get("us.f8283.b.p5.vehicle_exception_applies")
                    .as_bool()
                    .or_else(|| c.get("us.f8283.b.vehicle_exception_applies").as_bool());
                match exc {
                    Some(false) => {
                        blocked = true;
                        if emit_diagnostics {
                            c.emit_error(
                                "Vehicle over $5,000 without Form 1098-C Exception 1 or 2 is limited to gross proceeds and must be reported in Section A",
                                vec!["us.f8283.b.p5.vehicle_exception_applies".into()],
                                Some(CITE_VEH.into()),
                            );
                        }
                    }
                    None => {
                        blocked = true;
                        if emit_diagnostics {
                            c.emit_unsupported(
                                "Vehicle over $5,000 on Section B requires Form 1098-C Exception 1 or 2 verification",
                                vec!["us.f8283.b.p5.vehicle_exception_applies".into()],
                                Some(CITE_VEH.into()),
                            );
                        }
                    }
                    Some(true) => {}
                }
            }
            Some(true) => {}
        }
    }

    let elects_50pct_basis = c.get_bool("us.scha.charity.elects_50pct_basis");
    let unrelated_use = c.get_bool("us.f8283.b.p5.unrelated_use");

    for (r, row) in rows.iter_mut().enumerate() {
        if !row.active {
            continue;
        }
        let prefix = format!("us.f8283.b.l3.{r}");
        let mut row_blocked = blocked;

        for text_suffix in ["description", "condition", "date_acquired"] {
            if let Value::Text(s) | Value::Enum(s) = c.get(&format!("{prefix}.{text_suffix}"))
                && (s.trim().is_empty() || is_nonresponsive_text(s))
            {
                row_blocked = true;
                if emit_diagnostics {
                    c.emit_error(
                        "Blank or nonresponsive entry ('available upon request') is not allowed on Form 8283 Section B Line 3",
                        vec![format!("{prefix}.{text_suffix}")],
                        Some(CITE_B.into()),
                    );
                }
            }
        }

        if c.get_money(&format!("{prefix}.bargain_sale_received")) > Money::ZERO {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Form 8283 Section B bargain sale contributions (Line 3 Column g) are unsupported",
                    vec![format!("{prefix}.bargain_sale_received")],
                    Some(CITE_B.into()),
                );
            }
        }
        if !c
            .get_money(&format!("{prefix}.qcc_relevant_basis"))
            .is_zero()
        {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Qualified conservation contribution relevant basis (Line 3 Column h) is unsupported",
                    vec![format!("{prefix}.qcc_relevant_basis")],
                    Some(CITE_B.into()),
                );
            }
        }
        if !c.get(&format!("{prefix}.amount_claimed")).is_absent() {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Pass-through entity amount claimed (Form 8283 Section B Line 3 Column i) is unsupported",
                    vec![format!("{prefix}.amount_claimed")],
                    Some(CITE_B.into()),
                );
            }
        }
        if row.category == "ordinary_other" {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Noncash contributions to 30%-limit organizations (ordinary_other) are unsupported",
                    vec![format!("{prefix}.category")],
                    Some(CITE_B.into()),
                );
            }
        }
        if c.get_bool(&format!("{prefix}.reasonable_cause_attached")) {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Reasonable-cause statements for omitted Section B Line 3 columns require manual review",
                    vec![format!("{prefix}.reasonable_cause_attached")],
                    Some(CITE_B.into()),
                );
            }
        }

        let is_ch = c
            .get(&format!("{prefix}.is_clothing_or_household"))
            .as_bool()
            .unwrap_or(prop_type == "j");
        let good_cond = !matches!(
            c.get(&format!("{prefix}.is_good_used_condition")),
            Value::Bool(false)
        );
        if is_ch && !good_cond {
            if row.appraised_fmv <= t.form8283 {
                row_blocked = true;
                if emit_diagnostics && row.appraised_fmv > Money::ZERO {
                    c.emit_error(
                        "Clothing and household items <= $500 must be in good used condition or better",
                        vec![format!("{prefix}.appraised_fmv")],
                        Some(CITE_COND.into()),
                    );
                }
            } else if !appraisal_attached {
                row_blocked = true;
                if emit_diagnostics {
                    c.emit_unsupported(
                        "Single clothing or household item over $500 not in good used condition requires attaching a qualified appraisal",
                        vec!["us.f8283.b.p4.appraisal_attached".into()],
                        Some(CITE_COND.into()),
                    );
                }
            }
        }

        if row.appraised_fmv >= t.acknowledgment
            && matches!(
                c.get(&format!("{prefix}.acknowledgment")),
                Value::Bool(false)
            )
        {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Noncash contribution of $250 or more requires a contemporaneous written acknowledgment",
                    vec![format!("{prefix}.acknowledgment")],
                    Some(CITE_CWA.into()),
                );
            }
        }

        let is_tangible = infer_b_tangible_personal_property(c, r, prop_type);
        if is_tangible
            && unrelated_use
            && (row.basis == Money::ZERO || c.get(&format!("{prefix}.basis")).is_absent())
        {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Unrelated-use tangible personal property requires donor cost or adjusted basis",
                    vec![format!("{prefix}.basis")],
                    Some(CITE_B.into()),
                );
            }
        }

        if !row_blocked {
            let date_acquired =
                value_as_string(c.get(&format!("{prefix}.date_acquired"))).unwrap_or_default();
            let held_over_12 =
                infer_b_held_over_12_months(c, r, &date_acquired, p5_date_received, &row.category);
            row.deductible_claim = Money::from_cents(compute_f8283_section_b_deductible_claim(
                row.appraised_fmv.cents(),
                row.basis.cents(),
                held_over_12,
                row.category == "ordinary_first",
                row.category == "capital_gain_first",
                is_tangible,
                unrelated_use,
                elects_50pct_basis,
            ));
        }
    }

    F8283BEval {
        active: true,
        p3_required,
        p3_items,
        rows,
    }
}

/// Registers Form 8283 Section A & Section B rules and diagnostics.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let a_deps_owned = build_a_deps();
    let b_deps_owned = build_b_deps();
    for dep in a_deps_owned.iter().chain(b_deps_owned.iter()) {
        if !dep.starts_with("us.scha.") {
            g.register_input(dep, dep);
        }
    }
    let a_deps: Vec<&str> = a_deps_owned.iter().map(String::as_str).collect();
    let b_deps: Vec<&str> = b_deps_owned.iter().map(String::as_str).collect();

    node(
        g,
        "us.f8283.inputs_valid",
        "Form 8283 Section A input validation and boundary checks",
        "Validate nonnegative basis/FMV, header flags, row boundaries, and overflow rows",
        CITE_A,
        &a_deps,
        |c| {
            let mut valid = true;
            for r in 0..MAX_F8283_A_ROWS {
                for field in ["basis", "fmv", "claimed_value", "amount_claimed"] {
                    let id = format!("us.f8283.a.l1.{r}.{field}");
                    let v = c.get(&id);
                    if !v.is_absent() && v.as_money().is_none_or(Money::is_negative) {
                        valid = false;
                        c.emit_error(
                            "Form 8283 basis and fair market value amounts must be nonnegative money",
                            vec![id],
                            Some(CITE_A.into()),
                        );
                    }
                }
            }
            if c.get_bool("us.f8283.l0.family_passthrough") {
                unsupported(c, "us.f8283.l0.family_passthrough", CITE_A);
            }
            if c.get_str("us.f8283.l0.entity_name")
                .is_some_and(|s| !s.is_empty())
            {
                unsupported(c, "us.f8283.l0.entity_name", CITE_A);
            }
            if c.get_str("us.f8283.l0.entity_tin")
                .is_some_and(|s| !s.is_empty())
            {
                unsupported(c, "us.f8283.l0.entity_tin", CITE_A);
            }
            if c.get_bool("us.f8283.l0.has_noncash_carryover")
                && !c.get_bool("us.f8283.l0.prior_8283_copies_attached")
            {
                c.emit_unsupported(
                    "Claiming a prior-year noncash carryover requires attaching a copy of the prior year Form 8283",
                    vec!["us.f8283.l0.has_noncash_carryover".into()],
                    Some(CITE_CARRY.into()),
                );
            }
            if !c.get("us.f8283.l1").is_absent()
                || !c.get("us.f8283.input.deduction").is_absent()
                || !c.get("us.f8283.input.cost").is_absent()
                || !c.get("us.f8283.input.donated").is_absent()
            {
                c.emit_unsupported(
                    "Raw Form 8283 summary inputs require Section A/B row classification (us.f8283.a.l1.* / us.f8283.b.l3.*)",
                    vec!["us.f8283.l1".into()],
                    Some(CITE_A.into()),
                );
            }
            for r in MAX_F8283_A_ROWS..=8 {
                for field in ["fmv", "claimed_value", "amount_claimed"] {
                    let id = format!("us.f8283.a.l1.{r}.{field}");
                    if !c.get(&id).is_absent() {
                        c.emit_unsupported(
                            "Form 8283 Section A supports at most 5 rows (indices 0..=4)",
                            vec![id],
                            Some(CITE_A.into()),
                        );
                    }
                }
            }
            let _ = evaluate_section_a(c, true);
            Value::Bool(valid)
        },
    )?;

    for cat in ["ordinary_first", "capital_gain_first", "capital_gain_other"] {
        money(
            g,
            &format!("us.f8283.a.category_total.{cat}"),
            "Form 8283 Section A total claimed for category",
            "Sum of valid Section A row claims matching category",
            CITE_A,
            &a_deps,
            move |c| {
                evaluate_section_a(c, false)
                    .into_iter()
                    .filter(|r| r.valid_for_section_a && r.category == cat)
                    .map(|r| r.effective_fmv)
                    .sum()
            },
        )?;
    }

    money(
        g,
        "us.f8283.a.raw_over_500_claim",
        "Form 8283 raw claimed noncash total excluding <= $500 disallowed items",
        "Sum of active Section A raw FMVs excluding <= $500 poor-condition clothing/household items",
        CITE_A,
        &a_deps,
        |c| {
            let threshold = Phase3Params::load().f8283.form8283;
            (0..MAX_F8283_A_ROWS)
                .filter(|&r| is_a_row_active(c, r))
                .map(|r| {
                    let raw = row_raw_fmv(c, r).non_negative();
                    let prop_type = c
                        .get_str(&format!("us.f8283.a.l1.{r}.property_type"))
                        .unwrap_or("");
                    let is_ch = c.get_bool(&format!("us.f8283.a.l1.{r}.is_clothing_or_household"))
                        || matches!(prop_type, "clothing_household" | "clothing" | "household");
                    let bad_cond = matches!(
                        c.get(&format!("us.f8283.a.l1.{r}.is_good_used_condition")),
                        Value::Bool(false)
                    ) || matches!(
                        c.get(&format!("us.f8283.a.l1.{r}.good_used_condition")),
                        Value::Bool(false)
                    );
                    if is_ch && bad_cond && raw <= threshold {
                        Money::ZERO
                    } else {
                        raw
                    }
                })
                .sum()
        },
    )?;

    for r in 0..MAX_F8283_A_ROWS {
        money(
            g,
            &format!("us.f8283.a.l1.{r}.col_h"),
            "Form 8283 Section A Line 1 Col (h) claimed amount",
            "Effective claimed amount before AGI limits",
            CITE_A,
            &a_deps,
            move |c| {
                let rows = evaluate_section_a(c, false);
                if rows[r].valid_for_section_a {
                    rows[r].effective_fmv
                } else {
                    Money::ZERO
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_g"),
            "Form 8283 Section A Line 1 Col (g) basis",
            "Waived if <= $500 or publicly traded security held > 12 months without 50% election",
            CITE_A,
            &a_deps,
            move |c| {
                let rows = evaluate_section_a(c, false);
                if rows[r].valid_for_section_a && !rows[r].col_g_waived {
                    Value::Money(rows[r].basis.round_dollars())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_g_waived"),
            "Form 8283 Section A Column (g) basis waiver",
            "True when <= $500 or publicly traded security held > 12 mos without 50% election",
            CITE_A,
            &a_deps,
            move |c| {
                let rows = evaluate_section_a(c, false);
                Value::Bool(rows[r].active && rows[r].col_g_waived)
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.cols_efg_waived"),
            "Form 8283 Section A Columns (e)-(g) <= $500 waiver",
            "True when item or similar-item group claimed deduction <= $500",
            CITE_A,
            &a_deps,
            move |c| {
                let rows = evaluate_section_a(c, false);
                Value::Bool(rows[r].active && rows[r].cols_efg_waived)
            },
        )?;
    }

    sum(
        g,
        "us.f8283.a.l1_total_claimed",
        "Sum of Form 8283 Section A Line 1 Col (h) claimed amounts",
        "Total valid Section A claimed noncash gifts",
        CITE_A,
        &[
            "us.f8283.a.l1.0.col_h",
            "us.f8283.a.l1.1.col_h",
            "us.f8283.a.l1.2.col_h",
            "us.f8283.a.l1.3.col_h",
            "us.f8283.a.l1.4.col_h",
        ],
    )?;

    // Section B nodes
    node(
        g,
        "us.f8283.b.inputs_valid",
        "Form 8283 Section B input validation and gates",
        "Validate Line 2 box, Part III/IV/V signatures, 1098-C vehicle rules, and appraisal attachments",
        CITE_B,
        &b_deps,
        |c| {
            let eval = evaluate_section_b(c, true);
            Value::Bool(!eval.active || eval.rows.iter().any(|r| r.deductible_claim > Money::ZERO))
        },
    )?;
    node(
        g,
        "us.f8283.b.required",
        "Form 8283 Section B required",
        "True when Section B property type or any Line 3 row 0..=3 is active",
        CITE_B,
        &b_deps,
        |c| Value::Bool(evaluate_section_b(c, false).active),
    )?;
    node(
        g,
        "us.f8283.b.p3.required",
        "Form 8283 Section B Part III Taxpayer Statement triggered",
        "True if any active Section B row has appraised_fmv <= $500",
        CITE_B,
        &b_deps,
        |c| Value::Bool(evaluate_section_b(c, false).p3_required),
    )?;
    node(
        g,
        "us.f8283.b.p3.items",
        "Form 8283 Section B Part III listed items appraised at $500 or less",
        "Auto-formatted Property <Letter>: <description> for rows <= $500",
        CITE_B,
        &b_deps,
        |c| {
            let eval = evaluate_section_b(c, false);
            if eval.p3_required && !eval.p3_items.is_empty() {
                Value::Text(eval.p3_items)
            } else {
                Value::Absent
            }
        },
    )?;

    for r in 0..MAX_F8283_B_ROWS {
        money(
            g,
            &format!("us.f8283.b.l3.{r}.deductible_claim"),
            "Form 8283 Section B Line 3 Row pre-AGI-limit deductible claim",
            "Appraised FMV or basis cap if ordinary/short-term/unrelated-use/50%-election when gates pass",
            CITE_B,
            &b_deps,
            move |c| evaluate_section_b(c, false).rows[r].deductible_claim,
        )?;
    }

    sum(
        g,
        "us.f8283.b.l3_total_claimed",
        "Total pre-AGI-limit Form 8283 Section B claimed deduction",
        "Sum of Section B Line 3 Row 0..=3 deductible_claim",
        CITE_B,
        &[
            "us.f8283.b.l3.0.deductible_claim",
            "us.f8283.b.l3.1.deductible_claim",
            "us.f8283.b.l3.2.deductible_claim",
            "us.f8283.b.l3.3.deductible_claim",
        ],
    )?;

    for cat in ["ordinary_first", "capital_gain_first", "capital_gain_other"] {
        money(
            g,
            &format!("us.f8283.b.category_total.{cat}"),
            "Form 8283 Section B total claimed for Schedule A category",
            "Sum of valid Section B row deductible claims matching category",
            CITE_B,
            &b_deps,
            move |c| {
                evaluate_section_b(c, false)
                    .rows
                    .into_iter()
                    .filter(|r| r.active && r.category == cat)
                    .map(|r| r.deductible_claim)
                    .sum()
            },
        )?;
    }

    money(
        g,
        "us.f8283.noncash_before_limits",
        "Total TY2026 noncash charitable deduction before AGI limits",
        "us.scha.ws.charity.l6 + us.scha.ws.charity.l8 + us.scha.ws.charity.l9",
        "irs.dft.f1040sa.2026, Line 12; irs.f8283.2025, p. 1 Note",
        &[
            "us.scha.ws.charity.l6",
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l9",
            "us.f8283.inputs_valid",
            "us.f8283.b.inputs_valid",
        ],
        |c| {
            let _ = (
                c.get("us.f8283.inputs_valid"),
                c.get("us.f8283.b.inputs_valid"),
            );
            c.get_money("us.scha.ws.charity.l6")
                + c.get_money("us.scha.ws.charity.l8")
                + c.get_money("us.scha.ws.charity.l9")
        },
    )?;

    node(
        g,
        "us.f8283.required",
        "Form 8283 attachment required",
        "noncash_before_limits > $500, Section B required, or prior-year noncash carryover claimed",
        "irs.i8283.2025, pp. 1, 12; irs.f8283.2025, p. 1",
        &[
            "us.f8283.noncash_before_limits",
            "us.f8283.a.raw_over_500_claim",
            "us.f8283.b.required",
            "us.f8283.l0.has_noncash_carryover",
            "us.scha.ws.charity_carryover.ordinary_first.2021.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2022.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2023.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2024.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2025.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2021.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2022.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2023.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2024.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2025.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2021.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2022.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2023.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2024.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2025.opening",
        ],
        |c| {
            let threshold = Phase3Params::load().f8283.form8283;
            let noncash_carry: Money =
                ["ordinary_first", "capital_gain_first", "capital_gain_other"]
                    .iter()
                    .flat_map(|cat| {
                        (2021..=2025).map(move |y| {
                            c.get_money(&format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"))
                        })
                    })
                    .sum();
            let req = is_f8283_required(
                c.get_money("us.f8283.noncash_before_limits").cents(),
                c.get_money("us.f8283.a.raw_over_500_claim").cents(),
                threshold.cents(),
                c.get_bool("us.f8283.b.required"),
                c.get_bool("us.f8283.l0.has_noncash_carryover"),
                noncash_carry.cents(),
            );
            Value::Bool(req)
        },
    )?;

    Ok(())
}
