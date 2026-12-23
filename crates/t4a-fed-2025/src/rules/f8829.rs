//! Form 8829 — Expenses for Business Use of Your Home — TY2025 (`irs.i1040sc.2025`,
//! `irs.p587.2025`, `irs.p946.2025` Table A-7a, `irs.f8829.2026` structural baseline).
//!
//! TY2025-exact rules (distinct from TY2026):
//! - NO mortgage insurance premiums (MIP) deduction (`§ 70108` is TY2026+ here); nonzero
//!   `mip_home_total` emits explicit `Unsupported`.
//! - Uses TY2025 `$40,000` (`$20,000` MFS) SALT cap from `Params::load().salt` for the
//!   Line 11 Worksheet + Iteration Instructions.
//! - Uses `TAX_YEAR = 2025` for Part III 39-year MACRS mid-month Table A-7a vs `2.564%` prior year.
//! - Strictly acyclic: `compute_agi_with_home_ded` reads only nodes upstream of `us.schc.*.l30`
//!   and `us.scha.l5b_personal_base` / `us.scha.l8a_personal_base`.

use super::{money, node, status, unsupported};
use crate::{Batch3Params, FilingStatus, Params, TAX_YEAR};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.i1040sc.2025, pp. 10-11; irs.p587.2025; irs.p946.2025, Table A-7a; irs.f8829.2026, Lines 1-44";
pub const MAX_HOMES: usize = 4;
const MAX_BUSINESSES: usize = 5;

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

fn parse_date_opt(c: &EvalContext, id: &str) -> Option<Date> {
    c.get_date(id)
        .or_else(|| c.get_str(id).and_then(|s| s.trim().parse::<Date>().ok()))
}

fn is_home_active(c: &EvalContext, h: usize) -> bool {
    let p = format!("us.f8829.{h}");
    let has_own_inputs = c.get_money(&format!("{p}.business_sqft")) > Money::ZERO
        || c.get_integer(&format!("{p}.business_sqft")) > 0
        || c.get_money(&format!("{p}.total_sqft")) > Money::ZERO
        || c.get_integer(&format!("{p}.total_sqft")) > 0
        || c.get_money(&format!("{p}.mortgage_interest_home_total")) > Money::ZERO
        || c.get_money(&format!("{p}.real_estate_taxes_home_total")) > Money::ZERO
        || c.get_money(&format!("{p}.rent_a")) > Money::ZERO
        || c.get_money(&format!("{p}.rent_b")) > Money::ZERO
        || c.get_money(&format!("{p}.mip_home_total")) > Money::ZERO;
    if has_own_inputs {
        return true;
    }
    let explicit_target = c.get(&format!("{p}.schc_idx")).as_integer();
    let target = if let Some(t) = explicit_target {
        t.max(0) as usize
    } else if h == 0 {
        0
    } else {
        return false;
    };
    target < MAX_BUSINESSES
        && c.get_str(&format!("us.schc.{target}.home.method"))
            .is_some_and(|m| m.eq_ignore_ascii_case("form8829"))
}

fn area_or_num(c: &EvalContext, id: &str) -> Rate {
    if let Some(n) = c.get(id).as_integer() {
        return Rate::new(i128::from(n.max(0)), 1);
    }
    let m = c.get_money(id).non_negative();
    Rate::new(i128::from(m.cents()), 100)
}

fn w2_ss_wages_for(c: &EvalContext, person: &str) -> Money {
    let mut sum = Money::ZERO;
    for (id, val) in c.query("us.w2.*.box3") {
        let base = id.trim_end_matches(".box3");
        let owner = c.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person {
            sum += val.as_money().unwrap_or(Money::ZERO);
        }
    }
    for (id, val) in c.query("us.w2.*.box7") {
        let base = id.trim_end_matches(".box7");
        let owner = c.get_str(&format!("{base}.owner")).unwrap_or("taxpayer");
        if owner == person {
            sum += val.as_money().unwrap_or(Money::ZERO);
        }
    }
    sum
}

fn taxable_ss_from_inputs(c: &EvalContext, other_income: Money, ws_adjustments: Money) -> Money {
    let l1 = c.get_money("us.f1040.l6a");
    if l1 <= Money::ZERO {
        return Money::ZERO;
    }
    let p = &Params::load().social_security;
    let fs = status(c);
    let half_ss = l1.mul_rate(p.half_rate);
    let tax_exempt = c.get_money("us.f1040.l2a");
    let combined = (half_ss + other_income + tax_exempt - ws_adjustments).non_negative();
    let mfs_together = fs == FilingStatus::Mfs && !c.get_bool("us.spouse.lived_apart_all_year");
    let base = if mfs_together {
        Money::ZERO
    } else {
        *p.base.get(fs)
    };
    if combined <= base {
        return Money::ZERO;
    }
    let cap = l1.mul_rate(p.taxable_rate).round_dollars();
    if mfs_together {
        return combined.mul_rate(p.taxable_rate).round_dollars().min(cap);
    }
    let band = *p.band.get(fs);
    let excess1 = (combined - base).non_negative();
    let tier1 = excess1.min(band).mul_rate(p.half_rate).min(half_ss);
    let tier2 = (excess1 - band).non_negative().mul_rate(p.taxable_rate);
    (tier1 + tier2).round_dollars().min(cap)
}

