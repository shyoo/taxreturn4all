//! Schedule H (Form 1040) — Household Employment Taxes (`irs.dft.f1040sh.2026`,
//! `irs.dft.i1040sh.2026`, `irs.p926.2026`, `irs.p15.2026`, `irs.dft.f1040s2.2026`).
//!
//! Computes TY2026 Social Security (`12.4%` up to `$184,500`), Medicare (`2.9%`),
//! Additional Medicare Tax withholding (`0.9% > $200,000`), FIT withheld, and
//! FUTA (`0.6%` net up to `$7,000` per employee) for `taxpayer` and `spouse`,
//! routing the combined total to `us.sch2.l17a`.

use std::collections::BTreeSet;

use super::{bool_node, money, text_node, unsupported};
use crate::{Phase4Params, SchHParams};
use t4a_graph::{Date, EvalContext, Graph, GraphError};
use t4a_money::{ExactRate, Money, Rate};
use t4a_tax_kernel::family_education::{
    SchHEmployeeInput, SchHParamsKernel, compute_schh_combined_total,
    compute_schh_employee_cash_wages, compute_schh_employee_exemptions, compute_schh_owner,
};

fn to_exact(r: Rate) -> ExactRate {
    ExactRate {
        num: r.numerator(),
        den: r.denominator(),
    }
}

const CITE: &str = "irs.dft.f1040sh.2026, pp. 1-2; irs.dft.i1040sh.2026, pp. 1-10; irs.p926.2026, pp. 1-9; irs.p15.2026, p. 2; irs.dft.f1040s2.2026, Line 17a";
const OWNERS: [&str; 2] = ["taxpayer", "spouse"];

#[derive(Debug, Clone)]
struct EmployeeRecord {
    cash_wages: Money,
    fit_withheld: Money,
    ss_med_exempt: bool,
    futa_exempt: bool,
}

fn parse_date_opt(c: &EvalContext, id: &str) -> Option<Date> {
    c.get_date(id)
        .or_else(|| c.get_str(id).and_then(|s| s.trim().parse::<Date>().ok()))
}

fn collect_employees(c: &EvalContext, owner: &str, p: &SchHParams) -> Vec<EmployeeRecord> {
    let prefix = format!("us.schh.{owner}.employees.");
    let mut keys = BTreeSet::new();
    for (id, _) in c.query(&format!("{prefix}**")) {
        if let Some(rest) = id.strip_prefix(&prefix)
            && let Some((emp_key, _)) = rest.split_once('.')
        {
            keys.insert(emp_key.to_string());
        }
    }
    let mut records = Vec::new();
    for key in keys {
        let ep = format!("{prefix}{key}");
        let raw_cash = c.get_money(&format!("{ep}.cash_wages")).non_negative();
        let months = c.get_integer(&format!("{ep}.months_worked")).max(1);
        let transit = c
            .get_money(&format!("{ep}.transit_benefits"))
            .non_negative();
        let parking = c
            .get_money(&format!("{ep}.parking_benefits"))
            .non_negative();
        let included_fringe = c.get_bool(&format!("{ep}.benefits_included_in_cash_wages"));
        let cash_wages = Money::from_cents(compute_schh_employee_cash_wages(
            raw_cash.cents(),
            months,
            p.transit_parking_monthly_limit.cents(),
            transit.cents(),
            parking.cents(),
            included_fringe,
        ));
        let fit_withheld = c.get_money(&format!("{ep}.fit_withheld")).non_negative();

        let rel = c
            .get_str(&format!("{ep}.relationship"))
            .unwrap_or("other")
            .to_ascii_lowercase();
        let dob = parse_date_opt(c, &format!("{ep}.dob"));
        let age_end = dob
            .map(|d| {
                d.age_on(
                    crate::YEAR_END.year,
                    crate::YEAR_END.month,
                    crate::YEAR_END.day,
                )
            })
            .or_else(|| c.get(&format!("{ep}.age")).as_integer().map(|a| a as i32));

        let is_spouse = c.get_bool(&format!("{ep}.is_spouse")) || rel == "spouse";
        let is_child_under_21 = c.get_bool(&format!("{ep}.is_child_under_21"))
            || (rel == "child" && age_end.is_some_and(|a| a < p.household_child_under_age));
        let is_parent = c.get_bool(&format!("{ep}.is_parent")) || rel == "parent";
        let parent_exception = c.get_bool(&format!("{ep}.parent_exception_applies"));
        let is_under_18 = c.get_bool(&format!("{ep}.is_under_18"))
            || age_end.is_some_and(|a| a < p.household_minor_under_age);
        let principal_occ = c.get_bool(&format!("{ep}.principal_occupation_household"));

        let exemptions = compute_schh_employee_exemptions(
            is_spouse,
            is_child_under_21,
            is_parent,
            parent_exception,
            is_under_18,
            principal_occ,
        );
        let ss_med_exempt = exemptions.ss_med_exempt;
        let futa_exempt = exemptions.futa_exempt;

        // Read informational excluded fields so unread_fact_errors stays clean.
        let _ = c.get(&format!("{ep}.noncash_wages"));
        let _ = c.get(&format!("{ep}.employer_paid_employee_fica"));

        records.push(EmployeeRecord {
            cash_wages,
            fit_withheld,
            ss_med_exempt,
            futa_exempt,
        });
    }
    records
}

