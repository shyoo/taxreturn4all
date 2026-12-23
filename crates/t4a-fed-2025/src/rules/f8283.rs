//! Form 8283 (Sections A & B) — Noncash Charitable Contributions.
//! Section A: items <= $5,000 and publicly traded securities of any value.
//! Section B: appraised property or similar-item groups > $5,000, single clothing/household
//! items > $500 not in good used condition, and vehicles > $5,000 meeting Form 1098-C Exceptions 1/2.
use super::*;
use serde::Deserialize;
use std::sync::OnceLock;
use t4a_graph::Date;

const F8283: &str = "irs.f8283.2025 p.1; irs.i8283.2025 pp.1-8";
const F8283_SEC_B: &str =
    "irs.f8283.2025 pp.1-2; irs.i8283.2025 pp.2-3, 8-12; irs.p526.2025 pp.32-34";
const F8283_VEH: &str = "irs.i8283.2025 pp.6-7, 9; irs.p526.2025 pp.11-12, 33";
const F8283_COND: &str =
    "irs.i8283.2025 pp.6, 8-9; irs.p526.2025 pp.11, 33; irs.i1040sca.2025 p.11";
const F8283_CWA: &str = "irs.i8283.2025 p.11; irs.i1040sca.2025 pp.9-11; irs.p526.2025 p.30";
const F8283_CARRY: &str = "irs.i8283.2025 p.12";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct F8283ThresholdParams {
    source: String,
    acknowledgment: Money,
    form8283: Money,
    appraisal: Money,
    art_appraisal_attach: Money,
    general_appraisal_attach: Money,
    historic_easement_fee_threshold: Money,
    earliest_appraisal_days_before: i64,
    max_section_a_rows: usize,
    max_section_b_rows: usize,
    long_term_holding_months: i32,
    vin_length: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct F8283Params {
    thresholds: F8283ThresholdParams,
}

fn params() -> &'static F8283Params {
    static P: OnceLock<F8283Params> = OnceLock::new();
    P.get_or_init(|| {
        let p: F8283Params = toml::from_str(include_str!("../../f8283-params.toml"))
            .expect("validated Form 8283 parameters");
        assert!(!p.thresholds.source.is_empty());
        assert_eq!(p.thresholds.max_section_a_rows, MAX_F8283_ROWS);
        assert_eq!(p.thresholds.max_section_b_rows, MAX_F8283_B_ROWS);
        assert!(p.thresholds.historic_easement_fee_threshold > Money::ZERO);
        p
    })
}

pub(super) const MAX_F8283_ROWS: usize = 5;
pub(super) const MAX_F8283_B_ROWS: usize = 4;
const PROPERTY_TYPES_B: [&str; 12] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];

fn build_row_deps() -> Vec<String> {
    let mut deps = vec![
        "us.f8283.l0.family_passthrough".to_string(),
        "us.f8283.l0.entity_name".to_string(),
        "us.f8283.l0.entity_tin".to_string(),
        "us.f8283.l0.has_noncash_carryover".to_string(),
        "us.f8283.l0.prior_8283_copies_attached".to_string(),
        "us.f8283.input.cost".to_string(),
        "us.f8283.input.deduction".to_string(),
        "us.f8283.input.donated".to_string(),
        "us.scha.charity.elects_50pct_basis".to_string(),
    ];
    for r in 0..MAX_F8283_ROWS {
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
        ] {
            deps.push(format!("us.f8283.a.l1.{r}.{field}"));
        }
    }
    for r in MAX_F8283_ROWS..=8 {
        deps.push(format!("us.f8283.a.l1.{r}.fmv"));
        deps.push(format!("us.f8283.a.l1.{r}.claimed_value"));
        deps.push(format!("us.f8283.a.l1.{r}.amount_claimed"));
    }
    deps
}

#[derive(Clone, Debug)]
pub(super) struct F8283RowEval {
    pub active: bool,
    pub valid_for_section_a: bool,
    pub donee: String,
    pub is_vehicle: bool,
    pub padded_vin: String,
    pub description: String,
    pub date_contributed: String,
    pub date_acquired: String,
    pub acquisition_manner: String,
    pub basis: Money,
    pub raw_fmv: Money,
    pub effective_fmv: Money,
    pub fmv_method: String,
    pub category: String,
    pub is_publicly_traded_security: bool,
    pub held_over_12_months: bool,
    pub is_clothing_or_household: bool,
    pub is_good_used_condition: bool,
    pub similar_group_id: String,
    pub group_fmv: Money,
    pub cols_efg_waived: bool,
    pub col_e_waived: bool,
    pub col_f_waived: bool,
    pub col_g_waived: bool,
}