/// Computes AGI given a hypothetical home office deduction `f8829_ded_for_target` on `target_idx`,
/// strictly from nodes upstream of `us.schc.*.l30` so the graph remains acyclic.
fn compute_agi_with_home_ded(
    c: &EvalContext,
    target_idx: usize,
    f8829_ded_for_target: Money,
) -> Money {
    let p = Params::load();
    let mut schc_by_person = [Money::ZERO, Money::ZERO]; // 0 = taxpayer, 1 = spouse
    let mut schc_total = Money::ZERO;

    for idx in 0..MAX_BUSINESSES {
        let root = format!("us.schc.{idx}");
        let l29 = c.get_money(&format!("{root}.l29"));
        let home_ded = if idx == target_idx {
            f8829_ded_for_target
        } else {
            match c.get_str(&format!("{root}.home.method")) {
                Some(m) if m.eq_ignore_ascii_case("simplified") => {
                    let sqft = c.get_integer(&format!("{root}.ws.sm.l2")).clamp(0, 300);
                    let rate = p.home_office_simplified.rate_per_sqft;
                    rate.mul_rate(Rate::new(i128::from(sqft), 1))
                        .min(l29.non_negative())
                }
                Some(m) if m.eq_ignore_ascii_case("form8829") => Money::ZERO,
                _ => c.get_money(&format!("{root}.exp.l30")),
            }
        };
        let np = l29 - home_ded;
        schc_total += np;
        let owner = c.get_str(&format!("{root}.owner")).unwrap_or("taxpayer");
        if owner == "spouse" {
            schc_by_person[1] += np;
        } else {
            schc_by_person[0] += np;
        }
    }

    let mut total_se_tax = Money::ZERO;
    for (i, person) in ["taxpayer", "spouse"].iter().enumerate() {
        let raw_np = schc_by_person[i].non_negative();
        let ne = raw_np
            .mul_rate(p.self_employment.net_earnings_factor)
            .round_dollars();
        if ne >= p.self_employment.min_net_earnings {
            let room = (p.self_employment.ss_wage_base - w2_ss_wages_for(c, person)).non_negative();
            let ss = ne
                .min(room)
                .mul_rate(p.self_employment.ss_rate)
                .round_dollars();
            let med = ne.mul_rate(p.self_employment.medicare_rate).round_dollars();
            total_se_tax += ss + med;
        }
    }
    let se_ded = total_se_tax
        .mul_rate(p.self_employment.deduction_rate)
        .round_dollars();

    let non_ss_income = c.get_money("us.f1040.l1a")
        + c.get_money("us.f1040.l1b")
        + c.get_money("us.f1040.l1c")
        + c.get_money("us.f1040.l1d")
        + c.get_money("us.f1040.l1g")
        + c.get_money("us.f1040.l1h")
        + c.get_money("us.f1040.l2b")
        + c.get_money("us.f1040.l3b")
        + c.get_money("us.ira.taxpayer.distributions")
        + c.get_money("us.ira.taxpayer.conversions")
        + c.get_money("us.ira.spouse.distributions")
        + c.get_money("us.ira.spouse.conversions")
        + c.get_money("us.f1040.l5b")
        + c.get_money("us.f1040.l7a")
        + c.get_money("us.sch1.l1")
        + c.get_money("us.sch1.l2a")
        + c.get_money("us.sch1.l4")
        + schc_total
        + c.get_money("us.sch1.l7")
        + c.get_money("us.sch1.l8z");

    let adj_without_se = c.get_money("us.sch1.l11")
        + c.get_money("us.sch1.l13")
        + c.get_money("us.sch1.l18")
        + c.get_money("us.sch1.l19a")
        + c.get_money("us.sch1.l23")
        + c.get_money("us.sch1.l25");
    let total_adj = adj_without_se + se_ded;

    let ss_ws_adj = c.get_money("us.sch1.l11")
        + c.get_money("us.sch1.l13")
        + se_ded
        + c.get_money("us.documents.early_savings_penalty");
    let taxable_ss = taxable_ss_from_inputs(c, non_ss_income, ss_ws_adj);

    non_ss_income + taxable_ss - total_adj
}

fn estimated_itemizes(c: &EvalContext, agi: Money) -> bool {
    let fs = status(c);
    if fs == FilingStatus::Mfs && c.get_bool("us.spouse.itemizes_separate") {
        return true;
    }
    if c.get_bool("us.scha.itemize_election") {
        return true;
    }

    let p = Params::load();
    let std_ded = *p.standard_deduction.basic.get(fs);
    let salt_raw = c.get_money("us.scha.l5a")
        + c.get_money("us.scha.l5b_personal_base")
        + c.get_money("us.scha.l5c");
    let salt_cap = if fs == FilingStatus::Mfs {
        p.salt
            .cap
            .mul_rate_dollars(Rate::new(1, i128::from(p.salt.mfs_divisor)))
    } else {
        p.salt.cap
    };
    let est_salt = salt_raw.min(salt_cap);
    let med = (c.get_money("us.scha.l1")
        - agi
            .non_negative()
            .mul_rate_dollars(p.medical.agi_floor_rate))
    .non_negative();
    let mort = c.get_money("us.scha.l8a_personal_base")
        + c.get_money("us.scha.l8b")
        + c.get_money("us.scha.l8c");
    let charity_raw = c.get_money("us.scha.ws.charity.l6")
        + c.get_money("us.scha.ws.charity.l7")
        + c.get_money("us.scha.ws.charity.l8")
        + c.get_money("us.scha.ws.charity.l9")
        + c.get_money("us.scha.ws.charity.l10");
    let charity = charity_raw.min(agi.non_negative().mul_rate_dollars(Rate::new(60, 100)));
    let est_itemized = est_salt + med + mort + charity + c.get_money("us.scha.l6");
    est_itemized > std_ded
}

#[derive(Debug, Clone)]
struct F8829Eval {
    active: bool,
    l1: Rate,
    l2: Rate,
    l3: Rate,
    l4: Rate,
    l5: Rate,
    l6: Rate,
    l7: Rate,
    l8: Money,
    l9_a: Money,
    l9_b: Money,
    l10_b: Money,
    l11_a: Money,
    l11_b: Money,
    ws_l5: Money,
    ws_l6: Money,
    ws_l7a: Money,
    ws_l8: Money,
    ws_l9: Money,
    ws_l10: Money,
    ws_l11: Money,
    l12_a: Money,
    l12_b: Money,
    l13: Money,
    l14: Money,
    l15: Money,
    l16_b: Money,
    l17_a: Money,
    l17_b: Money,
    l18_a: Money,
    l18_b: Money,
    l19_a: Money,
    l19_b: Money,
    l20_a: Money,
    l20_b: Money,
    l21_a: Money,
    l21_b: Money,
    l22_a: Money,
    l22_b: Money,
    l23_a: Money,
    l23_b: Money,
    l24: Money,
    l25: Money,
    l26: Money,
    l27: Money,
    l28: Money,
    l29: Money,
    l30: Money,
    l31: Money,
    l32: Money,
    l33: Money,
    l34: Money,
    l35: Money,
    l36: Money,
    l37: Money,
    l38: Money,
    l39: Money,
    l40: Money,
    l41: Rate,
    l42: Money,
    l43: Money,
    l44: Money,
    scha_re_tax_adj: Money,
    scha_mort_adj: Money,
}

