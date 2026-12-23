//! Yonkers resident income tax surcharge, Form Y-203 nonresident earnings tax,
//! and TY2026 MCTMT ($150,000 per-individual threshold) rules (TY2026).
//!
//! Specifications: `research/specs/2026/ny/it201-core.md`, `research/specs/2026/ny/y203-mctmt.md`.

use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_money::{Money, Rate};

use crate::rules::{money, node, status};
use crate::{FilingStatus, Params};

const IT201_YONKERS: &str =
    "nys.it2105i.2026 p.8 Line 22a; nys.nys50-y.2026; nys.it201i.2025 pp.5, 17-18, 21";
const Y203_CITE: &str = "nys.nys50-y.2026 pp.24-25; nys.it2105i.2026 p.8; nys.y203i.2025 pp.1-4; nys.blank.y203.2025; NY Tax Law Art. 30-B";
const IT201_MCTMT: &str = "nys.it2105i.2026 pp.1, 10-12 (2026 MCTMT net earnings threshold $150,000, Zone 1 0.60%, Zone 2 0.34%); NY Tax Law Art. 23";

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

pub(crate) fn is_yonkers_locality(s: &str) -> bool {
    let clean = s.trim();
    clean.eq_ignore_ascii_case("YONKERS") || clean.eq_ignore_ascii_case("YNK")
}

