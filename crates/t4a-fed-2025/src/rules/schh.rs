//! Schedule H (Form 1040) — Household Employment Taxes — TY2025
//! (`irs.i1040gi.2025 p. 24`, `irs.f1040s2.2025 Line 9`, `irs.rp-24-40.2024 § 2.17`, `irs.p926.2026`).
//!
//! TY2025-exact parameters:
//! - `$2,800` cash wage threshold for Social Security & Medicare
//! - `$176,100` Social Security wage base (`12.4%` combined)
//! - `$325`/month qualified transit/parking exclusion (`irs.rp-24-40.2024 § 2.17`)
//! - `2026-04-15` timely SUTA due date; `credit_reduction_states = ["CA", "VI"]`
//! - `2024` and `2025` quarterly `$1,000` FUTA lookback (`0.6%` net up to `$7,000` per employee)
//! - Combined total exposed as `us.schh.total` and `us.schh.l26` -> `us.sch2.l9`.

use std::collections::BTreeSet;

use super::{money, node, unsupported};
use crate::{Batch3Params, SchHParams, YEAR_END};
use t4a_graph::{Date, EvalContext, Graph, GraphError, Value};
use t4a_model::{InterviewRegistry, QuestionDef, QuestionKind};
use t4a_money::{Money, Rate};

const CITE: &str = "irs.i1040gi.2025, p. 24; irs.f1040s2.2025, Line 9; irs.rp-24-40.2024 § 2.17, p. 13; irs.p926.2026";
const OWNERS: [&str; 2] = ["taxpayer", "spouse"];

fn bool_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> bool + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| Value::Bool(f(c)))
}

fn text_node<F>(
    g: &mut Graph,
    id: &str,
    label: &str,
    desc: &str,
    cite: &str,
    deps: &[&str],
    f: F,
) -> Result<(), GraphError>
where
    F: Fn(&EvalContext) -> String + Send + Sync + 'static,
{
    node(g, id, label, desc, cite, deps, move |c| Value::Text(f(c)))
}