impl Default for F8829Eval {
    fn default() -> Self {
        Self {
            active: false,
            l1: Rate::ZERO,
            l2: Rate::ZERO,
            l3: Rate::ZERO,
            l4: Rate::ZERO,
            l5: Rate::ZERO,
            l6: Rate::ZERO,
            l7: Rate::ZERO,
            l8: Money::ZERO,
            l9_a: Money::ZERO,
            l9_b: Money::ZERO,
            l10_b: Money::ZERO,
            l11_a: Money::ZERO,
            l11_b: Money::ZERO,
            ws_l5: Money::ZERO,
            ws_l6: Money::ZERO,
            ws_l7a: Money::ZERO,
            ws_l8: Money::ZERO,
            ws_l9: Money::ZERO,
            ws_l10: Money::ZERO,
            ws_l11: Money::ZERO,
            l12_a: Money::ZERO,
            l12_b: Money::ZERO,
            l13: Money::ZERO,
            l14: Money::ZERO,
            l15: Money::ZERO,
            l16_b: Money::ZERO,
            l17_a: Money::ZERO,
            l17_b: Money::ZERO,
            l18_a: Money::ZERO,
            l18_b: Money::ZERO,
            l19_a: Money::ZERO,
            l19_b: Money::ZERO,
            l20_a: Money::ZERO,
            l20_b: Money::ZERO,
            l21_a: Money::ZERO,
            l21_b: Money::ZERO,
            l22_a: Money::ZERO,
            l22_b: Money::ZERO,
            l23_a: Money::ZERO,
            l23_b: Money::ZERO,
            l24: Money::ZERO,
            l25: Money::ZERO,
            l26: Money::ZERO,
            l27: Money::ZERO,
            l28: Money::ZERO,
            l29: Money::ZERO,
            l30: Money::ZERO,
            l31: Money::ZERO,
            l32: Money::ZERO,
            l33: Money::ZERO,
            l34: Money::ZERO,
            l35: Money::ZERO,
            l36: Money::ZERO,
            l37: Money::ZERO,
            l38: Money::ZERO,
            l39: Money::ZERO,
            l40: Money::ZERO,
            l41: Rate::ZERO,
            l42: Money::ZERO,
            l43: Money::ZERO,
            l44: Money::ZERO,
            scha_re_tax_adj: Money::ZERO,
            scha_mort_adj: Money::ZERO,
        }
    }
}

struct Part2To4Result {
    l12_a: Money,
    l12_b: Money,
    l13: Money,
    l14: Money,
    l15: Money,
    l23_a: Money,
    l23_b: Money,
    l24: Money,
    l26: Money,
    l27: Money,
    l28: Money,
    l32: Money,
    l33: Money,
    l34: Money,
    l35: Money,
    l36: Money,
    l43: Money,
    l44: Money,
}

#[allow(clippy::too_many_arguments)]
fn eval_part2_to_part4(
    l7: Rate,
    l8: Money,
    l9_a: Money,
    l9_b: Money,
    l10_b: Money,
    l11_a: Money,
    l11_b: Money,
    l16_b: Money,
    l17_a: Money,
    l17_b: Money,
    l18_a: Money,
    l18_b: Money,
    l19_a: Money,
    l19_b: Money,
    l20_a: Money,
    l20_b: Money,
    l21_a: Money,
    l21_b: Money,
    l22_a: Money,
    l22_b: Money,
    l25: Money,
    l29: Money,
    l30: Money,
    l31: Money,
    l35_override: Money,
) -> Part2To4Result {
    let l12_a = l9_a + l11_a;
    let l12_b = l9_b + l10_b + l11_b;
    let l13 = l12_b.mul_rate_dollars(l7);
    let l14 = l12_a + l13;
    let l15 = (l8 - l14).non_negative();

    let l23_a = l17_a + l18_a + l19_a + l20_a + l21_a + l22_a;
    let l23_b = l16_b + l17_b + l18_b + l19_b + l20_b + l21_b + l22_b;
    let l24 = l23_b.mul_rate_dollars(l7);
    let l26 = l23_a + l24 + l25;
    let l27 = l15.min(l26);
    let l28 = (l15 - l27).non_negative();

    let l32 = l29 + l30 + l31;
    let l33 = l28.min(l32);
    let l34 = l14 + l27 + l33;
    let l35 = l35_override;
    let l36 = (l34 - l35).non_negative();

    let l43 = (l26 - l27).non_negative();
    let l44 = (l32 - l33).non_negative();

    Part2To4Result {
        l12_a,
        l12_b,
        l13,
        l14,
        l15,
        l23_a,
        l23_b,
        l24,
        l26,
        l27,
        l28,
        l32,
        l33,
        l34,
        l35,
        l36,
        l43,
        l44,
    }
}

