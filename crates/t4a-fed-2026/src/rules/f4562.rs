//! Form 4562: Depreciation and Amortization (Including Information on Listed Property) — TY2026
//!
//! Citations: `irs.rp-25-32.2025 § 4.24`, `congress.pl119-21.2025 §§ 70301, 70306`,
//! `congress.usc26.2026 §§ 168(k), 168(n), 179, 280F`, `irs.dft.f4562.2026`, `irs.p946.2025`.

use super::*;
use crate::{Form4562Params, Phase2Params};
use t4a_money::ExactRate;
use t4a_tax_kernel::business_assets::{
    ListedPropertyInputKernel, compute_f4562_amortization_current_year,
    compute_f4562_bonus_depreciation, compute_f4562_listed_property, compute_f4562_macrs_table_y1,
    compute_f4562_sec179_biz_income_limit, compute_f4562_sec179_deduction,
    compute_f4562_sec179_dollar_limit, compute_f4562_sec179_item_elected,
    compute_f4562_sec179_reduction, compute_f4562_sec179_tentative, compute_f4562_sl_half_year_y1,
    compute_f4562_sl_mid_month_y1, compute_f4562_sl_mid_quarter_y1, quarter_from_month,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const C_F4562: &str = "irs.dft.f4562.2026; irs.p946.2025 Tables A-1..A-18; irs.rp-25-32.2025 § 4.24; congress.pl119-21.2025 §§ 70301, 70306";
const C_SEC179: &str = "irs.dft.f4562.2026 Part I lines 1-13; irs.rp-25-32.2025 § 4.24; congress.pl119-21.2025 § 70306; congress.usc26.2026 § 179";
const C_BONUS: &str = "irs.dft.f4562.2026 Part II lines 14a-16; congress.pl119-21.2025 § 70301; congress.usc26.2026 §§ 168(k), 168(n)";
const C_MACRS: &str = "irs.dft.f4562.2026 Part III lines 17-20e; irs.p946.2025 Tables A-1..A-18; irs.p527.2025 pp.14-16";
const C_LISTED: &str = "irs.dft.f4562.2026 Part V lines 24a-41; congress.usc26.2026 § 280F";
const C_AMORT: &str =
    "irs.dft.f4562.2026 Part VI lines 42-44; congress.usc26.2026 §§ 195, 197, 461(g)";

const GDS_LINES: [(&str, &str, i64); 10] = [
    ("l19a", "3-year property", 3),
    ("l19b", "5-year property", 5),
    ("l19c", "7-year property", 7),
    ("l19d", "10-year property", 10),
    ("l19e", "15-year property", 15),
    ("l19f", "20-year property", 20),
    ("l19g", "25-year property", 25),
    ("l19h", "50-year property", 50),
    ("l19i", "Residential rental property (27.5 yrs)", 27),
    ("l19j", "Nonresidential real property (39 yrs)", 39),
];

const ADS_LINES: [(&str, &str, i64); 5] = [
    ("l20a", "ADS Class life", 0),
    ("l20b", "ADS 12-year", 12),
    ("l20c", "ADS 30-year", 30),
    ("l20d", "ADS 40-year", 40),
    ("l20e", "ADS 50-year", 50),
];

fn fp() -> &'static Form4562Params {
    &Phase2Params::load().form_4562
}

fn get_money_either(c: &EvalContext, p: &str, alt: &str, suffix: &str) -> Money {
    let v = c.get_money(&format!("{p}.{suffix}"));
    if !v.is_zero() {
        v
    } else if !alt.is_empty() {
        c.get_money(&format!("{alt}.{suffix}"))
    } else {
        Money::ZERO
    }
}

fn get_bool_either(c: &EvalContext, p: &str, alt: &str, suffix: &str) -> bool {
    c.get_bool(&format!("{p}.{suffix}"))
        || (!alt.is_empty() && c.get_bool(&format!("{alt}.{suffix}")))
}

fn get_int_either(c: &EvalContext, p: &str, alt: &str, suffix: &str) -> i64 {
    let v = c.get_integer(&format!("{p}.{suffix}"));
    if v != 0 {
        v
    } else if !alt.is_empty() {
        c.get_integer(&format!("{alt}.{suffix}"))
    } else {
        0
    }
}

fn get_rate_either(c: &EvalContext, p: &str, alt: &str, suffix: &str) -> Option<Rate> {
    c.get(&format!("{p}.{suffix}"))
        .as_rate()
        .or_else(|| {
            if !alt.is_empty() {
                c.get(&format!("{alt}.{suffix}")).as_rate()
            } else {
                None
            }
        })
        .or_else(|| {
            let n = get_int_either(c, p, alt, suffix);
            if (1..=100).contains(&n) {
                Some(Rate::new(i128::from(n), 100))
            } else {
                None
            }
        })
}

fn get_str_either<'a>(c: &'a EvalContext, p: &str, alt: &str, suffix: &str) -> Option<&'a str> {
    c.get_str(&format!("{p}.{suffix}")).or_else(|| {
        if !alt.is_empty() {
            c.get_str(&format!("{alt}.{suffix}"))
        } else {
            None
        }
    })
}

fn quarter_from(quarter_in: i64, month: i64) -> i64 {
    quarter_from_month(quarter_in, month)
}

/// Computes Year 1 GDS deduction for a single row (`l19a`..`l19j`).
fn compute_gds_row(
    c: &EvalContext,
    p: &str,
    alt: &str,
    line: &str,
    row_prefix: &str,
    act_use_exact_sl: bool,
) -> (Money, Money) {
    let alt_row_prefix = row_prefix.replacen("gds.l", "gds.", 1);
    let get_m = |suf: &str| {
        let v = get_money_either(c, p, alt, &format!("{row_prefix}.{suf}"));
        if !v.is_zero() || alt_row_prefix == row_prefix {
            v
        } else {
            get_money_either(c, p, alt, &format!("{alt_row_prefix}.{suf}"))
        }
    };
    let get_i = |suf1: &str, suf2: &str| {
        let v1 = get_int_either(c, p, alt, &format!("{row_prefix}.{suf1}"));
        if v1 != 0 {
            return v1;
        }
        let v2 = get_int_either(c, p, alt, &format!("{row_prefix}.{suf2}"));
        if v2 != 0 || alt_row_prefix == row_prefix {
            return v2;
        }
        let v3 = get_int_either(c, p, alt, &format!("{alt_row_prefix}.{suf1}"));
        if v3 != 0 {
            v3
        } else {
            get_int_either(c, p, alt, &format!("{alt_row_prefix}.{suf2}"))
        }
    };
    let get_s = |suf: &str| {
        get_str_either(c, p, alt, &format!("{row_prefix}.{suf}")).or_else(|| {
            if alt_row_prefix != row_prefix {
                get_str_either(c, p, alt, &format!("{alt_row_prefix}.{suf}"))
            } else {
                None
            }
        })
    };
    let get_b = |suf: &str| {
        get_bool_either(c, p, alt, &format!("{row_prefix}.{suf}"))
            || (alt_row_prefix != row_prefix
                && get_bool_either(c, p, alt, &format!("{alt_row_prefix}.{suf}")))
    };

    let basis = get_m("basis");
    if basis.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }

    let year = get_i("placed_in_service_year", "year_placed_in_service");
    if year != 0 && year != 2026 {
        unsupported(
            c,
            &format!("{p}.{row_prefix}.placed_in_service_year"),
            C_MACRS,
        );
        return (basis, Money::ZERO);
    }

    let user_ded = get_m("user_deduction");
    if !user_ded.is_zero() {
        return (basis, user_ded);
    }

    let month = get_i("placed_in_service_month", "month_placed_in_service");
    let quarter_in = get_i("quarter", "quarter_placed_in_service");
    let convention = get_s("convention").unwrap_or("");
    let method = get_s("method").unwrap_or("");
    let use_exact_sl = act_use_exact_sl || get_b("use_exact_sl");
    let params = fp();

    let ded = match line {
        "l19i" => {
            if !(1..=12).contains(&month) {
                unsupported(
                    c,
                    &format!("{p}.{row_prefix}.placed_in_service_month"),
                    C_MACRS,
                );
                return (basis, Money::ZERO);
            }
            if use_exact_sl {
                Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), month, 660))
            } else {
                Money::from_cents(compute_f4562_macrs_table_y1(
                    basis.cents(),
                    to_exact(params.gds_27_5yr_mm_y1[(month - 1) as usize]),
                ))
            }
        }
        "l19j" => {
            if !(1..=12).contains(&month) {
                unsupported(
                    c,
                    &format!("{p}.{row_prefix}.placed_in_service_month"),
                    C_MACRS,
                );
                return (basis, Money::ZERO);
            }
            if use_exact_sl {
                Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), month, 936))
            } else {
                Money::from_cents(compute_f4562_macrs_table_y1(
                    basis.cents(),
                    to_exact(params.gds_39yr_mm_y1[(month - 1) as usize]),
                ))
            }
        }
        "l19h" => {
            let m = if (1..=12).contains(&month) { month } else { 1 };
            Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), m, 1200))
        }
        "l19g" => {
            if convention.eq_ignore_ascii_case("MQ") {
                let q = quarter_from(quarter_in, month);
                Money::from_cents(compute_f4562_sl_mid_quarter_y1(basis.cents(), q, 25))
            } else if use_exact_sl {
                Money::from_cents(compute_f4562_sl_half_year_y1(basis.cents(), 25))
            } else {
                Money::from_cents(compute_f4562_macrs_table_y1(
                    basis.cents(),
                    to_exact(params.sl_hy_y1_25yr),
                ))
            }
        }
        _ => {
            let is_mq = convention.eq_ignore_ascii_case("MQ");
            let is_sl = method.eq_ignore_ascii_case("SL") || method.eq_ignore_ascii_case("S/L");
            let is_150db = method.eq_ignore_ascii_case("150DB")
                || method.eq_ignore_ascii_case("150% DB")
                || line == "l19e"
                || line == "l19f";

            let years = match line {
                "l19a" => 3,
                "l19b" => 5,
                "l19c" => 7,
                "l19d" => 10,
                "l19e" => 15,
                "l19f" => 20,
                _ => 5,
            };

            if is_mq {
                let q = quarter_from(quarter_in, month);
                let q_idx = (q - 1) as usize;
                if is_sl {
                    Money::from_cents(compute_f4562_sl_mid_quarter_y1(basis.cents(), q, years))
                } else if is_150db {
                    // Pub 946 (2025) Tables A-15..A-18 / GDS 150% DB MQ Year 1
                    let rate = match years {
                        3 => Rate::percent(["43.75", "31.25", "18.75", "6.25"][q_idx]).unwrap(),
                        5 => Rate::percent(["26.25", "18.75", "11.25", "3.75"][q_idx]).unwrap(),
                        7 => Rate::percent(["18.75", "13.39", "8.04", "2.68"][q_idx]).unwrap(),
                        10 => Rate::percent(["13.13", "9.38", "5.63", "1.88"][q_idx]).unwrap(),
                        15 => params.gds_150db_mq_y1_15yr[q_idx],
                        _ => params.gds_150db_mq_y1_20yr[q_idx],
                    };
                    Money::from_cents(compute_f4562_macrs_table_y1(basis.cents(), to_exact(rate)))
                } else {
                    let rate = match years {
                        3 => params.gds_200db_mq_y1_3yr[q_idx],
                        5 => params.gds_200db_mq_y1_5yr[q_idx],
                        7 => params.gds_200db_mq_y1_7yr[q_idx],
                        _ => params.gds_200db_mq_y1_10yr[q_idx],
                    };
                    Money::from_cents(compute_f4562_macrs_table_y1(basis.cents(), to_exact(rate)))
                }
            } else if is_sl {
                if use_exact_sl {
                    Money::from_cents(compute_f4562_sl_half_year_y1(basis.cents(), years))
                } else {
                    let rate = match years {
                        3 => params.sl_hy_y1_3yr,
                        5 => params.sl_hy_y1_5yr,
                        7 => params.sl_hy_y1_7yr,
                        10 => params.sl_hy_y1_10yr,
                        15 => params.sl_hy_y1_15yr,
                        _ => params.sl_hy_y1_20yr,
                    };
                    Money::from_cents(compute_f4562_macrs_table_y1(basis.cents(), to_exact(rate)))
                }
            } else if is_150db {
                let rate = match years {
                    3 => params.gds_150db_hy_y1_3yr,
                    5 => params.gds_150db_hy_y1_5yr,
                    7 => params.gds_150db_hy_y1_7yr,
                    10 => params.gds_150db_hy_y1_10yr,
                    15 => params.gds_150db_hy_y1_15yr,
                    _ => params.gds_150db_hy_y1_20yr,
                };
                Money::from_cents(compute_f4562_macrs_table_y1(basis.cents(), to_exact(rate)))
            } else {
                let rate = match years {
                    3 => params.gds_200db_hy_y1_3yr,
                    5 => params.gds_200db_hy_y1_5yr,
                    7 => params.gds_200db_hy_y1_7yr,
                    _ => params.gds_200db_hy_y1_10yr,
                };
                Money::from_cents(compute_f4562_macrs_table_y1(basis.cents(), to_exact(rate)))
            }
        }
    };

    (basis, ded)
}