#[derive(Debug, Clone)]
struct SchHOwnerEval {
    line_a: bool,
    line_b: bool,
    line_c: bool,
    l1: Money,
    l2: Money,
    l3: Money,
    l4: Money,
    l5: Money,
    l6: Money,
    l7: Money,
    l8: Money,
    l10: bool,
    l11: bool,
    l12: bool,
    l13: String,
    l14: Money,
    l15: Money,
    l16: Money,
    l25: Money,
    l26: Money,
}

fn eval_owner(c: &EvalContext, owner: &str, emit_diags: bool) -> SchHOwnerEval {
    let p = &Phase4Params::load().schh;
    let op = format!("us.schh.{owner}");
    let emps = collect_employees(c, owner, p);

    let quarterly_futa: Vec<i64> = [
        "q1_2025_futa_wages",
        "q2_2025_futa_wages",
        "q3_2025_futa_wages",
        "q4_2025_futa_wages",
        "q1_2026_futa_wages",
        "q2_2026_futa_wages",
        "q3_2026_futa_wages",
        "q4_2026_futa_wages",
    ]
    .iter()
    .map(|q| c.get_money(&format!("{op}.{q}")).cents())
    .collect();
    let futa_flag_override = c.get_bool(&format!("{op}.futa_quarterly_threshold_met"))
        || c.get_bool(&format!("{op}.line_c_input"));

    let kernel_emps: Vec<SchHEmployeeInput> = emps
        .iter()
        .map(|e| SchHEmployeeInput {
            cash_wages_cents: e.cash_wages.cents(),
            fit_withheld_cents: e.fit_withheld.cents(),
            ss_med_exempt: e.ss_med_exempt,
            futa_exempt: e.futa_exempt,
        })
        .collect();
    let kernel_params = SchHParamsKernel {
        cash_wage_threshold_cents: p.cash_wage_threshold.cents(),
        ss_wage_base_cents: p.ss_wage_base.cents(),
        ss_rate: to_exact(p.ss_rate),
        medicare_rate: to_exact(p.medicare_rate),
        addl_medicare_threshold_cents: p.addl_medicare_threshold.cents(),
        addl_medicare_rate: to_exact(p.addl_medicare_rate),
        futa_quarterly_threshold_cents: p.futa_quarterly_threshold.cents(),
        futa_wage_base_cents: p.futa_wage_base.cents(),
        futa_net_rate: to_exact(p.futa_net_rate),
    };

    let state = c
        .get_str(&format!("{op}.suta_state"))
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let is_credit_red_state = p.credit_reduction_states.iter().any(|s| s == &state);
    let one_state = c
        .get(&format!("{op}.one_state_only"))
        .as_bool()
        .unwrap_or(true);
    let cr_checked = c.get_bool(&format!("{op}.credit_reduction_checked"));
    let l10 = !is_credit_red_state && one_state && !cr_checked;

    let suta_paid_date_late = parse_date_opt(c, &format!("{op}.suta_paid_date"))
        .is_some_and(|d| d > p.suta_timely_due_date);
    let l11 = c
        .get(&format!("{op}.suta_paid_timely"))
        .as_bool()
        .unwrap_or(true)
        && !suta_paid_date_late;

    let l12 = c
        .get(&format!("{op}.all_futa_wages_suta_taxable"))
        .as_bool()
        .unwrap_or(true);
    let l14 = c.get_money(&format!("{op}.suta_paid")).non_negative();

    let res = compute_schh_owner(
        &kernel_emps,
        &quarterly_futa,
        futa_flag_override,
        l10,
        l11,
        l12,
        kernel_params,
    );

    let active_employer = res.line_a || res.line_b || res.line_c;
    if emit_diags {
        if c.get_money(&format!("{op}.state_disability_offset")) > Money::ZERO {
            unsupported(c, &format!("{op}.state_disability_offset"), CITE);
        }
        for flag in [
            "standalone_no_1040",
            "reported_on_941_943_944_940",
            "is_1040ss_1041_pr",
        ] {
            if c.get_bool(&format!("{op}.{flag}")) {
                unsupported(c, &format!("{op}.{flag}"), CITE);
            }
        }
        if active_employer && res.line_c {
            if !l10 {
                let reason = if is_credit_red_state || cr_checked {
                    format!(
                        "Schedule H Section B credit-reduction state ({state}) is unsupported pending final 2026 DOL/IRS certification"
                    )
                } else {
                    "Schedule H Section B multi-state FUTA (Line 10 = false) is outside TY2026 core scope".into()
                };
                c.emit_unsupported(reason, vec![format!("{op}.l10")], Some(CITE.into()));
            }
            if !l11 {
                c.emit_unsupported(
                    "Schedule H Section B late SUTA paid after 2027-04-15 (Worksheet 1) is outside TY2026 core scope",
                    vec![format!("{op}.l11")],
                    Some(CITE.into()),
                );
            }
            if !l12 {
                c.emit_unsupported(
                    "Schedule H Section B FUTA/SUTA taxable-wage mismatch (Line 12 = false) is outside TY2026 core scope",
                    vec![format!("{op}.l12")],
                    Some(CITE.into()),
                );
            }
        }
    }

    SchHOwnerEval {
        line_a: res.line_a,
        line_b: res.line_b,
        line_c: res.line_c,
        l1: Money::from_cents(res.l1_cents),
        l2: Money::from_cents(res.l2_cents),
        l3: Money::from_cents(res.l3_cents),
        l4: Money::from_cents(res.l4_cents),
        l5: Money::from_cents(res.l5_cents),
        l6: Money::from_cents(res.l6_cents),
        l7: Money::from_cents(res.l7_cents),
        l8: Money::from_cents(res.l8_cents),
        l10,
        l11,
        l12,
        l13: state,
        l14,
        l15: Money::from_cents(res.l15_cents),
        l16: Money::from_cents(res.l16_cents),
        l25: Money::from_cents(res.l25_cents),
        l26: Money::from_cents(res.l26_cents),
    }
}