fn eval_home(c: &EvalContext, h: usize, emit_diags: bool) -> F8829Eval {
    if !is_home_active(c, h) {
        return F8829Eval::default();
    }
    let p = &Batch3Params::load().f8829;
    let params = Params::load();
    let hp = format!("us.f8829.{h}");
    let schc_idx = c.get_integer(&format!("{hp}.schc_idx")).max(0) as usize;
    let l1 = area_or_num(c, &format!("{hp}.business_sqft"));
    let l2 = area_or_num(c, &format!("{hp}.total_sqft"));

    if emit_diags && c.get_money(&format!("{hp}.mip_home_total")) > Money::ZERO {
        c.emit_unsupported(
            "Mortgage insurance premiums (MIP) are not deductible on TY2025 Form 8829",
            vec![format!("{hp}.mip_home_total")],
            Some(CITE.into()),
        );
    }

    if l2.numerator() <= 0 {
        if emit_diags {
            c.emit_error(
                "Form 8829 Line 2 (total area of home) must be greater than zero",
                vec![format!("{hp}.total_sqft")],
                Some(CITE.into()),
            );
        }
        return F8829Eval {
            active: true,
            l1,
            l2,
            ..F8829Eval::default()
        };
    }

    if emit_diags {
        for flag in [
            "has_mixed_daycare",
            "has_parsonage_allowance",
            "is_partnership_or_schedule_f",
        ] {
            if c.get_bool(&format!("{hp}.{flag}")) {
                unsupported(c, &format!("{hp}.{flag}"), CITE);
            }
        }
    }

    let l3 = Rate::new(
        l1.numerator() * l2.denominator(),
        l1.denominator() * l2.numerator(),
    );

    let is_daycare = c.get_bool(&format!("{hp}.is_daycare_nonexclusive"));
    let (l4, l5, l6, l7) = if is_daycare {
        let days = c.get_integer(&format!("{hp}.daycare_days")).max(0);
        let hours = c.get_integer(&format!("{hp}.daycare_hours_per_day")).max(0);
        let avail_days = c
            .get(&format!("{hp}.daycare_days_available"))
            .as_integer()
            .unwrap_or(p.days_in_year)
            .max(1);
        let hrs = days * hours;
        let denom = p.hours_per_day * avail_days;
        let l4_r = Rate::new(i128::from(hrs), 1);
        let l5_r = Rate::new(i128::from(denom), 1);
        let l6_r = Rate::new(i128::from(hrs), i128::from(denom));
        let l7_r = l3 * l6_r;
        (l4_r, l5_r, l6_r, l7_r)
    } else {
        (Rate::ZERO, Rate::ZERO, Rate::ZERO, l3)
    };

    let l29_schc = if schc_idx < MAX_BUSINESSES {
        c.get_money(&format!("us.schc.{schc_idx}.l29"))
    } else {
        Money::ZERO
    };
    let l8 = (l29_schc + c.get_money(&format!("{hp}.non_home_alloc_gain"))
        - c.get_money(&format!("{hp}.non_home_alloc_loss")))
    .non_negative();

    let l9_a = c.get_money(&format!("{hp}.casualty_loss_a")).non_negative();
    let l9_b = c.get_money(&format!("{hp}.casualty_loss_b")).non_negative();
    let excess_casualty = c
        .get_money(&format!("{hp}.excess_casualty_loss"))
        .non_negative();
    let l29 = excess_casualty.mul_rate_dollars(l7);
    let l35_override = c
        .get_money(&format!("{hp}.l35_casualty_override"))
        .non_negative();

    if emit_diags
        && (l9_a > Money::ZERO
            || l9_b > Money::ZERO
            || l29 > Money::ZERO
            || l35_override > Money::ZERO)
    {
        c.emit_unsupported(
            "Form 8829 casualty loss coordination with Form 4684 (Lines 9, 29, 35) is outside TY2025 core scope",
            vec![format!("{hp}.l9")],
            Some(CITE.into()),
        );
    }

    let step1_agi = compute_agi_with_home_ded(c, schc_idx, Money::ZERO);
    let itemizes = estimated_itemizes(c, step1_agi);

    // Line 10 & Line 16: Mortgage interest (NO TY2026 MIP)
    let mort_total = c
        .get_money(&format!("{hp}.mortgage_interest_home_total"))
        .non_negative();
    let mort_incl_in_scha = c.get_bool(&format!("{hp}.mortgage_included_in_scha"));
    let mort_ratio = if mort_incl_in_scha {
        c.get_rate("us.scha.ws.mortgage.l14")
            .filter(|r| *r > Rate::ZERO)
            .unwrap_or(Rate::new(1, 1))
    } else {
        c.get_rate(&format!("{hp}.mortgage_allowable_ratio"))
            .unwrap_or(Rate::new(1, 1))
    };
    let acq_mort = mort_total.mul_rate_dollars(mort_ratio);

    let (l10_b, l16_b, scha_mort_adj) = if itemizes {
        let biz_mort = acq_mort.mul_rate_dollars(l7);
        let mort_adj = if mort_incl_in_scha {
            -biz_mort
        } else {
            acq_mort - biz_mort
        };
        (acq_mort, Money::ZERO, mort_adj)
    } else {
        (Money::ZERO, acq_mort, Money::ZERO)
    };

    // Part III Depreciation (Lines 37–42 -> Line 30)
    let adj_basis = c
        .get_money(&format!("{hp}.home_adjusted_basis"))
        .non_negative();
    let l37 = match c.get(&format!("{hp}.home_fmv_at_first_use")).as_money() {
        Some(fmv) => adj_basis.min(fmv.non_negative()),
        None => adj_basis,
    };
    let l38 = c
        .get_money(&format!("{hp}.land_value_at_first_use"))
        .non_negative();
    let l39 = (l37 - l38).non_negative();
    let l40 = l39.mul_rate_dollars(l7);

    let has_imp = c.get_bool(&format!("{hp}.has_post_start_improvements"));
    let stopped_early = c.get_bool(&format!("{hp}.stopped_business_use_before_year_end"));
    let first_use = parse_date_opt(c, &format!("{hp}.first_business_use_date"));

    if emit_diags {
        if has_imp {
            unsupported(c, &format!("{hp}.has_post_start_improvements"), CITE);
        }
        if stopped_early {
            unsupported(
                c,
                &format!("{hp}.stopped_business_use_before_year_end"),
                CITE,
            );
        }
    }

    let l41 = if let Some(override_rate) =
        c.get_rate(&format!("{hp}.prior_table_depreciation_rate"))
    {
        override_rate
    } else if l40 <= Money::ZERO || has_imp || stopped_early {
        Rate::ZERO
    } else if let Some(d) = first_use {
        if d < p.earliest_39yr_macrs_date {
            if emit_diags {
                c.emit_unsupported(
                    "Home placed in business service before May 13, 1993 uses 31.5-year MACRS (outside TY2025 core scope)",
                    vec![format!("{hp}.first_business_use_date")],
                    Some(CITE.into()),
                );
            }
            Rate::ZERO
        } else if d.year < TAX_YEAR {
            p.prior_year_39yr_rate
        } else if d.year == TAX_YEAR {
            let m_idx = (d.month.clamp(1, 12) - 1) as usize;
            if emit_diags {
                c.emit_info(
                    "Home first placed in business service in 2025: 39-year MACRS mid-month deduction computed on Form 8829 Part III (note Form 4562 reporting requirement)",
                    vec![format!("{hp}.first_business_use_date")],
                    Some(CITE.into()),
                );
            }
            p.macrs_39yr_y1_rates[m_idx]
        } else {
            Rate::ZERO
        }
    } else {
        Rate::ZERO
    };
    let l42 = l40.mul_rate_dollars(l41);
    let l30 = l42;

    // Operating expenses Lines 18–22, 25, 31
    let l18_a = c.get_money(&format!("{hp}.insurance_a")).non_negative();
    let l18_b = c.get_money(&format!("{hp}.insurance_b")).non_negative();
    let l19_a = c.get_money(&format!("{hp}.rent_a")).non_negative();
    let l19_b = c.get_money(&format!("{hp}.rent_b")).non_negative();
    let l20_a = c.get_money(&format!("{hp}.repairs_a")).non_negative();
    let l20_b = c.get_money(&format!("{hp}.repairs_b")).non_negative();
    let l21_a = c.get_money(&format!("{hp}.utilities_a")).non_negative();
    let l21_b = c.get_money(&format!("{hp}.utilities_b")).non_negative();
    let l22_a = c.get_money(&format!("{hp}.other_a")).non_negative();
    let l22_b = c.get_money(&format!("{hp}.other_b")).non_negative();
    let l25 = c
        .get_money(&format!("{hp}.prior_operating_carryover"))
        .non_negative();
    let l31 = c
        .get_money(&format!("{hp}.prior_depreciation_carryover"))
        .non_negative();

    // Line 11 & Line 11 Worksheet + Iteration Instructions (TY2025 $40,000 / $20,000 SALT cap)
    let home_re_tax = c
        .get_money(&format!("{hp}.real_estate_taxes_home_total"))
        .non_negative();
    let taxes_incl_in_scha = c.get_bool(&format!("{hp}.taxes_included_in_scha"));
    let personal_salt_non_home = c.get_money("us.scha.l5a")
        + c.get_money("us.scha.l5b_personal_base")
        + c.get_money("us.scha.l5c");
    let ws_l5 = if taxes_incl_in_scha {
        personal_salt_non_home
    } else {
        personal_salt_non_home + home_re_tax
    };
    let ws_l6 = home_re_tax.mul_rate_dollars(l7);
    let ws_l7a = (ws_l5 - ws_l6).non_negative();

    let fs = status(c);
    let mfs_div = if fs == FilingStatus::Mfs {
        i128::from(params.salt.mfs_divisor)
    } else {
        1
    };
    let div_rate = Rate::new(1, mfs_div);
    let salt_floor = params.salt.floor.mul_rate_dollars(div_rate);
    let salt_max_cap = params.salt.cap.mul_rate_dollars(div_rate);
    let salt_thr = *params.salt.phase_down_threshold.get(fs);
    let salt_excl = c.sum_money("us.scha.salt_exclusions.*");

    let (l11_a, l11_b, l17_a, l17_b, ws_l8, ws_l9, ws_l10, ws_l11, scha_re_tax_adj) = if !itemizes {
        (
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            home_re_tax,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
        )
    } else {
        let re_adj = if taxes_incl_in_scha {
            -ws_l6
        } else {
            (home_re_tax - ws_l6).non_negative()
        };
        if ws_l5 <= salt_floor {
            (
                Money::ZERO,
                home_re_tax,
                Money::ZERO,
                Money::ZERO,
                Money::ZERO,
                Money::ZERO,
                Money::ZERO,
                Money::ZERO,
                re_adj,
            )
        } else {
            let mut cur_ws_l8 = salt_floor;
            let mut prev_magi = Money::ZERO;
            let mut final_ws_l9 = Money::ZERO;
            let mut final_l11_a = Money::ZERO;
            let mut final_l17_a = ws_l6;

            for iter_idx in 0..p.max_iterations {
                let l9_cur = (cur_ws_l8 - ws_l7a).non_negative();
                let l11_a_cur = ws_l6.min(l9_cur);
                let l17_a_cur = (ws_l6 - l11_a_cur).non_negative();

                let cur = eval_part2_to_part4(
                    l7,
                    l8,
                    l9_a,
                    l9_b,
                    l10_b,
                    l11_a_cur,
                    Money::ZERO,
                    l16_b,
                    l17_a_cur,
                    Money::ZERO,
                    l18_a,
                    l18_b,
                    l19_a,
                    l19_b,
                    l20_a,
                    l20_b,
                    l21_a,
                    l21_b,
                    l22_a,
                    l22_b,
                    l25,
                    l29,
                    l30,
                    l31,
                    l35_override,
                );

                let magi_k = compute_agi_with_home_ded(c, schc_idx, cur.l36) + salt_excl;
                let excess = (magi_k - salt_thr).non_negative();
                let red = excess.mul_rate_dollars(params.salt.phase_down_rate);
                let raw_cap = (params.salt.cap - red).max(params.salt.floor);
                let next_ws_l8 = raw_cap.mul_rate_dollars(div_rate);

                final_ws_l9 = l9_cur;
                final_l11_a = l11_a_cur;
                final_l17_a = l17_a_cur;

                if next_ws_l8 == cur_ws_l8
                    && (iter_idx == 0 || (magi_k - prev_magi).abs() <= p.iteration_tolerance)
                {
                    break;
                }
                if iter_idx > 0
                    && (magi_k - prev_magi).abs() <= p.iteration_tolerance
                    && (next_ws_l8 - cur_ws_l8).abs() <= p.iteration_tolerance
                {
                    cur_ws_l8 = next_ws_l8;
                    final_ws_l9 = (cur_ws_l8 - ws_l7a).non_negative();
                    final_l11_a = ws_l6.min(final_ws_l9);
                    final_l17_a = (ws_l6 - final_l11_a).non_negative();
                    break;
                }
                cur_ws_l8 = next_ws_l8.min(salt_max_cap).max(salt_floor);
                prev_magi = magi_k;
            }
            (
                final_l11_a,
                Money::ZERO,
                final_l17_a,
                Money::ZERO,
                cur_ws_l8,
                final_ws_l9,
                final_l11_a,
                final_l17_a,
                re_adj,
            )
        }
    };

    let p24 = eval_part2_to_part4(
        l7,
        l8,
        l9_a,
        l9_b,
        l10_b,
        l11_a,
        l11_b,
        l16_b,
        l17_a,
        l17_b,
        l18_a,
        l18_b,
        l19_a,
        l19_b,
        l20_a,
        l20_b,
        l21_a,
        l21_b,
        l22_a,
        l22_b,
        l25,
        l29,
        l30,
        l31,
        l35_override,
    );

    F8829Eval {
        active: true,
        l1,
        l2,
        l3,
        l4,
        l5,
        l6,
        l7,
        l8,
        l9_a,
        l9_b,
        l10_b,
        l11_a,
        l11_b,
        ws_l5,
        ws_l6,
        ws_l7a,
        ws_l8,
        ws_l9,
        ws_l10,
        ws_l11,
        l12_a: p24.l12_a,
        l12_b: p24.l12_b,
        l13: p24.l13,
        l14: p24.l14,
        l15: p24.l15,
        l16_b,
        l17_a,
        l17_b,
        l18_a,
        l18_b,
        l19_a,
        l19_b,
        l20_a,
        l20_b,
        l21_a,
        l21_b,
        l22_a,
        l22_b,
        l23_a: p24.l23_a,
        l23_b: p24.l23_b,
        l24: p24.l24,
        l25,
        l26: p24.l26,
        l27: p24.l27,
        l28: p24.l28,
        l29,
        l30,
        l31,
        l32: p24.l32,
        l33: p24.l33,
        l34: p24.l34,
        l35: p24.l35,
        l36: p24.l36,
        l37,
        l38,
        l39,
        l40,
        l41,
        l42,
        l43: p24.l43,
        l44: p24.l44,
        scha_re_tax_adj,
        scha_mort_adj,
    }
}