/// Computes Year 1 ADS deduction for a single row (`l20a`..`l20e`).
fn compute_ads_row(
    c: &EvalContext,
    p: &str,
    alt: &str,
    line: &str,
    row_prefix: &str,
    act_use_exact_sl: bool,
) -> (Money, Money) {
    let alt_row_prefix = row_prefix.replacen("ads.l", "ads.", 1);
    let get_m = |suf: &str| {
        let v = get_money_either(c, p, alt, &format!("{row_prefix}.{suf}"));
        if !v.is_zero() || alt_row_prefix == row_prefix {
            v
        } else {
            get_money_either(c, p, alt, &format!("{alt_row_prefix}.{suf}"))
        }
    };
    let get_i = |suf1: &str, suf2: &str| {
        let v1 = get_int_either(c, p, alt, &format!("{row_prefix}.{suf1}"));
        if v1 != 0 {
            return v1;
        }
        let v2 = get_int_either(c, p, alt, &format!("{row_prefix}.{suf2}"));
        if v2 != 0 || alt_row_prefix == row_prefix {
            return v2;
        }
        let v3 = get_int_either(c, p, alt, &format!("{alt_row_prefix}.{suf1}"));
        if v3 != 0 {
            v3
        } else {
            get_int_either(c, p, alt, &format!("{alt_row_prefix}.{suf2}"))
        }
    };
    let get_s = |suf: &str| {
        get_str_either(c, p, alt, &format!("{row_prefix}.{suf}")).or_else(|| {
            if alt_row_prefix != row_prefix {
                get_str_either(c, p, alt, &format!("{alt_row_prefix}.{suf}"))
            } else {
                None
            }
        })
    };
    let get_b = |suf: &str| {
        get_bool_either(c, p, alt, &format!("{row_prefix}.{suf}"))
            || (alt_row_prefix != row_prefix
                && get_bool_either(c, p, alt, &format!("{alt_row_prefix}.{suf}")))
    };

    let basis = get_m("basis");
    if basis.is_zero() {
        return (Money::ZERO, Money::ZERO);
    }

    let year = get_i("placed_in_service_year", "year_placed_in_service");
    if year != 0 && year != 2026 {
        unsupported(
            c,
            &format!("{p}.{row_prefix}.placed_in_service_year"),
            C_MACRS,
        );
        return (basis, Money::ZERO);
    }

    let user_ded = get_m("user_deduction");
    if !user_ded.is_zero() {
        return (basis, user_ded);
    }

    let month = get_i("placed_in_service_month", "month_placed_in_service");
    let quarter_in = get_i("quarter", "quarter_placed_in_service");
    let convention = get_s("convention").unwrap_or("");
    let use_exact_sl = act_use_exact_sl || get_b("use_exact_sl");
    let params = fp();

    let ded = match line {
        "l20c" => {
            if !(1..=12).contains(&month) {
                unsupported(
                    c,
                    &format!("{p}.{row_prefix}.placed_in_service_month"),
                    C_MACRS,
                );
                return (basis, Money::ZERO);
            }
            if use_exact_sl {
                Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), month, 720))
            } else {
                Money::from_cents(compute_f4562_macrs_table_y1(
                    basis.cents(),
                    to_exact(params.ads_30yr_mm_y1[(month - 1) as usize]),
                ))
            }
        }
        "l20d" => {
            if !(1..=12).contains(&month) {
                unsupported(
                    c,
                    &format!("{p}.{row_prefix}.placed_in_service_month"),
                    C_MACRS,
                );
                return (basis, Money::ZERO);
            }
            Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), month, 960))
        }
        "l20e" => {
            let m = if (1..=12).contains(&month) { month } else { 1 };
            Money::from_cents(compute_f4562_sl_mid_month_y1(basis.cents(), m, 1200))
        }
        "l20b" => {
            if convention.eq_ignore_ascii_case("MQ") {
                let q = quarter_from(quarter_in, month);
                Money::from_cents(compute_f4562_sl_mid_quarter_y1(basis.cents(), q, 12))
            } else if use_exact_sl {
                Money::from_cents(compute_f4562_sl_half_year_y1(basis.cents(), 12))
            } else {
                Money::from_cents(compute_f4562_macrs_table_y1(
                    basis.cents(),
                    to_exact(params.sl_hy_y1_12yr),
                ))
            }
        }
        _ => {
            let rec = get_i("recovery_period", "recovery_period_years");
            let years = if rec > 0 { rec } else { 10 };
            if convention.eq_ignore_ascii_case("MQ") {
                let q = quarter_from(quarter_in, month);
                Money::from_cents(compute_f4562_sl_mid_quarter_y1(basis.cents(), q, years))
            } else if !use_exact_sl {
                match years {
                    3 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_3yr),
                    )),
                    5 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_5yr),
                    )),
                    7 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_7yr),
                    )),
                    10 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_10yr),
                    )),
                    12 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_12yr),
                    )),
                    15 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_15yr),
                    )),
                    20 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_20yr),
                    )),
                    25 => Money::from_cents(compute_f4562_macrs_table_y1(
                        basis.cents(),
                        to_exact(params.sl_hy_y1_25yr),
                    )),
                    _ => Money::from_cents(compute_f4562_sl_half_year_y1(basis.cents(), years)),
                }
            } else {
                Money::from_cents(compute_f4562_sl_half_year_y1(basis.cents(), years))
            }
        }
    };

    (basis, ded)
}

/// Evaluation of one listed property item `v` (`0..4`).
/// Returns `(is_gt_50, business_basis_col_e, bonus_l25, macrs_col_h, sec179_col_i)`.
fn eval_listed_item(
    c: &EvalContext,
    p: &str,
    alt: &str,
    v: usize,
) -> (bool, Money, Money, Money, Money) {
    let prefixes = [
        format!("listed.{v}"),
        format!("listed.item.{v}"),
        format!("listed.gt50.{v}"),
        format!("listed.le50.{v}"),
    ];
    let get_m = |s1: &str, s2: &str| {
        for pref in &prefixes {
            let v1 = get_money_either(c, p, alt, &format!("{pref}.{s1}"));
            if !v1.is_zero() {
                return v1;
            }
            if s1 != s2 {
                let v2 = get_money_either(c, p, alt, &format!("{pref}.{s2}"));
                if !v2.is_zero() {
                    return v2;
                }
            }
        }
        Money::ZERO
    };
    let get_b = |s1: &str, s2: &str| {
        prefixes.iter().any(|pref| {
            get_bool_either(c, p, alt, &format!("{pref}.{s1}"))
                || (s1 != s2 && get_bool_either(c, p, alt, &format!("{pref}.{s2}")))
        })
    };
    let get_i = |s1: &str| {
        for pref in &prefixes {
            let v1 = get_int_either(c, p, alt, &format!("{pref}.{s1}"));
            if v1 != 0 {
                return v1;
            }
        }
        0
    };
    let get_r = |s1: &str, s2: &str| {
        for pref in &prefixes {
            if let Some(r) = get_rate_either(c, p, alt, &format!("{pref}.{s1}")) {
                return Some(r);
            }
            if s1 != s2
                && let Some(r) = get_rate_either(c, p, alt, &format!("{pref}.{s2}"))
            {
                return Some(r);
            }
        }
        None
    };
    let get_s = |s1: &str| {
        for pref in &prefixes {
            if let Some(s) = get_str_either(c, p, alt, &format!("{pref}.{s1}")) {
                return Some(s);
            }
        }
        None
    };

    let cost = get_m("cost", "cost");
    if cost.is_zero() {
        return (true, Money::ZERO, Money::ZERO, Money::ZERO, Money::ZERO);
    }

    let params = fp();
    let bus_pct = get_r("business_use_pct", "business_pct")
        .or_else(|| get_r("bus_use_pct", "bus_use_pct"))
        .unwrap_or(Rate::ONE);
    let is_gt_50 = bus_pct > params.listed_min_business_use_rate;
    let business_basis = cost.mul_rate_dollars(bus_pct);

    // IRC § 280F 2026 passenger automobile dollar limits: no TY2026 § 280F Rev. Proc. cached.
    if get_b("is_passenger_auto", "is_passenger_auto") {
        c.emit_unsupported(
            "IRC § 280F passenger automobile luxury depreciation caps are unsupported for TY2026 pending the 2026 § 280F Revenue Procedure",
            vec![format!("{p}.listed.{v}.is_passenger_auto")],
            Some(C_LISTED.into()),
        );
        return (
            is_gt_50,
            business_basis,
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
        );
    }

    let is_heavy_suv = get_b("is_heavy_suv", "is_heavy_suv");
    let claim_bonus = get_b("claim_bonus", "special_allowance_elected")
        && !get_bool_either(c, p, alt, "bonus.opt_out_all")
        && !get_bool_either(c, p, alt, "l14.elect_out");
    let rec_period = {
        let r = get_i("recovery_period");
        if r > 0 { r } else { 5 }
    };
    let rec_year = {
        let y = get_i("recovery_year");
        if y > 0 { y } else { 1 }
    };
    let method_conv = get_s("method_convention").unwrap_or("200DB/HY");

    let sl_rate = match rec_period {
        3 => params.sl_hy_y1_3yr,
        5 => params.sl_hy_y1_5yr,
        7 => params.sl_hy_y1_7yr,
        10 => params.sl_hy_y1_10yr,
        12 => params.sl_hy_y1_12yr,
        15 => params.sl_hy_y1_15yr,
        20 => params.sl_hy_y1_20yr,
        _ => Rate::new(1, i128::from(2 * rec_period)),
    };
    let is_sl = method_conv.contains("SL") || method_conv.contains("S/L");
    let is_150db = method_conv.contains("150");
    let macrs_rate = if is_sl {
        match rec_period {
            3 => params.sl_hy_y1_3yr,
            5 => params.sl_hy_y1_5yr,
            7 => params.sl_hy_y1_7yr,
            10 => params.sl_hy_y1_10yr,
            _ => Rate::new(1, i128::from(2 * rec_period)),
        }
    } else if is_150db {
        match rec_period {
            3 => params.gds_150db_hy_y1_3yr,
            5 => params.gds_150db_hy_y1_5yr,
            7 => params.gds_150db_hy_y1_7yr,
            10 => params.gds_150db_hy_y1_10yr,
            15 => params.gds_150db_hy_y1_15yr,
            _ => params.gds_150db_hy_y1_20yr,
        }
    } else {
        match rec_period {
            3 => params.gds_200db_hy_y1_3yr,
            5 => params.gds_200db_hy_y1_5yr,
            7 => params.gds_200db_hy_y1_7yr,
            _ => params.gds_200db_hy_y1_10yr,
        }
    };
    let bonus_rate = get_r("bonus_rate", "bonus_rate").unwrap_or(params.bonus_rate);
    let out = compute_f4562_listed_property(ListedPropertyInputKernel {
        cost_cents: cost.cents(),
        business_use_rate: to_exact(bus_pct),
        min_business_use_rate: to_exact(params.listed_min_business_use_rate),
        is_heavy_suv,
        suv_cap_cents: params.sec179_suv_cap.cents(),
        elected_sec179_cents: get_m("elected_sec179", "sec179_elected").cents(),
        claim_bonus,
        recovery_year: rec_year,
        bonus_rate: to_exact(bonus_rate),
        sl_rate: to_exact(sl_rate),
        macrs_rate: to_exact(macrs_rate),
        manual_depreciation_cents: get_m(
            "prior_or_manual_depreciation",
            "prior_or_manual_depreciation",
        )
        .cents(),
    });
    (
        out.is_gt_50,
        Money::from_cents(out.col_e_basis_cents),
        Money::from_cents(out.bonus_l25_cents),
        Money::from_cents(out.macrs_col_h_cents),
        Money::from_cents(out.sec179_col_i_cents),
    )
}

/// Evaluates one amortization row `a` (`0..4`).
fn eval_amort_item(c: &EvalContext, p: &str, alt: &str, a: usize) -> Money {
    let prefix = format!("amort.{a}");
    let item_prefix = format!("amort.item.{a}");
    let cost = {
        let v1 = get_money_either(c, p, alt, &format!("{prefix}.cost"));
        if !v1.is_zero() {
            v1
        } else {
            let v2 = get_money_either(c, p, alt, &format!("{item_prefix}.cost"));
            if !v2.is_zero() {
                v2
            } else {
                let v3 = get_money_either(c, p, alt, &format!("{prefix}.amortizable_amount"));
                if !v3.is_zero() {
                    v3
                } else {
                    get_money_either(c, p, alt, &format!("{item_prefix}.amortizable_amount"))
                }
            }
        }
    };
    if cost.is_zero() {
        return Money::ZERO;
    }
    let months = {
        let m1 = get_int_either(c, p, alt, &format!("{prefix}.months"));
        if m1 > 0 {
            m1
        } else {
            let m2 = get_int_either(c, p, alt, &format!("{item_prefix}.months"));
            if m2 > 0 {
                m2
            } else {
                let m3 = get_int_either(c, p, alt, &format!("{prefix}.period_months"));
                if m3 > 0 {
                    m3
                } else {
                    get_int_either(c, p, alt, &format!("{item_prefix}.period_months"))
                }
            }
        }
    };
    let mut cur_months = {
        let c1 = get_int_either(c, p, alt, &format!("{prefix}.current_year_months"));
        if c1 > 0 {
            c1
        } else {
            get_int_either(c, p, alt, &format!("{item_prefix}.current_year_months"))
        }
    };
    if cur_months <= 0 {
        let start = get_str_either(c, p, alt, &format!("{prefix}.start_date"))
            .or_else(|| get_str_either(c, p, alt, &format!("{item_prefix}.start_date")))
            .or_else(|| get_str_either(c, p, alt, &format!("{prefix}.date_begins")))
            .or_else(|| get_str_either(c, p, alt, &format!("{item_prefix}.date_begins")));
        if let Some(start) = start {
            let parts: Vec<&str> = start.split('-').collect();
            if parts.len() >= 2
                && parts[0] == "2026"
                && let Ok(m) = parts[1].parse::<i64>()
                && (1..=12).contains(&m)
            {
                cur_months = 12 - m + 1;
            }
        }
    }
    if cur_months <= 0 {
        cur_months = 12;
    }
    if months > 0 {
        Money::from_cents(compute_f4562_amortization_current_year(
            cost.cents(),
            cur_months,
            months,
        ))
    } else if let Some(pct) = get_rate_either(c, p, alt, &format!("{prefix}.percentage"))
        .or_else(|| get_rate_either(c, p, alt, &format!("{item_prefix}.percentage")))
    {
        cost.mul_rate_dollars(pct)
    } else {
        Money::ZERO
    }
}