/// Registers Schedule H lines for `taxpayer` and `spouse` plus combined `us.schh.total`.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let emp_fields = [
        ("cash_wages", "Household employee cash wages"),
        (
            "fit_withheld",
            "Federal income tax withheld from household employee",
        ),
        (
            "relationship",
            "Household employee relationship (spouse, child, parent, other)",
        ),
        ("dob", "Household employee date of birth"),
        ("age", "Household employee age at year end"),
        ("is_spouse", "Household employee is employer's spouse"),
        (
            "is_child_under_21",
            "Household employee is employer's child under age 21",
        ),
        ("is_parent", "Household employee is employer's parent"),
        (
            "parent_exception_applies",
            "Parent exception applies for SS/Medicare",
        ),
        (
            "is_under_18",
            "Household employee under age 18 at any time in 2026",
        ),
        (
            "principal_occupation_household",
            "Household work is principal occupation of under-18 employee",
        ),
        (
            "noncash_wages",
            "Noncash household wages (excluded from SS/Medicare/FUTA)",
        ),
        (
            "employer_paid_employee_fica",
            "Employer-paid employee FICA without withholding",
        ),
        (
            "transit_benefits",
            "Employer-provided transit pass benefits",
        ),
        (
            "parking_benefits",
            "Employer-provided qualified parking benefits",
        ),
        (
            "months_worked",
            "Months worked in 2026 for transit/parking limit",
        ),
        (
            "benefits_included_in_cash_wages",
            "Whether transit/parking benefits are included in cash_wages",
        ),
    ];
    let employer_fields = [
        ("q1_2025_futa_wages", "Q1 2025 FUTA cash wages"),
        ("q2_2025_futa_wages", "Q2 2025 FUTA cash wages"),
        ("q3_2025_futa_wages", "Q3 2025 FUTA cash wages"),
        ("q4_2025_futa_wages", "Q4 2025 FUTA cash wages"),
        ("q1_2026_futa_wages", "Q1 2026 FUTA cash wages"),
        ("q2_2026_futa_wages", "Q2 2026 FUTA cash wages"),
        ("q3_2026_futa_wages", "Q3 2026 FUTA cash wages"),
        ("q4_2026_futa_wages", "Q4 2026 FUTA cash wages"),
        (
            "futa_quarterly_threshold_met",
            "Paid >= $1,000 in any 2025 or 2026 quarter",
        ),
        ("line_c_input", "Direct Schedule H Line C FUTA gate"),
        (
            "suta_state",
            "2-letter state code for unemployment contributions",
        ),
        (
            "suta_paid",
            "State unemployment contributions paid by 2027-04-15",
        ),
        (
            "suta_paid_timely",
            "All 2026 state unemployment contributions paid by 2027-04-15",
        ),
        (
            "suta_paid_date",
            "Date 2026 state unemployment contributions paid",
        ),
        (
            "one_state_only",
            "Paid unemployment contributions to only one state",
        ),
        (
            "all_futa_wages_suta_taxable",
            "All FUTA wages were taxable for state unemployment",
        ),
        (
            "credit_reduction_checked",
            "Schedule H Line 23 credit reduction state checkbox",
        ),
        (
            "state_disability_offset",
            "State disability withholding offset (unsupported)",
        ),
        (
            "standalone_no_1040",
            "Filing Schedule H standalone without Form 1040",
        ),
        (
            "reported_on_941_943_944_940",
            "Reporting household employees on business Forms 941/943/944/940",
        ),
        (
            "is_1040ss_1041_pr",
            "Form 1040-SS / Form 1041 / Puerto Rico household employer",
        ),
    ];

    for owner in OWNERS {
        for (field, label) in emp_fields {
            g.register_input(
                format!("us.schh.{owner}.employees.*.{field}"),
                format!("{owner} {label}"),
            );
        }
        for (field, label) in employer_fields {
            g.register_input(
                format!("us.schh.{owner}.{field}"),
                format!("{owner} {label}"),
            );
        }
    }

    for owner in OWNERS {
        let deps: Vec<String> = [
            format!("us.schh.{owner}.employees.**"),
            format!("us.schh.{owner}.q1_2025_futa_wages"),
            format!("us.schh.{owner}.q2_2025_futa_wages"),
            format!("us.schh.{owner}.q3_2025_futa_wages"),
            format!("us.schh.{owner}.q4_2025_futa_wages"),
            format!("us.schh.{owner}.q1_2026_futa_wages"),
            format!("us.schh.{owner}.q2_2026_futa_wages"),
            format!("us.schh.{owner}.q3_2026_futa_wages"),
            format!("us.schh.{owner}.q4_2026_futa_wages"),
            format!("us.schh.{owner}.futa_quarterly_threshold_met"),
            format!("us.schh.{owner}.line_c_input"),
            format!("us.schh.{owner}.suta_state"),
            format!("us.schh.{owner}.suta_paid"),
            format!("us.schh.{owner}.suta_paid_timely"),
            format!("us.schh.{owner}.suta_paid_date"),
            format!("us.schh.{owner}.one_state_only"),
            format!("us.schh.{owner}.all_futa_wages_suta_taxable"),
            format!("us.schh.{owner}.credit_reduction_checked"),
            format!("us.schh.{owner}.state_disability_offset"),
            format!("us.schh.{owner}.standalone_no_1040"),
            format!("us.schh.{owner}.reported_on_941_943_944_940"),
            format!("us.schh.{owner}.is_1040ss_1041_pr"),
        ]
        .into_iter()
        .collect();
        let dep_refs: Vec<&str> = deps.iter().map(String::as_str).collect();

        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.line_a"),
            &format!("Schedule H ({owner}) Line A"),
            "Any non-exempt employee paid >= $3,000 cash wages in 2026",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).line_a,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.line_b"),
            &format!("Schedule H ({owner}) Line B"),
            "Federal income tax withheld from household employee",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).line_b,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.line_c"),
            &format!("Schedule H ({owner}) Line C"),
            "Total FUTA cash wages >= $1,000 in any 2025 or 2026 quarter",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).line_c,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.l9"),
            &format!("Schedule H ({owner}) line 9: FUTA gate"),
            "Same as Line C",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).line_c,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.l10"),
            &format!("Schedule H ({owner}) line 10: One non-credit-reduction state"),
            "True if single state and not a 2026 FUTA credit reduction state",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).l10,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.l11"),
            &format!("Schedule H ({owner}) line 11: Timely SUTA paid"),
            "All 2026 SUTA paid by 2027-04-15",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).l11,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.l12"),
            &format!("Schedule H ({owner}) line 12: All FUTA wages SUTA-taxable"),
            "All wages taxable for FUTA also taxable for SUTA",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).l12,
        )?;
        let o = owner.to_string();
        text_node(
            g,
            &format!("us.schh.{owner}.l13"),
            &format!("Schedule H ({owner}) line 13: SUTA state"),
            "Two-letter state code",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).l13,
        )?;

        macro_rules! schh_money {
            ($line:ident, $label:expr, $desc:expr, $emit:expr) => {{
                let o = owner.to_string();
                money(
                    g,
                    &format!("us.schh.{owner}.{}", stringify!($line)),
                    &format!("Schedule H ({owner}) {}", $label),
                    $desc,
                    CITE,
                    &dep_refs,
                    move |c| eval_owner(c, &o, $emit).$line,
                )?;
            }};
        }
        schh_money!(
            l1,
            "line 1: SS wages",
            "Cash wages subject to Social Security tax ($3,000 threshold, $184,500 cap)",
            false
        );
        schh_money!(l2, "line 2: SS tax", "12.4% of line 1", false);
        schh_money!(
            l3,
            "line 3: Medicare wages",
            "Cash wages subject to Medicare tax ($3,000 threshold)",
            false
        );
        schh_money!(l4, "line 4: Medicare tax", "2.9% of line 3", false);
        schh_money!(
            l5,
            "line 5: Add'l Medicare wages",
            "Cash wages over $200,000 per employee",
            false
        );
        schh_money!(l6, "line 6: Add'l Medicare WH", "0.9% of line 5", false);
        schh_money!(
            l7,
            "line 7: FIT withheld",
            "Federal income tax withheld",
            false
        );
        schh_money!(
            l8,
            "line 8: Total SS/Medicare/FIT",
            "Lines 2 + 4 + 6 + 7",
            false
        );
        schh_money!(
            l14,
            "line 14: SUTA paid",
            "State unemployment contributions paid",
            false
        );
        schh_money!(
            l15,
            "line 15: FUTA wages",
            "First $7,000 per non-exempt employee",
            false
        );
        schh_money!(l16, "line 16: FUTA tax", "0.6% of line 15", false);
        schh_money!(
            l25,
            "line 25: Part I tax carried to Part III",
            "Line 8 if Line A or Line B is true",
            false
        );
        schh_money!(
            l26,
            "line 26: Total household employment taxes",
            "Line 25 + line 16 (-> Schedule 2 line 17a)",
            true
        );
    }

    money(
        g,
        "us.schh.total",
        "Total Schedule H household employment taxes",
        "Combined taxpayer and spouse Schedule H total (-> Schedule 2 line 17a)",
        CITE,
        &[
            "us.schh.taxpayer.l9",
            "us.schh.taxpayer.l8",
            "us.schh.taxpayer.l26",
            "us.schh.spouse.l9",
            "us.schh.spouse.l8",
            "us.schh.spouse.l26",
        ],
        |c| {
            Money::from_cents(compute_schh_combined_total(
                c.get_bool("us.schh.taxpayer.l9"),
                c.get_money("us.schh.taxpayer.l8").cents(),
                c.get_money("us.schh.taxpayer.l26").cents(),
                c.get_bool("us.schh.spouse.l9"),
                c.get_money("us.schh.spouse.l8").cents(),
                c.get_money("us.schh.spouse.l26").cents(),
            ))
        },
    )?;

    Ok(())
}