fn add_rates(a: Rate, b: Rate) -> Rate {
    Rate::new(
        a.numerator() * b.denominator() + b.numerator() * a.denominator(),
        a.denominator() * b.denominator(),
    )
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let params = Params::load();
    let resident_rate = params.yonkers_resident.rate;
    let y203_rate = params.yonkers_nonresident.rate;
    let mctmt_threshold = params.mctmt.net_earnings_threshold;
    let zone1_rate = params.mctmt.zone1_rate;
    let zone2_rate = params.mctmt.zone2_rate;

    // -----------------------------------------------------------------------------------------
    // MCTMT ($150,000 per-individual threshold in TY2026; Lines 54a through 54e)
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.it201.l54a",
        "MCTMT net earnings base for Zone 1",
        "Net self-employment earnings allocated to MCTD Zone 1 exceeding $150,000 per individual",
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
                if direct > mctmt_threshold {
                    direct
                } else {
                    Money::ZERO
                }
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
        "Net self-employment earnings allocated to MCTD Zone 2 exceeding $150,000 per individual",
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
                if direct > mctmt_threshold {
                    direct
                } else {
                    Money::ZERO
                }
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

    money(
        g,
        "ny.it201.l54c",
        "MCTMT for Zone 1",
        "round_half_up(Line 54a * 0.0060)",
        IT201_MCTMT,
        &["ny.it201.l54a"],
        move |c| c.get_money("ny.it201.l54a").mul_rate_dollars(zone1_rate),
    )?;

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

    // Yonkers Resident Surcharge Worksheet A (Lines a through o)
    money(
        g,
        "ny.yonkers.ws_a.lm",
        "Yonkers Worksheet A Line m: Net NYS tax base",
        "max(0, l46 - l63 - l64 - l65 - l66 - l67 - l68 - l69 - l69a - l71)",
        IT201_YONKERS,
        &[
            "ny.it201.l46",
            "ny.it201.l63",
            "ny.it201.l64",
            "ny.it201.l65",
            "ny.it201.l66",
            "ny.it201.l67",
            "ny.it201.l68",
            "ny.it201.l69",
            "ny.it201.l69a",
            "ny.it201.l71",
        ],
        |c| {
            let credits = c.get_money("ny.it201.l63")
                + c.get_money("ny.it201.l64")
                + c.get_money("ny.it201.l65")
                + c.get_money("ny.it201.l66")
                + c.get_money("ny.it201.l67")
                + c.get_money("ny.it201.l68")
                + c.get_money("ny.it201.l69")
                + c.get_money("ny.it201.l69a")
                + c.get_money("ny.it201.l71");
            (c.get_money("ny.it201.l46") - credits).non_negative()
        },
    )?;

    node(
        g,
        "ny.yonkers.ws_a.ln",
        "Yonkers Worksheet A Line n: Surcharge rate",
        "16.75%",
        IT201_YONKERS,
        &[],
        move |_| Value::Rate(resident_rate),
    )?;

    money(
        g,
        "ny.yonkers.ws_a.lo",
        "Yonkers Worksheet A Line o: Yonkers resident surcharge",
        "round_half_up(Line m * 16.75%)",
        IT201_YONKERS,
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
        "Yonkers Worksheet A Line o when full-year Yonkers resident, else $0",
        IT201_YONKERS,
        &[
            "ny.yonkers.ws_a.lo",
            "ny.it201.l46",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "us.filing_status",
            "ny.filing_status",
        ],
        |c| {
            if is_yonkers_full_year_resident(c) && c.get_money("ny.it201.l46") > Money::ZERO {
                c.get_money("ny.yonkers.ws_a.lo")
            } else {
                Money::ZERO
            }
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
        Y203_CITE,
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
            Y203_CITE,
            &[input_id],
            move |c| Value::Integer(c.get_integer(&in_owned)),
        )?;
    }

    node(
        g,
        "ny.y203.sch_a.l14",
        "Form Y-203 Schedule A Line 14: Total nonworking days",
        "Sum of lines 8 through 13",
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
        &["ny.y203.sch_a.days_worked_outside"],
        |c| Value::Integer(c.get_integer("ny.y203.sch_a.days_worked_outside")),
    )?;

    node(
        g,
        "ny.y203.sch_a.l17",
        "Form Y-203 Schedule A Line 17: Days worked at home included in line 16",
        "Days worked at home",
        Y203_CITE,
        &["ny.y203.sch_a.days_worked_at_home"],
        |c| Value::Integer(c.get_integer("ny.y203.sch_a.days_worked_at_home")),
    )?;

    node(
        g,
        "ny.y203.sch_a.l18",
        "Form Y-203 Schedule A Line 18: Adjusted days worked outside Yonkers",
        "Line 16 minus Line 17",
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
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
            Y203_CITE,
            &[input_id],
            move |c| c.get_money(&in_owned),
        )?;
    }

    money(
        g,
        "ny.y203.sch_c.l26.col1",
        "Schedule C Line 26 Column 1: Property factor Yonkers",
        "Sum of lines 23 through 25a Column 1",
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
        &["ny.y203.sch_c.payroll_col1"],
        |c| c.get_money("ny.y203.sch_c.payroll_col1"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l27.col2",
        "Schedule C Line 27 Column 2: Total payroll",
        "Total payroll everywhere",
        Y203_CITE,
        &["ny.y203.sch_c.payroll_col2"],
        |c| c.get_money("ny.y203.sch_c.payroll_col2"),
    )?;

    node(
        g,
        "ny.y203.sch_c.l27.col3",
        "Schedule C Line 27 Column 3: Payroll percentage",
        "Col 1 / Col 2",
        Y203_CITE,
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
        Y203_CITE,
        &["ny.y203.sch_c.gross_income_col1"],
        |c| c.get_money("ny.y203.sch_c.gross_income_col1"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l28.col2",
        "Schedule C Line 28 Column 2: Total gross income",
        "Total gross income everywhere",
        Y203_CITE,
        &["ny.y203.sch_c.gross_income_col2"],
        |c| c.get_money("ny.y203.sch_c.gross_income_col2"),
    )?;

    node(
        g,
        "ny.y203.sch_c.l28.col3",
        "Schedule C Line 28 Column 3: Gross income percentage",
        "Col 1 / Col 2",
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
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
        Y203_CITE,
        &["ny.y203.sch_c.earnings_to_allocate"],
        |c| c.get_money("ny.y203.sch_c.earnings_to_allocate"),
    )?;

    money(
        g,
        "ny.y203.sch_c.l32",
        "Schedule C Line 32: Allocated net self-employment earnings",
        "Line 30 * Line 31",
        Y203_CITE,
        &["ny.y203.sch_c.l30", "ny.y203.sch_c.l31"],
        |c| {
            let l31 = c.get_money("ny.y203.sch_c.l31");
            let rate = c.get("ny.y203.sch_c.l30").as_rate().unwrap_or(Rate::ZERO);
            l31.mul_rate_dollars(rate)
        },
    )?;

    // -----------------------------------------------------------------------------------------
    // Form Y-203 Page 1 Lines 1 through 6 & Form IT-201 Line 56
    // -----------------------------------------------------------------------------------------
    money(
        g,
        "ny.y203.l1",
        "Form Y-203 Line 1: Gross wages earned in Yonkers",
        "W-2 wages performed in Yonkers or Schedule A Line 22",
        Y203_CITE,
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
                    if is_yonkers_locality(v.as_str().unwrap_or("")) {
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
        Y203_CITE,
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
        Y203_CITE,
        &["ny.y203.l1", "ny.y203.l2"],
        |c| c.get_money("ny.y203.l1") + c.get_money("ny.y203.l2"),
    )?;

    money(
        g,
        "ny.y203.l3a",
        "Form Y-203 Line 3a: START-UP NY wages",
        "START-UP NY wages",
        Y203_CITE,
        &["ny.y203.startup_ny_wages"],
        |c| c.get_money("ny.y203.startup_ny_wages"),
    )?;

    money(
        g,
        "ny.y203.l3b",
        "Form Y-203 Line 3b: Net wages and net earnings",
        "Line 3 minus Line 3a",
        Y203_CITE,
        &["ny.y203.l3", "ny.y203.l3a"],
        |c| (c.get_money("ny.y203.l3") - c.get_money("ny.y203.l3a")).non_negative(),
    )?;

    money(
        g,
        "ny.y203.l4",
        "Form Y-203 Line 4: Allowable exclusion",
        "Form Y-203 Exclusion Table lookup based on Line 3b and months of nonresidence",
        Y203_CITE,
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
            Params::load()
                .yonkers_nonresident
                .lookup_exclusion(l3b, months)
        },
    )?;

    money(
        g,
        "ny.y203.l5",
        "Form Y-203 Line 5: Taxable amount",
        "max(0, Line 3b - Line 4)",
        Y203_CITE,
        &["ny.y203.l3b", "ny.y203.l4"],
        |c| (c.get_money("ny.y203.l3b") - c.get_money("ny.y203.l4")).non_negative(),
    )?;

    money(
        g,
        "ny.y203.l6",
        "Form Y-203 Line 6: Total nonresident earnings tax",
        "round_half_up(Line 5 * 0.50%)",
        Y203_CITE,
        &["ny.y203.l5", "ny.y203.required"],
        move |c| {
            let tax = c.get_money("ny.y203.l5").mul_rate_dollars(y203_rate);
            if tax > Money::ZERO || c.get_bool("ny.y203.required") {
                c.emit_info(
                    "TY2026 Form Y-203 uses 2026 statutory 0.50% rate and exclusion tiers (nys.nys50-y.2026, nys.it2105i.2026) with 2025 form layout pending late-December 2026 NYS DTF release.",
                    vec!["ny.y203.l6".into()],
                    Some(Y203_CITE.into()),
                );
            }
            tax
        },
    )?;

    money(
        g,
        "ny.it201.l56",
        "Yonkers nonresident earnings tax (Form Y-203)",
        "Transferred from Form Y-203 Line 6 (or direct override)",
        Y203_CITE,
        &[
            "ny.y203.l6",
            "ny.yonkers_nonresident_earnings_tax",
            "ny.yonkers.nonresident_earnings_tax_y203",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "ny.filing_status",
            "us.filing_status",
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

    money(
        g,
        "ny.it201.l57",
        "Part-year Yonkers resident surcharge (Form IT-360.1)",
        "Form IT-360.1 Line 77 when part-year Yonkers resident, or explicit ny.yonkers.part_year_surcharge_it360_1",
        IT201_YONKERS,
        &["ny.it360_1.l77", "ny.yonkers.part_year_surcharge_it360_1"],
        |c| {
            let from_form = c.get_money("ny.it360_1.l77");
            if from_form > Money::ZERO {
                from_form
            } else {
                c.get_money("ny.yonkers.part_year_surcharge_it360_1")
            }
        },
    )?;

    money(
        g,
        "ny.it201.l58",
        "Total NYC, Yonkers, and MCTMT taxes",
        "Line 54 + Line 54e + Line 55 + Line 56 + Line 57",
        IT201_YONKERS,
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

    money(
        g,
        "ny.it201.l74",
        "Total Yonkers tax withheld",
        "Local withholding where locality is YONKERS or YNK across W-2, 1099-R, 1099-G, W-2G",
        IT201_YONKERS,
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
                    if let Some(loc) = c.get_str(&locality_id)
                        && is_yonkers_locality(loc)
                    {
                        sum += v.as_money().unwrap_or(Money::ZERO);
                    }
                }
            }
            sum
        },
    )?;

    Ok(())
}
