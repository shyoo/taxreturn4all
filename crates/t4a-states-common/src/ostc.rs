//! Shared Other-State Tax Credit (OSTC) and reciprocal wage agreement helpers.
//!
//! Zero floating-point arithmetic: uses exact [`Money`] and [`Rate`].

use t4a_money::{Money, Rate};

use crate::apportionment::{
    ApportionmentRatioConfig, compute_apportionment_ratio, compute_apportionment_ratio_truncated,
    prorate_by_ratio,
};

/// Configuration for proportional Other-State Tax Credit calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OstcRatioConfig {
    /// Decimal places for `other_qualifying_income / home_income_base`
    /// (e.g. `3` for IL Schedule CR / VA Schedule OSC, `6` for NJ Schedule NJ-COJ).
    pub decimal_places: u32,
    /// Whether to round intermediate/credit amounts to whole dollars.
    pub round_credit_to_dollars: bool,
}

/// Output of an Other-State Tax Credit computation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OstcResult {
    /// Ratio of double-taxed out-of-state income to home income base (clamped to `[0, 1]`).
    pub ratio: Rate,
    /// Home-state tax attributable to the qualifying out-of-state income.
    pub home_tax_limit: Money,
    /// Allowable nonrefundable credit (`min(other_state_tax_paid, home_tax_limit, home_tax_before_credit)`).
    pub credit: Money,
}

/// Evaluates the standard proportional Other-State Tax Credit:
/// `ratio = clamp_unit(round(other_qualifying_income / home_income_base, cfg.decimal_places))`,
/// `home_tax_limit = home_tax_before_credit * ratio`,
/// `credit = min(other_state_tax_paid, home_tax_limit, home_tax_before_credit)`.
pub fn eval_proportional_ostc(
    other_qualifying_income: Money,
    home_income_base: Money,
    home_tax_before_credit: Money,
    other_state_tax_paid: Money,
    cfg: OstcRatioConfig,
) -> OstcResult {
    eval_proportional_ostc_inner(
        other_qualifying_income,
        home_income_base,
        home_tax_before_credit,
        other_state_tax_paid,
        cfg,
        false,
    )
}

/// Evaluates proportional Other-State Tax Credit using **truncated** (floor toward zero) ratio
/// precision — e.g. Ohio `Form IT RC` Line 4 ("Carry to four digits without rounding").
pub fn eval_proportional_ostc_truncated(
    other_qualifying_income: Money,
    home_income_base: Money,
    home_tax_before_credit: Money,
    other_state_tax_paid: Money,
    cfg: OstcRatioConfig,
) -> OstcResult {
    eval_proportional_ostc_inner(
        other_qualifying_income,
        home_income_base,
        home_tax_before_credit,
        other_state_tax_paid,
        cfg,
        true,
    )
}

fn eval_proportional_ostc_inner(
    other_qualifying_income: Money,
    home_income_base: Money,
    home_tax_before_credit: Money,
    other_state_tax_paid: Money,
    cfg: OstcRatioConfig,
    truncate: bool,
) -> OstcResult {
    let base = home_income_base.non_negative();
    let home_tax = home_tax_before_credit.non_negative();
    let other_tax = other_state_tax_paid.non_negative();
    let qual = other_qualifying_income.non_negative().min(base);
    if qual.is_zero() || base.is_zero() || home_tax.is_zero() || other_tax.is_zero() {
        return OstcResult {
            ratio: Rate::ZERO,
            home_tax_limit: Money::ZERO,
            credit: Money::ZERO,
        };
    }

    let ratio_cfg = ApportionmentRatioConfig {
        decimal_places: cfg.decimal_places,
        cap_at_one: true,
    };
    let ratio = if truncate {
        compute_apportionment_ratio_truncated(qual, base, ratio_cfg)
    } else {
        compute_apportionment_ratio(qual, base, ratio_cfg)
    };
    let home_tax_limit = prorate_by_ratio(home_tax, ratio, cfg.round_credit_to_dollars);
    let credit = other_tax.min(home_tax_limit).min(home_tax).non_negative();
    OstcResult {
        ratio,
        home_tax_limit,
        credit,
    }
}

