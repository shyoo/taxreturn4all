//! New York State itemized deductions (Form IT-196) rules for tax year 2025 (NY-4 increment).
//!
//! Specification: `research/specs/2025/ny/it196-it225.md`
//! Scenarios: `research/NY4-ITEMIZED-MODS-SCENARIOS-2025.md` (`NM1`–`NM3`)

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

const IT201_DED: &str = "Form IT-201 line 34; IT-201-I (2025) p. 11; IT-196-I (2025) p. 21";

pub const ITEMIZED_PARAMS_TOML: &str = include_str!("../itemized_params.toml");

fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FloorsParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub medical_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub misc_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeaseParams {
    pub source: String,
    pub fagi_check_threshold: Money,
    pub single: Money,
    pub mfj: Money,
    pub mfs: Money,
    pub hoh: Money,
    pub qss: Money,
    #[serde(deserialize_with = "percent")]
    pub cap_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub excess_rate: Rate,
}

impl PeaseParams {
    pub fn threshold_for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single => self.single,
            FilingStatus::Mfj => self.mfj,
            FilingStatus::Mfs => self.mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Qss => self.qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line46Params {
    pub source: String,
    pub single_mfs: Money,
    pub hoh: Money,
    pub mfj_qss: Money,
    pub phase_in_window: Money,
    #[serde(deserialize_with = "percent")]
    pub max_worksheet_3_rate: Rate,
    pub worksheet_4_start: Money,
    pub worksheet_4_end: Money,
    pub flat_cap_limit: Money,
    #[serde(deserialize_with = "percent")]
    pub flat_cap_rate: Rate,
}

impl Line46Params {
    pub fn base_for_status(&self, status: FilingStatus) -> Money {
        match status {
            FilingStatus::Single | FilingStatus::Mfs => self.single_mfs,
            FilingStatus::Hoh => self.hoh,
            FilingStatus::Mfj | FilingStatus::Qss => self.mfj_qss,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line47MillionaireParams {
    pub source: String,
    pub tier1_threshold: Money,
    pub tier2_threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub tier1_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub tier2_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemizedParams {
    pub floors: FloorsParams,
    pub pease: PeaseParams,
    pub line_46_adjustment: Line46Params,
    pub line_47_millionaire: Line47MillionaireParams,
}

impl ItemizedParams {
    pub fn load() -> &'static ItemizedParams {
        static PARAMS: OnceLock<ItemizedParams> = OnceLock::new();
        PARAMS.get_or_init(|| {
            toml::from_str(ITEMIZED_PARAMS_TOML).expect("valid itemized_params.toml")
        })
    }
}

pub(crate) fn uses_itemized_deduction(c: &EvalContext, emit_diag: bool) -> bool {
    let std_ded = crate::Params::load().standard_deduction.for_status(
        status(c),
        c.get_bool("us.taxpayer.can_be_claimed_as_dependent"),
    );
    let item_ded = c.get_money("ny.it196.l49");
    let is_mfs = status(c) == FilingStatus::Mfs;
    let spouse_itemizes = c.get_bool("ny.mfs_spouse_itemizes");
    let choice = c.get_str("ny.deduction_choice");

    if choice == Some("standard") {
        if is_mfs && spouse_itemizes {
            if emit_diag {
                c.emit_error(
                    "Married Filing Separately taxpayers must itemize if their spouse itemizes",
                    vec![
                        "ny.deduction_choice".into(),
                        "ny.mfs_spouse_itemizes".into(),
                    ],
                    Some("Form IT-201-I (2025) p. 11; Form IT-196-I (2025) p. 21".into()),
                );
            }
            true
        } else {
            false
        }
    } else {
        (choice == Some("itemized")
            && (item_ded > Money::ZERO || c.get_money("ny.it196.l40") > Money::ZERO))
            || (is_mfs && spouse_itemizes)
            || item_ded > std_ded
    }
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Page 1: Medical, Taxes, Interest, and Gifts to Charity (Lines 1 through 19)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l2",
        "Form IT-196 line 2 federal AGI",
        "ny.it201.l19",
        "Form IT-196 line 2; IT-196-I (2025) p. 2",
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.l3",
        "Form IT-196 line 3 10% of line 2",
        "round_half_up(ny.it196.l2 * 0.10)",
        "Form IT-196 line 3; IT-196-I (2025) p. 2",
        &["ny.it196.l2"],
        |c| {
            let params = ItemizedParams::load();
            c.get_money("ny.it196.l2")
                .mul_rate_dollars(params.floors.medical_rate)
        },
    )?;

    money(
        g,
        "ny.it196.l4",
        "Form IT-196 line 4 subtract line 3 from line 1",
        "max(0, ny.it196.l1 - ny.it196.l3)",
        "Form IT-196 line 4; IT-196-I (2025) p. 2",
        &["ny.it196.l1", "ny.it196.l3"],
        |c| {
            let l1 = c.get_money("ny.it196.l1");
            let l3 = c.get_money("ny.it196.l3");
            (l1 - l3).non_negative()
        },
    )?;

    node(
        g,
        "ny.it196.l5.box_5a",
        "Form IT-196 line 5 box 5a income taxes marked",
        "True if state and local income taxes claimed",
        "Form IT-196 line 5; IT-196-I (2025) p. 2",
        &["ny.it196.l5.tax_type", "ny.it196.l5"],
        |c| {
            let tax_type = c.get_str("ny.it196.l5.tax_type");
            let is_sales = tax_type == Some("sales_tax");
            let is_income = tax_type == Some("income_tax")
                || (!is_sales && c.get_money("ny.it196.l5") > Money::ZERO);
            Value::Bool(is_income)
        },
    )?;

    node(
        g,
        "ny.it196.l5.box_5b",
        "Form IT-196 line 5 box 5b general sales tax marked",
        "True if general sales tax claimed",
        "Form IT-196 line 5; IT-196-I (2025) p. 2",
        &["ny.it196.l5.tax_type"],
        |c| {
            let tax_type = c.get_str("ny.it196.l5.tax_type");
            let is_sales = tax_type == Some("sales_tax");
            Value::Bool(is_sales)
        },
    )?;

    money(
        g,
        "ny.it196.l8",
        "Form IT-196 line 8 other taxes",
        "ny.it196.l8.foreign_re_taxes + ny.it196.l8.foreign_income_taxes + ny.it196.l8.other_taxes + ny.it196.l8.input",
        "Form IT-196 line 8; IT-196-I (2025) p. 2",
        &[
            "ny.it196.l8.foreign_re_taxes",
            "ny.it196.l8.foreign_income_taxes",
            "ny.it196.l8.other_taxes",
            "ny.it196.l8.input",
        ],
        |c| {
            c.get_money("ny.it196.l8.foreign_re_taxes")
                + c.get_money("ny.it196.l8.foreign_income_taxes")
                + c.get_money("ny.it196.l8.other_taxes")
                + c.get_money("ny.it196.l8.input")
        },
    )?;

    money(
        g,
        "ny.it196.l9",
        "Form IT-196 line 9 add lines 5 through 8",
        "ny.it196.l5 + ny.it196.l6 + ny.it196.l7 + ny.it196.l8",
        "Form IT-196 line 9; IT-196-I (2025) p. 2",
        &["ny.it196.l5", "ny.it196.l6", "ny.it196.l7", "ny.it196.l8"],
        |c| {
            c.get_money("ny.it196.l5")
                + c.get_money("ny.it196.l6")
                + c.get_money("ny.it196.l7")
                + c.get_money("ny.it196.l8")
        },
    )?;

    money(
        g,
        "ny.it196.l15",
        "Form IT-196 line 15 add lines 10 through 14",
        "ny.it196.l10 + ny.it196.l11 + ny.it196.l12 + ny.it196.l14",
        "Form IT-196 line 15; IT-196-I (2025) p. 3",
        &[
            "ny.it196.l10",
            "ny.it196.l11",
            "ny.it196.l12",
            "ny.it196.l14",
        ],
        |c| {
            c.get_money("ny.it196.l10")
                + c.get_money("ny.it196.l11")
                + c.get_money("ny.it196.l12")
                + c.get_money("ny.it196.l14")
        },
    )?;

    money(
        g,
        "ny.it196.l19",
        "Form IT-196 line 19 add lines 16, 17, and 18",
        "ny.it196.l16 + ny.it196.l17 + ny.it196.l18",
        "Form IT-196 line 19; IT-196-I (2025) p. 3",
        &["ny.it196.l16", "ny.it196.l17", "ny.it196.l18"],
        |c| c.get_money("ny.it196.l16") + c.get_money("ny.it196.l17") + c.get_money("ny.it196.l18"),
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 2: Casualty Losses, Job & Miscellaneous Deductions (Lines 20 through 40)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l25",
        "Form IT-196 line 25 add lines 21 through 24",
        "ny.it196.l21 + ny.it196.l22 + ny.it196.l23 + ny.it196.l24",
        "Form IT-196 line 25; IT-196-I (2025) p. 16",
        &[
            "ny.it196.l21",
            "ny.it196.l22",
            "ny.it196.l23",
            "ny.it196.l24",
        ],
        |c| {
            c.get_money("ny.it196.l21")
                + c.get_money("ny.it196.l22")
                + c.get_money("ny.it196.l23")
                + c.get_money("ny.it196.l24")
        },
    )?;

    money(
        g,
        "ny.it196.l26",
        "Form IT-196 line 26 federal AGI",
        "ny.it201.l19",
        "Form IT-196 line 26; IT-196-I (2025) p. 16",
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.l27",
        "Form IT-196 line 27 multiply line 26 by 2%",
        "round_half_up(ny.it196.l26 * 0.02)",
        "Form IT-196 line 27; IT-196-I (2025) p. 16",
        &["ny.it196.l26"],
        |c| {
            let params = ItemizedParams::load();
            c.get_money("ny.it196.l26")
                .mul_rate_dollars(params.floors.misc_rate)
        },
    )?;

    money(
        g,
        "ny.it196.l28",
        "Form IT-196 line 28 subtract line 27 from line 25",
        "max(0, ny.it196.l25 - ny.it196.l27)",
        "Form IT-196 line 28; IT-196-I (2025) p. 16",
        &["ny.it196.l25", "ny.it196.l27"],
        |c| {
            let l25 = c.get_money("ny.it196.l25");
            let l27 = c.get_money("ny.it196.l27");
            (l25 - l27).non_negative()
        },
    )?;

    money(
        g,
        "ny.it196.l39",
        "Form IT-196 line 39 add lines 29 through 38",
        "sum(ny.it196.l29..l38)",
        "Form IT-196 line 39; IT-196-I (2025) p. 18",
        &[
            "ny.it196.l29",
            "ny.it196.l30",
            "ny.it196.l31",
            "ny.it196.l32",
            "ny.it196.l33",
            "ny.it196.l34",
            "ny.it196.l35",
            "ny.it196.l36",
            "ny.it196.l37",
            "ny.it196.l38",
        ],
        |c| {
            c.get_money("ny.it196.l29")
                + c.get_money("ny.it196.l30")
                + c.get_money("ny.it196.l31")
                + c.get_money("ny.it196.l32")
                + c.get_money("ny.it196.l33")
                + c.get_money("ny.it196.l34")
                + c.get_money("ny.it196.l35")
                + c.get_money("ny.it196.l36")
                + c.get_money("ny.it196.l37")
                + c.get_money("ny.it196.l38")
        },
    )?;

    node(
        g,
        "ny.it196.fagi_over_204400",
        "Form IT-196 federal AGI over $204,400",
        "ny.it201.l19 > 204400",
        "Form IT-196 p. 2; IT-196-I (2025) p. 18",
        &["ny.it201.l19"],
        |c| {
            let params = ItemizedParams::load();
            Value::Bool(c.get_money("ny.it201.l19") > params.pease.fagi_check_threshold)
        },
    )?;

    node(
        g,
        "ny.it196.l0.fagi_over_204400.yes",
        "Form IT-196 federal AGI over $204,400 marked Yes",
        "ny.it196.fagi_over_204400",
        "Form IT-196 p. 2; IT-196-I (2025) p. 18",
        &["ny.it196.fagi_over_204400"],
        |c| Value::Bool(c.get_bool("ny.it196.fagi_over_204400")),
    )?;

    node(
        g,
        "ny.it196.l0.fagi_over_204400.no",
        "Form IT-196 federal AGI over $204,400 marked No",
        "!ny.it196.fagi_over_204400",
        "Form IT-196 p. 2; IT-196-I (2025) p. 18",
        &["ny.it196.fagi_over_204400"],
        |c| Value::Bool(!c.get_bool("ny.it196.fagi_over_204400")),
    )?;

    // -----------------------------------------------------------------------------------------
    // Line 40 Total Itemized Deductions Worksheet (Pease Limitation)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.ws_l40.l1",
        "Form IT-196 line 40 worksheet line 1 sum of itemized deductions",
        "l4 + l9 + l15 + l19 + l20 + l28 + l39",
        "IT-196-I (2025) p. 18",
        &[
            "ny.it196.l4",
            "ny.it196.l9",
            "ny.it196.l15",
            "ny.it196.l19",
            "ny.it196.l20",
            "ny.it196.l28",
            "ny.it196.l39",
        ],
        |c| {
            c.get_money("ny.it196.l4")
                + c.get_money("ny.it196.l9")
                + c.get_money("ny.it196.l15")
                + c.get_money("ny.it196.l19")
                + c.get_money("ny.it196.l20")
                + c.get_money("ny.it196.l28")
                + c.get_money("ny.it196.l39")
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l2",
        "Form IT-196 line 40 worksheet line 2 protected deductions",
        "l4 + l14 + l16a + l20 + l29 + l30 + l37",
        "IT-196-I (2025) p. 18",
        &[
            "ny.it196.l4",
            "ny.it196.l14",
            "ny.it196.l16a",
            "ny.it196.l20",
            "ny.it196.l29",
            "ny.it196.l30",
            "ny.it196.l37",
        ],
        |c| {
            c.get_money("ny.it196.l4")
                + c.get_money("ny.it196.l14")
                + c.get_money("ny.it196.l16a")
                + c.get_money("ny.it196.l20")
                + c.get_money("ny.it196.l29")
                + c.get_money("ny.it196.l30")
                + c.get_money("ny.it196.l37")
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l3",
        "Form IT-196 line 40 worksheet line 3 amount subject to limitation",
        "max(0, ws_l40.l1 - ws_l40.l2)",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l1", "ny.it196.ws_l40.l2"],
        |c| (c.get_money("ny.it196.ws_l40.l1") - c.get_money("ny.it196.ws_l40.l2")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l4",
        "Form IT-196 line 40 worksheet line 4 80% of line 3",
        "round_half_up(ws_l40.l3 * 0.80)",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l3"],
        |c| {
            let params = ItemizedParams::load();
            c.get_money("ny.it196.ws_l40.l3")
                .mul_rate_dollars(params.pease.cap_rate)
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l5",
        "Form IT-196 line 40 worksheet line 5 federal AGI",
        "ny.it201.l19",
        "IT-196-I (2025) p. 18",
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l6",
        "Form IT-196 line 40 worksheet line 6 filing status threshold",
        "threshold for status",
        "IT-196-I (2025) p. 18",
        &["ny.filing_status", "us.filing_status"],
        |c| {
            let params = ItemizedParams::load();
            params.pease.threshold_for_status(status(c))
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l7",
        "Form IT-196 line 40 worksheet line 7 excess of line 5 over line 6",
        "max(0, ws_l40.l5 - ws_l40.l6)",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l5", "ny.it196.ws_l40.l6"],
        |c| (c.get_money("ny.it196.ws_l40.l5") - c.get_money("ny.it196.ws_l40.l6")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l8",
        "Form IT-196 line 40 worksheet line 8 3% of line 7",
        "round_half_up(ws_l40.l7 * 0.03)",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l7"],
        |c| {
            let params = ItemizedParams::load();
            c.get_money("ny.it196.ws_l40.l7")
                .mul_rate_dollars(params.pease.excess_rate)
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l9",
        "Form IT-196 line 40 worksheet line 9 limitation amount",
        "min(ws_l40.l4, ws_l40.l8)",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l4", "ny.it196.ws_l40.l8"],
        |c| {
            std::cmp::min(
                c.get_money("ny.it196.ws_l40.l4"),
                c.get_money("ny.it196.ws_l40.l8"),
            )
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l10",
        "Form IT-196 line 40 worksheet line 10 total itemized deductions",
        "ws_l40.l1 - ws_l40.l9",
        "IT-196-I (2025) p. 18",
        &["ny.it196.ws_l40.l1", "ny.it196.ws_l40.l9"],
        |c| (c.get_money("ny.it196.ws_l40.l1") - c.get_money("ny.it196.ws_l40.l9")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.l40",
        "Form IT-196 line 40 total itemized deductions",
        "total itemized deductions subject to Pease limitation",
        "Form IT-196 line 40; IT-196-I (2025) p. 18",
        &[
            "ny.it196.ws_l40.l1",
            "ny.it196.ws_l40.l3",
            "ny.it196.ws_l40.l5",
            "ny.it196.ws_l40.l6",
            "ny.it196.ws_l40.l7",
            "ny.it196.ws_l40.l10",
        ],
        |c| {
            let fagi = c.get_money("ny.it196.ws_l40.l5");
            let threshold = c.get_money("ny.it196.ws_l40.l6");
            let l1 = c.get_money("ny.it196.ws_l40.l1");
            let l3 = c.get_money("ny.it196.ws_l40.l3");
            let l7 = c.get_money("ny.it196.ws_l40.l7");
            if fagi <= threshold || l3 == Money::ZERO || l7 == Money::ZERO {
                l1
            } else {
                c.get_money("ny.it196.ws_l40.l10")
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Page 3: Adjustments, Phaseouts, and Final Deductions (Lines 41 through 49)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l41",
        "Form IT-196 line 41 subtraction adjustments",
        "subtraction adjustments A through F with Worksheet 2 proration if FAGI > threshold",
        "Form IT-196 line 41; IT-196-I (2025) pp. 19–20",
        &[
            "ny.it201.l19",
            "ny.filing_status",
            "us.filing_status",
            "ny.it196.ws_l40.l3",
            "ny.it196.ws_l40.l9",
            "ny.it196.l5",
            "ny.it196.l8.foreign_income_taxes",
            "ny.it196.sub.b",
            "ny.it196.sub.c",
            "ny.it196.sub.d",
            "ny.it196.sub.e",
            "ny.it196.sub.f_ltc_premiums",
        ],
        |c| {
            let params = ItemizedParams::load();
            let fagi = c.get_money("ny.it201.l19");
            let threshold = params.pease.threshold_for_status(status(c));
            let ws_l9 = c.get_money("ny.it196.ws_l40.l9");
            let ws_l3 = c.get_money("ny.it196.ws_l40.l3");

            let sub_a =
                c.get_money("ny.it196.l5") + c.get_money("ny.it196.l8.foreign_income_taxes");
            let sub_b = c.get_money("ny.it196.sub.b");
            let sub_c = c.get_money("ny.it196.sub.c");
            let sub_d = c.get_money("ny.it196.sub.d");
            let sub_e = c.get_money("ny.it196.sub.e");
            let sub_f = c.get_money("ny.it196.sub.f_ltc_premiums");

            if fagi > threshold && ws_l9 > Money::ZERO && ws_l3 > Money::ZERO {
                let ratio = ws_l9.ratio(ws_l3).unwrap_or(Rate::ZERO).round_places(4);
                let line6 = sub_a + sub_b + sub_c + sub_e;
                let line7 = line6.mul_rate_dollars(ratio);
                let line8 = (line6 - line7).non_negative();
                line8 + sub_d + sub_f
            } else {
                sub_a + sub_b + sub_c + sub_d + sub_e + sub_f
            }
        },
    )?;

    money(
        g,
        "ny.it196.l42",
        "Form IT-196 line 42 subtract line 41 from line 40",
        "max(0, ny.it196.l40 - ny.it196.l41)",
        "Form IT-196 line 42; IT-196-I (2025) p. 19",
        &["ny.it196.l40", "ny.it196.l41"],
        |c| (c.get_money("ny.it196.l40") - c.get_money("ny.it196.l41")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.l43",
        "Form IT-196 line 43 college tuition (IT-203 only)",
        "$0 for IT-201 filers",
        "Form IT-196 line 43; IT-196-I (2025) p. 19",
        &[],
        |_| Money::ZERO,
    )?;

    money(
        g,
        "ny.it196.l44",
        "Form IT-196 line 44 addition adjustments",
        "additions H, I, J, and Addition K disallowed union dues addback",
        "Form IT-196 line 44; IT-196-I (2025) p. 20",
        &[
            "ny.it196.union_dues",
            "ny.it196.l25",
            "ny.it196.l28",
            "ny.it196.add.h",
            "ny.it196.add.i",
            "ny.it196.add.j",
        ],
        |c| {
            let union_dues = c.get_money("ny.it196.union_dues");
            let l25 = c.get_money("ny.it196.l25");
            let l28 = c.get_money("ny.it196.l28");
            let add_k = if union_dues == Money::ZERO || l25 == Money::ZERO {
                Money::ZERO
            } else if l28 == Money::ZERO {
                union_dues
            } else {
                let allowed_ratio = l28.ratio(l25).unwrap_or(Rate::ZERO).round_places(4);
                let disallowed_num =
                    (allowed_ratio.denominator() - allowed_ratio.numerator()).max(0);
                let disallowed_ratio = Rate::new(disallowed_num, allowed_ratio.denominator());
                union_dues.mul_rate_dollars(disallowed_ratio)
            };
            let add_h = c.get_money("ny.it196.add.h");
            let add_i = c.get_money("ny.it196.add.i");
            let add_j = c.get_money("ny.it196.add.j");
            add_h + add_i + add_j + add_k
        },
    )?;

    money(
        g,
        "ny.it196.l45",
        "Form IT-196 line 45 add lines 42, 43, and 44",
        "ny.it196.l42 + ny.it196.l43 + ny.it196.l44",
        "Form IT-196 line 45; IT-196-I (2025) p. 20",
        &["ny.it196.l42", "ny.it196.l43", "ny.it196.l44"],
        |c| c.get_money("ny.it196.l42") + c.get_money("ny.it196.l43") + c.get_money("ny.it196.l44"),
    )?;

    money(
        g,
        "ny.it196.l46",
        "Form IT-196 line 46 itemized deduction adjustment",
        "Worksheet 3 or Worksheet 4 or flat 50%",
        "Form IT-196 line 46; IT-196-I (2025) pp. 20–21",
        &[
            "ny.it201.l33",
            "ny.it196.l45",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let params = ItemizedParams::load();
            let nyagi = c.get_money("ny.it201.l33");
            let l45 = c.get_money("ny.it196.l45");
            let p46 = &params.line_46_adjustment;

            if nyagi <= p46.single_mfs || nyagi > p46.flat_cap_limit {
                Money::ZERO
            } else if nyagi <= p46.worksheet_4_start {
                let base = p46.base_for_status(status(c));
                if nyagi <= base {
                    Money::ZERO
                } else {
                    let excess = nyagi - base;
                    let phase_in = std::cmp::min(excess, p46.phase_in_window);
                    let factor = phase_in
                        .ratio(p46.phase_in_window)
                        .unwrap_or(Rate::ZERO)
                        .round_places(4);
                    let rate_25_of_l45 = l45.mul_rate_dollars(p46.max_worksheet_3_rate);
                    rate_25_of_l45.mul_rate_dollars(factor)
                }
            } else if nyagi <= p46.worksheet_4_end {
                let excess = std::cmp::min(nyagi - p46.worksheet_4_start, p46.phase_in_window);
                let factor = excess
                    .ratio(p46.phase_in_window)
                    .unwrap_or(Rate::ZERO)
                    .round_places(4);
                let rate_25_of_l45 = l45.mul_rate_dollars(p46.max_worksheet_3_rate);
                let additional_reduction = rate_25_of_l45.mul_rate_dollars(factor);
                rate_25_of_l45 + additional_reduction
            } else {
                l45.mul_rate_dollars(p46.flat_cap_rate)
            }
        },
    )?;

    money(
        g,
        "ny.it196.l47",
        "Form IT-196 line 47 itemized deduction after adjustment",
        "itemized deduction after statutory adjustments and millionaire limitation",
        "Form IT-196 line 47; IT-196-I (2025) p. 21",
        &[
            "ny.it201.l33",
            "ny.it196.l19",
            "ny.it196.l45",
            "ny.it196.l46",
        ],
        |c| {
            let params = ItemizedParams::load();
            let nyagi = c.get_money("ny.it201.l33");
            let p46 = &params.line_46_adjustment;
            let p47 = &params.line_47_millionaire;
            let l45 = c.get_money("ny.it196.l45");
            let l46 = c.get_money("ny.it196.l46");
            let l19 = c.get_money("ny.it196.l19");

            if nyagi <= p46.single_mfs {
                l45
            } else if nyagi <= p47.tier1_threshold {
                (l45 - l46).non_negative()
            } else if nyagi <= p47.tier2_threshold {
                l19.mul_rate_dollars(p47.tier1_rate)
            } else {
                l19.mul_rate_dollars(p47.tier2_rate)
            }
        },
    )?;

    money(
        g,
        "ny.it196.l49",
        "Form IT-196 line 49 New York State itemized deduction",
        "ny.it196.l47 + ny.it196.l48",
        "Form IT-196 line 49; IT-196-I (2025) p. 21",
        &["ny.it196.l47", "ny.it196.l48"],
        |c| c.get_money("ny.it196.l47") + c.get_money("ny.it196.l48"),
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Line 34 overrides (Section 5.2)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l34",
        "Deduction amount",
        "Larger of standard or itemized deduction, subject to MFS rule and deduction choice",
        IT201_DED,
        &[
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.it196.l40",
            "ny.it196.l49",
        ],
        |c| {
            if uses_itemized_deduction(c, true) {
                c.get_money("ny.it196.l49")
            } else {
                let is_dep = c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
                crate::Params::load()
                    .standard_deduction
                    .for_status(status(c), is_dep)
            }
        },
    )?;

    node(
        g,
        "ny.it201.l34.standard",
        "Standard deduction marked",
        "True if standard deduction claimed",
        IT201_DED,
        &[
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.it196.l40",
            "ny.it196.l49",
        ],
        |c| Value::Bool(!uses_itemized_deduction(c, false)),
    )?;

    node(
        g,
        "ny.it201.l34.itemized",
        "Itemized deduction marked",
        "True if itemized deduction claimed",
        IT201_DED,
        &[
            "ny.filing_status",
            "us.filing_status",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.it196.l40",
            "ny.it196.l49",
        ],
        |c| Value::Bool(uses_itemized_deduction(c, false)),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn itemized_params_load_and_deny_unknown_fields() {
        let params = ItemizedParams::load();
        assert_eq!(params.floors.source, "nys.it196i.2025");
        assert_eq!(params.pease.single, Money::from_dollars(340_700));
        assert_eq!(params.pease.mfj, Money::from_dollars(408_850));
        assert_eq!(params.pease.mfs, Money::from_dollars(204_400));
        assert_eq!(params.pease.hoh, Money::from_dollars(374_800));
        assert_eq!(params.pease.qss, Money::from_dollars(408_850));
        assert_eq!(
            params.pease.fagi_check_threshold,
            Money::from_dollars(204_400)
        );
        assert_eq!(
            params.line_46_adjustment.single_mfs,
            Money::from_dollars(100_000)
        );
        assert_eq!(
            params.line_46_adjustment.worksheet_4_start,
            Money::from_dollars(475_000)
        );
        assert_eq!(
            params.line_47_millionaire.tier1_threshold,
            Money::from_dollars(1_000_000)
        );
        assert_eq!(
            params.line_47_millionaire.tier2_threshold,
            Money::from_dollars(10_000_000)
        );

        let bad_toml = r#"
            source = "nys.it196i.2025"
            unexpected_field = 42
        "#;
        let res: Result<FloorsParams, _> = toml::from_str(bad_toml);
        assert!(res.is_err(), "unknown field should be rejected");
    }
}
