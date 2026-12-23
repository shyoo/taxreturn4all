//! Yonkers resident income tax surcharge, Form Y-203 nonresident earnings tax,
//! and MCTMT rules for tax year 2025 (NY-5A increment).
//!
//! Specifications: `research/specs/2025/ny/ny5-yonkers-mctmt-it112r.md`
//! Scenarios: `research/NY5-SCENARIOS-2025.md` (`NY5-1`, `NY5-2`, `NY5-3`)

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

const IT201_YONKERS_D2: &str = "Form IT-201 Item D2; IT-201-I (2025) p.5";
const IT201_YONKERS_SURCHARGE: &str =
    "Form IT-201 line 55; IT-201-I (2025) pp.17–18; Tax Law Article 30-A";
const IT201_YONKERS_WITHHOLDING: &str = "Form IT-201 line 74; IT-201-I (2025) p.21";
const Y203_NONRESIDENT: &str =
    "Form IT-201 line 56; Form Y-203 (2025); Y-203-I (2025) pp.1–4; Tax Law Article 30-B";
const IT201_MCTMT: &str = "Form IT-201 lines 54a–54e; IT-201-I (2025) pp.15–17; Tax Law Article 23";

pub const YONKERS_MCTMT_PARAMS_TOML: &str = include_str!("../yonkers_mctmt_params.toml");