/// Evaluates a flat-rate Other-State Tax Credit (e.g. Pennsylvania `Schedule G-L`):
/// `home_tax_limit = other_qualifying_income * home_flat_rate`,
/// `credit = min(other_state_tax_paid, home_tax_limit, home_tax_before_credit)`.
pub fn eval_flat_rate_ostc(
    other_qualifying_income: Money,
    home_flat_rate: Rate,
    home_tax_before_credit: Money,
    other_state_tax_paid: Money,
    round_credit_to_dollars: bool,
) -> OstcResult {
    let home_tax = home_tax_before_credit.non_negative();
    let other_tax = other_state_tax_paid.non_negative();
    let qual = other_qualifying_income.non_negative();
    if qual.is_zero() || home_tax.is_zero() || other_tax.is_zero() || home_flat_rate <= Rate::ZERO {
        return OstcResult {
            ratio: Rate::ZERO,
            home_tax_limit: Money::ZERO,
            credit: Money::ZERO,
        };
    }

    let home_tax_limit = prorate_by_ratio(qual, home_flat_rate, round_credit_to_dollars);
    let credit = other_tax.min(home_tax_limit).min(home_tax).non_negative();
    OstcResult {
        ratio: home_flat_rate,
        home_tax_limit,
        credit,
    }
}

/// Evaluates a nonresident "reverse credit" (e.g. Virginia `Form 763` Schedule OSC for residents
/// of `AZ`, `CA`, or `OR`):
/// `ratio = clamp_unit(round(va_taxable / other_qualifying_taxable, cfg.decimal_places))`,
/// `home_tax_limit = other_state_tax_paid * ratio`,
/// `credit = min(va_tax, home_tax_limit)`.
pub fn eval_reverse_ostc(
    home_taxable: Money,
    other_qualifying_taxable: Money,
    home_tax: Money,
    other_state_tax_paid: Money,
    cfg: OstcRatioConfig,
) -> OstcResult {
    let va_tax = home_tax.non_negative();
    let other_tax = other_state_tax_paid.non_negative();
    let va_inc = home_taxable.non_negative();
    let other_inc = other_qualifying_taxable.non_negative();
    if va_tax.is_zero() || other_tax.is_zero() || va_inc.is_zero() || other_inc.is_zero() {
        return OstcResult {
            ratio: Rate::ZERO,
            home_tax_limit: Money::ZERO,
            credit: Money::ZERO,
        };
    }

    let ratio = compute_apportionment_ratio(
        va_inc,
        other_inc,
        ApportionmentRatioConfig {
            decimal_places: cfg.decimal_places,
            cap_at_one: true,
        },
    );
    let scaled_other_tax = prorate_by_ratio(other_tax, ratio, cfg.round_credit_to_dollars);
    let credit = va_tax.min(scaled_other_tax).non_negative();
    OstcResult {
        ratio,
        home_tax_limit: scaled_other_tax,
        credit,
    }
}

/// Citation-backed wage reciprocity entry for a jurisdiction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReciprocityRule {
    pub home_state: &'static str,
    pub reciprocal_states: &'static [&'static str],
    pub citation: &'static str,
}

/// Verified interstate wage reciprocity agreements used by Wave A modules.
pub const RECIPROCITY_RULES: &[ReciprocityRule] = &[
    ReciprocityRule {
        home_state: "il",
        reciprocal_states: &["ia", "ky", "mi", "wi"],
        citation: "ildor.il1040i.2025 p.3; ildor.schnri.2025 p.7",
    },
    ReciprocityRule {
        home_state: "pa",
        reciprocal_states: &["in", "md", "nj", "oh", "va", "wv"],
        citation: "pa-dor.pa40in.2025 p.11; pa-dor.pit-guide-deductions-credits.2025 p.4",
    },
    ReciprocityRule {
        home_state: "nj",
        reciprocal_states: &["pa"],
        citation: "nj-dot.nj1040i.2025 p.31; pa-dor.pa40in.2025 p.11",
    },
    ReciprocityRule {
        home_state: "va",
        reciprocal_states: &["dc", "ky", "md", "pa", "wv"],
        citation: "va-tax.i760.2025 p.32; va-tax.i763.2025 p.22",
    },
    ReciprocityRule {
        home_state: "oh",
        reciprocal_states: &["in", "ky", "mi", "pa", "wv"],
        citation: "oh-tax.it1040-booklet.2025 pp.20, 40; oh-tax.itrc.2025 p.1",
    },
    ReciprocityRule {
        home_state: "mi",
        reciprocal_states: &["il", "in", "ky", "mn", "oh", "wi"],
        citation: "mi-treasury.mi1040-book.2025 pp.7, 10; mi-treasury.schedule-nr.2025 p.2",
    },
    ReciprocityRule {
        home_state: "mn",
        reciprocal_states: &["mi", "nd"],
        citation: "mn-dor.m1nr.2026 p.4; mn-dor.m1cr.2026 p.2",
    },
    ReciprocityRule {
        home_state: "wi",
        reciprocal_states: &["il", "in", "ky", "mi"],
        citation: "wi-dor.form1npr-inst.2026 p.17; wi-dor.sch-os-inst.2026 p.1",
    },
    ReciprocityRule {
        home_state: "in",
        reciprocal_states: &["ky", "mi", "oh", "pa", "wi"],
        citation: "in-dor.it40pnr-booklet.2025 pp.9, 45; in-dor.it40-booklet.2025 p.38",
    },
    ReciprocityRule {
        home_state: "ky",
        reciprocal_states: &["il", "in", "mi", "oh", "va", "wi", "wv"],
        citation: "ky-dor.f740-np-instructions.2025 p.7; ky-dor.f740-np-r.2025 p.1",
    },
    ReciprocityRule {
        home_state: "ia",
        reciprocal_states: &["il"],
        citation: "ia-dor.ia126.2025 Line 1; ia-dor.ia130.2025 p.1; ia-dor.ia1040-instructions.2025 pp.19, 87-88",
    },
    ReciprocityRule {
        home_state: "wv",
        reciprocal_states: &["ky", "md", "oh", "pa", "va"],
        citation: "wv-tax.sch_a.2025 p.2; wv-tax.sch_e.2025 p.1; wv-tax.i_it140.2025 pp.17, 30, 33",
    },
];