/// Cycle-free active business income before Form 4562 Section 179 deduction.
fn derive_return_active_business_income(c: &EvalContext) -> Money {
    let mut total = c.get_money("us.f1040.l1a").non_negative();
    for b in 0..5 {
        let gross = c.get_money(&format!("us.schc.{b}.l7"));
        if gross.is_zero() {
            continue;
        }
        let exp = c.sum_money(&format!("us.schc.{b}.exp.*"))
            + c.get_money(&format!("us.schc.{b}.l9"))
            + c.get_money(&format!("us.schc.{b}.depreciation_no_4562"))
            + c.get_money(&format!("us.schc.{b}.depreciation_without_4562"))
            + c.get_money(&format!("us.schc.{b}.other_expenses"))
            + c.sum_money(&format!("us.schc.{b}.other_expenses.*.amount"));
        total += (gross - exp).non_negative();
    }
    total
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let reg_inputs = [
        "us.f4562.activity_name",
        "us.f4562.agg.sec179.total_qualifying_cost",
        "us.f4562.agg.sec179.carryover_from_2025",
        "us.f4562.agg.sec179.prior_year_disallowed_carryover",
        "us.f4562.agg.sec179.active_trade_business_income",
        "us.f4562.agg.sec179.mfs_allocation_pct",
        "us.f4562.agg.sec179.mfs_elected_percentage",
        "us.f4562.short_tax_year",
        "us.f4562.has_k1_sec179_flowthrough",
        "us.f4562.is_employee_f2106",
        "us.f4562.has_indian_reservation_property",
        "us.f4562.has_zone_recapture",
        "us.f4562.has_special_allowance_179d_168m",
        "us.f4562.has_like_kind_exchange_1031",
    ];
    for id in reg_inputs {
        g.register_input(id, id);
    }

    money(
        g,
        "us.f4562.return_active_biz_income",
        "Form 4562: Return-level active trade or business income before Section 179",
        "W-2 wages + Schedule C net income before Form 4562 Section 179",
        C_SEC179,
        &[
            "us.f1040.l1a",
            "us.schc.*.l7",
            "us.schc.*.l9",
            "us.schc.*.exp.*",
            "us.schc.*.depreciation_no_4562",
            "us.schc.*.depreciation_without_4562",
            "us.schc.*.other_expenses",
            "us.schc.*.other_expenses.*.amount",
        ],
        derive_return_active_business_income,
    )?;

    for n in 0..3 {
        let primary = format!("us.f4562.schc.{n}");
        let alt = format!("us.f4562.biz.{n}");
        register_activity(g, &primary, &alt, n == 0)?;
        mirror_activity(g, &alt, &primary)?;
    }
    for n in 3..5 {
        for suf in ["l22", "l44"] {
            let p_id = format!("us.f4562.schc.{n}.{suf}");
            let b_id = format!("us.f4562.biz.{n}.{suf}");
            money(g, &p_id, "Form 4562 deduction", &b_id, C_F4562, &[&b_id], {
                let b_id = b_id.clone();
                move |c| c.get_money(&b_id)
            })?;
        }
    }

    for p in 0..3 {
        let primary = format!("us.f4562.sche.{p}");
        let alt = format!("us.f4562.rental.{p}");
        register_activity(g, &primary, &alt, false)?;
        mirror_activity(g, &alt, &primary)?;
    }

    register_activity(g, "us.f4562.direct", "us.f4562", false)?;
    register_return_summary(g)?;

    Ok(())
}