const HOME_INPUT_FIELDS: &[&str] = &[
    "schc_idx",
    "business_sqft",
    "total_sqft",
    "is_daycare_nonexclusive",
    "daycare_days",
    "daycare_hours_per_day",
    "daycare_days_available",
    "has_mixed_daycare",
    "non_home_alloc_gain",
    "non_home_alloc_loss",
    "casualty_loss_a",
    "casualty_loss_b",
    "excess_casualty_loss",
    "l35_casualty_override",
    "mortgage_interest_home_total",
    "mortgage_allowable_ratio",
    "mip_home_total",
    "real_estate_taxes_home_total",
    "taxes_included_in_scha",
    "mortgage_included_in_scha",
    "insurance_a",
    "insurance_b",
    "rent_a",
    "rent_b",
    "repairs_a",
    "repairs_b",
    "utilities_a",
    "utilities_b",
    "other_a",
    "other_b",
    "prior_operating_carryover",
    "prior_depreciation_carryover",
    "home_adjusted_basis",
    "home_fmv_at_first_use",
    "land_value_at_first_use",
    "first_business_use_date",
    "stopped_business_use_before_year_end",
    "has_post_start_improvements",
    "prior_table_depreciation_rate",
    "has_parsonage_allowance",
    "is_partnership_or_schedule_f",
];