fn percent<'de, D: Deserializer<'de>>(d: D) -> Result<Rate, D::Error> {
    let s = String::deserialize(d)?;
    Rate::percent(&s).map_err(serde::de::Error::custom)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersResidentParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExclusionTier {
    pub months: u8,
    pub tier1: Money,
    pub tier2: Money,
    pub tier3: Money,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersNonresidentParams {
    pub source: String,
    #[serde(deserialize_with = "percent")]
    pub rate: Rate,
    pub tier1_limit: Money,
    pub tier2_limit: Money,
    pub tier3_limit: Money,
    pub exclusion_table: Vec<ExclusionTier>,
}

impl YonkersNonresidentParams {
    pub fn lookup_exclusion(&self, earnings: Money, months: u8) -> Money {
        let m = months.clamp(1, 12);
        let Some(tier) = self.exclusion_table.iter().find(|t| t.months == m) else {
            return Money::ZERO;
        };
        if earnings <= Money::ZERO {
            Money::ZERO
        } else if earnings <= self.tier1_limit {
            tier.tier1
        } else if earnings <= self.tier2_limit {
            tier.tier2
        } else if earnings <= self.tier3_limit {
            tier.tier3
        } else {
            Money::ZERO
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MctmtParams {
    pub source: String,
    pub net_earnings_threshold: Money,
    #[serde(deserialize_with = "percent")]
    pub zone1_rate: Rate,
    #[serde(deserialize_with = "percent")]
    pub zone2_rate: Rate,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YonkersMctmtParams {
    pub yonkers_resident: YonkersResidentParams,
    pub yonkers_nonresident: YonkersNonresidentParams,
    pub mctmt: MctmtParams,
}

static YONKERS_MCTMT_PARAMS: OnceLock<YonkersMctmtParams> = OnceLock::new();

impl YonkersMctmtParams {
    pub fn load() -> &'static YonkersMctmtParams {
        YONKERS_MCTMT_PARAMS.get_or_init(|| {
            toml::from_str(YONKERS_MCTMT_PARAMS_TOML).expect("valid yonkers_mctmt_params.toml")
        })
    }
}

pub(crate) fn is_yonkers_full_year_resident(c: &EvalContext) -> bool {
    if c.get_bool("ny.yonkers.full_year_resident") {
        return true;
    }
    let tp_months = c.get_integer("ny.yonkers.months_lived_taxpayer");
    if tp_months == 12 {
        if status(c) == FilingStatus::Mfj {
            let sp = c.get("ny.yonkers.months_lived_spouse");
            sp.is_absent() || sp.as_integer() == Some(12)
        } else {
            true
        }
    } else {
        false
    }
}

fn add_rates(a: Rate, b: Rate) -> Rate {
    Rate::new(
        a.numerator() * b.denominator() + b.numerator() * a.denominator(),
        a.denominator() * b.denominator(),
    )
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let params = YonkersMctmtParams::load();

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Item D2: Yonkers Residency
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.it201.item_d2_1.yes",
        "Item D2(1): Yonkers living quarters Yes",
        "True if maintained living quarters in Yonkers or full-year resident or months lived > 0",
        IT201_YONKERS_D2,
        &[
            "ny.yonkers.living_quarters",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "us.filing_status",
            "ny.filing_status",
        ],
        |c| {
            Value::Bool(
                c.get_bool("ny.yonkers.living_quarters")
                    || is_yonkers_full_year_resident(c)
                    || c.get_integer("ny.yonkers.months_lived_taxpayer") > 0,
            )
        },
    )?;

    node(
        g,
        "ny.it201.item_d2_1.no",
        "Item D2(1): Yonkers living quarters No",
        "True if did not maintain living quarters in Yonkers",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_1.yes"],
        |c| Value::Bool(!c.get_bool("ny.it201.item_d2_1.yes")),
    )?;

    node(
        g,
        "ny.it201.item_d2_2",
        "Item D2(2): Months taxpayer lived in Yonkers",
        "Months taxpayer lived in Yonkers if Item D2(1) is Yes",
        IT201_YONKERS_D2,
        &[
            "ny.it201.item_d2_1.yes",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_spouse",
            "us.filing_status",
            "ny.filing_status",
        ],
        |c| {
            if c.get_bool("ny.it201.item_d2_1.yes") {
                let m = c.get_integer("ny.yonkers.months_lived_taxpayer");
                if m > 0 {
                    Value::Integer(m)
                } else if is_yonkers_full_year_resident(c) {
                    Value::Integer(12)
                } else {
                    Value::Absent
                }
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "ny.it201.l0.itemd2_2",
        "Item D2(2) PDF mapping",
        "ny.it201.item_d2_2",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_2"],
        |c| c.get("ny.it201.item_d2_2").clone(),
    )?;

    node(
        g,
        "ny.it201.item_d2_3",
        "Item D2(3): Months spouse lived in Yonkers",
        "Months spouse lived in Yonkers if Item D2(1) is Yes and filing status is MFJ",
        IT201_YONKERS_D2,
        &[
            "ny.it201.item_d2_1.yes",
            "ny.yonkers.months_lived_spouse",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "us.filing_status",
            "ny.filing_status",
        ],
        |c| {
            if c.get_bool("ny.it201.item_d2_1.yes") && status(c) == FilingStatus::Mfj {
                let m = c.get_integer("ny.yonkers.months_lived_spouse");
                if m > 0 {
                    Value::Integer(m)
                } else if is_yonkers_full_year_resident(c) {
                    Value::Integer(12)
                } else {
                    Value::Absent
                }
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "ny.it201.l0.itemd2_3",
        "Item D2(3) PDF mapping",
        "ny.it201.item_d2_3",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_3"],
        |c| c.get("ny.it201.item_d2_3").clone(),
    )?;

    node(
        g,
        "ny.it201.item_d2_4.yes",
        "Item D2(4): Worked in Yonkers Yes",
        "True if worked in Yonkers while not living in Yonkers and Item D2(1) is No",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_1.yes", "ny.yonkers.worked_in_yonkers"],
        |c| {
            if !c.get_bool("ny.it201.item_d2_1.yes") {
                if c.get_bool("ny.yonkers.worked_in_yonkers") {
                    Value::Bool(true)
                } else if !c.get("ny.yonkers.worked_in_yonkers").is_absent() {
                    Value::Bool(false)
                } else {
                    Value::Absent
                }
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "ny.it201.l0.itemd2_4.yes",
        "Item D2(4) Yes PDF mapping",
        "ny.it201.item_d2_4.yes",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_4.yes"],
        |c| c.get("ny.it201.item_d2_4.yes").clone(),
    )?;

    node(
        g,
        "ny.it201.item_d2_4.no",
        "Item D2(4): Worked in Yonkers No",
        "True if did not work in Yonkers while not living in Yonkers and Item D2(1) is No",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_1.yes", "ny.yonkers.worked_in_yonkers"],
        |c| {
            if !c.get_bool("ny.it201.item_d2_1.yes") {
                if !c.get_bool("ny.yonkers.worked_in_yonkers")
                    && !c.get("ny.yonkers.worked_in_yonkers").is_absent()
                {
                    Value::Bool(true)
                } else if c.get_bool("ny.yonkers.worked_in_yonkers") {
                    Value::Bool(false)
                } else {
                    Value::Absent
                }
            } else {
                Value::Absent
            }
        },
    )?;

    node(
        g,
        "ny.it201.l0.itemd2_4.no",
        "Item D2(4) No PDF mapping",
        "ny.it201.item_d2_4.no",
        IT201_YONKERS_D2,
        &["ny.it201.item_d2_4.no"],
        |c| c.get("ny.it201.item_d2_4.no").clone(),
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Line 55: Yonkers Resident Surcharge — Worksheet A
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.yonkers.ws_a.la",
        "Yonkers Worksheet A Line a: Net NYS tax",
        "Form IT-201 Line 46",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l46"],
        |c| c.get_money("ny.it201.l46"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lb",
        "Yonkers Worksheet A Line b: Empire State child credit",
        "Form IT-213 Line 9 (Form IT-201 Line 63)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l63"],
        |c| c.get_money("ny.it201.l63"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lc",
        "Yonkers Worksheet A Line c: Real property tax credit",
        "Form IT-214 Line 20 (Form IT-201 Line 67)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l67"],
        |c| c.get_money("ny.it201.l67"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.ld",
        "Yonkers Worksheet A Line d: Child and dependent care credit",
        "Form IT-216 Line 14 (Form IT-201 Line 64)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l64"],
        |c| c.get_money("ny.it201.l64"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.le",
        "Yonkers Worksheet A Line e: NYS earned income credit",
        "Form IT-215 Line 16 (Form IT-201 Line 65)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l65"],
        |c| c.get_money("ny.it201.l65"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lf",
        "Yonkers Worksheet A Line f: Noncustodial parent EIC",
        "Form IT-209 Line 32/42 (Form IT-201 Line 66)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l66"],
        |c| c.get_money("ny.it201.l66"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lg",
        "Yonkers Worksheet A Line g: College tuition credit",
        "Form IT-272 Line 5/7 (Form IT-201 Line 68)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l68"],
        |c| c.get_money("ny.it201.l68"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lh",
        "Yonkers Worksheet A Line h: NYC school tax credit",
        "Form IT-201 Lines 69 and 69a",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l69", "ny.it201.l69a"],
        |c| c.get_money("ny.it201.l69") + c.get_money("ny.it201.l69a"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.li",
        "Yonkers Worksheet A Line i: Other refundable credits",
        "Form IT-201-ATT Line 13 (Form IT-201 Line 71)",
        IT201_YONKERS_SURCHARGE,
        &["ny.it201.l71"],
        |c| c.get_money("ny.it201.l71"),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lj",
        "Yonkers Worksheet A Line j: Total refundable credits",
        "Sum of lines b through i",
        IT201_YONKERS_SURCHARGE,
        &[
            "ny.yonkers.ws_a.lb",
            "ny.yonkers.ws_a.lc",
            "ny.yonkers.ws_a.ld",
            "ny.yonkers.ws_a.le",
            "ny.yonkers.ws_a.lf",
            "ny.yonkers.ws_a.lg",
            "ny.yonkers.ws_a.lh",
            "ny.yonkers.ws_a.li",
        ],
        |c| {
            c.get_money("ny.yonkers.ws_a.lb")
                + c.get_money("ny.yonkers.ws_a.lc")
                + c.get_money("ny.yonkers.ws_a.ld")
                + c.get_money("ny.yonkers.ws_a.le")
                + c.get_money("ny.yonkers.ws_a.lf")
                + c.get_money("ny.yonkers.ws_a.lg")
                + c.get_money("ny.yonkers.ws_a.lh")
                + c.get_money("ny.yonkers.ws_a.li")
        },
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lk",
        "Yonkers Worksheet A Line k: STAR reconciliation amount",
        "Form IT-119 Line 3 ($0 in supported scope)",
        IT201_YONKERS_SURCHARGE,
        &[],
        |_| Money::ZERO,
    )?;

    money(
        g,
        "ny.yonkers.ws_a.ll",
        "Yonkers Worksheet A Line l: Net credits after STAR",
        "max(0, Line j - Line k)",
        IT201_YONKERS_SURCHARGE,
        &["ny.yonkers.ws_a.lj", "ny.yonkers.ws_a.lk"],
        |c| (c.get_money("ny.yonkers.ws_a.lj") - c.get_money("ny.yonkers.ws_a.lk")).non_negative(),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lm",
        "Yonkers Worksheet A Line m: Net NYS tax base",
        "max(0, Line a - Line l)",
        IT201_YONKERS_SURCHARGE,
        &["ny.yonkers.ws_a.la", "ny.yonkers.ws_a.ll"],
        |c| (c.get_money("ny.yonkers.ws_a.la") - c.get_money("ny.yonkers.ws_a.ll")).non_negative(),
    )?;

    let resident_rate = params.yonkers_resident.rate;
    node(
        g,
        "ny.yonkers.ws_a.ln",
        "Yonkers Worksheet A Line n: Surcharge rate",
        "16.75%",
        IT201_YONKERS_SURCHARGE,
        &[],
        move |_| Value::Rate(resident_rate),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lo",
        "Yonkers Worksheet A Line o: Yonkers resident surcharge",
        "round_half_up(Line m * 16.75%)",
        IT201_YONKERS_SURCHARGE,
        &["ny.yonkers.ws_a.lm"],
        move |c| {
            c.get_money("ny.yonkers.ws_a.lm")
                .mul_rate_dollars(resident_rate)
        },
    )?;

    money(
        g,
        "ny.it201.l55",
        "Yonkers resident income tax surcharge",
        "Yonkers Worksheet A Line o (or direct override)",
        IT201_YONKERS_SURCHARGE,
        &[
            "ny.yonkers.ws_a.lo",
            "ny.it201.l46",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "us.filing_status",
            "ny.filing_status",
            "ny.yonkers_resident_surcharge",
            "ny.yonkers.resident_surcharge",
        ],
        |c| {
            let override_amt = if c.get_money("ny.yonkers_resident_surcharge") > Money::ZERO {
                Some(c.get_money("ny.yonkers_resident_surcharge"))
            } else if c.get_money("ny.yonkers.resident_surcharge") > Money::ZERO {
                Some(c.get_money("ny.yonkers.resident_surcharge"))
            } else {
                None
            };
            if let Some(amt) = override_amt {
                amt
            } else if is_yonkers_full_year_resident(c) && c.get_money("ny.it201.l46") > Money::ZERO
            {
                c.get_money("ny.yonkers.ws_a.lo")
            } else {
                Money::ZERO
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Line 74: Total Yonkers Tax Withheld
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l74",
        "Total Yonkers tax withheld",
        "W-2 box 19 + 1099-R box 17 + 1099-G box 12 + W-2G box 17 with locality YONKERS or YNK",
        IT201_YONKERS_WITHHOLDING,
        &[
            "us.w2.*.box19",
            "us.w2.*.box20",
            "us.1099-r.*.box17",
            "us.1099-r.*.box18",
            "us.1099-g.*.box12",
            "us.1099-g.*.box13",
            "us.w2g.*.box17",
            "us.w2g.*.box18",
            "ny.yonkers.withholding",
            "ny.yonkers_tax_withheld",
        ],
        |c| {
            let mut sum =
                c.get_money("ny.yonkers.withholding") + c.get_money("ny.yonkers_tax_withheld");
            let doc_specs = [
                ("us.w2.*.box19", ".box19", ".box20"),
                ("us.1099-r.*.box17", ".box17", ".box18"),
                ("us.1099-g.*.box12", ".box12", ".box13"),
                ("us.w2g.*.box17", ".box17", ".box18"),
            ];
            for (pattern, tax_box, locality_box) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let locality_id = tax_id.replace(tax_box, locality_box);
                    if let Some(loc) = c.get_str(&locality_id) {
                        let trimmed = loc.trim();
                        if trimmed.eq_ignore_ascii_case("YONKERS")
                            || trimmed.eq_ignore_ascii_case("YNK")
                        {
                            sum += v.as_money().unwrap_or(Money::ZERO);
                        }
                    }
                }
            }
            sum
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form Y-203 Schedule A: Allocation of Wage and Salary Income
    // -----------------------------------------------------------------------------------------
    node(
        g,
        "ny.y203.sch_a.l7",
        "Form Y-203 Schedule A Line 7: Total days in year",
        "Total days in year (default 365 if Schedule A is used)",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_a.days_in_year",
            "ny.y203.use_sch_a",
            "ny.y203.sch_a.wages_to_allocate",
            "ny.y203.sch_a.days_worked_outside",
        ],
        |c| {
            let days = c.get_integer("ny.y203.sch_a.days_in_year");
            if days > 0 {
                Value::Integer(days)
            } else if c.get_bool("ny.y203.use_sch_a")
                || c.get_money("ny.y203.sch_a.wages_to_allocate") > Money::ZERO
                || c.get_integer("ny.y203.sch_a.days_worked_outside") > 0
            {
                Value::Integer(365)
            } else {
                Value::Integer(0)
            }
        },
    )?;

    for (line_id, label, input_id) in [
        (
            "ny.y203.sch_a.l8",
            "Form Y-203 Schedule A Line 8: Sundays",
            "ny.y203.sch_a.sundays",
        ),
        (
            "ny.y203.sch_a.l9",
            "Form Y-203 Schedule A Line 9: Saturdays",
            "ny.y203.sch_a.saturdays",
        ),
        (
            "ny.y203.sch_a.l10",
            "Form Y-203 Schedule A Line 10: Holidays",
            "ny.y203.sch_a.holidays",
        ),
        (
            "ny.y203.sch_a.l11",
            "Form Y-203 Schedule A Line 11: Sick leave",
            "ny.y203.sch_a.sick_leave",
        ),
        (
            "ny.y203.sch_a.l12",
            "Form Y-203 Schedule A Line 12: Vacation",
            "ny.y203.sch_a.vacation",
        ),
        (
            "ny.y203.sch_a.l13",
            "Form Y-203 Schedule A Line 13: Other nonworking days",
            "ny.y203.sch_a.other_nonworking",
        ),
    ] {
        let in_owned = input_id.to_string();
        node(
            g,
            line_id,
            label,
            input_id,
            Y203_NONRESIDENT,
            &[input_id],
            move |c| Value::Integer(c.get_integer(&in_owned)),
        )?;
    }

    node(
        g,
        "ny.y203.sch_a.l14",
        "Form Y-203 Schedule A Line 14: Total nonworking days",
        "Sum of lines 8 through 13",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_a.l8",
            "ny.y203.sch_a.l9",
            "ny.y203.sch_a.l10",
            "ny.y203.sch_a.l11",
            "ny.y203.sch_a.l12",
            "ny.y203.sch_a.l13",
        ],
        |c| {
            let sum = c.get_integer("ny.y203.sch_a.l8")
                + c.get_integer("ny.y203.sch_a.l9")
                + c.get_integer("ny.y203.sch_a.l10")
                + c.get_integer("ny.y203.sch_a.l11")
                + c.get_integer("ny.y203.sch_a.l12")
                + c.get_integer("ny.y203.sch_a.l13");
            Value::Integer(sum)
        },
    )?;

    node(
        g,
        "ny.y203.sch_a.l15",
        "Form Y-203 Schedule A Line 15: Total days worked in year",
        "Line 7 minus Line 14",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.l7", "ny.y203.sch_a.l14"],
        |c| {
            let l7 = c.get_integer("ny.y203.sch_a.l7");
            let l14 = c.get_integer("ny.y203.sch_a.l14");
            Value::Integer((l7 - l14).max(0))
        },
    )?;

    node(
        g,
        "ny.y203.sch_a.l16",
        "Form Y-203 Schedule A Line 16: Days worked outside Yonkers",
        "Days worked outside Yonkers",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.days_worked_outside"],
        |c| Value::Integer(c.get_integer("ny.y203.sch_a.days_worked_outside")),
    )?;

    node(
        g,
        "ny.y203.sch_a.l17",
        "Form Y-203 Schedule A Line 17: Days worked at home included in line 16",
        "Days worked at home",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.days_worked_at_home"],
        |c| Value::Integer(c.get_integer("ny.y203.sch_a.days_worked_at_home")),
    )?;

    node(
        g,
        "ny.y203.sch_a.l18",
        "Form Y-203 Schedule A Line 18: Adjusted days worked outside Yonkers",
        "Line 16 minus Line 17",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.l16", "ny.y203.sch_a.l17"],
        |c| {
            let l16 = c.get_integer("ny.y203.sch_a.l16");
            let l17 = c.get_integer("ny.y203.sch_a.l17");
            Value::Integer((l16 - l17).max(0))
        },
    )?;

    node(
        g,
        "ny.y203.sch_a.l19",
        "Form Y-203 Schedule A Line 19: Days worked in Yonkers",
        "Line 15 minus Line 18",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.l15", "ny.y203.sch_a.l18"],
        |c| {
            let l15 = c.get_integer("ny.y203.sch_a.l15");
            let l18 = c.get_integer("ny.y203.sch_a.l18");
            Value::Integer((l15 - l18).max(0))
        },
    )?;

    node(
        g,
        "ny.y203.sch_a.l20",
        "Form Y-203 Schedule A Line 20: Allocation ratio",
        "Line 19 / Line 15 (rounded to 4 decimal places)",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.l19", "ny.y203.sch_a.l15"],
        |c| {
            let l19 = c.get_integer("ny.y203.sch_a.l19");
            let l15 = c.get_integer("ny.y203.sch_a.l15");
            if l15 > 0 {
                let ratio = Rate::new(l19 as i128, l15 as i128).round_places(4);
                Value::Rate(ratio)
            } else {
                Value::Rate(Rate::ZERO)
            }
        },
    )?;

    money(
        g,
        "ny.y203.sch_a.l21",
        "Form Y-203 Schedule A Line 21: Gross wages to be allocated",
        "Gross wages to be allocated",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_a.wages_to_allocate",
            "ny.y203.use_sch_a",
            "us.w2.*.box1",
        ],
        |c| {
            let direct = c.get_money("ny.y203.sch_a.wages_to_allocate");
            if direct > Money::ZERO {
                direct
            } else if c.get_bool("ny.y203.use_sch_a") {
                let mut sum = Money::ZERO;
                for (_, v) in c.query("us.w2.*.box1") {
                    sum += v.as_money().unwrap_or(Money::ZERO);
                }
                sum
            } else {
                Money::ZERO
            }
        },
    )?;

    money(
        g,
        "ny.y203.sch_a.l22",
        "Form Y-203 Schedule A Line 22: Allocated wage income",
        "Line 20 * Line 21",
        Y203_NONRESIDENT,
        &["ny.y203.sch_a.l20", "ny.y203.sch_a.l21"],
        |c| {
            let l21 = c.get_money("ny.y203.sch_a.l21");
            let rate = c.get("ny.y203.sch_a.l20").as_rate().unwrap_or(Rate::ZERO);
            l21.mul_rate_dollars(rate)
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form Y-203 Schedule C: Allocation of Net Self-Employment Earnings
    // -----------------------------------------------------------------------------------------
    for (line_id, label, input_id) in [
        (
            "ny.y203.sch_c.l23.col1",
            "Schedule C Line 23 Column 1: Real property",
            "ny.y203.sch_c.property_col1",
        ),
        (
            "ny.y203.sch_c.l23.col2",
            "Schedule C Line 23 Column 2: Total real property",
            "ny.y203.sch_c.property_col2",
        ),
        (
            "ny.y203.sch_c.l24.col1",
            "Schedule C Line 24 Column 1: Rents",
            "ny.y203.sch_c.rents_col1",
        ),
        (
            "ny.y203.sch_c.l24.col2",
            "Schedule C Line 24 Column 2: Total rents",
            "ny.y203.sch_c.rents_col2",
        ),
        (
            "ny.y203.sch_c.l25.col1",
            "Schedule C Line 25 Column 1: Tangible personal property",
            "ny.y203.sch_c.tangible_col1",
        ),
        (
            "ny.y203.sch_c.l25.col2",
            "Schedule C Line 25 Column 2: Total tangible personal property",
            "ny.y203.sch_c.tangible_col2",
        ),
        (
            "ny.y203.sch_c.l25a.col1",
            "Schedule C Line 25a Column 1: Rented personal property",
            "ny.y203.sch_c.rented_personal_col1",
        ),
        (
            "ny.y203.sch_c.l25a.col2",
            "Schedule C Line 25a Column 2: Total rented personal property",
            "ny.y203.sch_c.rented_personal_col2",
        ),
    ] {
        let in_owned = input_id.to_string();
        money(
            g,
            line_id,
            label,
            input_id,
            Y203_NONRESIDENT,
            &[input_id],
            move |c| c.get_money(&in_owned),
        )?;
    }

    money(
        g,
        "ny.y203.sch_c.l26.col1",
        "Schedule C Line 26 Column 1: Property factor Yonkers",
        "Sum of lines 23 through 25a Column 1",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_c.l23.col1",
            "ny.y203.sch_c.l24.col1",
            "ny.y203.sch_c.l25.col1",
            "ny.y203.sch_c.l25a.col1",
        ],
        |c| {
            c.get_money("ny.y203.sch_c.l23.col1")
                + c.get_money("ny.y203.sch_c.l24.col1")
                + c.get_money("ny.y203.sch_c.l25.col1")
                + c.get_money("ny.y203.sch_c.l25a.col1")
        },
    )?;

    money(
        g,
        "ny.y203.sch_c.l26.col2",
        "Schedule C Line 26 Column 2: Property factor Total",
        "Sum of lines 23 through 25a Column 2",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_c.l23.col2",
            "ny.y203.sch_c.l24.col2",
            "ny.y203.sch_c.l25.col2",
            "ny.y203.sch_c.l25a.col2",
        ],
        |c| {
            c.get_money("ny.y203.sch_c.l23.col2")
                + c.get_money("ny.y203.sch_c.l24.col2")
                + c.get_money("ny.y203.sch_c.l25.col2")
                + c.get_money("ny.y203.sch_c.l25a.col2")
        },
    )?;

    node(
        g,
        "ny.y203.sch_c.l26.col3",
        "Schedule C Line 26 Column 3: Property percentage",
        "Col 1 / Col 2",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.l26.col1", "ny.y203.sch_c.l26.col2"],
        |c| {
            let col1 = c.get_money("ny.y203.sch_c.l26.col1");
            let col2 = c.get_money("ny.y203.sch_c.l26.col2");
            Value::Rate(col1.ratio(col2).unwrap_or(Rate::ZERO).round_places(4))
        },
    )?;

    money(
        g,
        "ny.y203.sch_c.l27.col1",
        "Schedule C Line 27 Column 1: Payroll Yonkers",
        "Payroll in Yonkers",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.payroll_col1"],
        |c| c.get_money("ny.y203.sch_c.payroll_col1"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l27.col2",
        "Schedule C Line 27 Column 2: Total payroll",
        "Total payroll everywhere",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.payroll_col2"],
        |c| c.get_money("ny.y203.sch_c.payroll_col2"),
    )?;

    node(
        g,
        "ny.y203.sch_c.l27.col3",
        "Schedule C Line 27 Column 3: Payroll percentage",
        "Col 1 / Col 2",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.l27.col1", "ny.y203.sch_c.l27.col2"],
        |c| {
            let col1 = c.get_money("ny.y203.sch_c.l27.col1");
            let col2 = c.get_money("ny.y203.sch_c.l27.col2");
            Value::Rate(col1.ratio(col2).unwrap_or(Rate::ZERO).round_places(4))
        },
    )?;

    money(
        g,
        "ny.y203.sch_c.l28.col1",
        "Schedule C Line 28 Column 1: Gross income Yonkers",
        "Gross income in Yonkers",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.gross_income_col1"],
        |c| c.get_money("ny.y203.sch_c.gross_income_col1"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l28.col2",
        "Schedule C Line 28 Column 2: Total gross income",
        "Total gross income everywhere",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.gross_income_col2"],
        |c| c.get_money("ny.y203.sch_c.gross_income_col2"),
    )?;

    node(
        g,
        "ny.y203.sch_c.l28.col3",
        "Schedule C Line 28 Column 3: Gross income percentage",
        "Col 1 / Col 2",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.l28.col1", "ny.y203.sch_c.l28.col2"],
        |c| {
            let col1 = c.get_money("ny.y203.sch_c.l28.col1");
            let col2 = c.get_money("ny.y203.sch_c.l28.col2");
            Value::Rate(col1.ratio(col2).unwrap_or(Rate::ZERO).round_places(4))
        },
    )?;

    node(
        g,
        "ny.y203.sch_c.l29",
        "Schedule C Line 29: Total percentages",
        "Sum of lines 26, 27, and 28 percentages",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_c.l26.col3",
            "ny.y203.sch_c.l27.col3",
            "ny.y203.sch_c.l28.col3",
        ],
        |c| {
            let r1 = c
                .get("ny.y203.sch_c.l26.col3")
                .as_rate()
                .unwrap_or(Rate::ZERO);
            let r2 = c
                .get("ny.y203.sch_c.l27.col3")
                .as_rate()
                .unwrap_or(Rate::ZERO);
            let r3 = c
                .get("ny.y203.sch_c.l28.col3")
                .as_rate()
                .unwrap_or(Rate::ZERO);
            Value::Rate(add_rates(add_rates(r1, r2), r3))
        },
    )?;

    node(
        g,
        "ny.y203.sch_c.l30",
        "Schedule C Line 30: Business allocation percentage",
        "Line 29 divided by number of percentages (or direct override)",
        Y203_NONRESIDENT,
        &[
            "ny.y203.sch_c.allocation_override",
            "ny.y203.sch_c.l29",
            "ny.y203.sch_c.l26.col2",
            "ny.y203.sch_c.l27.col2",
            "ny.y203.sch_c.l28.col2",
        ],
        |c| {
            if let Some(r) = c.get("ny.y203.sch_c.allocation_override").as_rate() {
                Value::Rate(r)
            } else {
                let mut count = 0;
                if c.get_money("ny.y203.sch_c.l26.col2") > Money::ZERO {
                    count += 1;
                }
                if c.get_money("ny.y203.sch_c.l27.col2") > Money::ZERO {
                    count += 1;
                }
                if c.get_money("ny.y203.sch_c.l28.col2") > Money::ZERO {
                    count += 1;
                }
                if count > 0 {
                    let total_rate = c.get("ny.y203.sch_c.l29").as_rate().unwrap_or(Rate::ZERO);
                    Value::Rate(
                        Rate::new(
                            total_rate.numerator(),
                            total_rate.denominator() * (count as i128),
                        )
                        .round_places(4),
                    )
                } else {
                    Value::Rate(Rate::ZERO)
                }
            }
        },
    )?;

    money(
        g,
        "ny.y203.sch_c.l31",
        "Schedule C Line 31: Net earnings to be allocated",
        "Net self-employment earnings everywhere",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.earnings_to_allocate"],
        |c| c.get_money("ny.y203.sch_c.earnings_to_allocate"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l32",
        "Schedule C Line 32: Allocated net self-employment earnings",
        "Line 30 * Line 31",
        Y203_NONRESIDENT,
        &["ny.y203.sch_c.l30", "ny.y203.sch_c.l31"],
        |c| {
            let l31 = c.get_money("ny.y203.sch_c.l31");
            let rate = c.get("ny.y203.sch_c.l30").as_rate().unwrap_or(Rate::ZERO);
            l31.mul_rate_dollars(rate)
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form Y-203 Page 1 Lines 1 through 6
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.y203.l1",
        "Form Y-203 Line 1: Gross wages earned in Yonkers",
        "W-2 wages performed in Yonkers or Schedule A Line 22",
        Y203_NONRESIDENT,
        &[
            "ny.y203.wages",
            "ny.yonkers.wages",
            "ny.y203.sch_a.l22",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "ny.yonkers.worked_in_yonkers",
            "us.filing_status",
            "ny.filing_status",
            "us.w2.*.box1",
            "us.w2.*.box18",
            "us.w2.*.box20",
        ],
        |c| {
            if is_yonkers_full_year_resident(c)
                || c.get("ny.yonkers.worked_in_yonkers").as_bool() == Some(false)
            {
                return Money::ZERO;
            }
            let direct = c.get_money("ny.y203.wages") + c.get_money("ny.yonkers.wages");
            if direct > Money::ZERO {
                direct
            } else if c.get_money("ny.y203.sch_a.l22") > Money::ZERO {
                c.get_money("ny.y203.sch_a.l22")
            } else {
                let mut sum = Money::ZERO;
                for (k, v) in c.query("us.w2.*.box20") {
                    let loc = v.as_str().unwrap_or("").trim().to_uppercase();
                    if loc == "YONKERS" || loc == "YNK" {
                        let prefix = k.trim_end_matches(".box20");
                        let b18 = c.get(&format!("{prefix}.box18")).as_money();
                        let b1 = c.get(&format!("{prefix}.box1")).as_money();
                        if let Some(m) = b18 {
                            sum += m;
                        } else if let Some(m) = b1 {
                            sum += m;
                        }
                    }
                }
                sum
            }
        },
    )?;

    money(
        g,
        "ny.y203.l2",
        "Form Y-203 Line 2: Net earnings from self-employment in Yonkers",
        "Net self-employment in Yonkers or Schedule C Line 32",
        Y203_NONRESIDENT,
        &["ny.y203.self_employment", "ny.y203.sch_c.l32"],
        |c| {
            let direct = c.get_money("ny.y203.self_employment");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.y203.sch_c.l32")
            }
        },
    )?;

    money(
        g,
        "ny.y203.l3",
        "Form Y-203 Line 3: Total wages and net earnings",
        "Line 1 plus Line 2",
        Y203_NONRESIDENT,
        &["ny.y203.l1", "ny.y203.l2"],
        |c| c.get_money("ny.y203.l1") + c.get_money("ny.y203.l2"),
    )?;

    money(
        g,
        "ny.y203.l3a",
        "Form Y-203 Line 3a: START-UP NY wages",
        "START-UP NY wages",
        Y203_NONRESIDENT,
        &["ny.y203.startup_ny_wages"],
        |c| c.get_money("ny.y203.startup_ny_wages"),
    )?;

    money(
        g,
        "ny.y203.l3b",
        "Form Y-203 Line 3b: Net wages and net earnings",
        "Line 3 minus Line 3a",
        Y203_NONRESIDENT,
        &["ny.y203.l3", "ny.y203.l3a"],
        |c| (c.get_money("ny.y203.l3") - c.get_money("ny.y203.l3a")).non_negative(),
    )?;

    money(
        g,
        "ny.y203.l4",
        "Form Y-203 Line 4: Allowable exclusion",
        "Form Y-203 Exclusion Table lookup based on Line 3b and months of nonresidence",
        Y203_NONRESIDENT,
        &["ny.y203.l3b", "ny.y203.months_nonresident"],
        |c| {
            let l3b = c.get_money("ny.y203.l3b");
            if l3b == Money::ZERO {
                return Money::ZERO;
            }
            let months_val = c.get_integer("ny.y203.months_nonresident");
            let months = if months_val > 0 && months_val <= 12 {
                months_val as u8
            } else {
                12
            };
            YonkersMctmtParams::load()
                .yonkers_nonresident
                .lookup_exclusion(l3b, months)
        },
    )?;

    money(
        g,
        "ny.y203.l5",
        "Form Y-203 Line 5: Taxable amount",
        "max(0, Line 3b - Line 4)",
        Y203_NONRESIDENT,
        &["ny.y203.l3b", "ny.y203.l4"],
        |c| (c.get_money("ny.y203.l3b") - c.get_money("ny.y203.l4")).non_negative(),
    )?;

    let y203_rate = params.yonkers_nonresident.rate;
    money(
        g,
        "ny.y203.l6",
        "Form Y-203 Line 6: Total nonresident earnings tax",
        "round_half_up(Line 5 * 0.5%)",
        Y203_NONRESIDENT,
        &["ny.y203.l5"],
        move |c| c.get_money("ny.y203.l5").mul_rate_dollars(y203_rate),
    )?;

    money(
        g,
        "ny.it201.l56",
        "Yonkers nonresident earnings tax",
        "Transferred from Form Y-203 Line 6 (or direct override)",
        Y203_NONRESIDENT,
        &[
            "ny.y203.l6",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "us.filing_status",
            "ny.filing_status",
            "ny.yonkers_nonresident_earnings_tax",
            "ny.yonkers.nonresident_earnings_tax_y203",
        ],
        |c| {
            if is_yonkers_full_year_resident(c) {
                return Money::ZERO;
            }
            let direct = c.get_money("ny.yonkers_nonresident_earnings_tax")
                + c.get_money("ny.yonkers.nonresident_earnings_tax_y203");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.y203.l6")
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // MCTMT (Form IT-201 Lines 54a–54e)
    // -----------------------------------------------------------------------------------------
    let mctmt_threshold = params.mctmt.net_earnings_threshold;
    money(
        g,
        "ny.it201.l54a",
        "MCTMT net earnings base for Zone 1",
        "Net self-employment earnings allocated to MCTD Zone 1 exceeding $50,000 per individual",
        IT201_MCTMT,
        &[
            "ny.mctmt.zone1.taxpayer_earnings",
            "ny.mctmt.zone1.spouse_earnings",
            "ny.mctmt_zone1_net_earnings",
            "ny.mctmt.zone1_net_earnings",
            "us.filing_status",
            "ny.filing_status",
        ],
        move |c| {
            let direct = c.get_money("ny.mctmt_zone1_net_earnings")
                + c.get_money("ny.mctmt.zone1_net_earnings");
            if direct > Money::ZERO {
                direct
            } else {
                let tp = c.get_money("ny.mctmt.zone1.taxpayer_earnings");
                let tp_base = if tp > mctmt_threshold {
                    tp
                } else {
                    Money::ZERO
                };
                let sp_base = if status(c) == FilingStatus::Mfj {
                    let sp = c.get_money("ny.mctmt.zone1.spouse_earnings");
                    if sp > mctmt_threshold {
                        sp
                    } else {
                        Money::ZERO
                    }
                } else {
                    Money::ZERO
                };
                tp_base + sp_base
            }
        },
    )?;

    money(
        g,
        "ny.it201.l54b",
        "MCTMT net earnings base for Zone 2",
        "Net self-employment earnings allocated to MCTD Zone 2 exceeding $50,000 per individual",
        IT201_MCTMT,
        &[
            "ny.mctmt.zone2.taxpayer_earnings",
            "ny.mctmt.zone2.spouse_earnings",
            "ny.mctmt_zone2_net_earnings",
            "ny.mctmt.zone2_net_earnings",
            "us.filing_status",
            "ny.filing_status",
        ],
        move |c| {
            let direct = c.get_money("ny.mctmt_zone2_net_earnings")
                + c.get_money("ny.mctmt.zone2_net_earnings");
            if direct > Money::ZERO {
                direct
            } else {
                let tp = c.get_money("ny.mctmt.zone2.taxpayer_earnings");
                let tp_base = if tp > mctmt_threshold {
                    tp
                } else {
                    Money::ZERO
                };
                let sp_base = if status(c) == FilingStatus::Mfj {
                    let sp = c.get_money("ny.mctmt.zone2.spouse_earnings");
                    if sp > mctmt_threshold {
                        sp
                    } else {
                        Money::ZERO
                    }
                } else {
                    Money::ZERO
                };
                tp_base + sp_base
            }
        },
    )?;

    let zone1_rate = params.mctmt.zone1_rate;
    money(
        g,
        "ny.it201.l54c",
        "MCTMT for Zone 1",
        "round_half_up(Line 54a * 0.0060)",
        IT201_MCTMT,
        &["ny.it201.l54a"],
        move |c| c.get_money("ny.it201.l54a").mul_rate_dollars(zone1_rate),
    )?;

    let zone2_rate = params.mctmt.zone2_rate;
    money(
        g,
        "ny.it201.l54d",
        "MCTMT for Zone 2",
        "round_half_up(Line 54b * 0.0034)",
        IT201_MCTMT,
        &["ny.it201.l54b"],
        move |c| c.get_money("ny.it201.l54b").mul_rate_dollars(zone2_rate),
    )?;

    money(
        g,
        "ny.it201.l54e",
        "Total MCTMT",
        "Line 54c plus Line 54d",
        IT201_MCTMT,
        &["ny.it201.l54c", "ny.it201.l54d"],
        |c| c.get_money("ny.it201.l54c") + c.get_money("ny.it201.l54d"),
    )?;

    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn yonkers_mctmt_params_load_and_deny_unknown_fields() {
        let params = YonkersMctmtParams::load();
        assert!(params.yonkers_resident.source.contains("it201i"));
        assert_eq!(
            params.yonkers_resident.rate,
            Rate::percent("16.75").unwrap()
        );

        assert!(params.yonkers_nonresident.source.contains("y203"));
        assert_eq!(
            params.yonkers_nonresident.rate,
            Rate::percent("0.50").unwrap()
        );
        assert_eq!(
            params.yonkers_nonresident.tier1_limit,
            Money::from_dollars(10_000)
        );
        assert_eq!(
            params.yonkers_nonresident.tier2_limit,
            Money::from_dollars(20_000)
        );
        assert_eq!(
            params.yonkers_nonresident.tier3_limit,
            Money::from_dollars(30_000)
        );
        assert_eq!(params.yonkers_nonresident.exclusion_table.len(), 12);

        assert!(params.mctmt.source.contains("it201i"));
        assert_eq!(
            params.mctmt.net_earnings_threshold,
            Money::from_dollars(50_000)
        );
        assert_eq!(params.mctmt.zone1_rate, Rate::percent("0.60").unwrap());
        assert_eq!(params.mctmt.zone2_rate, Rate::percent("0.34").unwrap());

        // Unknown field rejection check
        let bad_toml = r#"
            [yonkers_resident]
            source = "test"
            rate = "16.75"
            unknown_resident = "foo"

            [yonkers_nonresident]
            source = "test"
            rate = "0.50"
            tier1_limit = "10000"
            tier2_limit = "20000"
            tier3_limit = "30000"
            exclusion_table = []

            [mctmt]
            source = "test"
            net_earnings_threshold = "50000"
            zone1_rate = "0.60"
            zone2_rate = "0.34"
        "#;
        assert!(toml::from_str::<YonkersMctmtParams>(bad_toml).is_err());
    }

    #[test]
    fn exclusion_table_all_36_cells_match_statutory_table() {
        let params = YonkersMctmtParams::load();
        let expected = [
            (1, 250, 167, 83),
            (2, 500, 333, 167),
            (3, 750, 500, 250),
            (4, 1000, 667, 333),
            (5, 1250, 833, 417),
            (6, 1500, 1000, 500),
            (7, 1750, 1167, 583),
            (8, 2000, 1333, 667),
            (9, 2250, 1500, 750),
            (10, 2500, 1667, 833),
            (11, 2750, 1833, 917),
            (12, 3000, 2000, 1000),
        ];

        for (m, t1, t2, t3) in expected {
            let tier = params
                .yonkers_nonresident
                .exclusion_table
                .iter()
                .find(|t| t.months == m)
                .expect("found month in exclusion table");
            assert_eq!(tier.tier1, Money::from_dollars(t1), "month {m} tier1");
            assert_eq!(tier.tier2, Money::from_dollars(t2), "month {m} tier2");
            assert_eq!(tier.tier3, Money::from_dollars(t3), "month {m} tier3");

            // Verify lookup method
            assert_eq!(
                params
                    .yonkers_nonresident
                    .lookup_exclusion(Money::from_dollars(5_000), m),
                Money::from_dollars(t1)
            );
            assert_eq!(
                params
                    .yonkers_nonresident
                    .lookup_exclusion(Money::from_dollars(15_000), m),
                Money::from_dollars(t2)
            );
            assert_eq!(
                params
                    .yonkers_nonresident
                    .lookup_exclusion(Money::from_dollars(25_000), m),
                Money::from_dollars(t3)
            );
            assert_eq!(
                params
                    .yonkers_nonresident
                    .lookup_exclusion(Money::from_dollars(35_000), m),
                Money::ZERO
            );
        }
    }
}