fn value_as_string(v: &Value) -> Option<String> {
    match v {
        Value::Text(s) | Value::Enum(s) if !s.is_empty() => Some(s.clone()),
        Value::Date(d) => Some(d.to_string()),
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

fn infer_held_over_12_months(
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
    if let (Some((ay, am)), Some((cy, cm, _cd))) =
        (parse_year_month(date_acquired), parse_ymd(date_contributed))
    {
        let months = (cy - ay) * 12 + (cm - am);
        return months > 12;
    }
    is_security || matches!(category, "capital_gain_first" | "capital_gain_other")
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

fn is_row_active(c: &EvalContext, r: usize) -> bool {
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
        let v = c.get(&format!("{prefix}{suffix}"));
        match v {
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

pub(super) fn evaluate_rows(c: &EvalContext, emit_diagnostics: bool) -> Vec<F8283RowEval> {
    let t = &params().thresholds;
    let form8283_threshold = t.form8283;
    let appraisal_threshold = t.appraisal;
    let ack_threshold = t.acknowledgment;
    let vin_len = t.vin_length;

    // First pass: collect raw row inputs and group FMVs by similar_group_id.
    let mut rows = Vec::with_capacity(MAX_F8283_ROWS);
    for r in 0..MAX_F8283_ROWS {
        let active = is_row_active(c, r);
        let raw_fmv = row_raw_fmv(c, r).non_negative();
        let basis = c
            .get_money(&format!("us.f8283.a.l1.{r}.basis"))
            .non_negative();
        let donee = value_as_string(c.get(&format!("us.f8283.a.l1.{r}.donee"))).unwrap_or_default();
        let prop_type = c
            .get_str(&format!("us.f8283.a.l1.{r}.property_type"))
            .unwrap_or("");
        let is_vehicle =
            c.get_bool(&format!("us.f8283.a.l1.{r}.is_vehicle")) || prop_type == "vehicle";
        let raw_vin = value_as_string(c.get(&format!("us.f8283.a.l1.{r}.vin"))).unwrap_or_default();
        let padded_vin = if is_vehicle && !raw_vin.is_empty() && raw_vin.len() < vin_len {
            format!("{raw_vin:0>width$}", width = vin_len)
        } else {
            raw_vin
        };
        let description =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.description"))).unwrap_or_default();
        let date_contributed =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.date_contributed")))
                .unwrap_or_default();
        let date_acquired =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.date_acquired"))).unwrap_or_default();
        let acquisition_manner =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.acquisition_manner")))
                .unwrap_or_default();
        let fmv_method =
            value_as_string(c.get(&format!("us.f8283.a.l1.{r}.fmv_method"))).unwrap_or_default();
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
        let held_over_12_months = infer_held_over_12_months(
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

        rows.push(F8283RowEval {
            active,
            valid_for_section_a: active,
            donee,
            is_vehicle,
            padded_vin,
            description,
            date_contributed,
            date_acquired,
            acquisition_manner,
            basis,
            raw_fmv,
            effective_fmv: raw_fmv,
            fmv_method,
            category,
            is_publicly_traded_security,
            held_over_12_months,
            is_clothing_or_household,
            is_good_used_condition,
            similar_group_id,
            group_fmv: raw_fmv,
            cols_efg_waived: false,
            col_e_waived: false,
            col_f_waived: false,
            col_g_waived: false,
        });
    }

    // Compute group_fmv across rows sharing a non-empty similar_group_id.
    for i in 0..rows.len() {
        if rows[i].active && !rows[i].similar_group_id.is_empty() {
            let gid = rows[i].similar_group_id.clone();
            let sum_group: Money = rows
                .iter()
                .filter(|row| row.active && row.similar_group_id == gid)
                .map(|row| row.raw_fmv)
                .sum();
            rows[i].group_fmv = sum_group;
        }
    }

    let elects_50pct_basis = c.get_bool("us.scha.charity.elects_50pct_basis");

    // Second pass: evaluate waivers, disallowances, and Unsupported boundaries.
    for (r, row) in rows.iter_mut().enumerate() {
        if !row.active {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            continue;
        }
        let fmv_id = format!("us.f8283.a.l1.{r}.fmv");

        // 1. Clothing & household items not in good used condition or better (§ 170(f)(16))
        if row.is_clothing_or_household && !row.is_good_used_condition {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                if row.raw_fmv <= form8283_threshold {
                    if row.raw_fmv > Money::ZERO {
                        c.emit_error(
                            "Clothing and household items must be in good used condition or better to be deductible",
                            vec![fmv_id.clone()],
                            Some(F8283_COND.into()),
                        );
                    }
                } else {
                    c.emit_unsupported(
                        "Single clothing or household item over $500 not in good used condition requires qualified appraisal and Form 8283 Section B",
                        vec![fmv_id.clone()],
                        Some(F8283_COND.into()),
                    );
                }
            }
            continue;
        }

        // 2. Qualified vehicle over $500 (Form 1098-C boundary)
        if row.is_vehicle && row.raw_fmv > form8283_threshold {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Form 1098-C written acknowledgment and gross-proceeds or exception verification required for qualified vehicle over $500",
                    vec![fmv_id.clone()],
                    Some(F8283_VEH.into()),
                );
            }
            continue;
        }

        // 3. Section B / Over $5,000 appraisal boundary (non-publicly-traded-security item or similar-item group > $5,000)
        let exempt_security = row.is_publicly_traded_security && row.held_over_12_months;
        if !exempt_security && row.group_fmv > appraisal_threshold {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Section B and qualified appraisal required for noncash item or similar-item group over $5,000",
                    vec![fmv_id.clone()],
                    Some(F8283_SEC_B.into()),
                );
            }
            continue;
        }

        // 4. Unsupported noncash category ("ordinary_other")
        if row.category == "ordinary_other" {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Noncash contributions to 30%-limit organizations (ordinary_other) require special valuation/allocation rules",
                    vec![format!("us.f8283.a.l1.{r}.category")],
                    Some(F8283.into()),
                );
            }
            continue;
        }

        // 5. Contemporaneous written acknowledgment (CWA) check for gift >= $250
        let explicit_no_ack = matches!(
            c.get(&format!("us.f8283.a.l1.{r}.acknowledgment")),
            Value::Bool(false)
        ) || matches!(
            c.get(&format!("us.f8283.a.l1.{r}.has_acknowledgment")),
            Value::Bool(false)
        );
        if row.raw_fmv >= ack_threshold && explicit_no_ack {
            row.effective_fmv = Money::ZERO;
            row.valid_for_section_a = false;
            if emit_diagnostics {
                c.emit_error(
                    "Noncash contribution of $250 or more requires a contemporaneous written acknowledgment",
                    vec![format!("us.f8283.a.l1.{r}.acknowledgment")],
                    Some(F8283_CWA.into()),
                );
            }
            continue;
        }

        // 6. Publicly traded security held <= 12 months limited to basis
        if row.is_publicly_traded_security
            && !row.held_over_12_months
            && row.basis > Money::ZERO
            && row.raw_fmv > row.basis
        {
            row.effective_fmv = row.basis;
        }

        // 7. Column waivers per Form 8283 Page 1 Note and Instructions p. 8
        row.cols_efg_waived = row.group_fmv <= form8283_threshold;
        row.col_e_waived =
            row.cols_efg_waived || (row.is_publicly_traded_security && !row.held_over_12_months);
        row.col_f_waived = row.cols_efg_waived;
        row.col_g_waived = row.cols_efg_waived
            || (row.is_publicly_traded_security && row.held_over_12_months && !elects_50pct_basis);
    }

    rows
}

pub(super) fn f8283_category_sum(c: &EvalContext, category: &str) -> Money {
    evaluate_rows(c, false)
        .into_iter()
        .filter(|r| r.valid_for_section_a && r.category == category)
        .map(|r| r.effective_fmv)
        .sum()
}

