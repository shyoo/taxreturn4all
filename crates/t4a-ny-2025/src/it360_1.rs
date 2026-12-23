//! Form IT-360.1: Change of City Resident Status & Form IT-201-ATT: Other Tax Credits and Taxes.
//!
//! # Primary Sources
//! - Form IT-360.1-I (2025): Instructions for Form IT-360.1 (Change of City Resident Status)
//! - Form IT-201-I (2025): Instructions for Form IT-201, pages 28–30 (Form IT-201-ATT)
//! - Blank forms: `nys.blank.it360-1.2025.pdf`, `nys.blank.it201att.2025.pdf`

use serde::{Deserialize, Deserializer};
use std::sync::LazyLock;
use t4a_graph::{Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

pub const IT360_1_CITE: &str =
    "Form IT-360.1 (2025); IT-360.1-I (2025); nys.it360-1i.2025; nys.blank.it360-1.2025";
const IT201ATT_CITE: &str = "nys.it201i.2025; nys.blank.it201att.2025";

fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

// -------------------------------------------------------------------------------------------------
// Parameters from it360_1_params.toml
// -------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct It360_1Params {
    pub standard_deduction: StdDeductionChart,
    pub dependent_exemption: DependentExemptionChart,
    pub tax_brackets: TaxRateSchedule,
    pub household_credit: HouseholdCreditTables,
    pub school_tax_credit_fixed: SchoolTaxCreditFixedTable2,
    pub yonkers_resident: YonkersResidentParams,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StdDeductionChart {
    pub source: String,
    pub single: Vec<Money>,
    pub single_dependent: Vec<Money>,
    pub mfj: Vec<Money>,
    pub mfs: Vec<Money>,
    pub hoh: Vec<Money>,
    pub qss: Vec<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependentExemptionChart {
    pub source: String,
    pub months: Vec<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxRateSchedule {
    pub source: String,
    pub single: Vec<TaxBracket>,
    pub mfj: Vec<TaxBracket>,
    pub mfs: Vec<TaxBracket>,
    pub hoh: Vec<TaxBracket>,
    pub qss: Vec<TaxBracket>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaxBracket {
    pub over: Money,
    pub base: Money,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseholdCreditTables {
    pub source: String,
    pub table1: Vec<HouseholdCreditTable1Row>,
    pub table2: Vec<HouseholdCreditTable23Row>,
    pub table3: Vec<HouseholdCreditTable23Row>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseholdCreditTable1Row {
    pub limit: Money,
    pub amount: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HouseholdCreditTable23Row {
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

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolTaxCreditFixedTable2 {
    pub source: String,
    pub income_ceiling: Money,
    pub table2_single: Vec<Money>,
    pub table2_mfj: Vec<Money>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersResidentParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

static PARAMS: LazyLock<It360_1Params> = LazyLock::new(|| {
    let toml_str = include_str!("../it360_1_params.toml");
    toml::from_str(toml_str).expect("crates/t4a-ny-2025/it360_1_params.toml failed to parse")
});

impl It360_1Params {
    pub fn load() -> &'static Self {
        &PARAMS
    }

    pub fn lookup_standard_deduction(
        &self,
        filing_status: FilingStatus,
        can_be_claimed: bool,
        months: u8,
    ) -> Money {
        if months == 0 || months > 12 {
            return Money::ZERO;
        }
        let idx = (months - 1) as usize;
        let list = match filing_status {
            FilingStatus::Mfj => &self.standard_deduction.mfj,
            FilingStatus::Mfs => &self.standard_deduction.mfs,
            FilingStatus::Hoh => &self.standard_deduction.hoh,
            FilingStatus::Qss => &self.standard_deduction.qss,
            FilingStatus::Single => {
                if can_be_claimed {
                    &self.standard_deduction.single_dependent
                } else {
                    &self.standard_deduction.single
                }
            }
        };
        list.get(idx).copied().unwrap_or(Money::ZERO)
    }

    pub fn lookup_dependent_exemption(&self, months: u8) -> Money {
        if months == 0 || months > 12 {
            return Money::ZERO;
        }
        self.dependent_exemption
            .months
            .get((months - 1) as usize)
            .copied()
            .unwrap_or(Money::ZERO)
    }

    pub fn compute_tax(&self, filing_status: FilingStatus, taxable_income: Money) -> Money {
        if taxable_income <= Money::ZERO {
            return Money::ZERO;
        }
        let brackets = match filing_status {
            FilingStatus::Mfj => &self.tax_brackets.mfj,
            FilingStatus::Mfs => &self.tax_brackets.mfs,
            FilingStatus::Hoh => &self.tax_brackets.hoh,
            FilingStatus::Qss => &self.tax_brackets.qss,
            FilingStatus::Single => &self.tax_brackets.single,
        };
        let b = brackets
            .iter()
            .rev()
            .find(|b| taxable_income > b.over)
            .unwrap_or(&brackets[0]);
        let excess = taxable_income - b.over;
        b.base + excess.mul_rate_dollars(b.rate)
    }

    pub fn lookup_household_credit(
        &self,
        filing_status: FilingStatus,
        fagi: Money,
        deps_count: usize,
        months: u8,
        can_be_claimed: bool,
    ) -> Money {
        if months == 0 || months > 12 || can_be_claimed {
            return Money::ZERO;
        }
        if filing_status == FilingStatus::Single {
            for row in &self.household_credit.table1 {
                if fagi <= row.limit {
                    let full_amt = row.amount;
                    return Money::from_cents((full_amt.cents() * (months as i64) + 6) / 12);
                }
            }
            return Money::ZERO;
        }
        let table = if filing_status == FilingStatus::Hoh {
            &self.household_credit.table3
        } else {
            &self.household_credit.table2
        };
        for row in table {
            if fagi <= row.limit {
                let full_amt = match deps_count {
                    0 | 1 => row.base_1,
                    2 => row.base_2,
                    3 => row.base_3,
                    4 => row.base_4,
                    5 => row.base_5,
                    6 => row.base_6,
                    7 => row.base_7,
                    extra => {
                        let addl = extra.saturating_sub(7) as i64;
                        Money::from_cents(row.base_7.cents() + row.per_addl.cents() * addl)
                    }
                };
                return Money::from_cents((full_amt.cents() * (months as i64) + 6) / 12);
            }
        }
        Money::ZERO
    }

    pub fn lookup_school_tax_credit_table2(
        &self,
        filing_status: FilingStatus,
        months: u8,
    ) -> Money {
        if months == 0 || months > 12 {
            return Money::ZERO;
        }
        let idx = (months - 1) as usize;
        let list = match filing_status {
            FilingStatus::Mfj | FilingStatus::Qss => &self.school_tax_credit_fixed.table2_mfj,
            _ => &self.school_tax_credit_fixed.table2_single,
        };
        list.get(idx).copied().unwrap_or(Money::ZERO)
    }
}

// -------------------------------------------------------------------------------------------------
// Registration
// -------------------------------------------------------------------------------------------------

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    register_inputs(g)?;
    register_it360_1(g)?;
    register_it201att(g)?;
    register_it201_transfers(g)?;
    Ok(())
}

fn register_inputs(g: &mut Graph) -> Result<(), GraphError> {
    // Form IT-360.1 Inputs
    for (id, label) in [
        ("ny.it360_1.required", "Form IT-360.1 required"),
        (
            "ny.it360_1.residency_change_box",
            "Residency change box (nyc, yonkers, both)",
        ),
        ("ny.it360_1.l0.box_a", "Box A: NYC change of residence"),
        ("ny.it360_1.l0.box_b", "Box B: Yonkers change of residence"),
        (
            "ny.it360_1.l0.box_c",
            "Box C: NYC & Yonkers change of residence",
        ),
        ("ny.it360_1.from_month", "NYC residence period from month"),
        ("ny.it360_1.from_day", "NYC residence period from day"),
        ("ny.it360_1.to_month", "NYC residence period to month"),
        ("ny.it360_1.to_day", "NYC residence period to day"),
        (
            "ny.it360_1.nyc_residence_from",
            "NYC residence period from date",
        ),
        (
            "ny.it360_1.nyc_residence_to",
            "NYC residence period to date",
        ),
        ("ny.it360_1.nyc_months", "NYC residence period months count"),
        (
            "ny.it360_1.yonkers_residence_from",
            "Yonkers residence period from date",
        ),
        (
            "ny.it360_1.yonkers_residence_to",
            "Yonkers residence period to date",
        ),
        (
            "ny.it360_1.yonkers_months",
            "Yonkers residence period months count",
        ),
        (
            "ny.it360_1.itemizes",
            "Itemizes deduction on Form IT-360.1 Part 2",
        ),
        (
            "ny.it360_1.accumulation_credit",
            "NYC accumulation distribution credit",
        ),
        (
            "ny.it360_1.l51",
            "Part-year NYC separate tax on lump-sum distributions",
        ),
        ("ny.it360_1.l52", "Part-year NYC capital gain lump-sum tax"),
        (
            "ny.it360_1.l54",
            "Credit for NYC unincorporated business tax",
        ),
        (
            "ny.nyc.part_year_tax_it360_1",
            "Legacy part-year NYC tax input",
        ),
        (
            "ny.yonkers.part_year_surcharge_it360_1",
            "Legacy part-year Yonkers surcharge input",
        ),
    ] {
        g.register_input(id, label);
    }

    // Part 1 income inputs & aliases (Lines 1..15 Col B & Col C, plus Col A overrides)
    for i in 1..=15 {
        g.register_input(
            format!("ny.it360_1.col_a.l{i}"),
            format!("Line {i} Col A alias"),
        );
        g.register_input(format!("ny.it360_1.l{i}.col_b"), format!("Line {i} Col B"));
        g.register_input(
            format!("ny.it360_1.col_b.l{i}"),
            format!("Line {i} Col B alias"),
        );
        g.register_input(format!("ny.it360_1.l{i}.col_c"), format!("Line {i} Col C"));
        g.register_input(
            format!("ny.it360_1.col_c.l{i}"),
            format!("Line {i} Col C alias"),
        );
    }

    // Line 16, 17, 18, 19, 20 overrides & aliases
    for col in &["a", "b", "c"] {
        g.register_input(
            format!("ny.it360_1.col_{col}.l16"),
            format!("Line 16 Col {col} override"),
        );
        g.register_input(
            format!("ny.it360_1.col_{col}.l17"),
            format!("Line 17 Col {col} override"),
        );
        g.register_input(
            format!("ny.it360_1.col_{col}.l18"),
            format!("Line 18 Col {col} override"),
        );
        g.register_input(
            format!("ny.it360_1.col_{col}.l19"),
            format!("Line 19 Col {col} override"),
        );
        g.register_input(
            format!("ny.it360_1.col_{col}.l20"),
            format!("Line 20 Col {col} override"),
        );
        g.register_input(
            format!("ny.it360_1.l20_col_{col}"),
            format!("Line 20 Col {col} underscore override"),
        );
    }
    g.register_input("ny.it360_1.l17.col_b", "Line 17 Col B adjustments");
    g.register_input("ny.it360_1.l17.col_c", "Line 17 Col C adjustments");
    g.register_input("ny.it360_1.l19.col_b", "Line 19 Col B modifications");
    g.register_input("ny.it360_1.l19.col_c", "Line 19 Col C modifications");

    // Part 2 itemized inputs
    for i in 21..=27 {
        g.register_input(
            format!("ny.it360_1.l{i}.col_a"),
            format!("Itemized Line {i} Col A"),
        );
        g.register_input(
            format!("ny.it360_1.l{i}.col_b"),
            format!("Itemized Line {i} Col B"),
        );
    }
    for i in 29..=35 {
        g.register_input(
            format!("ny.it360_1.l{i}.col_a"),
            format!("Itemized reduction Line {i} Col A"),
        );
        g.register_input(
            format!("ny.it360_1.l{i}.col_b"),
            format!("Itemized reduction Line {i} Col B"),
        );
        g.register_input(format!("ny.it360_1.l{i}"), format!("Itemized line {i}"));
    }

    // Part 5 Yonkers lines 66..72 (part-year state residents)
    for i in 66..=72 {
        g.register_input(
            format!("ny.it360_1.l{i}"),
            format!("Yonkers Part-year NYS resident line {i}"),
        );
    }

    // Form IT-201-ATT inputs
    for (id, label) in [
        ("ny.it201att.required", "Form IT-201-ATT required"),
        (
            "ny.it201att.line_a_convicted",
            "Public corruption conviction screening",
        ),
        ("ny.it201att.line_a.no", "Convicted screening No"),
        ("ny.it201att.l1", "NYS accumulation distribution credit"),
        ("ny.it201att.l2a.code", "Line 2a credit code"),
        ("ny.it201att.l2a.amount", "Line 2a credit amount"),
        ("ny.it201att.l2b.code", "Line 2b credit code"),
        ("ny.it201att.l2b.amount", "Line 2b credit amount"),
        ("ny.it201att.l3", "Long-term care insurance credit"),
        ("ny.it201att.l4", "Investment credit"),
        ("ny.it201att.l5", "Solar energy system equipment credit"),
        ("ny.it201att.l8", "NYC resident UBT credit"),
        ("ny.it201att.l8a", "Line 8a blank"),
        ("ny.it201att.l9", "NYC accumulation distribution credit"),
        (
            "ny.it201att.l9a",
            "NYC child and dependent care credit (part-year)",
        ),
        ("ny.it201att.l11", "Farmers' school tax credit"),
        ("ny.it201att.l15", "NYS claim of right credit"),
        ("ny.it201att.l16", "NYC claim of right credit"),
        ("ny.it201att.l17", "Yonkers claim of right credit"),
        ("ny.it201att.l17a", "MCTMT claim of right credit"),
        ("ny.it201att.l19", "NYS capital gain lump-sum tax"),
        ("ny.it201att.l26", "NYS separate lump-sum tax"),
        ("ny.it201att.l27", "Resident credit against separate tax"),
        ("ny.it201att.l32", "NYC resident separate lump-sum tax"),
        ("ny.it201att.l33", "NYC capital gain lump-sum tax"),
        (
            "ny.other_nonrefundable_credits_it201att",
            "Legacy other nonrefundable credits",
        ),
        (
            "ny.net_other_nys_taxes_it201att",
            "Legacy net other NYS taxes",
        ),
        ("ny.other_nys_taxes_it201att", "Legacy other NYS taxes"),
        ("ny.nyc.other_taxes_it201att", "Legacy other NYC taxes"),
        (
            "ny.nyc.nonrefundable_credits_it201att",
            "Legacy NYC nonrefundable credits",
        ),
        (
            "ny.other_refundable_credits_it201att",
            "Legacy other refundable credits",
        ),
    ] {
        g.register_input(id, label);
    }

    // Line 6a..6n carryover credits
    for ch in b'a'..=b'n' {
        let c = ch as char;
        g.register_input(format!("ny.it201att.l6{c}.code"), format!("Line 6{c} code"));
        g.register_input(
            format!("ny.it201att.l6{c}.amount"),
            format!("Line 6{c} amount"),
        );
    }

    // Line 12a..12l refundable credits
    for ch in b'a'..=b'l' {
        let c = ch as char;
        g.register_input(
            format!("ny.it201att.l12{c}.code"),
            format!("Line 12{c} code"),
        );
        g.register_input(
            format!("ny.it201att.l12{c}.amount"),
            format!("Line 12{c} amount"),
        );
    }

    // Line 20a..20l other NYS taxes
    for ch in b'a'..=b'l' {
        let c = ch as char;
        g.register_input(
            format!("ny.it201att.l20{c}.code"),
            format!("Line 20{c} code"),
        );
        g.register_input(
            format!("ny.it201att.l20{c}.amount"),
            format!("Line 20{c} amount"),
        );
    }

    Ok(())
}

fn register_it360_1(g: &mut Graph) -> Result<(), GraphError> {
    // Checkboxes
    node(
        g,
        "ny.it360_1.box_a",
        "Box A: NYC change of residence",
        "Marked if NYC resident status changed",
        IT360_1_CITE,
        &["ny.it360_1.l0.box_a", "ny.it360_1.residency_change_box"],
        |c| {
            let is_a = c.get_bool("ny.it360_1.l0.box_a")
                || c.get_str("ny.it360_1.residency_change_box")
                    .is_some_and(|s| s.eq_ignore_ascii_case("nyc") || s.eq_ignore_ascii_case("a"));
            Value::Bool(is_a)
        },
    )?;

    node(
        g,
        "ny.it360_1.box_b",
        "Box B: Yonkers change of residence",
        "Marked if Yonkers resident status changed",
        IT360_1_CITE,
        &["ny.it360_1.l0.box_b", "ny.it360_1.residency_change_box"],
        |c| {
            let is_b = c.get_bool("ny.it360_1.l0.box_b")
                || c.get_str("ny.it360_1.residency_change_box")
                    .is_some_and(|s| {
                        s.eq_ignore_ascii_case("yonkers") || s.eq_ignore_ascii_case("b")
                    });
            Value::Bool(is_b)
        },
    )?;

    node(
        g,
        "ny.it360_1.box_c",
        "Box C: NYC and Yonkers change of residence",
        "Marked if both NYC and Yonkers status changed",
        IT360_1_CITE,
        &["ny.it360_1.l0.box_c", "ny.it360_1.residency_change_box"],
        |c| {
            let is_c = c.get_bool("ny.it360_1.l0.box_c")
                || c.get_str("ny.it360_1.residency_change_box")
                    .is_some_and(|s| {
                        s.eq_ignore_ascii_case("both")
                            || s.eq_ignore_ascii_case("c")
                            || s.eq_ignore_ascii_case("nyc & yonkers")
                    });
            Value::Bool(is_c)
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Part 1: Income Allocation (Lines 1–20)
    // -----------------------------------------------------------------------------------------
    macro_rules! register_income_line_a {
        ($line:expr, $label:expr, $fed_id:expr, $it201_id:expr) => {
            let id_a = format!("ny.it360_1.l{}.col_a", $line);
            let alias = format!("ny.it360_1.col_a.l{}", $line);
            let alias_read = alias.clone();
            money(
                g,
                &id_a,
                &format!("{} (Column A all sources)", $label),
                "Form IT-360.1 Line Col A",
                IT360_1_CITE,
                &[&alias, $it201_id, $fed_id],
                move |c| {
                    let d = c.get_money(&alias_read);
                    if d > Money::ZERO {
                        d
                    } else {
                        let it = c.get_money($it201_id);
                        if it > Money::ZERO {
                            it
                        } else {
                            c.get_money($fed_id)
                        }
                    }
                },
            )?;
        };
    }

    macro_rules! register_income_line_b {
        ($line:expr, $label:expr) => {
            let id_b = format!("ny.it360_1.l{}.col_b", $line);
            let alias = format!("ny.it360_1.col_b.l{}", $line);
            let id_b_read = id_b.clone();
            let alias_read = alias.clone();
            money(
                g,
                &id_b,
                &format!("{} (Column B NYC resident period)", $label),
                "Form IT-360.1 Line Col B",
                IT360_1_CITE,
                &[&id_b, &alias],
                move |c| {
                    let d = c.get_money(&id_b_read);
                    if d > Money::ZERO {
                        d
                    } else {
                        c.get_money(&alias_read)
                    }
                },
            )?;
        };
    }

    macro_rules! register_income_line_c {
        ($line:expr, $label:expr) => {
            let id_c = format!("ny.it360_1.l{}.col_c", $line);
            let alias = format!("ny.it360_1.col_c.l{}", $line);
            let id_c_read = id_c.clone();
            let alias_read = alias.clone();
            money(
                g,
                &id_c,
                &format!("{} (Column C Yonkers resident period)", $label),
                "Form IT-360.1 Line Col C",
                IT360_1_CITE,
                &[&id_c, &alias],
                move |c| {
                    let d = c.get_money(&id_c_read);
                    if d > Money::ZERO {
                        d
                    } else {
                        c.get_money(&alias_read)
                    }
                },
            )?;
        };
    }

    register_income_line_a!(1, "Wages, salaries, tips", "us.f1040.l1z", "ny.it201.l1");
    register_income_line_a!(2, "Taxable interest", "us.f1040.l2b", "ny.it201.l2");
    register_income_line_a!(3, "Ordinary dividends", "us.f1040.l3b", "ny.it201.l3");
    register_income_line_a!(4, "Taxable refunds", "ny.it201.l4", "ny.it201.l4");
    register_income_line_a!(5, "Alimony received", "ny.it201.l5", "ny.it201.l5");
    register_income_line_a!(6, "Business income", "ny.it201.l6", "ny.it201.l6");
    register_income_line_a!(7, "Capital gain", "ny.it201.l7", "ny.it201.l7");
    register_income_line_a!(8, "Other gains", "ny.it201.l8", "ny.it201.l8");
    register_income_line_a!(9, "Taxable IRA distributions", "ny.it201.l9", "ny.it201.l9");
    register_income_line_a!(10, "Pensions and annuities", "ny.it201.l10", "ny.it201.l10");
    register_income_line_a!(11, "Schedule E income", "ny.it201.l11", "ny.it201.l11");
    register_income_line_a!(12, "Farm income", "ny.it201.l12", "ny.it201.l12");
    register_income_line_a!(
        13,
        "Unemployment compensation",
        "ny.it201.l13",
        "ny.it201.l13"
    );
    register_income_line_a!(
        14,
        "Social Security benefits",
        "ny.it201.l14",
        "ny.it201.l14"
    );
    register_income_line_a!(15, "Other income", "ny.it201.l15", "ny.it201.l16");

    register_income_line_b!(1, "Wages, salaries, tips");
    register_income_line_b!(2, "Taxable interest");
    register_income_line_b!(3, "Ordinary dividends");
    register_income_line_b!(4, "Taxable refunds");
    register_income_line_b!(5, "Alimony received");
    register_income_line_b!(6, "Business income");
    register_income_line_b!(7, "Capital gain");
    register_income_line_b!(8, "Other gains");
    register_income_line_b!(9, "Taxable IRA distributions");
    register_income_line_b!(10, "Pensions and annuities");
    register_income_line_b!(11, "Schedule E income");
    register_income_line_b!(12, "Farm income");
    register_income_line_b!(13, "Unemployment compensation");
    register_income_line_b!(14, "Social Security benefits");
    register_income_line_b!(15, "Other income");

    register_income_line_c!(1, "Wages, salaries, tips");
    register_income_line_c!(2, "Taxable interest");
    register_income_line_c!(3, "Ordinary dividends");
    register_income_line_c!(4, "Taxable refunds");
    register_income_line_c!(5, "Alimony received");
    register_income_line_c!(6, "Business income");
    register_income_line_c!(7, "Capital gain");
    register_income_line_c!(8, "Other gains");
    register_income_line_c!(9, "Taxable IRA distributions");
    register_income_line_c!(10, "Pensions and annuities");
    register_income_line_c!(11, "Schedule E income");
    register_income_line_c!(12, "Farm income");
    register_income_line_c!(13, "Unemployment compensation");
    register_income_line_c!(14, "Social Security benefits");
    register_income_line_c!(15, "Other income");

    // Line 16: Total income
    // Col A
    let mut l16_a_deps = vec![
        "ny.it360_1.col_a.l16".to_string(),
        "ny.it201.l17".to_string(),
    ];
    for i in 1..=15 {
        l16_a_deps.push(format!("ny.it360_1.l{i}.col_a"));
    }
    let l16_a_refs: Vec<&str> = l16_a_deps.iter().map(|s| s.as_str()).collect();
    money(
        g,
        "ny.it360_1.l16.col_a",
        "Total income (Column A all sources)",
        "Sum of lines 1 through 15 Column A",
        IT360_1_CITE,
        &l16_a_refs,
        |c| {
            let mut sum = Money::ZERO;
            for i in 1..=15 {
                sum += c.get_money(&format!("ny.it360_1.l{i}.col_a"));
            }
            if sum > Money::ZERO {
                sum
            } else {
                let override_val = c.get_money("ny.it360_1.col_a.l16");
                if override_val > Money::ZERO {
                    override_val
                } else {
                    c.get_money("ny.it201.l17")
                }
            }
        },
    )?;

    // Col B
    let mut l16_b_deps = vec!["ny.it360_1.col_b.l16".to_string()];
    for i in 1..=15 {
        l16_b_deps.push(format!("ny.it360_1.l{i}.col_b"));
        l16_b_deps.push(format!("ny.it360_1.col_b.l{i}"));
    }
    let l16_b_refs: Vec<&str> = l16_b_deps.iter().map(|s| s.as_str()).collect();
    money(
        g,
        "ny.it360_1.l16.col_b",
        "Total income (Column B NYC resident period)",
        "Sum of lines 1 through 15 Column B",
        IT360_1_CITE,
        &l16_b_refs,
        |c| {
            let mut sum = Money::ZERO;
            for i in 1..=15 {
                let val = {
                    let b = c.get_money(&format!("ny.it360_1.l{i}.col_b"));
                    if b > Money::ZERO {
                        b
                    } else {
                        c.get_money(&format!("ny.it360_1.col_b.l{i}"))
                    }
                };
                sum += val;
            }
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it360_1.col_b.l16")
            }
        },
    )?;

    // Col C
    let mut l16_c_deps = vec!["ny.it360_1.col_c.l16".to_string()];
    for i in 1..=15 {
        l16_c_deps.push(format!("ny.it360_1.l{i}.col_c"));
        l16_c_deps.push(format!("ny.it360_1.col_c.l{i}"));
    }
    let l16_c_refs: Vec<&str> = l16_c_deps.iter().map(|s| s.as_str()).collect();
    money(
        g,
        "ny.it360_1.l16.col_c",
        "Total income (Column C Yonkers resident period)",
        "Sum of lines 1 through 15 Column C",
        IT360_1_CITE,
        &l16_c_refs,
        |c| {
            let mut sum = Money::ZERO;
            for i in 1..=15 {
                let val = {
                    let cc = c.get_money(&format!("ny.it360_1.l{i}.col_c"));
                    if cc > Money::ZERO {
                        cc
                    } else {
                        c.get_money(&format!("ny.it360_1.col_c.l{i}"))
                    }
                };
                sum += val;
            }
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it360_1.col_c.l16")
            }
        },
    )?;

    // Line 17: Federal adjustments
    money(
        g,
        "ny.it360_1.l17.col_a",
        "Total federal adjustments (Column A all sources)",
        "Line 10 from federal Form 1040",
        IT360_1_CITE,
        &["ny.it360_1.col_a.l17", "ny.it201.l18", "us.f1040.l10"],
        |c| {
            let override_val = c.get_money("ny.it360_1.col_a.l17");
            if override_val > Money::ZERO {
                override_val
            } else {
                let it = c.get_money("ny.it201.l18");
                if it > Money::ZERO {
                    it
                } else {
                    c.get_money("us.f1040.l10")
                }
            }
        },
    )?;

    // Line 18: Federal AGI
    money(
        g,
        "ny.it360_1.l18.col_a",
        "Federal AGI (Column A all sources)",
        "Line 16 Col A minus Line 17 Col A",
        IT360_1_CITE,
        &[
            "ny.it360_1.l16.col_a",
            "ny.it360_1.l17.col_a",
            "ny.it201.l19",
            "ny.it360_1.col_a.l18",
        ],
        |c| {
            let diff = (c.get_money("ny.it360_1.l16.col_a") - c.get_money("ny.it360_1.l17.col_a"))
                .non_negative();
            if diff > Money::ZERO {
                diff
            } else {
                let override_val = c.get_money("ny.it360_1.col_a.l18");
                if override_val > Money::ZERO {
                    override_val
                } else {
                    c.get_money("ny.it201.l19")
                }
            }
        },
    )?;

    money(
        g,
        "ny.it360_1.l18.col_b",
        "Federal AGI (Column B NYC resident period)",
        "Line 16 Col B minus Line 17 Col B",
        IT360_1_CITE,
        &[
            "ny.it360_1.l16.col_b",
            "ny.it360_1.l17.col_b",
            "ny.it360_1.col_b.l17",
            "ny.it360_1.col_b.l18",
        ],
        |c| {
            let adj = {
                let b = c.get_money("ny.it360_1.l17.col_b");
                if b > Money::ZERO {
                    b
                } else {
                    c.get_money("ny.it360_1.col_b.l17")
                }
            };
            let diff = (c.get_money("ny.it360_1.l16.col_b") - adj).non_negative();
            if diff > Money::ZERO {
                diff
            } else {
                c.get_money("ny.it360_1.col_b.l18")
            }
        },
    )?;

    money(
        g,
        "ny.it360_1.l18.col_c",
        "Federal AGI (Column C Yonkers resident period)",
        "Line 16 Col C minus Line 17 Col C",
        IT360_1_CITE,
        &[
            "ny.it360_1.l16.col_c",
            "ny.it360_1.l17.col_c",
            "ny.it360_1.col_c.l17",
            "ny.it360_1.col_c.l18",
        ],
        |c| {
            let adj = {
                let cc = c.get_money("ny.it360_1.l17.col_c");
                if cc > Money::ZERO {
                    cc
                } else {
                    c.get_money("ny.it360_1.col_c.l17")
                }
            };
            let diff = (c.get_money("ny.it360_1.l16.col_c") - adj).non_negative();
            if diff > Money::ZERO {
                diff
            } else {
                c.get_money("ny.it360_1.col_c.l18")
            }
        },
    )?;

    // Line 19: New York modifications
    money(
        g,
        "ny.it360_1.l19.col_a",
        "New York modifications (Column A all sources)",
        "Form IT-201 modifications",
        IT360_1_CITE,
        &["ny.it360_1.col_a.l19", "ny.it201.l33", "ny.it201.l19"],
        |c| {
            let override_val = c.get_money("ny.it360_1.col_a.l19");
            if override_val > Money::ZERO {
                override_val
            } else {
                let nyagi = c.get_money("ny.it201.l33");
                let fagi = c.get_money("ny.it201.l19");
                (nyagi - fagi).non_negative()
            }
        },
    )?;

    // Line 20: New York AGI
    money(
        g,
        "ny.it360_1.l20.col_a",
        "New York AGI (Column A all sources)",
        "Line 18 Col A plus Line 19 Col A",
        IT360_1_CITE,
        &[
            "ny.it360_1.l18.col_a",
            "ny.it360_1.l19.col_a",
            "ny.it201.l33",
            "ny.it360_1.col_a.l20",
            "ny.it360_1.l20_col_a",
        ],
        |c| {
            let ov = c.get_money("ny.it360_1.l20_col_a");
            if ov > Money::ZERO {
                return ov;
            }
            let ov2 = c.get_money("ny.it360_1.col_a.l20");
            if ov2 > Money::ZERO {
                return ov2;
            }
            let l33 = c.get_money("ny.it201.l33");
            if l33 > Money::ZERO {
                l33
            } else {
                c.get_money("ny.it360_1.l18.col_a") + c.get_money("ny.it360_1.l19.col_a")
            }
        },
    )?;

    money(
        g,
        "ny.it360_1.l20.col_b",
        "New York AGI (Column B NYC resident period)",
        "Line 18 Col B plus Line 19 Col B",
        IT360_1_CITE,
        &[
            "ny.it360_1.l18.col_b",
            "ny.it360_1.l19.col_b",
            "ny.it360_1.col_b.l19",
            "ny.it360_1.col_b.l20",
            "ny.it360_1.l20_col_b",
        ],
        |c| {
            let ov = c.get_money("ny.it360_1.l20_col_b");
            if ov > Money::ZERO {
                return ov;
            }
            let ov2 = c.get_money("ny.it360_1.col_b.l20");
            if ov2 > Money::ZERO {
                return ov2;
            }
            let modif = {
                let b = c.get_money("ny.it360_1.l19.col_b");
                if b > Money::ZERO {
                    b
                } else {
                    c.get_money("ny.it360_1.col_b.l19")
                }
            };
            c.get_money("ny.it360_1.l18.col_b") + modif
        },
    )?;

    money(
        g,
        "ny.it360_1.l20.col_c",
        "New York AGI (Column C Yonkers resident period)",
        "Line 18 Col C plus Line 19 Col C",
        IT360_1_CITE,
        &[
            "ny.it360_1.l18.col_c",
            "ny.it360_1.l19.col_c",
            "ny.it360_1.col_c.l19",
            "ny.it360_1.col_c.l20",
            "ny.it360_1.l20_col_c",
        ],
        |c| {
            let ov = c.get_money("ny.it360_1.l20_col_c");
            if ov > Money::ZERO {
                return ov;
            }
            let ov2 = c.get_money("ny.it360_1.col_c.l20");
            if ov2 > Money::ZERO {
                return ov2;
            }
            let modif = {
                let cc = c.get_money("ny.it360_1.l19.col_c");
                if cc > Money::ZERO {
                    cc
                } else {
                    c.get_money("ny.it360_1.col_c.l19")
                }
            };
            c.get_money("ny.it360_1.l18.col_c") + modif
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Part 2: Itemized Deductions (Lines 21–36)
    // -----------------------------------------------------------------------------------------
    for col in &["col_a", "col_b"] {
        let mut l28_deps = Vec::new();
        for i in 21..=27 {
            l28_deps.push(format!("ny.it360_1.l{i}.{col}"));
        }
        let col_str = col.to_string();
        let l28_refs: Vec<&str> = l28_deps.iter().map(|s| s.as_str()).collect();
        money(
            g,
            &format!("ny.it360_1.l28.{col}"),
            &format!("Total itemized deductions line 28 {col}"),
            "Add lines 21 through 27",
            IT360_1_CITE,
            &l28_refs,
            move |c| {
                let mut sum = Money::ZERO;
                for i in 21..=27 {
                    sum += c.get_money(&format!("ny.it360_1.l{i}.{col_str}"));
                }
                sum
            },
        )?;

        let l28_id = format!("ny.it360_1.l28.{col}");
        let l29_id = format!("ny.it360_1.l29.{col}");
        let l28_read = l28_id.clone();
        let l29_read = l29_id.clone();
        money(
            g,
            &format!("ny.it360_1.l30.{col}"),
            &format!("Total allowable itemized deductions line 30 {col}"),
            "Line 28 minus Line 29",
            IT360_1_CITE,
            &[&l28_id, &l29_id],
            move |c| (c.get_money(&l28_read) - c.get_money(&l29_read)).non_negative(),
        )?;
    }

    let mut l36_deps = vec!["ny.it360_1.l30.col_b".to_string()];
    for i in 31..=35 {
        l36_deps.push(format!("ny.it360_1.l{i}"));
    }
    let l36_refs: Vec<&str> = l36_deps.iter().map(|s| s.as_str()).collect();
    money(
        g,
        "ny.it360_1.l36",
        "Allowable New York City itemized deduction",
        "Line 30 Column B minus sum of lines 31 through 35",
        IT360_1_CITE,
        &l36_refs,
        |c| {
            let base = c.get_money("ny.it360_1.l30.col_b");
            let mut red = Money::ZERO;
            for i in 31..=35 {
                red += c.get_money(&format!("ny.it360_1.l{i}"));
            }
            (base - red).non_negative()
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Part 3: Dependent Exemptions (Lines 37–42)
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it360_1.l39",
        "NYC full months (Line 39)",
        "Months lived in NYC during 2025",
        IT360_1_CITE,
        &["ny.it360_1.nyc_months", "ny.it201.item_f", "ny.nyc.months"],
        |c| {
            let m = c
                .get("ny.it360_1.nyc_months")
                .as_integer()
                .or_else(|| c.get("ny.it201.item_f").as_integer())
                .or_else(|| c.get("ny.nyc.months").as_integer())
                .unwrap_or(0);
            Value::Integer(m)
        },
    )?;

    money(
        g,
        "ny.it360_1.l40",
        "Prorated value of one dependent exemption",
        "Proration chart row based on Line 39 months",
        IT360_1_CITE,
        &["ny.it360_1.l39"],
        |c| {
            let months = c.get("ny.it360_1.l39").as_integer().unwrap_or(0) as u8;
            if months == 0 {
                return Money::ZERO;
            }
            It360_1Params::load().lookup_dependent_exemption(months)
        },
    )?;

    node(
        g,
        "ny.it360_1.l41",
        "Number of dependent exemptions",
        "Form IT-201 Line 36 count",
        IT360_1_CITE,
        &["ny.it201.item_h", "us.dependents.count"],
        |c| {
            let count = c
                .get("ny.it201.item_h")
                .as_integer()
                .or_else(|| c.get("us.dependents.count").as_integer())
                .unwrap_or(0);
            Value::Integer(count)
        },
    )?;

    money(
        g,
        "ny.it360_1.l42",
        "Total prorated dependent exemption amount",
        "Line 40 multiplied by Line 41",
        IT360_1_CITE,
        &["ny.it360_1.l40", "ny.it360_1.l41"],
        |c| {
            let l40 = c.get_money("ny.it360_1.l40");
            let l41 = c.get("ny.it360_1.l41").as_integer().unwrap_or(0);
            if l41 <= 0 {
                Money::ZERO
            } else {
                Money::from_cents(l40.cents() * l41)
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Part 4: Part-Year New York City Resident Tax (Lines 43–55)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it360_1.l43",
        "NYC adjusted gross income",
        "Line 20 Column B amount",
        IT360_1_CITE,
        &["ny.it360_1.l20.col_b"],
        |c| c.get_money("ny.it360_1.l20.col_b"),
    )?;

    money(
        g,
        "ny.it360_1.l44",
        "Resident period standard or itemized deduction",
        "Proration chart row for standard deduction, or Line 36 for itemized",
        IT360_1_CITE,
        &[
            "ny.it360_1.l39",
            "ny.filing_status",
            "us.filing_status",
            "ny.can_be_claimed",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.it196.is_itemizing",
            "ny.it360_1.itemizes",
            "ny.it360_1.l36",
        ],
        |c| {
            let is_itemizing =
                c.get_bool("ny.it196.is_itemizing") || c.get_bool("ny.it360_1.itemizes");
            if is_itemizing {
                return c.get_money("ny.it360_1.l36");
            }
            let months = c.get("ny.it360_1.l39").as_integer().unwrap_or(0) as u8;
            if months == 0 {
                return Money::ZERO;
            }
            let st = status(c);
            let can_be_claimed = c.get_bool("ny.can_be_claimed")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            It360_1Params::load().lookup_standard_deduction(st, can_be_claimed, months)
        },
    )?;

    money(
        g,
        "ny.it360_1.l45",
        "Difference lines 43 and 44",
        "Line 43 minus Line 44",
        IT360_1_CITE,
        &["ny.it360_1.l43", "ny.it360_1.l44"],
        |c| (c.get_money("ny.it360_1.l43") - c.get_money("ny.it360_1.l44")).non_negative(),
    )?;

    money(
        g,
        "ny.it360_1.l46",
        "Dependent exemption amount",
        "From Line 42",
        IT360_1_CITE,
        &["ny.it360_1.l42"],
        |c| c.get_money("ny.it360_1.l42"),
    )?;

    money(
        g,
        "ny.it360_1.l47",
        "Part-year NYC taxable income",
        "Line 45 minus Line 46",
        IT360_1_CITE,
        &["ny.it360_1.l45", "ny.it360_1.l46"],
        |c| (c.get_money("ny.it360_1.l45") - c.get_money("ny.it360_1.l46")).non_negative(),
    )?;

    money(
        g,
        "ny.it360_1.l48",
        "Part-year NYC resident tax",
        "Tax from rate schedules on Line 47 amount",
        IT360_1_CITE,
        &["ny.it360_1.l47", "ny.filing_status", "us.filing_status"],
        |c| {
            let l47 = c.get_money("ny.it360_1.l47");
            let st = status(c);
            It360_1Params::load().compute_tax(st, l47)
        },
    )?;

    money(
        g,
        "ny.it360_1.l49",
        "NYC household credit",
        "Prorated household credit from Tables 1–3 plus accumulation credit",
        IT360_1_CITE,
        &[
            "ny.it360_1.l39",
            "ny.it360_1.accumulation_credit",
            "ny.it201.l19",
            "us.f1040.l11b",
            "ny.it201.item_h",
            "us.dependents.count",
            "ny.can_be_claimed",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let months = c.get("ny.it360_1.l39").as_integer().unwrap_or(0) as u8;
            if months == 0 {
                return Money::ZERO;
            }
            let fagi = {
                let it = c.get_money("ny.it201.l19");
                if it > Money::ZERO {
                    it
                } else {
                    c.get_money("us.f1040.l11b")
                }
            };
            let deps_count = c
                .get("ny.it201.item_h")
                .as_integer()
                .or_else(|| c.get("us.dependents.count").as_integer())
                .unwrap_or(0) as usize;
            let can_be_claimed = c.get_bool("ny.can_be_claimed")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let st = status(c);
            let hc = It360_1Params::load().lookup_household_credit(
                st,
                fagi,
                deps_count,
                months,
                can_be_claimed,
            );
            hc + c.get_money("ny.it360_1.accumulation_credit")
        },
    )?;

    money(
        g,
        "ny.it360_1.l50",
        "Line 48 minus Line 49",
        "Part-year NYC tax after household credit",
        IT360_1_CITE,
        &["ny.it360_1.l48", "ny.it360_1.l49"],
        |c| (c.get_money("ny.it360_1.l48") - c.get_money("ny.it360_1.l49")).non_negative(),
    )?;

    money(
        g,
        "ny.it360_1.l53",
        "Subtotal part-year NYC tax",
        "Sum of lines 50, 51, and 52",
        IT360_1_CITE,
        &["ny.it360_1.l50", "ny.it360_1.l51", "ny.it360_1.l52"],
        |c| {
            c.get_money("ny.it360_1.l50")
                + c.get_money("ny.it360_1.l51")
                + c.get_money("ny.it360_1.l52")
        },
    )?;

    money(
        g,
        "ny.it360_1.l55",
        "Total part-year New York City resident tax",
        "Line 53 minus Line 54",
        IT360_1_CITE,
        &["ny.it360_1.l53", "ny.it360_1.l54"],
        |c| (c.get_money("ny.it360_1.l53") - c.get_money("ny.it360_1.l54")).non_negative(),
    )?;

    // -----------------------------------------------------------------------------------------
    // Part 5: Part-Year Yonkers Resident Income Tax Surcharge (Lines 56–77)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it360_1.l56",
        "Total NYS taxes from Form IT-201 Line 46",
        "Base state tax for Yonkers surcharge allocation",
        IT360_1_CITE,
        &["ny.it201.l46"],
        |c| c.get_money("ny.it201.l46"),
    )?;

    money(
        g,
        "ny.it360_1.l57",
        "Empire State child credit",
        "Transferred from Form IT-201 Line 63",
        IT360_1_CITE,
        &["ny.it201.l63"],
        |c| c.get_money("ny.it201.l63"),
    )?;

    money(
        g,
        "ny.it360_1.l58",
        "NYS child and dependent care credit",
        "Transferred from Form IT-201 Line 64",
        IT360_1_CITE,
        &["ny.it201.l64"],
        |c| c.get_money("ny.it201.l64"),
    )?;

    money(
        g,
        "ny.it360_1.l59",
        "NYS earned income credit",
        "Transferred from Form IT-201 Line 65",
        IT360_1_CITE,
        &["ny.it201.l65"],
        |c| c.get_money("ny.it201.l65"),
    )?;

    money(
        g,
        "ny.it360_1.l60",
        "Noncustodial parent NYS EIC",
        "Transferred from Form IT-201 Line 66",
        IT360_1_CITE,
        &["ny.it201.l66"],
        |c| c.get_money("ny.it201.l66"),
    )?;

    money(
        g,
        "ny.it360_1.l61",
        "Real property tax credit",
        "Transferred from Form IT-201 Line 67",
        IT360_1_CITE,
        &["ny.it201.l67"],
        |c| c.get_money("ny.it201.l67"),
    )?;

    money(
        g,
        "ny.it360_1.l61a",
        "NYC school tax credit",
        "Form IT-201 Line 69 plus Line 69a",
        IT360_1_CITE,
        &["ny.it201.l69", "ny.it201.l69a"],
        |c| c.get_money("ny.it201.l69") + c.get_money("ny.it201.l69a"),
    )?;

    money(
        g,
        "ny.it360_1.l61.col_a",
        "Line 61a PDF widget alias",
        "Alias to Line 61a",
        IT360_1_CITE,
        &["ny.it360_1.l61a"],
        |c| c.get_money("ny.it360_1.l61a"),
    )?;

    money(
        g,
        "ny.it360_1.l62",
        "College tuition credit",
        "Transferred from Form IT-201 Line 68",
        IT360_1_CITE,
        &["ny.it201.l68"],
        |c| c.get_money("ny.it201.l68"),
    )?;

    money(
        g,
        "ny.it360_1.l63",
        "NYS refundable credits",
        "Form IT-201-ATT Line 13 less IT-119 Line 3",
        IT360_1_CITE,
        &["ny.it201att.l13", "ny.it119.l3"],
        |c| (c.get_money("ny.it201att.l13") - c.get_money("ny.it119.l3")).non_negative(),
    )?;

    money(
        g,
        "ny.it360_1.l64",
        "Total refundable credits",
        "Add lines 57 through 63",
        IT360_1_CITE,
        &[
            "ny.it360_1.l57",
            "ny.it360_1.l58",
            "ny.it360_1.l59",
            "ny.it360_1.l60",
            "ny.it360_1.l61",
            "ny.it360_1.l61a",
            "ny.it360_1.l62",
            "ny.it360_1.l63",
        ],
        |c| {
            c.get_money("ny.it360_1.l57")
                + c.get_money("ny.it360_1.l58")
                + c.get_money("ny.it360_1.l59")
                + c.get_money("ny.it360_1.l60")
                + c.get_money("ny.it360_1.l61")
                + c.get_money("ny.it360_1.l61a")
                + c.get_money("ny.it360_1.l62")
                + c.get_money("ny.it360_1.l63")
        },
    )?;

    money(
        g,
        "ny.it360_1.l65",
        "Net state tax base for Yonkers surcharge",
        "Line 56 minus Line 64",
        IT360_1_CITE,
        &["ny.it360_1.l56", "ny.it360_1.l64"],
        |c| (c.get_money("ny.it360_1.l56") - c.get_money("ny.it360_1.l64")).non_negative(),
    )?;

    // Line 73: Income percentage
    node(
        g,
        "ny.it360_1.l73",
        "Yonkers income percentage",
        "Worksheet: Line 20 Column C divided by Line 20 Column A (4 decimals)",
        IT360_1_CITE,
        &["ny.it360_1.l20.col_c", "ny.it360_1.l20.col_a"],
        |c| {
            let col_c = c.get_money("ny.it360_1.l20.col_c");
            let col_a = c.get_money("ny.it360_1.l20.col_a");
            if col_a <= Money::ZERO || col_c <= Money::ZERO {
                Value::Rate(Rate::ZERO)
            } else {
                let ratio = col_c.ratio(col_a).unwrap_or(Rate::ZERO);
                Value::Rate(ratio.clamp_unit().round_places(4))
            }
        },
    )?;

    node(
        g,
        "ny.it360_1.l73_col1",
        "Yonkers income percentage Col 1 alias",
        "Alias to Line 73",
        IT360_1_CITE,
        &["ny.it360_1.l73"],
        |c| Value::Rate(c.get("ny.it360_1.l73").as_rate().unwrap_or(Rate::ZERO)),
    )?;

    node(
        g,
        "ny.it360_1.l73.col1",
        "Yonkers income percentage Col 1 widget",
        "Alias to Line 73",
        IT360_1_CITE,
        &["ny.it360_1.l73"],
        |c| Value::Rate(c.get("ny.it360_1.l73").as_rate().unwrap_or(Rate::ZERO)),
    )?;

    money(
        g,
        "ny.it360_1.l74",
        "Allocated net NYS tax for full-year residents",
        "Line 65 multiplied by Line 73 percentage",
        IT360_1_CITE,
        &["ny.it360_1.l65", "ny.it360_1.l73"],
        |c| {
            let l65 = c.get_money("ny.it360_1.l65");
            let rate = c.get("ny.it360_1.l73").as_rate().unwrap_or(Rate::ZERO);
            l65.mul_rate_dollars(rate)
        },
    )?;

    money(
        g,
        "ny.it360_1.l75",
        "Allocated net NYS tax for part-year residents",
        "Line 72 multiplied by Line 73 percentage",
        IT360_1_CITE,
        &["ny.it360_1.l72", "ny.it360_1.l73"],
        |c| {
            let l72 = c.get_money("ny.it360_1.l72");
            let rate = c.get("ny.it360_1.l73").as_rate().unwrap_or(Rate::ZERO);
            l72.mul_rate_dollars(rate)
        },
    )?;

    node(
        g,
        "ny.it360_1.l76",
        "Yonkers resident tax rate",
        "Statutory 16.75% surcharge rate",
        IT360_1_CITE,
        &[],
        |_| Value::Rate(It360_1Params::load().yonkers_resident.rate),
    )?;

    money(
        g,
        "ny.it360_1.l77",
        "Part-year Yonkers resident income tax surcharge",
        "Line 74 (or 75) multiplied by 16.75%",
        IT360_1_CITE,
        &["ny.it360_1.l74", "ny.it360_1.l75"],
        |c| {
            let tax_base = {
                let l74 = c.get_money("ny.it360_1.l74");
                if l74 > Money::ZERO {
                    l74
                } else {
                    c.get_money("ny.it360_1.l75")
                }
            };
            let rate = It360_1Params::load().yonkers_resident.rate;
            tax_base.mul_rate_dollars(rate)
        },
    )?;

    Ok(())
}

fn register_it201att(g: &mut Graph) -> Result<(), GraphError> {
    // Header Conviction Screening
    node(
        g,
        "ny.it201att.l0.conviction.yes",
        "Line A conviction checkbox Yes",
        "Marked if convicted under Penal Law",
        IT201ATT_CITE,
        &["ny.it201att.line_a_convicted"],
        |c| Value::Bool(c.get_bool("ny.it201att.line_a_convicted")),
    )?;

    node(
        g,
        "ny.it201att.l0.conviction.no",
        "Line A conviction checkbox No",
        "Marked if not convicted under Penal Law",
        IT201ATT_CITE,
        &["ny.it201att.line_a.no", "ny.it201att.line_a_convicted"],
        |c| {
            let val =
                c.get_bool("ny.it201att.line_a.no") || !c.get_bool("ny.it201att.line_a_convicted");
            Value::Bool(val)
        },
    )?;

    // Part 1: Section A (Lines 1–2)
    money(
        g,
        "ny.it201att.l2",
        "Total other nonrefundable, non-carryover credits",
        "Line 2a plus Line 2b amounts",
        IT201ATT_CITE,
        &["ny.it201att.l2a.amount", "ny.it201att.l2b.amount"],
        |c| c.get_money("ny.it201att.l2a.amount") + c.get_money("ny.it201att.l2b.amount"),
    )?;

    // Part 1: Section B (Lines 3–7)
    let mut l6_deps = Vec::new();
    for ch in b'a'..=b'n' {
        l6_deps.push(format!("ny.it201att.l6{}.amount", ch as char));
    }
    let l6_deps_refs: Vec<&str> = l6_deps.iter().map(|s| s.as_str()).collect();

    money(
        g,
        "ny.it201att.l6",
        "Total other nonrefundable carryover credits",
        "Sum of lines 6a through 6n amounts",
        IT201ATT_CITE,
        &l6_deps_refs,
        |c| {
            let mut sum = Money::ZERO;
            for ch in b'a'..=b'n' {
                sum += c.get_money(&format!("ny.it201att.l6{}.amount", ch as char));
            }
            sum
        },
    )?;

    money(
        g,
        "ny.it201att.l7",
        "Total NYS nonrefundable credits used",
        "Sum of lines 1 through 6",
        IT201ATT_CITE,
        &[
            "ny.it201att.l7",
            "ny.it201att.l1",
            "ny.it201att.l2",
            "ny.it201att.l3",
            "ny.it201att.l4",
            "ny.it201att.l5",
            "ny.it201att.l6",
        ],
        |c| {
            let sum = c.get_money("ny.it201att.l1")
                + c.get_money("ny.it201att.l2")
                + c.get_money("ny.it201att.l3")
                + c.get_money("ny.it201att.l4")
                + c.get_money("ny.it201att.l5")
                + c.get_money("ny.it201att.l6");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l7")
            }
        },
    )?;

    // Part 1: Section C (Lines 8–10)
    money(
        g,
        "ny.it201att.l10",
        "Total other NYC nonrefundable credits used",
        "Sum of lines 8, 9, and 9a",
        IT201ATT_CITE,
        &[
            "ny.it201att.l10",
            "ny.it201att.l8",
            "ny.it201att.l9",
            "ny.it201att.l9a",
        ],
        |c| {
            let sum = c.get_money("ny.it201att.l8")
                + c.get_money("ny.it201att.l9")
                + c.get_money("ny.it201att.l9a");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l10")
            }
        },
    )?;

    // Part 1: Section D (Lines 11–18)
    let mut l12_deps = Vec::new();
    for ch in b'a'..=b'l' {
        l12_deps.push(format!("ny.it201att.l12{}.amount", ch as char));
    }
    let l12_deps_refs: Vec<&str> = l12_deps.iter().map(|s| s.as_str()).collect();

    money(
        g,
        "ny.it201att.l12",
        "Total other refundable credits line 12",
        "Sum of lines 12a through 12l amounts",
        IT201ATT_CITE,
        &l12_deps_refs,
        |c| {
            let mut sum = Money::ZERO;
            for ch in b'a'..=b'l' {
                sum += c.get_money(&format!("ny.it201att.l12{}.amount", ch as char));
            }
            sum
        },
    )?;

    money(
        g,
        "ny.it201att.l13",
        "Subtotal refundable credits page 1",
        "Line 11 plus Line 12",
        IT201ATT_CITE,
        &["ny.it201att.l11", "ny.it201att.l12"],
        |c| c.get_money("ny.it201att.l11") + c.get_money("ny.it201att.l12"),
    )?;

    money(
        g,
        "ny.it201att.l14",
        "Line 13 repeat on page 2",
        "Transferred from Line 13",
        IT201ATT_CITE,
        &["ny.it201att.l13"],
        |c| c.get_money("ny.it201att.l13"),
    )?;

    money(
        g,
        "ny.it201att.l18",
        "Total other refundable credits",
        "Sum of lines 14 through 17a",
        IT201ATT_CITE,
        &[
            "ny.it201att.l18",
            "ny.it201att.l14",
            "ny.it201att.l15",
            "ny.it201att.l16",
            "ny.it201att.l17",
            "ny.it201att.l17a",
        ],
        |c| {
            let sum = c.get_money("ny.it201att.l14")
                + c.get_money("ny.it201att.l15")
                + c.get_money("ny.it201att.l16")
                + c.get_money("ny.it201att.l17")
                + c.get_money("ny.it201att.l17a");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l18")
            }
        },
    )?;

    // Part 2: Other New York State Taxes (Lines 19–30)
    let mut l20_deps = Vec::new();
    for ch in b'a'..=b'l' {
        l20_deps.push(format!("ny.it201att.l20{}.amount", ch as char));
    }
    let l20_deps_refs: Vec<&str> = l20_deps.iter().map(|s| s.as_str()).collect();

    money(
        g,
        "ny.it201att.l20",
        "Total other New York State taxes line 20",
        "Sum of lines 20a through 20l amounts",
        IT201ATT_CITE,
        &l20_deps_refs,
        |c| {
            let mut sum = Money::ZERO;
            for ch in b'a'..=b'l' {
                sum += c.get_money(&format!("ny.it201att.l20{}.amount", ch as char));
            }
            sum
        },
    )?;

    money(
        g,
        "ny.it201att.l21",
        "Add lines 19 and 20",
        "Line 19 plus Line 20",
        IT201ATT_CITE,
        &["ny.it201att.l21", "ny.it201att.l19", "ny.it201att.l20"],
        |c| {
            let sum = c.get_money("ny.it201att.l19") + c.get_money("ny.it201att.l20");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l21")
            }
        },
    )?;

    money(
        g,
        "ny.it201att.l22",
        "Line 22 limitation worksheet amount",
        "Form IT-201 Line 43 if line 40 <= line 39, else Line 22 worksheet",
        IT201ATT_CITE,
        &[
            "ny.it201.l40",
            "ny.it201.l39",
            "ny.it201.l43",
            "ny.it201.l41",
            "ny.it201.l42",
        ],
        |c| {
            let l40 = c.get_money("ny.it201.l40");
            let l39 = c.get_money("ny.it201.l39");
            if l40 <= l39 {
                c.get_money("ny.it201.l43")
            } else {
                l39 + c.get_money("ny.it201.l41") + c.get_money("ny.it201.l42")
            }
        },
    )?;

    money(
        g,
        "ny.it201att.l23",
        "Form IT-201 Line 39 amount",
        "Line 39 tax",
        IT201ATT_CITE,
        &["ny.it201.l39"],
        |c| c.get_money("ny.it201.l39"),
    )?;

    money(
        g,
        "ny.it201att.l24",
        "Subtract line 23 from line 22",
        "max(0, Line 22 - Line 23)",
        IT201ATT_CITE,
        &["ny.it201att.l22", "ny.it201att.l23"],
        |c| (c.get_money("ny.it201att.l22") - c.get_money("ny.it201att.l23")).non_negative(),
    )?;

    money(
        g,
        "ny.it201att.l25",
        "Subtract line 24 from line 21",
        "max(0, Line 21 - Line 24)",
        IT201ATT_CITE,
        &["ny.it201att.l21", "ny.it201att.l24"],
        |c| (c.get_money("ny.it201att.l21") - c.get_money("ny.it201att.l24")).non_negative(),
    )?;

    money(
        g,
        "ny.it201att.l28",
        "Line 26 minus Line 27",
        "max(0, Line 26 - Line 27)",
        IT201ATT_CITE,
        &["ny.it201att.l26", "ny.it201att.l27"],
        |c| (c.get_money("ny.it201att.l26") - c.get_money("ny.it201att.l27")).non_negative(),
    )?;

    money(
        g,
        "ny.it201att.l30",
        "Net other New York State taxes",
        "Line 25 plus Line 28",
        IT201ATT_CITE,
        &["ny.it201att.l30", "ny.it201att.l25", "ny.it201att.l28"],
        |c| {
            let sum = c.get_money("ny.it201att.l25") + c.get_money("ny.it201att.l28");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l30")
            }
        },
    )?;

    // Part 3: Other New York City Taxes (Lines 31–34)
    money(
        g,
        "ny.it201att.l34",
        "Total other New York City taxes",
        "Line 32 plus Line 33",
        IT201ATT_CITE,
        &["ny.it201att.l34", "ny.it201att.l32", "ny.it201att.l33"],
        |c| {
            let sum = c.get_money("ny.it201att.l32") + c.get_money("ny.it201att.l33");
            if sum > Money::ZERO {
                sum
            } else {
                c.get_money("ny.it201att.l34")
            }
        },
    )?;

    Ok(())
}

fn register_it201_transfers(g: &mut Graph) -> Result<(), GraphError> {
    // Form IT-201 Line 42: Other NYS nonrefundable credits (from Form IT-201-ATT Line 7)
    money(
        g,
        "ny.it201.l42",
        "Other NYS nonrefundable credits",
        "Form IT-201-ATT line 7 or ny.other_nonrefundable_credits_it201att",
        IT201ATT_CITE,
        &["ny.it201att.l7", "ny.other_nonrefundable_credits_it201att"],
        |c| {
            let l7 = c.get_money("ny.it201att.l7");
            if l7 > Money::ZERO {
                l7
            } else {
                c.get_money("ny.other_nonrefundable_credits_it201att")
            }
        },
    )?;

    // Form IT-201 Line 45: Net other NYS taxes (from Form IT-201-ATT Line 30)
    money(
        g,
        "ny.it201.l45",
        "Net other New York State taxes",
        "Form IT-201-ATT line 30 or ny.net_other_nys_taxes_it201att",
        IT201ATT_CITE,
        &[
            "ny.it201att.l30",
            "ny.net_other_nys_taxes_it201att",
            "ny.other_nys_taxes_it201att",
        ],
        |c| {
            let l30 = c.get_money("ny.it201att.l30");
            if l30 > Money::ZERO {
                l30
            } else {
                let net = c.get_money("ny.net_other_nys_taxes_it201att");
                if net > Money::ZERO {
                    net
                } else {
                    c.get_money("ny.other_nys_taxes_it201att")
                }
            }
        },
    )?;

    // Form IT-201 Line 50: Part-year NYC resident tax (from Form IT-360.1 Line 55)
    money(
        g,
        "ny.it201.l50",
        "Part-year NYC resident tax",
        "Form IT-360.1 line 55 or ny.nyc.part_year_tax_it360_1",
        IT360_1_CITE,
        &["ny.it360_1.l55", "ny.nyc.part_year_tax_it360_1"],
        |c| {
            let l55 = c.get_money("ny.it360_1.l55");
            if l55 > Money::ZERO {
                l55
            } else {
                c.get_money("ny.nyc.part_year_tax_it360_1")
            }
        },
    )?;

    // Form IT-201 Line 51: Other NYC taxes (from Form IT-201-ATT Line 34)
    money(
        g,
        "ny.it201.l51",
        "Other New York City taxes",
        "Form IT-201-ATT line 34 or ny.nyc.other_taxes_it201att",
        IT201ATT_CITE,
        &["ny.it201att.l34", "ny.nyc.other_taxes_it201att"],
        |c| {
            let l34 = c.get_money("ny.it201att.l34");
            if l34 > Money::ZERO {
                l34
            } else {
                c.get_money("ny.nyc.other_taxes_it201att")
            }
        },
    )?;

    // Form IT-201 Line 53: NYC nonrefundable credits (from Form IT-201-ATT Line 10)
    money(
        g,
        "ny.it201.l53",
        "NYC nonrefundable credits",
        "Form IT-201-ATT line 10 or ny.nyc.nonrefundable_credits_it201att",
        IT201ATT_CITE,
        &["ny.it201att.l10", "ny.nyc.nonrefundable_credits_it201att"],
        |c| {
            let l10 = c.get_money("ny.it201att.l10");
            if l10 > Money::ZERO {
                l10
            } else {
                c.get_money("ny.nyc.nonrefundable_credits_it201att")
            }
        },
    )?;

    // Form IT-201 Line 57: Part-year Yonkers resident surcharge (from Form IT-360.1 Line 77)
    money(
        g,
        "ny.it201.l57",
        "Part-year Yonkers resident surcharge",
        "Form IT-360.1 line 77 or ny.yonkers.part_year_surcharge_it360_1",
        IT360_1_CITE,
        &["ny.it360_1.l77", "ny.yonkers.part_year_surcharge_it360_1"],
        |c| {
            let l77 = c.get_money("ny.it360_1.l77");
            if l77 > Money::ZERO {
                l77
            } else {
                c.get_money("ny.yonkers.part_year_surcharge_it360_1")
            }
        },
    )?;

    // Form IT-201 Line 71: Other refundable credits (from Form IT-201-ATT Line 18)
    money(
        g,
        "ny.it201.l71",
        "Other refundable credits",
        "Form IT-201-ATT line 18 or ny.other_refundable_credits_it201att",
        IT201ATT_CITE,
        &[
            "ny.it201att.l18",
            "ny.it201att.l13",
            "ny.other_refundable_credits_it201att",
        ],
        |c| {
            let l18 = c.get_money("ny.it201att.l18");
            if l18 > Money::ZERO {
                l18
            } else {
                let l13 = c.get_money("ny.it201att.l13");
                if l13 > Money::ZERO {
                    l13
                } else {
                    c.get_money("ny.other_refundable_credits_it201att")
                }
            }
        },
    )?;

    Ok(())
}