fn register_activity(
    g: &mut Graph,
    p: &str,
    alt: &str,
    allow_agg_sec179_fallback: bool,
) -> Result<(), GraphError> {
    let dep_listed_p = format!("{p}.listed.**");
    let dep_listed_alt = format!("{alt}.listed.**");
    let dep_bonus_p = format!("{p}.bonus.**");
    let dep_bonus_alt = format!("{alt}.bonus.**");
    let dep_sec179_p = format!("{p}.sec179.**");
    let dep_sec179_alt = format!("{alt}.sec179.**");
    let dep_gds_p = format!("{p}.gds.**");
    let dep_gds_alt = format!("{alt}.gds.**");
    let dep_ads_p = format!("{p}.ads.**");
    let dep_ads_alt = format!("{alt}.ads.**");
    let dep_vehicle_p = format!("{p}.vehicle.**");
    let dep_vehicle_alt = format!("{alt}.vehicle.**");
    let dep_amort_p = format!("{p}.amort.**");
    let dep_amort_alt = format!("{alt}.amort.**");

    let l24c_p = format!("{p}.l24c.aircraft_type");
    let l24c_alt = format!("{alt}.l24c.aircraft_type");
    let l24c_st_p = format!("{p}.l24c.aircraft_status");
    let l24c_st_alt = format!("{alt}.l24c.aircraft_status");
    let l14_eo_p = format!("{p}.l14.elect_out");
    let l14_eo_alt = format!("{alt}.l14.elect_out");
    let listed_eval_deps = [
        dep_listed_p.as_str(),
        dep_listed_alt.as_str(),
        dep_bonus_p.as_str(),
        dep_bonus_alt.as_str(),
        l14_eo_p.as_str(),
        l14_eo_alt.as_str(),
    ];

    // Part V Line 25
    money(
        g,
        &format!("{p}.l25"),
        "Part V Line 25: Special depreciation allowance for listed property",
        "Sum of 100% special depreciation allowance for >50% business-use listed property",
        C_LISTED,
        &listed_eval_deps,
        {
            let p = p.to_string();
            let alt = alt.to_string();
            let lp = dep_listed_p.clone();
            let lalt = dep_listed_alt.clone();
            move |c| {
                if !c.has_any(&lp) && !c.has_any(&lalt) {
                    return Money::ZERO;
                }
                (0..4).map(|v| eval_listed_item(c, &p, &alt, v).2).sum()
            }
        },
    )?;

    for v in 0..2 {
        for (suf, idx_field) in [("e", 1usize), ("h", 3usize), ("i", 4usize)] {
            let p_c = p.to_string();
            let alt_c = alt.to_string();
            let lp = dep_listed_p.clone();
            let lalt = dep_listed_alt.clone();
            money(
                g,
                &format!("{p}.l26.{v}.{suf}"),
                &format!("Part V Line 26({suf})"),
                "Listed property (>50% business use)",
                C_LISTED,
                &listed_eval_deps,
                move |c| {
                    if !c.has_any(&lp) && !c.has_any(&lalt) {
                        return Money::ZERO;
                    }
                    let res = eval_listed_item(c, &p_c, &alt_c, v);
                    if !res.0 {
                        Money::ZERO
                    } else {
                        match idx_field {
                            1 => res.1,
                            3 => res.3,
                            _ => res.4,
                        }
                    }
                },
            )?;
        }
        for (suf, is_ded) in [("e", false), ("h", true)] {
            let p_c = p.to_string();
            let alt_c = alt.to_string();
            let lp = dep_listed_p.clone();
            let lalt = dep_listed_alt.clone();
            money(
                g,
                &format!("{p}.l27.{v}.{suf}"),
                &format!("Part V Line 27({suf})"),
                "Listed property (<=50% business use)",
                C_LISTED,
                &listed_eval_deps,
                move |c| {
                    if !c.has_any(&lp) && !c.has_any(&lalt) {
                        return Money::ZERO;
                    }
                    let (gt50, e, _, h, _) = eval_listed_item(c, &p_c, &alt_c, v);
                    if gt50 {
                        Money::ZERO
                    } else if is_ded {
                        h
                    } else {
                        e
                    }
                },
            )?;
        }
    }

    for (dst, s0, s1) in [
        ("l26.e", "l26.0.e", "l26.1.e"),
        ("l26.h", "l26.0.h", "l26.1.h"),
        ("l27.e", "l27.0.e", "l27.1.e"),
        ("l27.h", "l27.0.h", "l27.1.h"),
        ("l29", "l26.0.i", "l26.1.i"),
    ] {
        let d0 = format!("{p}.{s0}");
        let d1 = format!("{p}.{s1}");
        let (d0_c, d1_c) = (d0.clone(), d1.clone());
        money(
            g,
            &format!("{p}.{dst}"),
            dst,
            "Part V column total",
            C_LISTED,
            &[&d0, &d1],
            move |c| c.get_money(&d0_c) + c.get_money(&d1_c),
        )?;
    }

    copy(g, &format!("{p}.l26"), &format!("{p}.l26.h"), C_LISTED)?;
    copy(g, &format!("{p}.l27"), &format!("{p}.l27.h"), C_LISTED)?;

    money(
        g,
        &format!("{p}.l28"),
        "Part V Line 28: Total listed property depreciation",
        "Line 25 + Line 26(h) + Line 27(h)",
        C_LISTED,
        &[
            &format!("{p}.l25"),
            &format!("{p}.l26.h"),
            &format!("{p}.l27.h"),
            &dep_listed_p,
            &dep_listed_alt,
            &l24c_p,
            &l24c_alt,
            &l24c_st_p,
            &l24c_st_alt,
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let aircraft = get_str_either(c, &p, &alt, "l24c.aircraft_type")
                    .or_else(|| get_str_either(c, &p, &alt, "l24c.aircraft_status"))
                    .or_else(|| get_str_either(c, &p, &alt, "listed.l24c.aircraft_status"));
                if let Some(aircraft) = aircraft
                    && !aircraft.is_empty()
                    && !aircraft.eq_ignore_ascii_case("none")
                {
                    unsupported(c, &format!("{p}.l24c.aircraft_type"), C_LISTED);
                }
                c.get_money(&format!("{p}.l25"))
                    + c.get_money(&format!("{p}.l26.h"))
                    + c.get_money(&format!("{p}.l27.h"))
            }
        },
    )?;

    // Part V Line 33: Total miles driven (supports split H1+H2 or business_miles)
    for v in 0..2 {
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let vp = dep_vehicle_p.clone();
        let valt = dep_vehicle_alt.clone();
        node(
            g,
            &format!("{p}.l33.{v}"),
            "Part V Line 33: Total miles driven for vehicle",
            "business miles (H1+H2 or undated) + commuting_miles + other_personal_miles",
            C_LISTED,
            &[&dep_vehicle_p, &dep_vehicle_alt],
            move |c| {
                if !c.has_any(&vp) && !c.has_any(&valt) {
                    return Value::Integer(0);
                }
                let m30 = {
                    let h1 = get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.miles_h1"));
                    let h2 = get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.miles_h2"));
                    if h1 != 0 || h2 != 0 {
                        h1 + h2
                    } else {
                        let v1 =
                            get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.business_miles"));
                        if v1 != 0 {
                            v1
                        } else {
                            get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.miles_business"))
                        }
                    }
                };
                let m31 = {
                    let v1 =
                        get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.commuting_miles"));
                    if v1 != 0 {
                        v1
                    } else {
                        get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.miles_commuting"))
                    }
                };
                let m32 = {
                    let v1 = get_int_either(
                        c,
                        &p_c,
                        &alt_c,
                        &format!("vehicle.{v}.other_personal_miles"),
                    );
                    if v1 != 0 {
                        v1
                    } else {
                        get_int_either(c, &p_c, &alt_c, &format!("vehicle.{v}.miles_other"))
                    }
                };
                Value::Integer((m30 + m31 + m32).max(0))
            },
        )?;
    }

    node(
        g,
        &format!("{p}.l33"),
        "Part V Line 33: Total miles driven across all vehicles",
        "Sum of Line 33 across vehicles 0..1",
        C_LISTED,
        &[&format!("{p}.l33.0"), &format!("{p}.l33.1")],
        {
            let p = p.to_string();
            move |c| {
                let total: i64 = (0..2).map(|v| c.get_integer(&format!("{p}.l33.{v}"))).sum();
                Value::Integer(total)
            }
        },
    )?;

    // --- Part I: Section 179 (Lines 1–13) ---
    for i in 0..2 {
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let sp = dep_sec179_p.clone();
        let salt = dep_sec179_alt.clone();
        node(
            g,
            &format!("{p}.l6.{i}.a"),
            "Part I Line 6(a): Description of property",
            "Section 179 property description",
            C_SEC179,
            &[&dep_sec179_p, &dep_sec179_alt],
            move |c| {
                if !c.has_any(&sp) && !c.has_any(&salt) {
                    return Value::Absent;
                }
                get_str_either(c, &p_c, &alt_c, &format!("sec179.{i}.description"))
                    .or_else(|| {
                        get_str_either(c, &p_c, &alt_c, &format!("sec179.item.{i}.description"))
                    })
                    .map(|s| Value::Text(s.to_string()))
                    .unwrap_or(Value::Absent)
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let sp = dep_sec179_p.clone();
        let salt = dep_sec179_alt.clone();
        money(
            g,
            &format!("{p}.l6.{i}.b"),
            "Part I Line 6(b): Cost (business use only)",
            "Section 179 property business cost",
            C_SEC179,
            &[&dep_sec179_p, &dep_sec179_alt],
            move |c| {
                if !c.has_any(&sp) && !c.has_any(&salt) {
                    return Money::ZERO;
                }
                let c1 = get_money_either(c, &p_c, &alt_c, &format!("sec179.{i}.cost"));
                if !c1.is_zero() {
                    c1
                } else {
                    get_money_either(c, &p_c, &alt_c, &format!("sec179.item.{i}.cost"))
                }
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let sp = dep_sec179_p.clone();
        let salt = dep_sec179_alt.clone();
        money(
            g,
            &format!("{p}.l6.{i}.c"),
            "Part I Line 6(c): Elected cost",
            "Section 179 elected cost (subject to $32,000 heavy SUV cap)",
            C_SEC179,
            &[&dep_sec179_p, &dep_sec179_alt],
            move |c| {
                if !c.has_any(&sp) && !c.has_any(&salt) {
                    return Money::ZERO;
                }
                eval_sec179_item_elected(c, &p_c, &alt_c, i)
            },
        )?;
    }

    money(
        g,
        &format!("{p}.l6.b"),
        "Part I Line 6(b): Total non-listed property cost",
        "Sum of Line 6 column (b) items",
        C_SEC179,
        &[&dep_sec179_p, &dep_sec179_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            let sp = dep_sec179_p.clone();
            let salt = dep_sec179_alt.clone();
            move |c| {
                if !c.has_any(&sp) && !c.has_any(&salt) {
                    return Money::ZERO;
                }
                (0..4)
                    .map(|i| {
                        let c1 = get_money_either(c, &p, &alt, &format!("sec179.{i}.cost"));
                        if !c1.is_zero() {
                            c1
                        } else {
                            get_money_either(c, &p, &alt, &format!("sec179.item.{i}.cost"))
                        }
                    })
                    .sum()
            }
        },
    )?;

    money(
        g,
        &format!("{p}.l6.c"),
        "Part I Line 6(c): Total non-listed property elected section 179 cost",
        "Sum of Line 6 column (c) items (with $32,000 SUV cap applied per SUV)",
        C_SEC179,
        &[&dep_sec179_p, &dep_sec179_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            let sp = dep_sec179_p.clone();
            let salt = dep_sec179_alt.clone();
            move |c| {
                if !c.has_any(&sp) && !c.has_any(&salt) {
                    return Money::ZERO;
                }
                (0..4)
                    .map(|i| eval_sec179_item_elected(c, &p, &alt, i))
                    .sum()
            }
        },
    )?;

    copy(g, &format!("{p}.l6"), &format!("{p}.l6.c"), C_SEC179)?;
    copy(g, &format!("{p}.l7"), &format!("{p}.l29"), C_SEC179)?;

    money(
        g,
        &format!("{p}.l8"),
        "Part I Line 8: Total elected cost of section 179 property",
        "Line 6(c) + Line 7",
        C_SEC179,
        &[&format!("{p}.l6.c"), &format!("{p}.l7")],
        {
            let p = p.to_string();
            move |c| c.get_money(&format!("{p}.l6.c")) + c.get_money(&format!("{p}.l7"))
        },
    )?;

    // Line 10: Carryover from 2025 Form 4562 Line 13
    money(
        g,
        &format!("{p}.l10"),
        "Part I Line 10: Carryover of disallowed deduction from 2025",
        "Prior-year section 179 carryover",
        C_SEC179,
        &[
            &dep_sec179_p,
            &dep_sec179_alt,
            "us.f4562.agg.sec179.**",
            &format!("{p}.l8"),
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let own = {
                    let o1 = get_money_either(c, &p, &alt, "sec179.carryover_from_2025");
                    if !o1.is_zero() {
                        o1
                    } else {
                        get_money_either(c, &p, &alt, "sec179.prior_year_disallowed_carryover")
                    }
                };
                if !own.is_zero() {
                    return own;
                }
                if allow_agg_sec179_fallback || !c.get_money(&format!("{p}.l8")).is_zero() {
                    let a1 = c.get_money("us.f4562.agg.sec179.carryover_from_2025");
                    if !a1.is_zero() {
                        a1
                    } else {
                        c.get_money("us.f4562.agg.sec179.prior_year_disallowed_carryover")
                    }
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Line 2: Total cost of section 179 property placed in service
    let l2_tot_p = format!("{p}.l2.total_sec179_property_cost");
    let l2_tot_alt = format!("{alt}.l2.total_sec179_property_cost");
    money(
        g,
        &format!("{p}.l2"),
        "Part I Line 2: Total cost of section 179 property placed in service",
        "Aggregate qualifying section 179 cost placed in service during 2026",
        C_SEC179,
        &[
            &dep_sec179_p,
            &dep_sec179_alt,
            &dep_listed_p,
            &dep_listed_alt,
            &l2_tot_p,
            &l2_tot_alt,
            "us.f4562.agg.sec179.**",
            &format!("{p}.l8"),
            &format!("{p}.l10"),
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let explicit_l2 = {
                    let v1 = get_money_either(c, &p, &alt, "l2.total_sec179_property_cost");
                    if !v1.is_zero() {
                        v1
                    } else {
                        get_money_either(c, &p, &alt, "sec179.total_qualifying_cost")
                    }
                };
                if !explicit_l2.is_zero() {
                    return explicit_l2;
                }
                let own_cost: Money = (0..4)
                    .map(|i| {
                        let c1 = get_money_either(c, &p, &alt, &format!("sec179.{i}.cost"));
                        if !c1.is_zero() {
                            c1
                        } else {
                            get_money_either(c, &p, &alt, &format!("sec179.item.{i}.cost"))
                        }
                    })
                    .sum::<Money>()
                    + (0..4)
                        .map(|v| listed_sec179_qualifying_cost(c, &p, &alt, v))
                        .sum::<Money>();
                let agg_cost = c.get_money("us.f4562.agg.sec179.total_qualifying_cost");
                if !own_cost.is_zero() || !c.get_money(&format!("{p}.l8")).is_zero() {
                    if !agg_cost.is_zero() {
                        agg_cost
                    } else {
                        own_cost.max(c.get_money(&format!("{p}.l8")))
                    }
                } else if allow_agg_sec179_fallback && !agg_cost.is_zero() {
                    agg_cost
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Line 1: Maximum amount ($2,560,000 when Section 179 is active)
    money(
        g,
        &format!("{p}.l1"),
        "Part I Line 1: Maximum section 179 amount",
        "$2,560,000 when Section 179 is active",
        C_SEC179,
        &[&format!("{p}.l2"), &format!("{p}.l8"), &format!("{p}.l10")],
        {
            let p = p.to_string();
            move |c| {
                if !c.get_money(&format!("{p}.l2")).is_zero()
                    || !c.get_money(&format!("{p}.l8")).is_zero()
                    || !c.get_money(&format!("{p}.l10")).is_zero()
                {
                    fp().sec179_max
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Line 3: Threshold cost ($4,090,000)
    money(
        g,
        &format!("{p}.l3"),
        "Part I Line 3: Threshold cost of section 179 property before reduction",
        "$4,090,000 when Section 179 is active",
        C_SEC179,
        &[&format!("{p}.l1")],
        {
            let p = p.to_string();
            move |c| {
                if !c.get_money(&format!("{p}.l1")).is_zero() {
                    fp().sec179_phaseout_threshold
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Line 4: max(0, Line 2 - Line 3)
    money(
        g,
        &format!("{p}.l4"),
        "Part I Line 4: Reduction in limitation",
        "max(0, Line 2 - Line 3)",
        C_SEC179,
        &[&format!("{p}.l2"), &format!("{p}.l3")],
        {
            let p = p.to_string();
            move |c| {
                Money::from_cents(compute_f4562_sec179_reduction(
                    c.get_money(&format!("{p}.l2")).cents(),
                    c.get_money(&format!("{p}.l3")).cents(),
                ))
            }
        },
    )?;

    // Line 5: max(0, Line 1 - Line 4), 50% MFS default
    money(
        g,
        &format!("{p}.l5"),
        "Part I Line 5: Dollar limitation for tax year",
        "max(0, Line 1 - Line 4) * MFS allocation percentage (if MFS)",
        C_SEC179,
        &[
            &format!("{p}.l1"),
            &format!("{p}.l4"),
            "us.filing_status",
            "us.f4562.agg.sec179.**",
            &dep_sec179_p,
            &dep_sec179_alt,
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let pct = get_rate_either(c, &p, &alt, "sec179.mfs_allocation_pct")
                    .or_else(|| get_rate_either(c, &p, &alt, "sec179.mfs_elected_percentage"))
                    .or_else(|| c.get("us.f4562.agg.sec179.mfs_allocation_pct").as_rate())
                    .or_else(|| {
                        c.get("us.f4562.agg.sec179.mfs_elected_percentage")
                            .as_rate()
                    })
                    .unwrap_or(fp().sec179_mfs_default_rate);
                Money::from_cents(compute_f4562_sec179_dollar_limit(
                    c.get_money(&format!("{p}.l1")).cents(),
                    c.get_money(&format!("{p}.l4")).cents(),
                    status(c) == FilingStatus::Mfs,
                    to_exact(pct),
                ))
            }
        },
    )?;

    // Line 9: min(Line 5, Line 8)
    money(
        g,
        &format!("{p}.l9"),
        "Part I Line 9: Tentative section 179 deduction",
        "min(Line 5, Line 8)",
        C_SEC179,
        &[&format!("{p}.l5"), &format!("{p}.l8")],
        {
            let p = p.to_string();
            move |c| {
                Money::from_cents(compute_f4562_sec179_tentative(
                    c.get_money(&format!("{p}.l5")).cents(),
                    c.get_money(&format!("{p}.l8")).cents(),
                ))
            }
        },
    )?;

    // Line 11: Business income limitation
    let l11_lim_p = format!("{p}.l11.business_income_limit");
    let l11_lim_alt = format!("{alt}.l11.business_income_limit");
    money(
        g,
        &format!("{p}.l11"),
        "Part I Line 11: Business income limitation",
        "min(max(0, active_trade_business_income), Line 5)",
        C_SEC179,
        &[
            &format!("{p}.l5"),
            "us.f4562.agg.sec179.**",
            &dep_sec179_p,
            &dep_sec179_alt,
            &l11_lim_p,
            &l11_lim_alt,
            "us.f4562.return_active_biz_income",
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let l5 = c.get_money(&format!("{p}.l5"));
                if l5.is_zero() {
                    return Money::ZERO;
                }
                let has_explicit_l11 =
                    !c.get(&format!("{p}.l11.business_income_limit")).is_absent()
                        || (!alt.is_empty()
                            && !c
                                .get(&format!("{alt}.l11.business_income_limit"))
                                .is_absent());
                let has_explicit_act = !c
                    .get(&format!("{p}.sec179.active_trade_business_income"))
                    .is_absent()
                    || (!alt.is_empty()
                        && !c
                            .get(&format!("{alt}.sec179.active_trade_business_income"))
                            .is_absent());
                let has_explicit_agg = !c
                    .get("us.f4562.agg.sec179.active_trade_business_income")
                    .is_absent();

                let biz_inc = if has_explicit_l11 {
                    get_money_either(c, &p, &alt, "l11.business_income_limit")
                } else if has_explicit_act {
                    get_money_either(c, &p, &alt, "sec179.active_trade_business_income")
                } else if has_explicit_agg {
                    c.get_money("us.f4562.agg.sec179.active_trade_business_income")
                } else {
                    c.get_money("us.f4562.return_active_biz_income")
                };

                Money::from_cents(compute_f4562_sec179_biz_income_limit(
                    biz_inc.cents(),
                    l5.cents(),
                ))
            }
        },
    )?;

    // Line 12 & Line 13
    money(
        g,
        &format!("{p}.l12"),
        "Part I Line 12: Section 179 expense deduction",
        "min(Line 9 + Line 10, Line 11)",
        C_SEC179,
        &[&format!("{p}.l9"), &format!("{p}.l10"), &format!("{p}.l11")],
        {
            let p = p.to_string();
            move |c| {
                Money::from_cents(
                    compute_f4562_sec179_deduction(
                        c.get_money(&format!("{p}.l9")).cents(),
                        c.get_money(&format!("{p}.l10")).cents(),
                        c.get_money(&format!("{p}.l11")).cents(),
                    )
                    .l12_deduction_cents,
                )
            }
        },
    )?;

    money(
        g,
        &format!("{p}.l13"),
        "Part I Line 13: Carryover of disallowed deduction to 2027",
        "max(0, Line 9 + Line 10 - Line 12)",
        C_SEC179,
        &[&format!("{p}.l9"), &format!("{p}.l10"), &format!("{p}.l12")],
        {
            let p = p.to_string();
            move |c| {
                Money::from_cents(
                    compute_f4562_sec179_deduction(
                        c.get_money(&format!("{p}.l9")).cents(),
                        c.get_money(&format!("{p}.l10")).cents(),
                        c.get_money(&format!("{p}.l12")).cents(),
                    )
                    .l13_carryover_cents,
                )
            }
        },
    )?;

    // --- Part II: Special Depreciation Allowance (TY2026 Draft Form 4562 Lines 14a-14d, 15, 16) ---
    let l14_user_p = format!("{p}.l14_user");
    let l14_user_alt = format!("{alt}.l14_user");
    let l14_qual_p = format!("{p}.l14.qualified_property_basis");
    let l14_qual_alt = format!("{alt}.l14.qualified_property_basis");
    let l14a_qual_p = format!("{p}.l14a.qualified_property_basis");
    let l14a_qual_alt = format!("{alt}.l14a.qualified_property_basis");
    let l14_post_p = format!("{p}.l14.bonus_acquired_post_jan19_cost");
    let l14_post_alt = format!("{alt}.l14.bonus_acquired_post_jan19_cost");
    let l14a_eo_p = format!("{p}.l14a.elect_out");
    let l14a_eo_alt = format!("{alt}.l14a.elect_out");

    // Line 14a: Permanent 100% § 168(k) bonus depreciation (P.L. 119-21 § 70301)
    money(
        g,
        &format!("{p}.l14a"),
        "Part II Line 14a: Special depreciation allowance for qualified property (§ 168(k))",
        "100% permanent bonus depreciation unless elected out (§ 168(k)(7))",
        C_BONUS,
        &[
            &dep_bonus_p,
            &dep_bonus_alt,
            &l14_user_p,
            &l14_user_alt,
            &l14_qual_p,
            &l14_qual_alt,
            &l14a_qual_p,
            &l14a_qual_alt,
            &l14_post_p,
            &l14_post_alt,
            &l14_eo_p,
            &l14_eo_alt,
            &l14a_eo_p,
            &l14a_eo_alt,
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let opted_out = get_bool_either(c, &p, &alt, "bonus.opt_out_all")
                    || get_bool_either(c, &p, &alt, "l14.elect_out")
                    || get_bool_either(c, &p, &alt, "l14a.elect_out");
                let qual_basis = get_money_either(c, &p, &alt, "l14a.qualified_property_basis")
                    + get_money_either(c, &p, &alt, "l14.qualified_property_basis")
                    + get_money_either(c, &p, &alt, "bonus.eligible_basis")
                    + get_money_either(c, &p, &alt, "bonus.eligible_basis_post_jan19")
                    + get_money_either(c, &p, &alt, "l14.bonus_acquired_post_jan19_cost");
                Money::from_cents(compute_f4562_bonus_depreciation(
                    qual_basis.cents(),
                    to_exact(fp().bonus_rate),
                    opted_out,
                    get_money_either(c, &p, &alt, "l14_user").cents(),
                ))
            }
        },
    )?;

    // Lines 14b, 14c, 14d: Unsupported special allowances (§ 168(k)(5), § 168(m), § 168(n))
    for (line_name, field, label) in [
        (
            "l14b",
            "l14b.specified_plants",
            "§ 168(k)(5) specified plants",
        ),
        (
            "l14c",
            "l14c.reuse_recycle",
            "§ 168(m) reuse and recycling property",
        ),
        (
            "l14d",
            "l14d.sec168n_qpp",
            "§ 168(n) qualified production property",
        ),
    ] {
        let f_p = format!("{p}.{field}");
        let f_alt = format!("{alt}.{field}");
        money(
            g,
            &format!("{p}.{line_name}"),
            &format!("Part II Line {line_name}: {label}"),
            label,
            C_BONUS,
            &[&f_p, &f_alt],
            {
                let p = p.to_string();
                let alt = alt.to_string();
                move |c| {
                    let v = get_money_either(c, &p, &alt, field);
                    if !v.is_zero() {
                        unsupported(c, &format!("{p}.{field}"), C_BONUS);
                    }
                    v
                }
            },
        )?;
    }

    money(
        g,
        &format!("{p}.l14"),
        "Part II Line 14: Total special depreciation allowance",
        "Line 14a + Line 14b + Line 14c + Line 14d",
        C_BONUS,
        &[
            &format!("{p}.l14a"),
            &format!("{p}.l14b"),
            &format!("{p}.l14c"),
            &format!("{p}.l14d"),
        ],
        {
            let p = p.to_string();
            move |c| {
                c.get_money(&format!("{p}.l14a"))
                    + c.get_money(&format!("{p}.l14b"))
                    + c.get_money(&format!("{p}.l14c"))
                    + c.get_money(&format!("{p}.l14d"))
            }
        },
    )?;

    // Line 15: § 168(f)(1) election (Unsupported if > 0)
    let l15_in_p = format!("{p}.l15.election_168f1_amount");
    let l15_in_alt = format!("{alt}.l15.election_168f1_amount");
    money(
        g,
        &format!("{p}.l15"),
        "Part II Line 15: Property subject to section 168(f)(1) election",
        "Section 168(f)(1) election amount",
        C_BONUS,
        &[&l15_in_p, &l15_in_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let v = get_money_either(c, &p, &alt, "l15.election_168f1_amount");
                if !v.is_zero() {
                    unsupported(c, &format!("{p}.l15.election_168f1_amount"), C_BONUS);
                }
                v
            }
        },
    )?;

    // Line 16: Other depreciation (including ACRS)
    let l16_in_p = format!("{p}.l16.other_depreciation");
    let l16_in_alt = format!("{alt}.l16.other_depreciation");
    money(
        g,
        &format!("{p}.l16"),
        "Part II Line 16: Other depreciation (including ACRS)",
        "Other non-MACRS depreciation",
        C_BONUS,
        &[&l16_in_p, &l16_in_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| get_money_either(c, &p, &alt, "l16.other_depreciation")
        },
    )?;

    // --- Part III: MACRS Depreciation (Lines 17, 19a–19k, 20a–20e) ---
    let l17_in_p = format!("{p}.l17.prior_year_macrs");
    let l17_in_alt = format!("{alt}.l17.prior_year_macrs");
    let l17_user_p = format!("{p}.l17_user");
    let l17_user_alt = format!("{alt}.l17_user");
    money(
        g,
        &format!("{p}.l17"),
        "Part III Line 17: MACRS deductions for assets placed in service before 2026",
        "Prior-year MACRS deductions",
        C_MACRS,
        &[&l17_in_p, &l17_in_alt, &l17_user_p, &l17_user_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                get_money_either(c, &p, &alt, "l17.prior_year_macrs")
                    + get_money_either(c, &p, &alt, "l17_user")
            }
        },
    )?;

    let use_exact_p = format!("{p}.use_exact_sl");
    let use_exact_alt = format!("{alt}.use_exact_sl");

    for (line, title, _) in GDS_LINES {
        if line == "l19i" || line == "l19j" {
            for idx in 0..2 {
                let p_c = p.to_string();
                let alt_c = alt.to_string();
                let line_s = line.to_string();
                let gp = dep_gds_p.clone();
                let galt = dep_gds_alt.clone();
                money(
                    g,
                    &format!("{p}.{line}.{idx}.c"),
                    &format!("Part III {line} row {idx} col (c): {title} basis"),
                    "Depreciable basis",
                    C_MACRS,
                    &[&dep_gds_p, &dep_gds_alt, &use_exact_p, &use_exact_alt],
                    move |c| {
                        if !c.has_any(&gp) && !c.has_any(&galt) {
                            return Money::ZERO;
                        }
                        let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                        let (b_idx, _) = compute_gds_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("gds.{line_s}.{idx}"),
                            act_exact,
                        );
                        if idx == 0 && b_idx.is_zero() {
                            compute_gds_row(
                                c,
                                &p_c,
                                &alt_c,
                                &line_s,
                                &format!("gds.{line_s}"),
                                act_exact,
                            )
                            .0
                        } else {
                            b_idx
                        }
                    },
                )?;

                let p_c = p.to_string();
                let alt_c = alt.to_string();
                let line_s = line.to_string();
                let gp = dep_gds_p.clone();
                let galt = dep_gds_alt.clone();
                money(
                    g,
                    &format!("{p}.{line}.{idx}.g"),
                    &format!("Part III {line} row {idx} col (g): {title} deduction"),
                    "MACRS GDS Year 1 deduction",
                    C_MACRS,
                    &[&dep_gds_p, &dep_gds_alt, &use_exact_p, &use_exact_alt],
                    move |c| {
                        if !c.has_any(&gp) && !c.has_any(&galt) {
                            return Money::ZERO;
                        }
                        let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                        let (b_idx, d_idx) = compute_gds_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("gds.{line_s}.{idx}"),
                            act_exact,
                        );
                        if idx == 0 && b_idx.is_zero() {
                            compute_gds_row(
                                c,
                                &p_c,
                                &alt_c,
                                &line_s,
                                &format!("gds.{line_s}"),
                                act_exact,
                            )
                            .1
                        } else {
                            d_idx
                        }
                    },
                )?;
            }
        }

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        let gp = dep_gds_p.clone();
        let galt = dep_gds_alt.clone();
        money(
            g,
            &format!("{p}.{line}.c"),
            &format!("Part III {line}(c): {title} basis for depreciation"),
            "Sum of depreciable basis for class",
            C_MACRS,
            &[&dep_gds_p, &dep_gds_alt, &use_exact_p, &use_exact_alt],
            move |c| {
                if !c.has_any(&gp) && !c.has_any(&galt) {
                    return Money::ZERO;
                }
                let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                let single = compute_gds_row(
                    c,
                    &p_c,
                    &alt_c,
                    &line_s,
                    &format!("gds.{line_s}"),
                    act_exact,
                )
                .0;
                let indexed: Money = (0..4)
                    .map(|idx| {
                        compute_gds_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("gds.{line_s}.{idx}"),
                            act_exact,
                        )
                        .0
                    })
                    .sum();
                single + indexed
            },
        )?;

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        let gp = dep_gds_p.clone();
        let galt = dep_gds_alt.clone();
        money(
            g,
            &format!("{p}.{line}.g"),
            &format!("Part III {line}(g): {title} depreciation deduction"),
            "MACRS GDS Year 1 depreciation deduction",
            C_MACRS,
            &[&dep_gds_p, &dep_gds_alt, &use_exact_p, &use_exact_alt],
            move |c| {
                if !c.has_any(&gp) && !c.has_any(&galt) {
                    return Money::ZERO;
                }
                let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                let single = compute_gds_row(
                    c,
                    &p_c,
                    &alt_c,
                    &line_s,
                    &format!("gds.{line_s}"),
                    act_exact,
                )
                .1;
                let indexed: Money = (0..4)
                    .map(|idx| {
                        compute_gds_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("gds.{line_s}.{idx}"),
                            act_exact,
                        )
                        .1
                    })
                    .sum();
                single + indexed
            },
        )?;

        let p_c = p.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.d"),
            &format!("Part III {line}(d): {title} recovery period"),
            "Recovery period",
            C_MACRS,
            &[&format!("{p}.{line}.c")],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    let rec = match line_s.as_str() {
                        "l19a" => "3 yrs",
                        "l19b" => "5 yrs",
                        "l19c" => "7 yrs",
                        "l19d" => "10 yrs",
                        "l19e" => "15 yrs",
                        "l19f" => "20 yrs",
                        "l19g" => "25 yrs",
                        "l19h" => "50 yrs",
                        "l19i" => "27.5 yrs",
                        _ => "39 yrs",
                    };
                    Value::Text(rec.into())
                }
            },
        )?;

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.e"),
            &format!("Part III {line}(e): {title} convention"),
            "Applicable convention (HY, MQ, or MM)",
            C_MACRS,
            &[&format!("{p}.{line}.c"), &dep_gds_p, &dep_gds_alt],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    let default_conv = match line_s.as_str() {
                        "l19h" | "l19i" | "l19j" => "MM",
                        _ => "HY",
                    };
                    let conv = get_str_either(c, &p_c, &alt_c, &format!("gds.{line_s}.convention"))
                        .or_else(|| {
                            get_str_either(c, &p_c, &alt_c, &format!("gds.{line_s}.0.convention"))
                        })
                        .unwrap_or(default_conv);
                    Value::Enum(conv.into())
                }
            },
        )?;

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.f"),
            &format!("Part III {line}(f): {title} method"),
            "Depreciation method",
            C_MACRS,
            &[&format!("{p}.{line}.c"), &dep_gds_p, &dep_gds_alt],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    let default_method = match line_s.as_str() {
                        "l19a" | "l19b" | "l19c" | "l19d" => "200 DB",
                        "l19e" | "l19f" => "150 DB",
                        _ => "S/L",
                    };
                    let m = get_str_either(c, &p_c, &alt_c, &format!("gds.{line_s}.method"))
                        .or_else(|| {
                            get_str_either(c, &p_c, &alt_c, &format!("gds.{line_s}.0.method"))
                        })
                        .unwrap_or(default_method);
                    Value::Enum(m.into())
                }
            },
        )?;

        copy(g, &format!("{p}.{line}"), &format!("{p}.{line}.g"), C_MACRS)?;
    }

    // Line 19k: § 168(n) Qualified Production Property (Unsupported pending final i4562 (2026))
    let l19k_a_p = format!("{p}.gds.l19k.amount");
    let l19k_a_alt = format!("{alt}.gds.l19k.amount");
    let l19k_u_p = format!("{p}.l19k_user");
    let l19k_u_alt = format!("{alt}.l19k_user");
    money(
        g,
        &format!("{p}.l19k"),
        "Part III Line 19k: Qualified production property (§ 168(n))",
        "§ 168(n) qualified production property deduction (Unsupported pending final i4562 (2026))",
        C_BONUS,
        &[
            &l19k_a_p,
            &l19k_a_alt,
            &l19k_u_p,
            &l19k_u_alt,
            &dep_gds_p,
            &dep_gds_alt,
        ],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                let amt = get_money_either(c, &p, &alt, "gds.l19k.amount")
                    + get_money_either(c, &p, &alt, "l19k_user")
                    + get_money_either(c, &p, &alt, "gds.l19k.basis");
                if !amt.is_zero() {
                    unsupported(c, &format!("{p}.gds.l19k.amount"), C_BONUS);
                }
                amt
            }
        },
    )?;

    // Section C: ADS Lines 20a..20e
    for (line, title, _) in ADS_LINES {
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        let ap = dep_ads_p.clone();
        let aalt = dep_ads_alt.clone();
        money(
            g,
            &format!("{p}.{line}.c"),
            &format!("Part III {line}(c): {title} basis for depreciation"),
            "Sum of ADS depreciable basis",
            C_MACRS,
            &[&dep_ads_p, &dep_ads_alt, &use_exact_p, &use_exact_alt],
            move |c| {
                if !c.has_any(&ap) && !c.has_any(&aalt) {
                    return Money::ZERO;
                }
                let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                let single = compute_ads_row(
                    c,
                    &p_c,
                    &alt_c,
                    &line_s,
                    &format!("ads.{line_s}"),
                    act_exact,
                )
                .0;
                let indexed: Money = (0..4)
                    .map(|idx| {
                        compute_ads_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("ads.{line_s}.{idx}"),
                            act_exact,
                        )
                        .0
                    })
                    .sum();
                single + indexed
            },
        )?;

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        let ap = dep_ads_p.clone();
        let aalt = dep_ads_alt.clone();
        money(
            g,
            &format!("{p}.{line}.g"),
            &format!("Part III {line}(g): {title} depreciation deduction"),
            "MACRS ADS Year 1 depreciation deduction",
            C_MACRS,
            &[&dep_ads_p, &dep_ads_alt, &use_exact_p, &use_exact_alt],
            move |c| {
                if !c.has_any(&ap) && !c.has_any(&aalt) {
                    return Money::ZERO;
                }
                let act_exact = get_bool_either(c, &p_c, &alt_c, "use_exact_sl");
                let single = compute_ads_row(
                    c,
                    &p_c,
                    &alt_c,
                    &line_s,
                    &format!("ads.{line_s}"),
                    act_exact,
                )
                .1;
                let indexed: Money = (0..4)
                    .map(|idx| {
                        compute_ads_row(
                            c,
                            &p_c,
                            &alt_c,
                            &line_s,
                            &format!("ads.{line_s}.{idx}"),
                            act_exact,
                        )
                        .1
                    })
                    .sum();
                single + indexed
            },
        )?;

        let p_c = p.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.d"),
            &format!("Part III {line}(d): {title} recovery period"),
            "ADS recovery period",
            C_MACRS,
            &[&format!("{p}.{line}.c")],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    let rec = match line_s.as_str() {
                        "l20b" => "12 yrs",
                        "l20c" => "30 yrs",
                        "l20d" => "40 yrs",
                        "l20e" => "50 yrs",
                        _ => "10 yrs",
                    };
                    Value::Text(rec.into())
                }
            },
        )?;

        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.e"),
            &format!("Part III {line}(e): {title} convention"),
            "ADS convention (HY, MQ, or MM)",
            C_MACRS,
            &[&format!("{p}.{line}.c"), &dep_ads_p, &dep_ads_alt],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    let default_conv = match line_s.as_str() {
                        "l20c" | "l20d" | "l20e" => "MM",
                        _ => "HY",
                    };
                    let conv = get_str_either(c, &p_c, &alt_c, &format!("ads.{line_s}.convention"))
                        .or_else(|| {
                            get_str_either(c, &p_c, &alt_c, &format!("ads.{line_s}.0.convention"))
                        })
                        .unwrap_or(default_conv);
                    Value::Enum(conv.into())
                }
            },
        )?;

        let p_c = p.to_string();
        let line_s = line.to_string();
        node(
            g,
            &format!("{p}.{line}.f"),
            &format!("Part III {line}(f): {title} method"),
            "ADS method (S/L)",
            C_MACRS,
            &[&format!("{p}.{line}.c")],
            move |c| {
                if c.get_money(&format!("{p_c}.{line_s}.c")).is_zero() {
                    Value::Absent
                } else {
                    Value::Enum("S/L".into())
                }
            },
        )?;

        copy(g, &format!("{p}.{line}"), &format!("{p}.{line}.g"), C_MACRS)?;
    }

    // Part IV Summary
    copy(g, &format!("{p}.l21"), &format!("{p}.l28"), C_F4562)?;

    let l22_deps: Vec<String> = vec![
        format!("{p}.l12"),
        format!("{p}.l14"),
        format!("{p}.l15"),
        format!("{p}.l16"),
        format!("{p}.l17"),
        format!("{p}.l19a.g"),
        format!("{p}.l19b.g"),
        format!("{p}.l19c.g"),
        format!("{p}.l19d.g"),
        format!("{p}.l19e.g"),
        format!("{p}.l19f.g"),
        format!("{p}.l19g.g"),
        format!("{p}.l19h.g"),
        format!("{p}.l19i.g"),
        format!("{p}.l19j.g"),
        format!("{p}.l19k"),
        format!("{p}.l20a.g"),
        format!("{p}.l20b.g"),
        format!("{p}.l20c.g"),
        format!("{p}.l20d.g"),
        format!("{p}.l20e.g"),
        format!("{p}.l21"),
    ];
    let l22_dep_refs: Vec<&str> = l22_deps.iter().map(String::as_str).collect();
    money(
        g,
        &format!("{p}.l22"),
        "Part IV Line 22: Total depreciation deduction",
        "Line 12 + Lines 14..17 + Lines 19a..19k + Lines 20a..20e + Line 21",
        C_F4562,
        &l22_dep_refs,
        {
            let deps = l22_deps.clone();
            move |c| deps.iter().map(|id| c.get_money(id)).sum()
        },
    )?;

    for (line, s1, s2, label) in [
        (
            "l23a",
            "l23a.unicap_interest_basis",
            "l23a.sec263a_interest_costs",
            "Section 263A(f) interest costs capitalized",
        ),
        (
            "l23b",
            "l23b.unicap_other_basis",
            "l23b.sec263a_other_costs",
            "Other section 263A costs capitalized",
        ),
    ] {
        let d1 = format!("{p}.{s1}");
        let d2 = format!("{alt}.{s1}");
        let d3 = format!("{p}.{s2}");
        let d4 = format!("{alt}.{s2}");
        money(
            g,
            &format!("{p}.{line}"),
            label,
            label,
            C_F4562,
            &[&d1, &d2, &d3, &d4],
            {
                let p = p.to_string();
                let alt = alt.to_string();
                move |c| {
                    let v1 = get_money_either(c, &p, &alt, s1);
                    if !v1.is_zero() {
                        v1
                    } else {
                        get_money_either(c, &p, &alt, s2)
                    }
                }
            },
        )?;
    }

    // Part VI Amortization
    for a in 0..2 {
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        node(
            g,
            &format!("{p}.l42.{a}.a"),
            "Part VI Line 42(a): Description of costs",
            "Amortization description",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Value::Absent;
                }
                get_str_either(c, &p_c, &alt_c, &format!("amort.{a}.description"))
                    .or_else(|| {
                        get_str_either(c, &p_c, &alt_c, &format!("amort.item.{a}.description"))
                    })
                    .map(|s| Value::Text(s.to_string()))
                    .unwrap_or(Value::Absent)
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        node(
            g,
            &format!("{p}.l42.{a}.b"),
            "Part VI Line 42(b): Date amortization begins",
            "Amortization start date",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Value::Absent;
                }
                get_str_either(c, &p_c, &alt_c, &format!("amort.{a}.start_date"))
                    .or_else(|| {
                        get_str_either(c, &p_c, &alt_c, &format!("amort.item.{a}.start_date"))
                    })
                    .or_else(|| get_str_either(c, &p_c, &alt_c, &format!("amort.{a}.date_begins")))
                    .or_else(|| {
                        get_str_either(c, &p_c, &alt_c, &format!("amort.item.{a}.date_begins"))
                    })
                    .map(|s| Value::Text(s.to_string()))
                    .unwrap_or(Value::Absent)
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        money(
            g,
            &format!("{p}.l42.{a}.c"),
            "Part VI Line 42(c): Amortizable amount",
            "Amortizable cost",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Money::ZERO;
                }
                for s in [
                    format!("amort.{a}.cost"),
                    format!("amort.item.{a}.cost"),
                    format!("amort.{a}.amortizable_amount"),
                    format!("amort.item.{a}.amortizable_amount"),
                ] {
                    let v = get_money_either(c, &p_c, &alt_c, &s);
                    if !v.is_zero() {
                        return v;
                    }
                }
                Money::ZERO
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        node(
            g,
            &format!("{p}.l42.{a}.d"),
            "Part VI Line 42(d): Code section",
            "IRC code section",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Value::Absent;
                }
                get_str_either(c, &p_c, &alt_c, &format!("amort.{a}.code_section"))
                    .or_else(|| {
                        get_str_either(c, &p_c, &alt_c, &format!("amort.item.{a}.code_section"))
                    })
                    .map(|s| Value::Text(s.to_string()))
                    .unwrap_or(Value::Absent)
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        node(
            g,
            &format!("{p}.l42.{a}.e"),
            "Part VI Line 42(e): Amortization period",
            "Amortization period in months",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Value::Absent;
                }
                for s in [
                    format!("amort.{a}.months"),
                    format!("amort.item.{a}.months"),
                    format!("amort.{a}.period_months"),
                    format!("amort.item.{a}.period_months"),
                ] {
                    let m = get_int_either(c, &p_c, &alt_c, &s);
                    if m > 0 {
                        return Value::Integer(m);
                    }
                }
                Value::Absent
            },
        )?;
        let p_c = p.to_string();
        let alt_c = alt.to_string();
        let amp = dep_amort_p.clone();
        let amalt = dep_amort_alt.clone();
        money(
            g,
            &format!("{p}.l42.{a}.f"),
            "Part VI Line 42(f): Amortization for this year",
            "round((cost / months) * current_year_months)",
            C_AMORT,
            &[&dep_amort_p, &dep_amort_alt],
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Money::ZERO;
                }
                eval_amort_item(c, &p_c, &alt_c, a)
            },
        )?;
    }

    money(
        g,
        &format!("{p}.l42.f"),
        "Part VI Line 42(f): Total current-year amortization",
        "Sum of Line 42 column (f)",
        C_AMORT,
        &[&dep_amort_p, &dep_amort_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            let amp = dep_amort_p.clone();
            let amalt = dep_amort_alt.clone();
            move |c| {
                if !c.has_any(&amp) && !c.has_any(&amalt) {
                    return Money::ZERO;
                }
                (0..4).map(|a| eval_amort_item(c, &p, &alt, a)).sum()
            }
        },
    )?;

    copy(g, &format!("{p}.l42"), &format!("{p}.l42.f"), C_AMORT)?;

    let l43_in_p = format!("{p}.l43.prior_year_amortization");
    let l43_in_alt = format!("{alt}.l43.prior_year_amortization");
    let l43_user_p = format!("{p}.l43_user");
    let l43_user_alt = format!("{alt}.l43_user");
    money(
        g,
        &format!("{p}.l43"),
        "Part VI Line 43: Amortization of costs that began before 2026",
        "Prior-year amortization",
        C_AMORT,
        &[&l43_in_p, &l43_in_alt, &l43_user_p, &l43_user_alt],
        {
            let p = p.to_string();
            let alt = alt.to_string();
            move |c| {
                get_money_either(c, &p, &alt, "l43.prior_year_amortization")
                    + get_money_either(c, &p, &alt, "l43_user")
            }
        },
    )?;

    money(
        g,
        &format!("{p}.l44"),
        "Part VI Line 44: Total amortization",
        "Line 42(f) + Line 43",
        C_AMORT,
        &[&format!("{p}.l42.f"), &format!("{p}.l43")],
        {
            let p = p.to_string();
            move |c| c.get_money(&format!("{p}.l42.f")) + c.get_money(&format!("{p}.l43"))
        },
    )?;

    Ok(())
}

