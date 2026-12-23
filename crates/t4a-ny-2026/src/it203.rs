//! Nonresident and part-year resident New York State Form IT-203, Form IT-203-B,
//! and Form IT-203-ATT rules for tax year 2026.
//!
//! Specifications: `research/specs/2026/ny/it201-phase3.md`.

use t4a_graph::{EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

use crate::rules::{money, node, status, transfer_money};
use crate::{FilingStatus, Params};

pub const IT203_HEADER: &str = "nys.it2105i.2026; Form IT-203 Page 1; IT-203-I (2025) pp. 5–8";
pub const IT203_INC: &str = "Form IT-203 Page 2; IT-203-I (2025) pp. 10–15";
pub const IT203_ADDSUB: &str = "Form IT-203 Page 2; IT-203-I (2025) pp. 16–19";
pub const IT203_TAX: &str = "nys.it2105i.2026; nys.nys50-nys.2026; Form IT-203 Page 3";
pub const IT203_LOCAL: &str = "nys.nys50-nyc.2026; nys.nys50-y.2026; Form IT-203 Page 3";
pub const IT203_PMT: &str = "Form IT-203 Page 4; IT-203-I (2025) pp. 25–27";
pub const IT203_BAL: &str = "Form IT-203 Page 4; IT-203-I (2025) pp. 27–30";
pub const IT203B_CITE: &str = "Form IT-203-B (2025); IT-203-I (2025) pp. 33–35";
pub const IT203ATT_CITE: &str = "Form IT-203-ATT (2025); IT-203-I (2025) pp. 30–32";

pub(crate) fn is_it203_active(c: &EvalContext) -> bool {
    c.get_bool("ny.it203.required")
        || matches!(
            c.get_str("ny.residency"),
            Some("part_year" | "part_year_resident" | "nonresident")
        )
}

fn unsupported_when_it203_nonzero(
    c: &EvalContext,
    val: Money,
    id: &str,
    msg: &str,
    cite: &str,
) -> Money {
    if is_it203_active(c) && val != Money::ZERO {
        c.emit_unsupported(msg, vec![id.into()], Some(cite.into()));
    }
    val
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input("ny.it203.required", "Form IT-203 is required");
    g.register_input("ny.it203b.required", "Form IT-203-B is required");
    g.register_input("ny.it203att.required", "Form IT-203-ATT is required");

    node(
        g,
        "ny.it203.active",
        "Form IT-203 active",
        "true when ny.it203.required or ny.residency is part_year_resident / nonresident",
        IT203_HEADER,
        &["ny.it203.required", "ny.residency"],
        |c| {
            let active = is_it203_active(c);
            if active {
                c.emit_info(
                    "TY2026 Form IT-203 / IT-203-B / IT-203-ATT uses TY2026 rate schedules and worksheets (nys.it2105i.2026, nys.nys50-nys.2026) with 2025 form line layout pending late-December 2026 NYS DTF release.",
                    vec!["ny.it203.active".into()],
                    Some(IT203_HEADER.into()),
                );
            }
            Value::Bool(active)
        },
    )?;

    // Page 1 Items
    for (id, label) in [
        (
            "ny.it203.item_b",
            "Form IT-203 Item B: Federal itemized deductions claimed",
        ),
        (
            "ny.it203.item_c",
            "Form IT-203 Item C: Can be claimed as dependent",
        ),
        (
            "ny.it203.item_d1",
            "Form IT-203 Item D1: Foreign financial accounts",
        ),
        (
            "ny.it203.item_d2_1",
            "Form IT-203 Item D2(1): Maintained living quarters in Yonkers",
        ),
        (
            "ny.it203.item_d2_2",
            "Form IT-203 Item D2(2): Yonkers months lived (taxpayer)",
        ),
        (
            "ny.it203.item_d2_3",
            "Form IT-203 Item D2(3): Yonkers months lived (spouse)",
        ),
        (
            "ny.it203.item_d2_4",
            "Form IT-203 Item D2(4): Worked in Yonkers while nonresident",
        ),
        (
            "ny.it203.item_e_1",
            "Form IT-203 Item E(1): NYC months lived (taxpayer)",
        ),
        (
            "ny.it203.item_e_2",
            "Form IT-203 Item E(2): NYC months lived (spouse)",
        ),
        (
            "ny.it203.item_f_1",
            "Form IT-203 Item F: Special condition code 1",
        ),
        (
            "ny.it203.item_f_2",
            "Form IT-203 Item F: Special condition code 2",
        ),
        (
            "ny.it203.item_g_date_tp",
            "Form IT-203 Item G: Taxpayer move date",
        ),
        (
            "ny.it203.item_g_status_tp",
            "Form IT-203 Item G: Taxpayer residency status on last day (1, 2, 3)",
        ),
        (
            "ny.it203.item_g_date_sp",
            "Form IT-203 Item G: Spouse move date",
        ),
        (
            "ny.it203.item_g_status_sp",
            "Form IT-203 Item G: Spouse residency status on last day (1, 2, 3)",
        ),
        (
            "ny.it203.item_g_months_ny_tp",
            "Form IT-203 Item G: Taxpayer months in NYS",
        ),
        (
            "ny.it203.item_g_months_nonny_tp",
            "Form IT-203 Item G: Taxpayer months outside NYS",
        ),
        (
            "ny.it203.item_g_months_ny_sp",
            "Form IT-203 Item G: Spouse months in NYS",
        ),
        (
            "ny.it203.item_g_months_nonny_sp",
            "Form IT-203 Item G: Spouse months outside NYS",
        ),
        (
            "ny.it203.item_h",
            "Form IT-203 Item H: Maintained living quarters in NYS",
        ),
        (
            "ny.it203.item_h_days",
            "Form IT-203 Item H: Days spent in NYS while nonresident",
        ),
    ] {
        g.register_input(id, label);
    }

    for i in [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16, 18] {
        g.register_input(
            format!("ny.it203.l{i}.nys"),
            format!("Form IT-203 Line {i} NYS Amount"),
        );
    }
    for i in [20, 21, 22, 25, 27, 28, 29] {
        g.register_input(
            format!("ny.it203.l{i}.fed"),
            format!("Form IT-203 Line {i} Federal Amount"),
        );
        g.register_input(
            format!("ny.it203.l{i}.nys"),
            format!("Form IT-203 Line {i} NYS Amount"),
        );
    }
    g.register_input(
        "ny.it203.l1.nys_override",
        "Form IT-203 Line 1 NYS override",
    );
    g.register_input(
        "ny.wages.resident_period",
        "Wages earned during resident period",
    );
    g.register_input(
        "ny.it203.l41",
        "Form IT-203 Line 41 NYS child and dependent care credit",
    );
    g.register_input(
        "ny.it203.l43",
        "Form IT-203 Line 43 NYS earned income credit",
    );
    g.register_input(
        "ny.it203.l47_override",
        "Form IT-203 Line 47 NYS nonrefundable credits override",
    );
    g.register_input(
        "ny.it203.l49_override",
        "Form IT-203 Line 49 Net other New York State taxes override",
    );
    g.register_input(
        "ny.it203.l51_override",
        "Form IT-203 Line 51 Part-year NYC resident tax override",
    );
    g.register_input(
        "ny.it203.l52",
        "Form IT-203 Line 52 Part-year NYC child care credit",
    );
    g.register_input(
        "ny.it203.l52b_override",
        "Form IT-203 Line 52b MCTMT net earnings Zone 1 override",
    );
    g.register_input(
        "ny.it203.l52c_override",
        "Form IT-203 Line 52c MCTMT net earnings Zone 2 override",
    );
    g.register_input(
        "ny.it203.l53_override",
        "Form IT-203 Line 53 Yonkers nonresident earnings tax override",
    );
    g.register_input(
        "ny.it203.l54_override",
        "Form IT-203 Line 54 Part-year Yonkers resident surcharge override",
    );
    g.register_input(
        "ny.it203.l56_override",
        "Form IT-203 Line 56 Sales or use tax override",
    );
    g.register_input(
        "ny.it203.l57_override",
        "Form IT-203 Line 57 Voluntary contributions override",
    );
    g.register_input(
        "ny.it203.l60",
        "Form IT-203 Line 60 Part-year NYC school tax credit",
    );
    g.register_input(
        "ny.it203.l60a",
        "Form IT-203 Line 60a NYC school tax credit rate reduction",
    );
    g.register_input(
        "ny.it203.l60b",
        "Form IT-203 Line 60b NYC income tax elimination credit",
    );
    g.register_input(
        "ny.it203.l61",
        "Form IT-203 Line 61 Other refundable credits",
    );
    g.register_input(
        "ny.it203.l62_override",
        "Form IT-203 Line 62 NYS tax withheld override",
    );
    g.register_input(
        "ny.it203.l63_override",
        "Form IT-203 Line 63 NYC tax withheld override",
    );
    g.register_input(
        "ny.it203.l64_override",
        "Form IT-203 Line 64 Yonkers tax withheld override",
    );
    g.register_input(
        "ny.it203.l65_override",
        "Form IT-203 Line 65 Estimated tax payments override",
    );
    g.register_input(
        "ny.it203.l68a",
        "Form IT-203 Line 68a NYS 529 account deposit",
    );
    g.register_input(
        "ny.it203.l69",
        "Form IT-203 Line 69 Applied to 2027 estimated tax",
    );
    g.register_input(
        "ny.it203.l71_override",
        "Form IT-203 Line 71 Underpayment penalty override",
    );
    g.register_input(
        "ny.it203.l72_override",
        "Form IT-203 Line 72 Other penalties and interest override",
    );

    // Form IT-203-B Inputs
    for j in 1..=3 {
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}a"),
            format!("Form IT-203-B Job {j} Line a: Days in period"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}b"),
            format!("Form IT-203-B Job {j} Line b: Saturdays/Sundays"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}c"),
            format!("Form IT-203-B Job {j} Line c: Holidays"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}d"),
            format!("Form IT-203-B Job {j} Line d: Sick leave"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}e"),
            format!("Form IT-203-B Job {j} Line e: Vacation"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}f"),
            format!("Form IT-203-B Job {j} Line f: Other nonworking"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}i"),
            format!("Form IT-203-B Job {j} Line i: Days worked outside NYS"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}j"),
            format!("Form IT-203-B Job {j} Line j: Days worked at home"),
        );
        g.register_input(
            format!("ny.it203b.sch_a.{j}.l{j}o"),
            format!("Form IT-203-B Job {j} Line o: Wages to allocate"),
        );
    }
    g.register_input(
        "ny.it203b.sch_b.quarters_maintained",
        "Form IT-203-B Schedule B: Quarters maintained",
    );
    g.register_input(
        "ny.it203b.sch_b.full_year",
        "Form IT-203-B Schedule B: Maintained for full year",
    );
    g.register_input(
        "ny.it203b.sch_b.days_in_nys",
        "Form IT-203-B Schedule B: Days spent in NYS",
    );
    g.register_input(
        "ny.it203b.sch_c.l1.yes",
        "Form IT-203-B Schedule C Line 1: Claimed as dependent on another NYS return",
    );
    g.register_input(
        "ny.it203b.sch_c.l2",
        "Form IT-203-B Schedule C Line 2: College tuition itemized deduction",
    );

    // Form IT-203-ATT Inputs
    for i in [
        1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 14, 15, 16, 18, 19, 25, 26, 28, 30, 32,
    ] {
        g.register_input(
            format!("ny.it203att.l{i}"),
            format!("Form IT-203-ATT Line {i} amount"),
        );
    }
    g.register_input("ny.it203att.l9a", "Form IT-203-ATT Line 9a amount");
    g.register_input("ny.it203att.l16a", "Form IT-203-ATT Line 16a amount");

    // Page 1 Items A..I
    for (name, st) in [
        ("single", FilingStatus::Single),
        ("mfj", FilingStatus::Mfj),
        ("mfs", FilingStatus::Mfs),
        ("hoh", FilingStatus::Hoh),
        ("qss", FilingStatus::Qss),
    ] {
        let is_status = move |c: &EvalContext| Value::Bool(status(c) == st);
        node(
            g,
            &format!("ny.it203.item_a.{name}"),
            &format!("Item A: {name}"),
            "Filing status",
            IT203_HEADER,
            &["ny.filing_status", "us.filing_status"],
            is_status,
        )?;
        node(
            g,
            &format!("ny.it203.l0.itema.{name}"),
            &format!("Item A (PDF widget): {name}"),
            "Filing status",
            IT203_HEADER,
            &["ny.filing_status", "us.filing_status"],
            is_status,
        )?;
    }

    node(
        g,
        "ny.it203b.is_required",
        "Form IT-203-B is required",
        "Form IT-203-B required indicator",
        IT203B_CITE,
        &["ny.it203b.required"],
        |c| Value::Bool(c.get_bool("ny.it203b.required")),
    )?;
    node(
        g,
        "ny.it203att.is_required",
        "Form IT-203-ATT is required",
        "Form IT-203-ATT required indicator",
        IT203ATT_CITE,
        &["ny.it203att.required"],
        |c| Value::Bool(c.get_bool("ny.it203att.required")),
    )?;

    let is_itemized =
        |c: &EvalContext| c.get_bool("ny.it203.item_b") || c.get_bool("us.f1040.itemizes");
    for (yes_id, no_id) in [
        ("ny.it203.item_b.yes", "ny.it203.item_b.no"),
        ("ny.it203.l0.itemb.yes", "ny.it203.l0.itemb.no"),
    ] {
        node(
            g,
            yes_id,
            "Item B: Yes",
            "Itemized",
            IT203_HEADER,
            &["ny.it203.item_b", "us.f1040.itemizes"],
            move |c| Value::Bool(is_itemized(c)),
        )?;
        node(
            g,
            no_id,
            "Item B: No",
            "Standard",
            IT203_HEADER,
            &["ny.it203.item_b", "us.f1040.itemizes"],
            move |c| Value::Bool(!is_itemized(c)),
        )?;
    }

    let is_dep = |c: &EvalContext| {
        c.get_bool("ny.it203.item_c") || c.get_bool("us.taxpayer.can_be_claimed_as_dependent")
    };
    for (yes_id, no_id) in [
        ("ny.it203.item_c.yes", "ny.it203.item_c.no"),
        ("ny.it203.l0.itemc.yes", "ny.it203.l0.itemc.no"),
    ] {
        node(
            g,
            yes_id,
            "Item C: Yes",
            "Dependent",
            IT203_HEADER,
            &["ny.it203.item_c", "us.taxpayer.can_be_claimed_as_dependent"],
            move |c| Value::Bool(is_dep(c)),
        )?;
        node(
            g,
            no_id,
            "Item C: No",
            "Not dependent",
            IT203_HEADER,
            &["ny.it203.item_c", "us.taxpayer.can_be_claimed_as_dependent"],
            move |c| Value::Bool(!is_dep(c)),
        )?;
    }

    let is_foreign = |c: &EvalContext| {
        c.get_bool("ny.it203.item_d1") || c.get_bool("ny.foreign_financial_account")
    };
    for (yes_id, no_id) in [
        ("ny.it203.item_d1.yes", "ny.it203.item_d1.no"),
        ("ny.it203.l0.itemd1.yes", "ny.it203.l0.itemd1.no"),
    ] {
        node(
            g,
            yes_id,
            "Item D1: Yes",
            "Foreign account",
            IT203_HEADER,
            &["ny.it203.item_d1", "ny.foreign_financial_account"],
            move |c| Value::Bool(is_foreign(c)),
        )?;
        node(
            g,
            no_id,
            "Item D1: No",
            "No foreign account",
            IT203_HEADER,
            &["ny.it203.item_d1", "ny.foreign_financial_account"],
            move |c| Value::Bool(!is_foreign(c)),
        )?;
    }

    node(
        g,
        "ny.it203.item_i_count",
        "Item I: Dependents count",
        "Count",
        IT203_HEADER,
        &["ny.it201.item_h.count", "us.dependents.count"],
        |c| {
            Value::Integer(
                c.get("ny.it201.item_h.count")
                    .as_integer()
                    .or_else(|| c.get("us.dependents.count").as_integer())
                    .unwrap_or(0)
                    .max(0),
            )
        },
    )?;
    node(
        g,
        "ny.it203.item_i.count",
        "Item I: Dependents count (alias)",
        "Count",
        IT203_HEADER,
        &["ny.it203.item_i_count"],
        |c| Value::Integer(c.get_integer("ny.it203.item_i_count")),
    )?;

    // Form IT-203-B Schedule A Wage Allocation
    for j in 1..=3 {
        let ja = format!("ny.it203b.sch_a.{j}.l{j}a");
        let jb = format!("ny.it203b.sch_a.{j}.l{j}b");
        let jc = format!("ny.it203b.sch_a.{j}.l{j}c");
        let jd = format!("ny.it203b.sch_a.{j}.l{j}d");
        let je = format!("ny.it203b.sch_a.{j}.l{j}e");
        let jf = format!("ny.it203b.sch_a.{j}.l{j}f");
        let jg = format!("ny.it203b.sch_a.{j}.l{j}g");
        let jh = format!("ny.it203b.sch_a.{j}.l{j}h");
        let ji = format!("ny.it203b.sch_a.{j}.l{j}i");
        let jj = format!("ny.it203b.sch_a.{j}.l{j}j");
        let jk = format!("ny.it203b.sch_a.{j}.l{j}k");
        let jl = format!("ny.it203b.sch_a.{j}.l{j}l");
        let jm = format!("ny.it203b.sch_a.{j}.l{j}m");
        let jn = format!("ny.it203b.sch_a.{j}.l{j}n");
        let jo = format!("ny.it203b.sch_a.{j}.l{j}o");
        let jp = format!("ny.it203b.sch_a.{j}.l{j}p");

        let (jb_c, jc_c, jd_c, je_c, jf_c) =
            (jb.clone(), jc.clone(), jd.clone(), je.clone(), jf.clone());
        node(
            g,
            &jg,
            &format!("Job {j} Line g: Nonworking days"),
            "sum(b..f)",
            IT203B_CITE,
            &[&jb, &jc, &jd, &je, &jf],
            move |c| {
                Value::Integer(
                    c.get_integer(&jb_c)
                        + c.get_integer(&jc_c)
                        + c.get_integer(&jd_c)
                        + c.get_integer(&je_c)
                        + c.get_integer(&jf_c),
                )
            },
        )?;

        let (ja_c, jg_c, jo_ch, ji_ch) = (ja.clone(), jg.clone(), jo.clone(), ji.clone());
        node(
            g,
            &jh,
            &format!("Job {j} Line h: Days worked in year"),
            "a - g",
            IT203B_CITE,
            &[&ja, &jg, &jo, &ji],
            move |c| {
                let d = c.get_integer(&ja_c);
                let days_in_period = if d > 0 {
                    d
                } else if c.get_money(&jo_ch) > Money::ZERO || c.get_integer(&ji_ch) > 0 {
                    365
                } else {
                    0
                };
                Value::Integer((days_in_period - c.get_integer(&jg_c)).max(0))
            },
        )?;

        let (ji_c, jj_c) = (ji.clone(), jj.clone());
        node(
            g,
            &jk,
            &format!("Job {j} Line k: Days worked outside NYS other than home"),
            "i - j",
            IT203B_CITE,
            &[&ji, &jj],
            move |c| Value::Integer((c.get_integer(&ji_c) - c.get_integer(&jj_c)).max(0)),
        )?;

        let (jh_c, jk_c) = (jh.clone(), jk.clone());
        node(
            g,
            &jl,
            &format!("Job {j} Line l: Days worked in NYS"),
            "h - k",
            IT203B_CITE,
            &[&jh, &jk],
            move |c| Value::Integer((c.get_integer(&jh_c) - c.get_integer(&jk_c)).max(0)),
        )?;

        let jh_c2 = jh.clone();
        node(
            g,
            &jm,
            &format!("Job {j} Line m: Total days worked"),
            "transferred from line h",
            IT203B_CITE,
            &[&jh],
            move |c| Value::Integer(c.get_integer(&jh_c2)),
        )?;

        let (jl_c, jm_c) = (jl.clone(), jm.clone());
        node(
            g,
            &jn,
            &format!("Job {j} Line n: Allocation ratio"),
            "l / m rounded to 4 decimals",
            IT203B_CITE,
            &[&jl, &jm],
            move |c| {
                let nys_days = c.get_integer(&jl_c);
                let total_days = c.get_integer(&jm_c);
                if total_days <= 0 || nys_days <= 0 {
                    Value::Rate(Rate::ZERO)
                } else {
                    Value::Rate(crate::round_4_decimals(
                        Money::from_dollars(nys_days),
                        Money::from_dollars(total_days),
                    ))
                }
            },
        )?;

        let (jo_c, jn_c) = (jo.clone(), jn.clone());
        money(
            g,
            &jp,
            &format!("Job {j} Line p: NYS allocated wages"),
            "round_half_up(n * o)",
            IT203B_CITE,
            &[&jo, &jn],
            move |c| {
                let wages = c.get_money(&jo_c);
                let rate = c.get_rate(&jn_c).unwrap_or(Rate::ZERO);
                wages.mul_rate_dollars(rate)
            },
        )?;
    }

    money(
        g,
        "ny.it203b.sch_a.total_allocated_wages",
        "Total NYS allocated wages across jobs",
        "1p + 2p + 3p",
        IT203B_CITE,
        &[
            "ny.it203b.sch_a.1.l1p",
            "ny.it203b.sch_a.2.l2p",
            "ny.it203b.sch_a.3.l3p",
        ],
        |c| {
            c.get_money("ny.it203b.sch_a.1.l1p")
                + c.get_money("ny.it203b.sch_a.2.l2p")
                + c.get_money("ny.it203b.sch_a.3.l3p")
        },
    )?;

    // Page 2 Dual Column Lines 1..31
    transfer_money(
        g,
        "ny.it203.l1.fed",
        "Line 1 Fed: Wages, salaries, tips",
        "us.f1040.l1z",
        IT203_INC,
    )?;
    money(
        g,
        "ny.it203.l1.nys",
        "Line 1 NYS: Wages, salaries, tips",
        "Allocated wages from Form IT-203-B",
        IT203_INC,
        &[
            "ny.it203.l1.nys_override",
            "ny.it203b.sch_a.total_allocated_wages",
            "ny.wages.resident_period",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l1.nys_override");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it203b.sch_a.total_allocated_wages")
                    + c.get_money("ny.wages.resident_period")
            }
        },
    )?;

    transfer_money(
        g,
        "ny.it203.l2.fed",
        "Line 2 Fed: Taxable interest",
        "us.f1040.l2b",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l3.fed",
        "Line 3 Fed: Ordinary dividends",
        "us.f1040.l3b",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l4.fed",
        "Line 4 Fed: Taxable refunds",
        "us.sch1.l1",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l5.fed",
        "Line 5 Fed: Alimony received",
        "us.sch1.l2a",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l6.fed",
        "Line 6 Fed: Business income",
        "us.sch1.l3",
        IT203_INC,
    )?;
    money(
        g,
        "ny.it203.l7.fed",
        "Line 7 Fed: Capital gain",
        "From federal Form 1040 line 7",
        IT203_INC,
        &["us.f1040.l7", "us.f1040.l7a"],
        |c| {
            let direct = c.get_money("us.f1040.l7");
            if direct != Money::ZERO {
                direct
            } else {
                c.get_money("us.f1040.l7a")
            }
        },
    )?;
    transfer_money(
        g,
        "ny.it203.l8.fed",
        "Line 8 Fed: Other gains",
        "us.sch1.l4",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l9.fed",
        "Line 9 Fed: Taxable IRA",
        "us.f1040.l4b",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l10.fed",
        "Line 10 Fed: Pensions and annuities",
        "us.f1040.l5b",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l11.fed",
        "Line 11 Fed: Rental real estate, royalties, partnerships",
        "us.sch1.l5",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l12",
        "Line 12 Fed: Rental real estate in line 11",
        "us.sche.l26",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l13.fed",
        "Line 13 Fed: Farm income",
        "us.sch1.l6",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l14.fed",
        "Line 14 Fed: Unemployment compensation",
        "us.sch1.l7",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l15.fed",
        "Line 15 Fed: Taxable Social Security",
        "us.f1040.l6b",
        IT203_INC,
    )?;
    transfer_money(
        g,
        "ny.it203.l16.fed",
        "Line 16 Fed: Other income",
        "us.sch1.l9",
        IT203_INC,
    )?;

    money(
        g,
        "ny.it203.l17.fed",
        "Line 17 Fed: Total federal income",
        "sum(Lines 1..11, 13..16)",
        IT203_INC,
        &[
            "ny.it203.l1.fed",
            "ny.it203.l2.fed",
            "ny.it203.l3.fed",
            "ny.it203.l4.fed",
            "ny.it203.l5.fed",
            "ny.it203.l6.fed",
            "ny.it203.l7.fed",
            "ny.it203.l8.fed",
            "ny.it203.l9.fed",
            "ny.it203.l10.fed",
            "ny.it203.l11.fed",
            "ny.it203.l13.fed",
            "ny.it203.l14.fed",
            "ny.it203.l15.fed",
            "ny.it203.l16.fed",
        ],
        |c| {
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16]
                .iter()
                .map(|i| c.get_money(&format!("ny.it203.l{i}.fed")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it203.l17.nys",
        "Line 17 NYS: Total NYS income",
        "sum(Lines 1..11, 13..16)",
        IT203_INC,
        &[
            "ny.it203.l1.nys",
            "ny.it203.l2.nys",
            "ny.it203.l3.nys",
            "ny.it203.l4.nys",
            "ny.it203.l5.nys",
            "ny.it203.l6.nys",
            "ny.it203.l7.nys",
            "ny.it203.l8.nys",
            "ny.it203.l9.nys",
            "ny.it203.l10.nys",
            "ny.it203.l11.nys",
            "ny.it203.l13.nys",
            "ny.it203.l14.nys",
            "ny.it203.l15.nys",
            "ny.it203.l16.nys",
        ],
        |c| {
            [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 14, 15, 16]
                .iter()
                .map(|i| c.get_money(&format!("ny.it203.l{i}.nys")))
                .sum()
        },
    )?;

    transfer_money(
        g,
        "ny.it203.l18.fed",
        "Line 18 Fed: Total federal adjustments",
        "us.sch1.l26",
        IT203_INC,
    )?;

    money(
        g,
        "ny.it203.l19.fed",
        "Line 19 Fed: Federal adjusted gross income",
        "Line 17 Fed - Line 18 Fed (or us.f1040.l11b when summary-level test omits income breakdown)",
        IT203_INC,
        &["ny.it203.l17.fed", "ny.it203.l18.fed", "us.f1040.l11b"],
        |c| {
            let computed = c.get_money("ny.it203.l17.fed") - c.get_money("ny.it203.l18.fed");
            if computed != Money::ZERO || c.get("us.f1040.l11b").is_absent() {
                computed
            } else {
                c.get_money("us.f1040.l11b")
            }
        },
    )?;
    money(
        g,
        "ny.it203.l19.nys",
        "Line 19 NYS: NYS adjusted gross income",
        "Line 17 NYS - Line 18 NYS",
        IT203_INC,
        &["ny.it203.l17.nys", "ny.it203.l18.nys"],
        |c| c.get_money("ny.it203.l17.nys") - c.get_money("ny.it203.l18.nys"),
    )?;

    money(
        g,
        "ny.it203.l23.fed",
        "Line 23 Fed: Add lines 19 through 22",
        "sum(Lines 19..22)",
        IT203_ADDSUB,
        &[
            "ny.it203.l19.fed",
            "ny.it203.l20.fed",
            "ny.it203.l21.fed",
            "ny.it203.l22.fed",
        ],
        |c| {
            c.get_money("ny.it203.l19.fed")
                + c.get_money("ny.it203.l20.fed")
                + c.get_money("ny.it203.l21.fed")
                + c.get_money("ny.it203.l22.fed")
        },
    )?;
    money(
        g,
        "ny.it203.l23.nys",
        "Line 23 NYS: Add lines 19 through 22",
        "sum(Lines 19..22)",
        IT203_ADDSUB,
        &[
            "ny.it203.l19.nys",
            "ny.it203.l20.nys",
            "ny.it203.l21.nys",
            "ny.it203.l22.nys",
        ],
        |c| {
            c.get_money("ny.it203.l19.nys")
                + c.get_money("ny.it203.l20.nys")
                + c.get_money("ny.it203.l21.nys")
                + c.get_money("ny.it203.l22.nys")
        },
    )?;

    transfer_money(
        g,
        "ny.it203.l24.fed",
        "Line 24 Fed: Taxable state refunds",
        "ny.it203.l4.fed",
        IT203_ADDSUB,
    )?;
    transfer_money(
        g,
        "ny.it203.l24.nys",
        "Line 24 NYS: Taxable state refunds",
        "ny.it203.l4.nys",
        IT203_ADDSUB,
    )?;
    transfer_money(
        g,
        "ny.it203.l26.fed",
        "Line 26 Fed: Taxable Social Security",
        "ny.it203.l15.fed",
        IT203_ADDSUB,
    )?;
    transfer_money(
        g,
        "ny.it203.l26.nys",
        "Line 26 NYS: Taxable Social Security",
        "ny.it203.l15.nys",
        IT203_ADDSUB,
    )?;

    money(
        g,
        "ny.it203.l30.fed",
        "Line 30 Fed: Total subtractions",
        "sum(Lines 24..29)",
        IT203_ADDSUB,
        &[
            "ny.it203.l24.fed",
            "ny.it203.l25.fed",
            "ny.it203.l26.fed",
            "ny.it203.l27.fed",
            "ny.it203.l28.fed",
            "ny.it203.l29.fed",
        ],
        |c| {
            c.get_money("ny.it203.l24.fed")
                + c.get_money("ny.it203.l25.fed")
                + c.get_money("ny.it203.l26.fed")
                + c.get_money("ny.it203.l27.fed")
                + c.get_money("ny.it203.l28.fed")
                + c.get_money("ny.it203.l29.fed")
        },
    )?;
    money(
        g,
        "ny.it203.l30.nys",
        "Line 30 NYS: Total subtractions",
        "sum(Lines 24..29)",
        IT203_ADDSUB,
        &[
            "ny.it203.l24.nys",
            "ny.it203.l25.nys",
            "ny.it203.l26.nys",
            "ny.it203.l27.nys",
            "ny.it203.l28.nys",
            "ny.it203.l29.nys",
        ],
        |c| {
            c.get_money("ny.it203.l24.nys")
                + c.get_money("ny.it203.l25.nys")
                + c.get_money("ny.it203.l26.nys")
                + c.get_money("ny.it203.l27.nys")
                + c.get_money("ny.it203.l28.nys")
                + c.get_money("ny.it203.l29.nys")
        },
    )?;

    money(
        g,
        "ny.it203.l31.fed",
        "Line 31 Fed: Federal NYAGI",
        "Line 23 Fed - Line 30 Fed",
        IT203_ADDSUB,
        &["ny.it203.l23.fed", "ny.it203.l30.fed"],
        |c| c.get_money("ny.it203.l23.fed") - c.get_money("ny.it203.l30.fed"),
    )?;
    money(
        g,
        "ny.it203.l31.nys",
        "Line 31 NYS: NYS NYAGI",
        "Line 23 NYS - Line 30 NYS",
        IT203_ADDSUB,
        &["ny.it203.l23.nys", "ny.it203.l30.nys"],
        |c| c.get_money("ny.it203.l23.nys") - c.get_money("ny.it203.l30.nys"),
    )?;

    transfer_money(
        g,
        "ny.it203.l32",
        "Line 32: Federal NYAGI transfer",
        "ny.it203.l31.fed",
        IT203_ADDSUB,
    )?;

    // Page 3: Tax Calculation, Deductions & Income Percentage
    money(
        g,
        "ny.it203.l33",
        "Line 33: Standard or itemized deduction",
        "Greater of 2026 standard deduction or Form IT-196 itemized deduction",
        IT203_TAX,
        &[
            "ny.deduction_choice",
            "us.filing_status",
            "ny.filing_status",
            "ny.it203.item_c",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.it196.l49",
            "ny.mfs_spouse_itemizes",
        ],
        |c| {
            let st = status(c);
            let is_dep = c.get_bool("ny.it203.item_c")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let standard = Params::load().standard_deduction.for_status(st, is_dep);
            let itemized = c.get_money("ny.it196.l49");
            if st == FilingStatus::Mfs && c.get_bool("ny.mfs_spouse_itemizes") {
                return itemized;
            }
            match c.get_str("ny.deduction_choice") {
                Some("itemized") => itemized,
                Some("standard") => standard,
                _ => standard.max(itemized),
            }
        },
    )?;

    node(
        g,
        "ny.it203.l33.standard",
        "Line 33 checkbox: Standard deduction",
        "Selected if standard",
        IT203_TAX,
        &["ny.it203.l33", "ny.it196.l49", "ny.deduction_choice"],
        |c| {
            let choice = c.get_str("ny.deduction_choice");
            let itemized = c.get_money("ny.it196.l49");
            let l33 = c.get_money("ny.it203.l33");
            Value::Bool(choice != Some("itemized") && (l33 > itemized || itemized == Money::ZERO))
        },
    )?;
    node(
        g,
        "ny.it203.l33.itemized",
        "Line 33 checkbox: Itemized deduction",
        "Selected if itemized",
        IT203_TAX,
        &["ny.it203.l33", "ny.it196.l49", "ny.deduction_choice"],
        |c| {
            let choice = c.get_str("ny.deduction_choice");
            let itemized = c.get_money("ny.it196.l49");
            let l33 = c.get_money("ny.it203.l33");
            Value::Bool(
                (choice == Some("itemized") || itemized > Money::ZERO)
                    && l33 == itemized
                    && itemized > Money::ZERO,
            )
        },
    )?;

    money(
        g,
        "ny.it203.l34",
        "Line 34: Line 32 minus Line 33",
        "max(0, Line 32 - Line 33)",
        IT203_TAX,
        &["ny.it203.l32", "ny.it203.l33"],
        |c| (c.get_money("ny.it203.l32") - c.get_money("ny.it203.l33")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l35",
        "Line 35: Dependent exemptions",
        "Item I count * $1,000",
        IT203_TAX,
        &["ny.it203.item_i_count"],
        |c| {
            let deps = c.get_integer("ny.it203.item_i_count").max(0);
            let amt = Params::load().dependent_exemption.amount_per_dependent;
            Money::from_cents(amt.cents() * deps)
        },
    )?;

    money(
        g,
        "ny.it203.l36",
        "Line 36: Taxable income",
        "max(0, Line 34 - Line 35)",
        IT203_TAX,
        &["ny.it203.l34", "ny.it203.l35"],
        |c| (c.get_money("ny.it203.l34") - c.get_money("ny.it203.l35")).non_negative(),
    )?;

    transfer_money(
        g,
        "ny.it203.l37",
        "Line 37: Taxable income transfer",
        "ny.it203.l36",
        IT203_TAX,
    )?;

    money(
        g,
        "ny.it203.l38",
        "Line 38: NYS personal income tax (2026 rate reductions & worksheets)",
        "crate::nys_tax(status, l32, l37)",
        IT203_TAX,
        &[
            "ny.it203.l32",
            "ny.it203.l37",
            "us.filing_status",
            "ny.filing_status",
        ],
        |c| {
            crate::nys_tax(
                status(c),
                c.get_money("ny.it203.l32"),
                c.get_money("ny.it203.l37"),
            )
        },
    )?;

    money(
        g,
        "ny.it203.l39",
        "Line 39: NYS household credit",
        "crate::nys_household_credit",
        IT203_TAX,
        &[
            "ny.it203.l19.fed",
            "us.filing_status",
            "ny.filing_status",
            "ny.it203.item_i_count",
            "ny.it203.item_c",
            "us.taxpayer.can_be_claimed_as_dependent",
            "ny.mfs_spouse_federal_agi",
            "ny.mfs_spouse_dependents_count",
        ],
        |c| {
            let st = status(c);
            let fed_agi = c.get_money("ny.it203.l19.fed");
            let deps = c.get_integer("ny.it203.item_i_count").max(0) as usize;
            let is_dep = c.get_bool("ny.it203.item_c")
                || c.get_bool("us.taxpayer.can_be_claimed_as_dependent");
            let mfs_spouse_agi = c.get("ny.mfs_spouse_federal_agi").as_money();
            let mfs_spouse_deps = c
                .get("ny.mfs_spouse_dependents_count")
                .as_integer()
                .map(|n| n.max(0) as usize);
            crate::nys_household_credit(st, fed_agi, deps, is_dep, mfs_spouse_agi, mfs_spouse_deps)
        },
    )?;

    money(
        g,
        "ny.it203.l40",
        "Line 40: Tax after household credit",
        "max(0, Line 38 - Line 39)",
        IT203_TAX,
        &["ny.it203.l38", "ny.it203.l39"],
        |c| (c.get_money("ny.it203.l38") - c.get_money("ny.it203.l39")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l41",
        "Line 41: NYS child and dependent care credit (IT-216 unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_TAX,
        &["ny.it203.l41", "ny.it203.required", "ny.residency"],
        |c| {
            unsupported_when_it203_nonzero(
                c,
                c.get_money("ny.it203.l41"),
                "ny.it203.l41",
                "Form IT-216 NYS child and dependent care credit on Form IT-203 is unsupported in TY2026",
                IT203_TAX,
            )
        },
    )?;
    money(
        g,
        "ny.it203.l42",
        "Line 42: Tax after child care credit",
        "max(0, Line 40 - Line 41)",
        IT203_TAX,
        &["ny.it203.l40", "ny.it203.l41"],
        |c| (c.get_money("ny.it203.l40") - c.get_money("ny.it203.l41")).non_negative(),
    )?;
    money(
        g,
        "ny.it203.l43",
        "Line 43: NYS earned income credit (IT-215 on IT-203 unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_TAX,
        &["ny.it203.l43", "ny.it203.required", "ny.residency"],
        |c| {
            unsupported_when_it203_nonzero(
                c,
                c.get_money("ny.it203.l43"),
                "ny.it203.l43",
                "Form IT-215 nonrefundable EIC on Form IT-203 is unsupported in TY2026",
                IT203_TAX,
            )
        },
    )?;
    money(
        g,
        "ny.it203.l44",
        "Line 44: Base tax",
        "max(0, Line 42 - Line 43)",
        IT203_TAX,
        &["ny.it203.l42", "ny.it203.l43"],
        |c| (c.get_money("ny.it203.l42") - c.get_money("ny.it203.l43")).non_negative(),
    )?;

    node(
        g,
        "ny.it203.l45",
        "Line 45: Income percentage",
        "Line 31 NYS / Line 31 Fed (4 decimals)",
        IT203_TAX,
        &["ny.it203.l31.fed", "ny.it203.l31.nys"],
        |c| {
            let fed = c.get_money("ny.it203.l31.fed");
            let nys = c.get_money("ny.it203.l31.nys");
            if fed <= Money::ZERO || nys <= Money::ZERO {
                Value::Rate(Rate::ZERO)
            } else {
                Value::Rate(crate::round_4_decimals(nys, fed))
            }
        },
    )?;

    money(
        g,
        "ny.it203.l46",
        "Line 46: Allocated NYS tax",
        "round_half_up(Line 44 * Line 45)",
        IT203_TAX,
        &["ny.it203.l44", "ny.it203.l45"],
        |c| {
            let base_tax = c.get_money("ny.it203.l44");
            let rate = c.get_rate("ny.it203.l45").unwrap_or(Rate::ZERO);
            base_tax.mul_rate_dollars(rate)
        },
    )?;

    money(
        g,
        "ny.it203.l47",
        "Line 47: NYS nonrefundable credits",
        "Form IT-203-ATT Line 8",
        IT203_TAX,
        &["ny.it203.l47_override", "ny.it203att.l8"],
        |c| {
            let direct = c.get_money("ny.it203.l47_override");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it203att.l8")
            }
        },
    )?;
    money(
        g,
        "ny.it203.l48",
        "Line 48: Tax after nonrefundable credits",
        "max(0, Line 46 - Line 47)",
        IT203_TAX,
        &["ny.it203.l46", "ny.it203.l47"],
        |c| (c.get_money("ny.it203.l46") - c.get_money("ny.it203.l47")).non_negative(),
    )?;
    money(
        g,
        "ny.it203.l49",
        "Line 49: Net other New York State taxes",
        "Form IT-203-ATT Line 33",
        IT203_TAX,
        &["ny.it203.l49_override", "ny.it203att.l33"],
        |c| {
            let direct = c.get_money("ny.it203.l49_override");
            if direct > Money::ZERO {
                direct
            } else {
                c.get_money("ny.it203att.l33")
            }
        },
    )?;
    money(
        g,
        "ny.it203.l50",
        "Line 50: Total New York State taxes",
        "Line 48 + Line 49",
        IT203_TAX,
        &["ny.it203.l48", "ny.it203.l49"],
        |c| c.get_money("ny.it203.l48") + c.get_money("ny.it203.l49"),
    )?;

    // Local Taxes (Lines 51..58)
    money(
        g,
        "ny.it203.l51",
        "Line 51: Part-year NYC resident tax",
        "ny.it203.l51_override, Form IT-360.1 Line 55, or ny.nyc.part_year_tax_it360_1",
        IT203_LOCAL,
        &[
            "ny.it203.l51_override",
            "ny.it360_1.l55",
            "ny.nyc.part_year_tax_it360_1",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l51_override");
            if direct > Money::ZERO {
                direct
            } else {
                let it360 = c.get_money("ny.it360_1.l55");
                if it360 > Money::ZERO {
                    it360
                } else {
                    c.get_money("ny.nyc.part_year_tax_it360_1")
                }
            }
        },
    )?;
    money(
        g,
        "ny.it203.l52",
        "Line 52: Part-year NYC child care credit (IT-216 unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_LOCAL,
        &["ny.it203.l52", "ny.it203.required", "ny.residency"],
        |c| {
            unsupported_when_it203_nonzero(
                c,
                c.get_money("ny.it203.l52"),
                "ny.it203.l52",
                "Form IT-216 NYC child care credit is unsupported in TY2026",
                IT203_LOCAL,
            )
        },
    )?;
    money(
        g,
        "ny.it203.l52a",
        "Line 52a: Net part-year NYC resident tax",
        "max(0, Line 51 - Line 52)",
        IT203_LOCAL,
        &["ny.it203.l51", "ny.it203.l52"],
        |c| (c.get_money("ny.it203.l51") - c.get_money("ny.it203.l52")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l52b",
        "Line 52b: MCTMT net earnings Zone 1",
        "ny.it203.l52b_override (> $150,000) or ny.it201.l54a",
        IT203_LOCAL,
        &["ny.it203.l52b_override", "ny.it201.l54a"],
        |c| {
            let direct = c.get_money("ny.it203.l52b_override");
            if direct > Money::ZERO {
                if direct > Params::load().mctmt.net_earnings_threshold {
                    direct
                } else {
                    Money::ZERO
                }
            } else {
                c.get_money("ny.it201.l54a")
            }
        },
    )?;
    money(
        g,
        "ny.it203.l52c",
        "Line 52c: MCTMT net earnings Zone 2",
        "ny.it203.l52c_override (> $150,000) or ny.it201.l54b",
        IT203_LOCAL,
        &["ny.it203.l52c_override", "ny.it201.l54b"],
        |c| {
            let direct = c.get_money("ny.it203.l52c_override");
            if direct > Money::ZERO {
                if direct > Params::load().mctmt.net_earnings_threshold {
                    direct
                } else {
                    Money::ZERO
                }
            } else {
                c.get_money("ny.it201.l54b")
            }
        },
    )?;
    money(
        g,
        "ny.it203.l52d",
        "Line 52d: MCTMT Zone 1 tax",
        "round_half_up(Line 52b * 0.60%)",
        IT203_LOCAL,
        &["ny.it203.l52b"],
        |c| {
            c.get_money("ny.it203.l52b")
                .mul_rate_dollars(Params::load().mctmt.zone1_rate)
        },
    )?;
    money(
        g,
        "ny.it203.l52e",
        "Line 52e: MCTMT Zone 2 tax",
        "round_half_up(Line 52c * 0.34%)",
        IT203_LOCAL,
        &["ny.it203.l52c"],
        |c| {
            c.get_money("ny.it203.l52c")
                .mul_rate_dollars(Params::load().mctmt.zone2_rate)
        },
    )?;
    money(
        g,
        "ny.it203.l52f",
        "Line 52f: Total MCTMT",
        "Line 52d + Line 52e",
        IT203_LOCAL,
        &["ny.it203.l52d", "ny.it203.l52e"],
        |c| c.get_money("ny.it203.l52d") + c.get_money("ny.it203.l52e"),
    )?;

    money(
        g,
        "ny.it203.l53",
        "Line 53: Yonkers nonresident earnings tax (Form Y-203)",
        "Form Y-203 Line 6 (or direct override), $0 if full-year Yonkers resident",
        IT203_LOCAL,
        &[
            "ny.it203.l53_override",
            "ny.yonkers_nonresident_earnings_tax",
            "ny.yonkers.nonresident_earnings_tax_y203",
            "ny.y203.l6",
            "ny.yonkers.full_year_resident",
            "ny.yonkers.months_lived_taxpayer",
            "ny.yonkers.months_lived_spouse",
            "ny.filing_status",
            "us.filing_status",
        ],
        |c| {
            if crate::yonkers::is_yonkers_full_year_resident(c) {
                return Money::ZERO;
            }
            let direct = c.get_money("ny.it203.l53_override")
                + c.get_money("ny.yonkers_nonresident_earnings_tax")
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
        "ny.it203.l54",
        "Line 54: Part-year Yonkers resident surcharge",
        "ny.it203.l54_override, Form IT-360.1 Line 77, or ny.yonkers.part_year_surcharge_it360_1",
        IT203_LOCAL,
        &[
            "ny.it203.l54_override",
            "ny.it360_1.l77",
            "ny.yonkers.part_year_surcharge_it360_1",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l54_override");
            if direct > Money::ZERO {
                direct
            } else {
                let it360 = c.get_money("ny.it360_1.l77");
                if it360 > Money::ZERO {
                    it360
                } else {
                    c.get_money("ny.yonkers.part_year_surcharge_it360_1")
                }
            }
        },
    )?;

    money(
        g,
        "ny.it203.l55",
        "Line 55: Total NYC/Yonkers taxes & MCTMT",
        "sum(Lines 52a, 52f, 53, 54)",
        IT203_LOCAL,
        &[
            "ny.it203.l52a",
            "ny.it203.l52f",
            "ny.it203.l53",
            "ny.it203.l54",
        ],
        |c| {
            c.get_money("ny.it203.l52a")
                + c.get_money("ny.it203.l52f")
                + c.get_money("ny.it203.l53")
                + c.get_money("ny.it203.l54")
        },
    )?;

    money(
        g,
        "ny.it203.l56",
        "Line 56: Sales or use tax",
        "ny.it203.l56_override or ny.sales_use_tax",
        IT203_LOCAL,
        &["ny.it203.l56_override", "ny.sales_use_tax"],
        |c| {
            let v = c.get_money("ny.it203.l56_override");
            if v > Money::ZERO {
                v
            } else {
                c.get_money("ny.sales_use_tax")
            }
        },
    )?;

    money(
        g,
        "ny.it203.l57",
        "Line 57: Voluntary contributions (Form IT-227 unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_LOCAL,
        &[
            "ny.it203.l57_override",
            "ny.voluntary_contributions_it227",
            "ny.it203.required",
            "ny.residency",
        ],
        |c| {
            let v = c.get_money("ny.it203.l57_override")
                + c.get_money("ny.voluntary_contributions_it227");
            unsupported_when_it203_nonzero(
                c,
                v,
                "ny.it203.l57",
                "Voluntary contributions (Form IT-227) are unsupported in TY2026",
                IT203_LOCAL,
            )
        },
    )?;

    money(
        g,
        "ny.it203.l58",
        "Line 58: Total taxes and contributions",
        "Line 50 + Line 55 + Line 56 + Line 57",
        IT203_LOCAL,
        &[
            "ny.it203.l50",
            "ny.it203.l55",
            "ny.it203.l56",
            "ny.it203.l57",
        ],
        |c| {
            c.get_money("ny.it203.l50")
                + c.get_money("ny.it203.l55")
                + c.get_money("ny.it203.l56")
                + c.get_money("ny.it203.l57")
        },
    )?;

    // Page 4: Payments, Credits, Refund & Owed
    transfer_money(
        g,
        "ny.it203.l59",
        "Line 59: Total tax transferred",
        "ny.it203.l58",
        IT203_PMT,
    )?;
    transfer_money(
        g,
        "ny.it203.l61",
        "Line 61: Other refundable credits",
        "ny.it203att.l17",
        IT203_PMT,
    )?;

    money(
        g,
        "ny.it203.l62",
        "Line 62: Total NYS tax withheld",
        "Sum of state withholding on W-2, 1099, W-2G",
        IT203_PMT,
        &[
            "ny.it203.required",
            "ny.residency",
            "ny.it203.l62_override",
            "ny.withholding.taxpayer",
            "ny.withholding.spouse",
            "us.w2.*.box17",
            "us.w2.*.box15",
            "us.1099-r.*.box14",
            "us.1099-r.*.box15",
            "us.1099-g.*.box11",
            "us.1099-g.*.box10a",
            "us.w2g.*.box15",
            "us.w2g.*.box13",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l62_override");
            if direct > Money::ZERO {
                return direct;
            }
            let mut withheld =
                c.get_money("ny.withholding.taxpayer") + c.get_money("ny.withholding.spouse");
            let doc_specs = [
                ("W-2", "us.w2.*.box17", ".box17", ".box15", "box 15"),
                ("1099-R", "us.1099-r.*.box14", ".box14", ".box15", "box 15"),
                (
                    "1099-G",
                    "us.1099-g.*.box11",
                    ".box11",
                    ".box10a",
                    "box 10a",
                ),
                ("W-2G", "us.w2g.*.box15", ".box15", ".box13", "box 13"),
            ];
            for (doc_name, pattern, tax_box, state_box, box_label) in doc_specs {
                for (tax_id, v) in c.query(pattern) {
                    let state_id = tax_id.replace(tax_box, state_box);
                    match c.get_str(&state_id) {
                        Some(s) if s.eq_ignore_ascii_case("NY") => {
                            withheld += v.as_money().unwrap_or(Money::ZERO);
                        }
                        None if is_it203_active(c)
                            && v.as_money().is_some_and(|m| !m.is_zero()) =>
                        {
                            c.emit_unsupported(
                                format!("{doc_name} state withholding requires {box_label} to identify New York"),
                                vec![state_id],
                                Some(IT203_PMT.into()),
                            );
                        }
                        _ => {}
                    }
                }
            }
            withheld
        },
    )?;

    money(
        g,
        "ny.it203.l63",
        "Line 63: Total NYC tax withheld",
        "Sum of NYC local tax withheld",
        IT203_PMT,
        &[
            "ny.it203.l63_override",
            "ny.withholding.nyc",
            "ny.nyc.withholding",
            "us.w2.*.box19",
            "us.w2.*.box20",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l63_override");
            if direct > Money::ZERO {
                return direct;
            }
            let mut withheld =
                c.get_money("ny.withholding.nyc") + c.get_money("ny.nyc.withholding");
            for (tax_id, v) in c.query("us.w2.*.box19") {
                let loc_id = tax_id.replace(".box19", ".box20");
                if let Some(s) = c.get_str(&loc_id)
                    && (s.eq_ignore_ascii_case("NYC") || s.eq_ignore_ascii_case("NEW YORK"))
                {
                    withheld += v.as_money().unwrap_or(Money::ZERO);
                }
            }
            withheld
        },
    )?;

    money(
        g,
        "ny.it203.l64",
        "Line 64: Total Yonkers tax withheld",
        "Sum of Yonkers local tax withheld",
        IT203_PMT,
        &[
            "ny.it203.l64_override",
            "ny.withholding.yonkers",
            "ny.yonkers.withholding",
            "us.w2.*.box19",
            "us.w2.*.box20",
        ],
        |c| {
            let direct = c.get_money("ny.it203.l64_override");
            if direct > Money::ZERO {
                return direct;
            }
            let mut withheld =
                c.get_money("ny.withholding.yonkers") + c.get_money("ny.yonkers.withholding");
            for (tax_id, v) in c.query("us.w2.*.box19") {
                let loc_id = tax_id.replace(".box19", ".box20");
                if let Some(s) = c.get_str(&loc_id)
                    && (s.eq_ignore_ascii_case("YONKERS") || s.eq_ignore_ascii_case("YNK"))
                {
                    withheld += v.as_money().unwrap_or(Money::ZERO);
                }
            }
            withheld
        },
    )?;

    money(
        g,
        "ny.it203.l65",
        "Line 65: Estimated tax and extension payments",
        "2026 estimated tax payments + 2025 applied overpayment + Form IT-370 payment",
        IT203_PMT,
        &[
            "ny.it203.l65_override",
            "ny.estimated_payments_made",
            "ny.prior_year_overpayment_applied",
            "ny.extension_payment_it370",
        ],
        |c| {
            c.get_money("ny.it203.l65_override")
                + c.get_money("ny.estimated_payments_made")
                + c.get_money("ny.prior_year_overpayment_applied")
                + c.get_money("ny.extension_payment_it370")
        },
    )?;

    money(
        g,
        "ny.it203.l66",
        "Line 66: Total payments",
        "sum(Lines 60..65)",
        IT203_PMT,
        &[
            "ny.it203.l60",
            "ny.it203.l60a",
            "ny.it203.l60b",
            "ny.it203.l61",
            "ny.it203.l62",
            "ny.it203.l63",
            "ny.it203.l64",
            "ny.it203.l65",
        ],
        |c| {
            c.get_money("ny.it203.l60")
                + c.get_money("ny.it203.l60a")
                + c.get_money("ny.it203.l60b")
                + c.get_money("ny.it203.l61")
                + c.get_money("ny.it203.l62")
                + c.get_money("ny.it203.l63")
                + c.get_money("ny.it203.l64")
                + c.get_money("ny.it203.l65")
        },
    )?;

    money(
        g,
        "ny.it203.l67",
        "Line 67: Amount overpaid",
        "max(0, Line 66 - Line 59)",
        IT203_BAL,
        &["ny.it203.l59", "ny.it203.l66"],
        |c| (c.get_money("ny.it203.l66") - c.get_money("ny.it203.l59")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l68",
        "Line 68: Amount available for refund",
        "max(0, Line 67 - Line 69)",
        IT203_BAL,
        &["ny.it203.l67", "ny.it203.l69"],
        |c| (c.get_money("ny.it203.l67") - c.get_money("ny.it203.l69")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l68b",
        "Line 68b: Total refund after 529 deposit",
        "max(0, Line 68 - Line 68a)",
        IT203_BAL,
        &["ny.it203.l68", "ny.it203.l68a"],
        |c| (c.get_money("ny.it203.l68") - c.get_money("ny.it203.l68a")).non_negative(),
    )?;

    money(
        g,
        "ny.it203.l71",
        "Line 71: Estimated tax penalty (Form IT-2105.9 unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_BAL,
        &[
            "ny.it203.l71_override",
            "ny.estimated_tax_penalty_it2105_9",
            "ny.it203.required",
            "ny.residency",
        ],
        |c| {
            let v = c.get_money("ny.it203.l71_override")
                + c.get_money("ny.estimated_tax_penalty_it2105_9");
            unsupported_when_it203_nonzero(
                c,
                v,
                "ny.it203.l71",
                "Form IT-2105.9 estimated tax penalty is unsupported in TY2026",
                IT203_BAL,
            )
        },
    )?;

    money(
        g,
        "ny.it203.l72",
        "Line 72: Other penalties and interest (unsupported)",
        "Unsupported when non-zero; absent = 0",
        IT203_BAL,
        &[
            "ny.it203.l72_override",
            "ny.other_penalties_and_interest",
            "ny.it203.required",
            "ny.residency",
        ],
        |c| {
            let v = c.get_money("ny.it203.l72_override")
                + c.get_money("ny.other_penalties_and_interest");
            unsupported_when_it203_nonzero(
                c,
                v,
                "ny.it203.l72",
                "Other penalties and interest on Form IT-203 are unsupported in TY2026",
                IT203_BAL,
            )
        },
    )?;

    money(
        g,
        "ny.it203.l70",
        "Line 70: Amount you owe",
        "max(0, Line 59 + Line 71 + Line 72 - Line 66)",
        IT203_BAL,
        &[
            "ny.it203.l59",
            "ny.it203.l66",
            "ny.it203.l71",
            "ny.it203.l72",
        ],
        |c| {
            (c.get_money("ny.it203.l59")
                + c.get_money("ny.it203.l71")
                + c.get_money("ny.it203.l72")
                - c.get_money("ny.it203.l66"))
            .non_negative()
        },
    )?;

    money(
        g,
        "ny.it203.refund_or_owed",
        "Form IT-203 refund or amount owed",
        "Line 68b minus Line 70",
        IT203_BAL,
        &["ny.it203.l68b", "ny.it203.l70"],
        |c| c.get_money("ny.it203.l68b") - c.get_money("ny.it203.l70"),
    )?;

    // Form IT-203-ATT Summary Lines
    money(
        g,
        "ny.it203att.l8",
        "Form IT-203-ATT Line 8: Total nonrefundable credits",
        "sum(Lines 1..7)",
        IT203ATT_CITE,
        &[
            "ny.it203att.l1",
            "ny.it203att.l2",
            "ny.it203att.l3",
            "ny.it203att.l4",
            "ny.it203att.l5",
            "ny.it203att.l6",
            "ny.it203att.l7",
        ],
        |c| {
            (1..=7)
                .map(|i| c.get_money(&format!("ny.it203att.l{i}")))
                .sum()
        },
    )?;
    money(
        g,
        "ny.it203att.l13",
        "Form IT-203-ATT Line 13: Subtotal refundable credits",
        "sum(Lines 9..12)",
        IT203ATT_CITE,
        &[
            "ny.it203att.l9",
            "ny.it203att.l9a",
            "ny.it203att.l10",
            "ny.it203att.l11",
            "ny.it203att.l12",
        ],
        |c| {
            c.get_money("ny.it203att.l9")
                + c.get_money("ny.it203att.l9a")
                + c.get_money("ny.it203att.l10")
                + c.get_money("ny.it203att.l11")
                + c.get_money("ny.it203att.l12")
        },
    )?;
    money(
        g,
        "ny.it203att.l17",
        "Form IT-203-ATT Line 17: Total refundable credits",
        "sum(Lines 13..16a)",
        IT203ATT_CITE,
        &[
            "ny.it203att.l13",
            "ny.it203att.l14",
            "ny.it203att.l15",
            "ny.it203att.l16",
            "ny.it203att.l16a",
        ],
        |c| {
            c.get_money("ny.it203att.l13")
                + c.get_money("ny.it203att.l14")
                + c.get_money("ny.it203att.l15")
                + c.get_money("ny.it203att.l16")
                + c.get_money("ny.it203att.l16a")
        },
    )?;
    money(
        g,
        "ny.it203att.l20",
        "Form IT-203-ATT Line 20",
        "Line 18 + Line 19",
        IT203ATT_CITE,
        &["ny.it203att.l18", "ny.it203att.l19"],
        |c| c.get_money("ny.it203att.l18") + c.get_money("ny.it203att.l19"),
    )?;
    transfer_money(
        g,
        "ny.it203att.l21",
        "Form IT-203-ATT Line 21",
        "ny.it203.l47",
        IT203ATT_CITE,
    )?;
    transfer_money(
        g,
        "ny.it203att.l22",
        "Form IT-203-ATT Line 22",
        "ny.it203.l46",
        IT203ATT_CITE,
    )?;
    money(
        g,
        "ny.it203att.l23",
        "Form IT-203-ATT Line 23",
        "max(0, Line 21 - Line 22)",
        IT203ATT_CITE,
        &["ny.it203att.l21", "ny.it203att.l22"],
        |c| (c.get_money("ny.it203att.l21") - c.get_money("ny.it203att.l22")).non_negative(),
    )?;
    money(
        g,
        "ny.it203att.l24",
        "Form IT-203-ATT Line 24",
        "max(0, Line 20 - Line 23)",
        IT203ATT_CITE,
        &["ny.it203att.l20", "ny.it203att.l23"],
        |c| (c.get_money("ny.it203att.l20") - c.get_money("ny.it203att.l23")).non_negative(),
    )?;
    money(
        g,
        "ny.it203att.l27",
        "Form IT-203-ATT Line 27",
        "max(0, Line 25 - Line 26)",
        IT203ATT_CITE,
        &["ny.it203att.l25", "ny.it203att.l26"],
        |c| (c.get_money("ny.it203att.l25") - c.get_money("ny.it203att.l26")).non_negative(),
    )?;
    money(
        g,
        "ny.it203att.l29",
        "Form IT-203-ATT Line 29",
        "Line 24 + Line 27",
        IT203ATT_CITE,
        &["ny.it203att.l24", "ny.it203att.l27"],
        |c| c.get_money("ny.it203att.l24") + c.get_money("ny.it203att.l27"),
    )?;
    money(
        g,
        "ny.it203att.l31",
        "Form IT-203-ATT Line 31",
        "max(0, Line 29 - Line 30)",
        IT203ATT_CITE,
        &["ny.it203att.l29", "ny.it203att.l30"],
        |c| (c.get_money("ny.it203att.l29") - c.get_money("ny.it203att.l30")).non_negative(),
    )?;
    money(
        g,
        "ny.it203att.l33",
        "Form IT-203-ATT Line 33: Net other NYS taxes",
        "max(0, Line 31 - Line 32)",
        IT203ATT_CITE,
        &["ny.it203att.l31", "ny.it203att.l32"],
        |c| (c.get_money("ny.it203att.l31") - c.get_money("ny.it203att.l32")).non_negative(),
    )?;

    Ok(())
}

/// Registers Form IT-203 nonresident/part-year interview questions.
pub fn interview(registry: &mut InterviewRegistry) {
    for (id, kind, label) in [
        (
            "ny.wages.resident_period",
            QuestionKind::Money,
            "Form IT-203 Line 1 NYS: Wages earned during NY resident period",
        ),
        (
            "ny.it203.l1.nys_override",
            QuestionKind::Money,
            "Form IT-203 Line 1 NYS: Total New York State wages override",
        ),
        (
            "ny.it203b.sch_a.1.l1i",
            QuestionKind::Count,
            "Form IT-203-B Schedule A Job 1: Days worked outside New York State",
        ),
        (
            "ny.it203b.sch_a.1.l1o",
            QuestionKind::Money,
            "Form IT-203-B Schedule A Job 1: Wages to allocate",
        ),
    ] {
        registry.register_question(
            QuestionDef::new(id, kind, "new_york", label).with_citation(IT203_INC),
        );
    }
}