/// Reverse-credit states for Virginia Form 763 nonresidents (`va-tax.i763.2025` pp. 14, 34).
pub const VA_REVERSE_CREDIT_STATES: &[&str] = &["az", "ca", "dc", "or"];

/// Reverse-credit states for Arizona Form 309 (`azdor.i309.2025` p. 2; `A.R.S. § 43-1096`).
pub const AZ_REVERSE_CREDIT_STATES: &[&str] = &["ca", "in", "or", "va"];

/// Group C reverse-credit jurisdictions for Indiana (`in-dor.it40pnr-booklet.2025` p. 45).
pub const IN_REVERSE_CREDIT_STATES: &[&str] = &["az", "dc", "or"];

/// Border states exempt from Wisconsin Schedule OS Line 34 proportional cap (`wi-dor.sch-os.2026` Lines 23, 38).
pub const WI_UNCAPPED_OSTC_STATES: &[&str] = &["ia", "il", "mi", "mn"];

/// Returns the list of reciprocal wage-agreement state codes (lowercase) for `home_state`, or `&[]`.
pub fn reciprocal_states(home_state: &str) -> &'static [&'static str] {
    let target = home_state.trim().to_ascii_lowercase();
    RECIPROCITY_RULES
        .iter()
        .find(|r| r.home_state == target)
        .map_or(&[], |r| r.reciprocal_states)
}

/// Returns `true` when `home_state` and `other_state` have a reciprocal wage agreement in
/// [`RECIPROCITY_RULES`] (case-insensitive).
pub fn is_wage_reciprocal(home_state: &str, other_state: &str) -> bool {
    let other = other_state.trim().to_ascii_lowercase();
    reciprocal_states(home_state).contains(&other.as_str())
}

/// Returns `true` if `other_state` is a Virginia reverse-credit state (`AZ`, `CA`, `DC`, or `OR`).
pub fn is_va_reverse_credit_state(other_state: &str) -> bool {
    let other = other_state.trim().to_ascii_lowercase();
    VA_REVERSE_CREDIT_STATES.contains(&other.as_str())
}

/// Returns `true` if `other_state` is an Arizona Form 309 reverse-credit state (`CA`, `IN`, `OR`, or `VA`).
pub fn is_az_reverse_credit_state(other_state: &str) -> bool {
    let other = other_state.trim().to_ascii_lowercase();
    AZ_REVERSE_CREDIT_STATES.contains(&other.as_str())
}

/// Returns `true` if `other_state` is an Indiana Group C reverse-credit jurisdiction (`AZ`, `DC`, or `OR`).
pub fn is_in_reverse_credit_state(other_state: &str) -> bool {
    let other = other_state.trim().to_ascii_lowercase();
    IN_REVERSE_CREDIT_STATES.contains(&other.as_str())
}