pub(super) fn register(g: &mut Graph) -> Result<(), GraphError> {
    let row_deps_owned = build_row_deps();
    let row_deps: Vec<&str> = row_deps_owned.iter().map(String::as_str).collect();
    let row_deps = row_deps.as_slice();

    node(
        g,
        "us.f8283.inputs_valid",
        "Form 8283 Section A input validation and boundary checks",
        "validate nonnegative basis/FMV, header flags, row boundaries, and overflow rows",
        F8283,
        row_deps,
        |c| {
            let mut valid = true;
            for r in 0..MAX_F8283_ROWS {
                for field in ["basis", "fmv", "claimed_value", "amount_claimed"] {
                    let id = format!("us.f8283.a.l1.{r}.{field}");
                    let value = c.get(&id);
                    if !value.is_absent() && value.as_money().is_none_or(Money::is_negative) {
                        valid = false;
                        c.emit_error(
                            "Form 8283 basis and fair market value amounts must be nonnegative money",
                            vec![id],
                            Some(F8283.into()),
                        );
                    }
                }
            }
            if c.get_bool("us.f8283.l0.family_passthrough") {
                c.emit_unsupported(
                    "Family pass-through entity Form 8283 contributions are unsupported",
                    vec!["us.f8283.l0.family_passthrough".into()],
                    Some(F8283.into()),
                );
            }
            if c.get_str("us.f8283.l0.entity_name")
                .is_some_and(|s| !s.is_empty())
            {
                c.emit_unsupported(
                    "Pass-through entity Form 8283 contributions are unsupported",
                    vec!["us.f8283.l0.entity_name".into()],
                    Some(F8283.into()),
                );
            }
            if c.get_str("us.f8283.l0.entity_tin")
                .is_some_and(|s| !s.is_empty())
            {
                c.emit_unsupported(
                    "Pass-through entity Form 8283 contributions are unsupported",
                    vec!["us.f8283.l0.entity_tin".into()],
                    Some(F8283.into()),
                );
            }
            if c.get_bool("us.f8283.l0.has_noncash_carryover")
                && !c.get_bool("us.f8283.l0.prior_8283_copies_attached")
            {
                c.emit_unsupported(
                    "Claiming a prior-year noncash carryover requires attaching a copy of the prior year Form 8283",
                    vec!["us.f8283.l0.has_noncash_carryover".into()],
                    Some(F8283_CARRY.into()),
                );
            }
            if !c.get("us.f8283.input.deduction").is_absent()
                || !c.get("us.f8283.input.cost").is_absent()
                || !c.get("us.f8283.input.donated").is_absent()
            {
                c.emit_unsupported(
                    "Raw Form 8283 ATS summary inputs require Section A row classification and AGI routing",
                    vec!["us.f8283".into()],
                    Some(F8283.into()),
                );
            }
            // Check if any row index >= 5 is supplied.
            for r in MAX_F8283_ROWS..=8 {
                for field in ["fmv", "claimed_value", "amount_claimed"] {
                    let id = format!("us.f8283.a.l1.{r}.{field}");
                    if !c.get(&id).is_absent() {
                        c.emit_unsupported(
                            "Form 8283 Section A supports at most 5 rows (indices 0..=4)",
                            vec![id],
                            Some(F8283.into()),
                        );
                    }
                }
            }
            let _ = evaluate_rows(c, true);
            Value::Bool(valid)
        },
    )?;

    for cat in ["ordinary_first", "capital_gain_first", "capital_gain_other"] {
        money(
            g,
            &format!("us.f8283.a.category_total.{cat}"),
            "Form 8283 Section A total claimed for category",
            "sum of valid Section A row claims matching category",
            F8283,
            row_deps,
            move |c| f8283_category_sum(c, cat),
        )?;
    }

    money(
        g,
        "us.f8283.a.raw_over_500_claim",
        "Form 8283 raw claimed noncash total excluding <= $500 disallowed items",
        "sum of active row raw FMVs excluding <= $500 poor-condition clothing/household items",
        F8283,
        row_deps,
        |c| {
            let threshold = Money::from_dollars(500);
            (0..MAX_F8283_ROWS)
                .filter(|&r| is_row_active(c, r))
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

    money(
        g,
        "us.f8283.noncash_before_limits",
        "Total TY2025 noncash deduction before AGI percentage limits",
        "us.scha.ws.charity.l6 + us.scha.ws.charity.l8 + us.scha.ws.charity.l9",
        "irs.i1040sca.2025 p.10; irs.f8283.2025 p.1 Note",
        &[
            "us.scha.ws.charity.l6",
            "us.scha.ws.charity.l8",
            "us.scha.ws.charity.l9",
            "us.f8283.inputs_valid",
            "us.f8283.b.inputs_valid",
        ],
        |c| {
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
        "irs.i1040sca.2025 p.10; irs.i8283.2025 pp.1, 12; irs.f8283.2025 p.1",
        &[
            "us.f8283.noncash_before_limits",
            "us.f8283.a.raw_over_500_claim",
            "us.f8283.b.required",
            "us.f8283.l0.has_noncash_carryover",
            "us.scha.ws.charity_carryover.ordinary_first.2020.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2021.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2022.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2023.opening",
            "us.scha.ws.charity_carryover.ordinary_first.2024.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2020.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2021.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2022.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2023.opening",
            "us.scha.ws.charity_carryover.capital_gain_first.2024.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2020.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2021.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2022.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2023.opening",
            "us.scha.ws.charity_carryover.capital_gain_other.2024.opening",
        ],
        |c| {
            let threshold = params().thresholds.form8283;
            let noncash_carry: Money =
                ["ordinary_first", "capital_gain_first", "capital_gain_other"]
                    .iter()
                    .flat_map(|cat| {
                        (2020..=2024).map(move |y| {
                            c.get_money(&format!("us.scha.ws.charity_carryover.{cat}.{y}.opening"))
                        })
                    })
                    .sum();
            let req = c.get_money("us.f8283.noncash_before_limits") > threshold
                || c.get_money("us.f8283.a.raw_over_500_claim") > threshold
                || c.get_bool("us.f8283.b.required")
                || c.get_bool("us.f8283.l0.has_noncash_carryover")
                || noncash_carry > Money::ZERO;
            Value::Bool(req)
        },
    )?;

    node(
        g,
        "us.f8283.a.row_count",
        "Count of Form 8283 Section A Line 1 items/groups reported",
        "count of active valid Section A rows 0..=4 when Form 8283 is required",
        "irs.f8283.2025 p.1; irs.i8283.2025 p.2",
        row_deps,
        |c| {
            let rows = evaluate_rows(c, false);
            let total_claimed: Money = rows
                .iter()
                .filter(|r| r.valid_for_section_a)
                .map(|r| r.effective_fmv)
                .sum();
            let count = if total_claimed > Money::from_dollars(500)
                || c.get_bool("us.f8283.l0.has_noncash_carryover")
            {
                rows.iter().filter(|r| r.valid_for_section_a).count() as i64
            } else {
                0
            };
            Value::Integer(count)
        },
    )?;

    node(
        g,
        "us.f8283.a.has_overflow_statement",
        "Continuation statement needed beyond Form 8283 Page 1 rows A..D",
        "true when 5th Section A row (r == 4) is active",
        "irs.f8283.2025 p.1; irs.i8283.2025 p.2",
        row_deps,
        |c| {
            let rows = evaluate_rows(c, false);
            let overflow = rows.get(4).is_some_and(|r| r.active);
            if overflow {
                c.emit_unsupported(
                    "Form 8283 Section A 5th row (r = 4) requires an attached continuation statement for PDF export",
                    vec!["us.f8283.a.l1.4.fmv".into()],
                    Some("irs.f8283.2025 p.1; irs.i8283.2025 p.2".into()),
                );
            }
            Value::Bool(overflow)
        },
    )?;

    for r in 0..MAX_F8283_ROWS {
        node(
            g,
            &format!("us.f8283.a.l1.{r}.cols_efg_waived"),
            "Form 8283 Section A Columns (e)-(g) <= $500 waiver",
            "true when item or similar-item group claimed deduction <= $500",
            "irs.f8283.2025 p.1 Note; irs.i8283.2025 p.8",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                Value::Bool(rows[r].active && rows[r].cols_efg_waived)
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_g_waived"),
            "Form 8283 Section A Column (g) basis waiver",
            "true when <= $500 or publicly traded security held > 12 months without 50% election",
            "irs.f8283.2025 p.1 Note; irs.i8283.2025 p.8",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                Value::Bool(rows[r].active && rows[r].col_g_waived)
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_a"),
            "Form 8283 Section A Col (a) donee organization",
            "passthrough donee when Section A row is active",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a && !rows[r].donee.is_empty() {
                    Value::Text(rows[r].donee.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_b_vehicle"),
            "Form 8283 Section A Col (b) vehicle checkbox",
            "passthrough is_vehicle when Section A row is active",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                Value::Bool(rows[r].valid_for_section_a && rows[r].is_vehicle)
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_b_vin"),
            "Form 8283 Section A Col (b) 17-character VIN",
            "left-padded 17-char VIN when is_vehicle is true",
            "irs.i8283.2025 p.7",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a
                    && rows[r].is_vehicle
                    && !rows[r].padded_vin.is_empty()
                {
                    Value::Text(rows[r].padded_vin.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_c"),
            "Form 8283 Section A Col (c) description and condition",
            "passthrough description when Section A row is active",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a && !rows[r].description.is_empty() {
                    Value::Text(rows[r].description.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_d"),
            "Form 8283 Section A Col (d) date contributed",
            "passthrough date_contributed when Section A row is active",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a && !rows[r].date_contributed.is_empty() {
                    Value::Text(rows[r].date_contributed.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_e"),
            "Form 8283 Section A Col (e) date acquired",
            "waived if <= $500 or security held <= 12 mos; else date_acquired",
            "irs.f8283.2025 p.1 Note; irs.i8283.2025 p.8",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a
                    && !rows[r].col_e_waived
                    && !rows[r].date_acquired.is_empty()
                {
                    Value::Text(rows[r].date_acquired.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_f"),
            "Form 8283 Section A Col (f) how acquired",
            "waived if <= $500; else acquisition_manner",
            "irs.f8283.2025 p.1 Note; irs.i8283.2025 p.8",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a
                    && !rows[r].col_f_waived
                    && !rows[r].acquisition_manner.is_empty()
                {
                    Value::Text(rows[r].acquisition_manner.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_g"),
            "Form 8283 Section A Col (g) donor cost or adjusted basis",
            "waived if <= $500 or publicly traded security held > 12 mos; else basis",
            "irs.f8283.2025 p.1 Note; irs.i8283.2025 p.8",
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a && !rows[r].col_g_waived {
                    Value::Money(rows[r].basis.round_dollars())
                } else {
                    Value::Absent
                }
            },
        )?;
        money(
            g,
            &format!("us.f8283.a.l1.{r}.col_h"),
            "Form 8283 Section A Col (h) fair market value / claimed amount",
            "effective claimed amount before AGI limits",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a {
                    rows[r].effective_fmv
                } else {
                    Money::ZERO
                }
            },
        )?;
        node(
            g,
            &format!("us.f8283.a.l1.{r}.col_i"),
            "Form 8283 Section A Col (i) method used to determine FMV",
            "passthrough fmv_method when Section A row is active",
            F8283,
            row_deps,
            move |c| {
                let rows = evaluate_rows(c, false);
                if rows[r].valid_for_section_a && !rows[r].fmv_method.is_empty() {
                    Value::Text(rows[r].fmv_method.clone())
                } else {
                    Value::Absent
                }
            },
        )?;
    }

    money(
        g,
        "us.f8283.a.l1_total_claimed",
        "Sum of Form 8283 Section A Line 1 Col (h) claimed amounts",
        "sum of valid Section A row claimed amounts",
        F8283,
        &[
            "us.f8283.a.l1.0.col_h",
            "us.f8283.a.l1.1.col_h",
            "us.f8283.a.l1.2.col_h",
            "us.f8283.a.l1.3.col_h",
            "us.f8283.a.l1.4.col_h",
        ],
        |c| {
            (0..MAX_F8283_ROWS)
                .map(|r| c.get_money(&format!("us.f8283.a.l1.{r}.col_h")))
                .sum()
        },
    )?;

    sum(
        g,
        "us.f8283.a.total_claimed",
        "Sum of Form 8283 Section A Line 1 Col (h) claimed amounts",
        F8283,
        &["us.f8283.a.l1_total_claimed"],
    )?;

    register_section_b(g)
}

#[derive(Clone, Debug)]
struct F8283SectionBRowEval {
    active: bool,
    appraised_fmv: Money,
    basis: Money,
    category: String,
    deductible_claim: Money,
}

#[derive(Clone, Debug)]
struct F8283SectionBEval {
    active: bool,
    valid_box: Option<String>,
    p3_required: bool,
    p3_items: String,
    rows: Vec<F8283SectionBRowEval>,
}

fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let mut y = i64::from(year);
    let m = i64::from(month);
    let d = i64::from(day);
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn is_nonresponsive_text(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case("available upon request")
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
        let v = c.get(&format!("{prefix}{suffix}"));
        match v {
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
        let months = (dr.year - ay) * 12 + (i32::from(dr.month) - am);
        return months > params().thresholds.long_term_holding_months;
    }
    matches!(category, "capital_gain_first" | "capital_gain_other")
}

fn build_section_b_deps() -> Vec<String> {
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

fn evaluate_section_b(c: &EvalContext, emit_diagnostics: bool) -> F8283SectionBEval {
    let t = &params().thresholds;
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
        rows.push(F8283SectionBRowEval {
            active,
            appraised_fmv,
            basis,
            category,
            deductible_claim: Money::ZERO,
        });
    }

    let section_b_active =
        any_row_active || !prop_type.is_empty() || c.get_bool("us.f8283.b.required_input");
    let valid_box = PROPERTY_TYPES_B
        .contains(&prop_type)
        .then(|| prop_type.to_string());

    let p3_items = if p3_required {
        value_as_string(c.get("us.f8283.b.p3.items_override"))
            .unwrap_or_else(|| p3_items_list.join("; "))
    } else {
        String::new()
    };

    if !section_b_active {
        return F8283SectionBEval {
            active: false,
            valid_box: None,
            p3_required: false,
            p3_items,
            rows,
        };
    }

    // Check overflow beyond 4 rows (indices 4..=6).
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
                        Some(F8283_SEC_B.into()),
                    );
                }
            }
        }
    }

    // Validate nonnegative amounts in Section B.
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
                        Some(F8283_SEC_B.into()),
                    );
                }
            }
        }
    }

    // Check Line 2 box validity & multiple-box error.
    if c.get_bool("us.f8283.b.l2.multiple_boxes") {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Only one property type box may be checked per Form 8283 Section B (Line 2)",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    if certified_historic && prop_type != "b" {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Line 2 box b(1) certified historic structure may only be checked with box b",
                vec!["us.f8283.b.l2.certified_historic_structure".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    if valid_box.is_none() {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Select a valid property type box (a through l) on Form 8283 Section B Line 2",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }

    // Conservation contributions (box b / b(1)) & intellectual property (box h) are explicit Unsupported.
    if prop_type == "b" || certified_historic {
        if emit_diagnostics {
            c.emit_unsupported(
                "Qualified conservation contributions (Form 8283 Section B Line 2 box b / b(1)) require before-and-after valuation and easement documentation",
                vec!["us.f8283.b.l2.property_type".into()],
                Some(F8283_SEC_B.into()),
            );
        }
        return F8283SectionBEval {
            active: true,
            valid_box,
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
                Some(F8283_SEC_B.into()),
            );
        }
        return F8283SectionBEval {
            active: true,
            valid_box,
            p3_required,
            p3_items,
            rows,
        };
    }

    // Form-level Unsupported boundaries.
    if c.get_bool("us.f8283.b.multiple_donees") || c.get_bool("us.f8283.b.multiple_unrelated_items")
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Separate Form 8283 Section B forms for multiple donees or multiple unrelated items are unsupported",
                vec!["us.f8283.b.multiple_donees".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    let partial_interest_active = c.get_bool("us.f8283.b.has_partial_interest")
        || !value_as_string(c.get("us.f8283.b.l4a"))
            .unwrap_or_default()
            .is_empty()
        || c.get_bool("us.f8283.b.l5a")
        || c.get_bool("us.f8283.b.l5b")
        || c.get_bool("us.f8283.b.l5c");
    if partial_interest_active {
        blocked = true;
        if emit_diagnostics {
            let diag_id = if c.get_bool("us.f8283.b.l5a") {
                "us.f8283.b.l5a"
            } else if c.get_bool("us.f8283.b.l5b") {
                "us.f8283.b.l5b"
            } else if c.get_bool("us.f8283.b.l5c") {
                "us.f8283.b.l5c"
            } else {
                "us.f8283.b.l4a"
            };
            c.emit_unsupported(
                "Form 8283 Section B Part II partial-interest and restricted-use contributions are unsupported",
                vec![diag_id.into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    if c.get_bool("us.f8283.b.p4.multiple_appraisers") {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Form 8283 Section B contributions with multiple appraisers require separate Part IV declarations",
                vec!["us.f8283.b.p4.multiple_appraisers".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    if c.get_bool("us.f8283.b.p5.impossible_explanation_attached") {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Impossible-to-obtain donee signature explanation statements require manual review",
                vec!["us.f8283.b.p5.impossible_explanation_attached".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }

    // Nonresponsive entry check across Section B text fields.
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
                    Some(F8283_SEC_B.into()),
                );
            }
        }
    }

    // Part IV Appraiser Declaration validation gates.
    if !matches!(c.get("us.f8283.b.p4.signed"), Value::Bool(true)) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Qualified appraiser signature in Form 8283 Section B Part IV is required",
                vec!["us.f8283.b.p4.signed".into()],
                Some(F8283_SEC_B.into()),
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
                Some(F8283_SEC_B.into()),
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
                Some(F8283_SEC_B.into()),
            );
        }
    }
    let p5_date_received = match c.get("us.f8283.b.p5.date_received") {
        Value::Date(d) => Some(*d),
        Value::Text(s) => s.parse::<Date>().ok(),
        _ => None,
    };
    let p4_date_signed = match c.get("us.f8283.b.p4.date_signed") {
        Value::Date(d) => Some(*d),
        Value::Text(s) => s.parse::<Date>().ok(),
        _ => None,
    };
    if let (Some(signed_d), Some(recv_d)) = (p4_date_signed, p5_date_received) {
        let days_before = days_from_civil(recv_d.year, recv_d.month, recv_d.day)
            - days_from_civil(signed_d.year, signed_d.month, signed_d.day);
        if days_before > t.earliest_appraisal_days_before {
            blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Qualified appraisal valuation/signing date cannot be earlier than 60 days before the contribution date",
                    vec!["us.f8283.b.p4.date_signed".into()],
                    Some(F8283_SEC_B.into()),
                );
            }
        }
    }

    // Part V Donee Acknowledgment signature gate.
    if !c.get_bool("us.f8283.b.p5.impossible_explanation_attached")
        && !matches!(c.get("us.f8283.b.p5.signed"), Value::Bool(true))
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Authorized donee acknowledgment signature in Form 8283 Section B Part V is required",
                vec!["us.f8283.b.p5.signed".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }

    // Part III Taxpayer Statement signature gate (<= $500 item inside Section B group).
    if p3_required && !matches!(c.get("us.f8283.b.p3.donor_signed"), Value::Bool(true)) {
        blocked = true;
        if emit_diagnostics {
            c.emit_error(
                "Taxpayer signature in Form 8283 Section B Part III is required for any item appraised at $500 or less",
                vec!["us.f8283.b.p3.donor_signed".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }

    // Appraisal attachment gates: Art >= $20,000 (box a or >= $20,000) and any deduction > $500,000.
    let appraisal_attached = c.get_bool("us.f8283.b.p4.appraisal_attached");
    if (prop_type == "a" || (prop_type == "c" && total_raw_fmv >= t.art_appraisal_attach))
        && !appraisal_attached
    {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Art contributions of $20,000 or more require attaching a complete signed copy of the qualified appraisal",
                vec!["us.f8283.b.p4.appraisal_attached".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }
    if total_raw_fmv > t.general_appraisal_attach && !appraisal_attached {
        blocked = true;
        if emit_diagnostics {
            c.emit_unsupported(
                "Noncash charitable deductions over $500,000 require attaching a complete signed copy of the qualified appraisal",
                vec!["us.f8283.b.p4.appraisal_attached".into()],
                Some(F8283_SEC_B.into()),
            );
        }
    }

    // Qualified vehicle > $500 Form 1098-C and > $5,000 Exception 1/2 checks.
    let any_vehicle = prop_type == "i"
        || (0..MAX_F8283_B_ROWS)
            .any(|r| rows[r].active && c.get_bool(&format!("us.f8283.b.l3.{r}.is_vehicle")));
    if any_vehicle && total_raw_fmv > t.form8283 {
        match c.get("us.f8283.b.vehicle_1098c_attached").as_bool() {
            Some(false) => {
                blocked = true;
                if emit_diagnostics {
                    c.emit_error(
                        "Qualified vehicle contribution over $500 requires Copy B of Form 1098-C or qualifying written acknowledgment",
                        vec!["us.f8283.b.vehicle_1098c_attached".into()],
                        Some(F8283_VEH.into()),
                    );
                }
            }
            None => {
                blocked = true;
                if emit_diagnostics {
                    c.emit_unsupported(
                        "Form 1098-C written acknowledgment verification is required for qualified vehicle over $500",
                        vec!["us.f8283.b.vehicle_1098c_attached".into()],
                        Some(F8283_VEH.into()),
                    );
                }
            }
            Some(true) => {
                if total_raw_fmv > t.appraisal {
                    match c.get("us.f8283.b.vehicle_exception_applies").as_bool() {
                        Some(false) => {
                            blocked = true;
                            if emit_diagnostics {
                                c.emit_error(
                                    "Vehicle over $5,000 without Form 1098-C Exception 1 or 2 is limited to gross proceeds and must be reported in Section A",
                                    vec!["us.f8283.b.vehicle_exception_applies".into()],
                                    Some(F8283_VEH.into()),
                                );
                            }
                        }
                        None => {
                            blocked = true;
                            if emit_diagnostics {
                                c.emit_unsupported(
                                    "Vehicle over $5,000 on Section B requires Form 1098-C Exception 1 (intervening use/improvement) or Exception 2 verification",
                                    vec!["us.f8283.b.vehicle_exception_applies".into()],
                                    Some(F8283_VEH.into()),
                                );
                            }
                        }
                        Some(true) => {}
                    }
                }
            }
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
                        Some(F8283_SEC_B.into()),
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
                    Some(F8283_SEC_B.into()),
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
                    Some(F8283_SEC_B.into()),
                );
            }
        }
        if !c.get(&format!("{prefix}.amount_claimed")).is_absent() {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Pass-through entity amount claimed (Form 8283 Section B Line 3 Column i) is unsupported",
                    vec![format!("{prefix}.amount_claimed")],
                    Some(F8283_SEC_B.into()),
                );
            }
        }
        if row.category == "ordinary_other" {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Noncash contributions to 30%-limit organizations (ordinary_other) are unsupported",
                    vec![format!("{prefix}.category")],
                    Some(F8283_SEC_B.into()),
                );
            }
        }
        if c.get_bool(&format!("{prefix}.reasonable_cause_attached")) {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_unsupported(
                    "Reasonable-cause statements for omitted Section B Line 3 columns require manual review",
                    vec![format!("{prefix}.reasonable_cause_attached")],
                    Some(F8283_SEC_B.into()),
                );
            }
        }

        let is_clothing_or_household = c
            .get(&format!("{prefix}.is_clothing_or_household"))
            .as_bool()
            .unwrap_or(prop_type == "j");
        let is_good_used_condition = !matches!(
            c.get(&format!("{prefix}.is_good_used_condition")),
            Value::Bool(false)
        );
        if is_clothing_or_household && !is_good_used_condition {
            if row.appraised_fmv <= t.form8283 {
                row_blocked = true;
                if emit_diagnostics && row.appraised_fmv > Money::ZERO {
                    c.emit_error(
                        "Clothing and household items <= $500 must be in good used condition or better",
                        vec![format!("{prefix}.appraised_fmv")],
                        Some(F8283_COND.into()),
                    );
                }
            } else if !appraisal_attached {
                row_blocked = true;
                if emit_diagnostics {
                    c.emit_unsupported(
                        "Single clothing or household item over $500 not in good used condition requires attaching a qualified appraisal",
                        vec!["us.f8283.b.p4.appraisal_attached".into()],
                        Some(F8283_COND.into()),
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
                    Some(F8283_CWA.into()),
                );
            }
        }

        let is_tangible_personal = infer_b_tangible_personal_property(c, r, prop_type);
        if is_tangible_personal
            && unrelated_use
            && (row.basis == Money::ZERO || c.get(&format!("{prefix}.basis")).is_absent())
        {
            row_blocked = true;
            if emit_diagnostics {
                c.emit_error(
                    "Unrelated-use tangible personal property requires donor cost or adjusted basis",
                    vec![format!("{prefix}.basis")],
                    Some(F8283_SEC_B.into()),
                );
            }
        }

        if !row_blocked {
            let date_acquired =
                value_as_string(c.get(&format!("{prefix}.date_acquired"))).unwrap_or_default();
            let held_over_12 =
                infer_b_held_over_12_months(c, r, &date_acquired, p5_date_received, &row.category);
            let cap_to_basis = !held_over_12
                || row.category == "ordinary_first"
                || (is_tangible_personal && unrelated_use)
                || (row.category == "capital_gain_first" && elects_50pct_basis);
            row.deductible_claim = if cap_to_basis {
                row.appraised_fmv.min(row.basis)
            } else {
                row.appraised_fmv
            };
        }
    }

    F8283SectionBEval {
        active: true,
        valid_box,
        p3_required,
        p3_items,
        rows,
    }
}

fn register_section_b(g: &mut Graph) -> Result<(), GraphError> {
    let b_deps_owned = build_section_b_deps();
    let b_deps: Vec<&str> = b_deps_owned.iter().map(String::as_str).collect();
    let b_deps = b_deps.as_slice();

    node(
        g,
        "us.f8283.b.inputs_valid",
        "Form 8283 Section B input validation and gates",
        "validate Line 2 box, Part III/IV/V signatures, 1098-C vehicle rules, and appraisal attachments",
        F8283_SEC_B,
        b_deps,
        |c| {
            let eval = evaluate_section_b(c, true);
            Value::Bool(!eval.active || eval.rows.iter().any(|r| r.deductible_claim > Money::ZERO))
        },
    )?;

    node(
        g,
        "us.f8283.b.required",
        "Form 8283 Section B required",
        "true when Section B property type or any Line 3 row 0..=3 is active",
        F8283_SEC_B,
        b_deps,
        |c| Value::Bool(evaluate_section_b(c, false).active),
    )?;

    node(
        g,
        "us.f8283.b.row_count",
        "Count of Form 8283 Section B Line 3 active rows",
        "count of active Section B rows 0..=3",
        F8283_SEC_B,
        b_deps,
        |c| {
            let eval = evaluate_section_b(c, false);
            Value::Integer(eval.rows.iter().filter(|r| r.active).count() as i64)
        },
    )?;

    node(
        g,
        "us.f8283.b.has_overflow_statement",
        "Form 8283 Section B Line 3 continuation statement needed",
        "true when 4th Section B row (r == 3) is active beyond Page 1 rows A..C",
        F8283_SEC_B,
        b_deps,
        |c| {
            let eval = evaluate_section_b(c, false);
            Value::Bool(eval.rows.get(3).is_some_and(|r| r.active))
        },
    )?;

    node(
        g,
        "us.f8283.b.l2.box_checked",
        "Form 8283 Section B Line 2 checked property type box",
        "validated Line 2 property type box a..=l when Section B is active",
        F8283_SEC_B,
        b_deps,
        |c| {
            let eval = evaluate_section_b(c, false);
            if eval.active {
                eval.valid_box.map(Value::Enum).unwrap_or(Value::Absent)
            } else {
                Value::Absent
            }
        },
    )?;

    for box_code in PROPERTY_TYPES_B {
        node(
            g,
            &format!("us.f8283.b.l2.{box_code}"),
            "Form 8283 Section B Line 2 property type checkbox",
            "true when Section B is active and this property type box is selected",
            F8283_SEC_B,
            &["us.f8283.b.l2.box_checked"],
            move |c| Value::Bool(c.get_str("us.f8283.b.l2.box_checked") == Some(box_code)),
        )?;
    }

    node(
        g,
        "us.f8283.b.l2.b1",
        "Form 8283 Section B Line 2b(1) certified historic structure checkbox",
        "true when box b and certified_historic_structure are selected",
        F8283_SEC_B,
        &[
            "us.f8283.b.l2.b",
            "us.f8283.b.l2.certified_historic_structure",
        ],
        |c| {
            Value::Bool(
                c.get_bool("us.f8283.b.l2.b")
                    && c.get_bool("us.f8283.b.l2.certified_historic_structure"),
            )
        },
    )?;

    for r in 0..MAX_F8283_B_ROWS {
        money(
            g,
            &format!("us.f8283.b.l3.{r}.deductible_claim"),
            "Form 8283 Section B Line 3 Row pre-AGI-limit deductible amount",
            "appraised FMV or basis cap if ordinary/short-term/unrelated-use/50%-election when gates pass",
            F8283_SEC_B,
            b_deps,
            move |c| evaluate_section_b(c, false).rows[r].deductible_claim,
        )?;
    }

    money(
        g,
        "us.f8283.b.l3_total_claimed",
        "Total pre-AGI-limit Form 8283 Section B claimed deduction",
        "sum of Section B Line 3 Row 0..=3 deductible_claim",
        F8283_SEC_B,
        &[
            "us.f8283.b.l3.0.deductible_claim",
            "us.f8283.b.l3.1.deductible_claim",
            "us.f8283.b.l3.2.deductible_claim",
            "us.f8283.b.l3.3.deductible_claim",
        ],
        |c| {
            (0..MAX_F8283_B_ROWS)
                .map(|r| c.get_money(&format!("us.f8283.b.l3.{r}.deductible_claim")))
                .sum()
        },
    )?;

    for cat in ["ordinary_first", "capital_gain_first", "capital_gain_other"] {
        money(
            g,
            &format!("us.f8283.b.category_total.{cat}"),
            "Form 8283 Section B total claimed for Schedule A category",
            "sum of valid Section B row deductible claims matching category",
            F8283_SEC_B,
            b_deps,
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

    node(
        g,
        "us.f8283.b.p3.required",
        "Form 8283 Section B Part III Taxpayer Statement triggered",
        "true if any active Section B row has appraised_fmv <= $500",
        F8283_SEC_B,
        b_deps,
        |c| Value::Bool(evaluate_section_b(c, false).p3_required),
    )?;

    node(
        g,
        "us.f8283.b.p3.items",
        "Form 8283 Section B Part III listed items appraised at $500 or less",
        "auto-formatted Property <Letter>: <description> for rows <= $500",
        F8283_SEC_B,
        b_deps,
        |c| {
            let eval = evaluate_section_b(c, false);
            if eval.p3_required && !eval.p3_items.is_empty() {
                Value::Text(eval.p3_items)
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "us.f8283.b.p3.l0.items",
        "Form 8283 Section B Part III PDF field",
        "copy of us.f8283.b.p3.items",
        F8283_SEC_B,
        &["us.f8283.b.p3.items"],
        |c| c.get("us.f8283.b.p3.items").clone(),
    )?;

    // Part II Yes/No checkbox helpers for PDF map.
    for line in ["l5a", "l5b", "l5c"] {
        let input_id = format!("us.f8283.b.{line}");
        let input_yes = input_id.clone();
        node(
            g,
            &format!("us.f8283.b.{line}.yes"),
            "Form 8283 Section B Part II Yes checkbox",
            "true when restricted-use flag is true",
            F8283_SEC_B,
            &[&input_id],
            move |c| {
                if matches!(c.get(&input_yes), Value::Bool(true)) {
                    Value::Bool(true)
                } else {
                    Value::Absent
                }
            },
        )?;
        let input_no = input_id.clone();
        node(
            g,
            &format!("us.f8283.b.{line}.no"),
            "Form 8283 Section B Part II No checkbox",
            "true when restricted-use flag is explicitly false",
            F8283_SEC_B,
            &[&input_id],
            move |c| {
                if matches!(c.get(&input_no), Value::Bool(false)) {
                    Value::Bool(true)
                } else {
                    Value::Absent
                }
            },
        )?;
    }

    // Part IV & Part V PDF helper nodes (.l0.*)
    for field in [
        "appraiser_name",
        "title",
        "business_address",
        "identifying_number",
        "city_state_zip",
    ] {
        let src = format!("us.f8283.b.p4.{field}");
        let src_c = src.clone();
        node(
            g,
            &format!("us.f8283.b.p4.l0.{field}"),
            "Form 8283 Section B Part IV PDF field",
            "passthrough Part IV field when Section B is active",
            F8283_SEC_B,
            &["us.f8283.b.required", &src],
            move |c| {
                if c.get_bool("us.f8283.b.required") {
                    value_as_string(c.get(&src_c))
                        .map(Value::Text)
                        .unwrap_or(Value::Absent)
                } else {
                    Value::Absent
                }
            },
        )?;
    }

    node(
        g,
        "us.f8283.b.p5.l0.date_received",
        "Form 8283 Section B Part V date received PDF field",
        "passthrough date_received when Section B is active",
        F8283_SEC_B,
        &["us.f8283.b.required", "us.f8283.b.p5.date_received"],
        |c| {
            if c.get_bool("us.f8283.b.required") {
                value_as_string(c.get("us.f8283.b.p5.date_received"))
                    .map(Value::Text)
                    .unwrap_or(Value::Absent)
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "us.f8283.b.p5.l0.unrelated_use.yes",
        "Form 8283 Section B Part V unrelated use Yes checkbox",
        "true when Section B active and unrelated_use is true",
        F8283_SEC_B,
        &["us.f8283.b.required", "us.f8283.b.p5.unrelated_use"],
        |c| {
            if c.get_bool("us.f8283.b.required") && c.get_bool("us.f8283.b.p5.unrelated_use") {
                Value::Bool(true)
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "us.f8283.b.p5.l0.unrelated_use.no",
        "Form 8283 Section B Part V unrelated use No checkbox",
        "true when Section B active and unrelated_use is false",
        F8283_SEC_B,
        &["us.f8283.b.required", "us.f8283.b.p5.unrelated_use"],
        |c| {
            if c.get_bool("us.f8283.b.required") && !c.get_bool("us.f8283.b.p5.unrelated_use") {
                Value::Bool(true)
            } else {
                Value::Absent
            }
        },
    )?;

    for field in [
        "donee_name",
        "donee_ein",
        "donee_address",
        "donee_city_state_zip",
        "authorized_title",
    ] {
        let src = format!("us.f8283.b.p5.{field}");
        let src_c = src.clone();
        node(
            g,
            &format!("us.f8283.b.p5.l0.{field}"),
            "Form 8283 Section B Part V PDF field",
            "passthrough Part V field when Section B is active",
            F8283_SEC_B,
            &["us.f8283.b.required", &src],
            move |c| {
                if c.get_bool("us.f8283.b.required") {
                    value_as_string(c.get(&src_c))
                        .map(Value::Text)
                        .unwrap_or(Value::Absent)
                } else {
                    Value::Absent
                }
            },
        )?;
    }

    Ok(())
}

pub(super) fn configure_question(q: &mut QuestionDef) {
    let id = q.fact.as_str();
    if id == "us.f8283.b.l2.property_type" {
        q.kind = QuestionKind::Choice;
        q.label = "Form 8283 Section B Line 2 property type".into();
        q.choices = Some(vec![
            Choice::new("a", "Art (contribution of $20,000 or more)"),
            Choice::new("b", "Qualified Conservation Contribution"),
            Choice::new("c", "Art (contribution of less than $20,000)"),
            Choice::new("d", "Other Real Estate"),
            Choice::new("e", "Equipment"),
            Choice::new("f", "Securities"),
            Choice::new("g", "Collectibles"),
            Choice::new("h", "Intellectual Property"),
            Choice::new("i", "Vehicles"),
            Choice::new("j", "Clothing and household items"),
            Choice::new("k", "Digital assets"),
            Choice::new("l", "Other"),
        ]);
        q.help = Some(
            "Select the single property type box for this Form 8283 Section B. File a separate Section B for different property types or different donee organizations.".into(),
        );
    } else if id.starts_with("us.f8283.b.l3.") && id.ends_with(".acquisition_manner") {
        q.kind = QuestionKind::Choice;
        q.choices = Some(vec![
            Choice::new("purchase", "Purchase"),
            Choice::new("exchange", "Exchange"),
            Choice::new("gift", "Gift"),
            Choice::new("inheritance", "Inheritance"),
            Choice::new("capital_contribution", "Capital contribution"),
        ]);
    } else if id.starts_with("us.f8283.b.l3.") && id.ends_with(".category") {
        q.kind = QuestionKind::Choice;
        q.choices = Some(vec![
            Choice::new(
                "capital_gain_first",
                "30% capital gain property to 50%-limit organization",
            ),
            Choice::new(
                "ordinary_first",
                "50% ordinary income property to 50%-limit organization",
            ),
            Choice::new(
                "capital_gain_other",
                "20% capital gain property to non-50%-limit organization",
            ),
            Choice::new("ordinary_other", "30% other organization (unsupported)"),
        ]);
    }
}
