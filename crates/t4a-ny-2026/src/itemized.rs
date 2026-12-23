//! New York State itemized deductions (Form IT-196) rules for tax year 2026 (Phase 2).
//!
//! Specification: `research/specs/2026/ny/it201-phase2.md`

use std::sync::OnceLock;

use serde::{Deserialize, Deserializer};
use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::FilingStatus;
use crate::rules::{money, node, status};

const IT196_CITE: &str = "Form IT-196 (2025); nys.itemized-info.2026; NY Tax Law § 615";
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
pub struct MortgageParams {
    pub source: String,
    pub acq_limit: Money,
    pub he_limit: Money,
    pub mfs_divisor: u32,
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
    pub fn threshold_for_status(&self, s: FilingStatus) -> Money {
        match s {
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
    pub fn base_for_status(&self, s: FilingStatus) -> Money {
        match s {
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
    pub mortgage: MortgageParams,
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

fn override_or(c: &EvalContext, ny_id: &str, fed_id: &str) -> Money {
    if !c.get(ny_id).is_absent() {
        c.get_money(ny_id).non_negative()
    } else {
        c.get_money(fed_id).non_negative()
    }
}

fn is_it196_selected(c: &EvalContext) -> bool {
    let mfs_mandatory = status(c) == FilingStatus::Mfs && c.get_bool("ny.mfs_spouse_itemizes");
    let choice = c.get_str("ny.deduction_choice");
    mfs_mandatory
        || choice == Some("itemized")
        || (choice == Some("auto")
            && c.get_money("ny.it201.l34.itemized") > c.get_money("ny.it201.l34.standard"))
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // -----------------------------------------------------------------------------------------
    // Medical and Dental Expenses (Lines 1-4: 10% NY floor)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l1",
        "Form IT-196 line 1 medical and dental expenses",
        "ny.it196.input.l1 or us.scha.l1",
        IT196_CITE,
        &["ny.it196.input.l1", "us.scha.l1"],
        |c| override_or(c, "ny.it196.input.l1", "us.scha.l1"),
    )?;

    money(
        g,
        "ny.it196.l2",
        "Form IT-196 line 2 federal AGI",
        "ny.it201.l19",
        IT196_CITE,
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.l3",
        "Form IT-196 line 3 10% of line 2",
        "round_dollars(ny.it196.l2 * 10%)",
        IT196_CITE,
        &["ny.it196.l2"],
        |c| {
            c.get_money("ny.it196.l2")
                .non_negative()
                .mul_rate_dollars(ItemizedParams::load().floors.medical_rate)
        },
    )?;

    money(
        g,
        "ny.it196.l4",
        "Form IT-196 line 4 deductible medical and dental expenses",
        "max(0, ny.it196.l1 - ny.it196.l3)",
        IT196_CITE,
        &["ny.it196.l1", "ny.it196.l3"],
        |c| (c.get_money("ny.it196.l1") - c.get_money("ny.it196.l3")).non_negative(),
    )?;

    // -----------------------------------------------------------------------------------------
    // Taxes Paid (Lines 5-9: uncapped before Line 41 Sub A removes income/sales taxes)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l5",
        "Form IT-196 line 5 state and local income or general sales taxes",
        "ny.it196.input.l5 or us.scha.l5a",
        IT196_CITE,
        &["ny.it196.input.l5", "us.scha.l5a"],
        |c| override_or(c, "ny.it196.input.l5", "us.scha.l5a"),
    )?;
    money(
        g,
        "ny.it196.l6",
        "Form IT-196 line 6 real estate taxes",
        "ny.it196.input.l6 or us.scha.l5b",
        IT196_CITE,
        &["ny.it196.input.l6", "us.scha.l5b"],
        |c| override_or(c, "ny.it196.input.l6", "us.scha.l5b"),
    )?;
    money(
        g,
        "ny.it196.l7",
        "Form IT-196 line 7 personal property taxes",
        "ny.it196.input.l7 or us.scha.l5c",
        IT196_CITE,
        &["ny.it196.input.l7", "us.scha.l5c"],
        |c| override_or(c, "ny.it196.input.l7", "us.scha.l5c"),
    )?;
    money(
        g,
        "ny.it196.l8",
        "Form IT-196 line 8 other taxes",
        "ny.it196.input.l8 or us.scha.l6",
        IT196_CITE,
        &["ny.it196.input.l8", "us.scha.l6"],
        |c| override_or(c, "ny.it196.input.l8", "us.scha.l6"),
    )?;
    money(
        g,
        "ny.it196.l9",
        "Form IT-196 line 9 total taxes paid (uncapped for NY)",
        "ny.it196.l5 + ny.it196.l6 + ny.it196.l7 + ny.it196.l8",
        IT196_CITE,
        &["ny.it196.l5", "ny.it196.l6", "ny.it196.l7", "ny.it196.l8"],
        |c| {
            c.get_money("ny.it196.l5")
                + c.get_money("ny.it196.l6")
                + c.get_money("ny.it196.l7")
                + c.get_money("ny.it196.l8")
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Interest Paid (Lines 10-15: NY $1M acquisition / $100k home equity, halved for MFS)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l10",
        "Form IT-196 line 10 home mortgage interest and points (Form 1098)",
        "NY $1M acquisition / $100k home-equity limit (halved MFS) or explicit ny.it196.input.l10",
        IT196_CITE,
        &[
            "ny.it196.input.l10",
            "ny.it196.mortgage_interest_1098",
            "ny.it196.home_equity_average",
            "ny.it196.home_equity_interest",
            "us.scha.l8a",
            "us.scha.ws.mortgage.l1",
            "us.scha.ws.mortgage.l2",
            "us.scha.ws.mortgage.l7",
            "us.scha.ws.mortgage.l13",
            "us.scha.mortgage.grandfathered_average",
            "us.scha.mortgage.older_acquisition_average",
            "us.scha.mortgage.newer_acquisition_average",
            "us.scha.mortgage_interest_1098",
            "us.scha.mortgage_points",
            "us.1098.*.box1",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if !c.get("ny.it196.input.l10").is_absent() {
                return c.get_money("ny.it196.input.l10").non_negative();
            }
            if !c.get("ny.it196.mortgage_interest_1098").is_absent() {
                return c
                    .get_money("ny.it196.mortgage_interest_1098")
                    .non_negative();
            }

            let fed_l8a = c.get_money("us.scha.l8a").non_negative();
            let he_avg = c.get_money("ny.it196.home_equity_average").non_negative();
            let he_int = c.get_money("ny.it196.home_equity_interest").non_negative();
            if he_int > Money::ZERO && he_avg.is_zero() {
                c.emit_unsupported(
                    "NY home equity debt interest requires average home equity balance (ny.it196.home_equity_average) for $100k/$50k NY limit",
                    vec!["ny.it196.home_equity_average".into()],
                    Some(IT196_CITE.into()),
                );
                return fed_l8a;
            }

            let grandfathered = if !c.get("us.scha.ws.mortgage.l1").is_absent() {
                c.get_money("us.scha.ws.mortgage.l1").non_negative()
            } else {
                c.get_money("us.scha.mortgage.grandfathered_average")
                    .non_negative()
            };
            let older_acq = if !c.get("us.scha.ws.mortgage.l2").is_absent() {
                c.get_money("us.scha.ws.mortgage.l2").non_negative()
            } else {
                c.get_money("us.scha.mortgage.older_acquisition_average")
                    .non_negative()
            };
            let newer_acq = if !c.get("us.scha.ws.mortgage.l7").is_absent() {
                c.get_money("us.scha.ws.mortgage.l7").non_negative()
            } else {
                c.get_money("us.scha.mortgage.newer_acquisition_average")
                    .non_negative()
            };
            let acq_avg = older_acq + newer_acq;
            let total_avg = grandfathered + acq_avg + he_avg;

            if total_avg > Money::ZERO {
                let gross_fed = if !c.get("us.scha.ws.mortgage.l13").is_absent() {
                    c.get_money("us.scha.ws.mortgage.l13").non_negative()
                } else {
                    let raw = c.sum_money("us.1098.*.box1")
                        + c.get_money("us.scha.mortgage_interest_1098").non_negative()
                        + c.get_money("us.scha.mortgage_points").non_negative();
                    if raw.is_zero() { fed_l8a } else { raw }
                };
                let gross_total = gross_fed + he_int;

                let mp = &ItemizedParams::load().mortgage;
                let div = if status(c) == FilingStatus::Mfs {
                    i128::from(mp.mfs_divisor)
                } else {
                    1
                };
                let acq_limit = mp.acq_limit.mul_rate_dollars(Rate::new(1, div));
                let he_limit = mp.he_limit.mul_rate_dollars(Rate::new(1, div));
                let qual_acq =
                    grandfathered + acq_avg.min((acq_limit - grandfathered).non_negative());
                let qual_he = he_avg.min(he_limit);
                let qual_total = (qual_acq + qual_he).min(total_avg);
                let ratio = qual_total
                    .ratio(total_avg)
                    .unwrap_or(Rate::ZERO)
                    .round_places(3);
                gross_total.mul_rate_dollars(ratio)
            } else {
                fed_l8a
            }
        },
    )?;

    money(
        g,
        "ny.it196.l11",
        "Form IT-196 line 11 home mortgage interest not on Form 1098",
        "ny.it196.input.l11 or us.scha.l8b",
        IT196_CITE,
        &["ny.it196.input.l11", "us.scha.l8b"],
        |c| override_or(c, "ny.it196.input.l11", "us.scha.l8b"),
    )?;
    money(
        g,
        "ny.it196.l12",
        "Form IT-196 line 12 points not on Form 1098",
        "ny.it196.input.l12 or us.scha.l8c",
        IT196_CITE,
        &["ny.it196.input.l12", "us.scha.l8c"],
        |c| override_or(c, "ny.it196.input.l12", "us.scha.l8c"),
    )?;
    money(
        g,
        "ny.it196.l13",
        "Form IT-196 line 13 mortgage insurance premiums (disallowed in NY)",
        "$0 (NY decoupled from federal MIP deduction)",
        IT196_CITE,
        &["us.scha.l8d"],
        |_| Money::ZERO,
    )?;
    money(
        g,
        "ny.it196.l14",
        "Form IT-196 line 14 investment interest",
        "ny.it196.input.l14 or us.scha.l9",
        IT196_CITE,
        &["ny.it196.input.l14", "us.scha.l9"],
        |c| override_or(c, "ny.it196.input.l14", "us.scha.l9"),
    )?;
    money(
        g,
        "ny.it196.l15",
        "Form IT-196 line 15 total interest paid",
        "ny.it196.l10 + ny.it196.l11 + ny.it196.l12 + ny.it196.l14",
        IT196_CITE,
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

    // -----------------------------------------------------------------------------------------
    // Gifts to Charity (Lines 16-19: decoupled from federal OBBBA 0.5% AGI floor)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l16",
        "Form IT-196 line 16 gifts by cash or check (pre-0.5%-floor)",
        "ny.it196.input.l16 or (us.scha.ws.charity.l13 + l24) or us.scha.l11",
        IT196_CITE,
        &[
            "ny.it196.input.l16",
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity.l24",
            "us.scha.l11",
        ],
        |c| {
            if !c.get("ny.it196.input.l16").is_absent() {
                return c.get_money("ny.it196.input.l16").non_negative();
            }
            if !c.get("us.scha.ws.charity.l13").is_absent()
                || !c.get("us.scha.ws.charity.l24").is_absent()
            {
                return (c.get_money("us.scha.ws.charity.l13")
                    + c.get_money("us.scha.ws.charity.l24"))
                .non_negative();
            }
            c.get_money("us.scha.l11").non_negative()
        },
    )?;

    money(
        g,
        "ny.it196.l17",
        "Form IT-196 line 17 other than by cash or check (pre-0.5%-floor)",
        "ny.it196.input.l17 or (us.scha.ws.charity.l17 + l30 + l40) or us.scha.l12",
        IT196_CITE,
        &[
            "ny.it196.input.l17",
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity.l30",
            "us.scha.ws.charity.l40",
            "us.scha.l12",
        ],
        |c| {
            if !c.get("ny.it196.input.l17").is_absent() {
                return c.get_money("ny.it196.input.l17").non_negative();
            }
            if !c.get("us.scha.ws.charity.l17").is_absent()
                || !c.get("us.scha.ws.charity.l30").is_absent()
                || !c.get("us.scha.ws.charity.l40").is_absent()
            {
                return (c.get_money("us.scha.ws.charity.l17")
                    + c.get_money("us.scha.ws.charity.l30")
                    + c.get_money("us.scha.ws.charity.l40"))
                .non_negative();
            }
            c.get_money("us.scha.l12").non_negative()
        },
    )?;

    money(
        g,
        "ny.it196.l18",
        "Form IT-196 line 18 charitable carryover from prior year",
        "ny.it196.input.l18 or us.scha.l14",
        IT196_CITE,
        &["ny.it196.input.l18", "us.scha.l14"],
        |c| override_or(c, "ny.it196.input.l18", "us.scha.l14"),
    )?;

    money(
        g,
        "ny.it196.l19",
        "Form IT-196 line 19 total charitable gifts (lines 16 + 17 + 18)",
        "ny.it196.l16 + ny.it196.l17 + ny.it196.l18",
        IT196_CITE,
        &["ny.it196.l16", "ny.it196.l17", "ny.it196.l18"],
        |c| c.get_money("ny.it196.l16") + c.get_money("ny.it196.l17") + c.get_money("ny.it196.l18"),
    )?;

    // -----------------------------------------------------------------------------------------
    // Casualty, Job/Misc 2% Floor, and Other Itemized Deductions (Lines 20-39)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l20",
        "Form IT-196 line 20 casualty and theft losses",
        "ny.it196.input.l20 or us.scha.l16",
        IT196_CITE,
        &["ny.it196.input.l20", "us.scha.l16"],
        |c| override_or(c, "ny.it196.input.l20", "us.scha.l16"),
    )?;

    // Line 23: other 2% misc expenses (includes federal us.scha.l17k excess educator expenses)
    money(
        g,
        "ny.it196.l23",
        "Form IT-196 line 23 other 2%-floored miscellaneous expenses",
        "ny.it196.input.l23 or us.scha.l17k",
        IT196_CITE,
        &["ny.it196.input.l23", "us.scha.l17k"],
        |c| override_or(c, "ny.it196.input.l23", "us.scha.l17k"),
    )?;

    money(
        g,
        "ny.it196.l25",
        "Form IT-196 line 25 total 2%-floored miscellaneous expenses",
        "ny.it196.l21 + ny.it196.l22 + ny.it196.l23 + ny.it196.l24",
        IT196_CITE,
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
        IT196_CITE,
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.l27",
        "Form IT-196 line 27 2% AGI floor",
        "round_dollars(ny.it196.l26 * 2%)",
        IT196_CITE,
        &["ny.it196.l26"],
        |c| {
            c.get_money("ny.it196.l26")
                .non_negative()
                .mul_rate_dollars(ItemizedParams::load().floors.misc_rate)
        },
    )?;

    money(
        g,
        "ny.it196.l28",
        "Form IT-196 line 28 net 2%-floored miscellaneous deductions",
        "max(0, ny.it196.l25 - ny.it196.l27)",
        IT196_CITE,
        &["ny.it196.l25", "ny.it196.l27"],
        |c| (c.get_money("ny.it196.l25") - c.get_money("ny.it196.l27")).non_negative(),
    )?;

    // Line 29 gambling losses (100% of winnings, decoupling from OBBBA 90% cap on us.scha.l17a)
    money(
        g,
        "ny.it196.l29",
        "Form IT-196 line 29 gambling losses (100% up to winnings)",
        "ny.it196.input.l29 or min(us.scha.gambling_losses, gambling_winnings) or us.scha.l17a",
        IT196_CITE,
        &[
            "ny.it196.input.l29",
            "us.scha.gambling_losses",
            "us.scha.gambling_winnings",
            "us.scha.l17a",
        ],
        |c| {
            if !c.get("ny.it196.input.l29").is_absent() {
                return c.get_money("ny.it196.input.l29").non_negative();
            }
            if !c.get("us.scha.gambling_losses").is_absent() {
                let losses = c.get_money("us.scha.gambling_losses").non_negative();
                if !c.get("us.scha.gambling_winnings").is_absent() {
                    return losses.min(c.get_money("us.scha.gambling_winnings").non_negative());
                }
                return losses;
            }
            let l17a = c.get_money("us.scha.l17a").non_negative();
            if l17a > Money::ZERO {
                c.emit_unsupported(
                    "NY Form IT-196 Line 29 requires gross gambling losses and winnings (us.scha.gambling_losses / gambling_winnings) to decouple from the federal 90% OBBBA cap",
                    vec!["us.scha.gambling_losses".into()],
                    Some("nys.n-26-1.2026".into()),
                );
            }
            l17a
        },
    )?;

    money(
        g,
        "ny.it196.l39",
        "Form IT-196 line 39 other itemized deductions (lines 29 through 38)",
        "sum(ny.it196.l29..l38)",
        IT196_CITE,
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
        IT196_CITE,
        &["ny.it201.l19"],
        |c| {
            Value::Bool(
                c.get_money("ny.it201.l19") > ItemizedParams::load().pease.fagi_check_threshold,
            )
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Line 40 Total Itemized Deductions Worksheet (Pease Limitation)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.ws_l40.l1",
        "Form IT-196 line 40 worksheet line 1 sum of itemized deductions",
        "l4 + l9 + l15 + l19 + l20 + l28 + l39",
        IT196_CITE,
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
        IT196_CITE,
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
        IT196_CITE,
        &["ny.it196.ws_l40.l1", "ny.it196.ws_l40.l2"],
        |c| (c.get_money("ny.it196.ws_l40.l1") - c.get_money("ny.it196.ws_l40.l2")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l4",
        "Form IT-196 line 40 worksheet line 4 80% of line 3",
        "round_dollars(ws_l40.l3 * 80%)",
        IT196_CITE,
        &["ny.it196.ws_l40.l3"],
        |c| {
            c.get_money("ny.it196.ws_l40.l3")
                .mul_rate_dollars(ItemizedParams::load().pease.cap_rate)
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l5",
        "Form IT-196 line 40 worksheet line 5 federal AGI",
        "ny.it201.l19",
        IT196_CITE,
        &["ny.it201.l19"],
        |c| c.get_money("ny.it201.l19"),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l6",
        "Form IT-196 line 40 worksheet line 6 filing status threshold",
        "TY2025 Pease threshold for status",
        IT196_CITE,
        &["ny.filing_status", "us.filing_status"],
        |c| ItemizedParams::load().pease.threshold_for_status(status(c)),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l7",
        "Form IT-196 line 40 worksheet line 7 excess of line 5 over line 6",
        "max(0, ws_l40.l5 - ws_l40.l6)",
        IT196_CITE,
        &["ny.it196.ws_l40.l5", "ny.it196.ws_l40.l6"],
        |c| (c.get_money("ny.it196.ws_l40.l5") - c.get_money("ny.it196.ws_l40.l6")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.ws_l40.l8",
        "Form IT-196 line 40 worksheet line 8 3% of line 7",
        "round_dollars(ws_l40.l7 * 3%)",
        IT196_CITE,
        &["ny.it196.ws_l40.l7"],
        |c| {
            c.get_money("ny.it196.ws_l40.l7")
                .mul_rate_dollars(ItemizedParams::load().pease.excess_rate)
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l9",
        "Form IT-196 line 40 worksheet line 9 limitation amount",
        "min(ws_l40.l4, ws_l40.l8)",
        IT196_CITE,
        &["ny.it196.ws_l40.l4", "ny.it196.ws_l40.l8"],
        |c| {
            c.get_money("ny.it196.ws_l40.l4")
                .min(c.get_money("ny.it196.ws_l40.l8"))
        },
    )?;

    money(
        g,
        "ny.it196.ws_l40.l10",
        "Form IT-196 line 40 worksheet line 10 total itemized deductions",
        "ws_l40.l1 - ws_l40.l9",
        IT196_CITE,
        &["ny.it196.ws_l40.l1", "ny.it196.ws_l40.l9"],
        |c| (c.get_money("ny.it196.ws_l40.l1") - c.get_money("ny.it196.ws_l40.l9")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.l40",
        "Form IT-196 line 40 total itemized deductions",
        "ws_l40.l1 when below Pease threshold; Unsupported above TY2025 Pease threshold when NYAGI <= $1M",
        IT196_CITE,
        &[
            "ny.it196.ws_l40.l1",
            "ny.it196.ws_l40.l3",
            "ny.it196.ws_l40.l5",
            "ny.it196.ws_l40.l6",
            "ny.it196.ws_l40.l7",
            "ny.it196.ws_l40.l10",
            "ny.it201.l33",
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let params = ItemizedParams::load();
            let fagi = c.get_money("ny.it196.ws_l40.l5");
            let threshold = c.get_money("ny.it196.ws_l40.l6");
            let l1 = c.get_money("ny.it196.ws_l40.l1");
            let l3 = c.get_money("ny.it196.ws_l40.l3");
            let l7 = c.get_money("ny.it196.ws_l40.l7");
            let nyagi = c.get_money("ny.it201.l33");
            let active_choice =
                matches!(c.get_str("ny.deduction_choice"), Some("itemized" | "auto"))
                    || (status(c) == FilingStatus::Mfs && c.get_bool("ny.mfs_spouse_itemizes"));

            if fagi <= threshold || l3 == Money::ZERO || l7 == Money::ZERO {
                l1
            } else {
                if active_choice && nyagi <= params.line_47_millionaire.tier1_threshold {
                    c.emit_unsupported(
                        "Form IT-196 Line 40 TY2026 indexed Pease thresholds are not yet published; FAGI exceeds TY2025 threshold with NYAGI <= $1M",
                        vec!["ny.it196.l40".into(), "ny.it201.l19".into()],
                        Some(params.pease.source.clone()),
                    );
                }
                c.get_money("ny.it196.ws_l40.l10")
            }
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Lines 41-49: Subtractions, Additions, Statutory § 615(g) Adjustments, and Millionaire Cap
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it196.l41",
        "Form IT-196 line 41 subtraction adjustments (Sub A state/local income tax)",
        "subtraction adjustments A through F with Worksheet 2 proration",
        IT196_CITE,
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
        IT196_CITE,
        &["ny.it196.l40", "ny.it196.l41"],
        |c| (c.get_money("ny.it196.l40") - c.get_money("ny.it196.l41")).non_negative(),
    )?;

    money(
        g,
        "ny.it196.l43",
        "Form IT-196 line 43 college tuition (IT-203 only)",
        "$0 for IT-201 filers",
        IT196_CITE,
        &[],
        |_| Money::ZERO,
    )?;

    money(
        g,
        "ny.it196.l44",
        "Form IT-196 line 44 addition adjustments",
        "additions H, I, J, and Addition K disallowed union dues addback",
        IT196_CITE,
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
            c.get_money("ny.it196.add.h")
                + c.get_money("ny.it196.add.i")
                + c.get_money("ny.it196.add.j")
                + add_k
        },
    )?;

    money(
        g,
        "ny.it196.l45",
        "Form IT-196 line 45 add lines 42, 43, and 44",
        "ny.it196.l42 + ny.it196.l43 + ny.it196.l44",
        IT196_CITE,
        &["ny.it196.l42", "ny.it196.l43", "ny.it196.l44"],
        |c| c.get_money("ny.it196.l42") + c.get_money("ny.it196.l43") + c.get_money("ny.it196.l44"),
    )?;

    money(
        g,
        "ny.it196.l46",
        "Form IT-196 line 46 itemized deduction adjustment",
        "NY Tax Law § 615(g) Worksheet 3, Worksheet 4, or flat 50%",
        IT196_CITE,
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
                    let phase_in = excess.min(p46.phase_in_window);
                    let factor = phase_in
                        .ratio(p46.phase_in_window)
                        .unwrap_or(Rate::ZERO)
                        .round_places(4);
                    let rate_25 = l45.mul_rate_dollars(p46.max_worksheet_3_rate);
                    rate_25.mul_rate_dollars(factor)
                }
            } else if nyagi <= p46.worksheet_4_end {
                let excess = (nyagi - p46.worksheet_4_start).min(p46.phase_in_window);
                let factor = excess
                    .ratio(p46.phase_in_window)
                    .unwrap_or(Rate::ZERO)
                    .round_places(4);
                let rate_25 = l45.mul_rate_dollars(p46.max_worksheet_3_rate);
                rate_25 + rate_25.mul_rate_dollars(factor)
            } else {
                l45.mul_rate_dollars(p46.flat_cap_rate)
            }
        },
    )?;

    money(
        g,
        "ny.it196.l47",
        "Form IT-196 line 47 itemized deduction after adjustment",
        "line 45 - line 46 (or 50%/25% of line 19 when NYAGI > $1M/$10M)",
        IT196_CITE,
        &[
            "ny.it201.l33",
            "ny.it196.l19",
            "ny.it196.l45",
            "ny.it196.l46",
        ],
        |c| {
            let params = ItemizedParams::load();
            let nyagi = c.get_money("ny.it201.l33");
            let p47 = &params.line_47_millionaire;
            let l45 = c.get_money("ny.it196.l45");
            let l46 = c.get_money("ny.it196.l46");
            let l19 = c.get_money("ny.it196.l19");

            if nyagi > p47.tier2_threshold {
                l19.mul_rate_dollars(p47.tier2_rate)
            } else if nyagi > p47.tier1_threshold {
                l19.mul_rate_dollars(p47.tier1_rate)
            } else {
                (l45 - l46).non_negative()
            }
        },
    )?;

    money(
        g,
        "ny.it196.l49",
        "Form IT-196 line 49 New York itemized deduction",
        "ny.it196.l47 + ny.it196.l48 (input)",
        IT196_CITE,
        &["ny.it196.l47", "ny.it196.l48"],
        |c| c.get_money("ny.it196.l47") + c.get_money("ny.it196.l48").non_negative(),
    )?;

    // -----------------------------------------------------------------------------------------
    // Form IT-201 Line 34 Deduction Selection + Form IT-196 Scope Diagnostics
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l34.standard",
        "New York standard deduction",
        "lookup NY standard deduction table by filing status and dependency",
        IT201_DED,
        &[
            "ny.filing_status",
            "us.filing_status",
            "ny.dependent_status",
            "us.taxpayer.can_be_claimed_as_dependent",
        ],
        |c| {
            let p = crate::Params::load();
            let dep = c.get_bool("ny.dependent_status")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            p.standard_deduction.for_status(status(c), dep)
        },
    )?;

    money(
        g,
        "ny.it201.l34.itemized",
        "New York itemized deduction (Form IT-196 Line 49)",
        "ny.it196.l49",
        IT201_DED,
        &["ny.it196.l49"],
        |c| c.get_money("ny.it196.l49"),
    )?;

    money(
        g,
        "ny.it201.l34",
        "New York standard or itemized deduction",
        "Form IT-196 Line 49 if itemized (or MFS mandatory), else standard deduction",
        IT201_DED,
        &[
            "ny.it201.l34.standard",
            "ny.it201.l34.itemized",
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            let std_ded = c.get_money("ny.it201.l34.standard");
            let item_ded = c.get_money("ny.it201.l34.itemized");
            let mfs_mandatory =
                status(c) == FilingStatus::Mfs && c.get_bool("ny.mfs_spouse_itemizes");
            if mfs_mandatory || c.get_str("ny.deduction_choice") == Some("itemized") {
                item_ded
            } else if c.get_str("ny.deduction_choice") == Some("auto") {
                std_ded.max(item_ded)
            } else {
                std_ded
            }
        },
    )?;

    node(
        g,
        "ny.it196.scope",
        "Form IT-196 itemized deduction scope and info diagnostics",
        "Validates Form IT-196 boundaries (Line 48 IT-272, MFS consistency, Info pending 2026 forms)",
        IT196_CITE,
        &[
            "ny.deduction_choice",
            "ny.mfs_spouse_itemizes",
            "ny.filing_status",
            "us.filing_status",
            "ny.it196.l48",
            "ny.it196.l49",
            "ny.it201.l34.standard",
            "ny.it201.l34.itemized",
            "ny.it196.input.l16",
            "ny.it196.input.l17",
            "us.scha.ws.charity.l13",
            "us.scha.ws.charity.l17",
            "us.scha.ws.charity.floor",
        ],
        |c| {
            if c.get_money("ny.it196.l48") > Money::ZERO {
                c.emit_unsupported(
                    "Form IT-196 Line 48 college tuition itemized deduction (Form IT-272) is not supported in TY2026 Phase 2",
                    vec!["ny.it196.l48".into()],
                    Some(IT196_CITE.into()),
                );
            }

            if is_it196_selected(c) {
                if c.get_money("us.scha.ws.charity.floor") > Money::ZERO
                    && ((!c.get("us.scha.ws.charity.l13").is_absent()
                        && c.get("ny.it196.input.l16").is_absent())
                        || (!c.get("us.scha.ws.charity.l17").is_absent()
                            && c.get("ny.it196.input.l17").is_absent()))
                {
                    c.emit_info(
                        "NY Form IT-196 decouples from the federal OBBBA 0.5% AGI charitable floor and uses pre-floor federal charitable amounts.",
                        vec!["ny.it196.l16".into(), "ny.it196.l17".into()],
                        Some("nys.itemized-info.2026".into()),
                    );
                }

                c.emit_info(
                    "Form IT-196 (2026) itemized deduction layout and Pease thresholds use 2025 DTF instructions pending release of IT-196-I (2026).",
                    vec!["ny.it196.l49".into(), "ny.it201.l34".into()],
                    Some(IT196_CITE.into()),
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
    fn itemized_params_parse_cleanly() {
        let p = ItemizedParams::load();
        assert_eq!(p.mortgage.acq_limit, Money::from_dollars(1_000_000));
        assert_eq!(p.mortgage.he_limit, Money::from_dollars(100_000));
        assert_eq!(p.pease.single, Money::from_dollars(340_700));
        assert_eq!(
            p.line_47_millionaire.tier1_threshold,
            Money::from_dollars(1_000_000)
        );
        assert_eq!(
            p.line_47_millionaire.tier2_threshold,
            Money::from_dollars(10_000_000)
        );
    }
}
