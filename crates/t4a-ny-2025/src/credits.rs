//! New York State refundable credits rules for tax year 2025 (NY-3 increment).
//!
//! Specification: `research/specs/2025/ny/ny-credits.md`
//! Scenarios: `research/NY3-CREDITS-SCENARIOS-2025.md` (`NC1`–`NC5`)

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::rules::{money, node, status};
use crate::{ByStatus, FilingStatus};

const IT201_CREDITS: &str = "Form IT-201 (2025) Step 8; IT-201-I (2025) pp.19–21";
const IT201_PMT: &str = "Form IT-201 (2025) Step 8; IT-201-I (2025) pp.19–22";
const IT213: &str = "Form IT-213 (2025); IT-213-I (2025) p.1; Tax Law § 606(c-1)";
const IT214: &str = "Form IT-214 (2025); IT-214-I (2025) pp.1–3; Tax Law § 606(e)";
const IT215: &str = "Form IT-215 (2025); IT-215-I (2025) pp.1–3; Tax Law §§ 606(d), 1310(f)";
const IT216: &str = "Form IT-216 (2025); IT-216-I (2025) pp.1–7; Tax Law § 606(c)";
const IT272: &str = "Form IT-272 (2025); IT-272-I (2025) pp.1–2; Tax Law § 606(t)";

/// The New York refundable credits parameters file, verbatim.
pub const CREDITS_PARAMS_TOML: &str = include_str!("../credits_params.toml");