fn eval_sec179_item_elected(c: &EvalContext, p: &str, alt: &str, i: usize) -> Money {
    let cost = {
        let c1 = get_money_either(c, p, alt, &format!("sec179.{i}.cost"));
        if !c1.is_zero() {
            c1
        } else {
            get_money_either(c, p, alt, &format!("sec179.item.{i}.cost"))
        }
    };
    let raw = {
        let r1 = get_money_either(c, p, alt, &format!("sec179.{i}.elected_cost"));
        if !r1.is_zero() {
            r1
        } else {
            get_money_either(c, p, alt, &format!("sec179.item.{i}.elected_cost"))
        }
    };
    let is_heavy_suv = get_bool_either(c, p, alt, &format!("sec179.{i}.is_heavy_suv"))
        || get_bool_either(c, p, alt, &format!("sec179.item.{i}.is_heavy_suv"));
    Money::from_cents(compute_f4562_sec179_item_elected(
        cost.cents(),
        raw.cents(),
        is_heavy_suv,
        fp().sec179_suv_cap.cents(),
    ))
}

fn listed_sec179_qualifying_cost(c: &EvalContext, p: &str, alt: &str, v: usize) -> Money {
    let mut elected = Money::ZERO;
    for s in [
        format!("listed.{v}.elected_sec179"),
        format!("listed.item.{v}.elected_sec179"),
        format!("listed.{v}.sec179_elected"),
        format!("listed.item.{v}.sec179_elected"),
    ] {
        let v1 = get_money_either(c, p, alt, &s);
        if !v1.is_zero() {
            elected = v1;
            break;
        }
    }
    if elected.is_zero() {
        return Money::ZERO;
    }
    let cost = {
        let c1 = get_money_either(c, p, alt, &format!("listed.{v}.cost"));
        if !c1.is_zero() {
            c1
        } else {
            get_money_either(c, p, alt, &format!("listed.item.{v}.cost"))
        }
    };
    let pct = get_rate_either(c, p, alt, &format!("listed.{v}.business_use_pct"))
        .or_else(|| get_rate_either(c, p, alt, &format!("listed.{v}.business_pct")))
        .or_else(|| get_rate_either(c, p, alt, &format!("listed.item.{v}.business_use_pct")))
        .or_else(|| get_rate_either(c, p, alt, &format!("listed.item.{v}.business_pct")))
        .unwrap_or(Rate::ONE);
    cost.mul_rate_dollars(pct)
}