fn home_deps(h: usize) -> Vec<String> {
    let hp = format!("us.f8829.{h}");
    let mut deps = vec![
        "us.filing_status".into(),
        "us.scha.itemize_election".into(),
        "us.spouse.itemizes_separate".into(),
        "us.spouse.lived_apart_all_year".into(),
        "us.w2.*.box3".into(),
        "us.w2.*.box7".into(),
        "us.w2.*.owner".into(),
        "us.documents.early_savings_penalty".into(),
        "us.f1040.l1a".into(),
        "us.f1040.l1b".into(),
        "us.f1040.l1c".into(),
        "us.f1040.l1d".into(),
        "us.f1040.l1g".into(),
        "us.f1040.l1h".into(),
        "us.f1040.l2a".into(),
        "us.f1040.l2b".into(),
        "us.f1040.l3b".into(),
        "us.ira.taxpayer.distributions".into(),
        "us.ira.taxpayer.conversions".into(),
        "us.ira.spouse.distributions".into(),
        "us.ira.spouse.conversions".into(),
        "us.f1040.l5b".into(),
        "us.f1040.l6a".into(),
        "us.f1040.l7a".into(),
        "us.sch1.l1".into(),
        "us.sch1.l2a".into(),
        "us.sch1.l4".into(),
        "us.sch1.l7".into(),
        "us.sch1.l8z".into(),
        "us.sch1.l11".into(),
        "us.sch1.l13".into(),
        "us.sch1.l18".into(),
        "us.sch1.l19a".into(),
        "us.sch1.l23".into(),
        "us.sch1.l25".into(),
        "us.scha.l1".into(),
        "us.scha.l5a".into(),
        "us.scha.l5b_personal_base".into(),
        "us.scha.l5c".into(),
        "us.scha.l6".into(),
        "us.scha.l8a_personal_base".into(),
        "us.scha.l8b".into(),
        "us.scha.l8c".into(),
        "us.scha.ws.charity.l6".into(),
        "us.scha.ws.charity.l7".into(),
        "us.scha.ws.charity.l8".into(),
        "us.scha.ws.charity.l9".into(),
        "us.scha.ws.charity.l10".into(),
        "us.scha.salt_exclusions.*".into(),
        "us.scha.ws.mortgage.l14".into(),
    ];
    for field in HOME_INPUT_FIELDS {
        deps.push(format!("{hp}.{field}"));
    }
    for idx in 0..MAX_BUSINESSES {
        deps.push(format!("us.schc.{idx}.l29"));
        deps.push(format!("us.schc.{idx}.ws.sm.l2"));
        deps.push(format!("us.schc.{idx}.exp.l30"));
        deps.push(format!("us.schc.{idx}.home.method"));
        deps.push(format!("us.schc.{idx}.owner"));
    }
    deps
}