fn decimal_rate<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::decimal(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditsParams {
    pub empire_state_child_credit: EmpireStateChildCreditParams,
    pub child_care_credit: ChildCareCreditParams,
    pub earned_income_credit: EarnedIncomeCreditParams,
    pub real_property_tax_credit: RealPropertyTaxCreditParams,
    pub college_tuition_credit: CollegeTuitionCreditParams,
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
pub struct ChildCareCreditParams {
    pub source: String,
    pub max_expenses_1_person: Money,
    pub max_expenses_2_persons: Money,
    pub max_expenses_3_persons: Money,
    pub max_expenses_4_persons: Money,
    pub max_expenses_5_plus_persons: Money,
    pub deemed_earned_income_1_person_monthly: Money,
    pub deemed_earned_income_2_plus_persons_monthly: Money,
    pub employer_plan_max_exclusion_single_mfj_hoh: Money,
    pub employer_plan_max_exclusion_mfs: Money,
    pub nyc_fagi_eligibility_ceiling: Money,
    pub nyc_qualifying_child_max_age: i64,
    pub line_10_table: Vec<LimitationTier>,
    pub nys_limitation_table: Vec<LimitationTier>,
    pub nyc_limitation_table: Vec<LimitationTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitationTier {
    pub over: Money,
    pub up_to: Option<Money>,
    #[serde(deserialize_with = "decimal_rate")]
    pub decimal: Rate,
}

pub fn lookup_limitation(tiers: &[LimitationTier], amount: Money) -> Rate {
    for tier in tiers {
        let matches = match tier.up_to {
            Some(up_to) => (amount > tier.over || tier.over == Money::ZERO) && amount <= up_to,
            None => amount > tier.over,
        };
        if matches {
            return tier.decimal;
        }
    }
    if let Some(first) = tiers.first() {
        if amount <= first.over {
            return first.decimal;
        }
    }
    Rate::ZERO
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
pub struct RealPropertyTaxCreditParams {
    pub source: String,
    pub max_fagi: Money,
    pub max_market_value: Money,
    pub max_monthly_adjusted_rent: Money,
    pub min_occupancy_months: i64,
    #[serde(deserialize_with = "decimal_rate")]
    pub rent_to_tax_percentage: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub utility_factor_none: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub utility_factor_heat_only: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub utility_factor_heat_gas_electric: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub utility_factor_heat_gas_electric_furnishings: Rate,
    #[serde(deserialize_with = "decimal_rate")]
    pub utility_factor_all_including_board: Rate,
    pub table_1: Vec<RateTier>,
    pub table_a: Vec<CreditTier>,
    pub table_b: Vec<CreditTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateTier {
    pub over: Money,
    pub up_to: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreditTier {
    pub over: Money,
    pub up_to: Money,
    pub credit: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CollegeTuitionCreditParams {
    pub source: String,
    pub max_tuition_per_student: Money,
    pub part2_low_tuition_threshold: Money,
    pub part2_fixed_credit_limit: Money,
    #[serde(deserialize_with = "decimal_rate")]
    pub part3_credit_rate: Rate,
    pub max_credit_per_student: Money,
}

fn has_it213_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it213.claim_credit")
        || c.get_integer("ny.it213.l1") > 0
        || c.get_integer("ny.it213.l3") > 0
        || !c.query("ny.it213.child.*.age_dec31").is_empty()
        || !c.query("ny.it213.part2.child.*.age_dec31").is_empty()
}

fn has_it216_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it216.claim_credit")
        || c.get_integer("ny.it216.l3") > 0
        || c.get_money("ny.it216.l3a") > Money::ZERO
        || c.get_money("us.f2441.expenses_paid") > Money::ZERO
        || c.get_money("us.dcare.expenses_paid_2025") > Money::ZERO
        || !c.query("ny.it216.person.*.expenses_paid").is_empty()
        || !c.query("ny.it216.provider.*.amount_paid").is_empty()
}

fn has_it215_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it215.claim_credit")
        || c.get_bool("ny.it215.claimed_federal_eic")
        || c.get_money("ny.it215.l10") > Money::ZERO
        || c.get_money("us.f1040.l27a") > Money::ZERO
}

fn has_it214_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it214.claim_credit")
        || c.get_money("ny.it214.total_rent_paid") > Money::ZERO
        || c.get_money("ny.it214.l11") > Money::ZERO
        || c.get_money("ny.it214.real_property_taxes_paid") > Money::ZERO
        || c.get_money("ny.it214.l15") > Money::ZERO
}

fn has_it272_inputs(c: &EvalContext) -> bool {
    c.get_bool("ny.it272.claim_credit")
        || c.get_money("ny.it272.l3") > Money::ZERO
        || !c
            .query("ny.it272.student.*.tuition_expenses_paid")
            .is_empty()
        || !c.query("ny.it272.part1.student.*.line_h").is_empty()
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // =========================================================================================
    // Form IT-213: Claim for Empire State Child Credit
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
                if let Some(age) = v.as_integer() {
                    if age < 4 {
                        count += 1;
                    }
                }
            }
            for (_, v) in c.query("ny.it213.part2.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer() {
                    if age < 4 {
                        count += 1;
                    }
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
        "Count of qualifying children with 4 <= age < 17",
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
                if let Some(age) = v.as_integer() {
                    if (4..17).contains(&age) {
                        count += 1;
                    }
                }
            }
            for (_, v) in c.query("ny.it213.part2.child.*.age_dec31") {
                has_children = true;
                if let Some(age) = v.as_integer() {
                    if (4..17).contains(&age) {
                        count += 1;
                    }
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
        "Line 3 multiplied by $330",
        "ny.it213.l3 * $330",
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
            let fagi = c.get_money("ny.it201.l19");
            if fagi <= Money::ZERO {
                Money::ZERO
            } else {
                let dollars = fagi.cents() / 100;
                let rounded = (dollars / 1000) * 1000;
                Money::from_dollars(rounded)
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
            let st = status(c);
            let threshold = params.empire_state_child_credit.thresholds.get(st);
            let l6 = c.get_money("ny.it213.l6");
            if l6 > *threshold {
                l6 - *threshold
            } else {
                Money::ZERO
            }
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
            let l7 = c.get_money("ny.it213.l7");
            l7.mul_rate_dollars(params.empire_state_child_credit.phaseout_rate)
        },
    )?;

    money(
        g,
        "ny.it213.l9",
        "Empire State child credit",
        "max(0, ny.it213.l5 - ny.it213.l8)",
        IT213,
        &["ny.it213.l5", "ny.it213.l8"],
        |c| {
            let l5 = c.get_money("ny.it213.l5");
            let l8 = c.get_money("ny.it213.l8");
            if l5 > l8 { l5 - l8 } else { Money::ZERO }
        },
    )?;

    // =========================================================================================
    // Form IT-216: Claim for Child and Dependent Care Credit
    // =========================================================================================
    node(
        g,
        "ny.it216.l3",
        "Total number of qualifying persons",
        "Count of qualifying persons",
        IT216,
        &[
            "ny.it216.l3",
            "us.f2441.qualifying_persons_count",
            "ny.it216.person.**",
            "ny.it216.person.*.expenses_paid",
        ],
        |c| {
            let mut indices = std::collections::HashSet::new();
            for (k, _) in c.query("ny.it216.person.*.expenses_paid") {
                if let Some(rest) = k.strip_prefix("ny.it216.person.") {
                    if let Some((idx, _)) = rest.split_once('.') {
                        indices.insert(idx.to_string());
                    }
                }
            }
            if !indices.is_empty() {
                return Value::Integer(indices.len() as i64);
            }
            let fed = c.get_integer("us.f2441.qualifying_persons_count");
            if fed > 0 {
                return Value::Integer(fed);
            }
            Value::Integer(c.get_integer("ny.it216.l3"))
        },
    )?;

    money(
        g,
        "ny.it216.l3a",
        "Total qualified child/dependent care expenses paid",
        "Sum of expenses paid for all qualifying persons",
        IT216,
        &[
            "ny.it216.l3a",
            "ny.it216.person.**",
            "ny.it216.person.*.expenses_paid",
            "us.f2441.expenses_paid",
            "us.dcare.expenses_paid_2025",
            "us.f2441.l3",
        ],
        |c| {
            let mut sum = Money::ZERO;
            let mut has_person_expenses = false;
            for (_, v) in c.query("ny.it216.person.*.expenses_paid") {
                has_person_expenses = true;
                if let Some(m) = v.as_money() {
                    sum += m;
                }
            }
            if has_person_expenses {
                return sum;
            }
            let fed_exp = c.get_money("us.f2441.expenses_paid");
            if fed_exp > Money::ZERO {
                return fed_exp;
            }
            let dcare = c.get_money("us.dcare.expenses_paid_2025");
            if dcare > Money::ZERO {
                return dcare;
            }
            let f2441_l3 = c.get_money("us.f2441.l3");
            if f2441_l3 > Money::ZERO {
                return f2441_l3;
            }
            c.get_money("ny.it216.l3a")
        },
    )?;

    money(
        g,
        "ny.it216.l3b",
        "Worksheet 1 Line 16 amount (employer dependent care benefits)",
        "Excluded employer dependent care benefits",
        IT216,
        &["ny.it216.l3b", "ny.it216.ws1.benefits_received"],
        |c| {
            let direct = c.get_money("ny.it216.l3b");
            if direct > Money::ZERO {
                return direct;
            }
            c.get_money("ny.it216.ws1.benefits_received")
        },
    )?;

    money(
        g,
        "ny.it216.l5",
        "Allowable expenses limit",
        "Smallest of Line 3a, Line 3b (if applicable), and statutory expense cap",
        IT216,
        &["ny.it216.l3", "ny.it216.l3a", "ny.it216.l3b"],
        |c| {
            let params = CreditsParams::load();
            let count = c.get_integer("ny.it216.l3");
            let cap = match count {
                0 => Money::ZERO,
                1 => params.child_care_credit.max_expenses_1_person,
                2 => params.child_care_credit.max_expenses_2_persons,
                3 => params.child_care_credit.max_expenses_3_persons,
                4 => params.child_care_credit.max_expenses_4_persons,
                _ => params.child_care_credit.max_expenses_5_plus_persons,
            };
            let l3a = c.get_money("ny.it216.l3a");
            let l3b = c.get_money("ny.it216.l3b");
            let mut limit = l3a.min(cap);
            if l3b > Money::ZERO {
                limit = limit.min(l3b);
            }
            limit
        },
    )?;

    money(
        g,
        "ny.it216.l6",
        "Taxpayer earned income",
        "Wages, salaries, tips, and net self-employment earnings",
        IT216,
        &["us.taxpayer.earned_income", "us.f1040.l1z"],
        |c| {
            let tp = c.get_money("us.taxpayer.earned_income");
            if tp > Money::ZERO {
                return tp;
            }
            c.get_money("us.f1040.l1z")
        },
    )?;

    money(
        g,
        "ny.it216.l7",
        "Spouse earned income (MFJ) or Line 6",
        "Spouse earned income if MFJ, else Line 6",
        IT216,
        &[
            "us.spouse.earned_income",
            "ny.it216.l6",
            "ny.filing_status",
            "us.filing_status",
            "ny.it216.student_or_disabled_spouse_months",
            "ny.it216.l3",
        ],
        |c| {
            let st = status(c);
            if st != FilingStatus::Mfj {
                return c.get_money("ny.it216.l6");
            }
            let sp = c.get_money("us.spouse.earned_income");
            if sp > Money::ZERO {
                return sp;
            }
            let deemed_months = c.get_integer("ny.it216.student_or_disabled_spouse_months");
            if deemed_months > 0 {
                let params = CreditsParams::load();
                let persons_count = c.get_integer("ny.it216.l3");
                let monthly = if persons_count <= 1 {
                    params
                        .child_care_credit
                        .deemed_earned_income_1_person_monthly
                } else {
                    params
                        .child_care_credit
                        .deemed_earned_income_2_plus_persons_monthly
                };
                return Money::from_cents(monthly.cents() * deemed_months);
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "ny.it216.l8",
        "Smallest of Line 5, Line 6, or Line 7",
        "min(Line 5, min(Line 6, Line 7))",
        IT216,
        &["ny.it216.l5", "ny.it216.l6", "ny.it216.l7"],
        |c| {
            let l5 = c.get_money("ny.it216.l5");
            let l6 = c.get_money("ny.it216.l6");
            let l7 = c.get_money("ny.it216.l7");
            l5.min(l6).min(l7)
        },
    )?;

    money(
        g,
        "ny.it216.l9",
        "Federal AGI for Form IT-216",
        "Form IT-201 Line 19",
        IT216,
        &["ny.it201.l19", "us.f1040.l11b"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    node(
        g,
        "ny.it216.l10",
        "Decimal from Table for line 10",
        "Lookup from Table for line 10 by Line 9 FAGI",
        IT216,
        &["ny.it216.l9"],
        |c| {
            let params = CreditsParams::load();
            let fagi = c.get_money("ny.it216.l9");
            let rate = lookup_limitation(&params.child_care_credit.line_10_table, fagi);
            Value::Rate(rate)
        },
    )?;

    money(
        g,
        "ny.it216.l11",
        "Line 8 multiplied by Line 10 decimal plus PYE",
        "round_dollars(ny.it216.l8 * ny.it216.l10) + PYE",
        IT216,
        &[
            "ny.it216.l8",
            "ny.it216.l10",
            "ny.it216.prior_year_expenses_paid_in_2025",
        ],
        |c| {
            let l8 = c.get_money("ny.it216.l8");
            let l10 = c.get_rate("ny.it216.l10").unwrap_or(Rate::ZERO);
            let pye = c.get_money("ny.it216.prior_year_expenses_paid_in_2025");
            l8.mul_rate_dollars(l10) + pye
        },
    )?;

    money(
        g,
        "ny.it216.l12",
        "Line 11 amount",
        "Amount from Line 11",
        IT216,
        &["ny.it216.l11"],
        |c| c.get_money("ny.it216.l11"),
    )?;

    node(
        g,
        "ny.it216.l13",
        "NYS limitation decimal",
        "Lookup from NYS Limitation Table by Line 33 NYAGI",
        IT216,
        &["ny.it201.l33"],
        |c| {
            let params = CreditsParams::load();
            let nyagi = c.get_money("ny.it201.l33");
            let rate = lookup_limitation(&params.child_care_credit.nys_limitation_table, nyagi);
            Value::Rate(rate)
        },
    )?;

    money(
        g,
        "ny.it216.l14",
        "New York State child care credit",
        "round_dollars(Line 12 * Line 13)",
        IT216,
        &["ny.it216.l12", "ny.it216.l13"],
        |c| {
            let l12 = c.get_money("ny.it216.l12");
            let l13 = c.get_rate("ny.it216.l13").unwrap_or(Rate::ZERO);
            l12.mul_rate_dollars(l13)
        },
    )?;

    money(
        g,
        "ny.it216.l23",
        "Expenses paid for qualifying children under age 4",
        "Qualified expenses paid for children with age < 4",
        IT216,
        &[
            "ny.it216.l23",
            "ny.it216.person.*.expenses_paid",
            "ny.it216.person.*.under_4_dec31",
            "ny.it216.person.*.dob",
        ],
        |c| {
            let direct = c.get_money("ny.it216.l23");
            if direct > Money::ZERO {
                return direct;
            }
            let mut sum = Money::ZERO;
            for (k, v) in c.query("ny.it216.person.*.expenses_paid") {
                if let Some(exp) = v.as_money() {
                    let under4_id = k.replace(".expenses_paid", ".under_4_dec31");
                    if c.get_bool(&under4_id) {
                        sum += exp;
                    }
                }
            }
            sum
        },
    )?;

    // Worksheet 2: NYC child care credit
    money(
        g,
        "ny.it216.ws2.l1",
        "Worksheet 2 Line 1",
        "Form IT-216 Line 14",
        IT216,
        &["ny.it216.l14"],
        |c| c.get_money("ny.it216.l14"),
    )?;

    money(
        g,
        "ny.it216.ws2.l2",
        "Worksheet 2 Line 2",
        "Form IT-216 Line 23",
        IT216,
        &["ny.it216.l23"],
        |c| c.get_money("ny.it216.l23"),
    )?;

    money(
        g,
        "ny.it216.ws2.l3",
        "Worksheet 2 Line 3",
        "Form IT-216 Line 3a",
        IT216,
        &["ny.it216.l3a"],
        |c| c.get_money("ny.it216.l3a"),
    )?;

    node(
        g,
        "ny.it216.ws2.l4",
        "Worksheet 2 Line 4: Under-4 expense ratio",
        "min(1.0000, round_4dp(Line 2 / Line 3))",
        IT216,
        &["ny.it216.ws2.l2", "ny.it216.ws2.l3"],
        |c| {
            let l2 = c.get_money("ny.it216.ws2.l2");
            let l3 = c.get_money("ny.it216.ws2.l3");
            let ratio = l2
                .ratio(l3)
                .map(|r| r.clamp_unit().round_places(4))
                .unwrap_or(Rate::ZERO);
            Value::Rate(ratio)
        },
    )?;

    money(
        g,
        "ny.it216.ws2.l5",
        "Worksheet 2 Line 5",
        "round_dollars(Line 1 * Line 4)",
        IT216,
        &["ny.it216.ws2.l1", "ny.it216.ws2.l4"],
        |c| {
            let l1 = c.get_money("ny.it216.ws2.l1");
            let l4 = c.get_rate("ny.it216.ws2.l4").unwrap_or(Rate::ZERO);
            l1.mul_rate_dollars(l4)
        },
    )?;

    node(
        g,
        "ny.it216.ws2.l6",
        "Worksheet 2 Line 6: NYC limitation decimal",
        "Lookup from NYC Limitation Table by Line 9 FAGI",
        IT216,
        &["ny.it216.l9"],
        |c| {
            let params = CreditsParams::load();
            let fagi = c.get_money("ny.it216.l9");
            let rate = lookup_limitation(&params.child_care_credit.nyc_limitation_table, fagi);
            Value::Rate(rate)
        },
    )?;

    money(
        g,
        "ny.it216.ws2.l7",
        "Worksheet 2 Line 7: NYC child care credit",
        "round_dollars(Line 5 * Line 6)",
        IT216,
        &["ny.it216.ws2.l5", "ny.it216.ws2.l6"],
        |c| {
            let l5 = c.get_money("ny.it216.ws2.l5");
            let l6 = c.get_rate("ny.it216.ws2.l6").unwrap_or(Rate::ZERO);
            l5.mul_rate_dollars(l6)
        },
    )?;

    money(
        g,
        "ny.it216.l24",
        "NYC refundable child care credit",
        "Worksheet 2 Line 7 for full-year NYC residents",
        IT216,
        &[
            "ny.it216.ws2.l7",
            "ny.nyc.full_year_resident",
            "ny.it216.l9",
            "ny.it216.l23",
        ],
        |c| {
            let params = CreditsParams::load();
            let full_year_nyc = c.get_bool("ny.nyc.full_year_resident");
            let fagi = c.get_money("ny.it216.l9");
            let under4_exp = c.get_money("ny.it216.l23");
            if full_year_nyc
                && under4_exp > Money::ZERO
                && fagi <= params.child_care_credit.nyc_fagi_eligibility_ceiling
            {
                c.get_money("ny.it216.ws2.l7")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it216.l25",
        "Total NYS and NYC child care credit",
        "ny.it216.l14 + ny.it216.l24",
        IT216,
        &["ny.it216.l14", "ny.it216.l24"],
        |c| c.get_money("ny.it216.l14") + c.get_money("ny.it216.l24"),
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
            "us.f1040.l27a",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ny.it215.l1")
                    || c.get_bool("ny.it215.claim_credit")
                    || c.get_bool("ny.it215.claimed_federal_eic")
                    || c.get_money("us.f1040.l27a") > Money::ZERO,
            )
        },
    )?;

    node(
        g,
        "ny.it215.l2",
        "Line 2: Investment income check",
        "Yes if investment income > $11,950",
        IT215,
        &[
            "ny.it215.l2",
            "us.eic.investment_income",
            "us.f1040.l2a",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l7a",
        ],
        |c| {
            let params = CreditsParams::load();
            if c.get_bool("ny.it215.l2") {
                return Value::Bool(true);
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
                return direct;
            }
            c.get_money("ny.it215.wsa.l3")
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
                return direct;
            }
            c.get_money("ny.it215.medicaid_waiver_payments_excluded")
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
                return direct;
            }
            c.get_money("ny.it215.business_income_loss")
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
                return direct;
            }
            c.get_money("us.f1040.l27a")
        },
    )?;

    node(
        g,
        "ny.it215.l11",
        "Line 11: NYS EIC rate",
        "Preprinted 30% (.30)",
        IT215,
        &[],
        |_| {
            let params = CreditsParams::load();
            Value::Rate(params.earned_income_credit.nys_eic_rate)
        },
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
            let l10 = c.get_money("ny.it215.l10");
            l10.mul_rate(params.earned_income_credit.nys_eic_rate)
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
        |c| {
            let l1 = c.get_money("ny.it215.wsb.l1");
            let l4 = c.get_money("ny.it215.wsb.l4");
            if l1 > l4 { l1 - l4 } else { Money::ZERO }
        },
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
            let l12 = c.get_money("ny.it215.l12");
            let l15 = c.get_money("ny.it215.l15");
            if l12 > l15 { l12 - l15 } else { Money::ZERO }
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
            let l1 = c.get_money("ny.it215.nyc_rate_ws.l1");
            let l2 = c.get_money("ny.it215.nyc_rate_ws.l2");
            if l1 > l2 { l1 - l2 } else { Money::ZERO }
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
            // 0.00002 = 2 / 100,000
            let rate = Rate::new(l3_dollars as i128 * 2, 100_000).round_places(4);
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
                    } else {
                        return Value::Rate(tier.rate);
                    }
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
        |c| {
            let r = c.get_rate("ny.it215.nyc_rate_ws.l6").unwrap_or(Rate::ZERO);
            Value::Rate(r)
        },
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
            let is_nyc = c.get_bool("ny.nyc.full_year_resident");
            let claimed_fed = c.get_bool("ny.it215.l1");
            let inv_exceeded = c.get_bool("ny.it215.l2");
            if is_nyc && claimed_fed && !inv_exceeded {
                c.get_money("ny.it215.wsc.l3")
            } else {
                Money::ZERO
            }
        },
    )?;

    // =========================================================================================
    // Form IT-214: Claim for Real Property Tax Credit
    // =========================================================================================
    money(
        g,
        "ny.it214.l8",
        "Form IT-214 Line 8: Federal AGI",
        "Amount from Form IT-201 Line 19",
        IT214,
        &["ny.it201.l19", "us.f1040.l11b"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    node(
        g,
        "ny.it214.l9",
        "Form IT-214 Line 9: Rate from Table 1",
        "Table 1 rate based on Line 8 FAGI",
        IT214,
        &["ny.it214.l8"],
        |c| {
            let params = CreditsParams::load();
            let fagi = c.get_money("ny.it214.l8");
            for tier in &params.real_property_tax_credit.table_1 {
                if (fagi > tier.over || tier.over == Money::ZERO) && fagi <= tier.up_to {
                    return Value::Rate(tier.rate);
                }
            }
            Value::Rate(Rate::ZERO)
        },
    )?;

    money(
        g,
        "ny.it214.l10",
        "Form IT-214 Line 10",
        "round_dollars(ny.it214.l8 * ny.it214.l9)",
        IT214,
        &["ny.it214.l8", "ny.it214.l9"],
        |c| {
            let l8 = c.get_money("ny.it214.l8");
            let l9 = c.get_rate("ny.it214.l9").unwrap_or(Rate::ZERO);
            l8.mul_rate_dollars(l9)
        },
    )?;

    money(
        g,
        "ny.it214.l11",
        "Form IT-214 Line 11: Total rent paid",
        "Total rent paid during 2025",
        IT214,
        &["ny.it214.l11", "ny.it214.total_rent_paid"],
        |c| {
            let rent = c.get_money("ny.it214.total_rent_paid");
            if rent > Money::ZERO {
                return rent;
            }
            c.get_money("ny.it214.l11")
        },
    )?;

    money(
        g,
        "ny.it214.l12",
        "Form IT-214 Line 12: Adjusted rent",
        "Line 11 adjusted by utility factor",
        IT214,
        &["ny.it214.l11", "ny.it214.rent_includes_utilities"],
        |c| {
            let params = CreditsParams::load();
            let rent = c.get_money("ny.it214.l11");
            let factor = match c.get_str("ny.it214.rent_includes_utilities") {
                Some("heat_only") => params.real_property_tax_credit.utility_factor_heat_only,
                Some("heat_gas_electric") => {
                    params
                        .real_property_tax_credit
                        .utility_factor_heat_gas_electric
                }
                Some("heat_gas_electric_furnishings") => {
                    params
                        .real_property_tax_credit
                        .utility_factor_heat_gas_electric_furnishings
                }
                Some("all_including_board") => {
                    params
                        .real_property_tax_credit
                        .utility_factor_all_including_board
                }
                _ => params.real_property_tax_credit.utility_factor_none,
            };
            rent.mul_rate_dollars(factor)
        },
    )?;

    money(
        g,
        "ny.it214.l13",
        "Form IT-214 Line 13: Average monthly adjusted rent",
        "Line 12 / months rent paid",
        IT214,
        &["ny.it214.l12", "ny.it214.months_rent_paid"],
        |c| {
            let l12 = c.get_money("ny.it214.l12");
            let months = c.get_integer("ny.it214.months_rent_paid");
            let m = if months > 0 { months } else { 12 };
            Money::from_cents(l12.cents() / m).round_dollars()
        },
    )?;

    money(
        g,
        "ny.it214.l14",
        "Form IT-214 Line 14: 25% of adjusted rent",
        "round_dollars(Line 12 * 25%)",
        IT214,
        &["ny.it214.l12"],
        |c| {
            let params = CreditsParams::load();
            let l12 = c.get_money("ny.it214.l12");
            l12.mul_rate_dollars(params.real_property_tax_credit.rent_to_tax_percentage)
        },
    )?;

    money(
        g,
        "ny.it214.l15",
        "Form IT-214 Line 15: Real property taxes paid",
        "Real property taxes paid less STAR credit",
        IT214,
        &["ny.it214.l15", "ny.it214.real_property_taxes_paid"],
        |c| {
            let taxes = c.get_money("ny.it214.real_property_taxes_paid");
            if taxes > Money::ZERO {
                return taxes;
            }
            c.get_money("ny.it214.l15")
        },
    )?;

    money(
        g,
        "ny.it214.l16",
        "Form IT-214 Line 16: Special assessments",
        "Special assessments paid during 2025",
        IT214,
        &["ny.it214.l16", "ny.it214.special_assessments"],
        |c| {
            let direct = c.get_money("ny.it214.special_assessments");
            if direct > Money::ZERO {
                return direct;
            }
            c.get_money("ny.it214.l16")
        },
    )?;

    money(
        g,
        "ny.it214.l17",
        "Form IT-214 Line 17: Total homeowner taxes",
        "Line 15 + Line 16",
        IT214,
        &["ny.it214.l15", "ny.it214.l16"],
        |c| c.get_money("ny.it214.l15") + c.get_money("ny.it214.l16"),
    )?;

    money(
        g,
        "ny.it214.l18",
        "Form IT-214 Line 18: Real property tax equivalent",
        "Renters: Line 14; Homeowners: Line 17; Both: Line 14 + Line 17",
        IT214,
        &["ny.it214.l14", "ny.it214.l17", "ny.it214.occupancy_type"],
        |c| {
            let occ = c.get_str("ny.it214.occupancy_type");
            match occ {
                Some("homeowner") => c.get_money("ny.it214.l17"),
                Some("both") => c.get_money("ny.it214.l14") + c.get_money("ny.it214.l17"),
                _ => {
                    let r = c.get_money("ny.it214.l14");
                    let h = c.get_money("ny.it214.l17");
                    if r > Money::ZERO && h > Money::ZERO {
                        r + h
                    } else if h > Money::ZERO {
                        h
                    } else {
                        r
                    }
                }
            }
        },
    )?;

    money(
        g,
        "ny.it214.l19",
        "Form IT-214 Line 19",
        "Line 10 amount",
        IT214,
        &["ny.it214.l10"],
        |c| c.get_money("ny.it214.l10"),
    )?;

    money(
        g,
        "ny.it214.l20",
        "Form IT-214 Line 20: Real property tax credit",
        "Credit from Table A (senior) or Table B (under 65) if Line 18 > Line 19",
        IT214,
        &[
            "ny.it214.l8",
            "ny.it214.l11",
            "ny.it214.l18",
            "ny.it214.l19",
            "ny.it214.senior_65_or_older",
            "ny.it214.l7",
            "ny.it214.property_value_over_85k",
            "ny.it214.l13",
            "ny.it214.claimed_as_dependent",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |c| {
            let params = CreditsParams::load();
            let fagi = c.get_money("ny.it214.l8");
            let l18 = c.get_money("ny.it214.l18");
            let l19 = c.get_money("ny.it214.l19");
            let l13 = c.get_money("ny.it214.l13");

            // Eligibility gates
            if fagi > params.real_property_tax_credit.max_fagi
                || l18 <= Money::ZERO
                || l19 >= l18
                || c.get_bool("ny.it214.property_value_over_85k")
                || (l13 > params.real_property_tax_credit.max_monthly_adjusted_rent
                    && c.get_money("ny.it214.l11") > Money::ZERO)
                || c.get_bool("ny.it214.claimed_as_dependent")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                return Money::ZERO;
            }

            let is_senior = c.get_bool("ny.it214.senior_65_or_older")
                || c.get_bool("ny.it214.l7")
                || c.get_str("ny.it214.l7").is_some();

            if is_senior {
                for tier in &params.real_property_tax_credit.table_a {
                    if (fagi > tier.over || tier.over == Money::ZERO) && fagi <= tier.up_to {
                        return tier.credit;
                    }
                }
            } else {
                for tier in &params.real_property_tax_credit.table_b {
                    if (fagi > tier.over || tier.over == Money::ZERO) && fagi <= tier.up_to {
                        return tier.credit;
                    }
                }
            }
            Money::ZERO
        },
    )?;

    // =========================================================================================
    // Form IT-272: Claim for College Tuition Credit or Itemized Deduction
    // =========================================================================================
    money(
        g,
        "ny.it272.l3",
        "Form IT-272 Line 3: Total qualified college tuition expenses",
        "Sum of eligible student expenses capped at $10,000 per student",
        IT272,
        &[
            "ny.it272.l3",
            "ny.it272.student.**",
            "ny.it272.student.*.tuition_expenses_paid",
            "ny.it272.student.*.scholarships_grants",
            "ny.it272.part1.student.**",
            "ny.it272.part1.student.*.line_h",
            "ny.it272.part1.student.*.tuition_expenses_paid",
            "ny.it272.part1.student.*.scholarships_grants",
        ],
        |c| {
            let params = CreditsParams::load();
            let mut total = Money::ZERO;
            let mut has_students = false;

            // Check ny.it272.student.N
            let mut student_indices = std::collections::HashSet::new();
            for (k, _) in c.query("ny.it272.student.*.tuition_expenses_paid") {
                if let Some(rest) = k.strip_prefix("ny.it272.student.") {
                    if let Some((idx, _)) = rest.split_once('.') {
                        student_indices.insert(idx.to_string());
                    }
                }
            }
            if !student_indices.is_empty() {
                has_students = true;
            }
            for idx in &student_indices {
                let gross = c.get_money(&format!("ny.it272.student.{idx}.tuition_expenses_paid"));
                let aid = c.get_money(&format!("ny.it272.student.{idx}.scholarships_grants"));
                let net = if gross > aid {
                    gross - aid
                } else {
                    Money::ZERO
                };
                total += net.min(params.college_tuition_credit.max_tuition_per_student);
            }

            // Also check ny.it272.part1.student.N
            let mut part1_indices = std::collections::HashSet::new();
            for (k, _) in c.query("ny.it272.part1.student.*.line_h") {
                if let Some(rest) = k.strip_prefix("ny.it272.part1.student.") {
                    if let Some((idx, _)) = rest.split_once('.') {
                        part1_indices.insert(idx.to_string());
                    }
                }
            }
            for (k, _) in c.query("ny.it272.part1.student.*.tuition_expenses_paid") {
                if let Some(rest) = k.strip_prefix("ny.it272.part1.student.") {
                    if let Some((idx, _)) = rest.split_once('.') {
                        part1_indices.insert(idx.to_string());
                    }
                }
            }
            if !part1_indices.is_empty() {
                has_students = true;
            }
            for idx in &part1_indices {
                let line_h = c.get_money(&format!("ny.it272.part1.student.{idx}.line_h"));
                if line_h > Money::ZERO {
                    total += line_h.min(params.college_tuition_credit.max_tuition_per_student);
                } else {
                    let gross = c.get_money(&format!(
                        "ny.it272.part1.student.{idx}.tuition_expenses_paid"
                    ));
                    let aid =
                        c.get_money(&format!("ny.it272.part1.student.{idx}.scholarships_grants"));
                    let net = if gross > aid {
                        gross - aid
                    } else {
                        Money::ZERO
                    };
                    total += net.min(params.college_tuition_credit.max_tuition_per_student);
                }
            }

            if has_students {
                return total;
            }

            c.get_money("ny.it272.l3")
        },
    )?;

    money(
        g,
        "ny.it272.l4",
        "Form IT-272 Line 4: Credit limitation",
        "Statutory $200 limitation",
        IT272,
        &[],
        |_| {
            let params = CreditsParams::load();
            params.college_tuition_credit.part2_fixed_credit_limit
        },
    )?;

    money(
        g,
        "ny.it272.l5",
        "Form IT-272 Line 5: Part 2 credit",
        "min(ny.it272.l3, $200)",
        IT272,
        &["ny.it272.l3", "ny.it272.l4"],
        |c| {
            let l3 = c.get_money("ny.it272.l3");
            let l4 = c.get_money("ny.it272.l4");
            l3.min(l4)
        },
    )?;

    money(
        g,
        "ny.it272.l6",
        "Form IT-272 Line 6",
        "Amount from Line 3",
        IT272,
        &["ny.it272.l3"],
        |c| c.get_money("ny.it272.l3"),
    )?;

    money(
        g,
        "ny.it272.l7",
        "Form IT-272 Line 7: Part 3 credit",
        "round_dollars(ny.it272.l6 * 4%)",
        IT272,
        &["ny.it272.l6"],
        |c| {
            let params = CreditsParams::load();
            let l6 = c.get_money("ny.it272.l6");
            l6.mul_rate_dollars(params.college_tuition_credit.part3_credit_rate)
        },
    )?;

    // =========================================================================================
    // Overwrite Form IT-201 Step 8 lines (Lines 63, 64, 65, 67, 68, 70)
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
        "ny.it201.l64",
        "NYS/NYC child and dependent care credit (Form IT-216)",
        "Form IT-216 Line 14 / Line 25 or direct input",
        IT201_PMT,
        &[
            "ny.it216.l14",
            "ny.it216.l25",
            "ny.child_care_credit_it216",
            "ny.it216.claim_credit",
            "ny.it216.l3",
            "ny.it216.l3a",
            "us.f2441.expenses_paid",
            "us.dcare.expenses_paid_2025",
            "ny.it216.person.**",
            "ny.it216.person.*.expenses_paid",
            "ny.it216.provider.**",
            "ny.it216.provider.*.amount_paid",
            "ny.nyc.full_year_resident",
        ],
        |c| {
            let l25 = c.get_money("ny.it216.l25");
            let l14 = c.get_money("ny.it216.l14");
            let direct = c.get_money("ny.child_care_credit_it216");
            if l25 > Money::ZERO || l14 > Money::ZERO || has_it216_inputs(c) {
                if c.get_bool("ny.nyc.full_year_resident") {
                    l25
                } else {
                    l14
                }
            } else {
                direct
            }
        },
    )?;

    money(
        g,
        "ny.it201.l65",
        "NYS earned income credit (Form IT-215 or Form IT-209 Line 42)",
        "Form IT-215 Line 16, Form IT-209 Line 42, or direct input",
        IT201_PMT,
        &[
            "ny.it209.active",
            "ny.it209.selected_credit",
            "ny.it209.l42",
            "ny.it215.l16",
            "ny.eic_it215",
            "ny.it215.claim_credit",
            "ny.it215.claimed_federal_eic",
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
        "ny.it201.l66",
        "NYS noncustodial parent EIC (Form IT-209)",
        "Form IT-209 Line 43 or direct input",
        IT201_PMT,
        &[
            "ny.it209.active",
            "ny.it209.selected_credit",
            "ny.it209.l43",
            "ny.it201.l66",
            "ny.noncustodial_parent_eic_it209",
            "ny.it215.noncustodial_eic",
        ],
        |c| {
            if c.get_bool("ny.it209.active") {
                if c.get_str("ny.it209.selected_credit") == Some("noncustodial_eic") {
                    c.get_money("ny.it209.l43")
                } else {
                    Money::ZERO
                }
            } else {
                let direct = c.get_money("ny.it201.l66");
                if direct > Money::ZERO {
                    direct
                } else {
                    c.get_money("ny.noncustodial_parent_eic_it209")
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l67",
        "Real property tax credit (Form IT-214)",
        "Form IT-214 Line 20 or direct input",
        IT201_PMT,
        &[
            "ny.it214.l20",
            "ny.real_property_tax_credit_it214",
            "ny.it214.claim_credit",
            "ny.it214.total_rent_paid",
            "ny.it214.l11",
            "ny.it214.real_property_taxes_paid",
            "ny.it214.l15",
        ],
        |c| {
            let schedule = c.get_money("ny.it214.l20");
            let direct = c.get_money("ny.real_property_tax_credit_it214");
            if schedule > Money::ZERO || has_it214_inputs(c) {
                schedule
            } else {
                direct
            }
        },
    )?;

    money(
        g,
        "ny.it201.l68",
        "College tuition credit (Form IT-272)",
        "Form IT-272 Line 7 (or Line 5) or direct input",
        IT201_PMT,
        &[
            "ny.it272.l5",
            "ny.it272.l7",
            "ny.it272.l3",
            "ny.college_tuition_credit_it272",
            "ny.it272.claim_credit",
            "ny.it272.student.**",
            "ny.it272.student.*.tuition_expenses_paid",
            "ny.it272.part1.student.**",
            "ny.it272.part1.student.*.line_h",
        ],
        |c| {
            let l3 = c.get_money("ny.it272.l3");
            let direct = c.get_money("ny.college_tuition_credit_it272");
            if l3 > Money::ZERO || has_it272_inputs(c) {
                let params = CreditsParams::load();
                if l3 < params.college_tuition_credit.part2_low_tuition_threshold {
                    c.get_money("ny.it272.l5")
                } else {
                    c.get_money("ny.it272.l7")
                }
            } else {
                direct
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
    // Scope and validation diagnostics (research/specs/2025/ny/ny-credits.md §6)
    // =========================================================================================
    node(
        g,
        "ny.credits.scope",
        "New York refundable credits scope and validation check",
        "Validates NY-3 refundable credits (IT-213, IT-214, IT-215, IT-216, IT-272)",
        IT201_CREDITS,
        &[
            "ny.it209.active",
            "ny.it201.l66",
            "ny.noncustodial_parent_eic_it209",
            "ny.it215.noncustodial_eic",
            "ny.it272.elect_itemized_deduction",
            "ny.it272.itemized_deduction",
            "ny.it201.l70a",
            "ny.it201.l71",
            "ny.it201att.l18",
            "ny.it201att.l15",
            "ny.it201att.required",
            "ny.it214.claim_credit",
            "ny.it214.total_rent_paid",
            "ny.it214.l11",
            "ny.it214.real_property_taxes_paid",
            "ny.it214.l15",
            "ny.it214.property_value_over_85k",
            "ny.it214.property_value_exceeded",
            "ny.it214.l13",
            "ny.it214.rent_exceeded",
            "ny.it214.l8",
            "ny.it214.fagi_exceeded",
            "ny.it214.claimed_as_dependent",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.it215.claim_credit",
            "ny.it215.claimed_federal_eic",
            "ny.it215.l10",
            "us.f1040.l27a",
            "ny.it215.l2",
            "ny.it215.investment_income_exceeded",
            "us.eic.investment_income",
            "ny.it216.claim_credit",
            "ny.it216.l3",
            "ny.it216.l3a",
            "us.f2441.expenses_paid",
            "us.dcare.expenses_paid_2025",
            "ny.it216.person.**",
            "ny.it216.person.*.expenses_paid",
            "ny.it216.provider.**",
            "ny.it216.provider.*.amount_paid",
            "ny.it216.nyc_fagi_exceeded",
            "ny.it216.l23",
            "ny.nyc.full_year_resident",
            "ny.it201.l19",
            "ny.it272.claim_credit",
            "ny.it272.l3",
            "ny.it272.student.**",
            "ny.it272.student.*.tuition_expenses_paid",
            "ny.it272.part1.student.**",
            "ny.it272.part1.student.*.line_h",
            "ny.it272.claimed_as_dependent_on_ny",
            "ny.it272.l1",
            "ny.it272.l2",
            "ny.it272.full_year_resident",
            "ny.residency",
        ],
        |c| {
            let params = CreditsParams::load();

            // 1. Noncustodial parent EIC (Form IT-209, Line 66)
            if !c.get_bool("ny.it209.active")
                && (c.get_money("ny.it201.l66") > Money::ZERO
                    || c.get_bool("ny.it215.noncustodial_eic")
                    || c.get_bool("ny.noncustodial_parent_eic_it209"))
            {
                c.emit_unsupported(
                    "Noncustodial parent NYS EIC (Form IT-209) is not supported",
                    vec!["ny.it201.l66".into()],
                    Some("nys.it201i.2025 p. 19".into()),
                );
            }

            // 2. Form IT-272 itemized deduction election on Form IT-196
            if c.get_bool("ny.it272.elect_itemized_deduction")
                || c.get_bool("ny.it272.itemized_deduction")
            {
                c.emit_unsupported(
                    "Form IT-196 itemized deductions are scheduled for the NY-4 increment",
                    vec!["ny.it272.elect_itemized_deduction".into()],
                    Some("nys.it272i.2025 p. 2".into()),
                );
            }

            // Other out-of-scope refundable credits on Form IT-201
            if c.get_money("ny.it201.l70a") > Money::ZERO {
                c.emit_unsupported(
                    "NYC income tax elimination credit (Form IT-270) is outside NY-3 scope",
                    vec!["ny.it201.l70a".into()],
                    Some("nys.it201i.2025 p. 21".into()),
                );
            }
            let has_it201att = c.get_money("ny.it201att.l18") > Money::ZERO
                || c.get_money("ny.it201att.l15") > Money::ZERO
                || c.get_bool("ny.it201att.required");
            if c.get_money("ny.it201.l71") > Money::ZERO && !has_it201att {
                c.emit_unsupported(
                    "Other refundable credits (Form IT-201-ATT) is outside NY-3 scope",
                    vec!["ny.it201.l71".into()],
                    Some("nys.it201i.2025 p. 21".into()),
                );
            }

            // 3-5. Form IT-214 Real Property Tax Credit validations
            if has_it214_inputs(c) {
                if c.get_bool("ny.it214.property_value_over_85k")
                    || c.get_bool("ny.it214.property_value_exceeded")
                {
                    c.emit_error(
                        "Real property market value exceeds $85,000 limit for Form IT-214",
                        vec!["ny.it214.property_value_over_85k".into()],
                        Some("nys.it214i.2025 p. 1".into()),
                    );
                }

                if c.get_bool("ny.it214.rent_exceeded")
                    || (c.get_money("ny.it214.l13")
                        > params.real_property_tax_credit.max_monthly_adjusted_rent
                        && c.get_money("ny.it214.l11") > Money::ZERO)
                {
                    c.emit_error(
                        "Average monthly adjusted rent exceeds $450 limit for Form IT-214",
                        vec!["ny.it214.l13".into()],
                        Some("nys.it214i.2025 p. 1".into()),
                    );
                }

                if c.get_bool("ny.it214.fagi_exceeded")
                    || c.get_money("ny.it214.l8") > params.real_property_tax_credit.max_fagi
                {
                    c.emit_error(
                        "Federal AGI exceeds $18,000 limit for Form IT-214",
                        vec!["ny.it214.l8".into()],
                        Some("nys.it214i.2025 p. 1".into()),
                    );
                }

                if c.get_bool("ny.it214.claimed_as_dependent")
                    || c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
                {
                    c.emit_error(
                        "Taxpayer claimed as dependent cannot claim Form IT-214 real property tax credit",
                        vec!["ny.it214.claimed_as_dependent".into()],
                        Some("nys.it214i.2025 p. 1".into()),
                    );
                }
            }

            // 6. Form IT-215 Investment income validation
            if has_it215_inputs(c)
                && (c.get_bool("ny.it215.investment_income_exceeded")
                    || c.get_bool("ny.it215.l2")
                    || c.get_money("us.eic.investment_income")
                        > params.earned_income_credit.max_investment_income)
            {
                c.emit_error(
                    "Investment income exceeds $11,950 limit for Form IT-215",
                    vec!["ny.it215.l2".into()],
                    Some("nys.it215i.2025 p. 1".into()),
                );
            }

            // 7. Form IT-216 NYC child care credit FAGI ceiling
            if c.get_bool("ny.it216.nyc_fagi_exceeded")
                || (c.get_bool("ny.nyc.full_year_resident")
                    && c.get_money("ny.it216.l23") > Money::ZERO
                    && c.get_money("ny.it201.l19")
                        > params.child_care_credit.nyc_fagi_eligibility_ceiling)
            {
                c.emit_error(
                    "Federal AGI exceeds $30,000 limit for NYC child care credit",
                    vec!["ny.it201.l19".into()],
                    Some("nys.it216i.2025 p. 1".into()),
                );
            }

            // Form IT-272 Dependent / Residency validation
            if has_it272_inputs(c)
                && (c.get_bool("ny.it272.claimed_as_dependent_on_ny") || c.get_bool("ny.it272.l1"))
            {
                c.emit_error(
                    "Taxpayer claimed as dependent cannot claim Form IT-272 college tuition credit",
                    vec!["ny.it272.l1".into()],
                    Some("nys.it272i.2025 p. 1".into()),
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
    fn credits_params_load_and_deny_unknown_fields() {
        let params = CreditsParams::load();
        assert_eq!(
            params.empire_state_child_credit.credit_per_child_under_4,
            Money::from_dollars(1000)
        );
        assert_eq!(
            params
                .empire_state_child_credit
                .credit_per_child_age_4_to_16,
            Money::from_dollars(330)
        );
        assert_eq!(params.child_care_credit.line_10_table.len(), 16);
        assert_eq!(params.child_care_credit.nys_limitation_table.len(), 154);
        assert_eq!(params.child_care_credit.nyc_limitation_table.len(), 27);
        assert_eq!(params.earned_income_credit.nyc_rate_table.len(), 9);
        assert_eq!(params.real_property_tax_credit.table_1.len(), 7);
        assert_eq!(params.real_property_tax_credit.table_a.len(), 7);
        assert_eq!(params.real_property_tax_credit.table_b.len(), 4);
    }
}
