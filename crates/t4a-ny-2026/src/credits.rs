//! New York State refundable credits rules for tax year 2026 (Phase 2: Form IT-213 & Form IT-215).
//!
//! Specification: `research/specs/2026/ny/it201-phase2.md`

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

const IT201_CREDITS: &str = "Form IT-201 (2025) Step 8; IT-201-I (2025) pp.19-21";
const IT201_PMT: &str = "Form IT-201 (2025) Step 8; IT-201-I (2025) pp.19-22";
const IT213: &str = "Form IT-213 (2025); nys.escc.2026; Tax Law § 606(c-1)";
const IT215: &str =
    "Form IT-215 (2025); nys.eitc-params.2026; nys.eic.2026; Tax Law §§ 606(d), 1310(f)";

/// The New York Phase-2 refundable credits parameters file, verbatim.
pub const CREDITS_PARAMS_TOML: &str = include_str!("../credits_params.toml");

fn decimal_rate<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::decimal(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByStatus<T> {
    pub mfj: T,
    pub single: T,
    pub hoh: T,
    pub qss: T,
    pub mfs: T,
}

impl<T> ByStatus<T> {
    pub fn get(&self, s: FilingStatus) -> &T {
        match s {
            FilingStatus::Single => &self.single,
            FilingStatus::Mfj => &self.mfj,
            FilingStatus::Mfs => &self.mfs,
            FilingStatus::Hoh => &self.hoh,
            FilingStatus::Qss => &self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub empire_state_child_credit: EmpireStateChildCreditParams,
    pub earned_income_credit: EarnedIncomeCreditParams,
}

impl CreditsParams {
    pub fn load() -> &'static CreditsParams {
        static PARAMS: OnceLock<CreditsParams> = OnceLock::new();
        PARAMS
            .get_or_init(|| toml::from_str(CREDITS_PARAMS_TOML).expect("valid credits_params.toml"))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmpireStateChildCreditParams {
    pub source: String,
    pub credit_per_child_under_4: Money,
    pub credit_per_child_age_4_to_16: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub phaseout_rate: Rate,
    pub fagi_rounding_divisor: Money,
    pub thresholds: ByStatus<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycEicRateTier {
    pub over: Money,
    pub under: Option<Money>,
    pub is_transition: bool,
    pub subtrahend: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub base_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EarnedIncomeCreditParams {
    pub source: String,
    pub max_investment_income: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub nys_eic_rate: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub nyc_eic_slope: Rate,
    pub nyc_rate_table: Vec<NycEicRateTier>,
}

fn has_it213_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it213.claim_credit")
        || c.get_integer("ny.it213.l1") > 0
        || c.get_integer("ny.it213.l3") > 0
        || !c.query("ny.it213.child.*.age_dec31").is_empty()
        || !c.query("ny.it213.part2.child.*.age_dec31").is_empty()
}

fn has_it215_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it215.claim_credit")
        || c.get_bool("ny.it215.claimed_federal_eic")
        || c.get_bool("ny.it215.l1")
        || c.get_bool("ny.it215.l2")
        || c.get_bool("ny.it215.investment_income_exceeded")
        || c.get_money("ny.it215.l10") > Money::ZERO
        || c.get_money("us.f1040.l27a") > Money::ZERO
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // =========================================================================================
    // Form IT-213: Claim for Empire State Child Credit ($1,000 under 4 / $500 ages 4-16)
    // =========================================================================================
    node(
        g,
        "ny.it213.l1",
        "Number of qualifying children under age 4",
        "Count of qualifying children with age < 4",
        IT213,
        &[
            "ny.it213.l1",
            "ny.it213.child.**",
            "ny.it213.child.*.age_dec31",
            "ny.it213.part2.child.**",
            "ny.it213.part2.child.*.age_dec31",
        ],
        |c| {
            let mut count = 0i64;
            let mut has_children = false;
            for (_, v) in c.query("ny.it213.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer()
                    && age < 4
                {
                    count += 1;
                }
            }
            for (_, v) in c.query("ny.it213.part2.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer()
                    && age < 4
                {
                    count += 1;
                }
            }
            if has_children {
                return Value::Integer(count);
            }
            Value::Integer(c.get_integer("ny.it213.l1"))
        },
    )?;

    money(
        g,
        "ny.it213.l2",
        "Line 1 multiplied by $1,000",
        "ny.it213.l1 * $1,000",
        IT213,
        &["ny.it213.l1"],
        |c| {
            let params = CreditsParams::load();
            let count = c.get_integer("ny.it213.l1");
            Money::from_cents(
                count
                    * params
                        .empire_state_child_credit
                        .credit_per_child_under_4
                        .cents(),
            )
        },
    )?;

    node(
        g,
        "ny.it213.l3",
        "Number of qualifying children age 4 to 16",
        "Count of qualifying children with 4 <= age <= 16",
        IT213,
        &[
            "ny.it213.l3",
            "ny.it213.child.**",
            "ny.it213.child.*.age_dec31",
            "ny.it213.part2.child.**",
            "ny.it213.part2.child.*.age_dec31",
        ],
        |c| {
            let mut count = 0i64;
            let mut has_children = false;
            for (_, v) in c.query("ny.it213.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer()
                    && (4..=16).contains(&age)
                {
                    count += 1;
                }
            }
            for (_, v) in c.query("ny.it213.part2.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer()
                    && (4..=16).contains(&age)
                {
                    count += 1;
                }
            }
            if has_children {
                return Value::Integer(count);
            }
            Value::Integer(c.get_integer("ny.it213.l3"))
        },
    )?;

    money(
        g,
        "ny.it213.l4",
        "Line 3 multiplied by $500",
        "ny.it213.l3 * $500",
        IT213,
        &["ny.it213.l3"],
        |c| {
            let params = CreditsParams::load();
            let count = c.get_integer("ny.it213.l3");
            Money::from_cents(
                count
                    * params
                        .empire_state_child_credit
                        .credit_per_child_age_4_to_16
                        .cents(),
            )
        },
    )?;

    money(
        g,
        "ny.it213.l5",
        "Tentative credit before phaseout",
        "ny.it213.l2 + ny.it213.l4",
        IT213,
        &["ny.it213.l2", "ny.it213.l4"],
        |c| c.get_money("ny.it213.l2") + c.get_money("ny.it213.l4"),
    )?;

    money(
        g,
        "ny.it213.l6",
        "Federal AGI rounded down to nearest $1,000",
        "floor(ny.it201.l19 / 1000) * 1000",
        IT213,
        &["ny.it201.l19", "us.f1040.l11b"],
        |c| {
            let params = CreditsParams::load();
            let div = (params
                .empire_state_child_credit
                .fagi_rounding_divisor
                .cents()
                / 100)
                .max(1);
            let fagi = c.get_money("ny.it201.l19");
            if fagi <= Money::ZERO {
                Money::ZERO
            } else {
                let dollars = fagi.cents() / 100;
                Money::from_dollars((dollars / div) * div)
            }
        },
    )?;

    money(
        g,
        "ny.it213.l7",
        "Excess of Line 6 over filing status threshold",
        "max(0, ny.it213.l6 - threshold)",
        IT213,
        &["ny.it213.l6", "ny.filing_status", "us.filing_status"],
        |c| {
            let params = CreditsParams::load();
            let threshold = params.empire_state_child_credit.thresholds.get(status(c));
            (c.get_money("ny.it213.l6") - *threshold).non_negative()
        },
    )?;

    money(
        g,
        "ny.it213.l8",
        "Phaseout amount",
        "round_dollars(ny.it213.l7 * 1.65%)",
        IT213,
        &["ny.it213.l7"],
        |c| {
            let params = CreditsParams::load();
            c.get_money("ny.it213.l7")
                .mul_rate_dollars(params.empire_state_child_credit.phaseout_rate)
        },
    )?;

    money(
        g,
        "ny.it213.l9",
        "Empire State child credit",
        "max(0, ny.it213.l5 - ny.it213.l8)",
        IT213,
        &["ny.it213.l5", "ny.it213.l8"],
        |c| (c.get_money("ny.it213.l5") - c.get_money("ny.it213.l8")).non_negative(),
    )?;

    // =========================================================================================
    // Form IT-215: Claim for Earned Income Credit
    // =========================================================================================
    node(
        g,
        "ny.it215.l1",
        "Line 1: Claimed federal EIC",
        "Yes if claimed federal EIC on Form 1040 Line 27a",
        IT215,
        &[
            "ny.it215.l1",
            "ny.it215.claim_credit",
            "ny.it215.claimed_federal_eic",
            "ny.it215.l10",
            "us.f1040.l27a",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ny.it215.l1")
                    || c.get_bool("ny.it215.claim_credit")
                    || c.get_bool("ny.it215.claimed_federal_eic")
                    || c.get_money("ny.it215.l10") > Money::ZERO
                    || c.get_money("us.f1040.l27a") > Money::ZERO,
            )
        },
    )?;

    node(
        g,
        "ny.it215.l2",
        "Line 2: Investment income check",
        "Yes if investment income > $12,200",
        IT215,
        &[
            "ny.it215.l2",
            "ny.it215.investment_income_exceeded",
            "ny.it215.investment_income",
            "us.eic.investment_income",
            "us.f1040.l2a",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l7a",
        ],
        |c| {
            let params = CreditsParams::load();
            if c.get_bool("ny.it215.l2") || c.get_bool("ny.it215.investment_income_exceeded") {
                return Value::Bool(true);
            }
            let ny_inv = c.get_money("ny.it215.investment_income");
            if ny_inv > Money::ZERO {
                return Value::Bool(ny_inv > params.earned_income_credit.max_investment_income);
            }
            let direct = c.get_money("us.eic.investment_income");
            if direct > Money::ZERO {
                return Value::Bool(direct > params.earned_income_credit.max_investment_income);
            }
            let net_inv = c.get_money("us.f1040.l2a")
                + c.get_money("us.f1040.l2b")
                + c.get_money("us.f1040.l3b")
                + c.get_money("us.f1040.l7a").max(Money::ZERO);
            Value::Bool(net_inv > params.earned_income_credit.max_investment_income)
        },
    )?;

    money(
        g,
        "ny.it215.wsa.l1",
        "Worksheet A Line 1",
        "Federal Form 1040 Line 1z",
        IT215,
        &["us.f1040.l1z"],
        |c| c.get_money("us.f1040.l1z"),
    )?;

    money(
        g,
        "ny.it215.wsa.l2",
        "Worksheet A Line 2",
        "Federal Form 1040 Line 1i (combat pay)",
        IT215,
        &["us.f1040.l1i"],
        |c| c.get_money("us.f1040.l1i"),
    )?;

    money(
        g,
        "ny.it215.wsa.l3",
        "Worksheet A Line 3",
        "Worksheet A Line 1 + Line 2",
        IT215,
        &["ny.it215.wsa.l1", "ny.it215.wsa.l2"],
        |c| c.get_money("ny.it215.wsa.l1") + c.get_money("ny.it215.wsa.l2"),
    )?;

    money(
        g,
        "ny.it215.l6",
        "Line 6: Wages, salaries, tips",
        "From Worksheet A Line 3",
        IT215,
        &["ny.it215.l6", "ny.it215.wsa.l3"],
        |c| {
            let direct = c.get_money("ny.it215.l6");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it215.wsa.l3")
            }
        },
    )?;

    money(
        g,
        "ny.it215.l7",
        "Line 7: Earned income adjustments",
        "Medicaid waiver payments excluded",
        IT215,
        &["ny.it215.l7", "ny.it215.medicaid_waiver_payments_excluded"],
        |c| {
            let direct = c.get_money("ny.it215.l7");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it215.medicaid_waiver_payments_excluded")
            }
        },
    )?;

    money(
        g,
        "ny.it215.l8",
        "Line 8: Business income or loss",
        "Net business earnings from federal EIC Worksheet B",
        IT215,
        &["ny.it215.l8", "ny.it215.business_income_loss"],
        |c| {
            let direct = c.get_money("ny.it215.l8");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it215.business_income_loss")
            }
        },
    )?;

    money(
        g,
        "ny.it215.l9",
        "Line 9: Federal AGI",
        "Form IT-201 Line 19",
        IT215,
        &["ny.it201.l19", "us.f1040.l11b"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it215.l10",
        "Line 10: Federal EIC claimed",
        "Federal Form 1040 Line 27a",
        IT215,
        &["ny.it215.l10", "us.f1040.l27a"],
        |c| {
            let direct = c.get_money("ny.it215.l10");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("us.f1040.l27a")
            }
        },
    )?;

    node(
        g,
        "ny.it215.l11",
        "Line 11: NYS EIC rate",
        "Preprinted 30% (.30)",
        IT215,
        &[],
        |_| Value::Rate(CreditsParams::load().earned_income_credit.nys_eic_rate),
    )?;

    money(
        g,
        "ny.it215.l12",
        "Line 12: Tentative NYS EIC",
        "round_dollars(ny.it215.l10 * 30%)",
        IT215,
        &["ny.it215.l10", "ny.it215.l11"],
        |c| {
            let params = CreditsParams::load();
            c.get_money("ny.it215.l10")
                .mul_rate_dollars(params.earned_income_credit.nys_eic_rate)
        },
    )?;

    // Worksheet B: NYS tax before household credit
    money(
        g,
        "ny.it215.wsb.l1",
        "Worksheet B Line 1",
        "Form IT-201 Line 39",
        IT215,
        &["ny.it201.l39"],
        |c| c.get_money("ny.it201.l39"),
    )?;

    money(
        g,
        "ny.it215.wsb.l2",
        "Worksheet B Line 2: Resident credit",
        "Form IT-112-R Line 30 or IT-112-C Line 46",
        IT215,
        &["ny.it215.wsb.resident_credit"],
        |c| c.get_money("ny.it215.wsb.resident_credit"),
    )?;

    money(
        g,
        "ny.it215.wsb.l3",
        "Worksheet B Line 3: Accumulation distribution credit",
        "Accumulation distribution credit",
        IT215,
        &["ny.it215.wsb.accumulation_distribution_credit"],
        |c| c.get_money("ny.it215.wsb.accumulation_distribution_credit"),
    )?;

    money(
        g,
        "ny.it215.wsb.l4",
        "Worksheet B Line 4",
        "Worksheet B Line 2 + Line 3",
        IT215,
        &["ny.it215.wsb.l2", "ny.it215.wsb.l3"],
        |c| c.get_money("ny.it215.wsb.l2") + c.get_money("ny.it215.wsb.l3"),
    )?;

    money(
        g,
        "ny.it215.wsb.l5",
        "Worksheet B Line 5",
        "max(0, Worksheet B Line 1 - Line 4)",
        IT215,
        &["ny.it215.wsb.l1", "ny.it215.wsb.l4"],
        |c| (c.get_money("ny.it215.wsb.l1") - c.get_money("ny.it215.wsb.l4")).non_negative(),
    )?;

    money(
        g,
        "ny.it215.l13",
        "Line 13: Worksheet B Line 5 amount",
        "Amount from Worksheet B Line 5",
        IT215,
        &["ny.it215.wsb.l5"],
        |c| c.get_money("ny.it215.wsb.l5"),
    )?;

    money(
        g,
        "ny.it215.l14",
        "Line 14: NYS household credit",
        "Form IT-201 Line 40",
        IT215,
        &["ny.it201.l40"],
        |c| c.get_money("ny.it201.l40"),
    )?;

    money(
        g,
        "ny.it215.l15",
        "Line 15: Household credit reduction",
        "min(Line 13, Line 14)",
        IT215,
        &["ny.it215.l13", "ny.it215.l14"],
        |c| c.get_money("ny.it215.l13").min(c.get_money("ny.it215.l14")),
    )?;

    money(
        g,
        "ny.it215.l16",
        "Line 16: Allowable NYS earned income credit",
        "max(0, Line 12 - Line 15)",
        IT215,
        &["ny.it215.l1", "ny.it215.l2", "ny.it215.l12", "ny.it215.l15"],
        |c| {
            if !c.get_bool("ny.it215.l1") || c.get_bool("ny.it215.l2") {
                return Money::ZERO;
            }
            (c.get_money("ny.it215.l12") - c.get_money("ny.it215.l15")).non_negative()
        },
    )?;

    // NYC EIC Rate Worksheet & Worksheet C
    money(
        g,
        "ny.it215.nyc_rate_ws.l1",
        "NYC Rate Worksheet Line 1",
        "Form IT-201 Line 33 NYAGI",
        IT215,
        &["ny.it201.l33"],
        |c| c.get_money("ny.it201.l33"),
    )?;

    money(
        g,
        "ny.it215.nyc_rate_ws.l2",
        "NYC Rate Worksheet Line 2: Subtrahend",
        "Subtrahend from NYC EIC Rate Table",
        IT215,
        &["ny.it215.nyc_rate_ws.l1"],
        |c| {
            let params = CreditsParams::load();
            let nyagi = c.get_money("ny.it215.nyc_rate_ws.l1");
            for tier in &params.earned_income_credit.nyc_rate_table {
                let matches = match tier.under {
                    Some(under) => nyagi >= tier.over && nyagi < under,
                    None => nyagi >= tier.over,
                };
                if matches {
                    return tier.subtrahend;
                }
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ny.it215.nyc_rate_ws.l3",
        "NYC Rate Worksheet Line 3",
        "Line 1 - Line 2",
        IT215,
        &["ny.it215.nyc_rate_ws.l1", "ny.it215.nyc_rate_ws.l2"],
        |c| {
            (c.get_money("ny.it215.nyc_rate_ws.l1") - c.get_money("ny.it215.nyc_rate_ws.l2"))
                .non_negative()
        },
    )?;

    node(
        g,
        "ny.it215.nyc_rate_ws.l4",
        "NYC Rate Worksheet Line 4",
        "round_4dp(Line 3 * 0.00002)",
        IT215,
        &["ny.it215.nyc_rate_ws.l3"],
        |c| {
            let l3_dollars = c.get_money("ny.it215.nyc_rate_ws.l3").cents() / 100;
            let slope = CreditsParams::load().earned_income_credit.nyc_eic_slope;
            let rate = Rate::new(l3_dollars as i128 * slope.numerator(), slope.denominator())
                .round_places(4);
            Value::Rate(rate)
        },
    )?;

    node(
        g,
        "ny.it215.nyc_rate_ws.l5",
        "NYC Rate Worksheet Line 5",
        "Base decimal from NYC EIC Rate Table",
        IT215,
        &["ny.it215.nyc_rate_ws.l1"],
        |c| {
            let params = CreditsParams::load();
            let nyagi = c.get_money("ny.it215.nyc_rate_ws.l1");
            for tier in &params.earned_income_credit.nyc_rate_table {
                let matches = match tier.under {
                    Some(under) => nyagi >= tier.over && nyagi < under,
                    None => nyagi >= tier.over,
                };
                if matches {
                    return Value::Rate(tier.base_rate);
                }
            }
            Value::Rate(Rate::decimal("0.10").unwrap())
        },
    )?;

    node(
        g,
        "ny.it215.nyc_rate_ws.l6",
        "NYC Rate Worksheet Line 6: NYC EIC rate",
        "NYC EIC rate from Rate Table or Line 5 - Line 4",
        IT215,
        &[
            "ny.it215.nyc_rate_ws.l1",
            "ny.it215.nyc_rate_ws.l4",
            "ny.it215.nyc_rate_ws.l5",
        ],
        |c| {
            let params = CreditsParams::load();
            let nyagi = c.get_money("ny.it215.nyc_rate_ws.l1");
            for tier in &params.earned_income_credit.nyc_rate_table {
                let matches = match tier.under {
                    Some(under) => nyagi >= tier.over && nyagi < under,
                    None => nyagi >= tier.over,
                };
                if matches {
                    if tier.is_transition {
                        let l4 = c.get_rate("ny.it215.nyc_rate_ws.l4").unwrap_or(Rate::ZERO);
                        let l5 = c
                            .get_rate("ny.it215.nyc_rate_ws.l5")
                            .unwrap_or(tier.base_rate);
                        let diff_num =
                            l5.numerator() * l4.denominator() - l4.numerator() * l5.denominator();
                        let diff_den = l5.denominator() * l4.denominator();
                        let r = Rate::new(diff_num, diff_den).round_places(4);
                        return Value::Rate(r);
                    }
                    return Value::Rate(tier.rate);
                }
            }
            Value::Rate(Rate::decimal("0.10").unwrap())
        },
    )?;

    money(
        g,
        "ny.it215.wsc.l1",
        "Worksheet C Line 1",
        "Form IT-215 Line 10 (federal EIC)",
        IT215,
        &["ny.it215.l10"],
        |c| c.get_money("ny.it215.l10"),
    )?;

    node(
        g,
        "ny.it215.wsc.l2",
        "Worksheet C Line 2",
        "NYC Rate Worksheet Line 6 rate",
        IT215,
        &["ny.it215.nyc_rate_ws.l6"],
        |c| Value::Rate(c.get_rate("ny.it215.nyc_rate_ws.l6").unwrap_or(Rate::ZERO)),
    )?;

    money(
        g,
        "ny.it215.wsc.l3",
        "Worksheet C Line 3: Allowable NYC EIC",
        "round_dollars(Worksheet C Line 1 * Line 2)",
        IT215,
        &["ny.it215.wsc.l1", "ny.it215.wsc.l2"],
        |c| {
            let l1 = c.get_money("ny.it215.wsc.l1");
            let l2 = c.get_rate("ny.it215.wsc.l2").unwrap_or(Rate::ZERO);
            l1.mul_rate_dollars(l2)
        },
    )?;

    money(
        g,
        "ny.it215.l27",
        "Line 27: NYC earned income credit",
        "Worksheet C Line 3 for full-year NYC residents",
        IT215,
        &[
            "ny.it215.wsc.l3",
            "ny.nyc.full_year_resident",
            "ny.it215.l1",
            "ny.it215.l2",
        ],
        |c| {
            if c.get_bool("ny.nyc.full_year_resident")
                && c.get_bool("ny.it215.l1")
                && !c.get_bool("ny.it215.l2")
            {
                c.get_money("ny.it215.wsc.l3")
            } else {
                Money::ZERO
            }
        },
    )?;

    // =========================================================================================
    // Form IT-201 Step 8 lines wired in Phase 2 (Lines 63, 65, 70)
    // =========================================================================================
    money(
        g,
        "ny.it201.l63",
        "Empire State child credit (Form IT-213)",
        "Form IT-213 Line 9 or direct input",
        IT201_PMT,
        &[
            "ny.it213.l9",
            "ny.empire_state_child_credit_it213",
            "ny.it213.claim_credit",
            "ny.it213.l1",
            "ny.it213.l3",
            "ny.it213.child.**",
            "ny.it213.child.*.age_dec31",
            "ny.it213.part2.child.**",
            "ny.it213.part2.child.*.age_dec31",
        ],
        |c| {
            let schedule = c.get_money("ny.it213.l9");
            let direct = c.get_money("ny.empire_state_child_credit_it213");
            if schedule > Money::ZERO || has_it213_inputs(c) {
                schedule
            } else {
                direct
            }
        },
    )?;

    money(
        g,
        "ny.it201.l65",
        "NYS earned income credit (Form IT-215 or Form IT-209 Line 42)",
        "Form IT-215 Line 16 or direct input",
        IT201_PMT,
        &[
            "ny.it209.active",
            "ny.it209.selected_credit",
            "ny.it209.l42",
            "ny.it215.l16",
            "ny.eic_it215",
            "ny.it215.claim_credit",
            "ny.it215.claimed_federal_eic",
            "ny.it215.l1",
            "ny.it215.l2",
            "ny.it215.investment_income_exceeded",
            "ny.it215.l10",
            "us.f1040.l27a",
        ],
        |c| {
            if c.get_bool("ny.it209.active") {
                if c.get_str("ny.it209.selected_credit") == Some("nys_eic") {
                    c.get_money("ny.it209.l42")
                } else {
                    Money::ZERO
                }
            } else {
                let schedule = c.get_money("ny.it215.l16");
                let direct = c.get_money("ny.eic_it215");
                if schedule > Money::ZERO || has_it215_inputs(c) {
                    schedule
                } else {
                    direct
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l70",
        "NYC earned income credit",
        "Form IT-215 Line 27 or Form IT-209 Line 45",
        IT201_PMT,
        &["ny.it209.active", "ny.it209.l45", "ny.it215.l27"],
        |c| {
            if c.get_bool("ny.it209.active") {
                c.get_money("ny.it209.l45")
            } else {
                c.get_money("ny.it215.l27")
            }
        },
    )?;

    // =========================================================================================
    // Scope and validation diagnostics
    // =========================================================================================
    node(
        g,
        "ny.credits.scope",
        "New York Phase-2 refundable credits validation",
        "Validates Form IT-213 and Form IT-215 Phase-2 rules and boundaries",
        IT201_CREDITS,
        &[
            "ny.it209.active",
            "ny.it215.noncustodial_eic",
            "ny.noncustodial_parent_eic_it209",
            "ny.it215.claim_credit",
            "ny.it215.claimed_federal_eic",
            "ny.it215.l1",
            "ny.it215.l2",
            "ny.it215.investment_income_exceeded",
            "ny.it215.l10",
            "ny.it215.l16",
            "ny.it215.l27",
            "us.f1040.l27a",
            "ny.it213.claim_credit",
            "ny.it213.l1",
            "ny.it213.l3",
            "ny.it213.l9",
            "ny.it213.child.**",
            "ny.it213.child.*.age_dec31",
            "ny.it213.part2.child.**",
            "ny.it213.part2.child.*.age_dec31",
            "ny.it201.l63",
            "ny.it201.l65",
            "ny.it201.l70",
        ],
        |c| {
            if !c.get_bool("ny.it209.active")
                && (c.get_bool("ny.it215.noncustodial_eic")
                    || c.get_bool("ny.noncustodial_parent_eic_it209"))
            {
                c.emit_unsupported(
                    "Noncustodial parent NYS EIC (Form IT-209) is not supported",
                    vec!["ny.it201.l66".into()],
                    Some(IT201_CREDITS.into()),
                );
            }

            if c.get_bool("ny.it215.l2") && has_it215_inputs(c) {
                c.emit_info(
                    "Investment income exceeds the TY2026 $12,200 limit for EIC; NYS and NYC EIC on Form IT-215 are $0.",
                    vec!["ny.it215.l2".into(), "ny.it215.l16".into()],
                    Some(IT215.into()),
                );
            }

            if has_it213_inputs(c)
                || c.get_money("ny.it201.l63") > Money::ZERO
                || has_it215_inputs(c)
                || c.get_money("ny.it201.l65") > Money::ZERO
                || c.get_money("ny.it201.l70") > Money::ZERO
            {
                c.emit_info(
                    "Form IT-213 ($1,000 under age 4 / $500 ages 4-16) and Form IT-215 (30% NYS EIC / $12,200 investment income cap) use TY2026 enacted parameters mapped onto 2025 form layouts pending final 2026 DTF forms.",
                    vec!["ny.it201.l63".into(), "ny.it201.l65".into()],
                    Some(IT213.into()),
                );
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_params_parse_and_have_2026_values() {
        let p = CreditsParams::load();
        assert_eq!(
            p.empire_state_child_credit.credit_per_child_under_4,
            Money::from_dollars(1000)
        );
        assert_eq!(
            p.empire_state_child_credit.credit_per_child_age_4_to_16,
            Money::from_dollars(500)
        );
        assert_eq!(
            p.earned_income_credit.max_investment_income,
            Money::from_dollars(12200)
        );
        assert!(!p.empire_state_child_credit.source.is_empty());
        assert!(!p.earned_income_credit.source.is_empty());
    }
}