fn times(m: Money, n: i64) -> Money {
    m.mul_rate(Rate::new(i128::from(n), 1))
}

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
        let limit_total = times(p.transit_parking_monthly_limit, months);
        let transit = c
            .get_money(&format!("{ep}.transit_benefits"))
            .non_negative();
        let parking = c
            .get_money(&format!("{ep}.parking_benefits"))
            .non_negative();
        let included_fringe = c.get_bool(&format!("{ep}.benefits_included_in_cash_wages"));
        let cash_wages = if included_fringe {
            let excludable = transit.min(limit_total) + parking.min(limit_total);
            (raw_cash - excludable).non_negative()
        } else {
            let taxable_excess =
                (transit - limit_total).non_negative() + (parking - limit_total).non_negative();
            raw_cash + taxable_excess
        };
        let fit_withheld = c.get_money(&format!("{ep}.fit_withheld")).non_negative();

        let rel = c
            .get_str(&format!("{ep}.relationship"))
            .unwrap_or("other")
            .to_ascii_lowercase();
        let dob = parse_date_opt(c, &format!("{ep}.dob"));
        let age_end = dob
            .map(|d| d.age_on(YEAR_END.year, YEAR_END.month, YEAR_END.day))
            .or_else(|| c.get(&format!("{ep}.age")).as_integer().map(|a| a as i32));

        let is_spouse = c.get_bool(&format!("{ep}.is_spouse")) || rel == "spouse";
        let is_child_under_21 = c.get_bool(&format!("{ep}.is_child_under_21"))
            || (rel == "child" && age_end.is_some_and(|a| a < p.household_child_under_age));
        let is_parent = c.get_bool(&format!("{ep}.is_parent")) || rel == "parent";
        let parent_exception = c.get_bool(&format!("{ep}.parent_exception_applies"));
        let is_under_18 = c.get_bool(&format!("{ep}.is_under_18"))
            || age_end.is_some_and(|a| a < p.household_minor_under_age);
        let principal_occ = c.get_bool(&format!("{ep}.principal_occupation_household"));

        let ss_med_exempt = is_spouse
            || is_child_under_21
            || (is_parent && !parent_exception)
            || (is_under_18 && !principal_occ);
        let futa_exempt = is_spouse || is_child_under_21 || is_parent;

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
    let p = &Batch3Params::load().schh;
    let op = format!("us.schh.{owner}");
    let emps = collect_employees(c, owner, p);

    let line_a = emps
        .iter()
        .any(|e| !e.ss_med_exempt && e.cash_wages >= p.cash_wage_threshold);
    let l7: Money = emps.iter().map(|e| e.fit_withheld).sum();
    let line_b = l7 > Money::ZERO;

    let any_q_1000 = [
        "q1_2024_futa_wages",
        "q2_2024_futa_wages",
        "q3_2024_futa_wages",
        "q4_2024_futa_wages",
        "q1_2025_futa_wages",
        "q2_2025_futa_wages",
        "q3_2025_futa_wages",
        "q4_2025_futa_wages",
    ]
    .iter()
    .any(|q| c.get_money(&format!("{op}.{q}")) >= p.futa_quarterly_threshold);
    let line_c = any_q_1000
        || c.get_bool(&format!("{op}.futa_quarterly_threshold_met"))
        || c.get_bool(&format!("{op}.line_c_input"));

    let l1: Money = emps
        .iter()
        .filter(|e| !e.ss_med_exempt && e.cash_wages >= p.cash_wage_threshold)
        .map(|e| e.cash_wages.min(p.ss_wage_base))
        .sum();
    let l2 = l1.mul_rate_dollars(p.ss_rate);
    let l3: Money = emps
        .iter()
        .filter(|e| !e.ss_med_exempt && e.cash_wages >= p.cash_wage_threshold)
        .map(|e| e.cash_wages)
        .sum();
    let l4 = l3.mul_rate_dollars(p.medicare_rate);
    let l5: Money = emps
        .iter()
        .filter(|e| !e.ss_med_exempt && e.cash_wages >= p.cash_wage_threshold)
        .map(|e| (e.cash_wages - p.addl_medicare_threshold).non_negative())
        .sum();
    let l6 = l5.mul_rate_dollars(p.addl_medicare_rate);
    let l8 = l2 + l4 + l6 + l7;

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

    let active_employer = line_a || line_b || line_c;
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
        if active_employer && line_c {
            if !l10 {
                let reason = if is_credit_red_state || cr_checked {
                    format!(
                        "Schedule H Section B credit-reduction state ({state}) requires Worksheet 2 outside TY2025 core scope"
                    )
                } else {
                    "Schedule H Section B multi-state FUTA (Line 10 = false) is outside TY2025 core scope".into()
                };
                c.emit_unsupported(reason, vec![format!("{op}.l10")], Some(CITE.into()));
            }
            if !l11 {
                c.emit_unsupported(
                    "Schedule H Section B late SUTA paid after 2026-04-15 (Worksheet 1) is outside TY2025 core scope",
                    vec![format!("{op}.l11")],
                    Some(CITE.into()),
                );
            }
            if !l12 {
                c.emit_unsupported(
                    "Schedule H Section B FUTA/SUTA taxable-wage mismatch (Line 12 = false) is outside TY2025 core scope",
                    vec![format!("{op}.l12")],
                    Some(CITE.into()),
                );
            }
        }
    }

    let l15 = if line_c {
        emps.iter()
            .filter(|e| !e.futa_exempt)
            .map(|e| e.cash_wages.min(p.futa_wage_base))
            .sum()
    } else {
        Money::ZERO
    };
    let l16 = if line_c && l10 && l11 && l12 {
        l15.mul_rate_dollars(p.futa_net_rate)
    } else {
        Money::ZERO
    };

    let l25 = if line_c && !line_a && !line_b {
        Money::ZERO
    } else {
        l8
    };
    let l26 = if line_c { l25 + l16 } else { l25 };

    SchHOwnerEval {
        line_a,
        line_b,
        line_c,
        l1,
        l2,
        l3,
        l4,
        l5,
        l6,
        l7,
        l8,
        l10,
        l11,
        l12,
        l13: state,
        l14,
        l15,
        l16,
        l25,
        l26,
    }
}