/// Returns `true` if `other_state` skips Wisconsin Schedule OS Line 34 proportional cap (`IA`, `IL`, `MI`, or `MN`).
pub fn is_wi_uncapped_ostc_state(other_state: &str) -> bool {
    let other = other_state.trim().to_ascii_lowercase();
    WI_UNCAPPED_OSTC_STATES.contains(&other.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(dollars: i64) -> Money {
        Money::from_dollars(dollars)
    }

    #[test]
    fn proportional_flat_and_reverse_ostc_work() {
        let il_cfg = OstcRatioConfig {
            decimal_places: 3,
            round_credit_to_dollars: true,
        };
        // $40,000 other / $100,000 IL base = 0.400 -> limit 40% * $4,800 = $1,920 vs $2,500 paid -> $1,920
        let res = eval_proportional_ostc(d(40_000), d(100_000), d(4_800), d(2_500), il_cfg);
        assert_eq!(res.ratio, Rate::new(400, 1000));
        assert_eq!(res.home_tax_limit, d(1_920));
        assert_eq!(res.credit, d(1_920));

        // Capped when other qualifying income > home base
        let capped = eval_proportional_ostc(d(150_000), d(100_000), d(4_800), d(6_000), il_cfg);
        assert_eq!(capped.ratio, Rate::ONE);
        assert_eq!(capped.credit, d(4_800));

        // PA flat 3.07% on $50,000 NY wages ($2,500 NY tax paid, $3,070 PA tax total)
        let pa = eval_flat_rate_ostc(
            d(50_000),
            Rate::percent("3.07").unwrap(),
            d(3_070),
            d(2_500),
            true,
        );
        assert_eq!(pa.home_tax_limit, d(1_535));
        assert_eq!(pa.credit, d(1_535));

        // VA Form 763 reverse credit: $20k VA / $80k CA = 0.250 * $3,200 CA tax = $800 vs VA tax $1,000 -> $800
        let rev = eval_reverse_ostc(d(20_000), d(80_000), d(1_000), d(3_200), il_cfg);
        assert_eq!(rev.ratio, Rate::new(250, 1000));
        assert_eq!(rev.home_tax_limit, d(800));
        assert_eq!(rev.credit, d(800));
    }

    #[test]
    fn reciprocity_and_reverse_credit_lookups_are_case_insensitive() {
        assert!(is_wage_reciprocal("IL", "wi"));
        assert!(is_wage_reciprocal("pa", "NJ"));
        assert!(is_wage_reciprocal("nj", "pa"));
        assert!(is_wage_reciprocal("va", "MD"));
        assert!(is_wage_reciprocal("oh", "MI"));
        assert!(is_wage_reciprocal("mi", "oh"));
        assert!(is_wage_reciprocal("mn", "mi"));
        assert!(is_wage_reciprocal("mn", "ND"));
        assert!(!is_wage_reciprocal("mn", "wi"));
        assert!(is_wage_reciprocal("wi", "il"));
        assert!(is_wage_reciprocal("wi", "KY"));
        assert!(!is_wage_reciprocal("wi", "mn"));
        assert!(is_wage_reciprocal("in", "oh"));
        assert!(is_wage_reciprocal("in", "wi"));
        assert!(is_wage_reciprocal("ky", "IL"));
        assert!(is_wage_reciprocal("ky", "oh"));
        assert!(is_wage_reciprocal("ky", "wv"));
        assert!(!is_wage_reciprocal("ky", "tn"));
        assert!(is_wage_reciprocal("ia", "IL"));
        assert!(!is_wage_reciprocal("ia", "mn"));
        assert!(is_wage_reciprocal("wv", "ky"));
        assert!(is_wage_reciprocal("wv", "md"));
        assert!(is_wage_reciprocal("wv", "oh"));
        assert!(is_wage_reciprocal("wv", "pa"));
        assert!(is_wage_reciprocal("wv", "va"));
        assert!(!is_wage_reciprocal("wv", "nc"));
        assert!(!is_wage_reciprocal("ky", "ny"));
        assert!(!is_wage_reciprocal("ga", "al"));
        assert!(!is_wage_reciprocal("nc", "va"));
        assert!(!is_wage_reciprocal("pa", "ny"));
        assert!(!is_wage_reciprocal("co", "ut"));
        assert!(!is_wage_reciprocal("mo", "ks"));
        assert!(!is_wage_reciprocal("az", "ca"));
        assert!(is_va_reverse_credit_state("CA"));
        assert!(!is_va_reverse_credit_state("ny"));
        assert!(is_az_reverse_credit_state("ca"));
        assert!(is_az_reverse_credit_state("VA"));
        assert!(!is_az_reverse_credit_state("ny"));
        assert!(is_in_reverse_credit_state("AZ"));
        assert!(is_in_reverse_credit_state("dc"));
        assert!(!is_in_reverse_credit_state("ny"));
        assert!(is_wi_uncapped_ostc_state("MN"));
        assert!(is_wi_uncapped_ostc_state("il"));
        assert!(!is_wi_uncapped_ostc_state("ny"));

        // Truncated proportional OSTC (OH IT RC): 2/3 truncated to 4 places = 0.6666 -> $1,000 * 0.6666 = $666.60 -> $667
        let oh_cfg = OstcRatioConfig {
            decimal_places: 4,
            round_credit_to_dollars: true,
        };
        let oh_res =
            eval_proportional_ostc_truncated(d(20_000), d(30_000), d(1_000), d(900), oh_cfg);
        assert_eq!(oh_res.ratio, Rate::new(6666, 10_000));
        assert_eq!(oh_res.home_tax_limit, d(667));
        assert_eq!(oh_res.credit, d(667));
    }
}
