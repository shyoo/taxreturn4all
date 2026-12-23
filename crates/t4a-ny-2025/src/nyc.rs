//! New York City resident income tax and credits rules for tax year 2025 (NY-2 increment).
//!
//! Specification: `research/specs/2025/ny/nyc-it201.md`
//! Scenarios: `research/NY2-NYC-SCENARIOS-2025.md` (`NYC1`–`NYC4`)

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

const IT201_NYC_SCOPE: &str = "Form IT-201 (2025); IT-201-I (2025) pp.4–5, 13–18, 20–21, 40";
const IT201_NYC_HEADER: &str = "Form IT-201 Item E; IT-201-I (2025) p.5";
const IT201_NYC_MONTHS: &str = "Form IT-201 Item F; IT-201-I (2025) p.5";
const IT201_NYC_INC: &str = "Form IT-201 line 47; IT-201-I (2025) p.13";
const IT201_NYC_TAX: &str =
    "Form IT-201 line 47a; IT-201-I (2025) pp.13, 40; nys.taxtables-it201.2025";
const IT201_NYC_HC: &str = "Form IT-201 line 48; IT-201-I (2025) pp.13–14";
const IT201_NYC_LOCAL: &str = "Form IT-201 lines 49–58; IT-201-I (2025) pp.14–18";
const IT201_NYC_SCHOOL: &str = "Form IT-201 line 69; IT-201-I (2025) p.20";
const IT201_NYC_SCHOOL_RATE: &str = "Form IT-201 line 69a; IT-201-I (2025) pp.20–21";
const IT201_NYC_WITHHOLDING: &str = "Form IT-201 line 73; IT-201-I (2025) p.21";

pub const NYC_PARAMS_TOML: &str = include_str!("../nyc_params.toml");

fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycBracket {
    pub over: Money,
    pub base: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycTaxBrackets {
    pub source: String,
    pub single: Vec<NycBracket>,
    pub mfj: Vec<NycBracket>,
    pub mfs: Vec<NycBracket>,
    pub hoh: Vec<NycBracket>,
    pub qss: Vec<NycBracket>,
}

impl NycTaxBrackets {
    pub fn get(&self, status: FilingStatus) -> &[NycBracket] {
        match status {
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
pub struct NycTaxTableParams {
    pub source: String,
    pub taxable_income_limit: Money,
    pub bracket_width: Money,
    pub single_rounded_bases: Vec<Money>,
    pub mfj_rounded_bases: Vec<Money>,
    pub hoh_rounded_bases: Vec<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycHouseholdCreditTable4Tier {
    pub limit: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycHouseholdCreditTier {
    pub limit: Money,
    pub base_1: Money,
    pub base_2: Money,
    pub base_3: Money,
    pub base_4: Money,
    pub base_5: Money,
    pub base_6: Money,
    pub base_7: Money,
    pub per_addl: Money,
}

impl NycHouseholdCreditTier {
    pub fn amount_for_individuals(&self, count: usize) -> Money {
        match count {
            0 | 1 => self.base_1,
            2 => self.base_2,
            3 => self.base_3,
            4 => self.base_4,
            5 => self.base_5,
            6 => self.base_6,
            7 => self.base_7,
            n => self.base_7 + Money::from_cents(self.per_addl.cents() * ((n - 7) as i64)),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycHouseholdCredit {
    pub source: String,
    pub table4: Vec<NycHouseholdCreditTable4Tier>,
    pub table5: Vec<NycHouseholdCreditTier>,
    pub table6: Vec<NycHouseholdCreditTier>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycSchoolTaxCreditFixed {
    pub source: String,
    pub income_ceiling: Money,
    pub table1_single: Money,
    pub table1_mfj: Money,
    pub table1_mfs: Money,
    pub table1_hoh: Money,
    pub table1_qss: Money,
    pub table2_single: Vec<Money>,
    pub table2_mfj: Vec<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycSchoolTaxCreditRateReduction {
    pub source: String,
    pub income_ceiling: Money,
    #[serde(deserialize_with = "percent")]
    pub rate_initial: Rate,
    #[serde(deserialize_with = "percent")]
    pub rate_excess: Rate,
    pub single_threshold: Money,
    pub single_base: Money,
    pub mfj_threshold: Money,
    pub mfj_base: Money,
    pub mfs_threshold: Money,
    pub mfs_base: Money,
    pub hoh_threshold: Money,
    pub hoh_base: Money,
    pub qss_threshold: Money,
    pub qss_base: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NycParams {
    pub tax_brackets: NycTaxBrackets,
    pub tax_table: NycTaxTableParams,
    pub household_credit: NycHouseholdCredit,
    pub school_tax_credit_fixed: NycSchoolTaxCreditFixed,
    pub school_tax_credit_rate_reduction: NycSchoolTaxCreditRateReduction,
}

impl NycParams {
    pub fn load() -> &'static NycParams {
        static NYC_PARAMS: OnceLock<NycParams> = OnceLock::new();
        NYC_PARAMS.get_or_init(|| toml::from_str(NYC_PARAMS_TOML).expect("valid nyc_params.toml"))
    }
}

pub(crate) fn is_nyc_full_year_resident(c: &EvalContext) -> bool {
    c.get_bool("ny.nyc.full_year_resident")
        || c.get_str("ny.nyc_resident")
            .is_some_and(|s| s.eq_ignore_ascii_case("full_year"))
}

pub(crate) fn is_nyc_locality(s: &str) -> bool {
    let clean = s.trim();
    clean.eq_ignore_ascii_case("NYC") || clean.eq_ignore_ascii_case("NEW YORK CITY")
}

pub(crate) fn is_yonkers_locality(s: &str) -> bool {
    let clean = s.trim();
    clean.eq_ignore_ascii_case("YONKERS") || clean.eq_ignore_ascii_case("YNK")
}

pub fn nyc_bracket_tax(brackets: &[NycBracket], income: Money) -> Money {
    if income <= Money::ZERO {
        return Money::ZERO;
    }
    let bracket = brackets
        .iter()
        .rev()
        .find(|b| income > b.over)
        .unwrap_or(&brackets[0]);
    let excess = income - bracket.over;
    bracket.base + excess.mul_rate_dollars(bracket.rate)
}

pub fn nyc_tax(status: FilingStatus, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let params = NycParams::load();
    let brackets = params.tax_brackets.get(status);

    if taxable_income < params.tax_table.taxable_income_limit {
        if taxable_income < Money::from_dollars(18) {
            Money::ZERO
        } else if taxable_income < Money::from_dollars(50) {
            Money::from_dollars(1)
        } else {
            let lo_dollars = (taxable_income.cents() / 100 / 50) * 50;
            let midpoint = Money::from_dollars(lo_dollars + 25);
            nyc_bracket_tax(brackets, midpoint)
        }
    } else {
        nyc_bracket_tax(brackets, taxable_income)
    }
}

pub fn nyc_household_credit(
    status: FilingStatus,
    federal_agi: Money,
    item_h_dependents: usize,
    item_c_dependent: bool,
    mfs_spouse_federal_agi: Option<Money>,
    mfs_spouse_dependents: Option<usize>,
) -> Money {
    if item_c_dependent {
        return Money::ZERO;
    }
    let params = NycParams::load();
    let hc = &params.household_credit;

    match status {
        FilingStatus::Single => {
            for row in &hc.table4 {
                if federal_agi <= row.limit {
                    return row.amount;
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfj | FilingStatus::Hoh | FilingStatus::Qss => {
            let individuals = if status == FilingStatus::Mfj {
                item_h_dependents.saturating_add(2)
            } else {
                item_h_dependents.saturating_add(1)
            };
            for row in &hc.table5 {
                if federal_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
        FilingStatus::Mfs => {
            let combined_agi = federal_agi + mfs_spouse_federal_agi.unwrap_or(Money::ZERO);
            let individuals = item_h_dependents
                .saturating_add(mfs_spouse_dependents.unwrap_or(0))
                .saturating_add(2);
            for row in &hc.table6 {
                if combined_agi <= row.limit {
                    return row.amount_for_individuals(individuals);
                }
            }
            Money::ZERO
        }
    }
}

pub fn nyc_school_tax_credit_fixed(
    status: FilingStatus,
    income: Money,
    item_c_dependent: bool,
    is_full_year: bool,
) -> Money {
    if !is_full_year || item_c_dependent {
        return Money::ZERO;
    }
    let params = NycParams::load();
    if income > params.school_tax_credit_fixed.income_ceiling {
        Money::ZERO
    } else {
        match status {
            FilingStatus::Single | FilingStatus::Mfs | FilingStatus::Hoh => {
                params.school_tax_credit_fixed.table1_single
            }
            FilingStatus::Mfj | FilingStatus::Qss => params.school_tax_credit_fixed.table1_mfj,
        }
    }
}

pub fn nyc_school_tax_credit_rate_reduction(status: FilingStatus, taxable_income: Money) -> Money {
    if taxable_income <= Money::ZERO {
        return Money::ZERO;
    }
    let params = NycParams::load();
    let r = &params.school_tax_credit_rate_reduction;
    let (threshold, base) = match status {
        FilingStatus::Single => (r.single_threshold, r.single_base),
        FilingStatus::Mfj => (r.mfj_threshold, r.mfj_base),
        FilingStatus::Mfs => (r.mfs_threshold, r.mfs_base),
        FilingStatus::Hoh => (r.hoh_threshold, r.hoh_base),
        FilingStatus::Qss => (r.qss_threshold, r.qss_base),
    };

    if taxable_income <= threshold {
        taxable_income.mul_rate_dollars(r.rate_initial)
    } else {
        let excess = taxable_income - threshold;
        base + excess.mul_rate_dollars(r.rate_excess)
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Page 1: Items E & F
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it201.item_e_1.yes",
        "Item E(1): NYC living quarters Yes",
        "Leave blank for full-year NYC resident, else ny.nyc.living_quarters",
        IT201_NYC_HEADER,
        &[
            "ny.nyc.living_quarters",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                Value::Bool(false)
            } else {
                Value::Bool(c.get_bool("ny.nyc.living_quarters"))
            }
        },
    )?;

    node(
        g,
        "ny.it201.item_e_1.no",
        "Item E(1): NYC living quarters No",
        "Leave blank for full-year NYC resident, else !ny.nyc.living_quarters",
        IT201_NYC_HEADER,
        &[
            "ny.nyc.living_quarters",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                Value::Bool(false)
            } else {
                Value::Bool(!c.get_bool("ny.nyc.living_quarters"))
            }
        },
    )?;

    node(
        g,
        "ny.it201.item_e_2",
        "Item E(2): Days spent in NYC",
        "Leave blank for full-year NYC resident, else days spent",
        IT201_NYC_HEADER,
        &[
            "ny.nyc.days_spent",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                Value::Absent
            } else {
                let days = c.get_integer("ny.nyc.days_spent");
                if days > 0 {
                    Value::Integer(days)
                } else {
                    Value::Absent
                }
            }
        },
    )?;

    node(
        g,
        "ny.it201.item_f_1",
        "Item F(1): Months taxpayer lived in NYC",
        "12 for full-year NYC resident, or ny.nyc.months_lived_taxpayer",
        IT201_NYC_MONTHS,
        &[
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                if !c.get("ny.nyc.months_lived_taxpayer").is_absent() {
                    Value::Integer(c.get_integer("ny.nyc.months_lived_taxpayer"))
                } else {
                    Value::Integer(12)
                }
            } else {
                let m = c.get_integer("ny.nyc.months_lived_taxpayer");
                if m > 0 {
                    Value::Integer(m)
                } else {
                    Value::Absent
                }
            }
        },
    )?;

    node(
        g,
        "ny.it201.item_f_2",
        "Item F(2): Months spouse lived in NYC",
        "12 for full-year NYC resident joint return, or ny.nyc.months_lived_spouse",
        IT201_NYC_MONTHS,
        &[
            "ny.nyc.months_lived_spouse",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if is_nyc_full_year_resident(c) && status(c) == FilingStatus::Mfj {
                if !c.get("ny.nyc.months_lived_spouse").is_absent() {
                    Value::Integer(c.get_integer("ny.nyc.months_lived_spouse"))
                } else {
                    Value::Integer(12)
                }
            } else {
                let m = c.get_integer("ny.nyc.months_lived_spouse");
                if m > 0 {
                    Value::Integer(m)
                } else {
                    Value::Absent
                }
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 3: Lines 47 through 58
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l47",
        "New York City taxable income",
        "Line 38 when full-year NYC resident, else $0",
        IT201_NYC_INC,
        &[
            "ny.it201.l38",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                c.get_money("ny.it201.l38")
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.it201.l47a",
        "New York City resident tax",
        "NYC Tax Table (< $65,000) or Rate Schedule (>= $65,000); override if not full-year",
        IT201_NYC_TAX,
        &[
            "ny.it201.l47",
            "ny.filing_status",
            "us.filing_status",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.resident_tax",
        ],
        |c| {
            if is_nyc_full_year_resident(c) {
                let l47 = c.get_money("ny.it201.l47");
                nyc_tax(status(c), l47)
            } else {
                c.get_money("ny.nyc.resident_tax")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l48",
        "New York City household credit",
        "Tables 4–6 when full-year NYC resident and not dependent",
        IT201_NYC_HC,
        &[
            "ny.it201.l19",
            "ny.it201.item_h.count",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "us.dependents.count",
            "ny.dependents.count",
            "ny.mfs_spouse_federal_agi",
            "ny.mfs_spouse_dependents_count",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            if !is_nyc_full_year_resident(c)
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
            {
                Money::ZERO
            } else {
                let fed_agi = c.get_money("ny.it201.l19");
                let deps = if c.get_integer("ny.it201.item_h.count") > 0 {
                    c.get_integer("ny.it201.item_h.count") as usize
                } else if c.get_integer("us.dependents.count") > 0 {
                    c.get_integer("us.dependents.count") as usize
                } else {
                    c.get_integer("ny.dependents.count").max(0) as usize
                };
                let mfs_spouse_agi = if !c.get("ny.mfs_spouse_federal_agi").is_absent() {
                    Some(c.get_money("ny.mfs_spouse_federal_agi"))
                } else {
                    None
                };
                let mfs_spouse_deps = if !c.get("ny.mfs_spouse_dependents_count").is_absent() {
                    Some(c.get_integer("ny.mfs_spouse_dependents_count").max(0) as usize)
                } else {
                    None
                };
                nyc_household_credit(
                    status(c),
                    fed_agi,
                    deps,
                    false,
                    mfs_spouse_agi,
                    mfs_spouse_deps,
                )
            }
        },
    )?;

    money(
        g,
        "ny.it201.l49",
        "NYC tax minus credit",
        "(Line 47a - Line 48).non_negative()",
        IT201_NYC_LOCAL,
        &["ny.it201.l47a", "ny.it201.l48"],
        |c| (c.get_money("ny.it201.l47a") - c.get_money("ny.it201.l48")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l50",
        "Part-year NYC resident tax",
        "Form IT-360.1 ($0 for full-year)",
        IT201_NYC_LOCAL,
        &["ny.nyc.part_year_tax_it360_1"],
        |c| c.get_money("ny.nyc.part_year_tax_it360_1"),
    )?;

    money(
        g,
        "ny.it201.l51",
        "Other New York City taxes",
        "Form IT-201-ATT line 34",
        IT201_NYC_LOCAL,
        &["ny.it201att.l34", "ny.nyc.other_taxes_it201att"],
        |c| {
            let att = c.get_money("ny.it201att.l34");
            if att > Money::ZERO {
                att
            } else {
                c.get_money("ny.nyc.other_taxes_it201att")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l52",
        "Total NYC taxes before credits",
        "Add lines 49, 50, and 51",
        IT201_NYC_LOCAL,
        &["ny.it201.l49", "ny.it201.l50", "ny.it201.l51"],
        |c| c.get_money("ny.it201.l49") + c.get_money("ny.it201.l50") + c.get_money("ny.it201.l51"),
    )?;

    money(
        g,
        "ny.it201.l53",
        "NYC nonrefundable credits",
        "Form IT-201-ATT line 10",
        IT201_NYC_LOCAL,
        &[
            "ny.it201att.l10",
            "ny.nyc.nonrefundable_credits_it201att",
            "ny.nyc.ubt_credit_it219",
        ],
        |c| {
            let att = c.get_money("ny.it201att.l10");
            let other = if att > Money::ZERO {
                att
            } else {
                c.get_money("ny.nyc.nonrefundable_credits_it201att")
            };
            other + c.get_money("ny.nyc.ubt_credit_it219")
        },
    )?;

    money(
        g,
        "ny.it201.l54",
        "NYC tax after nonrefundable credits",
        "(Line 52 - Line 53).non_negative()",
        IT201_NYC_LOCAL,
        &["ny.it201.l52", "ny.it201.l53"],
        |c| (c.get_money("ny.it201.l52") - c.get_money("ny.it201.l53")).non_negative(),
    )?;

    money(
        g,
        "ny.it201.l58",
        "Total NYC, Yonkers, and MCTMT taxes",
        "Add lines 54, 54e, 55, 56, and 57",
        IT201_NYC_LOCAL,
        &[
            "ny.it201.l54",
            "ny.it201.l54e",
            "ny.it201.l55",
            "ny.it201.l56",
            "ny.it201.l57",
        ],
        |c| {
            c.get_money("ny.it201.l54")
                + c.get_money("ny.it201.l54e")
                + c.get_money("ny.it201.l55")
                + c.get_money("ny.it201.l56")
                + c.get_money("ny.it201.l57")
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 4: Lines 69, 69a, 73
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l69",
        "NYC school tax credit (fixed)",
        "Table 1 fixed credit (full-year) or Table 2 (part-year) if income <= $250k and not dependent",
        IT201_NYC_SCHOOL,
        &[
            "ny.it201.l19",
            "ny.it201.l9",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.months_lived_taxpayer",
            "ny.it201.item_f_1",
            "ny.it360_1.l39",
            "ny.it360_1.nyc_months",
            "ny.it360_1.required",
            "ny.it360_1.l55",
            "ny.it360_1.col_b.l1",
            "ny.it360_1.l1.col_b",
        ],
        |c| {
            let item_c_dependent = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            if item_c_dependent {
                return Money::ZERO;
            }
            let income = c.get_money("ny.it201.l19") - c.get_money("ny.it201.l9");
            let params = NycParams::load();
            if income > params.school_tax_credit_fixed.income_ceiling {
                return Money::ZERO;
            }
            let is_full_year = is_nyc_full_year_resident(c);
            let has_it360_1 = c.get_bool("ny.it360_1.required")
                || c.get_money("ny.it360_1.l55") > Money::ZERO
                || c.get_money("ny.it360_1.col_b.l1") > Money::ZERO
                || c.get_money("ny.it360_1.l1.col_b") > Money::ZERO
                || c.get_integer("ny.it360_1.l39") > 0
                || c.get_integer("ny.it360_1.nyc_months") > 0;
            if is_full_year && !has_it360_1 {
                nyc_school_tax_credit_fixed(status(c), income, item_c_dependent, true)
            } else {
                let months = if c.get_integer("ny.it360_1.l39") > 0 {
                    c.get_integer("ny.it360_1.l39") as u8
                } else if c.get_integer("ny.it360_1.nyc_months") > 0 {
                    c.get_integer("ny.it360_1.nyc_months") as u8
                } else if c.get_integer("ny.nyc.months_lived_taxpayer") > 0 {
                    c.get_integer("ny.nyc.months_lived_taxpayer") as u8
                } else {
                    0
                };
                if months > 0 {
                    let idx = (months.clamp(1, 12) - 1) as usize;
                    match status(c) {
                        FilingStatus::Single | FilingStatus::Mfs | FilingStatus::Hoh => params
                            .school_tax_credit_fixed
                            .table2_single
                            .get(idx)
                            .copied()
                            .unwrap_or(Money::ZERO),
                        FilingStatus::Mfj | FilingStatus::Qss => params
                            .school_tax_credit_fixed
                            .table2_mfj
                            .get(idx)
                            .copied()
                            .unwrap_or(Money::ZERO),
                    }
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    money(
        g,
        "ny.it201.l69a",
        "NYC school tax credit (rate reduction)",
        "Rate reduction credit on Line 47 (or Form IT-360.1 Line 47) if income <= $500k and not dependent",
        IT201_NYC_SCHOOL_RATE,
        &[
            "ny.it201.l19",
            "ny.it201.l9",
            "ny.it201.l47",
            "ny.it360_1.l47",
            "ny.it360_1.required",
            "ny.it360_1.l55",
            "ny.it360_1.col_b.l1",
            "ny.it360_1.l1.col_b",
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
        ],
        |c| {
            let item_c_dependent = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            if item_c_dependent {
                return Money::ZERO;
            }
            let is_full_year = is_nyc_full_year_resident(c);
            let has_it360_1 = c.get_bool("ny.it360_1.required")
                || c.get_money("ny.it360_1.l55") > Money::ZERO
                || c.get_money("ny.it360_1.l47") > Money::ZERO
                || c.get_money("ny.it360_1.col_b.l1") > Money::ZERO
                || c.get_money("ny.it360_1.l1.col_b") > Money::ZERO;
            if !is_full_year && !has_it360_1 {
                return Money::ZERO;
            }
            let income = c.get_money("ny.it201.l19") - c.get_money("ny.it201.l9");
            let params = NycParams::load();
            if income > params.school_tax_credit_rate_reduction.income_ceiling {
                return Money::ZERO;
            }
            let taxable_income = if !is_full_year || has_it360_1 {
                let it360_ti = c.get_money("ny.it360_1.l47");
                if it360_ti > Money::ZERO {
                    it360_ti
                } else {
                    c.get_money("ny.it201.l47")
                }
            } else {
                c.get_money("ny.it201.l47")
            };
            nyc_school_tax_credit_rate_reduction(status(c), taxable_income)
        },
    )?;

    money(
        g,
        "ny.it201.l73",
        "Total NYC tax withheld",
        "Sum of local withholding where locality is NYC on W-2, 1099-R, 1099-G, W-2G, plus ny.nyc.tax_withheld",
        IT201_NYC_WITHHOLDING,
        &[
            "us.w2.*.box19",
            "us.w2.*.box20",
            "us.1099-r.*.box17",
            "us.1099-r.*.box18",
            "us.1099-g.*.box12",
            "us.1099-g.*.box13",
            "us.w2g.*.box17",
            "us.w2g.*.box18",
            "ny.nyc.tax_withheld",
        ],
        |c| {
            let doc_specs = [
                ("us.w2.*.box19", ".box19", ".box20"),
                ("us.1099-r.*.box17", ".box17", ".box18"),
                ("us.1099-g.*.box12", ".box12", ".box13"),
                ("us.w2g.*.box17", ".box17", ".box18"),
            ];
            let mut withheld = c.get_money("ny.nyc.tax_withheld");
            for (pattern, tax_box, locality_box) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let locality_id = tax_id.replace(tax_box, locality_box);
                    if let Some(loc) = c.get_str(&locality_id) {
                        if is_nyc_locality(loc) {
                            withheld += v.as_money().unwrap_or(Money::ZERO);
                        }
                    }
                }
            }
            withheld
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // NYC Scope and Validation Diagnostics
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.nyc.scope",
        "New York City scope and validation check",
        "Checks NYC residency, tax, credit, and withholding scope",
        IT201_NYC_SCOPE,
        &[
            "ny.nyc.living_quarters",
            "ny.nyc.full_year_resident",
            "ny.nyc_resident",
            "ny.nyc.days_spent",
            "ny.nyc.months_lived_taxpayer",
            "ny.nyc.months_lived_spouse",
            "ny.nyc.resident_tax",
            "ny.nyc.part_year_tax_it360_1",
            "ny.nyc.other_taxes_it201att",
            "ny.nyc.ubt_credit_it219",
            "ny.nyc.nonrefundable_credits_it201att",
            "ny.nyc.eic",
            "ny.nyc.eic_it215",
            "ny.nyc.tax_elimination_credit_it270",
            "ny.nyc.tax_elimination_credit",
            "ny.nyc.joint_mixed_residency",
            "ny.nyc.spouse_full_year_resident",
            "ny.county",
            "ny.filing_status",
            "us.filing_status",
            "us.w2.*.box19",
            "us.w2.*.box20",
            "us.1099-r.*.box17",
            "us.1099-r.*.box18",
            "us.1099-g.*.box12",
            "us.1099-g.*.box13",
            "us.w2g.*.box17",
            "us.w2g.*.box18",
            "ny.it360_1.required",
            "ny.it360_1.l55",
            "ny.it360_1.l48",
            "ny.it360_1.col_b.l1",
            "ny.it360_1.l1.col_b",
            "ny.it360_1.col_b.l16",
            "ny.it360_1.l16.col_b",
            "ny.it201att.required",
            "ny.it201att.l5",
            "ny.it201att.l7",
            "ny.it201att.l8",
            "ny.it201att.l10",
            "ny.it201att.l15",
            "ny.it201att.l18",
            "ny.it201att.l20",
            "ny.it201att.l30",
            "ny.it201att.l32",
            "ny.it201att.l34",
        ],
        |c| {
            let has_it360_1_nyc = c.get_bool("ny.it360_1.required")
                || c.get_money("ny.it360_1.l55") > Money::ZERO
                || c.get_money("ny.it360_1.col_b.l1") > Money::ZERO
                || c.get_money("ny.it360_1.l1.col_b") > Money::ZERO
                || c.get_money("ny.it360_1.col_b.l16") > Money::ZERO
                || c.get_money("ny.it360_1.l16.col_b") > Money::ZERO
                || c.get_money("ny.it360_1.l48") > Money::ZERO;

            let has_it201att = c.get_bool("ny.it201att.required")
                || c.get_money("ny.it201att.l34") > Money::ZERO
                || c.get_money("ny.it201att.l32") > Money::ZERO
                || c.get_money("ny.it201att.l10") > Money::ZERO
                || c.get_money("ny.it201att.l8") > Money::ZERO
                || c.get_money("ny.it201att.l7") > Money::ZERO
                || c.get_money("ny.it201att.l5") > Money::ZERO
                || c.get_money("ny.it201att.l18") > Money::ZERO
                || c.get_money("ny.it201att.l15") > Money::ZERO
                || c.get_money("ny.it201att.l30") > Money::ZERO
                || c.get_money("ny.it201att.l20") > Money::ZERO;

            let is_full_year = is_nyc_full_year_resident(c) && !has_it360_1_nyc;

            // Part-year NYC residency
            let is_part_year = c
                .get_str("ny.nyc_resident")
                .is_some_and(|s| s.eq_ignore_ascii_case("part_year"))
                || c.get_money("ny.nyc.part_year_tax_it360_1") > Money::ZERO;
            if is_part_year && !has_it360_1_nyc {
                c.emit_unsupported(
                    "Part-year NYC residency (Form IT-360.1 / Form IT-201 line 50) is outside NY-2 full-year scope.",
                    vec!["ny.nyc_resident".into()],
                    Some("IT-201-I (2025) pp.5, 14".into()),
                );
            }

            // Non-resident living quarters, days spent, or resident tax
            if !is_full_year
                && !has_it360_1_nyc
                && (c.get_bool("ny.nyc.living_quarters")
                    || c.get_integer("ny.nyc.days_spent") > 0
                    || c.get_money("ny.nyc.resident_tax") > Money::ZERO)
            {
                c.emit_unsupported(
                    "New York City living quarters or resident income tax is outside NY-1 scope",
                    vec!["ny.nyc.living_quarters".into()],
                    Some("IT-201-I (2025) pp.13–18".into()),
                );
            }

            // Other NYC taxes
            if c.get_money("ny.nyc.other_taxes_it201att") > Money::ZERO && !has_it201att {
                c.emit_unsupported(
                    "Form IT-201-ATT Part 3 line 34 other NYC taxes (Form IT-201 line 51) are outside NY-2 scope.",
                    vec!["ny.nyc.other_taxes_it201att".into()],
                    Some("IT-201-I (2025) pp.14–15".into()),
                );
            }

            // NYC UBT credit or nonrefundable credits
            if (c.get_money("ny.nyc.ubt_credit_it219") > Money::ZERO
                || c.get_money("ny.nyc.nonrefundable_credits_it201att") > Money::ZERO)
                && !has_it201att
            {
                c.emit_unsupported(
                    "NYC unincorporated business tax credit (Form IT-219) or other nonrefundable credits on Form IT-201 line 53 are outside NY-2 scope.",
                    vec!["ny.nyc.ubt_credit_it219".into()],
                    Some("IT-201-I (2025) p.15".into()),
                );
            }

            // NYC EIC
            if c.get_money("ny.nyc.eic") > Money::ZERO
                || c.get_money("ny.nyc.eic_it215") > Money::ZERO
            {
                c.emit_unsupported(
                    "NYC earned income credit on Form IT-201 line 70 (Form IT-215 / IT-209) is outside NY-2 scope (scheduled for NY-3).",
                    vec!["ny.nyc.eic".into()],
                    Some("IT-201-I (2025) p.21".into()),
                );
            }

            // NYC tax elimination credit
            if c.get_money("ny.nyc.tax_elimination_credit_it270") > Money::ZERO
                || c.get_money("ny.nyc.tax_elimination_credit") > Money::ZERO
            {
                c.emit_unsupported(
                    "NYC income tax elimination credit on Form IT-201 line 70a (Form IT-270) is outside NY-2 scope (scheduled for NY-3).",
                    vec!["ny.nyc.tax_elimination_credit_it270".into()],
                    Some("IT-201-I (2025) p.21".into()),
                );
            }

            // Joint return mixed residency
            if status(c) == FilingStatus::Mfj
                && (c.get_bool("ny.nyc.joint_mixed_residency")
                    || (c.get("ny.nyc.spouse_full_year_resident").as_bool() == Some(false)))
            {
                c.emit_unsupported(
                    "Married filing jointly where only one spouse was a full-year NYC resident requires separate computation sheet (IT-201-I pp.14–15) and is outside NY-2 scope.",
                    vec!["ny.nyc.joint_mixed_residency".into()],
                    Some("IT-201-I (2025) pp.14–15".into()),
                );
            }

            // Local withholding checks
            let doc_specs = [
                ("W-2", "us.w2.*.box19", ".box19", ".box20", "box 20"),
                ("1099-R", "us.1099-r.*.box17", ".box17", ".box18", "box 18"),
                ("1099-G", "us.1099-g.*.box12", ".box12", ".box13", "box 13"),
                ("W-2G", "us.w2g.*.box17", ".box17", ".box18", "box 18"),
            ];

            for (doc_name, pattern, tax_box, loc_box, loc_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    if v.as_money().is_some_and(|m| m > Money::ZERO) {
                        let loc_id = tax_id.replace(tax_box, loc_box);
                        match c.get_str(&loc_id) {
                            Some(loc) if is_nyc_locality(loc) => {
                                if !is_full_year && !has_it360_1_nyc {
                                    c.emit_unsupported(
                                        format!("{doc_name} NYC withholding for part-year or nonresident NYC is outside current scope"),
                                        vec![tax_id.to_string()],
                                        Some("IT-201-I (2025) p.21".into()),
                                    );
                                }
                            }
                            Some(loc) if is_yonkers_locality(loc) => {
                                // Supported under NY-5A (Yonkers withholding on Form IT-201 Line 74)
                            }
                            Some(loc) => {
                                c.emit_unsupported(
                                    format!("{doc_name} local withholding ({loc}) outside New York City and Yonkers is outside current scope"),
                                    vec![loc_id],
                                    Some("IT-201-I (2025) p.21".into()),
                                );
                            }
                            None => {
                                c.emit_unsupported(
                                    format!("{doc_name} local withholding requires {loc_label} to identify New York City or Yonkers"),
                                    vec![loc_id],
                                    Some("IT-201-I (2025) p.21".into()),
                                );
                            }
                        }
                    }
                }
            }

            // Error diagnostics for full-year residents
            if is_full_year {
                // Item E must be blank
                if c.get_bool("ny.nyc.living_quarters") || c.get_integer("ny.nyc.days_spent") > 0 {
                    c.emit_error(
                        "Full-year New York City residents must leave Item E blank on Form IT-201 Page 1.",
                        vec!["ny.nyc.living_quarters".into()],
                        Some("IT-201-I (2025) p.5".into()),
                    );
                }

                // Item F mandatory
                let tp_months_absent = c.get("ny.nyc.months_lived_taxpayer").is_absent();
                let sp_months_absent = status(c) == FilingStatus::Mfj
                    && c.get("ny.nyc.months_lived_spouse").is_absent();
                if tp_months_absent || sp_months_absent {
                    c.emit_error(
                        "Item F(1) (and Item F(2) for MFJ) is mandatory for NYC residents to verify school tax credit.",
                        vec!["ny.nyc.months_lived_taxpayer".into()],
                        Some("IT-201-I (2025) p.5".into()),
                    );
                }

                // Item F months must equal 12
                let tp_months = c.get_integer("ny.nyc.months_lived_taxpayer");
                let sp_months = c.get_integer("ny.nyc.months_lived_spouse");
                let tp_invalid = !tp_months_absent && tp_months != 12;
                let sp_invalid = status(c) == FilingStatus::Mfj
                    && !c.get("ny.nyc.months_lived_spouse").is_absent()
                    && sp_months != 12;
                if tp_invalid || sp_invalid {
                    c.emit_error(
                        "Number of months lived in NYC (Item F) must equal 12 for full-year NYC residents.",
                        vec!["ny.nyc.months_lived_taxpayer".into()],
                        Some("IT-201-I (2025) p.5".into()),
                    );
                }

                // County check
                if let Some(county) = c.get_str("ny.county") {
                    let is_nyc_county = matches!(
                        county.trim().to_ascii_lowercase().as_str(),
                        "bronx" | "kings" | "new york" | "queens" | "richmond"
                    );
                    if !is_nyc_county {
                        c.emit_error(
                            "Permanent home county for NYC resident must be Bronx, Kings, New York, Queens, or Richmond.",
                            vec!["ny.county".into()],
                            Some("IT-201-I (2025) pp.4, 5".into()),
                        );
                    }
                }
            }

            Value::Bool(true)
        },
    )?;

    Ok(())
}