/// Registers TY2025 Form 8829 (`us.f8829.<h>.*`), `us.f8829.for_schc.<idx>.l36`, and
/// Schedule A coordination adjustment nodes.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.f8829.*.schc_idx", "Target Schedule C business index"),
        (
            "us.f8829.*.business_sqft",
            "Area of home used regularly and exclusively for business",
        ),
        ("us.f8829.*.total_sqft", "Total area of home"),
        (
            "us.f8829.*.is_daycare_nonexclusive",
            "Daycare facility non-exclusive space election",
        ),
        ("us.f8829.*.daycare_days", "Days daycare operated in 2025"),
        (
            "us.f8829.*.daycare_hours_per_day",
            "Hours per day daycare operated",
        ),
        (
            "us.f8829.*.daycare_days_available",
            "Days home was available for daycare in 2025",
        ),
        (
            "us.f8829.*.has_mixed_daycare",
            "Mixed exclusive and non-exclusive daycare spaces (unsupported)",
        ),
        (
            "us.f8829.*.non_home_alloc_gain",
            "Schedule C / Form 4797 gain allocable to home business use",
        ),
        (
            "us.f8829.*.non_home_alloc_loss",
            "Schedule C / Form 4797 loss not allocable to home use",
        ),
        (
            "us.f8829.*.casualty_loss_a",
            "Direct casualty loss (Form 8829 line 9a)",
        ),
        (
            "us.f8829.*.casualty_loss_b",
            "Indirect casualty loss (Form 8829 line 9b)",
        ),
        (
            "us.f8829.*.excess_casualty_loss",
            "Excess casualty loss (Form 8829 line 29)",
        ),
        (
            "us.f8829.*.l35_casualty_override",
            "Casualty portion of home office deduction (line 35)",
        ),
        (
            "us.f8829.*.mortgage_interest_home_total",
            "Total home mortgage interest",
        ),
        (
            "us.f8829.*.mortgage_allowable_ratio",
            "Allowable acquisition-debt ratio for home mortgage",
        ),
        (
            "us.f8829.*.mip_home_total",
            "Total home mortgage insurance premiums (unsupported on TY2025)",
        ),
        (
            "us.f8829.*.real_estate_taxes_home_total",
            "Total home real estate taxes",
        ),
        (
            "us.f8829.*.taxes_included_in_scha",
            "Whether home real estate tax is already entered on Schedule A",
        ),
        (
            "us.f8829.*.mortgage_included_in_scha",
            "Whether home mortgage interest is already entered on Form 1098 / Schedule A",
        ),
        ("us.f8829.*.insurance_a", "Direct home insurance (line 18a)"),
        (
            "us.f8829.*.insurance_b",
            "Indirect home insurance (line 18b)",
        ),
        ("us.f8829.*.rent_a", "Direct home rent (line 19a)"),
        ("us.f8829.*.rent_b", "Indirect home rent (line 19b)"),
        (
            "us.f8829.*.repairs_a",
            "Direct home repairs and maintenance (line 20a)",
        ),
        (
            "us.f8829.*.repairs_b",
            "Indirect home repairs and maintenance (line 20b)",
        ),
        ("us.f8829.*.utilities_a", "Direct home utilities (line 21a)"),
        (
            "us.f8829.*.utilities_b",
            "Indirect home utilities (line 21b)",
        ),
        (
            "us.f8829.*.other_a",
            "Direct other home expenses (line 22a)",
        ),
        (
            "us.f8829.*.other_b",
            "Indirect other home expenses (line 22b)",
        ),
        (
            "us.f8829.*.prior_operating_carryover",
            "Prior-year operating expense carryover (line 25)",
        ),
        (
            "us.f8829.*.prior_depreciation_carryover",
            "Prior-year excess casualty/depreciation carryover (line 31)",
        ),
        (
            "us.f8829.*.home_adjusted_basis",
            "Adjusted basis of home (line 37)",
        ),
        (
            "us.f8829.*.home_fmv_at_first_use",
            "FMV of home at first business use (line 37)",
        ),
        (
            "us.f8829.*.land_value_at_first_use",
            "Value of land (line 38)",
        ),
        (
            "us.f8829.*.first_business_use_date",
            "Date home first used for business",
        ),
        (
            "us.f8829.*.stopped_business_use_before_year_end",
            "Stopped using home for business before Dec 31, 2025",
        ),
        (
            "us.f8829.*.has_post_start_improvements",
            "Home has post-start additions or improvements",
        ),
        (
            "us.f8829.*.prior_table_depreciation_rate",
            "Pub 946 optional MACRS depreciation table rate",
        ),
        (
            "us.f8829.*.has_parsonage_allowance",
            "Tax-exempt housing or parsonage allowance (§ 265(a)(6))",
        ),
        (
            "us.f8829.*.is_partnership_or_schedule_f",
            "Partnership or Schedule F home office (unsupported)",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    let mut all_deps = Vec::new();
    for h in 0..MAX_HOMES {
        let deps = home_deps(h);
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        all_deps.push(format!("us.f8829.{h}.active"));
        all_deps.push(format!("us.f8829.{h}.schc_idx"));
        all_deps.push(format!("us.f8829.{h}.l36"));
        all_deps.push(format!("us.f8829.{h}.scha_re_tax_adj"));
        all_deps.push(format!("us.f8829.{h}.scha_mort_adj"));

        let hp = format!("us.f8829.{h}");

        bool_node(
            g,
            &format!("{hp}.active"),
            &format!("Form 8829 ({h}) active"),
            "Whether Form 8829 instance is active",
            CITE,
            &dep_refs,
            move |c| eval_home(c, h, false).active,
        )?;

        for (line_name, getter) in [
            ("l1", (|e: &F8829Eval| e.l1) as fn(&F8829Eval) -> Rate),
            ("l2", (|e: &F8829Eval| e.l2) as fn(&F8829Eval) -> Rate),
            ("l3", (|e: &F8829Eval| e.l3) as fn(&F8829Eval) -> Rate),
            ("l4", (|e: &F8829Eval| e.l4) as fn(&F8829Eval) -> Rate),
            ("l5", (|e: &F8829Eval| e.l5) as fn(&F8829Eval) -> Rate),
            ("l6", (|e: &F8829Eval| e.l6) as fn(&F8829Eval) -> Rate),
            ("l7", (|e: &F8829Eval| e.l7) as fn(&F8829Eval) -> Rate),
            ("l41", (|e: &F8829Eval| e.l41) as fn(&F8829Eval) -> Rate),
        ] {
            node(
                g,
                &format!("{hp}.{line_name}"),
                &format!("Form 8829 ({h}) {line_name}"),
                "Form 8829 percentage/area factor",
                CITE,
                &dep_refs,
                move |c| Value::Rate(getter(&eval_home(c, h, false))),
            )?;
        }

        macro_rules! f8829_money {
            ($line:literal, $field:ident, $label:expr, $emit:expr) => {
                money(
                    g,
                    &format!("{hp}.{}", $line),
                    &format!("Form 8829 ({h}) {}: {}", $line, $label),
                    $label,
                    CITE,
                    &dep_refs,
                    move |c| eval_home(c, h, $emit).$field,
                )?;
            };
        }

        f8829_money!("l8", l8, "Tentative profit limit", false);
        f8829_money!("l9.a", l9_a, "Direct casualty loss", false);
        f8829_money!("l9.b", l9_b, "Indirect casualty loss", false);
        f8829_money!("l10.b", l10_b, "Deductible mortgage interest", false);
        f8829_money!(
            "l11.a",
            l11_a,
            "Direct-tier real estate taxes (Line 11 WS)",
            false
        );
        f8829_money!("l11.b", l11_b, "Indirect real estate taxes", false);
        f8829_money!(
            "ws.l5",
            ws_l5,
            "Line 11 WS total personal + home SALT",
            false
        );
        f8829_money!(
            "ws.l6",
            ws_l6,
            "Line 11 WS business portion of RE tax",
            false
        );
        f8829_money!("ws.l7a", ws_l7a, "Line 11 WS personal SALT", false);
        f8829_money!("ws.l8", ws_l8, "Line 11 WS SALT cap", false);
        f8829_money!("ws.l9", ws_l9, "Line 11 WS remaining SALT headroom", false);
        f8829_money!(
            "ws.l10",
            ws_l10,
            "Line 11 WS allowable Tier 1 RE tax",
            false
        );
        f8829_money!(
            "ws.l11",
            ws_l11,
            "Line 11 WS excess RE tax to Line 17",
            false
        );
        f8829_money!("l12.a", l12_a, "Tier 1 direct subtotal", false);
        f8829_money!("l12.b", l12_b, "Tier 1 indirect subtotal", false);
        f8829_money!("l13", l13, "Allowable indirect Tier 1", false);
        f8829_money!("l14", l14, "Allowable Tier 1 total", false);
        f8829_money!("l15", l15, "Remaining income limit after Tier 1", false);
        f8829_money!("l16.b", l16_b, "Excess mortgage interest", false);
        f8829_money!(
            "l17.a",
            l17_a,
            "Excess real estate taxes (direct business)",
            false
        );
        f8829_money!("l17.b", l17_b, "Excess real estate taxes (indirect)", false);
        f8829_money!("l18.a", l18_a, "Direct insurance", false);
        f8829_money!("l18.b", l18_b, "Indirect insurance", false);
        f8829_money!("l19.a", l19_a, "Direct rent", false);
        f8829_money!("l19.b", l19_b, "Indirect rent", false);
        f8829_money!("l20.a", l20_a, "Direct repairs and maintenance", false);
        f8829_money!("l20.b", l20_b, "Indirect repairs and maintenance", false);
        f8829_money!("l21.a", l21_a, "Direct utilities", false);
        f8829_money!("l21.b", l21_b, "Indirect utilities", false);
        f8829_money!("l22.a", l22_a, "Direct other operating expenses", false);
        f8829_money!("l22.b", l22_b, "Indirect other operating expenses", false);
        f8829_money!("l23.a", l23_a, "Total direct operating expenses", false);
        f8829_money!("l23.b", l23_b, "Total indirect operating expenses", false);
        f8829_money!("l24", l24, "Allowable indirect operating expenses", false);
        f8829_money!("l25", l25, "Operating expense carryover from 2024", false);
        f8829_money!("l26", l26, "Total tentative operating expenses", false);
        f8829_money!("l27", l27, "Allowable operating expenses", false);
        f8829_money!(
            "l28",
            l28,
            "Limit on excess casualty and depreciation",
            false
        );
        f8829_money!("l29", l29, "Excess casualty loss", false);
        f8829_money!("l30", l30, "Depreciation of home (from line 42)", false);
        f8829_money!("l31", l31, "Depreciation carryover from 2024", false);
        f8829_money!(
            "l32",
            l32,
            "Total tentative casualty and depreciation",
            false
        );
        f8829_money!(
            "l33",
            l33,
            "Allowable excess casualty and depreciation",
            false
        );
        f8829_money!("l34", l34, "Total allowable home expenses", false);
        f8829_money!("l35", l35, "Casualty loss portion", false);
        f8829_money!(
            "l36",
            l36,
            "Allowable deduction for business use of home",
            true
        );
        f8829_money!("l37", l37, "Smaller of adjusted basis or FMV", false);
        f8829_money!("l38", l38, "Value of land", false);
        f8829_money!("l39", l39, "Basis of building", false);
        f8829_money!("l40", l40, "Business basis of building", false);
        f8829_money!("l42", l42, "Depreciation allowable", false);
        f8829_money!("l43", l43, "Operating expense carryover to 2026", false);
        f8829_money!(
            "l44",
            l44,
            "Excess casualty and depreciation carryover to 2026",
            false
        );
        f8829_money!(
            "scha_re_tax_adj",
            scha_re_tax_adj,
            "Schedule A line 5b personal RE tax adjustment",
            false
        );
        f8829_money!(
            "scha_mort_adj",
            scha_mort_adj,
            "Schedule A line 8a personal mortgage interest adjustment",
            false
        );
    }

    let all_refs: Vec<&str> = all_deps.iter().map(String::as_str).collect();
    for idx in 0..MAX_BUSINESSES {
        money(
            g,
            &format!("us.f8829.for_schc.{idx}.l36"),
            &format!("Form 8829 deduction routed to Schedule C #{idx}"),
            "Sum of active Form 8829 Line 36 deductions targeting this Schedule C business",
            CITE,
            &all_refs,
            move |c| {
                let mut total = Money::ZERO;
                for h in 0..MAX_HOMES {
                    if c.get_bool(&format!("us.f8829.{h}.active")) {
                        let target =
                            c.get_integer(&format!("us.f8829.{h}.schc_idx")).max(0) as usize;
                        if target == idx {
                            total += c.get_money(&format!("us.f8829.{h}.l36"));
                        }
                    }
                }
                total
            },
        )?;
    }
    money(
        g,
        "us.f8829.scha_re_tax_adjustment",
        "Form 8829 Schedule A line 5b adjustment",
        "Personal portion of home real estate taxes (or exclusion of ws.l6)",
        CITE,
        &all_refs,
        |c| {
            (0..MAX_HOMES)
                .map(|h| c.get_money(&format!("us.f8829.{h}.scha_re_tax_adj")))
                .sum()
        },
    )?;
    money(
        g,
        "us.f8829.scha_mortgage_adjustment",
        "Form 8829 Schedule A line 8a adjustment",
        "Personal portion of home mortgage interest",
        CITE,
        &all_refs,
        |c| {
            (0..MAX_HOMES)
                .map(|h| c.get_money(&format!("us.f8829.{h}.scha_mort_adj")))
                .sum()
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let defs: &[(&str, QuestionKind, &str, &str, bool)] = &[
        (
            "us.f8829.0.business_sqft",
            QuestionKind::Count,
            "Home office area used for business (sq ft, Form 8829 Line 1)",
            "Enter the square footage of your home used regularly and exclusively for business when using Form 8829 actual expenses.\nExample: Enter 200 for a 10×20 home office room.",
            true,
        ),
        (
            "us.f8829.0.total_sqft",
            QuestionKind::Count,
            "Total area of home (sq ft, Form 8829 Line 2)",
            "Enter the total square footage of your entire home.\nExample: Enter 2000 for a 2,000 sq ft home (200 / 2000 = 10%).",
            true,
        ),
    ];
    for (id, kind, label, help, adv) in defs {
        let mut q = QuestionDef::new(*id, *kind, "federal", *label)
            .with_help(*help)
            .with_citation(CITE)
            .with_stage("income")
            .with_topic("self_employment");
        q.advanced = *adv;
        interview.register_question(q);
    }
}