/// Registers TY2025 Schedule H lines for `taxpayer` and `spouse`, combined `us.schh.total`, and `us.schh.l26`.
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
            "Household employee under age 18 at any time in 2025",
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
            "Months worked in 2025 for transit/parking limit",
        ),
        (
            "benefits_included_in_cash_wages",
            "Whether transit/parking benefits are included in cash_wages",
        ),
    ];
    let employer_fields = [
        ("q1_2024_futa_wages", "Q1 2024 FUTA cash wages"),
        ("q2_2024_futa_wages", "Q2 2024 FUTA cash wages"),
        ("q3_2024_futa_wages", "Q3 2024 FUTA cash wages"),
        ("q4_2024_futa_wages", "Q4 2024 FUTA cash wages"),
        ("q1_2025_futa_wages", "Q1 2025 FUTA cash wages"),
        ("q2_2025_futa_wages", "Q2 2025 FUTA cash wages"),
        ("q3_2025_futa_wages", "Q3 2025 FUTA cash wages"),
        ("q4_2025_futa_wages", "Q4 2025 FUTA cash wages"),
        (
            "futa_quarterly_threshold_met",
            "Paid >= $1,000 in any 2024 or 2025 quarter",
        ),
        ("line_c_input", "Direct Schedule H Line C FUTA gate"),
        (
            "suta_state",
            "2-letter state code for unemployment contributions",
        ),
        (
            "suta_paid",
            "State unemployment contributions paid by 2026-04-15",
        ),
        (
            "suta_paid_timely",
            "All 2025 state unemployment contributions paid by 2026-04-15",
        ),
        (
            "suta_paid_date",
            "Date 2025 state unemployment contributions paid",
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
            "Schedule H credit reduction state checkbox",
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
            format!("us.schh.{owner}.q1_2024_futa_wages"),
            format!("us.schh.{owner}.q2_2024_futa_wages"),
            format!("us.schh.{owner}.q3_2024_futa_wages"),
            format!("us.schh.{owner}.q4_2024_futa_wages"),
            format!("us.schh.{owner}.q1_2025_futa_wages"),
            format!("us.schh.{owner}.q2_2025_futa_wages"),
            format!("us.schh.{owner}.q3_2025_futa_wages"),
            format!("us.schh.{owner}.q4_2025_futa_wages"),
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
            "Any non-exempt employee paid >= $2,800 cash wages in 2025",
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
            "Total FUTA cash wages >= $1,000 in any 2024 or 2025 quarter",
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
            "True if single state and not a 2025 FUTA credit reduction state",
            CITE,
            &dep_refs,
            move |c| eval_owner(c, &o, false).l10,
        )?;
        let o = owner.to_string();
        bool_node(
            g,
            &format!("us.schh.{owner}.l11"),
            &format!("Schedule H ({owner}) line 11: Timely SUTA paid"),
            "All 2025 SUTA paid by 2026-04-15",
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
            "Cash wages subject to Social Security tax ($2,800 threshold, $176,100 cap)",
            false
        );
        schh_money!(l2, "line 2: SS tax", "12.4% of line 1", false);
        schh_money!(
            l3,
            "line 3: Medicare wages",
            "Cash wages subject to Medicare tax ($2,800 threshold)",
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
            "Line 25 + line 16 (-> Schedule 2 line 9)",
            true
        );
    }

    money(
        g,
        "us.schh.total",
        "Total Schedule H household employment taxes",
        "Combined taxpayer and spouse Schedule H total (-> Schedule 2 line 9)",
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
            let mut sum = Money::ZERO;
            for owner in OWNERS {
                if c.get_bool(&format!("us.schh.{owner}.l9")) {
                    sum += c.get_money(&format!("us.schh.{owner}.l26"));
                } else {
                    sum += c.get_money(&format!("us.schh.{owner}.l8"));
                }
            }
            sum
        },
    )?;
    money(
        g,
        "us.schh.l26",
        "Schedule H line 26: Combined household employment taxes",
        "Same as us.schh.total (-> Schedule 2 line 9)",
        CITE,
        &["us.schh.total"],
        |c| c.get_money("us.schh.total"),
    )?;

    g.register_input(
        "us.schh.input.**",
        "Legacy raw Schedule H input (incomplete without employee/FUTA answers; stays Unsupported)",
    );
    node(
        g,
        "us.schh.legacy_input_guard",
        "Legacy Schedule H input guard",
        "Raw us.schh.input.* facts remain Unsupported until entered as structured employee records with FUTA answers",
        CITE,
        &["us.schh.input.**"],
        |c| {
            if !c.query("us.schh.input.**").is_empty() {
                c.emit_unsupported(
                    "Raw Schedule H input amounts (us.schh.input.*) are incomplete without structured employee and FUTA answers",
                    vec!["us.schh".into()],
                    Some(CITE.into()),
                );
            }
            Value::Bool(true)
        },
    )?;

    Ok(())
}

pub(super) fn register_interview(interview: &mut InterviewRegistry) {
    let mut q = QuestionDef::new(
        "us.schh.taxpayer.futa_quarterly_threshold_met",
        QuestionKind::Bool,
        "federal",
        "Paid $1,000+ in household wages in any 2024 or 2025 quarter (Schedule H Line C)",
    )
    .with_help("Answer Yes only if you paid household employees $1,000 or more in total cash wages in any single calendar quarter of 2024 or 2025 (triggers FUTA tax).\nExample: Choose No if you did not employ a nanny, housekeeper, or caregiver.")
    .with_citation(CITE)
    .with_stage("other")
    .with_topic("payments_penalties");
    q.advanced = true;
    interview.register_question(q);
}