fn mirror_activity(g: &mut Graph, dst: &str, src: &str) -> Result<(), GraphError> {
    let money_suffixes = [
        "l1", "l2", "l3", "l4", "l5", "l6", "l6.c", "l6.0.b", "l6.0.c", "l6.1.b", "l6.1.c", "l7",
        "l8", "l9", "l10", "l11", "l12", "l13", "l14", "l14a", "l14b", "l14c", "l14d", "l15",
        "l16", "l17", "l19a", "l19a.c", "l19a.g", "l19b", "l19b.c", "l19b.g", "l19c", "l19c.c",
        "l19c.g", "l19d", "l19d.c", "l19d.g", "l19e", "l19e.c", "l19e.g", "l19f", "l19f.c",
        "l19f.g", "l19g", "l19g.c", "l19g.g", "l19h", "l19h.c", "l19h.g", "l19i", "l19i.c",
        "l19i.g", "l19j", "l19j.c", "l19j.g", "l19k", "l20a", "l20a.c", "l20a.g", "l20b", "l20b.c",
        "l20b.g", "l20c", "l20c.c", "l20c.g", "l20d", "l20d.c", "l20d.g", "l20e", "l20e.c",
        "l20e.g", "l21", "l22", "l23a", "l23b", "l25", "l26", "l26.e", "l26.h", "l27", "l27.e",
        "l27.h", "l28", "l29", "l42", "l42.f", "l42.0.c", "l42.0.f", "l42.1.c", "l42.1.f", "l43",
        "l44",
    ];
    for suf in money_suffixes {
        copy(g, &format!("{dst}.{suf}"), &format!("{src}.{suf}"), C_F4562)?;
    }
    let src_l33 = format!("{src}.l33");
    let src_l33_c = src_l33.clone();
    node(
        g,
        &format!("{dst}.l33"),
        "Part V Line 33: Total miles driven",
        &src_l33,
        C_LISTED,
        &[&src_l33],
        move |c| c.get(&src_l33_c).clone(),
    )?;
    Ok(())
}

fn register_return_summary(g: &mut Graph) -> Result<(), GraphError> {
    let acts = [
        "us.f4562.direct",
        "us.f4562.schc.0",
        "us.f4562.schc.1",
        "us.f4562.schc.2",
        "us.f4562.sche.0",
        "us.f4562.sche.1",
        "us.f4562.sche.2",
    ];

    let sum_across =
        |g: &mut Graph, suf: &str, label: &str, cite: &str| -> Result<(), GraphError> {
            let deps: Vec<String> = acts.iter().map(|a| format!("{a}.{suf}")).collect();
            let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
            money(
                g,
                &format!("us.f4562.{suf}"),
                label,
                &format!("Sum of {suf} across all Form 4562 activities"),
                cite,
                &dep_refs,
                {
                    let deps = deps.clone();
                    move |c| deps.iter().map(|d| c.get_money(d)).sum()
                },
            )
        };

    for i in 0..2 {
        let deps_a: Vec<String> = acts.iter().map(|a| format!("{a}.l6.{i}.a")).collect();
        let refs_a: Vec<&str> = deps_a.iter().map(String::as_str).collect();
        node(
            g,
            &format!("us.f4562.l6.{i}.a"),
            "Form 4562 Line 6(a): Description of property",
            "First non-absent Line 6(a) across activities",
            C_SEC179,
            &refs_a,
            {
                let deps_a = deps_a.clone();
                move |c| {
                    deps_a
                        .iter()
                        .find_map(|d| c.get_str(d).map(|s| Value::Text(s.to_string())))
                        .unwrap_or(Value::Absent)
                }
            },
        )?;
        sum_across(
            g,
            &format!("l6.{i}.b"),
            "Form 4562 Line 6(b): Cost",
            C_SEC179,
        )?;
        sum_across(
            g,
            &format!("l6.{i}.c"),
            "Form 4562 Line 6(c): Elected cost",
            C_SEC179,
        )?;
    }
    sum_across(
        g,
        "l6.c",
        "Form 4562 Line 6(c): Total non-listed elected section 179 cost",
        C_SEC179,
    )?;
    sum_across(
        g,
        "l6",
        "Form 4562 Line 6: Total non-listed elected section 179 cost",
        C_SEC179,
    )?;
    sum_across(
        g,
        "l7",
        "Form 4562 Line 7: Listed property elected section 179 cost",
        C_SEC179,
    )?;

    money(
        g,
        "us.f4562.l8",
        "Form 4562 Line 8: Total elected cost of section 179 property",
        "Line 6(c) + Line 7",
        C_SEC179,
        &["us.f4562.l6.c", "us.f4562.l7"],
        |c| c.get_money("us.f4562.l6.c") + c.get_money("us.f4562.l7"),
    )?;

    let l10_deps: Vec<String> = acts
        .iter()
        .flat_map(|a| {
            [
                format!("{a}.sec179.carryover_from_2025"),
                format!("{a}.sec179.prior_year_disallowed_carryover"),
            ]
        })
        .chain([
            "us.f4562.agg.sec179.carryover_from_2025".to_string(),
            "us.f4562.agg.sec179.prior_year_disallowed_carryover".to_string(),
        ])
        .collect();
    let l10_refs: Vec<&str> = l10_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f4562.l10",
        "Form 4562 Line 10: Carryover of disallowed deduction from 2025",
        "Return-level section 179 carryover from 2025",
        C_SEC179,
        &l10_refs,
        {
            let l10_deps = l10_deps.clone();
            move |c| {
                let agg1 = c.get_money("us.f4562.agg.sec179.carryover_from_2025");
                let agg2 = c.get_money("us.f4562.agg.sec179.prior_year_disallowed_carryover");
                if !agg1.is_zero() {
                    agg1
                } else if !agg2.is_zero() {
                    agg2
                } else {
                    l10_deps
                        .iter()
                        .filter(|d| !d.starts_with("us.f4562.agg.sec179."))
                        .map(|d| c.get_money(d))
                        .sum()
                }
            }
        },
    )?;

    let l2_deps: Vec<String> = acts
        .iter()
        .map(|a| format!("{a}.l2"))
        .chain(std::iter::once(
            "us.f4562.agg.sec179.total_qualifying_cost".to_string(),
        ))
        .collect();
    let l2_refs: Vec<&str> = l2_deps.iter().map(String::as_str).collect();
    money(
        g,
        "us.f4562.l2",
        "Form 4562 Line 2: Total cost of section 179 property placed in service",
        "Aggregate qualifying section 179 cost across all activities",
        C_SEC179,
        &l2_refs,
        move |c| {
            let agg = c.get_money("us.f4562.agg.sec179.total_qualifying_cost");
            if !agg.is_zero() {
                agg
            } else {
                acts.iter().map(|a| c.get_money(&format!("{a}.l2"))).sum()
            }
        },
    )?;

    money(
        g,
        "us.f4562.l1",
        "Form 4562 Line 1: Maximum section 179 amount",
        "$2,560,000 when Section 179 is active",
        C_SEC179,
        &["us.f4562.l2", "us.f4562.l8", "us.f4562.l10"],
        |c| {
            if !c.get_money("us.f4562.l2").is_zero()
                || !c.get_money("us.f4562.l8").is_zero()
                || !c.get_money("us.f4562.l10").is_zero()
            {
                fp().sec179_max
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.f4562.l3",
        "Form 4562 Line 3: Threshold cost of section 179 property before reduction",
        "$4,090,000 when Section 179 is active",
        C_SEC179,
        &["us.f4562.l1"],
        |c| {
            if !c.get_money("us.f4562.l1").is_zero() {
                fp().sec179_phaseout_threshold
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "us.f4562.l4",
        "Form 4562 Line 4: Reduction in limitation",
        "max(0, Line 2 - Line 3)",
        C_SEC179,
        &["us.f4562.l2", "us.f4562.l3"],
        |c| {
            Money::from_cents(compute_f4562_sec179_reduction(
                c.get_money("us.f4562.l2").cents(),
                c.get_money("us.f4562.l3").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f4562.l5",
        "Form 4562 Line 5: Dollar limitation for tax year",
        "max(0, Line 1 - Line 4) * MFS allocation pct (if MFS)",
        C_SEC179,
        &[
            "us.f4562.l1",
            "us.f4562.l4",
            "us.filing_status",
            "us.f4562.agg.sec179.**",
        ],
        |c| {
            let pct = c
                .get("us.f4562.agg.sec179.mfs_allocation_pct")
                .as_rate()
                .or_else(|| {
                    c.get("us.f4562.agg.sec179.mfs_elected_percentage")
                        .as_rate()
                })
                .unwrap_or(fp().sec179_mfs_default_rate);
            Money::from_cents(compute_f4562_sec179_dollar_limit(
                c.get_money("us.f4562.l1").cents(),
                c.get_money("us.f4562.l4").cents(),
                status(c) == FilingStatus::Mfs,
                to_exact(pct),
            ))
        },
    )?;

    money(
        g,
        "us.f4562.l9",
        "Form 4562 Line 9: Tentative deduction",
        "min(Line 5, Line 8)",
        C_SEC179,
        &["us.f4562.l5", "us.f4562.l8"],
        |c| {
            Money::from_cents(compute_f4562_sec179_tentative(
                c.get_money("us.f4562.l5").cents(),
                c.get_money("us.f4562.l8").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f4562.l11",
        "Form 4562 Line 11: Business income limitation",
        "min(max(0, active_trade_business_income), Line 5)",
        C_SEC179,
        &[
            "us.f4562.l5",
            "us.f4562.agg.sec179.**",
            "us.f4562.return_active_biz_income",
        ],
        |c| {
            let l5 = c.get_money("us.f4562.l5");
            if l5.is_zero() {
                return Money::ZERO;
            }
            let biz_inc = if !c
                .get("us.f4562.agg.sec179.active_trade_business_income")
                .is_absent()
            {
                c.get_money("us.f4562.agg.sec179.active_trade_business_income")
            } else {
                c.get_money("us.f4562.return_active_biz_income")
            };
            Money::from_cents(compute_f4562_sec179_biz_income_limit(
                biz_inc.cents(),
                l5.cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f4562.l12",
        "Form 4562 Line 12: Section 179 expense deduction",
        "min(Line 9 + Line 10, Line 11)",
        C_SEC179,
        &["us.f4562.l9", "us.f4562.l10", "us.f4562.l11"],
        |c| {
            Money::from_cents(
                compute_f4562_sec179_deduction(
                    c.get_money("us.f4562.l9").cents(),
                    c.get_money("us.f4562.l10").cents(),
                    c.get_money("us.f4562.l11").cents(),
                )
                .l12_deduction_cents,
            )
        },
    )?;

    money(
        g,
        "us.f4562.l13",
        "Form 4562 Line 13: Carryover of disallowed deduction to 2027",
        "max(0, Line 9 + Line 10 - Line 12)",
        C_SEC179,
        &["us.f4562.l9", "us.f4562.l10", "us.f4562.l12"],
        |c| {
            Money::from_cents(
                compute_f4562_sec179_deduction(
                    c.get_money("us.f4562.l9").cents(),
                    c.get_money("us.f4562.l10").cents(),
                    c.get_money("us.f4562.l12").cents(),
                )
                .l13_carryover_cents,
            )
        },
    )?;

    sum_across(
        g,
        "l14a",
        "Form 4562 Line 14a: Special depreciation allowance (§ 168(k))",
        C_BONUS,
    )?;
    sum_across(g, "l14b", "Form 4562 Line 14b: Specified plants", C_BONUS)?;
    sum_across(
        g,
        "l14c",
        "Form 4562 Line 14c: Reuse/recycle property",
        C_BONUS,
    )?;
    sum_across(
        g,
        "l14d",
        "Form 4562 Line 14d: Qualified production property",
        C_BONUS,
    )?;
    sum_across(
        g,
        "l14",
        "Form 4562 Line 14: Special depreciation allowance",
        C_BONUS,
    )?;
    sum_across(
        g,
        "l15",
        "Form 4562 Line 15: Property subject to § 168(f)(1)",
        C_BONUS,
    )?;
    sum_across(g, "l16", "Form 4562 Line 16: Other depreciation", C_BONUS)?;
    sum_across(
        g,
        "l17",
        "Form 4562 Line 17: Prior-year MACRS deductions",
        C_MACRS,
    )?;

    for (line, title, _) in GDS_LINES {
        if line == "l19i" || line == "l19j" {
            for idx in 0..2 {
                sum_across(
                    g,
                    &format!("{line}.{idx}.c"),
                    &format!("Form 4562 {line} row {idx} col (c): {title} basis"),
                    C_MACRS,
                )?;
                sum_across(
                    g,
                    &format!("{line}.{idx}.g"),
                    &format!("Form 4562 {line} row {idx} col (g): {title} deduction"),
                    C_MACRS,
                )?;
            }
        }
        sum_across(
            g,
            &format!("{line}.c"),
            &format!("Form 4562 {line}(c): {title} basis"),
            C_MACRS,
        )?;
        sum_across(
            g,
            &format!("{line}.g"),
            &format!("Form 4562 {line}(g): {title} deduction"),
            C_MACRS,
        )?;
        sum_across(
            g,
            line,
            &format!("Form 4562 {line}: {title} deduction"),
            C_MACRS,
        )?;
    }
    sum_across(
        g,
        "l19k",
        "Form 4562 Line 19k: Qualified production property (§ 168(n))",
        C_BONUS,
    )?;

    for (line, title, _) in ADS_LINES {
        sum_across(
            g,
            &format!("{line}.c"),
            &format!("Form 4562 {line}(c): {title} basis"),
            C_MACRS,
        )?;
        sum_across(
            g,
            &format!("{line}.g"),
            &format!("Form 4562 {line}(g): {title} deduction"),
            C_MACRS,
        )?;
        sum_across(
            g,
            line,
            &format!("Form 4562 {line}: {title} deduction"),
            C_MACRS,
        )?;
    }

    for v in 0..2 {
        sum_across(g, &format!("l26.{v}.e"), "Form 4562 Line 26(e)", C_LISTED)?;
        sum_across(g, &format!("l26.{v}.h"), "Form 4562 Line 26(h)", C_LISTED)?;
        sum_across(g, &format!("l26.{v}.i"), "Form 4562 Line 26(i)", C_LISTED)?;
        sum_across(g, &format!("l27.{v}.e"), "Form 4562 Line 27(e)", C_LISTED)?;
        sum_across(g, &format!("l27.{v}.h"), "Form 4562 Line 27(h)", C_LISTED)?;
    }
    sum_across(g, "l25", "Form 4562 Line 25", C_LISTED)?;
    sum_across(g, "l26.e", "Form 4562 Line 26(e)", C_LISTED)?;
    sum_across(g, "l26.h", "Form 4562 Line 26(h)", C_LISTED)?;
    sum_across(g, "l26", "Form 4562 Line 26", C_LISTED)?;
    sum_across(g, "l27.e", "Form 4562 Line 27(e)", C_LISTED)?;
    sum_across(g, "l27.h", "Form 4562 Line 27(h)", C_LISTED)?;
    sum_across(g, "l27", "Form 4562 Line 27", C_LISTED)?;
    sum_across(g, "l28", "Form 4562 Line 28", C_LISTED)?;
    sum_across(g, "l29", "Form 4562 Line 29", C_LISTED)?;

    for v in 0..2 {
        let deps: Vec<String> = acts.iter().map(|a| format!("{a}.l33.{v}")).collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();
        node(
            g,
            &format!("us.f4562.l33.{v}"),
            "Form 4562 Line 33: Total miles driven for vehicle",
            "Sum of vehicle miles across activities",
            C_LISTED,
            &dep_refs,
            {
                let deps = deps.clone();
                move |c| {
                    let s: i64 = deps.iter().map(|d| c.get_integer(d)).sum();
                    if s > 0 {
                        Value::Integer(s)
                    } else {
                        Value::Absent
                    }
                }
            },
        )?;
    }
    let l33_deps: Vec<String> = acts.iter().map(|a| format!("{a}.l33")).collect();
    let l33_refs: Vec<&str> = l33_deps.iter().map(String::as_str).collect();
    node(
        g,
        "us.f4562.l33",
        "Form 4562 Line 33: Total miles driven across all vehicles",
        "Sum of Line 33 across activities",
        C_LISTED,
        &l33_refs,
        {
            let l33_deps = l33_deps.clone();
            move |c| Value::Integer(l33_deps.iter().map(|d| c.get_integer(d)).sum())
        },
    )?;

    sum_across(g, "l21", "Form 4562 Line 21: Listed property", C_F4562)?;
    sum_across(
        g,
        "l23a",
        "Form 4562 Line 23a: Section 263A(f) interest",
        C_F4562,
    )?;
    sum_across(
        g,
        "l23b",
        "Form 4562 Line 23b: Other section 263A costs",
        C_F4562,
    )?;

    let ret_l22_deps = [
        "us.f4562.l12",
        "us.f4562.l14",
        "us.f4562.l15",
        "us.f4562.l16",
        "us.f4562.l17",
        "us.f4562.l19a.g",
        "us.f4562.l19b.g",
        "us.f4562.l19c.g",
        "us.f4562.l19d.g",
        "us.f4562.l19e.g",
        "us.f4562.l19f.g",
        "us.f4562.l19g.g",
        "us.f4562.l19h.g",
        "us.f4562.l19i.g",
        "us.f4562.l19j.g",
        "us.f4562.l19k",
        "us.f4562.l20a.g",
        "us.f4562.l20b.g",
        "us.f4562.l20c.g",
        "us.f4562.l20d.g",
        "us.f4562.l20e.g",
        "us.f4562.l21",
        "us.f4562.short_tax_year",
        "us.f4562.has_k1_sec179_flowthrough",
        "us.f4562.is_employee_f2106",
        "us.f4562.has_indian_reservation_property",
        "us.f4562.has_zone_recapture",
        "us.f4562.has_special_allowance_179d_168m",
        "us.f4562.has_like_kind_exchange_1031",
    ];
    money(
        g,
        "us.f4562.l22",
        "Form 4562 Line 22: Total depreciation deduction",
        "Line 12 + Lines 14..17 + Lines 19a..19k + Lines 20a..20e + Line 21",
        C_F4562,
        &ret_l22_deps,
        |c| {
            for flag in [
                "us.f4562.short_tax_year",
                "us.f4562.has_k1_sec179_flowthrough",
                "us.f4562.is_employee_f2106",
                "us.f4562.has_indian_reservation_property",
                "us.f4562.has_zone_recapture",
                "us.f4562.has_special_allowance_179d_168m",
                "us.f4562.has_like_kind_exchange_1031",
            ] {
                if c.get_bool(flag) {
                    unsupported(c, flag, C_F4562);
                }
            }
            [
                "us.f4562.l12",
                "us.f4562.l14",
                "us.f4562.l15",
                "us.f4562.l16",
                "us.f4562.l17",
                "us.f4562.l19a.g",
                "us.f4562.l19b.g",
                "us.f4562.l19c.g",
                "us.f4562.l19d.g",
                "us.f4562.l19e.g",
                "us.f4562.l19f.g",
                "us.f4562.l19g.g",
                "us.f4562.l19h.g",
                "us.f4562.l19i.g",
                "us.f4562.l19j.g",
                "us.f4562.l19k",
                "us.f4562.l20a.g",
                "us.f4562.l20b.g",
                "us.f4562.l20c.g",
                "us.f4562.l20d.g",
                "us.f4562.l20e.g",
                "us.f4562.l21",
            ]
            .iter()
            .map(|id| c.get_money(id))
            .sum()
        },
    )?;

    for a in 0..2 {
        for (col, is_str, label) in [
            ("a", true, "Description"),
            ("b", true, "Start date"),
            ("d", true, "Code section"),
        ] {
            if is_str {
                let deps: Vec<String> = acts
                    .iter()
                    .map(|act| format!("{act}.l42.{a}.{col}"))
                    .collect();
                let refs: Vec<&str> = deps.iter().map(String::as_str).collect();
                node(
                    g,
                    &format!("us.f4562.l42.{a}.{col}"),
                    &format!("Form 4562 Line 42({col}): {label}"),
                    label,
                    C_AMORT,
                    &refs,
                    {
                        let deps = deps.clone();
                        move |c| {
                            deps.iter()
                                .find_map(|d| c.get_str(d).map(|s| Value::Text(s.to_string())))
                                .unwrap_or(Value::Absent)
                        }
                    },
                )?;
            }
        }
        sum_across(g, &format!("l42.{a}.c"), "Form 4562 Line 42(c)", C_AMORT)?;
        let deps_e: Vec<String> = acts.iter().map(|act| format!("{act}.l42.{a}.e")).collect();
        let refs_e: Vec<&str> = deps_e.iter().map(String::as_str).collect();
        node(
            g,
            &format!("us.f4562.l42.{a}.e"),
            "Form 4562 Line 42(e): Amortization period",
            "Amortization period in months",
            C_AMORT,
            &refs_e,
            {
                let deps_e = deps_e.clone();
                move |c| {
                    deps_e
                        .iter()
                        .find_map(|d| {
                            let m = c.get_integer(d);
                            if m > 0 { Some(Value::Integer(m)) } else { None }
                        })
                        .unwrap_or(Value::Absent)
                }
            },
        )?;
        sum_across(g, &format!("l42.{a}.f"), "Form 4562 Line 42(f)", C_AMORT)?;
    }

    sum_across(g, "l42.f", "Form 4562 Line 42(f)", C_AMORT)?;
    sum_across(g, "l42", "Form 4562 Line 42", C_AMORT)?;
    sum_across(g, "l43", "Form 4562 Line 43", C_AMORT)?;
    sum_across(g, "l44", "Form 4562 Line 44", C_AMORT)?;

    let req_money_deps = [
        "us.f4562.l2",
        "us.f4562.l8",
        "us.f4562.l10",
        "us.f4562.l12",
        "us.f4562.l13",
        "us.f4562.l14",
        "us.f4562.l15",
        "us.f4562.l16",
        "us.f4562.l19a.c",
        "us.f4562.l19b.c",
        "us.f4562.l19c.c",
        "us.f4562.l19d.c",
        "us.f4562.l19e.c",
        "us.f4562.l19f.c",
        "us.f4562.l19g.c",
        "us.f4562.l19h.c",
        "us.f4562.l19i.c",
        "us.f4562.l19j.c",
        "us.f4562.l19k",
        "us.f4562.l20a.c",
        "us.f4562.l20b.c",
        "us.f4562.l20c.c",
        "us.f4562.l20d.c",
        "us.f4562.l20e.c",
        "us.f4562.l21",
        "us.f4562.l25",
        "us.f4562.l26.e",
        "us.f4562.l27.e",
        "us.f4562.l28",
        "us.f4562.l29",
        "us.f4562.l42",
        "us.f4562.l42.0.c",
        "us.f4562.l42.1.c",
    ];
    let mut req_deps: Vec<&str> = req_money_deps.to_vec();
    req_deps.push("us.f4562.l33");
    req_deps.push("us.schc.*.requires_form_4562");
    node(
        g,
        "us.f4562.required",
        "Form 4562 required",
        "True when Section 179, 2026 placed-in-service depreciation, listed property, or 2026 amortization is claimed",
        C_F4562,
        &req_deps,
        move |c| {
            let req = req_money_deps.iter().any(|id| !c.get_money(id).is_zero())
                || c.get_integer("us.f4562.l33") > 0
                || c.query("us.schc.*.requires_form_4562")
                    .iter()
                    .any(|(_, v)| v.as_bool() == Some(true));
            Value::Bool(req)
        },
    )?;

    Ok(())
}
